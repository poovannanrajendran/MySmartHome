# Local simulator dashboard

The dashboard reads only the `simulator` source through the authenticated Rust API. Next.js fetches history on the server and keeps the API token there. Both services bind to loopback. The demo below uses a disposable PostgreSQL cluster and a fresh token for each run. [Next.js environment variables](https://nextjs.org/docs/app/guides/environment-variables)

From the repository root, build the Rust binary and the dashboard:

```sh
cargo build --locked --bin smarthome
npm --prefix apps/dashboard ci
NEXT_TELEMETRY_DISABLED=1 npm --prefix apps/dashboard run build
```

Set `pg_bin` to the absolute directory containing your existing PostgreSQL binaries. Then run the following in a shell. Use free loopback ports for the API and dashboard. The snippet uses 33000 and 3001.

```sh
(
  set -eu
  export LC_ALL=C NEXT_TELEMETRY_DISABLED=1
  pg_bin=/absolute/path/to/postgresql/bin
  PGHOST=$(mktemp -d /tmp/msh-demo.XXXXXX)
  export PGHOST
  export PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
  SMARTHOME_API_TOKEN=$(openssl rand -hex 32)
  export SMARTHOME_API_PORT=33000 SMARTHOME_API_TOKEN
  api_pid=
  dashboard_pid=
  cleanup() {
    if [ -n "$dashboard_pid" ]; then kill "$dashboard_pid" 2>/dev/null || true; fi
    if [ -n "$api_pid" ]; then kill "$api_pid" 2>/dev/null || true; fi
    "$pg_bin/pg_ctl" -D "$PGHOST/data" -m immediate stop >/dev/null 2>&1 || true
    rm -rf -- "$PGHOST"
  }
  trap cleanup EXIT
  trap 'exit 130' INT TERM
  "$pg_bin/initdb" -D "$PGHOST/data" --auth=trust --username="$PGUSER" --no-locale >/dev/null
  "$pg_bin/pg_ctl" -D "$PGHOST/data" -l "$PGHOST/postgres.log" \
    -o "-c listen_addresses='' -k $PGHOST" -w start >/dev/null
  for migration in migrations/*.sql; do
    env -i PATH="$PATH" "$pg_bin/psql" -X -w -h "$PGHOST" -p "$PGPORT" \
      -U "$PGUSER" -d "$PGDATABASE" -v ON_ERROR_STOP=1 -f "$migration" >/dev/null
  done
  bin="$PWD/target/debug/smarthome"
  device=00000000-0000-0000-0000-000000000091
  "$bin" observation ingest "$device" simulator waiting 2026-05-01T00:00:00Z waiting missing
  "$bin" observation ingest "$device" simulator charging-10a 2026-05-01T00:10:00Z charging 2400
  "$bin" observation ingest "$device" simulator charging-6a 2026-05-01T00:25:00Z charging 1440
  "$bin" observation ingest "$device" simulator power-loss 2026-05-01T00:40:00Z offline missing
  "$bin" session refresh "$device" simulator
  "$bin" serve &
  api_pid=$!
  node apps/dashboard/node_modules/next/dist/bin/next start apps/dashboard \
    --hostname 127.0.0.1 --port 3001 &
  dashboard_pid=$!
  wait "$dashboard_pid"
)
```

Open [http://127.0.0.1:3001](http://127.0.0.1:3001). The history includes waiting, charging at 2.40 kW and 1.44 kW, and a simulated power loss. The chart preserves missing readings. Press Ctrl-C in the launching shell to stop the services and clear the disposable database.

Select **View sessions** to see the stored session projection. The page displays estimated watt-hours, unknown measured energy and the observed interruption. Its refresh timestamp and stale status describe the persisted projection. Return to the first page if a refresh replaces your cursor. The demo builds the projection once after seeding. The [local API guide](LOCAL_HISTORY_API.md) documents subsequent refreshes.
