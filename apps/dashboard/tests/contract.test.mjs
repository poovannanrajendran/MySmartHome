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
