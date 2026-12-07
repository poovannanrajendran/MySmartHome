import {
  historyUrl,
  dashboardConfig,
  validatePage,
  type Cursor,
  type Page,
} from "../lib/contract.mjs";

export const dynamic = "force-dynamic";
type Search = Promise<{
  cursor_time?: string | string[];
  cursor_id?: string | string[];
}>;
async function getPage(cursor: Cursor | null): Promise<Page> {
  const config = dashboardConfig();
  if (!config.token) throw new Error("Missing API token");
  const response = await fetch(
    historyUrl(
      config.deviceId,
      cursor,
      process.env.SMARTHOME_API_PORT,
      config.source,
    ),
    {
      headers: { Authorization: `Bearer ${config.token}` },
      cache: "no-store",
      signal: AbortSignal.timeout(4000),
      redirect: "error",
    },
  );
  if (!response.ok) throw new Error("API unavailable");
  return validatePage(await response.json(), config.source);
}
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
export default async function Home({ searchParams }: { searchParams: Search }) {
  const params = await searchParams;
  const invalidCursor =
    (params.cursor_time !== undefined || params.cursor_id !== undefined) &&
    (typeof params.cursor_time !== "string" ||
      typeof params.cursor_id !== "string");
  const cursor =
    !invalidCursor &&
    typeof params.cursor_time === "string" &&
    typeof params.cursor_id === "string"
      ? { time: params.cursor_time, id: params.cursor_id }
      : null;
  let page: Page | null = null;
  try {
    if (invalidCursor) throw new Error();
    page = await getPage(cursor);
  } catch {
    /* Deliberately avoid exposing API or configuration details. */
  }
  const observations = page?.observations ?? [];
  const latest = observations.at(-1);
  const missing = observations.filter((o) => o.power_w === null).length;
  const values = observations
    .filter((o) => o.power_w !== null)
    .map((o) => o.power_w as number);
  const max = Math.max(1, ...values);
  const next = page?.next_cursor
    ? `/?${new URLSearchParams({ cursor_time: page.next_cursor.time, cursor_id: page.next_cursor.id })}`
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
            <h1>Charging history</h1>
            <p className="lead">
              {dashboardConfig().source === "simulator" ? "Simulated EV charger readings." : "Read-only live charger readings from your private local API."}{" "}
              <a className="viewlink" href="/sessions">
                View sessions →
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
              <h2>History is unavailable</h2>
              <p>
                The local simulator API could not be reached or returned an
                invalid response. Check that it is running and configured, then
                refresh.
              </p>
              <a href="/">Try again →</a>
            </div>
          </section>
        ) : observations.length === 0 ? (
          <section className="message">
            <span className="messageicon">○</span>
            <div>
              <h2>No observations on this page</h2>
              <p>The simulator has not returned any history here yet.</p>
              <a href="/">Return to first page →</a>
            </div>
          </section>
        ) : (
          <>
            <section className="stats" aria-label="Page summary">
              <div>
                <p className="statlabel">OBSERVATIONS</p>
                <strong>{observations.length}</strong>
                <small>on this page</small>
              </div>
              <div>
                <p className="statlabel">LAST POWER ON PAGE</p>
                <strong>
                  {latest?.power_w === null
                    ? "—"
                    : latest?.power_w.toLocaleString("en-GB")}{" "}
                  <i>{latest?.power_w === null ? "" : "W"}</i>
                </strong>
                <small>
                  {latest?.power_w === null
                    ? "Missing reading"
                    : "simulated reading"}
                </small>
              </div>
              <div>
                <p className="statlabel">MISSING POWER</p>
                <strong>{missing}</strong>
                <small>observations without power</small>
              </div>
            </section>
            <section className="panel">
              <div className="sectionhead">
                <div>
                  <h2>Observations over time</h2>
                  <p>
                    Each mark represents one {dashboardConfig().source === "simulator" ? "simulated" : "stored"} observation, in
                    chronological order.
                  </p>
                </div>
                <div className="legend">
                  <span className="legenddot" /> Power in watts{" "}
                  <span className="legendgap" /> Missing
                </div>
              </div>
              <div className="chart" aria-label="Simulated power observations">
                <div className="gridline topgrid">
                  <span>{max.toLocaleString("en-GB")} W</span>
                </div>
                <div className="gridline midgrid">
                  <span>{Math.round(max / 2).toLocaleString("en-GB")}</span>
                </div>
                <div className="gridline bottomgrid">
                  <span>0</span>
                </div>
                <div className="bars">
                  {observations.map((o, i) => (
                    <div
                      key={`${o.id}-${i}`}
                      className="barwrap"
                      title={`${displayTime(o.observed_at)} UTC: ${o.power_w === null ? "missing" : `${o.power_w} W`}`}
                    >
                      <div
                        className={o.power_w === null ? "bar missing" : "bar"}
                        style={{
                          height:
                            o.power_w === null
                              ? "10px"
                              : `${Math.max(2, (o.power_w / max) * 100)}%`,
                        }}
                      />
                    </div>
                  ))}
                </div>
              </div>
              <div className="axis">
                <span>{displayTime(observations[0].observed_at)} UTC</span>
                <span>
                  {displayTime(
                    observations[observations.length - 1].observed_at,
                  )}{" "}
                  UTC
                </span>
              </div>
            </section>
            <section className="history">
              <div className="sectionhead">
                <div>
                  <h2>Observation log</h2>
                </div>
              </div>
              <div className="tablewrap">
                <table>
                  <thead>
                    <tr>
                      <th>OBSERVED AT · UTC</th>
                      <th>STATE</th>
                      <th>POWER</th>
                      <th>SOURCE</th>
                    </tr>
                  </thead>
                  <tbody>
                    {observations.map((o, i) => (
                      <tr key={`${o.id}-${i}`}>
                        <td>{displayTime(o.observed_at)}</td>
                        <td>
                          <span className="state">
                            {o.state.replaceAll("_", " ")}
                          </span>
                        </td>
                        <td>
                          {o.power_w === null ? (
                            <span className="muted">Missing</span>
                          ) : (
                            `${o.power_w.toLocaleString("en-GB")} W`
                          )}
                        </td>
                        <td>
                          <span className="muted">Simulated</span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <nav className="pagination" aria-label="History pages">
                <a href="/">← First page</a>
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
