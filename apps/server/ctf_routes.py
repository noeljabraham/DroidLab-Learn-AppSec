"""FastAPI router for DroidLab CTF & Competition Engine."""

import asyncio
import csv
import hmac
import io
import json
import secrets
from datetime import datetime, timezone
from typing import Literal
from uuid import uuid4

from fastapi import APIRouter, Depends, Header, HTTPException, Response
from fastapi.responses import StreamingResponse
from pydantic import BaseModel, Field

from .certificates import render_certificate_pdf
from .challenges import load_all_challenges, sanitize_for_public
from .db import database, now
from .flags import (
    digest_token,
    generate_competition_flag,
    issue_completion_token,
    verify_flag_submission,
)
from .scoring import DIFFICULTY_POINTS, compute_scoreboard, dynamic_challenge_value
from .templates import TEMPLATES

router = APIRouter(prefix="/ctf", tags=["ctf"])


def get_challenges() -> dict[str, dict]:
    return load_all_challenges()


def ctf_auth(authorization: str = Header("")):
    if not authorization.startswith("Bearer "):
        raise HTTPException(401, "Missing bearer token")
    key = authorization[7:]
    import os

    secret = os.getenv("ADMIN_TOKEN", "")
    if len(secret) >= 32 and secrets.compare_digest(digest_token(key), digest_token(secret)):
        return {"role": "administrator", "competition_id": "", "alias": "admin", "id": "admin"}
    h = digest_token(key)
    with database() as sql:
        row = sql("select role, room, alias from members where token=?", h).fetchone()
        if row and row[0] == "instructor":
            return {"role": "instructor", "competition_id": "", "alias": row[2], "id": row[2], "room": row[1]}
        prow = sql(
            "select id, competition_id, alias, role, disqualified from participants where token_hash=?",
            h,
        ).fetchone()
        if prow:
            return {
                "role": "participant",
                "id": prow[0],
                "competition_id": prow[1],
                "alias": prow[2],
                "participant_role": prow[3],
                "disqualified": bool(prow[4]),
            }
    raise HTTPException(401, "Invalid token")


def optional_ctf_auth(authorization: str = Header("")):
    if not authorization.startswith("Bearer "):
        return None
    try:
        return ctf_auth(authorization)
    except HTTPException:
        return None


def require_organizer(user: dict):
    if user["role"] not in ("administrator", "instructor"):
        raise HTTPException(403, "Organizer or administrator role required")


def _audit(sql, competition_id: str, actor: str, action: str, target: str, details: str = ""):
    sql(
        "insert into ctf_audit values(?,?,?,?,?,?,?)",
        str(uuid4()),
        competition_id,
        actor,
        action,
        target,
        details,
        now(),
    )


def _solver_key(sql, competition_id: str, participant_id: str, mode: str) -> tuple[str, str]:
    if mode != "team":
        return participant_id, ""
    row = sql(
        "select team_id from team_members where competition_id=? and participant_id=?",
        competition_id,
        participant_id,
    ).fetchone()
    if not row:
        raise HTTPException(400, "Join or create a team before competing in team mode")
    return row[0], row[0]


@router.get("/templates")
def list_templates():
    return {"templates": list(TEMPLATES.values())}


@router.get("/challenges")
def list_public_challenges():
    chals = get_challenges()
    return {"challenges": [sanitize_for_public(c) for c in chals.values()]}


class CreateCompetition(BaseModel):
    name: str = Field(min_length=2, max_length=120)
    description: str = Field(default="", max_length=2000)
    institution: str = Field(default="DroidLab", max_length=120)
    rules: str = Field(default="", max_length=4000)
    mode: Literal["individual", "team"] = "individual"
    scoring_mode: Literal["fixed", "dynamic"] = "fixed"
    decay: int = Field(default=10, ge=1, le=500)
    min_points: int = Field(default=50, ge=10, le=500)
    wrong_penalty: int = Field(default=0, ge=0, le=100)
    first_blood_bonus: int = Field(default=25, ge=0, le=200)
    category_bonus: int = Field(default=50, ge=0, le=500)
    start_at: str | None = None
    end_at: str | None = None
    timezone: str = "UTC"
    freeze_at: str | None = None
    public_scoreboard: bool = True
    spectator_mode: bool = True
    rehearsal: bool = False
    invite_code: str = Field(default="", max_length=64)
    min_team_size: int = Field(default=1, ge=1, le=20)
    max_team_size: int = Field(default=4, ge=1, le=20)
    allow_multi_team: bool = False
    allowed_classifications: list[str] = Field(
        default_factory=lambda: [
            "server_verified",
            "local_machine_verified",
            "instructor_reviewed",
            "supervised_practical",
            "browser_simulation",
        ]
    )
    template_id: str = ""
    challenge_ids: list[str] = Field(default_factory=list)


