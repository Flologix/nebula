/** What a signed-in person's account carries between their computers (Settings sync), the switches for what it
 * keeps, and pinned projects. Each preference lives where it always has (theme.ts, chatlist.ts, here); this gathers
 * them, applies the account's when they're newer, and stamps every change the person makes so the newer side wins. */
import { applyTheme, storedTheme } from "./theme.ts";
import { autoArchiveDays, setAutoArchiveDays } from "./chatlist.ts";
import { type Profile, fromPortable, toPortable } from "./profile-data.ts";

export { type Profile, pinnedFirst, readProfile, syncDirection } from "./profile-data.ts";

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

export function localProfile(home: string): Profile {
  return {
    theme: storedTheme(),
    autoArchiveDays: autoArchiveDays(),
    pinnedFolders: pinnedFolders().map((p) => toPortable(p, home)),
    keepOutput: keepOutput(),
  };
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
