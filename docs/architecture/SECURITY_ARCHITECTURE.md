# Threat model

| Trust boundary / threat | Planned control / verification |
|---|---|
| Discovery files and configuration leak through Git or logs | Ignore known paths, scan reviewed changes and keep secret references separate. Use only allowlisted diagnostic fields. |
| IoT peers spoof identity, replay or send invalid payloads | Bind to adapter identity, authenticate protocol sessions, validate schema, bound parsing and deduplicate. |
| Compromised or misconfigured automation issues charger writes | Omit charger write interfaces and reject EV commands at authorisation and dispatch in any future automation. Test both boundaries. |
| Public API or Matter socket exposes household data | Loopback development, authenticated private access, private controller network and least-privilege credentials. |
| Local file or database loss destroys history | Durable commits, backups and clean restore drills. Fail visibly on storage failure. |
| Simulation contaminates household totals | Explicit source and separate stores/identity namespace. Enforce provenance at ingestion and query time. |
| Untrusted AI output triggers behaviour | Restrict AI to read-only queries and deny access to command execution. |
| Dependency compromise | Pin packages, images and action revisions, review updates and scan the resolved lock and images. |

Keep fabric backups and Tuya/API credentials outside Git. Electrical safety is independent of software indications. The charger must never be switched by an ordinary smart plug or extension strip.
