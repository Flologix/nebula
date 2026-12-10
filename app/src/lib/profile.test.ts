// `npm test`: plain Node (node:test), the TypeScript stripped.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fromPortable, pinnedFirst, readProfile, syncDirection, toPortable } from "./profile-data.ts";

test("pinned folders travel under the home folder as ~/..., and land in another computer's home", () => {
  assert.equal(toPortable("/home/me/Projects/nebula", "/home/me"), "~/Projects/nebula");
  assert.equal(toPortable("/srv/work", "/home/me"), "/srv/work", "outside home: as it is");
  assert.equal(toPortable("/home/meg/x", "/home/me"), "/home/meg/x", "a folder beside home isn't under it");
  assert.equal(fromPortable("~/Projects/nebula", "/Users/me"), "/Users/me/Projects/nebula");
  assert.equal(fromPortable("~/Projects/nebula", "C:\\Users\\me"), "C:\\Users\\me\\Projects\\nebula");
  assert.equal(toPortable("C:\\Users\\me\\Projects\\nebula", "C:\\Users\\me"), "~/Projects/nebula");
});

test("pinned folders come first, in the order pinned; the rest keep theirs", () => {
  const entries = ["a", "b", "c", "d"].map((name) => ({ name }));
  const order = pinnedFirst(entries, (e) => `/r/${e.name}`, ["/r/d", "/elsewhere", "/r/b"]);
  assert.deepEqual(order.map((e) => e.name), ["d", "b", "a", "c"]);
});

test("the account's preferences are checked; the newer side wins, and an empty account is sent this computer's", () => {
  assert.deepEqual(readProfile({ theme: "amber", autoArchiveDays: 30, pinnedFolders: ["~/x", 3], keepOutput: true, extra: 1 }), {
    theme: "amber",
    autoArchiveDays: 30,
    pinnedFolders: ["~/x"],
    keepOutput: true,
  });
  assert.deepEqual(readProfile({ theme: "neon", autoArchiveDays: 5, pinnedFolders: "x" }), {});
  assert.deepEqual(readProfile(null), {});
  assert.equal(syncDirection(0, null), "send");
  assert.equal(syncDirection(5, 9), "take");
  assert.equal(syncDirection(9, 5), "send");
  assert.equal(syncDirection(5, 5), "same");
});
