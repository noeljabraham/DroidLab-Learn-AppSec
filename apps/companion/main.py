import json, secrets, sqlite3, threading, webbrowser, os, subprocess
from contextlib import closing
from datetime import datetime, timezone
from uuid import uuid4
from typing import Literal
from fastapi import (
    WebSocketDisconnect,
    FastAPI,
    Request,
    WebSocket,
    HTTPException,
    Response,
)
from fastapi.staticfiles import StaticFiles
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field
from . import device as d
from scripts.validate import read

ORIGIN = "http://127.0.0.1:8765"
TOKEN = secrets.token_urlsafe(32)
DB = d.STATE / "academy.sqlite"
LABS = {l["id"]: l for l in read()}
app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None)
lock = threading.Lock()


def init():
    with closing(sqlite3.connect(DB)) as db:
        db.executescript("""
        CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS attempts(id TEXT PRIMARY KEY,profile TEXT,lab TEXT,stamp TEXT,score INTEGER,evidence TEXT);
        CREATE TABLE IF NOT EXISTS device_session(slot INTEGER PRIMARY KEY,owner TEXT,lab TEXT);
        """)


init()


@app.middleware("http")
async def boundary(req: Request, call_next):
    if (
        req.headers.get("host") != "127.0.0.1:8765"
        or req.headers.get("origin", ORIGIN) != ORIGIN
    ):
        return Response(status_code=403)
    if req.url.path.startswith("/api/") and (
        req.headers.get("origin") != ORIGIN
        or not secrets.compare_digest(
            req.headers.get("authorization", ""), "Bearer " + TOKEN
        )
    ):
        return Response(status_code=403)
    res = await call_next(req)
    res.headers.update(
        {
            "X-Frame-Options": "DENY",
            "Referrer-Policy": "no-referrer",
            "Cache-Control": "no-store",
        }
    )
    return res


@app.websocket("/status")
async def status(ws: WebSocket):
    import asyncio

    if (
        ws.headers.get("origin") != ORIGIN
        or ws.headers.get("host") != "127.0.0.1:8765"
        or ws.headers.get("sec-websocket-protocol") != TOKEN
    ):
        return await ws.close()
    await ws.accept(subprotocol=TOKEN)
    while True:
        try:
            await ws.send_json(await asyncio.to_thread(d.ready))
        except WebSocketDisconnect:
            return
        await asyncio.sleep(5)


class Action(BaseModel):
    profile: str = Field(default="Guest", pattern=r"^[\w -]{1,40}$")
    lab: str = "LAB-001"
    data: dict | None = None
    x: float = Field(default=0, ge=0, le=1)
    y: float = Field(default=0, ge=0, le=1)
    key: Literal[
        "home",
        "back",
        "recent",
        "rotate",
        "0",
        "1",
        "2",
        "3",
        "4",
        "5",
        "6",
        "7",
        "8",
        "9",
        "+",
        "=",
    ] = "home"


def record(db, profile, lab, checks):
    score = sum(w for passed, w in zip(checks, lab["weights"], strict=True) if passed)
    row = (
        str(uuid4()),
        profile,
        lab["id"],
        datetime.now(timezone.utc).isoformat(),
        score,
        json.dumps(checks),
    )
    db.execute("insert into attempts values (?,?,?,?,?,?)", row)
    return row


def history(db, profile):
    return [
        dict(
            uid=u,
            lab=l,
            date=t,
            score=s,
            checks=json.loads(e),
            mode="Android" if l == "LAB-001" else "Android simulation",
        )
        for u, l, t, s, e in db.execute(
            "select id,lab,stamp,score,evidence from attempts where profile=? order by stamp",
            (profile,),
        )
    ]


