#!/bin/sh
# Bounded history paging with equal timestamps and strict device/source scope.
set -eu
if [ "$#" -ne 2 ]; then
  echo 'Usage: sh tests/postgres/history-pagination.sh /path/to/smarthome /path/to/socket' >&2
  exit 2
fi
bin=$1
socket=$2
case "$bin:$socket" in /*:/*) ;; *) exit 2 ;; esac
export PGHOST=$socket PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
index=$(psql -X -w -h "$PGHOST" -p "$PGPORT" -U "$PGUSER" -d "$PGDATABASE" -Atc "SELECT indexdef FROM pg_indexes WHERE schemaname = 'mysmarthome' AND indexname = 'observations_history_cursor'")
case "$index" in *'observation_id COLLATE "C"'*) ;; *) echo 'history cursor index missing or incorrectly ordered' >&2; exit 1 ;; esac
psql -X -w -h "$PGHOST" -p "$PGPORT" -U "$PGUSER" -d "$PGDATABASE" -v ON_ERROR_STOP=1 <<'SQL' >/dev/null
INSERT INTO mysmarthome.observations (device_id, source, observation_id, observed_at, state, power_w) VALUES
('00000000-0000-0000-0000-000000000091','simulator','hist-a','2026-06-01T00:00:00Z','charging',100),
('00000000-0000-0000-0000-000000000091','simulator','hist-b','2026-06-01T00:00:00Z','charging',200),
('00000000-0000-0000-0000-000000000091','simulator','hist-c','2026-06-01T00:00:00Z','charging',300),
('00000000-0000-0000-0000-000000000091','simulator','hist-d','2026-06-01T00:01:00Z','waiting',NULL),
('00000000-0000-0000-0000-000000000091','tuya_local','hist-other-source','2026-06-01T00:00:00Z','charging',900),
('00000000-0000-0000-0000-000000000092','simulator','hist-other-device','2026-06-01T00:00:00Z','charging',800),
('00000000-0000-0000-0000-000000000093','simulator','pipe|é','2026-06-02T00:00:00Z','charging',500),
('00000000-0000-0000-0000-000000000093','simulator','z-last','2026-06-02T00:00:00Z','charging',600);
SQL
first=$("$bin" observation history 00000000-0000-0000-0000-000000000091 simulator 2)
printf '%s\n' "$first" | grep -Fq 'hist-a|2026-06-01T00:00:00.000000Z|charging|100'
printf '%s\n' "$first" | grep -Fq 'hist-b|2026-06-01T00:00:00.000000Z|charging|200'
[ "$(printf '%s\n' "$first" | grep -c '^hist-')" -eq 2 ]
printf '%s\n' "$first" | grep -Fq 'next_cursor=2026-06-01T00:00:00.000000Z|hist-b'
second=$("$bin" observation history 00000000-0000-0000-0000-000000000091 simulator 2 2026-06-01T00:00:00.000000Z hist-b)
printf '%s\n' "$second" | grep -Fq 'hist-c|2026-06-01T00:00:00.000000Z|charging|300'
printf '%s\n' "$second" | grep -Fq 'hist-d|2026-06-01T00:01:00.000000Z|waiting|missing'
[ "$(printf '%s\n' "$second" | grep -c '^hist-')" -eq 2 ]
printf '%s\n' "$second" | grep -Fq 'next_cursor=none'
escaped=$("$bin" observation history 00000000-0000-0000-0000-000000000093 simulator 1)
printf '%s\n' "$escaped" | grep -Fq 'pipe%7C%C3%A9|2026-06-02T00:00:00.000000Z|charging|500'
escaped_cursor=$(printf '%s\n' "$escaped" | sed -n 's/^next_cursor=//p')
[ "$escaped_cursor" = '2026-06-02T00:00:00.000000Z|pipe%7C%C3%A9' ]
escaped_page=$("$bin" observation history 00000000-0000-0000-0000-000000000093 simulator 1 2026-06-02T00:00:00.000000Z 'pipe%7C%C3%A9')
printf '%s\n' "$escaped_page" | grep -Fq 'z-last|2026-06-02T00:00:00.000000Z|charging|600'
if "$bin" observation history 00000000-0000-0000-0000-000000000091 simulator 0 >/dev/null 2>&1; then
  echo 'zero history limit unexpectedly succeeded' >&2
  exit 1
fi
