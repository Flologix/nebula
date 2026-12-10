/** Activity's output: what the agents' work came to, beside the window before ([`output.rs`]). */
import { duration } from "./format.ts";

/** One window's numbers, for everything or one project or agent. */
export interface OutputNumbers {
  /** Commits that stayed: not reverts, not reverted. */
  changes: number;
  /** Every commit but reverts. */
  commits: number;
  reworked: number;
  yourMinutes: number;
  agentMinutes: number;
  usdMicros: number;
  partlyPriced: boolean;
  /** The median change's ask (the chat's first prompt since its commit before) to its commit; null: none matched. */
  leadMs: number | null;
  chats: number;
  chatsWithoutCommit: number;
  /** Chats you marked done. */
  done: number;
}

/** A project's (`key` its folder; "" for Home) or an agent's (`key` its id; "" for the commits matched to no chat). */
export interface OutputRow {
  key: string;
  /** A project's agents; an agent's projects. */
  with: string[];
  now: OutputNumbers;
  before: OutputNumbers;
}

/** A day's numbers as the account keeps them: the person's date, and "" (the day's total), "project:<folder name>" or
 * "agent:<agent>". */
export interface KeptDay {
  day: string;
  key: string;
  numbers: Partial<OutputNumbers>;
}

export interface OutputView {
  sinceMs: number;
  previousSinceMs: number;
  now: OutputNumbers;
  before: OutputNumbers;
  stepDays: number;
  /** The window in steps of `stepDays`, oldest first. */
  trend: OutputNumbers[];
  /** The first prompt or reply the agents' histories still have; null: none. */
  historyFromMs: number | null;
  projects: OutputRow[];
  agents: OutputRow[];
  problems: string[];
}

/** Fewer changes than this and a row's per-change numbers are noise: shown faint. */
export const FEW_CHANGES = 10;

/** The person's minutes per accepted change; null with none. */
export const minutesPerChange = (n: OutputNumbers) => (n.changes ? n.yourMinutes / n.changes : null);
export const usdPerChange = (n: OutputNumbers) => (n.changes ? n.usdMicros / 1e6 / n.changes : null);
/** The share of commits reworked, 0 to 1; null with none. */
export const reworkShare = (n: OutputNumbers) => (n.commits ? n.reworked / n.commits : null);
export const leadHours = (n: OutputNumbers) => (n.leadMs === null ? null : n.leadMs / 3_600_000);

export interface Measure {
  id: "minutes" | "lead" | "rework" | "cost" | "done";
  label: string;
  /** More is better (done); the rest are lower-is-better. */
  more?: boolean;
  /** What it says, for its tile's tooltip. */
  about: string;
  of: (n: OutputNumbers) => number | null;
  text: (v: number) => string;
}

export const hoursText = (h: number) => (h < 1 ? `${Math.max(1, Math.round(h * 60))}m` : h < 48 ? `${h.toFixed(h < 10 ? 1 : 0)}h` : `${Math.round(h / 24)}d`);

/** The five: four lower-is-better, and the chats done. */
export const MEASURES: Measure[] = [
  {
    id: "minutes",
    label: "your time per change",
    about: "Your minutes (prompts, and the wait before each up to 10 minutes) per commit that stayed on the main branch",
    of: minutesPerChange,
    text: (v) => (v === 0 ? "0m" : v < 1 ? "<1m" : duration(Math.round(v))),
  },
  {
    id: "lead",
    label: "lead time",
    about: "From asking (a chat's first prompt since its last commit) to the commit, the median change",
    of: leadHours,
    text: hoursText,
  },
  {
    id: "rework",
    label: "reworked",
    about: "Commits reverted, or fixed within a day by a commit to the same files (a guess, from its subject)",
    of: reworkShare,
    text: (v) => `${Math.round(v * 100)}%`,
  },
  {
    id: "cost",
    label: "cost per change",
    about: "The agents' cost in the project's folders, at list prices, per commit that stayed",
    of: usdPerChange,
    text: (v) => `$${v.toFixed(2)}`,
  },
  {
    id: "done",
    label: "chats done",
    about: "Chats you marked done (right-click a chat): a result with or without a commit, research and mail too, in any folder",
    of: (n) => n.done,
    text: (v) => String(v),
    more: true,
  },
];

/**
 * Whether the window before can be compared: the agents' histories reach back to its start (a day's slack). Claude
 * Code deletes its chats after 30 days by default, and git keeps everything: a window before the histories would look
 * all changes and no time.
 */
export const canCompare = (v: Pick<OutputView, "historyFromMs" | "previousSinceMs">) =>
  v.historyFromMs !== null && v.historyFromMs <= v.previousSinceMs + 86_400_000;

/**
 * How a measure moved from the window before: "▼ 31%" and better (down is better but for chats done), or null when
 * either side has nothing to compare. A share (rework) moves in points, not percent of itself.
 */
export function change(m: Measure, now: OutputNumbers, before: OutputNumbers): { text: string; better: boolean } | null {
  const [a, b] = [m.of(now), m.of(before)];
  if (a === null || b === null) return null;
  if (m.id === "rework") {
    const pts = Math.round((a - b) * 100);
    if (pts === 0) return { text: "same", better: true };
    return { text: `${pts < 0 ? "▼" : "▲"} ${Math.abs(pts)} pts`, better: pts < 0 };
  }
  // From nothing: no percent to give, but it's still a comparison.
  if (b === 0) return a === 0 ? { text: "same", better: true } : { text: "▲ from 0", better: !!m.more };
  const pct = Math.round(((a - b) / b) * 100);
  if (pct === 0) return { text: "same", better: true };
  return { text: `${pct < 0 ? "▼" : "▲"} ${Math.abs(pct)}%`, better: m.more ? pct > 0 : pct < 0 };
}

/** The kept days as the page lists them: how many days, from and to, and each project's. */
export function keptSummary(days: KeptDay[]): { days: number; first: string | null; last: string | null; projects: { name: string; days: number }[] } {
  const totals = days.filter((d) => d.key === "").map((d) => d.day);
  const projects = new Map<string, number>();
  for (const d of days) if (d.key.startsWith("project:")) projects.set(d.key.slice(8), (projects.get(d.key.slice(8)) ?? 0) + 1);
  return {
    days: totals.length,
    first: totals[0] ?? null,
    last: totals.at(-1) ?? null,
    projects: [...projects].map(([name, n]) => ({ name, days: n })).sort((a, b) => b.days - a.days || a.name.localeCompare(b.name)),
  };
}
