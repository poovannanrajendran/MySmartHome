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

The synthetic CLI uses explicit PostgreSQL Unix-socket settings. It tests exact retries, conflicting identities, chronological reads across process invocations and UTC timestamps. Readback is intended for a small test fixture. An application-facing query will need pagination and a bounded response.
