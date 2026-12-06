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

- FR-004–007 partially verified. The Rust observation CLI and disposable PostgreSQL tests cover replay identity, outage spooling and session reconstruction. Counter continuity is tested in the domain. Scheduled source polling, production query bounds, runtime queue metrics, durable counter epochs and measured session totals remain open.
- FR-001/003. Free authorisation, app linking, key retrieval and one status read succeeded. Compare data points against the physical charger display before enabling a normalised profile. Keep the retired and replacement identities distinct.
- FR-008. Build the tariff engine using synthetic, effective-dated rates. Add storage and session integration after the domain passes DST and exact-cost checks. Actual contracted rates require authorised tariff information.
- FR-013 and deployment. Validate webhook authentication, the existing runner release command, privilege model and recovery before provisioning or production rollout.

The headless collector now accepts pre-normalised observations from stdin and automatically retries PostgreSQL delivery from the spool. Follow with query bounds, queue health metrics and a verified hardware-profile producer. The tariff domain now passes exact-cost and clock-change tests. Next persist configurable rate versions and apply them to covered session intervals.

FR-004/005/006/012/015 now have date-filtered telemetry pages, durable session summaries with generation-aware pagination, automatic worker refresh, OpenAPI and a simulator-only dashboard. The worker drains oversized ordered appends in bounded batches from precise active-session checkpoints and uses atomic bounded replay for late observations. Next persist counter epochs and verify measured session energy with synthetic fixtures. Oversized fallback replay, retention-aware freshness, export and production authentication remain open. Keep live charger validation paused until the owner resumes it.
