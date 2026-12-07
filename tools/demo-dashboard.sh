#!/bin/sh
# Start a synthetic demo backed by a disposable, socket-only database.
set -eu
export LC_ALL=C NEXT_TELEMETRY_DISABLED=1
if [ "$#" -ne 1 ] || [ "${1#/}" = "$1" ] || [ ! -x "$1/initdb" ] ||
   [ ! -x "$1/pg_ctl" ] || [ ! -x "$1/psql" ]; then
  echo 'Usage: sh tools/demo-dashboard.sh /absolute/path/to/postgresql/bin' >&2
  exit 2
fi
pg_bin=$1
cd "$(dirname "$0")/.."

cargo build --locked --bin smarthome
if ! npm --prefix apps/dashboard ls --depth=0 >/dev/null 2>&1; then
  npm --prefix apps/dashboard ci
fi
npm --prefix apps/dashboard run build

PGHOST=$(mktemp -d /tmp/msh-demo.XXXXXX)
export PGHOST PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
SMARTHOME_API_TOKEN=$(openssl rand -hex 32)
SMARTHOME_DEMO_DEVICE_ID=00000000-0000-0000-0000-000000000091
export SMARTHOME_API_TOKEN SMARTHOME_DEMO_DEVICE_ID
api_pid=
dashboard_pid=
cleanup() {
  if [ -n "$dashboard_pid" ]; then kill "$dashboard_pid" 2>/dev/null || true; fi
  if [ -n "$api_pid" ]; then kill "$api_pid" 2>/dev/null || true; fi
  "$pg_bin/pg_ctl" -D "$PGHOST/data" -m fast -w stop >/dev/null 2>&1 || true
  rm -rf -- "$PGHOST"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

"$pg_bin/initdb" -D "$PGHOST/data" --auth=trust --username="$PGUSER" --no-locale >/dev/null
if ! "$pg_bin/pg_ctl" -D "$PGHOST/data" -l "$PGHOST/postgres.log" \
    -o "-c listen_addresses='' -k $PGHOST" -w start >/dev/null; then
  tail -30 "$PGHOST/postgres.log" >&2
  exit 1
fi
for migration in migrations/*.sql; do
  env -i PATH="$PATH" "$pg_bin/psql" -X -w -h "$PGHOST" -p "$PGPORT" \
    -U "$PGUSER" -d "$PGDATABASE" -v ON_ERROR_STOP=1 -f "$migration" >/dev/null
done

bin=target/debug/smarthome
demo_observation() {
  "$bin" observation ingest "$SMARTHOME_DEMO_DEVICE_ID" simulator "$@" >/dev/null
}
demo_observation waiting 2026-05-01T00:00:00Z waiting missing
demo_observation charging-10a 2026-05-01T00:10:00Z charging 2400 100000 false
demo_observation charging-6a 2026-05-01T00:25:00Z charging 1440 700000 false
demo_observation power-loss 2026-05-01T00:40:00Z offline missing
"$bin" session refresh "$SMARTHOME_DEMO_DEVICE_ID" simulator >/dev/null

SMARTHOME_API_PORT=0 "$bin" serve >"$PGHOST/api.log" 2>&1 &
api_pid=$!
attempt=0
while [ "$attempt" -lt 50 ]; do
  SMARTHOME_API_PORT=$(sed -n 's/^listening on http:\/\/127\.0\.0\.1:\([0-9][0-9]*\)$/\1/p' "$PGHOST/api.log")
  [ -z "$SMARTHOME_API_PORT" ] || break
  kill -0 "$api_pid" 2>/dev/null || break
  attempt=$((attempt + 1))
  sleep 0.1
done
if [ -z "$SMARTHOME_API_PORT" ]; then
  echo 'Demo API failed to bind a loopback port.' >&2
  exit 1
fi
export SMARTHOME_API_PORT
node apps/dashboard/node_modules/next/dist/bin/next start apps/dashboard \
  --hostname 127.0.0.1 --port "${SMARTHOME_DEMO_PORT:-3001}" &
dashboard_pid=$!
wait "$dashboard_pid"
