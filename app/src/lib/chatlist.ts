// A long chat list, kept navigable: each folder's pinned chats first, then the live ones (needing you, working,
// paused, idle), then the rest by when they last did something; chats idle for days archived by themselves; and
// ctrl+K's search over every chat. Pure, so its tests run under plain Node.
import { type ChatRecord, type LiveChat, type Tone, chatTone, lastActive, samePath } from "./places.ts";

/** backend.ts's `ChatRecord`, as far as these read it. */
export interface ListedChat extends ChatRecord {
  pinned?: boolean;
  archived?: number | null;
  summary?: string | null;
  harness?: string | null;
  role?: string | null;
  team?: { name: string } | null;
}

const LIVE: Tone[] = ["waiting", "working", "paused", "idle"];

/**
 * A folder's chats in the sidebar's order: pinned, then live (needing you first), then the most recently active.
 * Sorting by start time alone buried a chat in use under newer ones nobody touched (as on Home).
 */
export function folderOrder<C extends ListedChat>(chats: C[], live: LiveChat[], touched: Record<string, number>): C[] {
  const states = new Map(live.map((l) => [l.id, l]));
  const rank = (c: C) => {
    const r = LIVE.indexOf(chatTone(states.get(c.id)).tone);
    return r < 0 ? LIVE.length : r;
  };
  return [...chats].sort(
    (a, b) => Number(!!b.pinned) - Number(!!a.pinned) || rank(a) - rank(b) || lastActive(b, touched) - lastActive(a, touched),
  );
}

/** The chats shown in a folder, and its archived ones (the latest archived first) for its Archived row. */
export function splitArchived<C extends ListedChat>(chats: C[]): { shown: C[]; archived: C[] } {
  return {
    shown: chats.filter((c) => !c.archived),
    archived: chats.filter((c) => !!c.archived).sort((a, b) => (b.archived ?? 0) - (a.archived ?? 0)),
  };
}

const DAY = 86_400;

/**
 * The chats to archive by themselves: idle for `days` (by [`lastActive`]) and not running at all. Never a pinned
 * chat, a team member (its team lists it), the open one, or one already archived. `days` 0: auto-archive is off.
 */
export function staleChats<C extends ListedChat>(
  chats: C[],
  live: LiveChat[],
  touched: Record<string, number>,
  nowSec: number,
  days: number,
  openId: string | null,
): C[] {
  if (days <= 0) return [];
  const running = new Set(live.map((l) => l.id));
  // A chat with no stamp may be in use: stamps began in 1.0.5 and live in this window's storage. Its days count from
  // when it's first stamped (`unstamped`), not from when it was made.
  return chats.filter(
    (c) =>
      !c.pinned &&
      !c.archived &&
      !c.team &&
      c.id !== openId &&
      !running.has(c.id) &&
      touched[c.id] !== undefined &&
      nowSec - lastActive(c, touched) >= days * DAY,
  );
}

/** The chats with no last-used stamp: the sweep stamps them now, so their idle days start counting from today. */
export const unstamped = <C extends ListedChat>(chats: C[], touched: Record<string, number>) => chats.filter((c) => touched[c.id] === undefined);

/** A chat's folder as ctrl+K shows and searches it: its last two parts ("Projects/nebula"), or "Home" for the home folder. */
export const shortFolder = (folder: string, home?: string) =>
  home && samePath(folder, home) ? "Home" : folder.split(/[\\/]/).filter(Boolean).slice(-2).join("/");

/**
 * Ctrl+K: the chats matching every word of `query` in their title, folder, agent, role or wrap-up line, the best
 * first (a title starting with a word, then containing it; archived ones after the rest), then the most recently
 * active. An empty query lists them as a folder does ([`folderOrder`]: pinned, needing you, working…), archived last.
 */
export function searchChats<C extends ListedChat>(
  chats: C[],
  query: string,
  touched: Record<string, number>,
  live: LiveChat[] = [],
  limit = 50,
  home?: string,
): C[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const newest = (a: C, b: C) => lastActive(b, touched) - lastActive(a, touched);
  if (words.length === 0) {
    const { shown, archived } = splitArchived(chats);
    return [...folderOrder(shown, live, touched), ...archived].slice(0, limit);
  }
  const scored: { c: C; score: number }[] = [];
  for (const c of chats) {
    const title = c.title.toLowerCase();
    const text = [title, shortFolder(c.folder, home), c.harness ?? "marv", c.role ?? "", c.summary ?? ""].join(" ").toLowerCase();
    if (!words.every((w) => text.includes(w))) continue;
    let score = c.archived ? -1 : 0;
    for (const w of words) score += title.startsWith(w) ? 3 : title.includes(w) ? 2 : 0;
    scored.push({ c, score });
  }
  return scored
    .sort((a, b) => b.score - a.score || newest(a.c, b.c))
    .slice(0, limit)
    .map((s) => s.c);
}

/** Settings → Appearance: archive chats idle this many days (0: never). */
export const AUTO_ARCHIVE_CHOICES = [0, 3, 7, 30];
const AUTO_KEY = "marv-auto-archive";

export function autoArchiveDays(): number {
  try {
    const v = Number(localStorage.getItem(AUTO_KEY));
    return localStorage.getItem(AUTO_KEY) !== null && AUTO_ARCHIVE_CHOICES.includes(v) ? v : 7;
  } catch {
    return 7;
  }
}

export function setAutoArchiveDays(days: number) {
  try {
    localStorage.setItem(AUTO_KEY, String(days));
  } catch {}
}
