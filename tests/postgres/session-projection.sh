#!/bin/sh
set -eu
bin=$1
socket=$2
if [ "$#" -ne 2 ]; then
  echo 'Usage: sh tests/postgres/session-projection.sh /path/to/smarthome /socket/directory' >&2
  exit 2
fi
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
ingest() { "$bin" observation ingest "$@" >/dev/null; }
sessions() { "$bin" session list "$1" simulator "${3:-1000}" "${2:-900}"; }

# Five hours at 2400 W followed by five hours at 1440 W is a deterministic
# 19.2 kWh session. Each command is a separate process, exercising recovery
# from committed observations rather than an in-memory projection.
device=00000000-0000-0000-0000-000000000051
ingest "$device" simulator p1 2026-02-01T00:00:00Z charging 2400
ingest "$device" simulator p2 2026-02-01T05:00:00Z charging 1440
ingest "$device" simulator p3 2026-02-01T10:00:00Z charging 1440
active=$(sessions "$device" 20000)
printf '%s\n' "$active" | grep -q '^p1|2026-02-01T00:00:00.*|charging|estimated_wh=19200\.000000|measured_wh=unknown|covered_seconds=36000\.000000|completeness=complete|.*offline_observed_at=unknown|end=unknown$'

# An offline observation interrupts the first session. A later charging
# observation begins a distinct session, and replay from a new process keeps
# both identities and totals stable.
ingest "$device" simulator down 2026-02-01T10:01:00Z offline missing
ingest "$device" simulator p4 2026-02-01T12:00:00Z charging 1000
ingest "$device" simulator p5 2026-02-01T13:00:00Z charging 1000
ingest "$device" simulator down2 2026-02-01T14:00:00Z offline missing
recovered=$(sessions "$device" 20000)
[ "$(printf '%s\n' "$recovered" | grep -c '|')" -eq 2 ]
printf '%s\n' "$recovered" | grep -q '^p1|2026-02-01T00:00:00.*|interrupted|estimated_wh=19200\.000000.*offline_observed_at=2026-02-01T10:01:00'
printf '%s\n' "$recovered" | grep -q '^p4|2026-02-01T12:00:00.*|interrupted|estimated_wh=1000\.000000.*offline_observed_at=2026-02-01T14:00:00'
[ "$(sessions "$device" 20000)" = "$recovered" ]

# Waiting pauses the session without inventing energy across the waiting
# interval. Later charging remains in the same session after process restart.
pause=00000000-0000-0000-0000-000000000053
ingest "$pause" simulator w1 2026-02-03T00:00:00Z charging 1000
ingest "$pause" simulator w2 2026-02-03T00:01:00Z waiting missing
ingest "$pause" simulator w3 2026-02-03T00:02:00Z charging 1000
ingest "$pause" simulator w4 2026-02-03T01:02:00Z charging 1000
paused=$(sessions "$pause" 4000)
printf '%s\n' "$paused" | grep -q '^w1|2026-02-03T00:00:00.*|charging|estimated_wh=1000\.000000.*completeness=partial'
[ "$(printf '%s\n' "$paused" | grep -c '|')" -eq 1 ]

# A missing power sample and a long interval contribute no estimated energy.
# The max-gap override leaves only the two short known-power intervals.
gaps=00000000-0000-0000-0000-000000000052
ingest "$gaps" simulator g1 2026-02-02T00:00:00Z charging 1000
ingest "$gaps" simulator g2 2026-02-02T00:01:00Z charging 1000
ingest "$gaps" simulator g3 2026-02-02T00:02:00Z charging missing
ingest "$gaps" simulator g4 2026-02-02T00:03:00Z charging 1000
ingest "$gaps" simulator g5 2026-02-02T01:03:00Z charging 2000
ingest "$gaps" simulator g6 2026-02-02T01:04:00Z charging 2000
gap_result=$(sessions "$gaps" 300)
printf '%s\n' "$gap_result" | grep -q '^g1|2026-02-02T00:00:00.*|charging|estimated_wh=50\.000000|measured_wh=unknown|covered_seconds=120\.000000|completeness=partial|missing_power=true|gap_exceeded=true'

# Limit is applied after deterministic oldest-first ordering and advertises
# truncation in the summary line.
limited=$(sessions "$device" 20000 1)
[ "$(printf '%s\n' "$limited" | grep -c '|')" -eq 1 ]
printf '%s\n' "$limited" | grep -q '^sessions_truncated=true$'

# Source is part of the partition key. A parallel source cannot change or
# merge the simulator's projection.
ingest "$device" tuya_local p1 2026-02-01T00:00:00Z charging 9999
other=$("$bin" session list "$device" tuya_local 1000)
printf '%s\n' "$other" | grep -q '^p1|2026-02-01T00:00:00.*estimated_wh=unknown'
