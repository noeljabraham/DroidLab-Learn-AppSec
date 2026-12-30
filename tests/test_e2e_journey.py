"""End-to-end 14-step competition journey test."""

import os
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

from apps.server.flags import generate_competition_flag
from apps.server.main import app


@pytest.fixture()
def e2e_client(tmp_path: Path):
    db_file = tmp_path / "e2e.sqlite"
    old_db = os.environ.get("DATABASE_URL")
    old_admin = os.environ.get("ADMIN_TOKEN")
    old_secret = os.environ.get("CTF_FLAG_SECRET")

    os.environ["DATABASE_URL"] = f"sqlite:{db_file}"
    os.environ["ADMIN_TOKEN"] = "x" * 32
    os.environ["CTF_FLAG_SECRET"] = "y" * 32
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


def test_full_14_step_competition_journey(e2e_client: TestClient):
    admin_h = {"Authorization": "Bearer " + "x" * 32}

    # 1. Administrator creates an instructor
    cr = e2e_client.post(
        "/manage",
        headers=admin_h,
        json={"action": "create", "room": "SEC-401", "alias": "ProfAda"},
    )
    assert cr.status_code == 200
    inst_h = {"Authorization": f"Bearer {cr.json()['credential']}"}

    # 2. Instructor creates a team competition
    comp = e2e_client.post(
        "/ctf/competitions",
        headers=inst_h,
        json={
            "name": "SEC-401 Spring Cup",
            "institution": "State College",
            "mode": "team",
            "scoring_mode": "dynamic",
            "min_team_size": 2,
            "max_team_size": 4,
            "first_blood_bonus": 25,
        },
    )
    assert comp.status_code == 200
    cid = comp.json()["id"]

    # 3. Instructor assigns challenges
    assign = e2e_client.post(
        f"/ctf/competitions/{cid}/challenges",
        headers=inst_h,
        json=[
            {"challenge_id": "CTF-002", "points": 100, "order_idx": 1},
            {"challenge_id": "CTF-004", "points": 200, "order_idx": 2},
        ],
    )
    assert assign.status_code == 200 and assign.json()["assigned"] == 2

    # 4. Students join the competition
    s1 = e2e_client.post(f"/ctf/competitions/{cid}/register", json={"alias": "S1", "institution": "State College"}).json()
    s2 = e2e_client.post(f"/ctf/competitions/{cid}/register", json={"alias": "S2", "institution": "State College"}).json()
    h1 = {"Authorization": f"Bearer {s1['credential']}"}
    h2 = {"Authorization": f"Bearer {s2['credential']}"}

    # 5. Students create/join team
    t = e2e_client.post(f"/ctf/competitions/{cid}/teams", headers=h1, json={"action": "create", "name": "KernelGuard", "institution": "State College"}).json()
    tid = t["team_id"]
    assert e2e_client.post(f"/ctf/competitions/{cid}/teams", headers=h2, json={"action": "join", "invite_code": t["invite_code"]}).status_code == 200

    # 6. Competition starts
    assert e2e_client.post(f"/ctf/competitions/{cid}/lifecycle", headers=inst_h, json={"action": "start"}).json()["status"] == "running"

    # 7. Student submits incorrect flag
    w = e2e_client.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": "DROIDLAB{bad}"}).json()
    assert w["accepted"] is False

    # 8. Student requests hint
    hint = e2e_client.post(f"/ctf/competitions/{cid}/hints/CTF-002/0", headers=h1)
    assert hint.status_code == 200 and hint.json()["cost"] == 10

    # 9. Students complete challenges
    f2 = generate_competition_flag(cid, "CTF-002", tid)
    f4 = generate_competition_flag(cid, "CTF-004", tid)
    assert e2e_client.post(f"/ctf/competitions/{cid}/submit", headers=h1, json={"challenge_id": "CTF-002", "flag": f2}).json()["accepted"] is True
    assert e2e_client.post(f"/ctf/competitions/{cid}/submit", headers=h2, json={"challenge_id": "CTF-004", "flag": f4}).json()["accepted"] is True

    # 10. Scoreboard updates
    sb = e2e_client.get(f"/ctf/competitions/{cid}/scoreboard").json()["scoreboard"]
    assert len(sb) == 1
    assert sb[0]["display_name"] == "KernelGuard"
    assert sb[0]["solves"] == 2
    assert sb[0]["first_bloods"] == 2

    # 11. Competition ends & 12. Results finalized
    assert e2e_client.post(f"/ctf/competitions/{cid}/lifecycle", headers=inst_h, json={"action": "end"}).json()["status"] == "ended"

    # 13. Certificates issued & verified
    cert = e2e_client.post(
        f"/ctf/competitions/{cid}/certificates",
        headers=inst_h,
        json={
            "solver_key": tid,
            "cert_type": "First place",
            "recipient": "KernelGuard",
            "institution": "State College",
            "achievement": "SEC-401 Spring Cup",
        },
    )
    assert cert.status_code == 200
    uid = cert.json()["uid"]
    assert e2e_client.get(f"/ctf/verify/{uid}").json()["valid"] is True

    # 14. Instructor exports results
    csv_out = e2e_client.get(f"/ctf/competitions/{cid}/export?format=csv", headers=inst_h)
    assert csv_out.status_code == 200 and "KernelGuard" in csv_out.text
