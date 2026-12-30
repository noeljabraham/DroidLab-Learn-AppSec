import os
from apps.server.main import app
from fastapi.testclient import TestClient
from uuid import uuid4


def test_classroom(tmp_path, monkeypatch):
    if os.getenv("TEST_POSTGRES"):
        import pgserver

        server = pgserver.get_server(tmp_path / "pg")
        monkeypatch.setenv("DATABASE_URL", server.get_uri())
    else:
        monkeypatch.setenv("DATABASE_URL", "sqlite:" + str(tmp_path / "classroom"))
    admin = "a" * 40
    monkeypatch.setenv("ADMIN_TOKEN", admin)
    c = TestClient(app)

    def auth(key):
        return {"authorization": "Bearer " + key}

    def manage(key, action, room="A", alias="Student", **kwargs):
        return c.post(
            "/manage",
            json=dict(room=room, action=action, alias=alias, **kwargs),
            headers=auth(key),
        )

    assert c.get("/overview").status_code == 401
    teacher = manage(admin, "create", alias="Tutor").json()["credential"]
    other = manage(admin, "create", room="B", alias="Tutor2").json()["credential"]
    student = manage(teacher, "enroll").json()["credential"]
    assert manage(other, "enroll").status_code == 403
    assert manage(student, "enroll").status_code == 403
    assert manage(teacher, "create", room="C").status_code == 403
    assert c.get("/report?room=A", headers=auth(other)).status_code == 403
    assert manage(teacher, "assign", lab="LAB-001", due="2027-01-01").is_success
    assert c.get("/overview", headers=auth(student)).json()["assignments"]
    assert manage(teacher, "module", lab="LAB-001", due="2027-02-01").is_success
    assert len(c.get("/overview", headers=auth(student)).json()["assignments"]) == 10
    event = dict(uid=str(uuid4()), score=80, lab="LAB-001", mode="Android")
    for _ in range(2):
        assert c.post("/sync", headers=auth(student), json=[event]).is_success
    assert (
        c.post(
            "/sync", headers=auth(student), json=[dict(event, score=100)]
        ).status_code
        == 409
    )
    assert manage(teacher, "issue", lab="LAB-001").status_code == 422
    for n in [1, *range(12, 21)]:
        assert manage(
            teacher, "grade", lab=f"LAB-{n:03}", score=100, notes="Supervised"
        ).is_success
    result = c.get("/report?room=A", headers=auth(teacher)).json()
    assert len(result["events"]) == 1 and result["events"][0][2] == 80
    assert len(result["reviews"]) == 10 and len(result["audit"]) >= 10
    uid = manage(teacher, "issue", lab="LAB-001").json()["id"]
    assert c.get("/verify/" + uid).is_success
    assert manage(teacher, "invalidate", certificate=uid).is_success
    assert c.get("/verify/" + uid).status_code == 404
    assert manage(teacher, "revoke").is_success
    assert c.get("/overview", headers=auth(student)).status_code == 401
