/** Settings sync's rules, apart from profile.ts's storage and events (no DOM here: the tests' Node can read it). */
import { THEMES, type ThemePref } from "./themes.ts";
import { AUTO_ARCHIVE_CHOICES } from "./chatlist.ts";

/** A folder's entries with the pinned ones first (in the order pinned), the rest as they were. */
export function pinnedFirst<E>(entries: E[], pathOf: (e: E) => string, pinned: string[]): E[] {
  const at = (e: E) => pinned.indexOf(pathOf(e));
  return [...entries.filter((e) => at(e) >= 0).sort((a, b) => at(a) - at(b)), ...entries.filter((e) => at(e) < 0)];
}

/** The synced preferences. Pinned folders under the home folder travel as `~/...`, so another computer's home fits. */
export interface Profile {
  theme: ThemePref;
  autoArchiveDays: number;
  pinnedFolders: string[];
  keepOutput: boolean;
}

const sep = (home: string) => (home.includes("\\") ? "\\" : "/");

export function toPortable(path: string, home: string): string {
  if (!home) return path;
  if (path === home) return "~";
  return path.startsWith(home + sep(home)) ? `~/${path.slice(home.length + 1).split(sep(home)).join("/")}` : path;
}

export function fromPortable(path: string, home: string): string {
  if (!home || !(path === "~" || path.startsWith("~/"))) return path;
  return path === "~" ? home : home + sep(home) + path.slice(2).split("/").join(sep(home));
}

/** The account's preferences, checked: whatever's unknown or malformed is left as it is here. */
export function readProfile(value: unknown): Partial<Profile> {
  const v = (typeof value === "object" && value !== null ? value : {}) as Record<string, unknown>;
  const out: Partial<Profile> = {};
  if (typeof v.theme === "string" && (THEMES as string[]).includes(v.theme)) out.theme = v.theme as ThemePref;
  if (typeof v.autoArchiveDays === "number" && AUTO_ARCHIVE_CHOICES.includes(v.autoArchiveDays)) out.autoArchiveDays = v.autoArchiveDays;
  if (Array.isArray(v.pinnedFolders)) out.pinnedFolders = v.pinnedFolders.filter((p): p is string => typeof p === "string").slice(0, 200);
  if (typeof v.keepOutput === "boolean") out.keepOutput = v.keepOutput;
  return out;
}

/** Which way a sync goes: the account's newer (take it), this computer's newer (send it), or the same. */
export function syncDirection(localAt: number, accountAt: number | null): "take" | "send" | "same" {
  if (accountAt === null) return "send";
  if (accountAt > localAt) return "take";
  return localAt > accountAt ? "send" : "same";
}
