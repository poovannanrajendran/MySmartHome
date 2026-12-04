# Product requirements

The household needs historical charging and energy records independent of manufacturer app retention and device availability. Target macOS ARM64 development and Linux AMD64 deployment. The 100-device target requires benchmarks before any capacity claim.

| ID | Required outcome |
|---|---|
| FR-001 | Protocol-specific Tuya, Matter, Home Assistant and MQTT discovery with stable identity across IP changes |
| FR-002 | Editable UUID-based registry with manufacturer, model, type, adapter, external identity, connection, room, capabilities and availability metadata |
| FR-003 | Explicit read and write capabilities. Unsupported readings remain unknown. EV write access is prohibited. |
| FR-004 | Async bounded polling and subscriptions with backoff, jitter, deduplication, time and staleness validation, normalised units and source and quality metadata |
| FR-005 | PostgreSQL telemetry, durable outage buffer, idempotent replay, retention, aggregation, backup and restore |
| FR-006 | Debounced EV sessions with pause, completion, interruption, active duration, statistics, cost and explicit completeness |
| FR-007 | Counter epochs and reset detection, separate measured and estimated energy, bounded integration across gaps |
| FR-008 | Effective-dated decimal tariff calculation across Europe/London boundaries, DST and midnight. Standing charge reported separately. |
| FR-009 | Read-only authorised Octopus import/export tariffs, half-hourly electricity and available gas consumption |
| FR-010 | Configurable EV efficiency and losses, estimated state of charge and range, wall energy and home/public cost comparison |
| FR-011 | Deduplicated public charging history from Electroverse, CSV and manual records, with PDF import deferred |
| FR-012 | Responsive live and historical dashboard with completeness and distinct whole-house and monitored-device totals |
| FR-013 | Authenticated alert delivery with deduplication and cooldown |
| FR-014 | Dry-run audited automation for explicitly authorised non-EV capabilities |
| FR-015 | Filterable CSV and JSON exports with documented units and time semantics |
| FR-016 | Constrained read-only local Ollama insights |

Quality requirements include authenticated APIs, least privilege, bounded resource use, graceful shutdown, structured diagnostics, liveness/readiness, repeatable deployments, migration compatibility and deterministic tests. See the [backlog](../BACKLOG.md) for slice-level acceptance.
