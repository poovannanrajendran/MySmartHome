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

Use the existing Home Server Automation Runner for approved release deployment. Confirm its repository, supported invocation, secret source, approval and rollback before integration. Keep public GitHub Actions on hosted runners. Privileged deployment must consume an approved release and verify the image, back up the database, apply migrations, run liveness and smoke checks, record the release, and have a documented restore and rollback procedure.

Reuse existing PostgreSQL, n8n, Prometheus, Grafana, reverse proxy, Tailscale and backup services after live validation. Provision only the approved isolated application database and role. Prefix approved n8n workflows with MySmartHome - PROD -. Store actual topology and access notes under the ignored private directory.
