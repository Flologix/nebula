/** Activity's work by project chart: which projects it draws, each one's color, and its axis. */
import { duration } from "./format.ts";

/** One day of a project's work (Activity's work by project). */
export interface WorkDay {
  prompts: number;
  replies: number;
  activeMinutes: number;
  added: number;
  removed: number;
}

/** A project's work over the days asked for: a git repository (a worktree's being its main one's), or a top folder. */
export interface ProjectWork {
  folder: string;
  prompts: number;
  replies: number;
  activeMinutes: number;
  added: number;
  removed: number;
  commits: number;
  /** The last prompt, reply or commit; null: none in the histories read. */
  lastMs: number | null;
  agents: string[];
  /** One a day, oldest first, as `WorkView.dayStarts`. */
  days: WorkDay[];
}

export interface WorkView {
  sinceMs: number;
  dayStarts: number[];
  /** Busiest first; the quiet ones at the end, longest quiet first. */
  projects: ProjectWork[];
  problems: string[];
}

export type WorkMetric = "activeMinutes" | "prompts" | "replies" | "added";

export const WORK_METRICS: { id: WorkMetric; label: string }[] = [
  { id: "activeMinutes", label: "Active time" },
  { id: "prompts", label: "Prompts" },
  { id: "replies", label: "Replies" },
  { id: "added", label: "Lines added" },
];

/** The most lines one chart draws: past eight, colors stop being told apart. */
export const MAX_LINES = 8;

export const metricOf = (d: WorkDay | ProjectWork, metric: WorkMetric) => d[metric];

/** The `n` projects with the most of `metric`, those with none left out. */
export function topProjects(projects: ProjectWork[], metric: WorkMetric, n: number): ProjectWork[] {
  return projects
    .filter((p) => metricOf(p, metric) > 0)
    .sort((a, b) => metricOf(b, metric) - metricOf(a, metric))
    .slice(0, Math.min(n, MAX_LINES));
}

/**
 * Each shown project's color slot (0 to 7). A project keeps its color while it stays shown, however the others
 * change; a new one takes the lowest free slot. So a filter never repaints the lines that survive it.
 */
export function assignSlots(prev: Record<string, number>, shown: string[]): Record<string, number> {
  const next: Record<string, number> = {};
  for (const f of shown) if (prev[f] !== undefined) next[f] = prev[f];
  const used = new Set(Object.values(next));
  for (const f of shown) {
    if (next[f] !== undefined) continue;
    let slot = 0;
    while (used.has(slot)) slot++;
    next[f] = slot;
    used.add(slot);
  }
  return next;
}

export const sameSlots = (a: Record<string, number>, b: Record<string, number>) =>
  Object.keys(a).length === Object.keys(b).length && Object.entries(a).every(([k, v]) => b[k] === v);

/** The y axis's ticks from 0 to past `max`, at a round step (1, 2 or 5 × a power of ten; whole hours for time). */
export function niceTicks(max: number, metric: WorkMetric, count = 4): number[] {
  if (max <= 0) return [0, 1];
  const rough = max / count;
  let step: number;
  if (metric === "activeMinutes") {
    step = rough >= 30 ? Math.ceil(rough / 60) * 60 : ([1, 2, 5, 10, 15, 30].find((s) => s >= rough) ?? 30);
  } else {
    const p = 10 ** Math.floor(Math.log10(rough));
    step = [1, 2, 5, 10].map((m) => m * p).find((s) => s >= rough) ?? 10 * p;
    step = Math.max(1, step);
  }
  const ticks = [0];
  while (ticks[ticks.length - 1] < max) ticks.push(ticks[ticks.length - 1] + step);
  return ticks;
}

/** A label's value in the metric's own words: "2h 5m" for time, "1.2k" for counts. */
export function metricText(value: number, metric: WorkMetric): string {
  if (metric === "activeMinutes") return duration(value);
  return value >= 1000 ? `${(value / 1000).toFixed(value >= 10_000 ? 0 : 1)}k` : String(value);
}
