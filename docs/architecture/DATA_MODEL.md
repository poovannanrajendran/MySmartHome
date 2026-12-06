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

The counter continuity domain uses integer milliwatt-hours. A verified reset starts a new epoch and reports no consumption for the reset interval. An unverified drop preserves the last valid reading; a later recovery reanchors without attributing a delta across that ambiguity. Long intervals are marked as gaps. The domain models measured counter deltas separately from power-based estimates. Persisting epochs and integrating them into session reconciliation requires the verified counter mapping and a storage migration.

The tariff domain accepts effective-dated rate versions sorted by UTC second. Each version covers a complete Europe/London local day with non-overlapping half-open minute bands. It prices constant-power UTC intervals with an exact rational micro-pence result and rounds only when explicitly requested. Midnight, clock changes and version boundaries are handled as actual elapsed UTC time. Repeated local minutes use the same configured band for both occurrences. The calculation covers energy rates only and leaves household standing charges separate. Tariff persistence and association with measured or estimated session segments remain pending.

The durable session projection is rebuilt explicitly for a device and source from a consistent PostgreSQL observation snapshot. The refresh serialises competing rebuilds for that scope. Summary rows, the generation, refresh time and input count commit together. An observation replay with the same identity and payload leaves the durable input unchanged. A new observation makes the projection stale until rebuilt. Freshness relies on append-only observations. The read API orders by observed start and anchor ID and rejects cursors from earlier generations. Session anchors can change when late observations shift the reconstructed start. Incremental refresh, retention-aware freshness and persisted counter-based energy remain future work.
