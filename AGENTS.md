# MySmartHome agent guide

At session start read this file, docs/project-status.md and docs/BACKLOG.md, inspect Git status, and review the relevant ADRs. Select the next incomplete requirement and run an acceptance test that fails for the expected reason before implementing. Keep the simulator deterministic with isolated state directories.

Keep the EV charger read-only across every layer. Obtain authorisation before hardware access, infrastructure changes, destructive operations or external publication. Keep device IDs, network inventory, local keys, credentials and raw payloads private. Use synthetic fixtures and report measured, estimated, missing and simulated data explicitly.

At session end run relevant tests, fmt and Clippy, review the diff and check for secrets. Update project status, requirement coverage, blockers, verification evidence and the next task. Keep the engineering record in the repository.

## Delegated implementation

The orchestrator owns milestone scope, acceptance criteria, approvals, integration, final verification and Git checkpoints. Assign each build agent a bounded set of files, related requirements, failure cases and verification commands. Agents coordinate interfaces before editing and report actual Red, Green and Refactor evidence. Integrate only after reviewing the combined diff and rerunning the relevant checks. Use parallel assignments for independent work with clear ownership.
