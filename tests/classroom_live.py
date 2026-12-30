"""Run the optional instructor/student UI smoke test against disposable records."""

from pathlib import Path
import os, subprocess, tempfile, sys, time, secrets

with tempfile.TemporaryDirectory() as td:
    env = dict(
        os.environ,
        ADMIN_TOKEN=secrets.token_urlsafe(36),
        DATABASE_URL="sqlite:" + str(Path(td) / "demo.db"),
        LEARNER_ORIGINS="http://127.0.0.1:8124",
    )
    processes = []
    try:
        for command in (
            [
                "uvicorn",
                "apps.server.main:app",
                "--host",
                "127.0.0.1",
                "--port",
                "8788",
            ],
            [
                "http.server",
                "8124",
                "--bind",
                "127.0.0.1",
                "--directory",
                "apps/web/out",
            ],
        ):
            processes.append(
                subprocess.Popen(
                    [sys.executable, "-m", *command],
                    env=env,
                    stderr=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                )
            )
        time.sleep(2)
        assert all(p.poll() is None for p in processes)
        subprocess.run(["node", "classroom.mjs"], env=env, cwd="apps/web", check=True)
    finally:
        for p in processes:
            p.terminate()
            p.wait()
