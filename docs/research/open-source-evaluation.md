# Open-source evaluation

2026-12-04. Versions are upstream release or published manifest evidence and are independent of what is installed or selected. A release is a maintenance signal. Latest meaningful commits, advisory clearance, target builds and coverage percentages remain unverified where unspecified. Before adoption, review the selected release and lockfile against upstream advisories, OSV/RustSec, release history and both target builds. No external package is needed by the first slice.

## Device integration

| Project | Verified release / evidence | Decision and risk |
|---|---|---|
| [TinyTuya](https://github.com/jasonacox/tinytuya/releases/latest) | 1.21.2, also installed on ARM64 | Preferred reference bridge. [Upstream protocol notes](https://github.com/jasonacox/tinytuya/blob/master/PROTOCOL.md) describe 3.5 negotiation and authenticated GCM. Expose only a versioned read-only subprocess contract. Verify selected Python crypto backend, target installation and device response. |
| [rustuya](https://github.com/3735943886/rustuya) | [0.4.7 manifest](https://docs.rs/crate/rustuya/0.4.7/source/Cargo.toml), and [core documentation](https://docs.rs/crate/rustuya-core/0.4.7) | Native candidate with v3.5 session negotiation and GCM evidence, plus a Tokio driver. Pre-1.0 API risk. Charger parity, target builds, wrong-key behaviour and reconnect evidence remain open. Keep bridge until verified. |
| [rs-matter](https://github.com/project-chip/rs-matter) | Upstream Rust stack | Stack-level integration would make this project responsible for commissioning, persistent fabrics and controller lifecycle. Defer. |
| [rs-matter-server](https://github.com/mrfyda/rs-matter-server/releases/latest) | 0.1.7, upstream claims matterjs-server WebSocket compatibility | Experimental. Verify pairing, subscriptions, energy clusters, Thread, cold restart, backups and fabric recovery on disposable test infrastructure. Pre-1.0 and real-network integration risk. |
| [Home Assistant Core](https://github.com/home-assistant/core/releases/latest) | 2026.12.0 | Reuse [documented WebSocket API](https://developers.home-assistant.io/docs/api/websocket/) for inventory and state subscriptions. Keep service calls out of the read adapter. |
| [Python Matter Server](https://github.com/home-assistant-libs/python-matter-server/releases/latest) | 8.1.2, repository redirects to matter-js | Reference for existing installations. [Home Assistant migration FAQ](https://github.com/home-assistant/apps/blob/master/matter_server/MIGRATION_FAQ.md) records the supported move to Matter.js in Matter app 9.0. |
| [matter.js](https://github.com/matter-js/matter.js/releases/latest) and [matterjs-server](https://github.com/matter-js/matterjs-server/releases) | 0.18.1 SDK and 1.5.2 server release evidence | Preferred via supported HA Matter app. Evaluate IPv6/mDNS and Thread infrastructure before deployment. |
| [LocalTuya](https://github.com/rospogrigio/localtuya/releases/latest) | 5.2.5 | HA integration and device diagnostics reference. No verified 3.5 charger compatibility. |
| [Tuya Local](https://github.com/make-all/tuya-local/releases/latest) | 2026.11.2 | Reference for profile layout and device-specific scaling. Verify actual charger signals independently. |
| [Tuya IoT Python SDK](https://github.com/tuya/tuya-iot-python-sdk) | Vendor cloud SDK | Reference for authorised cloud account workflows. Unnecessary for local polling. |

## Rust and test tooling

Manifest links provide version, licence and declared minimum Rust version where available. Proposed features and platform compatibility require verification at adoption. In particular SQLx 0.9.1 declares Rust 1.94, above the installed 1.93.1.

| Candidate | Upstream evidence | Recommendation |
|---|---|---|
| [Tokio](https://github.com/tokio-rs/tokio) | [1.54.1](https://docs.rs/crate/tokio/latest/source/Cargo.toml), MIT, Rust 1.85 | Reuse for timed and bounded I/O. |
| [Axum](https://github.com/tokio-rs/axum) | [0.8.9](https://docs.rs/crate/axum/latest/source/Cargo.toml), MIT, Rust 1.80 | Reuse typed HTTP routes and middleware when API starts. |
| [SQLx](https://github.com/launchbadge/sqlx) | [0.9.1](https://docs.rs/crate/sqlx/latest/source/Cargo.toml), MIT/Apache-2.0, Rust 1.94 | Reuse PostgreSQL, select compatible audited release or change pinned toolchain when Phase 2 starts. |
| [Serde](https://github.com/serde-rs/serde) | [1.0.229](https://docs.rs/crate/serde/latest/source/Cargo.toml), MIT/Apache-2.0, Rust 1.56 | Reuse at JSON boundaries. |
| [Reqwest](https://github.com/seanmonstar/reqwest) | [0.13.5](https://docs.rs/crate/reqwest/latest/source/Cargo.toml), MIT/Apache-2.0, Rust 1.85 | Reuse for Octopus and outbound webhooks, validate TLS features. |
| [Tracing](https://github.com/tokio-rs/tracing) | [0.1.44](https://docs.rs/crate/tracing/latest/source/Cargo.toml), MIT, Rust 1.65 | Reuse for structured spans in long-running components. |
| [rumqttc](https://github.com/bytebeamio/rumqtt) | [0.25.1](https://docs.rs/crate/rumqttc/latest/source/Cargo.toml), Apache-2.0, Rust 1.64 | Reuse for MQTT. Integration risk is reconnect, backpressure and duplicate delivery. |
| [RustCrypto AEADs](https://github.com/RustCrypto/AEADs), [MACs](https://github.com/RustCrypto/MACs) | [AES-GCM 0.11.1](https://docs.rs/crate/aes-gcm/latest/source/Cargo.toml), MIT/Apache-2.0, Rust 1.85 | Reuse via native candidate or protocol-specific implementation only after validation. Never implement primitives locally. |
| [testcontainers](https://github.com/testcontainers/testcontainers-rs) | [0.28.0](https://docs.rs/crate/testcontainers/latest/source/Cargo.toml), MIT/Apache-2.0, Rust 1.88 | Evaluate against a CI PostgreSQL service. Requires a reachable isolated daemon. |
| [wiremock](https://github.com/LukeMathWalker/wiremock-rs), [mockall](https://github.com/asomers/mockall) | [0.6.5](https://docs.rs/crate/wiremock/latest/source/Cargo.toml), [0.15.0](https://docs.rs/crate/mockall/latest/source/Cargo.toml) | HTTP fault fixtures when needed. Prefer small fakes for simple ports. |
| [proptest](https://github.com/proptest-rs/proptest), [insta](https://github.com/mitsuhiko/insta) | [proptest manifest](https://docs.rs/crate/proptest/latest/source/Cargo.toml), [insta 1.49.0](https://docs.rs/crate/insta/latest/source/Cargo.toml) | Use property tests for time/energy, snapshots only for stable public representations. |
| [nextest](https://github.com/nextest-rs/nextest), [llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) | Release evidence 0.9.152, 0.9.3, 0.22.3, 0.13.2 respectively | Phase in test execution, coverage, dependency policy and native parser fuzzing. Validate toolchain and runner prerequisites before making required. |

Review Chrono/chrono-tz, rust_decimal, UUID, Secrecy, Clap, Thiserror and Anyhow at their first integration points. Use integer watt-seconds in the current simulator and decimal for tariffs.

## References and build decisions

- [Rust API template](https://github.com/jaxkodex/rust-api-template) and [RealWorld Axum/SQLx DDD](https://github.com/CaptainCollie/realworld-rust-axum-sqlx-ddd) are layout references. Preserve an inner domain without infrastructure dependencies and build the small workspace directly.
- [Octopus endpoint guide](https://developer.octopus.energy/rest/guides/endpoints/) is the contract for a narrowly scoped read-only adapter. Use actual authorised rates and effective dates.
- Use the documented Home Assistant WebSocket contract. A reusable Rust HA client has yet to be qualified.
- [MQTT building simulator](https://github.com/mroeb/mqtt-building-simutator) demonstrates smart-building MQTT integration. Build project-specific virtual-time fixtures for charger state and arithmetic.
- [Emoncms](https://github.com/emoncms/emoncms) informs energy chart and aggregation design. Its separate stack is outside the first milestone.

## PostgreSQL observation adapter decision

The first synchronous observation CLI uses rust-postgres `postgres` 0.19.14. Upstream declares Rust 1.85 and the project builds it with pinned Rust 1.93.1 on macOS ARM64. This scope requires typed PostgreSQL parameters and transactions from a CLI. The eventual async service pool and migration runner are separate decisions. [Upstream crate manifest](https://github.com/rust-postgres/rust-postgres/blob/master/postgres/Cargo.toml)

The lock resolves postgres-protocol 0.6.13, ctutils 0.4.8 and Tokio 1.54.1. These versions are outside the affected ranges of the advisory entries reviewed for those packages. Full lockfile advisory CI remains a separate verification task. [PostgreSQL protocol advisory](https://rustsec.org/advisories/RUSTSEC-2026-0180.html) · [ctutils advisory](https://rustsec.org/advisories/RUSTSEC-2026-0385.html) · [Tokio advisories](https://rustsec.org/advisories/RUSTSEC-2026-0386.html)

## London time-of-use domain dependencies

The tariff calculation uses `chrono` 0.4.42 without default features and `chrono-tz` 0.10.4, pinned in the manifest and lock. The published packages declare Rust 1.62 and 1.65 respectively and use MIT or Apache-2.0 licensing. The timezone package embeds IANA 2025b rules. Review timezone rule changes when updating the lock. [Chrono manifest](https://docs.rs/crate/chrono/0.4.42/source/Cargo.toml) · [chrono-tz source](https://docs.rs/crate/chrono-tz/0.10.4/source/)