@app.post("/api/{action}")
def handle(action: str, b: Action):
    lab = LABS.get(b.lab)
    if not lab:
        raise HTTPException(404)
    with lock, closing(sqlite3.connect(DB)) as db, db:
        try:
            if action == "load":
                row = db.execute(
                    "select data from profiles where id=?", (b.profile,)
                ).fetchone()
                return dict(
                    data=json.loads(row[0]) if row else None,
                    attempts=history(db, b.profile),
                )
            if action == "save":
                db.execute(
                    "insert or replace into profiles values (?,?)",
                    (b.profile, json.dumps(b.data)),
                )
                return {}
            if action == "delete":
                db.execute("delete from profiles where id=?", (b.profile,))
                db.execute("delete from attempts where profile=?", (b.profile,))
                db.execute("delete from device_session where owner=?", (b.profile,))
                return {}
            if action == "health":
                return d.health()
            if action in ("start", "enhanced"):
                d.boot(action == "enhanced")
            elif action == "stop":
                d.adb("emu", "kill")
            elif action == "prepare":
                d.prepare(lab)
                db.execute(
                    "insert or replace into device_session values(1,?,?)",
                    (b.profile, b.lab),
                )
            elif action in ("snapshot", "restore"):
                out = d.adb(
                    "emu",
                    "avd",
                    "snapshot",
                    "save" if action == "snapshot" else "load",
                    "DroidLabClean",
                )
                if "KO" in out:
                    raise RuntimeError(out)
                db.execute("delete from device_session")
                d.ACTIVE.write_text("")
            elif db.execute("select owner,lab from device_session").fetchone() != (
                b.profile,
                b.lab,
            ):
                raise RuntimeError("Prepare this lab for the current profile first.")
            elif action in ("check", "submit"):
                checks = d.evidence(lab)
                if action == "submit":
                    record(db, b.profile, lab, checks)
                return dict(checks=checks, attempts=history(db, b.profile))
            elif action == "launch":
                d.launch(lab)
            elif action == "settings":
                d.shell(
                    "am",
                    "start",
                    "-a",
                    "android.settings.APPLICATION_DETAILS_SETTINGS",
                    "-d",
                    "package:" + d.package(lab),
                )
            elif action == "frame":
                if not d.identity():
                    raise RuntimeError("Disconnected")
                return Response(
                    subprocess.check_output(
                        [d.ADB, "-s", d.SERIAL, "exec-out", "screencap", "-p"],
                        timeout=8,
                    ),
                    media_type="image/png",
                )
            elif action == "tap":
                import re

                w, h = map(int, re.findall(r"(\d+)x(\d+)", d.shell("wm", "size"))[-1])
                if (
                    "orientation=1"
                    in d.shell("dumpsys", "input").split("Viewport INTERNAL", 1)[-1][
                        :300
                    ]
                ):
                    w, h = h, w
                d.shell("input", "tap", str(int(b.x * w)), str(int(b.y * h)))
            elif action == "key":
                if b.key == "rotate":
                    v = d.shell("settings", "get", "system", "user_rotation")
                    d.shell("wm", "user-rotation", "lock", "0" if v == "1" else "1")
                    d.shell(
                        "settings",
                        "put",
                        "system",
                        "user_rotation",
                        "0" if v == "1" else "1",
                    )
                else:
                    d.shell(
                        "input",
                        "keyevent",
                        "KEYCODE_"
                        + {"recent": "APP_SWITCH", "+": "PLUS", "=": "EQUALS"}.get(
                            b.key, b.key.upper()
                        ),
                    )
            else:
                raise HTTPException(404)
            return {"ok": True}
        except (OSError, RuntimeError, IndexError, subprocess.SubprocessError) as e:
            return JSONResponse(
                {"detail": str(e) or "Device unavailable"}, status_code=409
            )


app.mount(
    "/", StaticFiles(directory=d.ROOT / "apps/web/out", html=True, check_dir=False)
)
if __name__ == "__main__":
    import uvicorn

    os.umask(0o077)
    import socket

    with socket.socket() as listener:
        if os.name != "nt":
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        else:
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        try:
            listener.bind(("127.0.0.1", 8765))
            listener.listen()
        except OSError as error:
            raise SystemExit(f"Cannot start the local academy on port 8765 ({error})")
        url = ORIGIN + "/#session=" + TOKEN
        print("Private launch link", url, flush=True)
        if not os.getenv("DROIDLAB_HEADLESS"):
            threading.Timer(1.5, webbrowser.open, args=[url]).start()
        uvicorn.Server(uvicorn.Config(app, access_log=False)).run(sockets=[listener])
