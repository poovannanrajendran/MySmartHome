const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
export function historyUrl(device, cursor, port = "3000") {
  if (!uuid.test(device)) throw new Error("Invalid demo configuration");
  if (!/^[0-9]+$/.test(port) || Number(port) < 1 || Number(port) > 65535)
    throw new Error("Invalid API port");
  const url = new URL(
    `/api/v1/devices/${device}/telemetry`,
    `http://127.0.0.1:${Number(port)}`,
  );
  url.searchParams.set("source", "simulator");
  url.searchParams.set("limit", "20");
  if (cursor) {
    url.searchParams.set("cursor_time", cursor.time);
    url.searchParams.set("cursor_id", cursor.id);
  }
  return url.toString();
}
export function validatePage(page) {
  if (
    !page ||
    page.source !== "simulator" ||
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
