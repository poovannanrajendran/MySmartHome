# Local simulator dashboard

The dashboard reads synthetic history through the authenticated Rust API. Next.js fetches it on the server and keeps the token there. The API and dashboard listen on loopback.

Install the pinned Rust toolchain, Node.js with npm, OpenSSL and PostgreSQL binaries. From the repository root run:

```sh
sh tools/demo-dashboard.sh "$(pg_config --bindir)"
```

If `pg_config` is absent or points to a different installation, pass the absolute PostgreSQL bin directory containing `initdb`, `pg_ctl` and `psql`. The launcher builds the Rust binary and dashboard, installs dashboard dependencies from the lockfile when needed, and creates a temporary socket-only PostgreSQL cluster. It applies the migrations, inserts synthetic observations, refreshes the session projection and starts both services.

Open [the simulator dashboard](http://127.0.0.1:3001). The history includes scheduled waiting, charging at 2.40 kW and 1.44 kW, and simulated power loss. Select **View sessions** for the stored projection. It shows measured and estimated energy, an interruption with unknown exact end time, and a derived explanation based on the stored summary.

Press Ctrl-C in the launching shell to stop the services and remove the temporary database. Set `SMARTHOME_DEMO_PORT` to a free port if port 3001 is in use. The API binds to an automatically selected free port. See the [local API guide](LOCAL_HISTORY_API.md) for subsequent refreshes in a separately managed development environment.
