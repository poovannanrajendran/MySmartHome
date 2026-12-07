# Local development

Verified locally on macOS 26.6.2 ARM64 with Rust/Cargo 1.93.1, rustup 1.29.3 and installed aarch64-apple-darwin target. CPU model and memory could not be queried in the sandbox. Docker CLI 29.9.3 and Compose 5.7.1 are installed. Docker socket returned permission denied. The existing virtual environment has Python 3.15.2 and TinyTuya 1.21.2. Git, gh, rg, jq, psql and Gitleaks are available. Cargo nextest, llvm-cov and deny were absent from the available Cargo commands.

Keep the existing snapshot and virtual environment local. Follow the [test strategy](../testing/TDD_STRATEGY.md) for verification.

The workspace pins Rust 1.93.1. The first simulator uses only the standard library. An explicitly passed state directory stores `events.v1` and an advisory writer lock. The journal is a bounded fixture prefix with a version header, published by syncing a temporary file and atomically renaming it. A reader reconstructs the session from the committed prefix. Use a dedicated directory on a local filesystem that supports file locks and atomic rename. The synthetic observations use elapsed virtual seconds. Integration uses constant power over each fixture-defined charging interval and excludes the interval ending at power loss. The fixture has one interrupted session and uses a demo-only session number.

This journal validates restart behaviour in the first milestone. Production ingestion needs device and reading identities, clock and gap validation, durable buffering and persisted PostgreSQL session state.

Reuse the existing MacBook PostgreSQL, n8n and Ollama services. Keep runtime inventory in ignored private files. Obtain approval before creating the dedicated `mysmarthome_dev` and `mysmarthome_test` databases and least-privilege roles. Shared database credentials belong in a secure store. The migration fixture uses a temporary Unix-socket-only cluster with the installed PostgreSQL binaries. Run `sh tests/postgres/run-local.sh /absolute/path/to/postgresql/bin`. It creates and cleans up its own cluster and ignores inherited database connection settings.

Prefix approved n8n workflows with MySmartHome - DEV -. Export only sanitised definitions. Keep n8n unavailable-path tests and core ingestion independent of n8n. Reuse installed Ollama models when optional read-only analytics is added.

To verify the Rust observation CLI as well as the SQL migration, build the locked binary and pass its absolute path to the harness:

```sh
cargo build --locked
sh tests/postgres/run-local.sh /absolute/path/to/postgresql/bin "$PWD/target/debug/smarthome"
```

The synthetic CLI uses explicit PostgreSQL Unix-socket settings. It tests exact retries, conflicting identities, chronological reads across process invocations and UTC timestamps. The legacy `observation list` command is for small fixtures. Use bounded history for interactive reads:

```text
smarthome observation history <device-uuid> <source> <limit> [cursor-time cursor-id]
```

History returns up to 1,000 rows per page in ascending observation time and ID order. Output contains the percent-encoded observation ID, UTC timestamp, state, and watts or `missing`, separated by `|`. Pass the two values from the `next_cursor` line as separate arguments with the same device and source. `next_cursor=none` marks the end. Pages reflect committed data at query time. A late observation ordered before a previously issued cursor requires restarting the read to see it. Apply the history index migration before using this path for larger datasets.

For authenticated HTTP access on the development machine, see the [local telemetry history API](LOCAL_HISTORY_API.md).

The PostgreSQL acceptance harness also runs the session CLI. With the existing Unix-socket connection variables set for an isolated test database, use `smarthome session list <device-uuid> <source> <limit> [max-gap-seconds]`. It reconstructs the oldest sessions from stored observations and reports whether the limit cut off the result. The default maximum interval for power estimation is 900 seconds.

A charging observation opens a session. Waiting breaks estimated energy coverage while keeping the session open. Offline marks an interruption; the exact end remains unknown. The energy estimator holds the previous power over intervals bounded by two charging observations with known power and a gap within the configured limit. It reports covered seconds and an estimate in Wh separately from measured energy. An uncovered estimate stays unknown. Session anchors are reproducible on unchanged history and can change if an earlier observation is later inserted. The CLI bounds the number of sessions returned. See the [local history API](LOCAL_HISTORY_API.md) for the bounded durable projection and counter coverage.

