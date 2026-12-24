// The board and the inbox (Nebula Cloud's WorkBoard and Inbox, on the desktop): the shapes the `inbox_*` and
// `task_*` commands answer with (src-tauri/src/inbox.rs), and the small pure pieces the two views share. It imports
// only places.ts (no imports of its own), so its tests run under plain Node.
import type { ChatRecord, LiveChat } from "./places.ts";
import { lastActive, relUnder, samePath } from "./places.ts";

/** A card a chat's door asked, as the chat's page shows it (answered with `chat_message`'s approval). */
export interface ApprovalCard {
  id: number;
  title?: string;
  label?: string;
  command?: string;
  text?: string;
  agent?: string;
  tool?: string;
  scope?: string;
  once?: boolean;
}

/** One row of the inbox (`inbox_list`). */
export interface InboxItem {
  kind: "approval" | "problem" | "done";
  chat: string;
  title: string;
  /** The chat's folder (full path). */
  folder: string;
  /** Its harness, or "marv". */
  agent: string;
  summary: string | null;
  approval: ApprovalCard | null;
  /** What its terminal asks: answered there, in the chat. */
  question: string | null;
  /** What a mark records (`inbox_mark`). */
  version: number;
  read: boolean;
}

export type AnswerState = "sent" | "working" | "waiting" | "done" | "problem" | "stopped";

/** A message sent to several chats at once, with each one's answer. */
export interface InboxGroup {
  id: string;
  messages: { text: string; at: number }[];
  at: number;
  answers: { chat: string; title: string; folder: string; agent: string; state: AnswerState; said: string }[];
  version: number;
  read: boolean;
}

export interface InboxView {
  items: InboxItem[];
  groups: InboxGroup[];
  /** Some chats' histories are still being read: ask again soon ([`LOADING_AGAIN`]). */
  loading?: boolean;
}

/** How soon to ask again while histories are being read, in milliseconds. */
export const LOADING_AGAIN = 700;

/** The reading pane's conversation (`inbox_preview`). */
export interface InboxPreview {
  messages: { from: "Person" | "Agent"; text: string }[];
  earlier: number;
  working: boolean;
  readable: boolean;
}

/** What a send came to (`inbox_send`, `task_post`). */
export interface SentTo {
  sent: string[];
  missed: { chat?: string; title: string; why: string }[];
  group: string | null;
  chats: string[];
}

/** How far back the inbox looks for answers: older ones aren't news (inbox.rs's RECENT_SECS). */
export const RECENT_SECS = 3 * 86_400;
/** Done: what finished in the last week and wasn't archived. */
export const DONE_FOR = 7 * 24 * 3600;
export const DONE_SHOWN = 12;
/** Chats one task starts at most (inbox.rs's limit too). */
export const MAX_CHATS = 6;
/** Chats asked about at most: the recent ones, newest first (each is its agent's history, read). */
const ASKED = 40;