@router.post("/competitions")
def create_competition(body: CreateCompetition, user=Depends(ctf_auth)):
    require_organizer(user)
    chals = get_challenges()
    cid = "comp-" + secrets.token_hex(4)

    mode = body.mode
    scoring_mode = body.scoring_mode
    min_ts, max_ts = body.min_team_size, body.max_team_size
    fb_bonus, wp = body.first_blood_bonus, body.wrong_penalty
    selected_ids = list(body.challenge_ids)

    if body.template_id:
        tpl = TEMPLATES.get(body.template_id)
        if not tpl:
            raise HTTPException(422, "Unknown template_id")
        mode = tpl["mode"]
        scoring_mode = tpl["scoring_mode"]
        min_ts = tpl["min_team_size"]
        max_ts = tpl["max_team_size"]
        fb_bonus = tpl["first_blood_bonus"]
        wp = tpl["wrong_penalty"]
        if not selected_ids:
            selected_ids = list(tpl["challenges"])

    for ch_id in selected_ids:
        if ch_id not in chals:
            raise HTTPException(422, f"Unknown challenge: {ch_id}")

    with database() as sql:
        sql(
            """insert into competitions values(
                ?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?
            )""",
            cid,
            body.name,
            body.description,
            body.institution,
            body.rules,
            mode,
            "draft",
            body.start_at,
            body.end_at,
            body.timezone,
            scoring_mode,
            body.decay,
            body.min_points,
            wp,
            fb_bonus,
            body.category_bonus,
            body.freeze_at,
            0,
            1 if body.public_scoreboard else 0,
            1 if body.spectator_mode else 0,
            1 if body.rehearsal else 0,
            body.invite_code,
            min_ts,
            max_ts,
            0,
            1 if body.allow_multi_team else 0,
            json.dumps(body.allowed_classifications),
            body.template_id,
            user["alias"],
            now(),
        )
        for idx, ch_id in enumerate(selected_ids):
            ch = chals[ch_id]
            pts = ch.get("points") or DIFFICULTY_POINTS.get(ch["difficulty"], 100)
            sql(
                "insert into competition_challenges values(?,?,?,?,?,?,?,?,?,?,?)",
                cid,
                ch_id,
                ch["category"],
                pts,
                body.min_points,
                "",
                0,
                None,
                0,
                0,
                idx,
            )
        _audit(sql, cid, user["alias"], "create_competition", cid, body.name)
    return {"id": cid, "status": "draft", "challenges": selected_ids}


@router.get("/competitions")
def list_competitions():
    with database() as sql:
        rows = sql(
            """select id, name, description, institution, mode, status, start_at, end_at,
                      scoring_mode, rehearsal, public_scoreboard, frozen, created_at
               from competitions order by created_at desc"""
        ).fetchall()
    return {
        "competitions": [
            {
                "id": r[0],
                "name": r[1],
                "description": r[2],
                "institution": r[3],
                "mode": r[4],
                "status": r[5],
                "start_at": r[6],
                "end_at": r[7],
                "scoring_mode": r[8],
                "rehearsal": bool(r[9]),
                "public_scoreboard": bool(r[10]),
                "frozen": bool(r[11]),
                "created_at": r[12],
            }
            for r in rows
        ]
    }


@router.get("/competitions/{cid}")
def get_competition(cid: str):
    with database() as sql:
        r = sql(
            """select id, name, description, institution, rules, mode, status, start_at, end_at,
                      timezone, scoring_mode, decay, min_points, wrong_penalty, first_blood_bonus,
                      category_bonus, freeze_at, frozen, public_scoreboard, spectator_mode,
                      rehearsal, min_team_size, max_team_size, team_lock, allowed_classifications, template_id
               from competitions where id=?""",
            cid,
        ).fetchone()
        if not r:
            raise HTTPException(404, "Competition not found")
        ch_count = sql("select count(*) from competition_challenges where competition_id=?", cid).fetchone()[0]
        p_count = sql("select count(*) from participants where competition_id=?", cid).fetchone()[0]
        t_count = sql("select count(*) from teams where competition_id=?", cid).fetchone()[0]
    return {
        "id": r[0],
        "name": r[1],
        "description": r[2],
        "institution": r[3],
        "rules": r[4],
        "mode": r[5],
        "status": r[6],
        "start_at": r[7],
        "end_at": r[8],
        "timezone": r[9],
        "scoring_mode": r[10],
        "decay": r[11],
        "min_points": r[12],
        "wrong_penalty": r[13],
        "first_blood_bonus": r[14],
        "category_bonus": r[15],
        "freeze_at": r[16],
        "frozen": bool(r[17]),
        "public_scoreboard": bool(r[18]),
        "spectator_mode": bool(r[19]),
        "rehearsal": bool(r[20]),
        "min_team_size": r[21],
        "max_team_size": r[22],
        "team_lock": bool(r[23]),
        "allowed_classifications": json.loads(r[24]),
        "template_id": r[25],
        "challenge_count": ch_count,
        "participant_count": p_count,
        "team_count": t_count,
    }


