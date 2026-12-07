const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
export function historyUrl(device, cursor, port = "3000", source = "simulator") {
  if (!uuid.test(device)) throw new Error("Invalid demo configuration");
  if (!/^[0-9]+$/.test(port) || Number(port) < 1 || Number(port) > 65535)
    throw new Error("Invalid API port");
  const url = new URL(
    `/api/v1/devices/${device}/telemetry`,
    `http://127.0.0.1:${Number(port)}`,
  );
  if (!["simulator", "tuya_local"].includes(source)) throw new Error("Invalid source");
  url.searchParams.set("source", source);
  url.searchParams.set("limit", "20");
  if (cursor) {
    url.searchParams.set("cursor_time", cursor.time);
    url.searchParams.set("cursor_id", cursor.id);
  }
  return url.toString();
}
export function validatePage(page, source = "simulator") {
  if (
    !page ||
    page.source !== source ||
    !Array.isArray(page.observations) ||
    page.observations.length > 20
  )
    throw new Error("Invalid simulator response");
  for (const o of page.observations) {
    if (
      !o ||
      typeof o.id !== "string" ||
      typeof o.observed_at !== "string" ||
      !Number.isFinite(Date.parse(o.observed_at)) ||
      typeof o.state !== "string" ||
      !(
        o.power_w === null ||
        (typeof o.power_w === "number" &&
          Number.isFinite(o.power_w) &&
          o.power_w >= 0)
      )
    )
      throw new Error("Invalid simulator response");
  }
  const c = page.next_cursor;
  if (
    c !== null &&
    (!c || typeof c.time !== "string" || typeof c.id !== "string")
  )
    throw new Error("Invalid simulator cursor");
  return page;
}

export function sessionUrl(device, cursor, port = "3000", source = "simulator") {
  const base = new URL(historyUrl(device, null, port, source));
  base.pathname = "/api/v1/charging/sessions";
  base.searchParams.set("device_id", device);
  if (cursor) {
    if (!Number.isSafeInteger(cursor.generation) || cursor.generation < 1)
      throw new Error("Invalid cursor");
    base.searchParams.set("cursor_time", cursor.time);
    base.searchParams.set("cursor_id", cursor.id);
    base.searchParams.set("cursor_generation", String(cursor.generation));
  }
  return base.toString();
}
const timestamp = (value) =>
  typeof value === "string" &&
  /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{6})?Z$/.test(value) &&
  Number.isFinite(Date.parse(value));
const decimal = (value) =>
  typeof value === "string" && /^\d+\.\d{6}$/.test(value);
export function validateSessionPage(page, device, source = "simulator") {
  if (
    !page ||
    page.device_id !== device ||
    page.source !== source ||
    !timestamp(page.refreshed_at) ||
    typeof page.stale !== "boolean" ||
    !Array.isArray(page.sessions) ||
    page.sessions.length > 20
  )
    throw new Error("Invalid simulator response");
  for (const s of page.sessions) {
    if (
      !s ||
      typeof s.id !== "string" ||
      !timestamp(s.start) ||
      !["charging", "waiting", "interrupted", "completed"].includes(s.state) ||
      !(s.estimated_wh === null || decimal(s.estimated_wh)) ||
      !(s.measured_wh === null
        ? s.measured_coverage === "unknown"
        : decimal(s.measured_wh) && ["partial", "complete"].includes(s.measured_coverage)) ||
      !decimal(s.covered_seconds) ||
      !["complete", "partial"].includes(s.completeness) ||
      typeof s.missing_power !== "boolean" ||
      typeof s.gap_exceeded !== "boolean" ||
      !(s.offline_observed_at === null || timestamp(s.offline_observed_at)) ||
      !(s.completion_observed_at === undefined || s.completion_observed_at === null || timestamp(s.completion_observed_at)) ||
      s.end !== null
    )
      throw new Error("Invalid simulator session");
  }
  const c = page.next_cursor;
  if (
    c !== null &&
    (!c ||
      !timestamp(c.time) ||
      typeof c.id !== "string" ||
      !Number.isSafeInteger(c.generation) ||
      c.generation < 1)
  )
    throw new Error("Invalid simulator cursor");
  return page;
}

export function explainSession(session) {
  const explanation = [
    `Estimated coverage is ${session.completeness} (${session.covered_seconds} seconds covered).`,
  ];
  if (session.missing_power) explanation.push("Some power readings are missing.");
  if (session.gap_exceeded) explanation.push("An observation gap exceeded the coverage threshold.");
  explanation.push(`Measured energy coverage is ${session.measured_coverage}.`);
  if (session.state === "completed") {
    explanation.push(session.completion_observed_at
      ? `Completion was observed at ${session.completion_observed_at}; the exact end time remains unknown.`
      : "Completion was reported; the observation time and exact end time are unknown.");
  }
  if (session.state === "interrupted") {
    explanation.push(session.offline_observed_at
      ? "The session is interrupted; an offline observation was recorded. The exact end time is unknown."
      : "The session is interrupted. The exact end time is unknown.");
  }
  return explanation;
}

export function dashboardConfig(env = process.env) {
  const source = env.SMARTHOME_API_SOURCE || "simulator";
  if (!new Set(["simulator", "tuya_local"]).has(source))
    throw new Error("Invalid dashboard source");
  const deviceId = source === "simulator"
    ? env.SMARTHOME_DEVICE_ID || env.SMARTHOME_DEMO_DEVICE_ID || "00000000-0000-0000-0000-000000000091"
    : env.SMARTHOME_DEVICE_ID;
  if (!deviceId || !uuid.test(deviceId)) throw new Error("Invalid device ID");
  const token = env.SMARTHOME_API_TOKEN;
  if (token && !/^[a-f\d]{64}$/i.test(token)) throw new Error("Invalid API token");
  if (source === "tuya_local" && (!token || !env.SMARTHOME_DASHBOARD_USER || !env.SMARTHOME_DASHBOARD_PASSWORD))
    throw new Error("Live dashboard requires API and browser authentication configuration");
  return { source, deviceId, token };
}
