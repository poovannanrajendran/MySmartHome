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
