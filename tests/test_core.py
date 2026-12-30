from copy import deepcopy
from fastapi.testclient import TestClient
import pytest
from apps.companion import main as m, device as d
from scripts.validate import validate


@pytest.fixture
def client(tmp_path, monkeypatch):
    monkeypatch.setattr(m, "DB", tmp_path / "test.sqlite")
    m.init()
    return TestClient(
        m.app,
        base_url=m.ORIGIN,
        headers={"origin": m.ORIGIN, "authorization": "Bearer " + m.TOKEN},
    )


def test_boundary(client):
    for headers in [
        {"origin": "https://example.org"},
        {"authorization": "x"},
        {"host": "example.org"},
    ]:
        assert client.post("/api/load", json={}, headers=headers).status_code == 403
    assert client.post("/api/load", json={}).json()["attempts"] == []
    assert client.post("/api/key", json={"key": "arbitrary"}).status_code == 422


def test_persistence_and_scoring(client, monkeypatch):
    monkeypatch.setattr(d, "prepare", lambda _: None)
    assert client.post("/api/prepare", json={}).is_success
    assert client.post("/api/submit", json={"profile": "Other"}).status_code == 409
    for i in [0, 2, 4, 5, 5]:
        monkeypatch.setattr(d, "evidence", lambda _: [j < i for j in range(5)])
        r = client.post("/api/submit", json={}).json()
        assert r["attempts"][-1]["score"] == 20 * i
    client.post("/api/save", json={"data": {"path": "one"}})
    m.init()
    data = client.post("/api/load", json={}).json()
    assert data["data"]["path"] == "one"
    assert max(a["score"] for a in data["attempts"]) == 100
    assert len(data["attempts"]) == 5
    client.post("/api/delete", json={})
    assert not client.post("/api/load", json={}).json()["attempts"]


def test_unrelated(monkeypatch):
    calls = []

    def other(*args, **kw):
        calls.append(args)
        return "Personal_Phone"

    monkeypatch.setattr(d, "run", other)
    with pytest.raises(RuntimeError):
        d.shell("getprop", "sys.boot_completed")
    assert len(calls) == 1 and calls[0][2:] == ("emulator-5680", "emu", "avd", "name")


def test_content():
    records = list(m.LABS.values())
    assert len(records) >= 120
    assert len(set(x["module"] for x in records)) >= 12
    for key, value in [
        ("id", "LAB-002"),
        ("requires", ["LAB-9999"]),
        ("check", "exec"),
        ("command", "unauthorized"),
        ("app", "External"),
        ("theory", ""),
        ("weights", [42]),
        ("refs", ["javascript:alert()"] * 2),
    ]:
        broken = deepcopy(records)
        broken[0][key] = value
        with pytest.raises(ValueError):
            validate(broken)


def test_author_template():
    import json

    template = json.loads((d.ROOT / "curriculum/template/lab.json").read_text())
    assert validate([template]) == [template]
    template["fixture"]["options"] = []
    with pytest.raises(ValueError):
        validate([template])


def test_same_name_wrong_path(tmp_path, monkeypatch):
    monkeypatch.setattr(d, "AVD", tmp_path)
    (tmp_path / (d.NAME + ".ini")).touch()
    monkeypatch.setattr(
        d,
        "run",
        lambda *args, **kwargs: d.NAME if args[-1] == "name" else "/another/AVD",
    )
    assert not d.identity()


def test_tampered_apk_rejected_before_boot(tmp_path, monkeypatch):
    file = tmp_path / "demo.apk"
    file.write_bytes(b"original")
    monkeypatch.setattr(d, "STATE", tmp_path)
    monkeypatch.setattr(d, "apk", lambda app: file)
    monkeypatch.setattr(
        d, "boot", lambda: pytest.fail("Unverified APK reached emulator")
    )
    d.seal()
    file.write_bytes(b"changed")
    with pytest.raises(RuntimeError):
        d.prepare(m.LABS["LAB-001"])
