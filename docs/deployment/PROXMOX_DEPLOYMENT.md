# Proxmox deployment design

```mermaid
flowchart LR
  Client --> Tailnet --> App["Ubuntu AMD64 VM · Compose"]
  App --> PG["Dedicated PostgreSQL database and role"]
  App --> IoT["Scoped IoT LAN"]
  Prometheus --> App
  Grafana --> Prometheus
  App --> n8n
```

Phase 7 will inventory existing services, reserve a dedicated database and credentials, validate VM network boundaries and deploy pinned images. Validate IPv6/mDNS and Thread border-router reachability before selecting Matter network mode. Keep controller and database interfaces private. Prove migration rollback/recovery, persistent telemetry, backup restoration and monitoring before accepting production deployment.
