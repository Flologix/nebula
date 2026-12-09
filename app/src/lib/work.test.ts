// `npm test`: plain Node (node:test), the TypeScript stripped.
import assert from "node:assert/strict";
import { test } from "node:test";
import { type ProjectWork, assignSlots, metricText, niceTicks, topProjects } from "./work.ts";

const project = (folder: string, activeMinutes: number, prompts = 0): ProjectWork => ({
  folder,
  prompts,
  replies: 0,
  activeMinutes,
  added: 0,
  removed: 0,
  commits: 0,
  lastMs: null,
  agents: [],
  days: [],
});

test("the chart's top projects are the busiest by the measure picked, none with nothing", () => {
  const all = [project("/a", 10, 9), project("/b", 300, 1), project("/c", 0, 0), project("/d", 60, 4)];
  assert.deepEqual(topProjects(all, "activeMinutes", 5).map((p) => p.folder), ["/b", "/d", "/a"]);
  assert.deepEqual(topProjects(all, "prompts", 2).map((p) => p.folder), ["/a", "/d"]);
  assert.equal(topProjects(Array.from({ length: 12 }, (_, i) => project(`/${i}`, i + 1)), "activeMinutes", 20).length, 8);
});

test("a project keeps its color while it stays on the chart; a new one takes the lowest free color", () => {
  const first = assignSlots({}, ["/a", "/b", "/c"]);
  assert.deepEqual(first, { "/a": 0, "/b": 1, "/c": 2 });
  // /a leaves, /d comes: /b and /c aren't repainted, /d takes /a's color.
  assert.deepEqual(assignSlots(first, ["/c", "/b", "/d"]), { "/c": 2, "/b": 1, "/d": 0 });
});

test("the axis steps are round: whole hours for time, 1, 2 or 5 for counts", () => {
  assert.deepEqual(niceTicks(200, "activeMinutes"), [0, 60, 120, 180, 240]);
  assert.deepEqual(niceTicks(120, "activeMinutes"), [0, 60, 120]);
  assert.deepEqual(niceTicks(18, "activeMinutes"), [0, 5, 10, 15, 20]);
  assert.deepEqual(niceTicks(37, "prompts"), [0, 10, 20, 30, 40]);
  assert.deepEqual(niceTicks(3, "prompts"), [0, 1, 2, 3]);
  assert.deepEqual(niceTicks(0, "prompts"), [0, 1]);
  assert.equal(metricText(125, "activeMinutes"), "2h 5m");
  assert.equal(metricText(12_400, "added"), "12k");
});
