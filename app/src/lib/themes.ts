// The themes' names and swatch colors, apart from theme.ts's applying them (no DOM here: the tests' Node can read it).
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
