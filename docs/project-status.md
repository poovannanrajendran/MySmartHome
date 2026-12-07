# Project status

## 2026-12-04 — Offline simulator milestone verified

Initial inspection found an existing Python environment and a private TinyTuya snapshot, with no Git metadata or project source. Local Git was initialised after adding ignore rules. See [local development](deployment/LOCAL_DEVELOPMENT.md) for the tool inventory. The single snapshot record matches supplied protocol, address and product metadata. Smart Life identity comparison and charger data-point validation remain pending.

One Rust package holds the CLI and library. The deterministic fixture reports scheduled waiting, 240 V charging at 10 A and then 6 A, a final sample and power loss. The CLI reconstructs a single active or interrupted session from its versioned local journal. The final report retains 19.200 kWh estimated wall energy and marks measured energy and exact end time unknown. FR-003–007 have partial simulator coverage. The full device capability model, production ingestion, measured counters and production session policy remain pending.

Red was observed for the CLI acceptance tests with the placeholder binary. Green was verified on macOS ARM64 with pinned Rust 1.93.1. All three CLI tests passed, covering current change and restart replay, malformed journal preservation and concurrent advances. Formatting, locked check, Clippy with warnings denied and locked workspace tests passed. The manual CLI run reproduced the active and interrupted reports across independent processes. GitHub Actions is configured for Linux and macOS and awaits its first remote run.

## Blockers and next slice

Docker daemon access in this session was denied. PostgreSQL integration and the Linux AMD64 runner remain unverified. Dependency candidates are researched, with per-version advisory and compatibility checks open before adoption. No live device or production infrastructure access was used.

Next implement stable observation identity and duplicate-safe session projection against isolated PostgreSQL, starting with a failing replay test. Keep the simulator fixture for regression and add pause/reconnect/reset scenarios as the production policy is introduced.

## 2026-12-05 — Infrastructure reuse and PostgreSQL observation checkpoint

Read the authoritative private inventory and relevant linked standards, access, operations and backup pages. Verified the MacBook Docker daemon through scoped terminal access and identified available PostgreSQL, n8n, Prometheus and Ollama services. Confirmed the existing runner VM via trusted SSH. Host authorisation and runner Docker privilege gaps prevent full live reconciliation. Private inventory holds the evidence. No shared resources were provisioned.

The original charger is retired and the replacement was verified against the app by the owner. The latest private snapshot contains one matching Tuya 3.5 record with no key. Continue at free cloud authorisation, QR linking and status-only mapping. No live queries were sent.

The PostgreSQL test first failed because the migration did not exist. After adding it, an isolated PostgreSQL 15 cluster accepted valid observations, ignored an exact replay under the identity constraint, and rejected fabricated power on an offline reading. Formatting, Clippy and all three Rust CLI regression tests passed. The Rust storage adapter, conflicting-replay handling and durable session projection remain pending. Use the approved shared service only after provisioning isolated project resources.

## Replacement charger read-only LAN checkpoint

Smart Life linking succeeded after selecting the data centre matching the app account. The replacement appeared online with Read permission. The retired unit remained a distinct offline entry. The owner stored the local key in Keychain, and a single TinyTuya 3.5 status read from the replacement returned ten data points. An ignored private file holds the raw sample. No setting or control commands were sent. Next compare timestamped status with the display during ordinary standby and charging before assigning meanings or scales.

## Rust observation repository checkpoint

The Rust CLI can ingest synthetic observations into PostgreSQL and read them back across invocations. An exact retry returns duplicate. A retry with the same identity and different payload is rejected and the original remains intact. Reads use observation time and observation ID for deterministic ordering. UTC timestamp shape is validated before connecting. This is part of FR-004/005. Session projection and durable buffering remain pending.

The CLI replay acceptance test was observed to fail against the prior binary. Workspace formatting, check, Clippy, four Rust tests, the SQL migration fixture and Rust CLI replay passed locally using the disposable PostgreSQL 15 socket-only cluster. Shared databases and hardware were outside this verification. Next add a restart-safe session projection and continue display-based charger field validation independently.

