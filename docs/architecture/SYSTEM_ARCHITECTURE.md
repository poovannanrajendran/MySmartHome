# System architecture

Use a modular monolith with ports and adapters. Start with one Cargo package containing a library and CLI binary. Domain code owns units and session state. The CLI composes the simulator, journal and domain. Extract the application and adapter crates when a second integration or independent dependency boundary warrants it.

```mermaid
flowchart LR
  Owner --> MySmartHome
  MySmartHome --> Charger["EV charger · read-only"]
  MySmartHome --> HA["Home Assistant"]
  MySmartHome --> Octopus["Octopus · read-only"]
```

```mermaid
flowchart LR
  Dashboard --> API["Axum monolith"]
  API --> PG["PostgreSQL"]
  API --> Bridge["TinyTuya helper"]
  Bridge --> EV["EV charger"]
  API --> HA["Home Assistant WebSocket"]
  HA --> Matter["Matter controller"]
```

```mermaid
flowchart LR
  CLI --> Simulator
  CLI --> Journal
  CLI --> Domain
  API --> Application
  Application --> Domain
  Adapters --> Ports["Application ports"]
  Storage --> Ports
```

```mermaid
sequenceDiagram
  participant D as Read-only adapter
  participant A as Ingestion
  participant S as PostgreSQL
  participant W as Session worker
  D->>A: Observation with stable identity
  A->>A: Validate and normalise
  alt PostgreSQL unavailable
    A->>A: Keep observation in durable local buffer
  else PostgreSQL reachable
    A->>S: Commit observation and pending session work
    S-->>A: Durable acknowledgement
  end
  W->>S: Read pending work and observation suffix
  W->>S: Commit summaries, checkpoint and acknowledgement
```

```mermaid
stateDiagram-v2
  [*] --> Unknown
  Unknown --> Idle
  Idle --> Connected
  Connected --> Waiting
  Connected --> Charging
  Waiting --> Charging
  Charging --> Paused
  Paused --> Charging
  Charging --> Completed
  Paused --> Completed
  Charging --> Interrupted: confirmed power loss
  Paused --> Interrupted: confirmed power loss
  Charging --> Faulted
  Idle --> Offline
  Interrupted --> Offline
  Offline --> Idle: rediscovery
```

The production state machine will use verified charger signals, hysteresis and a configurable outage policy. The simulator supplies explicit synthetic states. Production versioned events cover device registration and availability, reading acceptance/rejection, charging transitions, counter resets, tariffs and alerts. Persist external delivery intent with the same transaction as the originating change when outbox delivery is introduced. Consumers deduplicate MQTT messages.

Expose liveness and dependency-based readiness plus bounded authenticated endpoints under /api/v1. Add OpenAPI, pagination, structured errors and SSE with resumable cursors after persistent queries exist.

The release path uses GitHub-hosted CI and an existing private home automation runner with explicit deployment approval. Notifications and reporting can use authenticated n8n webhooks. Rust owns ingestion and persists observations independently of workflow availability. See [deployment](../deployment/PROXMOX_DEPLOYMENT.md).
