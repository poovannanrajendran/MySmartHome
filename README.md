# MySmartHome

When an EV charger loses power, its app can lose the charging history. MySmartHome keeps an independent record in local PostgreSQL. It reconstructs sessions after interruption, separates measured energy from power-based estimates, and shows where observations are missing.

![Synthetic charging session showing measured and estimated energy, an interruption, and its derived explanation](docs/simulator-dashboard.png)

## Current status

The simulator, PostgreSQL observation store, outage spool, session projection, authenticated loopback history API, and simulator dashboard have been implemented and exercised with synthetic data and disposable databases. A scheduled real charge was captured read-only, reconciled against the charger display, and replayed twice into an isolated PostgreSQL database. The resulting session was verified in an authenticated local dashboard. The public demo uses synthetic data. The same session was restored into the persistent development database and verified from the Mac-hosted API and private dashboard. Power-cycle behavior remains to be verified.

Measured, estimated, missing, and simulated values are identified separately in the data model and UI. The sample below is entirely synthetic; it is not a report of household or charger activity.

## Architecture

```mermaid
flowchart LR
  Sim[Deterministic simulator] --> CLI[smarthome CLI]
  CLI --> Journal[Local simulator journal]
  CLI --> Store[PostgreSQL observation store]
  Spool[Durable outage spool] --> Store
  Store --> Worker[Session projection worker]
  Worker --> Store
  Store --> API[Authenticated loopback API]
  API --> Dashboard[Simulator dashboard]
  Charger[EV charger status] -. Read-only capture .-> Import[Reviewed capture staging]
  Import -. validation pending .-> Store
```

The Rust package contains the CLI, domain logic, PostgreSQL adapter, worker, and API. The Next.js dashboard calls the API server-side and defaults to simulator history. An opt-in local view displays reviewed real sessions. See [system architecture](docs/architecture/SYSTEM_ARCHITECTURE.md), [data model](docs/architecture/DATA_MODEL.md), and [security architecture](docs/architecture/SECURITY_ARCHITECTURE.md).

## Quick start: deterministic CLI demo

Install the pinned Rust toolchain listed in `rust-toolchain.toml`. From the repository root, use a fresh, dedicated directory for this run:

```sh
demo_dir="$(mktemp -d)"
cargo run --locked -- advance 3 "$demo_dir"
cargo run --locked -- show "$demo_dir"
cargo run --locked -- advance 2 "$demo_dir"
cargo run --locked -- show "$demo_dir"
```

The first report shows a session after scheduled waiting and a change from 10 A to 6 A. The final report shows simulated power loss and an interrupted session retaining 19.200 kWh of estimated wall energy; measured energy and the exact end time are unknown. The journal is local to `demo_dir`, and each CLI invocation reopens it, demonstrating restart recovery. To replay from the beginning, use another fresh directory. Remove the temporary directory when finished.

## Dashboard demo

With Rust, Node.js, npm and PostgreSQL binaries installed, run:

```sh
sh tools/demo-dashboard.sh "$(pg_config --bindir)"
```

Open the dashboard at `http://127.0.0.1:3001/sessions`. It uses synthetic observations, a disposable PostgreSQL cluster and a per-run token. Press Ctrl-C to stop it and remove the temporary cluster. [Local simulator dashboard guide](docs/deployment/LOCAL_SIMULATOR_DASHBOARD.md)

## Optional local model demo

With an existing local Ollama service and `qwen3.5:4b` installed, run `python3 -B tools/explain_demo_session.py`. The model can select the lead from a fixed set of synthetic evidence. The script prints the stored facts and uses a deterministic fallback if Ollama is unavailable. Dashboard explanations are derived directly from validated session summaries.

## Development and project records

- [Local development setup](docs/deployment/LOCAL_DEVELOPMENT.md)
- [Local history API](docs/deployment/LOCAL_HISTORY_API.md)
- [Project status and verification evidence](docs/project-status.md)
- [Requirements backlog](docs/BACKLOG.md)
- [Roadmap](docs/roadmap.md)
- [Read-only charger runbook](docs/runbooks/TUYA_READ_ONLY.md)
