// The desktop's theme (kernel #53, Settings): Flexoki light or dark, the system's, or one of the others (Nebula's deep
// space, Amber, Honey, Forest, Ocean). A per-window convenience, kept in this window's storage; styles.css has the
// palettes (`:root`, and `:root[data-theme="<name>"]` for each other).
import { THEMES, THEME_INFO, type ThemePref } from "./themes.ts";

export { THEMES, THEME_INFO, type ThemePref };

const KEY = "marv-theme";

export function storedTheme(): ThemePref {
  try {
    const value = localStorage.getItem(KEY);
    return value && value !== "system" && value in THEME_INFO ? (value as ThemePref) : "system";
  } catch {
    return "system";
  }
}

let stop: (() => void) | null = null;

/** Applies `pref` now (and, for "system", whenever the system's changes) and remembers it. */
export function applyTheme(pref: ThemePref) {
  try {
    localStorage.setItem(KEY, pref);
  } catch {}
  stop?.();
  stop = null;
  if (pref !== "system") {
    document.documentElement.dataset.theme = pref;
    return;
  }
  const set = (dark: boolean) => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  };
  const query = window.matchMedia?.("(prefers-color-scheme: dark)");
  set(query?.matches ?? false);
  if (!query) return;
  const change = (e: MediaQueryListEvent) => set(e.matches);
  query.addEventListener("change", change);
  stop = () => query.removeEventListener("change", change);
}
