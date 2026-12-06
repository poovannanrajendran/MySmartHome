# MySmartHome

A local-first Rust platform for durable smart-home telemetry and EV charging history.

- [Local development](docs/deployment/LOCAL_DEVELOPMENT.md)
- [Local simulator dashboard](docs/deployment/LOCAL_SIMULATOR_DASHBOARD.md)
- [Architecture](docs/architecture/SYSTEM_ARCHITECTURE.md)
- [Project status](docs/project-status.md)
- [Roadmap](docs/roadmap.md)

## Run the simulator

```sh
cargo run --locked -- advance 3 .smarthome-demo
cargo run --locked -- show .smarthome-demo
cargo run --locked -- advance 2 .smarthome-demo
cargo run --locked -- show .smarthome-demo
```

The first command advances through scheduled waiting and the 10 A to 6 A change. The second reads the active session in a new process. The third records a final charging observation and simulated power loss. The interrupted session retains 19.200 kWh of estimated wall energy, with measured energy unknown. Pass a fresh dedicated directory to replay the scenario from the start.
