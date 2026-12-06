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