class LifecycleCmd(BaseModel):
    action: Literal["schedule", "start", "pause", "resume", "end", "freeze", "unfreeze"]


@router.post("/competitions/{cid}/lifecycle")
def lifecycle(cid: str, cmd: LifecycleCmd, user=Depends(ctf_auth)):
    require_organizer(user)
    with database() as sql:
        row = sql("select status from competitions where id=?", cid).fetchone()
        if not row:
            raise HTTPException(404)
        if cmd.action == "freeze":
            sql("update competitions set frozen=1, freeze_at=coalesce(freeze_at, ?) where id=?", now(), cid)
        elif cmd.action == "unfreeze":
            sql("update competitions set frozen=0 where id=?", cid)
        else:
            status_map = {
                "schedule": "scheduled",
                "start": "running",
                "pause": "paused",
                "resume": "running",
                "end": "ended",
            }
            new_status = status_map[cmd.action]
            sql("update competitions set status=? where id=?", new_status, cid)
        _audit(sql, cid, user["alias"], f"lifecycle:{cmd.action}", cid)
        updated = sql("select status, frozen from competitions where id=?", cid).fetchone()
    return {"status": updated[0], "frozen": bool(updated[1])}


class AssignChallenge(BaseModel):
    challenge_id: str
    category: str | None = None
    points: int | None = Field(default=None, ge=10, le=2000)
    min_points: int = Field(default=50, ge=10, le=1000)
    unlock_after: str = ""
    hidden: bool = False
    release_at: str | None = None
    max_attempts: int = Field(default=0, ge=0, le=500)
    cooldown_sec: int = Field(default=0, ge=0, le=3600)
    order_idx: int = 0


@router.post("/competitions/{cid}/challenges")
def assign_challenges(cid: str, items: list[AssignChallenge], user=Depends(ctf_auth)):
    require_organizer(user)
    chals = get_challenges()
    with database() as sql:
        if not sql("select 1 from competitions where id=?", cid).fetchone():
            raise HTTPException(404)
        for item in items:
            ch = chals.get(item.challenge_id)
            if not ch:
                raise HTTPException(422, f"Unknown challenge: {item.challenge_id}")
            pts = item.points or ch.get("points") or DIFFICULTY_POINTS.get(ch["difficulty"], 100)
            sql(
                """insert into competition_challenges values(?,?,?,?,?,?,?,?,?,?,?)
                   on conflict(competition_id, challenge_id) do update set
                     category=excluded.category, points=excluded.points, min_points=excluded.min_points,
                     unlock_after=excluded.unlock_after, hidden=excluded.hidden, release_at=excluded.release_at,
                     max_attempts=excluded.max_attempts, cooldown_sec=excluded.cooldown_sec, order_idx=excluded.order_idx""",
                cid,
                item.challenge_id,
                item.category or ch["category"],
                pts,
                item.min_points,
                item.unlock_after,
                1 if item.hidden else 0,
                item.release_at,
                item.max_attempts,
                item.cooldown_sec,
                item.order_idx,
            )
        _audit(sql, cid, user["alias"], "assign_challenges", cid, str([i.challenge_id for i in items]))
    return {"assigned": len(items)}


class RegisterParticipant(BaseModel):
    alias: str = Field(min_length=2, max_length=40, pattern=r"^[A-Za-z0-9][A-Za-z0-9 _-]{1,39}$")
    institution: str = Field(default="", max_length=120)
    invite_code: str = ""


@router.post("/competitions/{cid}/register")
def register_participant(cid: str, body: RegisterParticipant):
    with database() as sql:
        comp = sql("select invite_code, status from competitions where id=?", cid).fetchone()
        if not comp:
            raise HTTPException(404, "Competition not found")
        if comp[1] == "ended":
            raise HTTPException(403, "Competition has ended")
        if comp[0] and not hmac.compare_digest(body.invite_code.strip(), comp[0]):
            raise HTTPException(403, "Invalid competition invite code")
        if sql("select 1 from participants where competition_id=? and alias=?", cid, body.alias).fetchone():
            raise HTTPException(409, "Alias already registered in this competition")
        pid = "p-" + secrets.token_hex(5)
        token = secrets.token_urlsafe(32)
        sql(
            "insert into participants values(?,?,?,?,?,?,0,?)",
            pid,
            cid,
            body.alias,
            body.institution,
            "student",
            digest_token(token),
            now(),
        )
    return {"participant_id": pid, "alias": body.alias, "credential": token}


class TeamCommand(BaseModel):
    action: Literal["create", "join", "lock", "unlock", "approve"]
    name: str = Field(default="", max_length=60)
    institution: str = Field(default="", max_length=120)
    invite_code: str = Field(default="", max_length=32)
    team_id: str = ""


