// `npm test`: plain Node (node:test), the TypeScript stripped.
import assert from "node:assert/strict";
import { test } from "node:test";
import { type ListedChat, folderOrder, searchChats, shortFolder, splitArchived, staleChats, unstamped } from "./chatlist.ts";
import type { LiveChat } from "./places.ts";

const chat = (id: string, more: Partial<ListedChat> = {}): ListedChat => ({ id, folder: "/home/me/Projects/nebula", title: id, created: 1, ...more });
const live = (id: string, more: Partial<LiveChat> = {}): LiveChat => ({ id, busy: false, waiting: 0, asleep: false, cantWake: null, paused: false, ...more });

test("a folder lists pinned chats, then needing you, working, idle, then the rest by last activity", () => {
  const chats = [chat("old"), chat("recent", { created: 50 }), chat("busy"), chat("asks"), chat("pin", { pinned: true }), chat("used", { created: 2 })];
  const order = folderOrder(chats, [live("busy", { busy: true }), live("asks", { waiting: 1 })], { used: 100 });
  assert.deepEqual(order.map((c) => c.id), ["pin", "asks", "busy", "used", "recent", "old"]);
});

test("archived chats leave the list for the Archived row, the latest archived first", () => {
  const { shown, archived } = splitArchived([chat("a"), chat("b", { archived: 10 }), chat("c", { archived: 20 })]);
  assert.deepEqual([shown.map((c) => c.id), archived.map((c) => c.id)], [["a"], ["c", "b"]]);
});

test("only chats idle for the days, not running, pinned, in a team, open or archived are archived by themselves", () => {
  const day = 86_400;
  const now = 10 * day;
  const chats = [
    chat("stale"),
    chat("touched", {}),
    chat("running"),
    chat("pinned", { pinned: true }),
    chat("team", { team: { name: "t" } }),
    chat("open"),
    chat("gone", { archived: 5 }),
    chat("new", { created: 9 * day }),
  ];
  const stamps = Object.fromEntries(chats.map((c) => [c.id, 1]));
  const stale = staleChats(chats, [live("running", { asleep: true })], { ...stamps, touched: 8 * day, new: 9 * day }, now, 7, "open");
  assert.deepEqual(stale.map((c) => c.id), ["stale"]);
  // Upgrading from before stamps: an old chat with none may be in use, so it isn't archived; it's stamped instead.
  assert.deepEqual(staleChats(chats, [], {}, now, 7, null), []);
  assert.deepEqual(unstamped(chats, stamps).length, 0);
  assert.deepEqual(unstamped(chats, {}).map((c) => c.id), chats.map((c) => c.id));
  assert.deepEqual(staleChats(chats, [], {}, now, 0, null), [], "0 days: off");
});

test("ctrl+K matches every word anywhere, titles first, archived after, recent first; empty lists the recent", () => {
  const chats = [
    chat("fix sidebar", { created: 5 }),
    chat("nebula theme", { created: 3 }),
    chat("old theme work", { created: 9, archived: 10 }),
    chat("release", { harness: "codex", summary: "ship 1.1 → the theme ships too", created: 4 }),
    chat("site", { folder: "/home/me/flologixai-site" }),
  ];
  const ids = (q: string) => searchChats(chats, q, {}).map((c) => c.id);
  assert.deepEqual(ids("theme"), ["nebula theme", "old theme work", "release"], "a title match, an archived title match, then a summary's");
  assert.deepEqual(ids("codex ship"), ["release"]);
  assert.deepEqual(ids("flologixai"), ["site"]);
  assert.deepEqual(ids("marv sidebar"), ["fix sidebar"], "a Marv chat matches \"marv\"");
  assert.deepEqual(ids(""), ["fix sidebar", "release", "nebula theme", "site", "old theme work"]);
  const first = searchChats(chats, "", {}, [live("site", { waiting: 1 })]).map((c) => c.id);
  assert.deepEqual(first.slice(0, 2), ["site", "fix sidebar"], "with nothing typed, a chat needing you comes first");
  assert.equal(shortFolder("C:\\Users\\me\\Projects\\nebula"), "Projects/nebula");
});
