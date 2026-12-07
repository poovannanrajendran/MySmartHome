#!/bin/sh
set -eu
export LC_ALL=C
bins=$1
cli=$2
root=$(mktemp -d /tmp/mshupgrade.XXXXXX)
trap '"$bins/pg_ctl" -D "$root/data" -m immediate stop >/dev/null 2>&1 || :; rm -rf "$root"' EXIT
"$bins/initdb" -D "$root/data" --auth=trust --username=mysmarthome_test --no-locale >/dev/null
if ! "$bins/pg_ctl" -D "$root/data" -l "$root/log" -o "-c listen_addresses='' -c shared_memory_type=mmap -c dynamic_shared_memory_type=mmap -k $root" -w start >/dev/null; then
  tail -30 "$root/log" >&2
  exit 1
fi
export PGHOST="$root" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
for migration in migrations/000[1-7]*.sql; do "$bins/psql" -X -q -v ON_ERROR_STOP=1 -f "$migration"; done
"$bins/psql" -X -q -v ON_ERROR_STOP=1 <<'SQL'
INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w)
SELECT '00000000-0000-0000-0000-000000000001','simulator',lpad(n::text,5,'0'), '2026-01-01Z'::timestamptz+n*interval '1 second','charging',1000 FROM generate_series(0,10999) n;
DELETE FROM mysmarthome.session_dirty;
INSERT INTO mysmarthome.session_refresh(device_id,source,generation,observation_count) VALUES ('00000000-0000-0000-0000-000000000001','simulator',1,11000);
INSERT INTO mysmarthome.session_checkpoint(device_id,source,last_at,last_id,state_version,state_generation,active_id,active_start,active_state,previous_us,previous_power,active_us,watt_us,partial,missing_power,gap_exceeded)
SELECT '00000000-0000-0000-0000-000000000001','simulator',observed_at,observation_id,1,1,'00000','2026-01-01Z','charging',(extract(epoch FROM observed_at)*1000000)::bigint,1000,10999000000,10999000000000,false,false,false FROM mysmarthome.observations WHERE observation_id='10999';
INSERT INTO mysmarthome.observations(device_id,source,observation_id,observed_at,state,power_w,counter_mwh)
VALUES ('00000000-0000-0000-0000-000000000002','simulator','sample','2026-01-01Z','charging',1000,50);
INSERT INTO mysmarthome.session_checkpoint(device_id,source,last_at,last_id)
VALUES ('00000000-0000-0000-0000-000000000002','simulator','2026-01-01Z','sample');
SQL
"$bins/psql" -X -q -v ON_ERROR_STOP=1 -f migrations/0008_counter_projection.sql
"$bins/psql" -X -q -v ON_ERROR_STOP=1 -f migrations/0009_retry_late_replay.sql
"$bins/psql" -X -q -v ON_ERROR_STOP=1 -f migrations/0010_completion.sql
test "$("$bins/psql" -X -At -c "SELECT counter_checkpoint IS NULL FROM mysmarthome.session_checkpoint WHERE device_id='00000000-0000-0000-0000-000000000002'")" = t
"$cli" observation ingest 00000000-0000-0000-0000-000000000001 simulator 11000 2026-01-01T03:03:20Z charging 1000 100 false
"$cli" session refresh 00000000-0000-0000-0000-000000000001 simulator
test "$("$bins/psql" -X -At -c 'select observation_count from mysmarthome.session_refresh')" = 11001
printf 'Legacy counter-free checkpoint upgrade passed\n'
