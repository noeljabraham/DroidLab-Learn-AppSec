"""Automated tests for the DroidLab CTF & Competition Engine."""

import concurrent.futures
import os
import tempfile
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

from apps.server.flags import generate_competition_flag, issue_completion_token
from apps.server.main import app


@pytest.fixture()
def ctf_env(tmp_path: Path):
    db_file = tmp_path / "ctf_test.sqlite"
    old_db = os.environ.get("DATABASE_URL")
    old_admin = os.environ.get("ADMIN_TOKEN")
    old_secret = os.environ.get("CTF_FLAG_SECRET")

    os.environ["DATABASE_URL"] = f"sqlite:{db_file}"
    os.environ["ADMIN_TOKEN"] = "a" * 32
    os.environ["CTF_FLAG_SECRET"] = "b" * 32
    try:
        yield TestClient(app)
    finally:
        if old_db is None:
            os.environ.pop("DATABASE_URL", None)
        else:
            os.environ["DATABASE_URL"] = old_db
        if old_admin is None:
            os.environ.pop("ADMIN_TOKEN", None)
        else:
            os.environ["ADMIN_TOKEN"] = old_admin
        if old_secret is None:
            os.environ.pop("CTF_FLAG_SECRET", None)
        else:
            os.environ["CTF_FLAG_SECRET"] = old_secret


def _admin_headers():
    return {"Authorization": "Bearer " + "a" * 32}


def test_public_challenges_strip_solutions(ctf_env: TestClient):
    res = ctf_env.get("/ctf/challenges")
    assert res.status_code == 200
    chals = res.json()["challenges"]
    assert len(chals) >= 8
    ids = {c["id"] for c in chals}
    assert {f"CTF-00{i}" for i in range(1, 9)} <= ids
    for c in chals:
        assert "reference_solution" not in c["assessment"]
        assert "static_flag" not in c["assessment"]


def test_individual_competition_lifecycle_flags_hints_scoring_certs(ctf_env: TestClient):
    # 1. Create competition from Template A
    res = ctf_env.post(
        "/ctf/competitions",
        headers=_admin_headers(),
        json={
            "name": "Autumn Academy CTF",
            "institution": "Example University",
            "template_id": "beginner-ctf",
            "invite_code": "JOIN2026",
        },
    )
    assert res.status_code == 200
    cid = res.json()["id"]

    # 2. Register two participants
    bad_reg = ctf_env.post(f"/ctf/competitions/{cid}/register", json={"alias": "Alice", "invite_code": "WRONG"})
    assert bad_reg.status_code == 403

    r1 = ctf_env.post(
        f"/ctf/competitions/{cid}/register",
        json={"alias": "Alice", "institution": "Example University", "invite_code": "JOIN2026"},
    )
    r2 = ctf_env.post(
        f"/ctf/competitions/{cid}/register",
        json={"alias": "Bob", "institution": "Example University", "invite_code": "JOIN2026"},
    )
    assert r1.status_code == 200 and r2.status_code == 200
    p1_id, p1_tok = r1.json()["participant_id"], r1.json()["credential"]
    p2_id, p2_tok = r2.json()["participant_id"], r2.json()["credential"]
    h1 = {"Authorization": f"Bearer {p1_tok}"}
    h2 = {"Authorization": f"Bearer {p2_tok}"}

    # Cannot submit before start
    pre = ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": "DROIDLAB{x}"})
    assert pre.status_code == 403

    # 3. Start competition
    assert ctf_env.post(f"/ctf/competitions/{cid}/lifecycle", headers=_admin_headers(), json={"action": "start"}).status_code == 200

    # 4. Submit incorrect flag
    wrong = ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": "DROIDLAB{wrong}"})
    assert wrong.status_code == 200
    assert wrong.json()["accepted"] is False

    # 5. Unlock hint 0 on CTF-002 (cost 10)
    hint = ctf_env.post(f"/ctf/competitions/{cid}/hints/CTF-002/0", headers=h1)
    assert hint.status_code == 200
    assert hint.json()["cost"] == 10
    assert "cache/drafts" in hint.json()["text"]

    # 6. Cross-participant flag rejection (Bob's flag rejected for Alice)
    bob_flag = generate_competition_flag(cid, "CTF-002", p2_id)
    cross = ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": bob_flag})
    assert cross.status_code == 200
    assert cross.json()["accepted"] is False

    # 7. Alice submits her valid flag -> First Blood!
    alice_flag = generate_competition_flag(cid, "CTF-002", p1_id)
    ok1 = ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": alice_flag})
    assert ok1.status_code == 200
    assert ok1.json()["accepted"] is True
    assert ok1.json()["is_first_blood"] is True
    assert ok1.json()["points_awarded"] == 100

    # 8. Duplicate submission awards 0
    dup = ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": alice_flag})
    assert dup.status_code == 200
    assert dup.json()["duplicate"] is True
    assert dup.json()["points_awarded"] == 0

    # 9. Bob submits completion token for CTF-001
    tok1 = issue_completion_token(cid, "CTF-001", p2_id, "local_machine_verified")
    ok2 = ctf_env.post(
        f"/ctf/competitions/{cid}/submit",
        headers=h2,
        json={"challenge_id": "CTF-001", "flag": tok1, "classification": "local_machine_verified"},
    )
    assert ok2.status_code == 200 and ok2.json()["accepted"] is True

    # 10. Check scoreboard: Alice = 100 + 15 (FB) + 50 (cat) - 10 (hint) = 155; Bob = 100 + 15 (FB) + 50 (cat) = 165
    sb = ctf_env.get(f"/ctf/competitions/{cid}/scoreboard").json()["scoreboard"]
    assert sb[0]["display_name"] == "Bob" and sb[0]["score"] == 165
    assert sb[1]["display_name"] == "Alice" and sb[1]["score"] == 155

    # 11. Pause & resume
    assert ctf_env.post(f"/ctf/competitions/{cid}/lifecycle", headers=_admin_headers(), json={"action": "pause"}).json()["status"] == "paused"
    paused_sub = ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h2, json={"challenge_id": "CTF-003", "flag": "DROIDLAB{x}"})
    assert paused_sub.status_code == 403
    assert ctf_env.post(f"/ctf/competitions/{cid}/lifecycle", headers=_admin_headers(), json={"action": "resume"}).json()["status"] == "running"

    # 12. Freeze scoreboard: organizer sees post-freeze solves, public sees frozen
    assert ctf_env.post(f"/ctf/competitions/{cid}/lifecycle", headers=_admin_headers(), json={"action": "freeze"}).json()["frozen"] is True
    alice_flag3 = generate_competition_flag(cid, "CTF-003", p1_id)
    ctf_env.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-003", "flag": alice_flag3})
    pub_sb = ctf_env.get(f"/ctf/competitions/{cid}/scoreboard").json()["scoreboard"]
    org_sb = ctf_env.get(f"/ctf/competitions/{cid}/scoreboard", headers=_admin_headers()).json()["scoreboard"]
    assert pub_sb[0]["display_name"] == "Bob"
    assert org_sb[0]["display_name"] == "Alice"

    # 13. Issue PDF certificate, verify, and revoke
    cert = ctf_env.post(
        f"/ctf/competitions/{cid}/certificates",
        headers=_admin_headers(),
        json={
            "solver_key": p2_id,
            "cert_type": "First place",
            "recipient": "Bob",
            "institution": "Example University",
            "achievement": "Autumn Academy CTF",
        },
    )
    assert cert.status_code == 200
    uid = cert.json()["uid"]
    pdf_res = ctf_env.get(f"/ctf/certificates/{uid}/pdf")
    assert pdf_res.status_code == 200
    assert pdf_res.headers["content-type"] == "application/pdf"
    assert pdf_res.content.startswith(b"%PDF-1.4")

    ver = ctf_env.get(f"/ctf/verify/{uid}")
    assert ver.status_code == 200 and ver.json()["valid"] is True

    rev = ctf_env.post(f"/ctf/certificates/{uid}/revoke", headers=_admin_headers())
    assert rev.status_code == 200 and rev.json()["valid"] is False
    assert ctf_env.get(f"/ctf/verify/{uid}").status_code == 404

    # 14. Export CSV
    csv_res = ctf_env.get(f"/ctf/competitions/{cid}/export?format=csv", headers=_admin_headers())
    assert csv_res.status_code == 200
    assert "Alice" in csv_res.text and "Bob" in csv_res.text


