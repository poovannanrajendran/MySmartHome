#!/usr/bin/env python3
"""Exercise the actual loopback HTTP server against the disposable PostgreSQL."""
import json
import os
import select
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

cli, bins, socket_dir = sys.argv[1:]
token = "a" * 64
env = {
    "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
    "SMARTHOME_API_TOKEN": token,
    "SMARTHOME_API_PORT": "0",
    "PGHOST": socket_dir,
    "PGPORT": "5432",
    "PGUSER": "mysmarthome_test",
    "PGDATABASE": "postgres",
}
server = subprocess.Popen([cli, "serve"], env=env, stdout=subprocess.PIPE, text=True)


def get(base, path, auth=None):
    headers = {} if auth is None else {"Authorization": auth}
    req = urllib.request.Request(base + path, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=2) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


try:
    if not select.select([server.stdout], [], [], 5)[0]:
        raise RuntimeError("API did not announce its ephemeral loopback port")
    line = server.stdout.readline().strip()
    prefix = "listening on http://127.0.0.1:"
    if not line.startswith(prefix):
        raise RuntimeError("unexpected API startup announcement")
    base = "http://127.0.0.1:" + line.removeprefix(prefix)
    for _ in range(100):
        if server.poll() is not None:
            raise RuntimeError("API server exited during startup")
        try:
            status, _ = get(base, "/health/ready")
            if status == 200:
                break
        except (OSError, TimeoutError):
            pass
        time.sleep(0.05)
    else:
        raise RuntimeError("API did not become ready")

    assert get(base, "/health/live")[0] == 200
    assert get(base, "/health/ready")[0] == 200
    device = "00000000-0000-0000-0000-000000000091"
    path = f"/api/v1/devices/{device}/telemetry?source=simulator&limit=2"
    status, body = get(base, path)
    assert status == 401 and json.loads(body)["error"] == "unauthorized"

    status, body = get(base, path, f"Bearer {token}")
    payload = json.loads(body)
    assert status == 200 and payload["source"] == "simulator"
    assert [item["id"] for item in payload["observations"]] == ["hist-a", "hist-b"]
    assert payload["observations"][0]["power_w"] == 100
    cursor = payload["next_cursor"]
    query = urllib.parse.urlencode({
        "source": "simulator", "limit": 2,
        "cursor_time": cursor["time"], "cursor_id": cursor["id"],
    })
    status, body = get(base, f"/api/v1/devices/{device}/telemetry?{query}", f"Bearer {token}")
    payload = json.loads(body)
    assert status == 200 and [item["id"] for item in payload["observations"]] == ["hist-c", "hist-d"]
    assert payload["observations"][1]["power_w"] is None
    assert payload["next_cursor"] is None
    status, body = get(base, f"/api/v1/devices/{device}/telemetry?source=tuya_local", f"Bearer {token}")
    assert status == 200 and [x["id"] for x in json.loads(body)["observations"]] == ["hist-other-source"]
    other = "00000000-0000-0000-0000-000000000094"
    status, body = get(base, f"/api/v1/devices/{other}/telemetry?source=simulator", f"Bearer {token}")
    assert status == 200 and json.loads(body)["observations"] == []

    subprocess.run([f"{bins}/pg_ctl", "-D", f"{socket_dir}/data", "-m", "fast", "-w", "stop"], check=True, stdout=subprocess.DEVNULL)
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if get(base, "/health/ready")[0] == 503:
            break
        time.sleep(0.05)
    else:
        raise RuntimeError("readiness stayed healthy after PostgreSQL stopped")
    assert get(base, "/health/live")[0] == 200
finally:
    server.terminate()
    try:
        server.wait(timeout=5)
    except subprocess.TimeoutExpired:
        server.kill()
        server.wait()