Hosted CI for the Rust observation repository checkpoint passed the macOS and Ubuntu workspace jobs and the Ubuntu PostgreSQL acceptance job.

## PostgreSQL session recovery and capture tools

The session CLI reconstructs active and interrupted sessions from durable observations after process restart. In the isolated acceptance fixtures, the 10 A to 6 A transition at the synthetic supply voltage remained one session and reproduced 19.2 kWh of estimated energy with the fixture's explicit gap threshold. Waiting pauses coverage, long or missing-power intervals are flagged, and offline separates the next session. Estimated and measured values remain distinct. This advances FR-005–007. The projection replays observations and bounds output count. Production query windows or durable checkpoints, counter epochs and outage buffering remain pending.

The single-target TinyTuya capture tool passed eight offline tests with synthetic input and an injected backend. It can use a specific login Keychain entry or a hidden prompt and keeps raw values in ignored, owner-only files. This new capture command has not yet been exercised against the charger. The first real sample from the prior manual read remains private and its field meanings are unverified.

Verification for this checkpoint included a failing preimplementation session command and capture test import, then the locked Rust build/check/test suite, formatting, Clippy, shell lint, isolated PostgreSQL CLI and migration acceptance, and the eight offline capture tests. Next add durable outage buffering and compare repeatable read-only samples against the physical display.

Hosted CI for the session recovery and capture checkpoint passed the macOS and Ubuntu workspace jobs and the Ubuntu PostgreSQL acceptance job.

## PostgreSQL outage spool and counter continuity

The operator-invoked Rust spool now writes validated observations to an owner-private local file while PostgreSQL is unreachable. Replay commits FIFO items through the existing repository and acknowledges both inserts and exact duplicates. A conflict stops replay and preserves pending items, without exposing identifiers in diagnostics. A focused concurrent first-use run accepted all five writes. The spool has fixed space and item limits. Continuous scheduling, runtime health and queue conflict administration remain pending.

The domain counter tracker accepts exact integer milliwatt-hours, separates verified reset from an ambiguous drop, retains the last valid reading, and skips publication across unverified continuity or long gaps. Database persistence and merging measured deltas into sessions remain pending. The charger profile still awaits independent display comparison.

The previous binary rejected the new spool command as expected. The final isolated PostgreSQL suite preserved readings during an outage and recovered both a newly committed reading and an already committed exact retry. It also checked conflicts, malformed dates, corrupted spool preservation, permissions and the item cap. The locked Rust checks, 11 Rust tests, shell lint and eight offline capture tests passed. No shared PostgreSQL or charger was contacted.

Hosted CI for the outage spool and counter continuity checkpoint passed the macOS and Ubuntu workspace jobs and the Ubuntu PostgreSQL acceptance job.

## Automatic delivery and tariff domain

The headless collector accepts bounded pre-normalised observation records, acknowledges durable spool writes and retries PostgreSQL delivery while input is open. It keeps enqueue independent of database I/O and serialises competing replay workers per spool. EOF reports pending work after any in-flight attempt; a later process can retry it. This advances FR-004/005. Source polling, a supervised deployment and live queue health metrics remain pending.

The effective-dated tariff domain prices constant-power UTC intervals using configured Europe/London bands and exact rational micro-pence. Seven tests cover the hypothetical £0.504 example, midnight, a mid-minute rate change, both clock changes, invalid coverage and overflow. This advances FR-008. It has no contracted rate values, persistent rate configuration or linkage to session intervals yet.

The collector command and tariff import failed as expected before implementation. The final locked build, check, Clippy, formatting and 18 Rust tests passed. The focused disposable PostgreSQL collector test recovered from a stopped database without manual replay, then verified EOF persistence and redacted malformed-input failure. The comparison of new live charger readings against the display remains pending.