@router.post("/competitions/{cid}/teams")
def manage_team(cid: str, cmd: TeamCommand, user=Depends(ctf_auth)):
    with database() as sql:
        comp = sql(
            "select mode, min_team_size, max_team_size, team_lock, allow_multi_team from competitions where id=?",
            cid,
        ).fetchone()
        if not comp:
            raise HTTPException(404)
        mode, min_sz, max_sz, locked, allow_multi = comp
        if cmd.action in ("lock", "unlock", "approve"):
            require_organizer(user)
            if cmd.action == "lock":
                sql("update teams set locked=1 where competition_id=? and id=?", cid, cmd.team_id)
            elif cmd.action == "unlock":
                sql("update teams set locked=0 where competition_id=? and id=?", cid, cmd.team_id)
            elif cmd.action == "approve":
                sql("update teams set approved=1 where competition_id=? and id=?", cid, cmd.team_id)
            return {"ok": True}

        if user["role"] != "participant" or user["competition_id"] != cid:
            raise HTTPException(403, "Must be registered participant in this competition")
        if locked:
            raise HTTPException(403, "Teams are locked by the organizer")
        if not allow_multi:
            existing = sql(
                "select team_id from team_members where competition_id=? and participant_id=?",
                cid,
                user["id"],
            ).fetchone()
            if existing:
                raise HTTPException(409, "Already a member of a team in this competition")

        if cmd.action == "create":
            if len(cmd.name.strip()) < 2:
                raise HTTPException(422, "Team name required")
            if sql("select 1 from teams where competition_id=? and name=?", cid, cmd.name.strip()).fetchone():
                raise HTTPException(409, "Team name already exists")
            tid = "t-" + secrets.token_hex(4)
            inv = secrets.token_hex(4).upper()
            sql(
                "insert into teams values(?,?,?,?,?,?,1,0,0,?)",
                tid,
                cid,
                cmd.name.strip(),
                cmd.institution,
                user["id"],
                inv,
                now(),
            )
            sql(
                "insert into team_members values(?,?,?,?,?)",
                cid,
                tid,
                user["id"],
                "captain",
                now(),
            )
            return {"team_id": tid, "name": cmd.name.strip(), "invite_code": inv}

        # join
        trow = sql(
            "select id, name, locked, disqualified from teams where competition_id=? and invite_code=?",
            cid,
            cmd.invite_code.strip().upper(),
        ).fetchone()
        if not trow:
            raise HTTPException(404, "Invalid team invite code")
        if trow[2] or trow[3]:
            raise HTTPException(403, "Team is locked or disqualified")
        cnt = sql("select count(*) from team_members where competition_id=? and team_id=?", cid, trow[0]).fetchone()[0]
        if cnt >= max_sz:
            raise HTTPException(409, f"Team is full (max {max_sz})")
        sql(
            "insert into team_members values(?,?,?,?,?)",
            cid,
            trow[0],
            user["id"],
            "member",
            now(),
        )
        return {"team_id": trow[0], "name": trow[1], "joined": True}


@router.get("/competitions/{cid}/teams")
def list_teams(cid: str):
    with database() as sql:
        teams = sql(
            "select id, name, institution, captain_id, approved, locked, disqualified from teams where competition_id=? order by created_at",
            cid,
        ).fetchall()
        out = []
        for t in teams:
            members = sql(
                """select p.id, p.alias, tm.role from team_members tm
                   join participants p on p.id = tm.participant_id
                   where tm.competition_id=? and tm.team_id=?""",
                cid,
                t[0],
            ).fetchall()
            out.append(
                {
                    "id": t[0],
                    "name": t[1],
                    "institution": t[2],
                    "captain_id": t[3],
                    "approved": bool(t[4]),
                    "locked": bool(t[5]),
                    "disqualified": bool(t[6]),
                    "members": [{"id": m[0], "alias": m[1], "role": m[2]} for m in members],
                }
            )
    return {"teams": out}


