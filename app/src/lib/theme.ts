// The desktop's theme (kernel #53, Settings): Flexoki light or dark, the system's, or one of the others (Nebula's deep
// space, Amber, Honey, Forest, Ocean). A per-window convenience, kept in this window's storage; styles.css has the
// palettes (`:root`, and `:root[data-theme="<name>"]` for each other).
export type ThemePref = "system" | "light" | "dark" | "nebula" | "amber" | "honey" | "forest" | "ocean";

/** Each theme's name and the colors its swatch shows (its page, its text and an accent): styles.css's. */
export const THEME_INFO: Record<ThemePref, { label: string; paper: string; ink: string; accent: string }> = {
  system: { label: "System", paper: "linear-gradient(135deg, #fffcf0 50%, #100f0f 50%)", ink: "#6f6e69", accent: "#205ea6" },
  light: { label: "Light", paper: "#fffcf0", ink: "#100f0f", accent: "#205ea6" },
  dark: { label: "Dark", paper: "#100f0f", ink: "#cecdc3", accent: "#4385be" },
  nebula: { label: "Nebula", paper: "#0c0a1f", ink: "#ebe7ff", accent: "#b98cff" },
  amber: { label: "Amber", paper: "#14100a", ink: "#ffdca0", accent: "#ffc233" },
  honey: { label: "Honey", paper: "#fff6d6", ink: "#1f1606", accent: "#b8560c" },
  forest: { label: "Forest", paper: "#0d1410", ink: "#e2efe5", accent: "#6fcf86" },
  ocean: { label: "Ocean", paper: "#0a1220", ink: "#e3ecf8", accent: "#6fa0ff" },
};

export const THEMES = Object.keys(THEME_INFO) as ThemePref[];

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