The full disposable PostgreSQL suite and eight offline capture tests passed. The collector fixture now closes its FIFO writer in a subshell before restarting PostgreSQL, so the daemon cannot hold the writer open and prevent EOF. Continue offline with bounded telemetry history for the read-only API and dashboard. Live charger work is paused at the owner's request.

Hosted macOS and Ubuntu workspace checks and Ubuntu PostgreSQL acceptance passed for the collector and tariff checkpoint.

## Bounded telemetry history

FR-004 and FR-015 advance with device- and source-scoped history pages. A UTC timestamp and encoded observation ID cursor gives deterministic ordering through equal timestamps. A forward-only composite index supports the seek. The legacy fixture command remains available. The CLI acceptance test failed at the missing command before implementation. The disposable PostgreSQL suite then passed with tied timestamps, page limits, source and device isolation, cursor escaping and the index check. Formatting, locked Rust check, Clippy and 18 Rust tests passed. Shared PostgreSQL and charger access were outside this checkpoint.

Next build the authenticated read-only history API using synthetic fixtures. Production session query bounds, CSV and JSON export, and display-verified charger mapping remain pending.

Hosted macOS and Ubuntu workspace checks and isolated PostgreSQL acceptance passed for bounded telemetry history.

## Local history API

The loopback Axum service exposes liveness and authenticated device telemetry history. It shares typed pages with the CLI, returns source provenance and missing power as JSON null, and caps concurrent database reads at four. Startup requires a configured bearer token. The router acceptance tests use synthetic readers. The startup test failed before the serve command existed, and the provenance assertion failed before the response included its source. Both passed after implementation. Locked Rust check, formatting, Clippy, 20 Rust tests and disposable PostgreSQL CLI regression checks passed.

The API binds to loopback for development. Readiness, graceful shutdown, OpenAPI, date filters and the dashboard are pending. The initial API tests exercise the router and CLI separately from the real PostgreSQL regression suite. Next verify HTTP through the real PostgreSQL adapter using an isolated cluster and add the synthetic dashboard flow. Charger diagnostics remain paused.

Hosted macOS and Ubuntu workspace checks and disposable PostgreSQL acceptance passed for the initial local history API.

## PostgreSQL HTTP acceptance and simulator dashboard

FR-012 now has a readiness endpoint with bounded database concurrency. The readiness acceptance test first received 404. It now verifies 200 while the observations table is queryable and 503 after PostgreSQL stops. The disposable suite checks the actual HTTP server for authentication, cursor paging, source and device isolation, and missing power represented as null. All 20 Rust tests, locked check and build, formatting and Clippy passed.

The loopback Next.js dashboard reads only authenticated simulator history. It shows per-page power, missing readings, and an accessible observation table with pagination. The dashboard contract tests first failed before its parser and custom-port support existed. Three tests, TypeScript, the production build and npm audit passed. The browser checks used a synthetic mock at desktop and 390 px. The documented demo separately rendered 2,400 W, 1,440 W and missing readings through the real Rust API and disposable PostgreSQL. Shared services and the charger were outside these checks.

Next add OpenAPI, date filters and a read-only charging session history endpoint. Charger access stays parked.

## Filtered telemetry and charging session API

FR-004/006/012/015 advance with half-open UTC telemetry filters, cursor paging within the chosen bounds, and authenticated charging sessions scoped to device and source. The session response shares the CLI projection. It distinguishes estimated energy, unknown measured energy and interruption. A projection exceeding 10,000 observations or 1,000 sessions returns an explicit limit error. The OpenAPI document covers the current HTTP routes.

The session route returned 404 before implementation. The disposable PostgreSQL HTTP suite then verified authentication, interruption, estimated energy with gap and missing-power flags, null measured energy, filtered cursor continuation, equal-bound rejection across timestamp precisions and the observation cap. Formatting, locked Rust checks, Clippy, 20 Rust tests and the pinned OpenAPI validator passed. No charger or shared services were contacted.

