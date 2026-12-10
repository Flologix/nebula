/** What a signed-in person's account carries between their computers (Settings sync), the switches for what it
 * keeps, and pinned projects. Each preference lives where it always has (theme.ts, chatlist.ts, here); this gathers
 * them, applies the account's when they're newer, and stamps every change the person makes so the newer side wins. */
import { THEMES, type ThemePref, applyTheme, storedTheme } from "./theme.ts";
import { AUTO_ARCHIVE_CHOICES, autoArchiveDays, setAutoArchiveDays } from "./chatlist.ts";

const PINNED_KEY = "marv-pinned-folders";
const KEEP_OUTPUT_KEY = "marv-keep-output";
const SYNC_KEY = "marv-sync-settings";
const CHANGED_KEY = "marv-profile-changed";
/** Fired on window when a synced preference changes: `detail` "here" (the person, on this computer) or "account". */
export const PROFILE_EVENT = "marv-profile";

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {}
}

/** The person changed a synced preference: stamp it (the newer side wins) and tell the page. */
export function touchProfile(now = Date.now()) {
  write(CHANGED_KEY, String(now));
  window.dispatchEvent(new CustomEvent(PROFILE_EVENT, { detail: "here" }));
}

/** When a synced preference last changed here (ms); 0: never. */
export function profileChangedAt(): number {
  return Number(read(CHANGED_KEY)) || 0;
}

/** Folders pinned to the top of their list, as full paths. */
export function pinnedFolders(): string[] {
  try {
    const list = JSON.parse(read(PINNED_KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((p): p is string => typeof p === "string") : [];
  } catch {
    return [];
  }
}

export function setFolderPinned(path: string, pinned: boolean) {
  const rest = pinnedFolders().filter((p) => p !== path);
  write(PINNED_KEY, JSON.stringify(pinned ? [...rest, path] : rest));
  touchProfile();
}

/** A folder's entries with the pinned ones first (in the order pinned), the rest as they were. */
export function pinnedFirst<E>(entries: E[], pathOf: (e: E) => string, pinned: string[]): E[] {
  const at = (e: E) => pinned.indexOf(pathOf(e));
  return [...entries.filter((e) => at(e) >= 0).sort((a, b) => at(a) - at(b)), ...entries.filter((e) => at(e) < 0)];
}

/** "Keep Output in my account": off until the person turns it on. */
export function keepOutput(): boolean {
  return read(KEEP_OUTPUT_KEY) === "1";
}

export function setKeepOutput(on: boolean) {
  write(KEEP_OUTPUT_KEY, on ? "1" : "0");
  touchProfile();
}

/** "Sync settings across computers": on unless the person turned it off. Not itself synced. */
export function syncSettings(): boolean {
  return read(SYNC_KEY) !== "0";
}

export function setSyncSettings(on: boolean) {
  write(SYNC_KEY, on ? "1" : "0");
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

export function localProfile(home: string): Profile {
  return {
    theme: storedTheme(),
    autoArchiveDays: autoArchiveDays(),
    pinnedFolders: pinnedFolders().map((p) => toPortable(p, home)),
    keepOutput: keepOutput(),
  };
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

/** Puts the account's preferences in place here, stamped with when they changed there. */
export function applyProfile(p: Partial<Profile>, home: string, changedAt: number) {
  if (p.theme) applyTheme(p.theme);
  if (p.autoArchiveDays !== undefined) setAutoArchiveDays(p.autoArchiveDays);
  if (p.pinnedFolders) write(PINNED_KEY, JSON.stringify(p.pinnedFolders.map((f) => fromPortable(f, home))));
  if (p.keepOutput !== undefined) write(KEEP_OUTPUT_KEY, p.keepOutput ? "1" : "0");
  write(CHANGED_KEY, String(changedAt));
  window.dispatchEvent(new CustomEvent(PROFILE_EVENT, { detail: "account" }));
}

/** Which way a sync goes: the account's newer (take it), this computer's newer (send it), or the same. */
export function syncDirection(localAt: number, accountAt: number | null): "take" | "send" | "same" {
  if (accountAt === null) return "send";
  if (accountAt > localAt) return "take";
  return localAt > accountAt ? "send" : "same";
}
