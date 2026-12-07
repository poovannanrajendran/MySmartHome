#!/bin/sh
# Run against a new socket-only cluster. Inherited libpq settings are ignored.
set -eu
export LC_ALL=C
case $# in
  1) bins=$1; cli= ;;
  2) bins=$1; cli=$2 ;;
  *) echo 'Usage: sh tests/postgres/run-local.sh /path/to/postgresql/bin [/path/to/smarthome]' >&2; exit 2 ;;
esac
case "$bins" in /*) ;; *) exit 2 ;; esac
case "$cli" in ""|/*) ;; *) cli="$PWD/$cli" ;; esac
root=$(mktemp -d /tmp/mshpg.XXXXXX)
cleanup() {
  "$bins/pg_ctl" -D "$root/data" -m immediate stop >/dev/null 2>&1 || true
  rm -rf -- "$root"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
"$bins/initdb" -D "$root/data" --auth=trust --username=mysmarthome_test --no-locale >/dev/null
"$bins/pg_ctl" -D "$root/data" -l "$root/postgres.log" -o "-c listen_addresses='' -k $root" -w start >/dev/null
env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -f "$(dirname "$0")/replay.sql"
if [ -n "$cli" ]; then
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -f "$(dirname "$0")/../../migrations/0001_observations.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -f "$(dirname "$0")/../../migrations/0002_observation_history_cursor.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0003_session_projection.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0004_automatic_projection.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0005_active_checkpoint.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0006_retry_ordered_backlogs.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0007_counter_observations.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0008_counter_projection.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0009_retry_late_replay.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0010_completion.sql"
  env -i PATH="$PATH" "$bins/psql" -X -w -h "$root" -p 5432 -U mysmarthome_test -d postgres -v ON_ERROR_STOP=1 -f "$(dirname "$0")/../../migrations/0011_generic_metrics.sql"
  env -i PATH="$PATH" sh "$(dirname "$0")/generic-metrics.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/completion.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/automatic-projection.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/active-checkpoint.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/bounded-drain.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/counter-observations.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/counter-projection.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/late-recovery.sh" "$cli" "$root"


  env -i PATH="$PATH" sh "$(dirname "$0")/cli-replay.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/session-projection.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/history-pagination.sh" "$cli" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/durable-buffer.sh" "$cli" "$root" "$root/buffer-state"
  env -i PATH="$PATH" python3 "$(dirname "$0")/http-api.py" "$cli" "$bins" "$root"
  env -i PATH="$PATH" sh "$(dirname "$0")/automatic-collector.sh" "$bins" "$cli"
  env -i PATH="$PATH" sh "$(dirname "$0")/counter-upgrade.sh" "$bins" "$cli"
fi
