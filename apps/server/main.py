"""One institution per deployment. Random, revocable classroom credentials."""

import os, sqlite3, secrets, hashlib, csv, io, json
from uuid import UUID, uuid4
from pathlib import Path
from datetime import date, datetime, timezone
from typing import Literal
from contextlib import closing
from fastapi import FastAPI, HTTPException, Header, Depends, Response
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse
from pydantic import BaseModel, Field

from .db import database, now
from .flags import digest_token
from .ctf_routes import router as ctf_router

app = FastAPI(docs_url=None, redoc_url=None)
app.add_middleware(
    CORSMiddleware,
    allow_origins=os.getenv("LEARNER_ORIGINS", "http://127.0.0.1:8765").split(","),
    allow_methods=["GET", "POST"],
    allow_headers=["Authorization", "Content-Type"],
)
app.include_router(ctf_router)
ROOT = Path(__file__).resolve().parents[2]
CAT = {l["id"]: l for l in json.loads((ROOT / "apps/web/public/labs.json").read_text())}


def digest(token):
    return digest_token(token)


def auth(authorization: str = Header("")):
    if not authorization.startswith("Bearer "):
        raise HTTPException(401)
    key = authorization[7:]
    secret = os.getenv("ADMIN_TOKEN", "")
    if len(secret) >= 32 and secrets.compare_digest(digest(key), digest(secret)):
        return ("administrator", "", "admin")
    with database() as sql:
        row = sql(
            "select role,room,alias from members where token=?", digest(key)
        ).fetchone()
        if not row:
            raise HTTPException(401)
        return row


def scope(user, room):
    if user[0] != "administrator" and (user[0] != "instructor" or user[1] != room):
        raise HTTPException(403)


def require(test):
    if not test:
        raise HTTPException(422, "Invalid classroom, student or lesson")


@app.get("/")
def index():
    return FileResponse(Path(__file__).with_name("index.html"))


@app.get("/overview")
def overview(user=Depends(auth)):
    role, room, alias = user
    with database() as sql:
        if role == "student":
            return {
                "assignments": sql(
                    "select lab,due,notes from assignments where room=?", room
                ).fetchall(),
                "reviews": sql(
                    "select lab,score,notes from reviews where room=? and alias=?",
                    room,
                    alias,
                ).fetchall(),
                "certificates": sql(
                    "select uid,scope,stamp from certificates where room=? and alias=? and valid=1",
                    room,
                    alias,
                ).fetchall(),
            }
        rooms = (
            [r[0] for r in sql("select distinct room from members order by room")]
            if role == "administrator"
            else [room]
        )
        return dict(
            role=role,
            rooms=rooms,
            institution=os.getenv("INSTITUTION", "DroidLab"),
            courses={k: v["module"] + " / " + v["title"] for k, v in CAT.items()},
            version=CAT["LAB-001"]["version"],
            health="Database online",
        )


class Command(BaseModel):
    action: Literal[
        "create",
        "enroll",
        "revoke",
        "assign",
        "module",
        "withdraw",
        "grade",
        "issue",
        "invalidate",
    ]
    room: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9 _-]{0,48}$")
    alias: str = Field(default="", pattern=r"^([A-Za-z0-9][A-Za-z0-9 _-]{0,39})?$")
    lab: str = ""
    due: date | None = None
    score: int = Field(default=0, ge=0, le=100)
    notes: str = Field(default="", max_length=1200)
    certificate: str = ""


