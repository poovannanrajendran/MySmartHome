# Data model

Phase 2 uses PostgreSQL with UTC timestamptz, UUID identity, stable source observation IDs and exact numeric values. Partition/index from actual retention and query plans. Store source provenance and quality explicitly, with separate namespaces for simulation and hardware.

```mermaid
erDiagram
  DEVICE ||--o{ CAPABILITY : declares
  DEVICE ||--o{ CONNECTION : uses
  DEVICE ||--o{ TELEMETRY : reports
  DEVICE ||--o{ DEVICE_EVENT : emits
  DEVICE ||--o{ SESSION : records
  DEVICE ||--o{ COUNTER_EPOCH : tracks
  SESSION ||--o{ SEGMENT : contains
  TARIFF ||--o{ RATE : defines
  VEHICLE o|--o{ SESSION : uses
```

Use unique keys on adapter/external identity and source/observation/metric. Index device/metric/observed time, charging start and pending outbox delivery. Restrict connection metadata to secret references. Track observed and received timestamp, unit and quality per reading. Persist session and tariff snapshots used in cost calculations. Keep aggregates rebuildable. Plan public charging imports, alerts, automation rules, audit records and outbox as consumers are implemented.

The counter continuity domain uses integer milliwatt-hours. A verified reset starts a new epoch and reports no consumption for the reset interval. An unverified drop preserves the last valid reading; a later recovery reanchors without attributing a delta across that ambiguity. Long intervals are marked as gaps. The domain models measured counter deltas separately from power-based estimates. Observations can carry an exact counter reading and independently verified reset evidence. The projection commits the epoch, last valid reading, ambiguous-drop state and active-session measured accumulator with the device/source checkpoint. It assigns a delta only between consecutive charging observations in the same session. Missing readings, resets and long gaps leave affected intervals uncovered. Coverage describes the observed charging intervals. The verified hardware counter mapping remains a prerequisite for live use.

The tariff domain accepts effective-dated rate versions sorted by UTC second. Each version covers a complete Europe/London local day with non-overlapping half-open minute bands. It prices constant-power UTC intervals with an exact rational micro-pence result and rounds only when explicitly requested. Midnight, clock changes and version boundaries are handled as actual elapsed UTC time. Repeated local minutes use the same configured band for both occurrences. The calculation covers energy rates only and leaves household standing charges separate. Tariff persistence and association with measured or estimated session segments remain pending.

The durable session projection refreshes for a device and source from a consistent PostgreSQL observation snapshot. A trigger coalesces insert work by scope. Exact replays leave the pending work and generation unchanged. A versioned checkpoint stores the active anchor, prior sample, covered microseconds, watt-microseconds and quality flags. Ordered appends can continue an active session from that state. Late observations and legacy checkpoints replay in bounded pages and preserve summaries before a safe offline boundary. Page boundaries carry the active session and exact counter checkpoint in memory within the same database transaction. Summary rows, the generation, refresh time, checkpoint and pending-work acknowledgement commit together. The read API checks freshness against pending work and rejects cursors from earlier generations. Session anchors can change when late observations shift the reconstructed start. Late data in a counter-bearing scope requires bounded replay from the beginning to preserve epoch identity. Recovery beyond 1,000 rebuilt sessions and retention-aware freshness remain open.

An oversized ordered backlog keeps a pending row across bounded commits. Each batch records its last consumed ordering key in the checkpoint and records the first remaining key and count in the pending row. The read API exposes the latest committed generation with `stale=true` until the final batch acknowledges the remaining work.

## Generic device metrics

Migration `0011` adds `devices`, `device_metrics` and `metric_readings`. The registry binds an internal UUID to a source namespace and external identity. It records the display name, device type and adapter. Use a separate source namespace for simulations and distinct upstream identity scopes. Device declarations define which metric is supported, its canonical unit and whether it is a gauge or cumulative counter.

A poll can produce multiple rows under the same upstream reading ID. Uniqueness is scoped to device, source, metric and reading ID. An identical retry is idempotent, and a changed payload for that identity is a conflict. Metrics use exact decimal values with up to six fractional digits, an observed UTC time and explicit quality. Missing values are null. Counter epochs are optional source evidence, and gauges reject epochs. Use a new metric key if the unit or meaning changes so older rows keep their interpretation.

Generic metric writes use their own tables and never feed the EV session queue. The existing charger observations and projections retain their schema and identity. Existing charger device IDs can be registered when onboarding is ready. Scheduled collection, generic outage buffering, automatic counter continuity, retention and registry editing remain follow-ups.