@router.get("/competitions/{cid}/board")
def challenge_board(cid: str, user=Depends(optional_ctf_auth)):
    chals = get_challenges()
    with database() as sql:
        comp = sql("select mode, scoring_mode, decay, min_points, status from competitions where id=?", cid).fetchone()
        if not comp:
            raise HTTPException(404)
        mode, scoring_mode, decay, comp_min, status = comp
        rows = sql(
            """select challenge_id, category, points, min_points, unlock_after, hidden, release_at, max_attempts, cooldown_sec
               from competition_challenges where competition_id=? order by order_idx, challenge_id""",
            cid,
        ).fetchall()

        solver_key = ""
        if user and user["role"] == "participant" and user["competition_id"] == cid:
            if mode == "team":
                tr = sql(
                    "select team_id from team_members where competition_id=? and participant_id=?",
                    cid,
                    user["id"],
                ).fetchone()
                solver_key = tr[0] if tr else ""
            else:
                solver_key = user["id"]

        solved_set = set()
        unlocked_hints: dict[str, set[int]] = {}
        if solver_key:
            solved_set = {
                r[0]
                for r in sql(
                    "select challenge_id from solves where competition_id=? and solver_key=?",
                    cid,
                    solver_key,
                ).fetchall()
            }
            for ch_id, hidx in sql(
                "select challenge_id, hint_index from hint_unlocks where competition_id=? and solver_key=?",
                cid,
                solver_key,
            ).fetchall():
                unlocked_hints.setdefault(ch_id, set()).add(hidx)

        solve_counts = dict(
            sql(
                "select challenge_id, count(*) from solves where competition_id=? group by challenge_id",
                cid,
            ).fetchall()
        )
        fb_rows = dict(
            sql(
                "select challenge_id, solver_key from solves where competition_id=? and is_first_blood=1",
                cid,
            ).fetchall()
        )

        cur_time = now()
        board = []
        for ch_id, cat, pts, min_pts, unlock_after, hidden, release_at, max_att, cd in rows:
            if hidden and (not user or user["role"] == "participant"):
                continue
            ch = chals.get(ch_id)
            if not ch:
                continue
            locked_reason = ""
            if unlock_after and unlock_after not in solved_set:
                locked_reason = f"Requires {unlock_after}"
            elif release_at and release_at > cur_time:
                locked_reason = f"Releases at {release_at}"

            scount = solve_counts.get(ch_id, 0)
            cur_pts = (
                dynamic_challenge_value(pts, scount, max(comp_min, min_pts), decay)
                if scoring_mode == "dynamic"
                else pts
            )
            solved = ch_id in solved_set
            pub = sanitize_for_public(ch, include_solution=solved or status == "ended")
            uh = unlocked_hints.get(ch_id, set())
            pub["hints"] = [
                {
                    "index": i,
                    "cost": h["cost"],
                    "unlocked": i in uh,
                    "text": h["text"] if i in uh else None,
                }
                for i, h in enumerate(ch["hints"])
            ]
            pub.update(
                {
                    "category": cat,
                    "points": cur_pts,
                    "initial_points": pts,
                    "solve_count": scount,
                    "solved": solved,
                    "locked": bool(locked_reason),
                    "locked_reason": locked_reason,
                    "first_blood_solver": fb_rows.get(ch_id, ""),
                    "max_attempts": max_att,
                    "cooldown_sec": cd,
                }
            )
            board.append(pub)
    return {"competition_id": cid, "status": status, "challenges": board}


@router.post("/competitions/{cid}/hints/{chid}/{idx}")
def unlock_hint(cid: str, chid: str, idx: int, user=Depends(ctf_auth)):
    if user["role"] != "participant" or user["competition_id"] != cid:
        raise HTTPException(403, "Participant token required")
    chals = get_challenges()
    ch = chals.get(chid)
    if not ch or idx < 0 or idx >= len(ch["hints"]):
        raise HTTPException(404, "Hint not found")
    hint = ch["hints"][idx]
    with database() as sql:
        comp = sql("select mode, status from competitions where id=?", cid).fetchone()
        if not comp:
            raise HTTPException(404)
        if comp[1] not in ("running", "paused"):
            raise HTTPException(403, "Competition is not active")
        sk, _ = _solver_key(sql, cid, user["id"], comp[0])
        sql(
            "insert into hint_unlocks values(?,?,?,?,?,?) on conflict do nothing",
            cid,
            chid,
            sk,
            idx,
            hint["cost"],
            now(),
        )
    return {"challenge_id": chid, "index": idx, "cost": hint["cost"], "text": hint["text"]}


class SubmitAttempt(BaseModel):
    challenge_id: str
    flag: str = Field(default="", max_length=256)
    classification: Literal[
        "server_verified",
        "local_machine_verified",
        "instructor_reviewed",
        "supervised_practical",
        "browser_simulation",
    ] = "server_verified"
    evidence: dict = Field(default_factory=dict)


def _evaluate_evidence(ch: dict, evidence: dict) -> tuple[bool, str]:
    """Validate structured non-flag evidence against challenge assessment rules."""
    assess = ch.get("assessment", {})
    expected = assess.get("expected_evidence", {})
    if not expected:
        return False, "Flag required for this challenge"
    for key, exp_val in expected.items():
        if evidence.get(key) != exp_val:
            return False, f"Verification check failed for '{key}'"
    return True, "Evidence verified"


