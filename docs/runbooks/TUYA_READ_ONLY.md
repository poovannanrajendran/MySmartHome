# Tuya read-only setup

1. In the Smart Home cloud project, authorise active IoT Core (free tier), token management and Smart Home Basic Service as exposed by the portal. Keep unrelated dashboard and deprecated scene services outside the initial scope. Stop at a paid checkout or if the free entitlement cannot provide the required read operations.
2. Open Devices → Link App Account → Add App Account. Scan the QR code using the same mobile app account that paired the device. Prefer manual device selection if offered. If the available scope covers unrelated household devices, review it before approving. Consult the [Tuya configuration guide](https://developer.tuya.com/en/docs/iot/Platform_Configuration_smarthome?id=Kamcgamwoevrx).
3. In All Devices, confirm the replacement identifier privately against the iPhone app and latest local discovery file. Select the data centre serving the linked app account. If Tuya reports a data-centre mismatch, check the app under Me → Settings → Account and Security → Region, select the mapped data centre in the existing project, and generate a fresh QR code. If the device is absent, check the app account, linked scope and region while leaving the charger paired. See [Tuya data-centre mappings](https://developer.tuya.com/en/docs/iot/oem-app-data-center-distributed?id=Kafi0ku9l07qb).
4. From Service API, choose Debug on the IoT Core row. In API Explorer under Device Management, choose the read-only Query Device Details operation for the confirmed replacement and look for `local_key`. If the service is unavailable, capture only the redacted error category and review the free authorisation. Keep the key in Keychain or enter it via a hidden terminal prompt. Avoid copying API responses to chat, terminal arguments or Git. See [Tuya cloud authorisation](https://developer.tuya.com/en/docs/developer/apply-cloud-api-key?id=Kff30z8sv62ah).
5. Use TinyTuya `Device.status()` with the verified tuple from the private snapshot and key supplied locally. Use a bounded timeout and a single target. Keep raw values in ignored mode-0600 files only if needed. Record times and compare naturally occurring standby and charging states with the physical display and app. Compare voltage, current, power, session energy and elapsed time independently. Confirm type, scale, unit and state transitions from repeated observations. Mark ambiguous or absent data unknown. Avoid enabling debug logs or invoking control functions. See the [TinyTuya Device API](https://github.com/jasonacox/tinytuya/blob/master/API.md).
6. Evaluate rustuya only after the TinyTuya read baseline. Require successful v3.5 status, wrong-key rejection on synthetic fixtures, bounded timeout, reconnect and parity with TinyTuya using agreed read-only samples. Keep credentials out of argv and logs. Leave firmware-specific profile mapping provisional until evidenced.

## Repeatable single-device capture

Use the same verified device ID and the current discovery snapshot. Store the ID as the only line in an ignored private file. Set owner-only permissions on both files. Then run this from the repository root with the charger in its current operating state:

```sh
chmod 600 snapshot.json private/devices/tuya-capture-target.txt
.venv/bin/python -B tools/tinytuya/capture.py \
  --snapshot snapshot.json \
  --device-id-file private/devices/tuya-capture-target.txt \
  --protocol 3.5
```

Supply the key at the hidden terminal prompt, or pass `--keychain-service <service-name>` for the specific item in the macOS login keychain. If Keychain prompts, Allow grants this one lookup. The tool takes one status sample and stores it under ignored `private/tinytuya/`. It prints a status summary without identifiers, credentials or readings. Record the display values and their units at capture time in the private inventory. Keep repeated readings raw until the data-point mapping is independently verified.

## Backfill archived captures

Keep the originals in an ignored, owner-only directory. After validating the device profile, prepare a private CSV with the header `sample,state,power_w`. Use the captured filename and reviewed state (`waiting`, `charging`, `completed`, or `offline`). Supply integer watts or leave power blank when unavailable. Use `completed` with zero watts only when the capture confirms a normal stop. Keep charger reachability separate from charging state. Exclude unverified states and capture failures. Keep those gaps visible in analysis. Use the internal registry UUID for the replacement charger.

```sh
umask 077
run_dir=private/tinytuya/your-run-directory
device_uuid='replace-with-internal-device-uuid'
.venv/bin/python -B -m tools.tinytuya.stage \
  --samples-dir "$run_dir" \
  --reviewed-csv "$run_dir/reviewed.csv" \
  --device-id "$device_uuid" \
  > "$run_dir/staged.tsv"
```

Staging reads timestamps from the originals, validates the whole batch and writes collector TSV. A timestamp has a stable observation identity within the device and source. An exact replay is safe. A changed value for an existing identity is a conflict that requires review. To include a reviewed counter, append both `counter_mwh` and `reset_verified` to the header. Use exact nonnegative milliwatt-hours or a blank field, and `false` unless independent evidence confirms a reset. Use `true` only with a known counter. The three-column format remains valid. Keep all raw data points and real import artifacts private.

After the dedicated PostgreSQL database is approved and migrated, use its private connection settings and an owner-only spool directory dedicated to that database. Keep each import below the 1,000-item spool ceiling and start with an empty spool:

```sh
spool=private/tinytuya/import-spool
mkdir -m 700 "$spool"
smarthome collect "$spool" < "$run_dir/staged.tsv"
smarthome observation replay "$spool"
smarthome session refresh "$device_uuid" tuya_local
```

Check that replay succeeded and the spool is empty before reporting the import complete. Compare source-scoped database readings with the review file and record any gaps. If replay fails, keep the spool and review the error before retrying. The session worker can also process the queued projection.

## Review the private dashboard

Start the Rust API against the approved local database using the loopback API guide. Configure the Next.js server with `SMARTHOME_API_SOURCE=tuya_local`, `SMARTHOME_DEVICE_ID` set to the internal UUID, and the same `SMARTHOME_API_TOKEN` and `SMARTHOME_API_PORT` as the API. Set distinct private `SMARTHOME_DASHBOARD_USER` and `SMARTHOME_DASHBOARD_PASSWORD` values for the browser prompt. Pass the token and password through a local secret source. Use the dashboard package's loopback-bound start script and open `http://127.0.0.1:3001/sessions`. Keep this HTTP view local.

Verify that an unauthenticated request is rejected. Check completion observed separately from exact end, the measured and estimated totals, and coverage. Keep real screenshots, reviewed staging files and backups in the ignored private directory. A schema-level PostgreSQL backup can be restored into an empty isolated database for verification. Use the duplicate-safe staged replay to add the capture to an existing project database.
