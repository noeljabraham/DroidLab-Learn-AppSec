"""Exercise the local launch and stop scripts without disclosing the bootstrap URL."""

import os, subprocess, time, httpx

p = subprocess.Popen(
    ["./start.sh"],
    env=dict(os.environ, DROIDLAB_HEADLESS="1", PYTHONUNBUFFERED="1"),
    stdout=subprocess.PIPE,
)
try:
    line = p.stdout.readline().decode()
    assert "#session=" in line
    token = line.strip().split("#session=")[1]
    origin = "http://127.0.0.1:8765"
    for i in range(50):
        try:
            with httpx.Client(base_url=origin, trust_env=False, timeout=20) as client:
                assert client.get("/").is_success
                assert client.post("/api/load", json={}).status_code == 403
                r = client.post(
                    "/api/health",
                    json={},
                    headers={"Origin": origin, "Authorization": "Bearer " + token},
                )
                assert r.is_success and "images" in r.json()
                break
        except httpx.ConnectError:
            time.sleep(0.2)
    else:
        raise RuntimeError("No companion")
finally:
    if p.poll() is None:
        subprocess.run(["./stop.sh"], check=True)
    p.wait(20)
print("Launch, authenticated health and stop passed")