@router.post("/competitions/{cid}/submit")
def submit_flag(cid: str, body: SubmitAttempt, user=Depends(ctf_auth)):
    if user["role"] != "participant" or user["competition_id"] != cid:
        raise HTTPException(403, "Participant token for this competition required")
    if user.get("disqualified"):
        raise HTTPException(403, "Participant is disqualified")

    chals = get_challenges()
    ch = chals.get(body.challenge_id)
    if not ch:
        raise HTTPException(404, "Challenge not found")

    cur_ts = now()
    with database() as sql:
        comp = sql(
            """select mode, status, start_at, end_at, scoring_mode, decay, min_points, allowed_classifications
               from competitions where id=?""",
            cid,
        ).fetchone()
        if not comp:
            raise HTTPException(404)
        mode, status, start_at, end_at, scoring_mode, decay, comp_min, allowed_cls_json = comp
        if status != "running":
            raise HTTPException(403, f"Competition is {status}")
        if start_at and cur_ts < start_at:
            raise HTTPException(403, "Competition has not started yet")
        if end_at and cur_ts > end_at:
            raise HTTPException(403, "Competition deadline has passed")

        allowed_cls = set(json.loads(allowed_cls_json))
        if body.classification not in allowed_cls:
            raise HTTPException(403, f"Classification '{body.classification}' not accepted in this event")

        sk, team_id = _solver_key(sql, cid, user["id"], mode)
        if team_id:
            tdq = sql("select disqualified from teams where id=?", team_id).fetchone()
            if tdq and tdq[0]:
                raise HTTPException(403, "Team is disqualified")

        cc = sql(
            """select points, min_points, unlock_after, release_at, max_attempts, cooldown_sec
               from competition_challenges where competition_id=? and challenge_id=?""",
            cid,
            body.challenge_id,
        ).fetchone()
        if not cc:
            raise HTTPException(404, "Challenge is not part of this competition")
        base_pts, ch_min, unlock_after, release_at, max_att, cd_sec = cc

        if release_at and cur_ts < release_at:
            raise HTTPException(403, "Challenge is not released yet")
        if unlock_after:
            dep = sql(
                "select 1 from solves where competition_id=? and challenge_id=? and solver_key=?",
                cid,
                unlock_after,
                sk,
            ).fetchone()
            if not dep:
                raise HTTPException(403, f"Solve {unlock_after} first to unlock")

        # Duplicate solve check
        already = sql(
            "select points from solves where competition_id=? and challenge_id=? and solver_key=?",
            cid,
            body.challenge_id,
            sk,
        ).fetchone()
        if already:
            return {
                "accepted": True,
                "duplicate": True,
                "points_awarded": 0,
                "is_first_blood": False,
                "feedback": "Challenge already solved. Duplicate submissions do not award extra points.",
            }

        # Attempt limit & cooldown
        att_rows = sql(
            "select created_at from submissions where competition_id=? and challenge_id=? and solver_key=? order by created_at desc",
            cid,
            body.challenge_id,
            sk,
        ).fetchall()
        if max_att > 0 and len(att_rows) >= max_att:
            raise HTTPException(429, f"Maximum attempts ({max_att}) reached for this challenge")
        if cd_sec > 0 and att_rows:
            last_dt = datetime.fromisoformat(att_rows[0][0])
            elapsed = (datetime.now(timezone.utc) - last_dt).total_seconds()
            if elapsed < cd_sec:
                raise HTTPException(429, f"Cooldown active. Retry in {int(cd_sec - elapsed) + 1}s")

        # Validate flag or structured evidence
        accepted = False
        feedback = "Incorrect flag or incomplete evidence."
        if body.flag.strip():
            ok, reason = verify_flag_submission(
                body.flag,
                competition_id=cid,
                challenge_id=body.challenge_id,
                solver_key=sk,
                flag_mechanism=ch["flag_mechanism"],
                static_flag=ch.get("assessment", {}).get("static_flag", ""),
                accepted_classifications=allowed_cls,
            )
            accepted = ok
            feedback = "Flag accepted!" if ok else f"Flag rejected ({reason})."
        elif body.evidence:
            ok, msg = _evaluate_evidence(ch, body.evidence)
            accepted = ok
            feedback = msg

        is_fb = False
        awarded = 0
        if accepted:
            prior_solves = sql(
                "select count(*) from solves where competition_id=? and challenge_id=?",
                cid,
                body.challenge_id,
            ).fetchone()[0]
            is_fb = prior_solves == 0
            awarded = (
                dynamic_challenge_value(base_pts, prior_solves + 1, max(comp_min, ch_min), decay)
                if scoring_mode == "dynamic"
                else base_pts
            )
            # Atomic insert with primary key uniqueness guarantee
            cur = sql(
                "insert into solves values(?,?,?,?,?,?,?,?) on conflict do nothing",
                cid,
                body.challenge_id,
                sk,
                user["id"],
                team_id,
                awarded,
                1 if is_fb else 0,
                cur_ts,
            )
            if cur.rowcount == 0:
                return {
                    "accepted": True,
                    "duplicate": True,
                    "points_awarded": 0,
                    "is_first_blood": False,
                    "feedback": "Challenge already solved.",
                }

        sql(
            "insert into submissions values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            str(uuid4()),
            cid,
            body.challenge_id,
            ch.get("version", "1.0"),
            user["id"],
            team_id,
            sk,
            digest_token(body.flag.strip()) if body.flag.strip() else "evidence",
            1 if accepted else 0,
            1 if is_fb else 0,
            awarded,
            body.classification,
            json.dumps(body.evidence),
            feedback,
            cur_ts,
        )

    return {
        "accepted": accepted,
        "duplicate": False,
        "points_awarded": awarded,
        "is_first_blood": is_fb,
        "feedback": feedback,
        "explanation": ch.get("assessment", {}).get("explanation", "") if accepted else "",
    }