@app.post("/manage")
def manage(c: Command, user=Depends(auth)):
    a, r, n, l = c.action, c.room, c.alias, c.lab
    scope(user, r)
    response = {}
    with database() as sql:
        members = dict(sql("select alias,role from members where room=?", r).fetchall())
        if a == "create":
            if user[0] != "administrator":
                raise HTTPException(403)
            require(not members)
        else:
            require(members)
        if a in ("create", "enroll"):
            require(n and n not in members)
            token = secrets.token_urlsafe(32)
            sql(
                "insert into members values(?,?,?,?)",
                digest(token),
                "instructor" if a == "create" else "student",
                r,
                n,
            )
            response["credential"] = token
        elif a == "revoke":
            require(
                n in members and (members[n] == "student" or user[0] == "administrator")
            )
            sql(
                "update members set token=? where room=? and alias=?",
                digest(secrets.token_hex(32)),
                r,
                n,
            )
        elif a in ("assign", "module", "withdraw"):
            require(l in CAT)
            targets = (
                [k for k, v in CAT.items() if v["module"] == CAT[l]["module"]]
                if a == "module"
                else [l]
            )
            for target in targets:
                sql("delete from assignments where room=? and lab=?", r, target)
                if a != "withdraw":
                    require(c.due)
                    sql(
                        "insert into assignments values(?,?,?,?)",
                        r,
                        target,
                        str(c.due),
                        c.notes,
                    )
        elif a == "grade":
            require(l in CAT and members.get(n) == "student" and c.notes.strip())
            sql(
                "insert into reviews values(?,?,?,?,?) on conflict(room,alias,lab) do update set score=excluded.score,notes=excluded.notes",
                r,
                n,
                l,
                c.score,
                c.notes,
            )
        elif a == "issue":
            require(members.get(n) == "student" and l in CAT)
            needed = {k for k, v in CAT.items() if v["module"] == CAT[l]["module"]}
            approved = {
                x[0]
                for x in sql(
                    "select lab from reviews where room=? and alias=? and score=100",
                    r,
                    n,
                )
            }
            require(needed <= approved)
            response["id"] = str(uuid4())
            sql(
                "insert into certificates values(?,?,?,?,?,1)",
                response["id"],
                r,
                n,
                CAT[l]["module"],
                now(),
            )
        elif a == "invalidate":
            sql(
                "update certificates set valid=0 where room=? and uid=?",
                r,
                c.certificate,
            )
        sql(
            "insert into audit values(?,?,?,?,?)",
            r,
            user[2],
            a,
            json.dumps(c.model_dump(mode="json")),
            now(),
        )
    return response


class Event(BaseModel):
    uid: UUID
    lab: str
    score: int = Field(ge=0, le=100)
    mode: Literal[
        "Android", "Android simulation", "Browser simulation", "Imported", "Report"
    ]
    report: str = Field(default="", max_length=10000)


@app.post("/sync")
def sync(events: list[Event], user=Depends(auth)):
    role, r, n = user
    if role != "student":
        raise HTTPException(403)
    require(len(events) <= 200)
    with database() as sql:
        for e in events:
            require(e.lab in CAT)
            require(
                (e.mode == "Report" and bool(e.report.strip()) and e.score == 0)
                or (e.mode != "Report" and not e.report)
            )
            require(
                e.score
                in (range(0, 101, 20) if e.lab == "LAB-001" else (0, 40, 60, 100))
            )
            require(e.mode != "Android" or e.lab == "LAB-001")
            values = (r, n, e.lab, e.score, e.mode, e.report)
            sql(
                "insert into events values(?,?,?,?,?,?,?,?) on conflict(uid) do nothing",
                str(e.uid),
                *values,
                now(),
            )
            if (
                tuple(
                    sql(
                        "select room,alias,lab,score,source,report from events where uid=?",
                        str(e.uid),
                    ).fetchone()
                )
                != values
            ):
                raise HTTPException(409, "Conflicting attempt. Original preserved.")
    return {"accepted": len(events)}


@app.get("/report")
def report(room: str, user=Depends(auth)):
    scope(user, room)
    with database() as sql:
        return {
            key: sql(
                "select " + cols + " from " + key + " where room=?", room
            ).fetchall()
            for key, cols in [
                ("members", "alias,role"),
                ("assignments", "lab,due,notes"),
                ("events", "alias,lab,score,source,report,stamp"),
                ("reviews", "alias,lab,score,notes"),
                ("certificates", "uid,alias,scope,stamp,valid"),
                ("audit", "actor,action,target,stamp"),
            ]
        }


@app.get("/csv")
def export(room: str, user=Depends(auth)):
    data = io.StringIO()
    writer = csv.writer(data)
    writer.writerow(["Student", "Lab", "Score", "Local source", "Received"])
    for n, l, s, src, _, t in report(room, user)["events"]:
        writer.writerow([n, l, s, src, t])
    return Response(data.getvalue(), media_type="text/csv")


@app.get("/verify/{uid}")
def verify(uid: UUID):
    with database() as sql:
        row = sql(
            "select scope,stamp from certificates where uid=? and valid=1", str(uid)
        ).fetchone()
        if not row:
            raise HTTPException(404)
        return {
            "module": row[0],
            "issued": row[1],
            "type": "Instructor-reviewed course completion",
        }