Next add a durable session projection with paginated reads before showing session history in the dashboard. The current bounded replay is intended for short histories. Hardware validation stays paused.

## Durable session projection

FR-005/006/012 advance with a transactional `session refresh` and indexed session pages for each device and source. Refreshes use a consistent observation snapshot and replace the projection atomically. Pages distinguish an unbuilt projection from a built empty result. They report stale summaries after late observations and reject cursors from earlier generations.

Before implementation `session refresh` exited with the CLI usage error. The disposable PostgreSQL suite then verified exact replay, late input, pagination, generation changes, failed refresh preservation and the same page after a database restart. Formatting, locked Rust check and build, Clippy, 20 Rust tests and OpenAPI validation passed. Refresh remains explicit with a 10,000-observation and 1,000-session ceiling per device and source.

Next show stored simulator sessions, including unknown measured energy, interruptions and stale projections, in the dashboard. Automatic refresh and scaling beyond the rebuild limits remain open. Charger access stays parked.

## Stored simulator sessions in the dashboard

The simulator-only session view reads durable PostgreSQL summaries through the authenticated Rust API. It shows estimated energy, unknown measured energy and end time, and observed interruption. It also distinguishes stale, unbuilt and empty projections and can restart paging after a refresh supersedes the cursor. The [roadmap checklist](roadmap.md) records completed tasks and open phases.

Before implementation the new contract test failed because the session URL builder was missing. Four dashboard tests, TypeScript and the production build passed after implementation. The loopback smoke test rendered 21 seeded sessions through disposable PostgreSQL, including 400.000000 Wh estimated and unknown measured energy. It verified both pages, late-input staleness, recovery after a changed cursor and that the token stayed out of HTML. Browser checks at 1280 px and 390 px confirmed the table fit or scrolled within the viewport. The browser reported the existing missing favicon. Formatting, Clippy and all 20 Rust tests passed.

Next make projection refresh automatic and incremental. Live charger work stays parked.

## Automatic session refresh and bounded incremental replay

FR-005/006 advance with durable, coalesced PostgreSQL work for each device and source. New observation inserts enqueue refresh work in the same commit. The Rust worker resumes pending work after restart. It preserves the committed history before the latest safe offline boundary, replays the affected suffix, and commits the updated summaries with the checkpoint. Exact duplicates and refreshes without pending work keep the generation stable.

The focused disposable PostgreSQL test first failed because the worker command was absent. The final tests passed for worker restart, duplicate replay, late correction, concurrent refresh, a blocked scope preserving prior results, and a healthy scope continuing behind it. The worker processed 11,001 observations across two bounded replays. A separate migration check retained and rebuilt a synthetic pre-existing projection. Formatting, Clippy, 20 Rust tests and OpenAPI validation passed.

Replay still caps a single affected suffix at 10,000 observations and 1,000 sessions. When a scope exceeds either limit, it stays stale with the last good result. Stop and restart rely on PostgreSQL rollback and durable work. Next persist active-session checkpoints for long uninterrupted sessions. Shared infrastructure and the charger were outside this milestone.

## Active-session checkpoints

FR-005/006 advance with versioned active-session state tied to the committed cursor and generation. Ordered batches resume the original anchor with exact accumulators and prior-sample quality. Waiting, unavailable power and offline interruption preserve their existing meanings. Late inputs and existing checkpoints without active state use the bounded fallback replay.

Before implementation the second batch of a single long session was blocked. After implementation, separate worker invocations carried 11,000 observations through one session. Stored totals matched a full replay across fractional timestamps, missing power, waiting and an interruption. An oversized late correction preserved the previous summary and generation. A separate migration test preserved the old snapshot, rebuilt its running state, and retained sub-micro-watt-hour precision across later appends. Formatting, locked Rust checks, Clippy, 20 Rust tests and the full disposable PostgreSQL suite passed.

