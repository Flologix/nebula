// `npm test`: plain Node (node:test), the TypeScript stripped.
import assert from "node:assert/strict";
import { test } from "node:test";
import { type InboxItem, boardColumns, folderLabel, mailAgo, mayConfirm, placeChats, plain, readKey, recentIds, runs, sentWords, taskChatColumn, taskColumn, taskFolders } from "./board.ts";
import type { ChatRecord, LiveChat } from "./places.ts";

type Chat = ChatRecord & { archived?: number | null };
const chat = (id: string, created: number, more: Partial<Chat> = {}): Chat => ({ id, folder: "/w/acme", title: id, created, ...more });
const live = (id: string, more: Partial<LiveChat> = {}): LiveChat => ({ id, busy: false, waiting: 0, asleep: false, cantWake: null, paused: false, ...more });
const item = (chat: string, kind: InboxItem["kind"], more: Partial<InboxItem> = {}): InboxItem => ({
  kind,
  chat,
  title: chat,
  folder: "/w/acme",
  agent: "marv",
  summary: null,
  approval: null,
  question: null,
  version: 2,
  read: false,
  ...more,
});

const NOW = 1_000_000;

test("a card goes to Needs you, then Working, then Review, then Done by its week, and never Done by itself", () => {
  const chats = [chat("asks", NOW - 10), chat("works", NOW - 20), chat("answered", NOW - 30), chat("old", NOW - 30 * 86_400), chat("quiet", NOW - 100)];
  const cols = boardColumns(chats, [live("asks", { waiting: 1 }), live("works", { busy: true })], [item("answered", "done", { summary: "Fixed." })], {}, NOW);
  assert.deepEqual(cols.needs.map((c) => c.chat.id), ["asks"]);
  assert.deepEqual(cols.working.map((c) => c.chat.id), ["works"]);
  assert.deepEqual(cols.review.map((c) => [c.chat.id, c.item?.summary]), [["answered", "Fixed."]]);
  assert.deepEqual(cols.done.map((c) => c.chat.id), ["quiet"], "a month-old chat isn't on the board");
  // A waiting card wins over a busy terminal: the agent is blocked on the person.
  const both = boardColumns([chat("x", NOW)], [live("x", { busy: true })], [item("x", "approval", { question: "Do you want to proceed?" })], {}, NOW);
  assert.equal(both.needs.length, 1);
});

test("archived chats leave the board, and each column is newest first by when it was last active", () => {
  const chats = [chat("a", NOW - 50), chat("b", NOW - 40), chat("gone", NOW, { archived: NOW })];
  const cols = boardColumns(chats, [], [], { a: NOW - 1 }, NOW);
  assert.deepEqual(cols.done.map((c) => c.chat.id), ["a", "b"]);
});

test("the inbox asks about recent chats only, newest first", () => {
  const chats = [chat("new", NOW - 60), chat("old", NOW - 10 * 86_400), chat("touched", NOW - 10 * 86_400), chat("arch", NOW, { archived: 1 })];
  assert.deepEqual(recentIds(chats, { touched: NOW - 5 }, NOW), ["touched", "new"]);
});

test("a card's snippet has no Markdown marks", () => {
  assert.equal(plain("**Fixed** the `login` bug, see [the PR](https://x/1) # done"), "Fixed the login bug, see the PR  done");
});

test("a folder is named by its last part, the home folder Home; a task goes to Home, the top folder or a chat's folder", () => {
  assert.equal(folderLabel("/home/u", "/home/u"), "Home");
  assert.equal(folderLabel("/w/acme/", "/home/u"), "acme");
  const chats = [chat("a", 1, { folder: "/w/zeta" }), chat("b", 1, { folder: "/w/acme" }), chat("c", 1, { folder: "/w/acme" }), chat("d", 1, { folder: "/elsewhere" }), chat("e", 1, { folder: "/w" })];
  assert.deepEqual(taskFolders(chats, "/w"), ["~", "", "acme", "zeta"]);
});

test("turns in a row from one side read as one block", () => {
  const r = runs([
    { from: "Person", text: "go" },
    { from: "Agent", text: "Checking." },
    { from: "Agent", text: "Done." },
  ]);
  assert.deepEqual(r, [
    { from: "Person", texts: ["go"] },
    { from: "Agent", texts: ["Checking.", "Done."] },
  ]);
});

test("a send says where it went and why not elsewhere", () => {
  assert.equal(sentWords({ sent: ["a"], missed: [], group: null, chats: [] }), "Sent: the agent's on it.");
  assert.equal(
    sentWords({ sent: ["a", "b"], missed: [{ title: "c", why: "Free runs 3 agents at once." }], group: "g", chats: [] }),
    "Sent to 2 chats. Not sent to c: Free runs 3 agents at once.",
  );
});

test("a row is marked read by its card, its terminal's question, or the chat", () => {
  assert.equal(readKey(item("c", "approval", { approval: { id: 4 } })), "c#4");
  assert.equal(readKey(item("c", "approval", { question: "Proceed?" })), "c#asks");
  assert.equal(readKey(item("c", "done")), "c");
  assert.equal(mailAgo(NOW - 30, NOW), "now");
  assert.equal(mailAgo(NOW - 7200, NOW), "2h");
});

test("a task sits with its most advanced chat, in Done once confirmed, and leaves with its chats", () => {
  const where: Record<string, "working" | "needs" | "review" | "done"> = { a: "working", b: "review", c: "needs" };
  const columnOf = (c: string) => where[c];
  assert.equal(taskColumn({ state: "accepted", chats: ["a", "b"] }, columnOf), "review");
  assert.equal(taskColumn({ state: "accepted", chats: ["a", "c"] }, columnOf), "needs");
  assert.equal(taskColumn({ state: "done", chats: ["a"] }, columnOf), "done");
  assert.equal(taskColumn({ state: "accepted", chats: ["gone"] }, columnOf), null);
  assert.equal(taskColumn({ state: "accepted", chats: [] }, columnOf), null);
});

test("a task's chats sit under it, not on their own", () => {
  const cols = boardColumns([chat("t1", NOW), chat("solo", NOW)], [live("t1", { busy: true }), live("solo", { busy: true })], [], {}, NOW, new Set(["t1"]));
  assert.deepEqual(cols.working.map((c) => c.chat.id), ["solo"]);
  assert.equal(placeChats([chat("t1", NOW)], [live("t1", { busy: true })], [], {}, NOW).get("t1")?.column, "working");
});

test("an open task's chat that hasn't answered stays Working, and only an answer in Review offers Confirm", () => {
  assert.equal(taskChatColumn("accepted", "done"), "working", "posted a moment ago, nothing said yet");
  assert.equal(taskChatColumn("done", "done"), "done");
  assert.equal(taskChatColumn("accepted", "review"), "review");
  assert.equal(taskChatColumn("accepted", undefined), undefined);
  assert.equal(mayConfirm("review", item("a", "done")), true);
  assert.equal(mayConfirm("review", item("a", "problem")), false, "an error isn't a result");
  assert.equal(mayConfirm("working", undefined), false);
  assert.equal(mayConfirm("done", undefined), false);
});
