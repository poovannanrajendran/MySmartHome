#!/bin/sh
set -eu
bin=$1
socket=$2
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
scope=00000000-0000-0000-0000-000000000907
sql() { psql -X -qAt -v ON_ERROR_STOP=1 -c "$1"; }
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$scope','simulator','x'||lpad(n::text,6,'0'), '2026-01-01 UTC'::timestamptz + n * interval '0.123456 seconds','charging',1001 FROM generate_series(1,6000) n" >/dev/null
[ "$("$bin" session work-once)" = processed ]
sql "INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w) SELECT '$scope','simulator','x'||lpad(n::text,6,'0'), '2026-01-01 UTC'::timestamptz + n * interval '0.123456 seconds','charging',1001 FROM generate_series(6001,11000) n" >/dev/null
[ "$("$bin" session work-once)" = processed ]
[ "$(sql "SELECT observation_count FROM mysmarthome.session_refresh WHERE device_id='$scope'")" = 11000 ]
# Compare the persisted exact fractional totals against an unbounded full replay.
compare() {
  full=$("$bin" session list "$scope" simulator 1000 900 | sed -n '1p')
  stored=$(sql "SELECT id || '|' || to_char(start_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') || '|' || state || '|estimated_wh=' || COALESCE(estimated_wh::text,'unknown') || '|measured_wh=unknown|covered_seconds=' || covered_seconds::text || '|completeness=' || completeness || '|missing_power=' || missing_power::text || '|gap_exceeded=' || gap_exceeded::text || '|offline_observed_at=' || COALESCE(to_char(offline_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),'unknown') || '|end=unknown' FROM mysmarthome.session_projection WHERE device_id='$scope'")
  [ "$full" = "$stored" ]
}
compare
# Checkpoint an absent power sample, then resume with power; no interval is invented.
"$bin" observation ingest "$scope" simulator missing 2026-01-01T01:00:00Z charging missing >/dev/null
[ "$("$bin" session work-once)" = processed ]
"$bin" observation ingest "$scope" simulator after-missing 2026-01-01T01:00:01Z charging 1001 >/dev/null
[ "$("$bin" session work-once)" = processed ]
compare
# Waiting clears the previous sample; resuming charging stays in the same session.
"$bin" observation ingest "$scope" simulator waiting 2026-01-01T01:00:02Z waiting missing >/dev/null
[ "$("$bin" session work-once)" = processed ]
"$bin" observation ingest "$scope" simulator after-waiting 2026-01-01T01:00:03Z charging 1001 >/dev/null
[ "$("$bin" session work-once)" = processed ]
compare
# Closing a checkpointed session replaces the original anchor and clears active state.
"$bin" observation ingest "$scope" simulator offline 2026-01-01T01:00:04Z offline missing >/dev/null
[ "$("$bin" session work-once)" = processed ]
compare
[ "$(sql "SELECT state FROM mysmarthome.session_projection WHERE device_id='$scope'")" = interrupted ]
[ "$(sql "SELECT state_version = 1 AND active_id IS NULL FROM mysmarthome.session_checkpoint WHERE device_id='$scope'")" = t ]
# A late input beyond bounded replay must preserve the last good projection.
generation=$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$scope'")
before=$(sql "SELECT row_to_json(p)::text FROM mysmarthome.session_projection p WHERE device_id='$scope'")
"$bin" observation ingest "$scope" simulator late 2026-01-01T00:00:00Z charging 50 >/dev/null
[ "$("$bin" session work-once)" = blocked ]
[ "$(sql "SELECT generation FROM mysmarthome.session_refresh WHERE device_id='$scope'")" = "$generation" ]
[ "$(sql "SELECT row_to_json(p)::text FROM mysmarthome.session_projection p WHERE device_id='$scope'")" = "$before" ]
