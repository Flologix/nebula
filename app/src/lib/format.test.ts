// `npm test`: plain Node (node:test), the TypeScript stripped.
import assert from "node:assert/strict";
import { test } from "node:test";
import { duration, lastWorked, reportsText } from "./format.ts";

test("Settings › About counts the hang reports", () => {
  assert.equal(reportsText(0), "No hang reports");
  assert.equal(reportsText(1), "1 report");
  assert.equal(reportsText(3), "3 reports");
});

test("Work by project says active time and the last work as the person reads them", () => {
  assert.deepEqual([0, 5, 60, 200].map(duration), ["—", "5m", "1h", "3h 20m"]);
  assert.equal(lastWorked(null), "no work yet");
  assert.equal(lastWorked(Date.now()), "now");
  assert.equal(lastWorked(Date.now() - 2 * 3600_000), "2h ago");
  assert.equal(lastWorked(Date.now() - 3 * 86400_000), "3d ago");
  assert.doesNotMatch(lastWorked(Date.now() - 30 * 86400_000), /ago/);
});
