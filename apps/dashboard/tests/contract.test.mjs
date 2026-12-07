import { test } from "node:test";
import { strict as assert } from "node:assert";
import { validatePage, historyUrl } from "../lib/contract.mjs";

test("only valid simulator pages are accepted and missing power remains missing", () => {
  const page = {
    source: "simulator",
    observations: [
      {
        id: "sample",
        observed_at: "2026-01-01T00:00:00Z",
        state: "waiting",
        power_w: null,
      },
    ],
    next_cursor: null,
  };
  assert.equal(validatePage(page).observations[0].power_w, null);
  assert.throws(() => validatePage({ ...page, source: "tuya_local" }));
  assert.throws(() =>
    validatePage({
      ...page,
      observations: [{ ...page.observations[0], power_w: "0" }],
    }),
  );
});
test("cursor is encoded and source stays simulator on loopback", () => {
  const url = new URL(
    historyUrl("00000000-0000-0000-0000-000000000091", {
      time: "2026-01-01T00:00:00Z",
      id: "a%2Fb",
    }),
  );
  assert.equal(url.origin, "http://127.0.0.1:3000");
  assert.equal(url.searchParams.get("source"), "simulator");
  assert.equal(url.searchParams.get("cursor_id"), "a%2Fb");
});
test("custom loopback port is validated", () => {
  const id = "00000000-0000-0000-0000-000000000091";
  assert.equal(new URL(historyUrl(id, null, "34123")).port, "34123");
  for (const port of ["0", "65536", "3000x", "1.5", ""])
    assert.throws(() => historyUrl(id, null, port));
});

test("stored simulator session pages preserve provenance and generation cursors", async () => {
  const { sessionUrl, validateSessionPage } =
    await import("../lib/contract.mjs");
  const id = "00000000-0000-0000-0000-000000000091";
  const cursor = { time: "2026-01-01T00:00:00Z", id: "a%2Fb", generation: 2 };
  const url = new URL(sessionUrl(id, cursor));
  assert.equal(url.origin, "http://127.0.0.1:3000");
  assert.equal(url.searchParams.get("source"), "simulator");
  assert.equal(url.searchParams.get("cursor_id"), cursor.id);
  assert.equal(url.searchParams.get("cursor_generation"), "2");
  const page = {
    device_id: id,
    source: "simulator",
    refreshed_at: cursor.time,
    stale: true,
    sessions: [
      {
        id: "a",
        start: cursor.time,
        state: "interrupted",
        estimated_wh: "12.000000",
        measured_wh: null,
        measured_coverage: "unknown",
        covered_seconds: "10.000000",
        completeness: "partial",
        missing_power: true,
        gap_exceeded: false,
        offline_observed_at: cursor.time,
        end: null,
      },
    ],
    next_cursor: cursor,
  };
  assert.equal(validateSessionPage(page, id).sessions[0].measured_wh, null);
  const measured = {
    ...page,
    sessions: [{ ...page.sessions[0], measured_wh: "12.125000", measured_coverage: "partial" }],
  };
  assert.equal(validateSessionPage(measured, id).sessions[0].measured_wh, "12.125000");
  assert.throws(() =>
    validateSessionPage({ ...measured, sessions: [{ ...measured.sessions[0], measured_coverage: "unknown" }] }, id),
  );
  assert.throws(() =>
    validateSessionPage({ ...page, source: "tuya_local" }, id),
  );
  assert.throws(() =>
    validateSessionPage(
      { ...page, device_id: "00000000-0000-0000-0000-000000000092" },
      id,
    ),
  );
  assert.throws(() =>
    validateSessionPage(
      { ...page, next_cursor: { ...cursor, generation: 0 } },
      id,
    ),
  );
  assert.throws(() =>
    validateSessionPage(
      { ...page, sessions: [{ ...page.sessions[0], measured_wh: 0 }] },
      id,
    ),
  );
});