@router.get("/competitions/{cid}/issue-flag/{chid}")
def issue_participant_flag(cid: str, chid: str, user=Depends(ctf_auth)):
    """Organizer/internal helper to view a participant's expected flag or issue a completion token."""
    require_organizer(user)
    with database() as sql:
        comp = sql("select mode from competitions where id=?", cid).fetchone()
        if not comp:
            raise HTTPException(404)
    return {
        "challenge_id": chid,
        "sample_flag_format": "DROIDLAB{...}",
    }


@router.get("/competitions/{cid}/scoreboard")
def get_scoreboard(
    cid: str,
    anonymous: bool = False,
    institution: str = "",
    user=Depends(optional_ctf_auth),
):
    is_org = bool(user and user["role"] in ("administrator", "instructor"))
    with database() as sql:
        comp = sql("select name, status, frozen, freeze_at, public_scoreboard from competitions where id=?", cid).fetchone()
        if not comp:
            raise HTTPException(404)
        if not comp[4] and not user:
            raise HTTPException(403, "Scoreboard is private")
        rows = compute_scoreboard(sql, cid, include_frozen=is_org)
        if institution:
            rows = [r for r in rows if r["institution"].lower() == institution.lower()]
        if anonymous and not is_org:
            for r in rows:
                r["display_name"] = f"Competitor #{r['rank']}"
                r["institution"] = ""
    return {
        "competition_id": cid,
        "name": comp[0],
        "status": comp[1],
        "frozen": bool(comp[2]),
        "freeze_at": comp[3],
        "scoreboard": rows,
    }


@router.get("/competitions/{cid}/events")
async def sse_events(cid: str):
    """Server-Sent Events stream for live scoreboard and announcements."""

    async def stream():
        for _ in range(3):
            with database() as sql:
                sb = compute_scoreboard(sql, cid, include_frozen=False)
                anns = sql(
                    "select id, title, body, priority, created_at from announcements where competition_id=? order by created_at desc limit 5",
                    cid,
                ).fetchall()
            payload = {
                "scoreboard": sb[:25],
                "announcements": [
                    {"id": a[0], "title": a[1], "body": a[2], "priority": a[3], "created_at": a[4]}
                    for a in anns
                ],
                "ts": now(),
            }
            yield f"data: {json.dumps(payload)}\n\n"
            await asyncio.sleep(2)

    return StreamingResponse(stream(), media_type="text/event-stream")


class AnnouncementIn(BaseModel):
    title: str = Field(min_length=2, max_length=120)
    body: str = Field(min_length=2, max_length=2000)
    priority: Literal["info", "warning", "urgent"] = "info"


@router.post("/competitions/{cid}/announcements")
def post_announcement(cid: str, ann: AnnouncementIn, user=Depends(ctf_auth)):
    require_organizer(user)
    aid = str(uuid4())
    with database() as sql:
        sql(
            "insert into announcements values(?,?,?,?,?,?)",
            aid,
            cid,
            ann.title,
            ann.body,
            ann.priority,
            now(),
        )
        _audit(sql, cid, user["alias"], "announcement", aid, ann.title)
    return {"id": aid}


@router.get("/competitions/{cid}/announcements")
def get_announcements(cid: str):
    with database() as sql:
        rows = sql(
            "select id, title, body, priority, created_at from announcements where competition_id=? order by created_at desc",
            cid,
        ).fetchall()
    return {
        "announcements": [
            {"id": r[0], "title": r[1], "body": r[2], "priority": r[3], "created_at": r[4]}
            for r in rows
        ]
    }


class ModerateCmd(BaseModel):
    action: Literal["disqualify", "reinstate", "adjust_score"]
    solver_key: str
    delta: int = 0
    reason: str = Field(min_length=3, max_length=500)


@router.post("/competitions/{cid}/moderate")
def moderate(cid: str, cmd: ModerateCmd, user=Depends(ctf_auth)):
    require_organizer(user)
    with database() as sql:
        if cmd.action in ("disqualify", "reinstate"):
            val = 1 if cmd.action == "disqualify" else 0
            sql("update participants set disqualified=? where competition_id=? and id=?", val, cid, cmd.solver_key)
            sql("update teams set disqualified=? where competition_id=? and id=?", val, cid, cmd.solver_key)
        elif cmd.action == "adjust_score":
            sql(
                "insert into score_adjustments values(?,?,?,?,?,?,?)",
                str(uuid4()),
                cid,
                cmd.solver_key,
                cmd.delta,
                cmd.reason,
                user["alias"],
                now(),
            )
        _audit(sql, cid, user["alias"], f"moderate:{cmd.action}", cmd.solver_key, cmd.reason)
    return {"ok": True}