Next drain oversized ordered backlogs in bounded batches. A single replay still caps the pending input at 10,000 observations or 1,000 sessions. The charger and shared infrastructure remained untouched.

## Bounded catch-up for ordered backlogs

FR-005/006 now process an oversized ordered append backlog in batches of at most 10,000 observations and 1,000 sessions. Each commit advances the checkpoint only through consumed observations and records the first remaining observation, remaining count and work revision. The read API serves the committed prefix with `stale=true` until the final batch. Migration `0006` requeues blocked scopes whose checkpoint proves the work is ordered. Late and legacy fallback replays remain bounded and atomic.

Before implementation a 10,005-observation append failed with the projection limit. The final disposable PostgreSQL suite verified the 10,000/5 split, exact replay totals, concurrent refresh without double counting, the 1,000-session boundary and preservation when late input arrived mid-drain. A separate migration and HTTP smoke test verified selective requeue, visible stale progress and fresh final totals. Formatting, Clippy, locked Rust checks, 20 Rust tests and OpenAPI validation passed.

Next persist counter epochs and verify measured session energy with synthetic fixtures. Oversized initial and late fallback rebuilds remain limited. The charger and shared infrastructure remained untouched.

## Reviewed capture backfill

Offline staging joins an explicitly reviewed state and power CSV to archived capture timestamps and emits duplicate-safe collector input. Raw data-point mapping and shared PostgreSQL provisioning remain prerequisites for live imports. The staging tests first failed on the missing module. Twelve TinyTuya tests passed after implementation. A synthetic disposable PostgreSQL smoke test staged, collected and replayed three readings twice, preserving three rows and projecting one interrupted session with 5 Wh estimated energy.

## Durable counter epochs and measured session energy

FR-005–007 now persist the current counter epoch and continuity state per device and source. PostgreSQL commits that state with the session projection. Direct ingestion and the outage spool accept exact milliwatt-hours and independently verified reset evidence. Existing inputs remain valid. Session output and the simulator dashboard show measured watt-hours and their coverage alongside the power estimate. Coverage applies to observed charging intervals, and the exact end remains unknown.

The tracker test initially failed on the missing microsecond checkpoint type, and the dashboard contract initially rejected measured energy. Formatting, locked checks, Clippy, all 22 Rust tests, 12 TinyTuya tests, four dashboard tests, dashboard type checking and the production build passed. Disposable PostgreSQL tests verified complete and partial totals, missing readings, gaps, reset, restart, late replay, source isolation and preservation of a legacy checkpoint with 11,000 observations.

Next extend recovery for counter-bearing scopes that exceed the bounded late-replay limit. Live counter mapping and import of private captures still require validation. Verification used synthetic observations and disposable PostgreSQL.

## Portfolio demo and projection refactor

The README explains the charging-history problem, current verification status and architecture. A one-command launcher builds the dashboard, loads synthetic observations into a disposable PostgreSQL cluster and binds both services to loopback. Its README screenshot shows measured and estimated energy, an interruption and the resulting explanation. Chromium verified the session and explanation at desktop width and checked for page-wide overflow at 390 px.

Session transitions and energy coverage now live in a Rust module separate from PostgreSQL queries and persistence. The existing Rust tests passed before extraction and after it, including a new synthetic session regression. The dashboard explanation test failed before the feature was added. The local model CLI test first failed while the tool was absent. Formatting, locked checks, Clippy, 23 Rust tests, disposable PostgreSQL acceptance, 12 TinyTuya tests, five dashboard tests, dashboard type checking and the production build passed.

The dashboard explanation derives from stored simulator fields. An opt-in CLI prototype lets the existing local Ollama model choose a lead from fixed synthetic facts, with an allowlist and deterministic fallback. Five offline tests passed and a local Ollama smoke test selected interruption. FR-016 remains open for explanations of approved stored sessions. The backlog tracks licensing, typed boundaries, CLI and logging improvements, database access evaluation and container onboarding. End-to-end read-only charger validation remains the next milestone.

