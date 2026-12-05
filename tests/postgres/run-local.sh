#!/bin/sh
# Run against a new socket-only cluster. Inherited libpq settings are ignored.
set -eu
case $# in
  1) bins=$1 ;;
  *) echo 'Usage: sh tests/postgres/run-local.sh /path/to/postgresql/bin' >&2; exit 2 ;;
esac
case "$bins" in /*) ;; *) exit 2 ;; esac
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
