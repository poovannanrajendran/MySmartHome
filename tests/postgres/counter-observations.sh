#!/bin/sh
set -eu
bin=$1
socket=$2
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
id=00000000-0000-0000-0000-000000000074
run() { "$bin" observation "$@"; }
run ingest "$id" simulator counter-one 2026-01-01T00:00:00Z charging 2500 12000 false | grep -qx inserted
run ingest "$id" simulator counter-one 2026-01-01T00:00:00Z charging 2500 12000 false | grep -qx duplicate
if run ingest "$id" simulator counter-one 2026-01-01T00:00:00Z charging 2500 12001 false >/dev/null 2>&1; then
  echo 'duplicate with different counter was accepted' >&2; exit 1
fi
if run ingest "$id" simulator counter-one 2026-01-01T00:00:00Z charging 2500 12000 true >/dev/null 2>&1; then
  echo 'duplicate with different reset evidence was accepted' >&2; exit 1
fi
if run ingest "$id" simulator counter-invalid 2026-01-01T00:01:00Z charging 2500 missing true >/dev/null 2>&1; then
  echo 'verified reset without counter was accepted' >&2; exit 1
fi
if run ingest "$id" simulator counter-negative 2026-01-01T00:02:00Z charging 2500 -1 false >/dev/null 2>&1; then
  echo 'negative counter was accepted' >&2; exit 1
fi
[ "$(psql -X -At -h "$socket" -p 5432 -U mysmarthome_test -d postgres -c "SELECT counter_mwh || ':' || reset_verified FROM mysmarthome.observations WHERE observation_id='counter-one'")" = '12000:false' ]
