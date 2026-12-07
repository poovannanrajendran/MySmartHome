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

    session_path = f"/api/v1/charging/sessions?device_id={device}&source=simulator"
    assert get(base, session_path)[0] == 401
    status, body = get(base, session_path, f"Bearer {token}")
    assert status == 404 and json.loads(body)["error"] == "projection_unbuilt"
    for scope in (device, "00000000-0000-0000-0000-000000000052", "00000000-0000-0000-0000-000000000051"):
        subprocess.run([cli, "session", "refresh", scope, "simulator"], env=env, check=True, stdout=subprocess.DEVNULL)
    status, body = get(base, session_path, f"Bearer {token}")
    payload = json.loads(body)
    assert status == 200 and not payload["stale"] and len(payload["sessions"]) == 1
    assert payload["sessions"][0]["measured_wh"] is None
    assert payload["sessions"][0]["measured_coverage"] == "unknown"
    completion_path = "/api/v1/charging/sessions?device_id=00000000-0000-0000-0000-000000000920&source=simulator"
    status, body = get(base, completion_path, f"Bearer {token}")
    completed = json.loads(body)["sessions"][0]
    assert status == 200 and completed["state"] == "completed"
    assert completed["completion_observed_at"] == "2026-01-01T00:02:00.000000Z"
    assert completed["end"] is None and completed["offline_observed_at"] is None
    assert completed["estimated_wh"] == "60.000000" and completed["measured_wh"] == "120.000000"
    counter_path = "/api/v1/charging/sessions?device_id=00000000-0000-0000-0000-000000000910&source=simulator"
    status, body = get(base, counter_path, f"Bearer {token}")
    counter_sessions = json.loads(body)["sessions"]
    assert status == 200 and counter_sessions[0]["measured_wh"] == "0.500000"
    assert counter_sessions[0]["measured_coverage"] == "partial"
    assert counter_sessions[0]["estimated_wh"] is None and counter_sessions[0]["end"] is None
    assert counter_sessions[1]["measured_wh"] == "0.010000"
    assert counter_sessions[1]["measured_coverage"] == "complete"
    assert payload["sessions"][0]["state"] == "waiting"
    status, body = get(base, "/api/v1/charging/sessions?device_id=00000000-0000-0000-0000-000000000052&source=simulator", f"Bearer {token}")
    session = json.loads(body)["sessions"][0]
    assert status == 200 and session["estimated_wh"] == "50.000000"
    assert session["measured_wh"] is None and session["missing_power"] and session["gap_exceeded"]
    status, body = get(base, "/api/v1/charging/sessions?device_id=00000000-0000-0000-0000-000000000051&source=simulator", f"Bearer {token}")
    assert status == 200 and json.loads(body)["sessions"][0]["state"] == "interrupted"
    # Pagination remains stable until an explicit refresh; late input marks stale.
    paged = "00000000-0000-0000-0000-000000000097"
    def ingest(identifier, stamp, state, power):
        return subprocess.run([cli, "observation", "ingest", paged, "simulator", identifier, stamp, state, power], env=env, check=True, stdout=subprocess.PIPE, text=True).stdout
    ingest("one", "2026-01-01T00:00:00Z", "charging", "100")
    ingest("off", "2026-01-01T00:01:00Z", "offline", "missing")
    ingest("two", "2026-01-01T00:02:00Z", "charging", "200")
    subprocess.run([cli, "session", "refresh", paged, "simulator"], env=env, check=True, stdout=subprocess.DEVNULL)
    paged_path = f"/api/v1/charging/sessions?device_id={paged}&source=simulator&limit=1"
    status, body = get(base, paged_path, f"Bearer {token}")
    first = json.loads(body)
    assert status == 200 and [x["id"] for x in first["sessions"]] == ["one"] and not first["stale"]
    cursor = first["next_cursor"]
    suffix = urllib.parse.urlencode({"cursor_time": cursor["time"], "cursor_id": cursor["id"], "cursor_generation": cursor["generation"]})
    status, body = get(base, paged_path + "&" + suffix, f"Bearer {token}")
    assert status == 200 and [x["id"] for x in json.loads(body)["sessions"]] == ["two"]
    assert ingest("two", "2026-01-01T00:02:00Z", "charging", "200").strip() == "duplicate"
    assert not json.loads(get(base, paged_path, f"Bearer {token}")[1])["stale"]
    ingest("late", "2026-01-01T00:00:30Z", "charging", "100")
    assert json.loads(get(base, paged_path, f"Bearer {token}")[1])["stale"]
    subprocess.run([cli, "session", "refresh", paged, "simulator"], env=env, check=True, stdout=subprocess.DEVNULL)
    status, body = get(base, paged_path + "&" + suffix, f"Bearer {token}")
    assert status == 409 and json.loads(body)["error"] == "projection_changed"
    status, body = get(base, paged_path, f"Bearer {token}")
    assert status == 200 and not json.loads(body)["stale"] and json.loads(body)["sessions"][0]["estimated_wh"] == "0.833333"
    before = json.loads(body)
    subprocess.run([f"{bins}/psql", "-X", "-w", "-h", socket_dir, "-U", "mysmarthome_test", "-d", "postgres", "-v", "ON_ERROR_STOP=1", "-c", "INSERT INTO mysmarthome.observations (device_id,source,observation_id,observed_at,state,power_w) SELECT '00000000-0000-0000-0000-000000000097','simulator','extra-' || n,'2026-02-01T00:00:00Z'::timestamptz + n * interval '1 second',CASE WHEN n%2=1 THEN 'charging' ELSE 'offline' END,CASE WHEN n%2=1 THEN 1000 ELSE NULL END FROM generate_series(1,2002) n"], check=True, stdout=subprocess.DEVNULL)
    ingest("late-again", "2025-12-31T23:59:00Z", "charging", "100")
    failed = subprocess.run([cli, "session", "refresh", paged, "simulator"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    assert failed.returncode != 0
    status, body = get(base, paged_path, f"Bearer {token}")
    preserved = json.loads(body)
    assert status == 200 and preserved["stale"] and preserved["sessions"] == before["sessions"] and preserved["next_cursor"] == before["next_cursor"]
    query = urllib.parse.urlencode({"source": "simulator", "from": "2026-06-01T00:01:00Z", "to": "2026-06-01T00:02:00Z"})
    status, body = get(base, f"/api/v1/devices/{device}/telemetry?{query}", f"Bearer {token}")
    assert status == 200 and [x["id"] for x in json.loads(body)["observations"]] == ["hist-d"]

    query = urllib.parse.urlencode({"source": "simulator", "from": "2026-06-01T00:00:00Z", "to": "2026-06-01T00:01:00Z", "limit": 2})
    status, body = get(base, f"/api/v1/devices/{device}/telemetry?{query}", f"Bearer {token}")
    page = json.loads(body)
    assert status == 200 and [x["id"] for x in page["observations"]] == ["hist-a", "hist-b"]
    query = urllib.parse.urlencode({"source": "simulator", "from": "2026-06-01T00:00:00Z", "to": "2026-06-01T00:01:00Z", "limit": 2, "cursor_time": page["next_cursor"]["time"], "cursor_id": page["next_cursor"]["id"]})
    status, body = get(base, f"/api/v1/devices/{device}/telemetry?{query}", f"Bearer {token}")
    assert status == 200 and [x["id"] for x in json.loads(body)["observations"]] == ["hist-c"]
    query = urllib.parse.urlencode({"source": "simulator", "from": "2026-06-01T00:00:00Z", "to": "2026-06-01T00:00:00.000000Z"})
    assert get(base, f"/api/v1/devices/{device}/telemetry?{query}", f"Bearer {token}")[0] == 400
    subprocess.run([f"{bins}/psql", "-X", "-w", "-h", socket_dir, "-U", "mysmarthome_test", "-d", "postgres", "-v", "ON_ERROR_STOP=1", "-c", "INSERT INTO mysmarthome.observations (device_id,source,observation_id,observed_at,state,power_w) SELECT '00000000-0000-0000-0000-000000000099','simulator',n::text,'2026-01-01T00:00:00Z'::timestamptz + n * interval '1 second',CASE WHEN n%2=1 THEN 'charging' ELSE 'offline' END,CASE WHEN n%2=1 THEN 1000 ELSE NULL END FROM generate_series(1,2002) n"], check=True, stdout=subprocess.DEVNULL)
    status, body = get(base, "/api/v1/charging/sessions?device_id=00000000-0000-0000-0000-000000000099&source=simulator", f"Bearer {token}")
    assert status == 404 and json.loads(body)["error"] == "projection_unbuilt"
    result = subprocess.run([cli, "session", "refresh", "00000000-0000-0000-0000-000000000099", "simulator"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    assert result.returncode != 0

    subprocess.run([f"{bins}/pg_ctl", "-D", f"{socket_dir}/data", "-m", "fast", "-w", "stop"], check=True, stdout=subprocess.DEVNULL)
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if get(base, "/health/ready")[0] == 503:
            break
        time.sleep(0.05)
    else:
        raise RuntimeError("readiness stayed healthy after PostgreSQL stopped")
    assert get(base, "/health/live")[0] == 200
    subprocess.run([f"{bins}/pg_ctl", "-D", f"{socket_dir}/data", "-l", f"{socket_dir}/postgres.log", "-o", f"-c listen_addresses='' -k {socket_dir}", "-w", "start"], env={**os.environ, "LC_ALL": "C"}, check=True, stdout=subprocess.DEVNULL)
    status, body = get(base, paged_path, f"Bearer {token}")
    assert status == 200 and json.loads(body) == preserved
    subprocess.run([f"{bins}/pg_ctl", "-D", f"{socket_dir}/data", "-m", "fast", "-w", "stop"], check=True, stdout=subprocess.DEVNULL)
finally:
    server.terminate()
    try:
        server.wait(timeout=5)
    except subprocess.TimeoutExpired:
        server.kill()
        server.wait()
