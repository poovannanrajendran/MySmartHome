#!/bin/sh
set -eu
bin=$1
export PGHOST="$2" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
scope=00000000-0000-0000-0000-000000000918
sql() { psql -X -qAt -v ON_ERROR_STOP=1 -c "$1"; }
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w,counter_mwh,reset_verified) SELECT '$scope','simulator',lpad(n::text,6,'0'),'2026-01-01 UTC'::timestamptz+n*interval '1 second','charging',1000,CASE WHEN n<10001 THEN n ELSE n-10001 END,n=10001 FROM generate_series(1,20005) n" >/dev/null
[ "$("$bin" session refresh "$scope" simulator)" = refreshed ]
[ "$(sql "SELECT counter_checkpoint::jsonb->>'epoch' FROM mysmarthome.session_checkpoint WHERE device_id='$scope'")" = 1 ]
[ "$(sql "SELECT measured_wh FROM mysmarthome.session_projection WHERE device_id='$scope'")" = 20.003 ]
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w,counter_mwh) VALUES ('$scope','simulator','late','2026-01-01 UTC'::timestamptz+interval '0.5 seconds','charging',1000,0)" >/dev/null
revision=$(sql "UPDATE mysmarthome.session_dirty SET blocked=true WHERE device_id='$scope' AND source='simulator' RETURNING revision")
# Roll back the migration exercise so unrelated blocked fixtures stay blocked.
requeued=$(psql -X -qAt -v ON_ERROR_STOP=1 -c BEGIN \
  -f "$(dirname "$0")/../../migrations/0009_retry_late_replay.sql" \
  -c "SELECT NOT blocked AND revision > $revision AND change_count=1 AND earliest_id='late' FROM mysmarthome.session_dirty WHERE device_id='$scope' AND source='simulator'" \
  -c ROLLBACK)
[ "$requeued" = t ]
[ "$("$bin" session refresh "$scope" simulator)" = refreshed ]
[ "$(sql "SELECT counter_checkpoint::jsonb->>'epoch' FROM mysmarthome.session_checkpoint WHERE device_id='$scope'")" = 1 ]
[ "$(sql "SELECT measured_wh FROM mysmarthome.session_projection WHERE device_id='$scope'")" = 20.004 ]
# Overflow after multiple pages must leave the old generation and rows intact.
limited=00000000-0000-0000-0000-000000000919
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) VALUES ('$limited','simulator','initial','2026-01-01 UTC','charging',1000)" >/dev/null
"$bin" session refresh "$limited" simulator >/dev/null
before=$(sql "SELECT row_to_json(p)::text FROM mysmarthome.session_projection p WHERE device_id='$limited'")
generation=$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$limited'")
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$limited','simulator','w'||n,'2026-01-01 UTC'::timestamptz+n*interval '1 second','waiting',NULL FROM generate_series(1,10001) n" >/dev/null
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$limited','simulator','s'||n,'2026-01-02 UTC'::timestamptz+n*interval '1 second',CASE WHEN n%2=1 THEN 'offline' ELSE 'charging' END,CASE WHEN n%2=1 THEN NULL ELSE 1000 END FROM generate_series(1,2002) n" >/dev/null
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) VALUES ('$limited','simulator','late','2025-12-31 23:59 UTC','charging',500)" >/dev/null
if "$bin" session refresh "$limited" simulator >/dev/null 2>&1; then exit 1; fi
[ "$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$limited'")" = "$generation" ]
[ "$(sql "SELECT row_to_json(p)::text FROM mysmarthome.session_projection p WHERE device_id='$limited'")" = "$before" ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_dirty WHERE device_id='$limited'")" = 1 ]
printf 'Late replay recovery passed\n'
