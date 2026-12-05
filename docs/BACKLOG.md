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

- FR-004/005 partially verified: PostgreSQL and Rust CLI acceptance cover exact retries, conflicting identities and fabricated offline power. Session recovery, bounded application queries and outage buffering remain open.
- FR-001/003: Free authorisation, app linking, key retrieval and one status read succeeded. Correlate data points with the physical display before enabling a normalised profile. Keep the retired charger identity distinct from its replacement.
- FR-013 and deployment: validate webhook authentication, runner release invocation, privilege model and recovery before provisioning or production rollout.

The Rust observation CLI now passes isolated acceptance for exact retries, conflicting identities and ordered reads across invocations. Next implement restart-safe session recovery and bounded application queries, then add durable outage buffering.

The session CLI now reconstructs active and interrupted charging from stored observations, with explicit estimated-energy coverage. Next prove durable outage buffering and replay after restart. Build the charger profile only after display-based data-point verification using the new single-target capture tool.

The operator-invoked spool now accepts synthetic observations without PostgreSQL and replays in FIFO order with exact-retry deduplication. Next integrate it with automatic collection and bounded retry, add queue health metrics and conflict operations, and persist counter epochs independently of estimated session energy.
