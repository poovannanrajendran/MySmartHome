# Project status

## 2026-12-04 — Offline simulator milestone verified

Initial inspection found an existing Python environment and a private TinyTuya snapshot, with no Git metadata or project source. Local Git was initialised after adding ignore rules. See [local development](deployment/LOCAL_DEVELOPMENT.md) for the tool inventory. The single snapshot record matches supplied protocol, address and product metadata. Smart Life identity comparison and charger data-point validation remain pending.

One Rust package holds the CLI and library. The deterministic fixture reports scheduled waiting, 240 V charging at 10 A and then 6 A, a final sample and power loss. The CLI reconstructs a single active or interrupted session from its versioned local journal. The final report retains 19.200 kWh estimated wall energy and marks measured energy and exact end time unknown. FR-003–007 have partial simulator coverage. The full device capability model, production ingestion, measured counters and production session policy remain pending.

Red was observed for the CLI acceptance tests with the placeholder binary. Green was verified on macOS ARM64 with pinned Rust 1.93.1. All three CLI tests passed, covering current change and restart replay, malformed journal preservation and concurrent advances. Formatting, locked check, Clippy with warnings denied and locked workspace tests passed. The manual CLI run reproduced the active and interrupted reports across independent processes. GitHub Actions is configured for Linux and macOS and awaits its first remote run.

## Blockers and next slice

Docker daemon access in this session was denied. PostgreSQL integration and the Linux AMD64 runner remain unverified. Dependency candidates are researched, with per-version advisory and compatibility checks open before adoption. No live device or production infrastructure access was used.

Next implement stable observation identity and duplicate-safe session projection against isolated PostgreSQL, starting with a failing replay test. Keep the simulator fixture for regression and add pause/reconnect/reset scenarios as the production policy is introduced.
