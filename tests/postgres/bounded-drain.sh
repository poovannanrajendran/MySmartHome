#!/bin/sh
set -eu
bin=$1
socket=$2
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
scope=00000000-0000-0000-0000-000000000908
sql() { psql -X -qAt -v ON_ERROR_STOP=1 -c "$1"; }
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) VALUES ('$scope','simulator','initial','2026-01-01 UTC','charging',1000)" >/dev/null
[ "$("$bin" session refresh "$scope" simulator)" = refreshed ]
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$scope','simulator','x'||lpad(n::text,6,'0'),'2026-01-01 UTC'::timestamptz+n*interval '1 second','charging',1000 FROM generate_series(1,10005) n" >/dev/null
# A previously blocked ordered backlog becomes eligible after migration.
sql "UPDATE mysmarthome.session_dirty SET blocked=true WHERE device_id='$scope'" >/dev/null
psql -X -q -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0006_retry_ordered_backlogs.sql" >/dev/null
[ "$(sql "SELECT blocked FROM mysmarthome.session_dirty WHERE device_id='$scope'")" = f ]
[ "$("$bin" session refresh "$scope" simulator)" = partial ]
[ "$(sql "SELECT observation_count FROM mysmarthome.session_refresh WHERE device_id='$scope'")" = 10001 ]
[ "$(sql "SELECT change_count FROM mysmarthome.session_dirty WHERE device_id='$scope'")" = 5 ]
[ "$(sql "SELECT last_id FROM mysmarthome.session_checkpoint WHERE device_id='$scope'")" = x010000 ]
"$bin" session refresh "$scope" simulator > "$socket/drain-a" & a=$!
"$bin" session refresh "$scope" simulator > "$socket/drain-b" & b=$!
wait "$a"
wait "$b"
[ "$(cat "$socket/drain-a" "$socket/drain-b" | sort | tr '\n' ' ')" = "refreshed unchanged " ]
[ "$(sql "SELECT observation_count FROM mysmarthome.session_refresh WHERE device_id='$scope'")" = 10006 ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_dirty WHERE device_id='$scope'")" = 0 ]
full=$("$bin" session list "$scope" simulator 1000 900 | sed -n '1p')
stored=$(sql "SELECT id || '|' || to_char(start_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') || '|' || state || '|estimated_wh=' || COALESCE(estimated_wh::text,'unknown') || '|measured_wh=unknown|covered_seconds=' || covered_seconds::text || '|completeness=' || completeness || '|missing_power=' || missing_power::text || '|gap_exceeded=' || gap_exceeded::text || '|offline_observed_at=' || COALESCE(to_char(offline_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),'unknown') || '|end=unknown' FROM mysmarthome.session_projection WHERE device_id='$scope'")
[ "$full" = "$stored" ]
# Session cap also stops before consuming the first observation of session 1001.
many=00000000-0000-0000-0000-000000000909
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) VALUES ('$many','simulator','initial','2026-01-01 UTC','waiting',NULL)" >/dev/null
[ "$("$bin" session refresh "$many" simulator)" = refreshed ]
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$many','simulator','s'||lpad(n::text,6,'0'),'2026-01-01 UTC'::timestamptz+n*interval '1 second',CASE WHEN n%2=1 THEN 'charging' ELSE 'offline' END,CASE WHEN n%2=1 THEN 1000 ELSE NULL END FROM generate_series(1,2002) n" >/dev/null
[ "$("$bin" session refresh "$many" simulator)" = partial ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_projection WHERE device_id='$many'")" = 1000 ]
[ "$(sql "SELECT change_count FROM mysmarthome.session_dirty WHERE device_id='$many'")" = 2 ]
# A late insert after a partial commit must trigger bounded fallback, not be skipped.
"$bin" observation ingest "$many" simulator late 2026-01-01T00:00:00Z charging 500 >/dev/null
[ "$("$bin" session work-once)" = blocked ]
[ "$(sql "SELECT change_count FROM mysmarthome.session_dirty WHERE device_id='$many'")" = 3 ]
[ "$(sql "SELECT count(*) FROM mysmarthome.session_projection WHERE device_id='$many'")" = 1000 ]