## Paged recovery for initial and late session projections

FR-005–007 now replay fallback observations in pages of up to 10,000 within one PostgreSQL snapshot. Active-session state and the counter epoch carry across pages. One commit publishes the corrected generation, checkpoint and summaries. Migration `0009` requeues old blocks once. The 1,000-session fallback limit remains, and a failure leaves the previous generation intact. A long replay holds a snapshot until it finishes.

The synthetic counter fixture first failed with `projection limit`. It now rebuilds more than 20,000 observations in three pages, verifies exact measured energy across a reset and late insert, and exercises the requeue migration. A separate multi-page fixture exceeds the session limit and verifies that the old projection and pending work remain intact. Formatting, locked check, Clippy, 23 Rust tests and the disposable PostgreSQL acceptance suite passed.

## Next session handoff

Resume with read-only validation after the scheduled charge concludes. Check capture coverage before reviewing data-point mappings or staging an import. The [backlog](BACKLOG.md#multi-device-collection-and-retention) records the multi-device schema, polling, outage capacity, and retention follow-ups. This checkpoint changes documentation only.

## Read-only charge reconciliation and private import

Reviewed a full scheduled charge against the charger and app displays. The collector recorded the transition to zero power while the device remained reachable. The new completion state records the first observed normal stop, with exact end unknown. Counter energy and the sampled-power estimate remain separate. The reviewed staging format carries counter readings and explicit reset evidence while accepting existing review files.

The complete private archive was imported twice into isolated PostgreSQL, preserving one measured session and a single copy of each reading. A private PostgreSQL backup restored successfully. Chromium verified that the opt-in loopback dashboard rejected an unauthenticated request, rendered completion and both energy values after authentication, and kept the API token and password out of HTML. The public demo uses synthetic data.

Synthetic verification covered normal completion, HTTP response fields, legacy migrations and spool validation. The shared MacBook service did not expose an authorised project Unix socket during this check. The private reviewed input and restored backup are ready for the persistent development import once that connection is available. Charger power-cycle behavior remains open.

## Persistent development import

After approval, the reviewed backup was restored into a dedicated database on the existing development PostgreSQL service. A dedicated application role authenticated and verified one completed session with the expected measured and estimated totals, unique observations and restricted schema and table permissions. Connection details remain in the private inventory. The Rust runtime still requires a Unix socket; a supported connection from the Mac host to the existing container is pending.

## Persistent development dashboard verification

FR-005 and FR-015 now support explicit authenticated PostgreSQL TCP through IPv4 loopback from the Mac host. Unix sockets remain the default. The transport acceptance test initially failed at socket validation. Rust workspace tests, formatting and Clippy passed after implementation.

Using the dedicated role and its Keychain credential, the Rust API returned readiness and the reviewed completed session from the persistent database. Chromium verified the private dashboard rejected unauthenticated access, rendered both energy figures after login and kept the database password and API and dashboard credentials out of HTML. The verification processes were stopped afterward. The next device expansion task is the shared registry and generic metric storage, ahead of plug and sensor onboarding. Charger counter validation across a separate authorised power cycle remains open.

## Registry and generic metric history

FR-002–005 now have a manual registry and independent metric storage. Devices declare the canonical unit and whether each metric is a gauge or counter. A single upstream sample can contain several metric readings with distinct identities. PostgreSQL preserves decimal values, explicit missingness, source and optional counter epoch. Reads are bounded. Generic writes leave the EV session queue untouched.

The Rust metric validation test initially failed because the module was absent and passed after implementation. The PostgreSQL acceptance fixture verifies synthetic plug and sensor history across CLI invocations, shared sample IDs, duplicate retries, conflicting updates, source and declaration validation, negative temperature, numeric zero, missing values and counter epochs. The shared development database has not been migrated. Next confirm the capabilities and authorised read-only access for the first real plug and sensor.
