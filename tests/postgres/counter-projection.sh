#!/bin/sh
set -eu
bin=$1
export PGHOST="$2" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
scope=00000000-0000-0000-0000-000000000910
sql() { psql -X -qAt -v ON_ERROR_STOP=1 -c "$1"; }
seed() {
  sql "INSERT INTO mysmarthome.observations
       (device_id, source, observation_id, observed_at, state, power_w, counter_mwh, reset_verified)
       VALUES ('$scope', '$1', '$2', '2026-01-01T$3', '$4', NULL, ${5:-NULL}, ${6:-false})"
}
refresh() { "$bin" session refresh "$scope" "${1:-simulator}" >/dev/null; }
expect() {
  actual=$(sql "$1")
  if [ "$actual" != "$2" ]; then
    printf 'Expected %s, got %s\n' "$2" "$actual" >&2
    exit 1
  fi
}
first="SELECT measured_wh || '|' || measured_coverage FROM mysmarthome.session_projection
       WHERE device_id='$scope' AND source='simulator' AND id='a'"
epoch="SELECT counter_checkpoint::jsonb->>'epoch' FROM mysmarthome.session_checkpoint
       WHERE device_id='$scope' AND source='simulator'"

seed simulator a 00:00:00.000001Z charging 1000
seed simulator b 00:00:00.000003Z charging 1250
refresh
expect "$first" '0.250|complete'
expect "$epoch" 0

# Independently confirmed reset, a missing reading, and a long gap each omit
# their affected deltas. Subsequent valid intervals still count.
seed simulator c 00:00:01Z charging 15 true
seed simulator d 00:00:02Z charging 115
seed simulator e 00:00:03Z charging
seed simulator f 00:00:04Z charging 315
seed simulator g 00:00:05Z charging 415
seed simulator h 00:16:00Z charging 915
seed simulator i 00:16:01Z charging 965
refresh
expect "$first" '0.500|partial'
expect "$epoch" 1

seed simulator j 00:16:02Z offline
# A gap before a new session does not affect coverage within that session.
seed simulator k 00:32:03Z charging 2000
seed simulator l 00:32:04Z charging 2010
seed tuya_local other 00:00:01Z charging 8000
refresh tuya_local
refresh
expect "SELECT measured_wh || '|' || measured_coverage FROM mysmarthome.session_projection
        WHERE device_id='$scope' AND source='simulator' AND id='k'" '0.010|complete'
expect "SELECT measured_wh IS NULL AND measured_coverage='unknown' FROM mysmarthome.session_projection
        WHERE device_id='$scope' AND source='tuya_local'" t

# A late observation forces ordered replay and must preserve the epoch and totals.
seed simulator late 00:00:00.000002Z charging 1100
refresh
expect "$first" '0.500|partial'
expect "$epoch" 1
printf 'Counter projection acceptance passed\n'
