export type Cursor = { time: string; id: string };
export type Observation = {
  id: string;
  observed_at: string;
  state: string;
  power_w: number | null;
};
export type Page = {
  source: "simulator";
  observations: Observation[];
  next_cursor: Cursor | null;
};
export function historyUrl(
  device: string,
  cursor: Cursor | null,
  port?: string,
): string;
export function validatePage(value: unknown): Page;
export type SessionCursor = Cursor & { generation: number };
export type Session = {
  id: string;
  start: string;
  state: "charging" | "waiting" | "interrupted";
  estimated_wh: string | null;
  measured_wh: string | null;
  measured_coverage: "unknown" | "partial" | "complete";
  covered_seconds: string;
  completeness: "complete" | "partial";
  missing_power: boolean;
  gap_exceeded: boolean;
  offline_observed_at: string | null;
  end: null;
};
export type SessionPage = {
  device_id: string;
  source: "simulator";
  refreshed_at: string;
  stale: boolean;
  sessions: Session[];
  next_cursor: SessionCursor | null;
};
export function sessionUrl(
  device: string,
  cursor: SessionCursor | null,
  port?: string,
): string;
export function validateSessionPage(
  value: unknown,
  device: string,
): SessionPage;
export function explainSession(session: Session): string[];
