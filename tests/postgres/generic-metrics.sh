#!/bin/sh
set -eu
bin=$1
socket=$2
export PGHOST="$socket" PGPORT=5432 PGUSER=mysmarthome_test PGDATABASE=postgres
plug=00000000-0000-0000-0000-000000000081
sensor=00000000-0000-0000-0000-000000000082
run() { "$bin" "$@"; }

# The same upstream sample ID is valid for two independent devices. Repeated
# invocations intentionally model a process restart between every operation.
run device register "$plug" mqtt plug-01 "Kitchen plug" plug mqtt | grep -qx inserted
run device register "$sensor" zigbee sensor-01 "Hall sensor" sensor zigbee | grep -qx inserted
run metric declare "$plug" power_w W gauge | grep -qx inserted
run metric declare "$sensor" temperature_c degC gauge | grep -qx inserted
run metric declare "$sensor" humidity_pct % gauge | grep -qx inserted
run metric declare "$sensor" energy_mwh mWh counter | grep -qx inserted
run metric ingest "$plug" mqtt shared-1 power_w 2026-12-07T10:00:00Z 42 measured missing | grep -qx inserted
run metric ingest "$sensor" zigbee shared-1 temperature_c 2026-12-07T10:00:00Z -5.25 measured missing | grep -qx inserted
run metric ingest "$sensor" zigbee shared-1 humidity_pct 2026-12-07T10:00:00Z 60 measured missing | grep -qx inserted
run metric ingest "$sensor" zigbee energy-sample energy_mwh 2026-12-07T10:00:00Z 1234 measured missing | grep -qx inserted
run metric ingest "$plug" mqtt shared-1 power_w 2026-12-07T10:00:00Z 42 measured missing | grep -qx duplicate
run metric ingest "$plug" mqtt plug-zero power_w 2026-12-07T10:01:00Z 0 measured missing | grep -qx inserted
run metric ingest "$plug" mqtt plug-missing power_w 2026-12-07T10:02:00Z missing missing missing | grep -qx inserted

plug_history=$(run metric history "$plug" mqtt power_w 10)
sensor_history=$(run metric history "$sensor" zigbee temperature_c 10)
humidity_history=$(run metric history "$sensor" zigbee humidity_pct 10)
printf '%s' "$plug_history" | grep -Eq '"value":"42(\.0+)?"'
printf '%s' "$sensor_history" | grep -Eq '"value":"-5\.25(0+)?"'
printf '%s' "$plug_history" | grep -q '"id":"shared-1"'
printf '%s' "$sensor_history" | grep -q '"id":"shared-1"'
printf '%s' "$humidity_history" | grep -q '"id":"shared-1"'
printf '%s' "$plug_history" | grep -Eq '"value":"0(\.0+)?"'
printf '%s' "$plug_history" | grep -q '"value":null'

if run metric ingest "$plug" mqtt shared-1 power_w 2026-12-07T10:00:00Z 43 measured missing >/dev/null 2>&1; then
  echo 'conflicting duplicate metric sample was accepted' >&2; exit 1
fi
if run metric declare "$plug" power_w kW gauge >/dev/null 2>&1; then
  echo 'metric unit redeclaration was accepted' >&2; exit 1
fi
if run metric ingest "$plug" mqtt bad-quality power_w 2026-12-07T10:03:00Z 42 bogus missing >/dev/null 2>&1; then
  echo 'unknown quality was accepted' >&2; exit 1
fi
if run metric ingest "$plug" mqtt undeclared temperature_c 2026-12-07T10:04:00Z 20 measured missing >/dev/null 2>&1; then
  echo 'undeclared metric was accepted' >&2; exit 1
fi
if run metric ingest "$plug" zigbee wrong-source power_w 2026-12-07T10:05:00Z 20 measured missing >/dev/null 2>&1; then
  echo 'reading from an unregistered source was accepted' >&2; exit 1
fi
if run metric ingest "$plug" mqtt gauge-epoch power_w 2026-12-07T10:06:00Z 20 measured epoch-1 >/dev/null 2>&1; then
  echo 'gauge accepted counter epoch' >&2; exit 1
fi

# Generic metric registration/ingestion must not enqueue charger projection work.
[ "$(psql -X -At -c "SELECT count(*) FROM mysmarthome.session_dirty")" = 0 ]
