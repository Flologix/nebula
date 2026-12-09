export const tokens = (n: number) =>
  n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)}M` : n >= 1000 ? `${(n / 1000).toFixed(n >= 100_000 ? 0 : 1)}k` : String(n);

/** "now", "5m", "3h", "2d", or a date. */
export function ago(seconds: number): string {
  const s = Date.now() / 1000 - seconds;
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  if (s < 86400 * 7) return `${Math.floor(s / 86400)}d`;
  return new Date(seconds * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

/** Kernel #41, Settings › About: "No hang reports", "1 report", "3 reports". */
export function reportsText(count: number): string {
  if (count === 0) return "No hang reports";
  return count === 1 ? "1 report" : `${count} reports`;
}

/** Active time as the person reads it: "45m", "3h 20m", "—" for none. */
export const duration = (minutes: number) =>
  minutes === 0 ? "—" : minutes < 60 ? `${minutes}m` : `${Math.floor(minutes / 60)}h${minutes % 60 ? ` ${minutes % 60}m` : ""}`;

/** A project's last prompt, reply or commit, for its row: "now", "2h ago", "5d ago", "Nov 3", "no work yet". */
export function lastWorked(lastMs: number | null): string {
  if (lastMs === null) return "no work yet";
  const words = ago(lastMs / 1000);
  return /^\d+[mhd]$/.test(words) ? `${words} ago` : words;
}
