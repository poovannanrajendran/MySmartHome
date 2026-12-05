#!/bin/sh
set -eu
if [ "$#" -ne 3 ]; then
  echo 'Usage: sh tests/postgres/durable-buffer.sh /path/to/smarthome /socket/directory /state-directory' >&2
  exit 2
fi
bin=$1
socket=$2
state_dir=$3
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres

mkdir -p "$state_dir"
chmod 700 "$state_dir"
queue="$state_dir/observations.v1"
device=00000000-0000-0000-0000-000000000071

# Enqueue with an unreachable socket, then prove another process cannot replay
# until PostgreSQL returns. The pending record must survive both process exits.
PGHOST="$state_dir/no-postgres" "$bin" observation buffer "$state_dir" "$device" simulator outage-1 2026-04-01T00:00:00Z charging 1000 | grep -qx buffered
PGHOST="$state_dir/no-postgres" "$bin" observation buffer "$state_dir" "$device" simulator outage-2 2026-04-01T00:01:00Z charging 800 | grep -qx buffered
[ -f "$queue" ]
case $(uname -s) in
  Darwin|FreeBSD) mode=$(stat -f '%Lp' "$queue") ;;
  Linux) mode=$(stat -c '%a' "$queue") ;;
  *) echo 'Unsupported stat platform' >&2; exit 2 ;;
esac
[ "$mode" = 600 ]
if PGHOST="$state_dir/no-postgres" "$bin" observation replay "$state_dir" >/dev/null 2>&1; then
  echo 'replay unexpectedly succeeded without PostgreSQL' >&2
  exit 1
fi
[ "$(wc -l < "$queue" | tr -d ' ')" -eq 3 ]

# Exact retry identity in PostgreSQL is acknowledged idempotently, and an
# independent invocation drains the durable queue after service recovery.
"$bin" observation ingest "$device" simulator outage-1 2026-04-01T00:00:00Z charging 1000 >/dev/null
[ "$("$bin" observation replay "$state_dir")" = replayed=2 ]
[ "$(wc -l < "$queue" | tr -d ' ')" -eq 1 ]
listed=$("$bin" observation list "$device" simulator)
[ "$(printf '%s\n' "$listed" | grep -c '^outage-1|')" -eq 1 ]
[ "$(printf '%s\n' "$listed" | grep -c '^outage-2|')" -eq 1 ]

# Malformed observations fail offline and do not alter the valid queue.
if "$bin" observation buffer "$state_dir" "$device" simulator malformed not-a-time charging 1000 >/dev/null 2>&1; then
  echo 'malformed observation was accepted' >&2
  exit 1
fi
if "$bin" observation buffer "$state_dir" "$device" simulator impossible 2026-02-30T00:00:00Z charging 1000 >/dev/null 2>&1; then
  echo 'invalid calendar date was accepted' >&2
  exit 1
fi
[ "$(wc -l < "$queue" | tr -d ' ')" -eq 1 ]

# A malformed on-disk queue is rejected without rewriting or truncating it.
corrupt_dir="$state_dir/corrupt"
mkdir -m 700 "$corrupt_dir"
printf 'mysmarthome observations v1\nnot-a-valid-entry\n' > "$corrupt_dir/observations.v1"
chmod 600 "$corrupt_dir/observations.v1"
cp "$corrupt_dir/observations.v1" "$corrupt_dir/before"
if "$bin" observation replay "$corrupt_dir" >/dev/null 2>&1; then
  echo 'corrupt queue unexpectedly replayed' >&2
  exit 1
fi
cmp "$corrupt_dir/before" "$corrupt_dir/observations.v1"

# A conflicting identity is retained. Replay stops at that item, so a later,
# unrelated item stays buffered and is not silently skipped or discarded.
conflict_dir="$state_dir/conflict"
mkdir -m 700 "$conflict_dir"
"$bin" observation ingest "$device" simulator collision 2026-04-01T01:00:00Z charging 1000 >/dev/null
"$bin" observation buffer "$conflict_dir" "$device" simulator collision 2026-04-01T01:00:00Z charging 2000 >/dev/null
"$bin" observation buffer "$conflict_dir" "$device" simulator later-unique 2026-04-01T02:00:00Z charging 500 >/dev/null
if "$bin" observation replay "$conflict_dir" >/dev/null 2>&1; then
  echo 'conflicting identity replay unexpectedly succeeded' >&2
  exit 1
fi
[ "$(wc -l < "$conflict_dir/observations.v1" | tr -d ' ')" -eq 3 ]
listed=$("$bin" observation list "$device" simulator)
if printf '%s\n' "$listed" | grep -q '^later-unique|'; then
  echo 'replay skipped the conflict and committed a later queued item' >&2
  exit 1
fi

# Reject the item bound without losing any already accepted observations.
limit_dir="$state_dir/limit"
mkdir -m 700 "$limit_dir"
i=1
while [ "$i" -le 1000 ]; do
  "$bin" observation buffer "$limit_dir" "$device" simulator "limit-$i" 2026-04-02T00:00:00Z waiting missing >/dev/null
  i=$((i + 1))
done
if "$bin" observation buffer "$limit_dir" "$device" simulator limit-over 2026-04-02T00:00:00Z waiting missing >/dev/null 2>&1; then
  echo 'buffer accepted more than 1000 observations' >&2
  exit 1
fi
[ "$(wc -l < "$limit_dir/observations.v1" | tr -d ' ')" -eq 1001 ]