For the local outage spool, pass a dedicated owner-only directory on a local filesystem. Put real project state beneath the ignored private directory. The caller supplies already-normalised observations and retries replay when its PostgreSQL socket is reachable:

```sh
smarthome observation buffer <state-directory> <device-uuid> <source> <id> <utc-time> <state> <power-w-or-missing>
smarthome observation replay <state-directory>
```

Enqueue validates and syncs the local queue without opening PostgreSQL. Replay acknowledges items in order after PostgreSQL commits an insert or confirms an exact retry. With the current FIFO policy, a conflicting or invalid item stops replay and retains it and any later entries for review. Avoid editing the spool while any producer or replay process is running.

The spool is limited to 1,000 records and 1 MiB. A full spool rejects a new item visibly and preserves earlier items. A manual replay invocation acknowledges at most 1,000 items. A separate consumer lock serialises database replay while producers use the queue lock only for local file operations. Use one spool per PostgreSQL destination. Production capacity validation remains open.

For a continuous producer of pre-normalised observations, start `smarthome collect <state-directory>` with the same dedicated socket connection variables. Supply one UTF-8 line per observation, up to 4,096 bytes including the newline. Separate these fields with tabs in order: device UUID, source, observation ID, UTC timestamp, state, and watts or `missing`. Append two fields together to carry a counter: exact nonnegative milliwatt-hours or `missing`, then `true` or `false` for independently verified reset evidence. The same optional pair follows power on `observation ingest` and `observation buffer`. Six-field inputs remain valid.

The collector prints `buffered` after a durable local write and retries FIFO delivery while its input is open. A malformed line exits with an error and previous acknowledgements stay durable. At EOF it stops scheduling new attempts, waits for any in-flight replay, and reports the pending count and last retry status. The sender may restart against the same spool to resume delivery. Use the pending count to determine whether more work remains. A conflicting entry stays queued and blocks later entries until resolved. Polling the charger, managing a supervised service and surfacing live queue metrics are separate deployment work.

## Connect to the existing container PostgreSQL

Unix sockets remain the default. On a Mac whose existing PostgreSQL container exposes a local TCP port, explicitly set `SMARTHOME_PG_TRANSPORT=loopback-tcp` and `PGHOST=127.0.0.1`. Set `PGPORT` to the configured port, `PGDATABASE` to the approved project database and `PGUSER` to its dedicated role. Supply `PGPASSWORD` only to the Rust process from Keychain or the approved local secret source. The TCP mode accepts the literal IPv4 loopback address. Use the local history API guide to verify readiness and the [charger runbook](../runbooks/TUYA_READ_ONLY.md#review-the-private-dashboard) to verify stored live sessions.

## Try generic metrics in an isolated database

Use an authorised project database with migration `0011_generic_metrics.sql` applied, or run the disposable PostgreSQL acceptance harness with the built CLI. This example uses synthetic device UUIDs and upstream identities:

```sh
plug=00000000-0000-0000-0000-000000000081
sensor=00000000-0000-0000-0000-000000000082
smarthome device register "$plug" simulator demo-plug "Demo plug" plug simulator
smarthome device register "$sensor" simulator demo-sensor "Demo sensor" sensor simulator
smarthome metric declare "$plug" power_w W gauge
smarthome metric declare "$sensor" temperature_c degC gauge
smarthome metric ingest "$plug" simulator sample-1 power_w 2026-01-01T00:00:00Z 42 measured missing
smarthome metric ingest "$sensor" simulator sample-1 temperature_c 2026-01-01T00:00:00Z 19.5 measured missing
smarthome metric history "$sensor" simulator temperature_c 10
```

The last two input fields are quality (`measured`, `estimated` or `missing`) and the counter epoch identifier or `missing`. Supply `missing` for the value only with missing quality. Units come from the declaration. History returns JSON ordered by time and stable ID, limited to 1–1,000 readings per request. Numeric values are decimal strings. Simulated readings keep the simulator source even when a fixture labels the value as measured. Use only synthetic identities in examples and public Git.