test("session explanation states only stored coverage and interruption evidence", async () => {
  const { explainSession } = await import("../lib/contract.mjs");
  const session = {
    state: "interrupted", completeness: "partial", missing_power: true,
    gap_exceeded: true, measured_wh: null, measured_coverage: "unknown",
    offline_observed_at: "2026-01-01T00:00:00Z", covered_seconds: "10.000000",
  };
  assert.deepEqual(explainSession(session), [
    "Estimated coverage is partial (10.000000 seconds covered).",
    "Some power readings are missing.",
    "An observation gap exceeded the coverage threshold.",
    "Measured energy coverage is unknown.",
    "The session is interrupted; an offline observation was recorded. The exact end time is unknown.",
  ]);
  assert.deepEqual(explainSession({ ...session, state: "charging", completeness: "complete", missing_power: false, gap_exceeded: false, measured_wh: "5.000000", measured_coverage: "complete", offline_observed_at: null }), [
    "Estimated coverage is complete (10.000000 seconds covered).",
    "Measured energy coverage is complete.",
  ]);
  assert.ok(explainSession({ ...session, measured_wh: "5.000000", measured_coverage: "partial", offline_observed_at: null }).includes("Measured energy coverage is partial."));
  assert.ok(explainSession({ ...session, offline_observed_at: null }).includes("The session is interrupted. The exact end time is unknown."));
});

test("live source requires explicit private server configuration and keeps API on loopback", async () => {
  const { dashboardConfig, sessionUrl } = await import("../lib/contract.mjs");
  assert.equal(dashboardConfig({}).source, "simulator");
  assert.throws(() => dashboardConfig({ SMARTHOME_API_SOURCE: "tuya_local" }));
  const env = {
    SMARTHOME_API_SOURCE: "tuya_local",
    SMARTHOME_DEVICE_ID: "00000000-0000-0000-0000-000000000091",
    SMARTHOME_API_TOKEN: "a".repeat(64),
    SMARTHOME_DASHBOARD_USER: "private-user",
    SMARTHOME_DASHBOARD_PASSWORD: "private-password",
  };
  const config = dashboardConfig(env);
  assert.equal(config.source, "tuya_local");
  assert.equal(config.deviceId, env.SMARTHOME_DEVICE_ID);
  const url = new URL(sessionUrl(config.deviceId, null, "3000", config.source));
  assert.equal(url.origin, "http://127.0.0.1:3000");
  assert.equal(url.searchParams.get("source"), "tuya_local");
  assert.equal(config.token, env.SMARTHOME_API_TOKEN);
  assert.throws(() => dashboardConfig({ ...env, SMARTHOME_API_SOURCE: "https" }));
  assert.throws(() => dashboardConfig({ ...env, SMARTHOME_DASHBOARD_PASSWORD: "" }));
  assert.throws(() => dashboardConfig({ ...env, SMARTHOME_DEVICE_ID: "not-a-uuid" }));
});

test("live session completion observation is optional and never claims exact end", async () => {
  const { validateSessionPage } = await import("../lib/contract.mjs");
  const device = "00000000-0000-0000-0000-000000000091";
  const time = "2026-01-01T00:00:00Z";
  const session = {
    id: "x", start: time, state: "completed", estimated_wh: null,
    measured_wh: null, measured_coverage: "unknown", covered_seconds: "0.000000",
    completeness: "partial", missing_power: false, gap_exceeded: false,
    offline_observed_at: null, end: null, completion_observed_at: null,
  };
  const page = { device_id: device, source: "tuya_local", refreshed_at: time,
    stale: false, sessions: [session], next_cursor: null };
  assert.equal(validateSessionPage(page, device, "tuya_local").sessions[0].completion_observed_at, null);
  const observed = { ...session, completion_observed_at: time };
  assert.equal(validateSessionPage({ ...page, sessions: [observed] }, device, "tuya_local").sessions[0].completion_observed_at, time);
  assert.throws(() => validateSessionPage({ ...page, sessions: [{ ...observed, completion_observed_at: "bad" }] }, device, "tuya_local"));
});

test("live dashboard requires loopback host and HTTP Basic credentials", async () => {
  const { isLoopbackHost, allowsPrivateDashboard } = await import("../lib/private-access.mjs");
  assert.equal(isLoopbackHost("127.0.0.1"), true);
  assert.equal(isLoopbackHost("localhost"), true);
  assert.equal(isLoopbackHost("192.168.1.20"), false);
  assert.equal(isLoopbackHost("example.invalid"), false);
  const header = `Basic ${Buffer.from("private-user:private-password").toString("base64")}`;
  assert.equal(allowsPrivateDashboard(header, "private-user", "private-password"), true);
  assert.equal(allowsPrivateDashboard(header, "private-user", "wrong"), false);
  assert.equal(allowsPrivateDashboard("Bearer private-password", "private-user", "private-password"), false);
  assert.equal(allowsPrivateDashboard("Basic !!!", "private-user", "private-password"), false);
  assert.equal(allowsPrivateDashboard(header, "", ""), false);
});
