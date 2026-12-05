#!/bin/sh
set -eu
bin=$1
socket=$2
if [ "$#" -ne 2 ]; then
  echo 'Usage: sh tests/postgres/cli-replay.sh /path/to/smarthome /socket/directory' >&2
  exit 2
fi
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
id=00000000-0000-0000-0000-000000000042
run() { "$bin" observation "$@"; }
run ingest "$id" simulator cli-one 2026-01-01T00:00:00Z charging 2400 | grep -qx inserted
run ingest "$id" simulator cli-one 2026-01-01T00:00:00Z charging 2400 | grep -qx duplicate
if run ingest "$id" simulator cli-one 2026-01-01T00:00:00Z charging 1440 >/dev/null 2>&1; then
  echo 'conflicting identity was accepted' >&2; exit 1
fi
run ingest "$id" simulator cli-later 2026-01-01T02:00:00Z offline missing | grep -qx inserted
run ingest "$id" simulator cli-middle 2026-01-01T01:00:00Z charging 1440 | grep -qx inserted
actual=$(run list "$id" simulator)
expected='cli-one|2026-01-01T00:00:00.000000Z|charging|2400
cli-middle|2026-01-01T01:00:00.000000Z|charging|1440
cli-later|2026-01-01T02:00:00.000000Z|offline|missing'
if [ "$actual" != "$expected" ]; then
  printf 'observations were not returned in deterministic order\nExpected:\n%s\nActual:\n%s\n' "$expected" "$actual" >&2
  exit 1
fi

# Competing retries of one identity must create one row, regardless of winner.
race_id=00000000-0000-0000-0000-000000000043
tmp=$(mktemp -d "$socket/cli-replay.XXXXXX")
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
run ingest "$race_id" simulator concurrent 2026-01-02T00:00:00Z charging 2400 >"$tmp/one" &
p1=$!
run ingest "$race_id" simulator concurrent 2026-01-02T00:00:00Z charging 2400 >"$tmp/two" &
p2=$!
run ingest "$race_id" simulator concurrent 2026-01-02T00:00:00Z charging 2400 >"$tmp/three" &
p3=$!
wait "$p1"
wait "$p2"
wait "$p3"
inserted=0
for result in "$tmp/one" "$tmp/two" "$tmp/three"; do
  if grep -qx inserted "$result"; then
    inserted=$((inserted + 1))
  elif ! grep -qx duplicate "$result"; then
    echo 'concurrent replay returned an unexpected result' >&2
    exit 1
  fi
done
if [ "$inserted" -ne 1 ]; then
  echo "concurrent replay inserted $inserted times, expected exactly once" >&2
  exit 1
fi
[ "$(run list "$race_id" simulator | wc -l | tr -d ' ')" -eq 1 ]
