#!/bin/sh
# Exercise the streaming collector against a disposable socket-only cluster.
set -eu
export LC_ALL=C
if [ "$#" -ne 2 ]; then
  echo 'Usage: sh tests/postgres/automatic-collector.sh /path/to/postgresql/bin /path/to/smarthome' >&2
  exit 2
fi
bins=$1
bin=$2
case "$bins:$bin" in /*:/*) ;; *) exit 2 ;; esac
root=$(mktemp -d /tmp/mshcollector.XXXXXX)
cleanup() {
  if [ -d "$root/data" ]; then
    "$bins/pg_ctl" -D "$root/data" -m immediate stop >/dev/null 2>&1 || true
  fi
  if [ -n "${collector_pid:-}" ]; then
    kill "$collector_pid" >/dev/null 2>&1 || true
    wait "$collector_pid" >/dev/null 2>&1 || true
  fi
  rm -rf -- "$root"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
mkdir -m 700 "$root/data"
"$bins/initdb" -D "$root/data" --auth=trust --username=mysmarthome_test --no-locale >/dev/null
export PGHOST="$root" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
start_postgres() {
  if ! "$bins/pg_ctl" -D "$root/data" -l "$root/postgres.log" -o "-c listen_addresses='' -c shared_memory_type=mmap -c dynamic_shared_memory_type=mmap -k $root" -w start >/dev/null; then
    tail -30 "$root/postgres.log" >&2
    return 1
  fi
}
start_postgres
"$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -f "$(dirname "$0")/../../migrations/0001_observations.sql" >/dev/null
"$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0007_counter_observations.sql" >/dev/null
"$bins/pg_ctl" -D "$root/data" -m immediate stop >/dev/null

state="$root/state"
mkdir -m 700 "$state"
fifo="$root/input"
mkfifo "$fifo"
"$bin" collect "$state" <"$fifo" >"$root/output" 2>"$root/error" &
collector_pid=$!
exec 3>"$fifo"

wait_for() {
  file=$1
  expected=$2
  i=0
  while [ "$i" -lt 100 ]; do
    if [ -f "$file" ] && grep -q "$expected" "$file"; then return 0; fi
    if ! kill -0 "$collector_pid" 2>/dev/null; then
      grep -q "$expected" "$file" && return 0
      cat "$root/error" >&2
      return 1
    fi
    i=$((i + 1))
    sleep 0.1
  done
  echo "timed out waiting for $expected" >&2
  cat "$root/error" >&2
  return 1
}

# The collector must accept and durably queue readings while PostgreSQL is down.
printf '%b\n' '00000000-0000-0000-0000-000000000081	simulator	auto-1	2026-05-01T00:00:00Z	charging	900' >&3
wait_for "$root/output" buffered
kill -0 "$collector_pid"
[ "$(wc -l < "$state/observations.v1" | tr -d ' ')" -eq 2 ]

# Starting PostgreSQL on the same socket must drain the queue without replay.
(exec 3>&-; start_postgres)
i=0
while [ "$i" -lt 150 ]; do
  count=$("$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -Atc 'SELECT count(*) FROM mysmarthome.observations' 2>/dev/null || true)
  [ "$count" = 1 ] && break
  i=$((i + 1)); sleep 0.1
done
[ "${count:-}" = 1 ] || { echo 'collector did not recover automatically' >&2; cat "$root/error" >&2; exit 1; }
printf '%b\n' '00000000-0000-0000-0000-000000000081\tsimulator\tauto-2\t2026-05-01T00:01:00Z\twaiting\tmissing\t98765\tfalse' >&3
wait_for "$root/output" buffered
i=0
while [ "$i" -lt 100 ]; do
  count=$("$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -Atc 'SELECT count(*) FROM mysmarthome.observations' 2>/dev/null || true)
  [ "$count" = 2 ] && break
  i=$((i + 1)); sleep 0.1
done
[ "${count:-}" = 2 ] || { echo 'second observation was not committed before EOF' >&2; exit 1; }
exec 3>&-
wait_for "$root/output" '^pending=0 '
wait "$collector_pid"
collector_pid=
[ "$("$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -Atc 'SELECT count(*) FROM mysmarthome.observations')" = 2 ]
counter_result=$("$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -Atc "SELECT counter_mwh || ':' || reset_verified FROM mysmarthome.observations WHERE observation_id='auto-2'")
[ "$counter_result" = '98765:false' ]
[ "$(wc -l < "$state/observations.v1" | tr -d ' ')" -eq 1 ]

# EOF during an outage exits promptly and leaves accepted work durable.
"$bins/pg_ctl" -D "$root/data" -m immediate stop >/dev/null
state2="$root/state-eof"
mkdir -m 700 "$state2"
fifo2="$root/input-eof"
mkfifo "$fifo2"
"$bin" collect "$state2" <"$fifo2" >"$root/output-eof" 2>"$root/error-eof" &
collector_pid=$!
exec 4>"$fifo2"
printf '%b\n' '00000000-0000-0000-0000-000000000081	simulator	eof-pending	2026-05-01T00:02:00Z	charging	800' >&4
i=0
while [ "$i" -lt 100 ]; do
  grep -q buffered "$root/output-eof" 2>/dev/null && break
  kill -0 "$collector_pid" 2>/dev/null || { cat "$root/error-eof" >&2; exit 1; }
  i=$((i + 1)); sleep 0.1
done
grep -q buffered "$root/output-eof"
exec 4>&-
wait "$collector_pid"
collector_pid=
[ "$(wc -l < "$state2/observations.v1" | tr -d ' ')" -eq 2 ]
grep -q '^pending=1 retry_status=' "$root/output-eof"

# A malformed line terminates safely and keeps earlier accepted work queued.
fifo3="$root/input-malformed"
mkfifo "$fifo3"
"$bin" collect "$state2" <"$fifo3" >"$root/output-malformed" 2>"$root/error-malformed" &
collector_pid=$!
exec 5>"$fifo3"
printf '%b\n' '00000000-0000-0000-0000-000000000081	simulator	before-bad	2026-05-01T00:03:00Z	charging	700' >&5
i=0
while [ "$i" -lt 100 ]; do
  grep -q buffered "$root/output-malformed" 2>/dev/null && break
  kill -0 "$collector_pid" 2>/dev/null || { cat "$root/error-malformed" >&2; exit 1; }
  i=$((i + 1)); sleep 0.1
done
grep -q buffered "$root/output-malformed"
printf '%s\n' 'not-a-valid-record' >&5
exec 5>&-
if wait "$collector_pid"; then echo 'malformed input unexpectedly succeeded' >&2; exit 1; fi
collector_pid=
[ "$(wc -l < "$state2/observations.v1" | tr -d ' ')" -eq 3 ]
if grep -Eiq 'not-a-valid-record|auto-1|eof-pending' "$root/error-malformed"; then
  echo 'collector error exposed observation data' >&2
  exit 1
fi