@router.get("/competitions/{cid}/export")
def export_results(cid: str, format: Literal["csv", "json"] = "csv", user=Depends(ctf_auth)):
    require_organizer(user)
    with database() as sql:
        sb = compute_scoreboard(sql, cid, include_frozen=True)
        audit = sql(
            "select actor, action, target, details, stamp from ctf_audit where competition_id=? order by stamp",
            cid,
        ).fetchall()
    if format == "json":
        return {
            "competition_id": cid,
            "scoreboard": sb,
            "audit": [{"actor": a[0], "action": a[1], "target": a[2], "details": a[3], "stamp": a[4]} for a in audit],
        }
    buf = io.StringIO()
    w = csv.writer(buf)
    w.writerow(["Rank", "SolverKey", "Name", "Institution", "Score", "Solves", "FirstBloods", "LastSolveUTC"])
    for r in sb:
        w.writerow([r["rank"], r["solver_key"], r["display_name"], r["institution"], r["score"], r["solves"], r["first_bloods"], r["last_solve_at"]])
    return Response(buf.getvalue(), media_type="text/csv")


class IssueCertCmd(BaseModel):
    solver_key: str
    cert_type: Literal[
        "Competition participation",
        "Competition winner",
        "First place",
        "Second place",
        "Third place",
        "Team achievement",
        "Instructor-reviewed practical achievement",
    ]
    recipient: str = Field(min_length=2, max_length=80)
    institution: str = Field(default="DroidLab", max_length=120)
    achievement: str = Field(min_length=3, max_length=160)
    verification_tier: Literal["server_verified", "instructor_reviewed", "supervised_practical"] = "server_verified"


@router.post("/competitions/{cid}/certificates")
def issue_ctf_certificate(cid: str, body: IssueCertCmd, user=Depends(ctf_auth)):
    require_organizer(user)
    uid = str(uuid4())
    with database() as sql:
        sql(
            "insert into ctf_certificates values(?,?,?,?,?,?,?,?,?,1)",
            uid,
            cid,
            body.solver_key,
            body.cert_type,
            body.recipient,
            body.institution,
            body.achievement,
            body.verification_tier,
            now(),
        )
        _audit(sql, cid, user["alias"], "issue_certificate", uid, body.recipient)
    return {"uid": uid, "verify_url": f"/ctf/verify/{uid}", "pdf_url": f"/ctf/certificates/{uid}/pdf"}


@router.get("/certificates/{uid}/pdf")
def download_certificate_pdf(uid: str):
    with database() as sql:
        row = sql(
            """select c.uid, c.recipient, c.institution, c.cert_type, c.achievement, c.stamp, c.verification_tier
               from ctf_certificates c where c.uid=? and c.valid=1""",
            uid,
        ).fetchone()
        if not row:
            raise HTTPException(404, "Certificate not found or revoked")
    pdf_bytes = render_certificate_pdf(
        uid=row[0],
        recipient=row[1],
        institution=row[2],
        cert_type=row[3],
        achievement=row[4],
        issued_at=row[5],
        verification_tier=row[6],
        verify_url=f"/ctf/verify/{row[0]}",
    )
    return Response(
        pdf_bytes,
        media_type="application/pdf",
        headers={"Content-Disposition": f'attachment; filename="droidlab-cert-{uid[:8]}.pdf"'},
    )


@router.get("/verify/{uid}")
def verify_ctf_certificate(uid: str):
    with database() as sql:
        row = sql(
            """select uid, competition_id, cert_type, recipient, institution, achievement, verification_tier, stamp, valid
               from ctf_certificates where uid=?""",
            uid,
        ).fetchone()
        if not row or not row[8]:
            raise HTTPException(404, "Certificate not found or revoked")
    return {
        "uid": row[0],
        "competition_id": row[1],
        "cert_type": row[2],
        "recipient": row[3],
        "institution": row[4],
        "achievement": row[5],
        "verification_tier": row[6],
        "issued_at": row[7],
        "valid": True,
    }


@router.post("/certificates/{uid}/revoke")
def revoke_ctf_certificate(uid: str, user=Depends(ctf_auth)):
    require_organizer(user)
    with database() as sql:
        row = sql("select competition_id from ctf_certificates where uid=?", uid).fetchone()
        if not row:
            raise HTTPException(404)
        sql("update ctf_certificates set valid=0 where uid=?", uid)
        _audit(sql, row[0], user["alias"], "revoke_certificate", uid)
    return {"uid": uid, "valid": False}
