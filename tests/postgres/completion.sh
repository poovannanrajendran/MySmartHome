#!/bin/sh
set -eu
cli=$1
socket=$2
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
scope=00000000-0000-0000-0000-000000000920
"$cli" observation ingest "$scope" simulator a 2026-01-01T00:00:00Z charging 3600 1000 false >/dev/null
"$cli" observation ingest "$scope" simulator b 2026-01-01T00:01:00Z charging 3600 61000 false >/dev/null
"$cli" observation ingest "$scope" simulator c 2026-01-01T00:02:00Z completed 0 121000 false >/dev/null
"$cli" session refresh "$scope" simulator >/dev/null
row=$(psql -X -qAt -v ON_ERROR_STOP=1 -c "SELECT state || '|' || estimated_wh || '|' || measured_wh || '|' || (completion_at IS NOT NULL) || '|' || (offline_at IS NULL) FROM mysmarthome.session_projection WHERE device_id='$scope'")
[ "$row" = 'completed|60.000000|120.000|true|true' ]
if "$cli" observation ingest "$scope" simulator invalid 2026-01-01T00:03:00Z completed 1 >/dev/null 2>&1; then exit 1; fi
