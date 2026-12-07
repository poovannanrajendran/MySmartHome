import {
  sessionUrl,
  dashboardConfig,
  validateSessionPage,
  explainSession,
  type SessionCursor,
  type SessionPage,
} from "../../lib/contract.mjs";

export const dynamic = "force-dynamic";
type Search = Promise<{
  cursor_time?: string | string[];
  cursor_id?: string | string[];
  cursor_generation?: string | string[];
}>;
function displayTime(value: string) {
  return new Intl.DateTimeFormat("en-GB", {
    timeZone: "UTC",
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(new Date(value));
}
export default async function Sessions({
  searchParams,
}: {
  searchParams: Search;
}) {
  const p = await searchParams;
  const fields = [p.cursor_time, p.cursor_id, p.cursor_generation];
  const hasCursor = fields.some((v) => v !== undefined);
  const valid =
    fields.every((v) => typeof v === "string") &&
    /^[1-9]\d*$/.test(p.cursor_generation as string) &&
    Number.isSafeInteger(Number(p.cursor_generation));
  const cursor: SessionCursor | null =
    hasCursor && valid
      ? {
          time: p.cursor_time as string,
          id: p.cursor_id as string,
          generation: Number(p.cursor_generation),
        }
      : null;
  let page: SessionPage | null = null;
  let error = "unavailable";
  try {
    if (hasCursor && !valid) throw new Error();
    const config = dashboardConfig();
    const device = config.deviceId;
    if (!config.token) throw new Error();
    const response = await fetch(
      sessionUrl(device, cursor, process.env.SMARTHOME_API_PORT, config.source),
      {
        headers: { Authorization: `Bearer ${config.token}` },
        cache: "no-store",
        signal: AbortSignal.timeout(4000),
        redirect: "error",
      },
    );
    if (!response.ok) {
      const body = await response.json();
      if (response.status === 404 && body?.error === "projection_unbuilt")
        error = "unbuilt";
      if (response.status === 409 && body?.error === "projection_changed")
        error = "changed";
    } else page = validateSessionPage(await response.json(), device, config.source);
  } catch {
    /* Keep configuration and API details private. */
  }
  const next = page?.next_cursor
    ? `/sessions?${new URLSearchParams({ cursor_time: page.next_cursor.time, cursor_id: page.next_cursor.id, cursor_generation: String(page.next_cursor.generation) })}`
    : null;
  return (
    <>
      <header className="top">
        <a className="brand" href="/">
          <span className="brandmark">⌂</span> MySmartHome{" "}
          <span className="branddivider">/</span>{" "}
          <span className="brandlight">{dashboardConfig().source === "simulator" ? "Simulator" : "Live · private"}</span>
        </a>
      </header>
      <main className="shell">
        <div className="intro">
          <div>
            <h1>Charging sessions</h1>
            <p className="lead">
              {dashboardConfig().source === "simulator" ? "Stored simulated session summaries." : "Stored read-only live session summaries from your private local API."}{" "}
              <a className="viewlink" href="/">
                View observations →
              </a>
            </p>
          </div>
          <div className="badge">
            <span>◈</span>
            <div>
              <strong>{dashboardConfig().source === "simulator" ? "SIMULATION MODE" : "LIVE · READ ONLY"}</strong>
              <small>Loopback API connection</small>
            </div>
          </div>
        </div>
        {!page ? (
          <section className="message" role="status">
            <span className="messageicon">!</span>
            <div>
              <h2>
                {error === "unbuilt"
                  ? "Session summaries not built"
                  : error === "changed"
                    ? "Session summaries changed"
                    : "Sessions are unavailable"}
              </h2>
              <p>
                {error === "unbuilt"
                  ? "No stored projection has been built for this simulator yet."
                  : error === "changed"
                    ? "The projection was refreshed while you were browsing. Return to the first page."
                    : "The local simulator API could not be reached or returned an invalid response."}
              </p>
              <a href="/sessions">
                {error === "changed" ? "Return to first page →" : "Try again →"}
              </a>
            </div>
          </section>
        ) : (
          <>
            {page.stale && (
              <section className="message" role="status">
                <span className="messageicon">!</span>
                <div>
                  <h2>Session summaries are out of date</h2>
                  <p>
                    New simulator observations arrived after this projection was
                    built.
                  </p>
                </div>
              </section>
            )}
            <section className="history">
              <div className="sectionhead">
                <div>
                  <h2>Session history</h2>
                  <p>
                    Projection refreshed {displayTime(page.refreshed_at)} UTC.
                    Estimated energy covers observed intervals only.
                  </p>
                </div>
              </div>
              {page.sessions.length === 0 ? (
                <p className="empty">No sessions on this page.</p>
              ) : (
                <div
                  className="tablewrap"
                  tabIndex={0}
                  role="region"
                  aria-label="Charging sessions, scroll horizontally"
                >
                  <table>
                    <thead>
                      <tr>
                        <th>START · UTC</th>
                        <th>STATE</th>
                        <th>ESTIMATED ENERGY</th>
                        <th>MEASURED ENERGY</th>
                        <th>EXACT END</th>
                        <th>COMPLETION OBSERVED</th>
                        <th>COVERAGE</th>
                        <th>EXPLANATION</th>
                      </tr>
                    </thead>
                    <tbody>
                      {page.sessions.map((s, i) => (
                        <tr key={`${s.id}-${i}`}>
                          <td>{displayTime(s.start)}</td>
                          <td>
                            <span className="state">{s.state}</span>
                            {s.offline_observed_at && (
                              <div className="muted">
                                Offline observed{" "}
                                {displayTime(s.offline_observed_at)} UTC
                              </div>
                            )}
                          </td>
                          <td>
                            {s.estimated_wh === null
                              ? "Unknown"
                              : `${s.estimated_wh} Wh`}
                          </td>
                          <td>
                            {s.measured_wh === null
                              ? "Unknown"
                              : `${s.measured_wh} Wh (${s.measured_coverage})`}
                          </td>
                          <td>Unknown</td>
                          <td>{s.completion_observed_at ? `${displayTime(s.completion_observed_at)} UTC` : "Unknown"}</td>
                          <td>
                            {s.completeness}
                            {s.missing_power ? "; missing power" : ""}
                            {s.gap_exceeded ? "; gap exceeded" : ""}
                          </td>
                          <td>
                            <details>
                              <summary>View derived explanation</summary>
                              <p>Derived from this stored {dashboardConfig().source === "simulator" ? "simulated" : "live"} summary:</p>
                              <ul>
                                {explainSession(s).map((line) => <li key={line}>{line}</li>)}
                              </ul>
                            </details>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              <nav className="pagination" aria-label="Session pages">
                <a href="/sessions">← First page</a>
                {next ? (
                  <a className="next" href={next}>
                    Next page <span>→</span>
                  </a>
                ) : (
                  <span className="end">End of history</span>
                )}
              </nav>
            </section>
          </>
        )}
      </main>
    </>
  );
}