def test_teams_dynamic_scoring_and_concurrent_submissions(ctf_env: TestClient):
    res = ctf_env.post(
        "/ctf/competitions",
        headers=_admin_headers(),
        json={"name": "College Team CTF", "template_id": "college-ctf"},
    )
    cid = res.json()["id"]
    ctf_env.post(f"/ctf/competitions/{cid}/lifecycle", headers=_admin_headers(), json={"action": "start"})

    p1 = ctf_env.post(f"/ctf/competitions/{cid}/register", json={"alias": "CaptainA"}).json()
    p2 = ctf_env.post(f"/ctf/competitions/{cid}/register", json={"alias": "MemberB"}).json()
    p3 = ctf_env.post(f"/ctf/competitions/{cid}/register", json={"alias": "SoloC"}).json()
    h1 = {"Authorization": f"Bearer {p1['credential']}"}
    h2 = {"Authorization": f"Bearer {p2['credential']}"}
    h3 = {"Authorization": f"Bearer {p3['credential']}"}

    t1 = ctf_env.post(f"/ctf/competitions/{cid}/teams", headers=h1, json={"action": "create", "name": "BlueShield"}).json()
    inv = t1["invite_code"]
    tid = t1["team_id"]
    assert ctf_env.post(f"/ctf/competitions/{cid}/teams", headers=h2, json={"action": "join", "invite_code": inv}).status_code == 200
    # Prevent joining second team
    assert ctf_env.post(f"/ctf/competitions/{cid}/teams", headers=h2, json={"action": "create", "name": "OtherTeam"}).status_code == 409

    # Concurrent submissions of the same team flag must only award points once
    team_flag = generate_competition_flag(cid, "CTF-004", tid)

    def submit_once(headers):
        return ctf_env.post(
            f"/ctf/competitions/{cid}/submit",
            headers=headers,
            json={"challenge_id": "CTF-004", "flag": team_flag},
        ).json()

    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(submit_once, [h1, h2, h1, h2]))

    total_awarded = sum(r["points_awarded"] for r in results)
    assert total_awarded == 200
    assert sum(1 for r in results if r["is_first_blood"]) == 1

    # Evidence-based submission for SoloC's team
    t2 = ctf_env.post(f"/ctf/competitions/{cid}/teams", headers=h3, json={"action": "create", "name": "CyberOwls"}).json()
    ev_res = ctf_env.post(
        f"/ctf/competitions/{cid}/submit",
        headers=h3,
        json={
            "challenge_id": "CTF-006",
            "classification": "browser_simulation",
            "evidence": {
                "correlated_alerts": ["AL-102", "AL-104", "AL-106"],
                "severity": "High",
                "containment": "quarantine_and_revoke",
            },
        },
    )
    assert ev_res.status_code == 200 and ev_res.json()["accepted"] is True
    assert t2["team_id"] != tid