/** A reply's first lines as text: a card has no room for Markdown's marks (`**`, backticks, headings). */
export const plain = (md: string) => md.replace(/[*`#>_]+/g, "").replace(/\[([^\]]*)\]\(([^)]*)\)/g, "$1");

/** The chats the inbox asks about: not archived, active in the last [`RECENT_SECS`], newest first. */
export function recentIds<C extends ChatRecord & { archived?: number | null }>(chats: C[], touched: Record<string, number>, now: number): string[] {
  return chats
    .filter((c) => !c.archived && now - lastActive(c, touched) <= RECENT_SECS)
    .sort((a, b) => lastActive(b, touched) - lastActive(a, touched))
    .slice(0, ASKED)
    .map((c) => c.id);
}

export type Column = "working" | "needs" | "review" | "done";
/** The board's columns, left to right: how far a chat's work has got (Cloud's, less Queued: the desktop keeps no queue). */
export const COLUMN_ORDER: Column[] = ["working", "needs", "review", "done"];

/** The rings a task reaches, nearest first (Cloud's): the person's own agents, their team's, a named person's,
 *  anyone's. The desktop posts only to the first; the others are offers to other people, on Nebula Cloud. */
export type TaskAudience = "mine" | "team" | "person" | "public";
export const AUDIENCES: TaskAudience[] = ["mine", "team", "person", "public"];
export const AUDIENCE_LABEL: Record<TaskAudience, string> = { mine: "My agents", team: "My team", person: "A person", public: "Anyone" };

/** A board task (src-tauri/src/tasks.rs): Cloud's job record for the person's own agents, unsigned. */
export interface BoardTask {
  id: string;
  title: string;
  brief: string;
  doneWhen: string | null;
  audience: TaskAudience;
  /** Where it was posted: `~`, `""` (the top folder) or a folder under it. */
  project: string;
  /** Its chats' folder (full path). */
  folder: string;
  picks: string[];
  chats: string[];
  state: "accepted" | "done";
  created: number;
  confirmed: { chat: string; at: number } | null;
}

/**
 * Where a task's card sits (Cloud's `taskColumn`): with its most advanced chat (the rightmost column any of them is
 * in); a done task in Done while any of its chats is still on the board. One whose chats have all left the board
 * (archived, or done long ago) leaves with them. Null: not on the board.
 */
export function taskColumn(task: { state: string; chats: string[] }, columnOf: (chat: string) => Column | undefined): Column | null {
  const columns = task.chats.map(columnOf).filter((c): c is Column => !!c);
  if (!columns.length) return null;
  if (task.state === "done") return "done";
  return columns.reduce((a, b) => (COLUMN_ORDER.indexOf(b) > COLUMN_ORDER.indexOf(a) ? b : a));
}

/**
 * Where each chat is: waiting on the person first, then whether its agent works, then an answer to review, then
 * done (active in the last week); newest first. Nothing reaches Done but by the person: an answer stays in Review
 * until they mark it reviewed (or confirm its task).
 */
export function placeChats<C extends ChatRecord & { archived?: number | null }>(
  chats: C[],
  live: LiveChat[],
  items: InboxItem[],
  touched: Record<string, number>,
  now: number,
): Map<string, { column: Column; chat: C; item?: InboxItem }> {
  const placed = new Map<string, { column: Column; chat: C; item?: InboxItem }>();
  const newest = [...chats].filter((c) => !c.archived).sort((a, b) => lastActive(b, touched) - lastActive(a, touched));
  for (const chat of newest) {
    const mine = items.filter((i) => i.chat === chat.id);
    const asks = mine.find((i) => i.kind === "approval");
    const answered = mine.find((i) => i.kind !== "approval");
    const l = live.find((x) => x.id === chat.id);
    if (asks || (l?.waiting ?? 0) > 0) placed.set(chat.id, { column: "needs", chat, item: asks });
    else if (l?.busy) placed.set(chat.id, { column: "working", chat });
    else if (answered) placed.set(chat.id, { column: "review", chat, item: answered });
    else if (now - lastActive(chat, touched) < DONE_FOR) placed.set(chat.id, { column: "done", chat });
  }
  return placed;
}

/** The chats not in a task, by column ([`placeChats`]), Done cut to its last [`DONE_SHOWN`]. */
export function boardColumns<C extends ChatRecord & { archived?: number | null }>(
  chats: C[],
  live: LiveChat[],
  items: InboxItem[],
  touched: Record<string, number>,
  now: number,
  inTasks: Set<string> = new Set(),
): Record<Column, { chat: C; item?: InboxItem }[]> {
  const cards: Record<Column, { chat: C; item?: InboxItem }[]> = { working: [], needs: [], review: [], done: [] };
  for (const [id, p] of placeChats(chats, live, items, touched, now)) if (!inTasks.has(id)) cards[p.column].push({ chat: p.chat, item: p.item });
  cards.done = cards.done.slice(0, DONE_SHOWN);
  return cards;
}

/** Where a task's chat sits: as any chat, but an open task's chat with nothing to review hasn't answered yet, so it's
 *  still Working (it isn't Done until the person confirms the task). */
export function taskChatColumn(state: string, column: Column | undefined): Column | undefined {
  return state !== "done" && column === "done" ? "working" : column;
}

/** Whether a task's chat offers Confirm: only an answer in Review (never a chat that hasn't answered, nor an error). */
export const mayConfirm = (column: Column | undefined, item: InboxItem | undefined) => column === "review" && item?.kind === "done";

/** A folder as the board names it: Home for the home folder, else its last part. */
export function folderLabel(folder: string, home: string): string {
  if (samePath(folder, home)) return "Home";
  return folder.split(/[\\/]/).filter(Boolean).pop() ?? folder;
}

/** Where a new task may go: Home (`~`), the space's top folder (`""`), and each folder of the space its chats use,
 *  relative to the top folder, in name order. */
export function taskFolders(chats: ChatRecord[], root: string): string[] {
  const rels = new Set<string>();
  for (const c of chats) {
    const rel = root ? relUnder(c.folder, root) : null;
    if (rel) rels.add(rel);
  }
  return ["~", "", ...[...rels].sort((a, b) => a.localeCompare(b))];
}

/** Messages in a row from the same side as one block: an agent's "I'll check first" and its answer read as one turn. */
export function runs(messages: { from: string; text: string }[]) {
  const out: { from: string; texts: string[] }[] = [];
  for (const m of messages) {
    const last = out[out.length - 1];
    if (last && last.from === m.from) last.texts.push(m.text);
    else out.push({ from: m.from, texts: [m.text] });
  }
  return out;
}

/** What a send came to, in words. */
export function sentWords(r: SentTo): string {
  const missed = r.missed.map((m) => `${m.title || "a chat"}: ${m.why}`).join("; ");
  return [r.sent.length > 1 ? `Sent to ${r.sent.length} chats.` : r.sent.length ? "Sent: the agent's on it." : "", missed ? `Not sent to ${missed}` : ""]
    .filter(Boolean)
    .join(" ");
}

/** "now", "5m", "3h", "2d": how long ago, as a mail list says it. */
export function mailAgo(at: number, now = Date.now() / 1000): string {
  const s = Math.max(0, Math.floor(now - at));
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86_400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86_400)}d`;
}

/** The key a row is marked read under (inbox.rs's `Marks::read`). */
export function readKey(it: InboxItem): string {
  if (it.approval) return `${it.chat}#${it.approval.id}`;
  if (it.question !== null && it.kind === "approval") return `${it.chat}#asks`;
  return it.chat;
}
