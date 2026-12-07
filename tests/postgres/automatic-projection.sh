#!/bin/sh
set -eu
bin=$1
socket=$2
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
scope=00000000-0000-0000-0000-000000000901
bad=00000000-0000-0000-0000-000000000902
good=00000000-0000-0000-0000-000000000903
sql() { psql -X -qAt -v ON_ERROR_STOP=1 -c "$1"; }
ingest() { "$bin" observation ingest "$scope" simulator "$@" >/dev/null; }
ingest a 2026-01-01T00:00:00Z charging 1000
ingest b 2026-01-01T00:01:00Z charging 1000
ingest c 2026-01-01T00:02:00Z offline missing
[ "$("$bin" session work-once)" = processed ]
[ "$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$scope'")" = 1 ]
[ "$(sql "SELECT estimated_wh FROM mysmarthome.session_projection WHERE device_id='$scope'")" = 16.666666 ]
# Exact replay does not enqueue work or change generation.
ingest a 2026-01-01T00:00:00Z charging 1000
[ "$("$bin" session work-once)" = idle ]
[ "$("$bin" session refresh "$scope" simulator)" = unchanged ]
[ "$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$scope'")" = 1 ]
# Reprocess an open suffix after a stable offline boundary, across processes.
ingest d 2026-01-01T00:03:00Z charging 2000
"$bin" session work-once >/dev/null
ingest e 2026-01-01T00:04:00Z charging 2000
"$bin" session work-once >/dev/null
[ "$(sql "SELECT count(*) FROM mysmarthome.session_projection WHERE device_id='$scope'")" = 2 ]
[ "$(sql "SELECT estimated_wh FROM mysmarthome.session_projection WHERE device_id='$scope' AND id='d'")" = 33.333333 ]
# A late observation before the boundary forces bounded correction.
ingest late 2026-01-01T00:00:30Z charging 2000
"$bin" session work-once >/dev/null
[ "$(sql "SELECT estimated_wh FROM mysmarthome.session_projection WHERE device_id='$scope' AND id='a'")" = 25.000000 ]
# Oversized scopes retain their last good projection while another scope progresses.
"$bin" observation ingest "$bad" simulator initial 2025-12-31T23:59:00Z charging 1000 >/dev/null
[ "$("$bin" session work-once)" = processed ]
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$bad','simulator','x'||n, '2026-01-01 UTC'::timestamptz + n * interval '1 second',CASE WHEN n%2=1 THEN 'offline' ELSE 'charging' END,CASE WHEN n%2=1 THEN NULL ELSE 1000 END FROM generate_series(1,2002) n" >/dev/null
"$bin" observation ingest "$bad" simulator late 2025-12-31T23:58:00Z charging 1 >/dev/null
"$bin" observation ingest "$good" simulator a 2026-01-01T00:00:00Z charging 1 >/dev/null
[ "$("$bin" session work-once)" = blocked ]
[ "$(sql "SELECT blocked FROM mysmarthome.session_dirty WHERE device_id='$bad'")" = t ]
[ "$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$bad'")" = 1 ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_projection WHERE device_id='$bad'")" = 1 ]
[ "$("$bin" session work-once)" = processed ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_refresh WHERE device_id='$good'")" = 1 ]
# A real long-running worker resumes queued work across process restarts.
worker_scope=00000000-0000-0000-0000-000000000904
worker_pid=
cleanup_worker() { if [ -n "$worker_pid" ]; then kill "$worker_pid" 2>/dev/null || true; wait "$worker_pid" 2>/dev/null || true; fi; }
trap cleanup_worker EXIT HUP INT TERM
wait_generation() {
  tries=0
  while [ "$(sql "SELECT COALESCE((SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$worker_scope'),0)")" != "$1" ]; do
    tries=$((tries + 1)); [ "$tries" -le 50 ] || exit 1
    sleep 0.1
  done
}
"$bin" observation ingest "$worker_scope" simulator a 2026-01-01T00:00:00Z charging 1000 >/dev/null
"$bin" session worker >/dev/null 2>&1 & worker_pid=$!
wait_generation 1
cleanup_worker; worker_pid=
"$bin" observation ingest "$worker_scope" simulator b 2026-01-01T00:01:00Z charging 1000 >/dev/null
"$bin" session worker >/dev/null 2>&1 & worker_pid=$!
wait_generation 2
cleanup_worker; worker_pid=
trap - EXIT HUP INT TERM
# The stored prefix can exceed the rebuild cap when each suffix remains bounded.
large=00000000-0000-0000-0000-000000000905
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$large','simulator','first-'||n, '2026-02-01 UTC'::timestamptz + n * interval '1 second','waiting',NULL FROM generate_series(1,6000) n" >/dev/null
"$bin" observation ingest "$large" simulator boundary 2026-02-01T02:00:00Z offline missing >/dev/null
[ "$("$bin" session work-once)" = processed ]
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$large','simulator','second-'||n, '2026-02-01 03:00 UTC'::timestamptz + n * interval '1 second','waiting',NULL FROM generate_series(1,5000) n" >/dev/null
[ "$("$bin" session work-once)" = processed ]
[ "$(sql "SELECT observation_count FROM mysmarthome.session_refresh WHERE device_id='$large'")" = 11001 ]
# Competing manual and worker refreshes share scope serialization.
race=00000000-0000-0000-0000-000000000906
"$bin" observation ingest "$race" simulator a 2026-01-01T00:00:00Z charging 1000 >/dev/null
"$bin" session refresh "$race" simulator >/dev/null & manual_pid=$!
"$bin" session work-once >/dev/null & once_pid=$!
wait "$manual_pid"
wait "$once_pid"
[ "$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$race'")" = 1 ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_dirty WHERE device_id='$race'")" = 0 ]
