// `npm test`: plain Node (node:test), the TypeScript stripped.
import assert from "node:assert/strict";
import { test } from "node:test";
import { MEASURES, type OutputNumbers, canCompare, change, hoursText, keptSummary, minutesPerChange, reworkShare } from "./output.ts";

const n = (more: Partial<OutputNumbers> = {}): OutputNumbers => ({
  changes: 0,
  commits: 0,
  reworked: 0,
  yourMinutes: 0,
  agentMinutes: 0,
  usdMicros: 0,
  partlyPriced: false,
  leadMs: null,
  chats: 0,
  chatsWithoutCommit: 0,
  done: 0,
  ...more,
});
const measure = (id: string) => MEASURES.find((m) => m.id === id)!;

test("per-change numbers need a change to divide by", () => {
  assert.equal(minutesPerChange(n({ yourMinutes: 30 })), null);
  assert.equal(minutesPerChange(n({ yourMinutes: 30, changes: 10 })), 3);
  assert.equal(reworkShare(n({ commits: 20, reworked: 3 })), 0.15);
});

test("fewer minutes per change is better; rework moves in points", () => {
  const minutes = measure("minutes");
  assert.deepEqual(change(minutes, n({ yourMinutes: 69, changes: 10 }), n({ yourMinutes: 100, changes: 10 })), { text: "▼ 31%", better: true });
  assert.deepEqual(change(minutes, n({ yourMinutes: 120, changes: 10 }), n({ yourMinutes: 100, changes: 10 })), { text: "▲ 20%", better: false });
  assert.equal(change(minutes, n({ yourMinutes: 10, changes: 1 }), n()), null, "no change before: no per-change number");
  assert.deepEqual(change(measure("rework"), n({ commits: 50, reworked: 4 }), n({ commits: 50, reworked: 3 })), { text: "▲ 2 pts", better: false });
});

test("lead time reads in minutes, hours, then days", () => {
  assert.equal(hoursText(0.25), "15m");
  assert.equal(hoursText(1.8), "1.8h");
  assert.equal(hoursText(30), "30h");
  assert.equal(hoursText(72), "3d");
});

test("the days before are compared only when the histories reach back to them", () => {
  const day = 86_400_000;
  assert.equal(canCompare({ historyFromMs: 10 * day, previousSinceMs: 10 * day }), true);
  assert.equal(canCompare({ historyFromMs: 10.5 * day, previousSinceMs: 10 * day }), true, "a day's slack");
  assert.equal(canCompare({ historyFromMs: 25 * day, previousSinceMs: 10 * day }), false);
  assert.equal(canCompare({ historyFromMs: null, previousSinceMs: 10 * day }), false);
});

test("more chats done is better, from none too", () => {
  assert.deepEqual(change(measure("done"), n({ done: 6 }), n({ done: 4 })), { text: "▲ 50%", better: true });
  assert.deepEqual(change(measure("done"), n({ done: 2 }), n()), { text: "▲ from 0", better: true });
  assert.deepEqual(change(measure("done"), n(), n()), { text: "same", better: true });
  assert.equal(measure("minutes").text(0), "0m");
});

test("the account's kept days: how many, from and to, and each project's, the most days first", () => {
  const day = (d: string, key: string) => ({ day: d, key, numbers: {} });
  const s = keptSummary([day("2026-11-01", ""), day("2026-11-01", "project:site"), day("2026-11-02", ""), day("2026-11-02", "project:nebula"), day("2026-11-03", "project:nebula"), day("2026-11-02", "agent:codex")]);
  assert.deepEqual(s, { days: 2, first: "2026-11-01", last: "2026-11-02", projects: [{ name: "nebula", days: 2 }, { name: "site", days: 1 }] });
  assert.deepEqual(keptSummary([]), { days: 0, first: null, last: null, projects: [] });
});
