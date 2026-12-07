# Prioritised backlog

| Priority | Requirements | Acceptance criteria |
|---|---|---|
| P0 | FR-003–007 simulator slice | Waiting creates no session. 240 V gives 2400 W at 10 A and 1440 W at 6 A in one session. Offset-based virtual time makes five hours at each current reproducible. Power loss preserves history and marks the session interrupted. A restarted CLI reconstructs active and interrupted sessions. |
| P1 | FR-002–007 | PostgreSQL constraints prevent duplicate observations. Outage replay survives restart. Counter reset establishes a new baseline and gaps remain explicit. Sessions survive pauses and reconnects according to policy. |
| P1 | FR-008 | Decimal price calculation passes midnight, effective-date boundaries and both Europe/London clock changes. |
| P2 | FR-001, FR-003–007, FR-015 | Authorised read-only charger status matches verified displays; history survives a power cycle and exports use documented units. |
| P3 | FR-012, FR-015 | Authentication, error contracts, pagination, device filters, live updates and historical views pass end-to-end tests. Measured and estimated totals remain separate. |
| P4 | FR-001–004, FR-014 | Model capabilities from actual HA/Matter entities, preserve fabrics and reject all EV control. Non-EV commands require explicit permissions and audit. |
| P5 | FR-009–011 | Ingest authorised consumption and public charging, deduplicate records and keep household meter and device totals distinct. |
| P6 | FR-013 | Authenticated alert delivery handles retries and cooldown. Operate backup/restore and monitoring on AMD64. |
| P7 | FR-016 | Local model queries approved read-only views and cannot dispatch actions. |

### Current checkpoint

- FR-004–007 partially verified. The Rust observation CLI and disposable PostgreSQL tests cover replay identity, outage spooling and session reconstruction. Counter continuity is tested in the domain. Scheduled source polling, production query bounds, and runtime queue metrics remain open. Synthetic observations verify durable counter epochs and measured session coverage.
- FR-001/003. Free authorisation, app linking, key retrieval and one status read succeeded. Compare data points against the physical charger display before enabling a normalised profile. Keep the retired and replacement identities distinct.
- FR-008. Build the tariff engine using synthetic, effective-dated rates. Add storage and session integration after the domain passes DST and exact-cost checks. Actual contracted rates require authorised tariff information.
- FR-013 and deployment. Validate webhook authentication, the existing runner release command, privilege model and recovery before provisioning or production rollout.

The headless collector now accepts pre-normalised observations from stdin and automatically retries PostgreSQL delivery from the spool. Follow with query bounds, queue health metrics and a verified hardware-profile producer. The tariff domain now passes exact-cost and clock-change tests. Next persist configurable rate versions and apply them to covered session intervals.

FR-004/005/006/012/015 now have date-filtered telemetry pages, durable session summaries, bounded ordered refresh and a simulator-only dashboard with derived explanations. Prioritise end-to-end read-only hardware validation next. Recovery beyond 1,000 rebuilt sessions, retention-aware freshness, export and production authentication remain open.

### Portfolio follow-ups

| Priority | Requirements | Acceptance criteria |
|---|---|---|
| Next | FR-001, FR-003–007, FR-015 | Verify one read-only charge against the physical display, stage validated telemetry, replay it idempotently, and verify the session in an authorised development dashboard. Preserve private data boundaries for the public demo. |
| Next | Repository licensing | Apply the owner's selected licence and verify the README identifies it. |
| Later | Phase 1, FR-003–007 | Introduce typed state, source, identity, time and errors at boundaries. Adopt CLI derive parsing and structured tracing with compatible invocation and secret-safe logs. |
| Later | FR-005, FR-006, FR-012 | Compare bounded pooling with SQLx migration costs. Migrate only with equivalent restart, backfill, ordering and concurrency tests. Expand Rust integration coverage alongside the PostgreSQL and HTTP acceptance harness. |
| Later | FR-016 | Explain an approved stored session using a local model behind explicit opt-in. Supply only bounded session facts, verify model selections, and preserve deterministic fallback. Keep the model outside device control and ingestion. |
| Later | FR-005, FR-006, FR-015 | Extend paged fallback beyond 1,000 rebuilt sessions while preserving atomic publication and epoch continuity. |
| Later | Phase 7 | Add an isolated container demo build if it improves onboarding. Verify repeatable startup and teardown with synthetic data on both target architectures. |
