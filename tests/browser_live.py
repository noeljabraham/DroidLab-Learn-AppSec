"""Opt-in local integration test. Resets the dedicated training app."""

import os, subprocess, sys, time, socket
from apps.companion import device as d

assert d.ready()
with socket.socket() as s:
    if os.name != "nt":
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", 8765))
p = subprocess.Popen(
    [sys.executable, "-u", "-m", "apps.companion.main"],
    stdout=subprocess.PIPE,
    env=dict(os.environ, DROIDLAB_HEADLESS="1"),
)
try:
    url = p.stdout.readline().decode().strip().split()[-1]
    time.sleep(2)
    subprocess.run(
        ["node", "live.mjs"],
        cwd="apps/web",
        env=dict(os.environ, LOCAL_URL=url),
        check=True,
    )
finally:
    p.terminate()
    p.wait()
