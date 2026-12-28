/** The four built-in themes. A theme is just a set of classes on <html>; the colours live in index.css. */
export type ThemeId = "light" | "dark" | "savanna" | "graphite";

export interface ThemeDef {
  id: ThemeId;
  label: string;
  description: string;
  /** Classes added to <html>. Dark themes also carry "dark" so every dark: variant applies. */
  classes: string[];
  /** Colours for the preview swatches only (the real colours come from the CSS tokens). */
  swatch: { canvas: string; surface: string; line: string; text: string; muted: string; accent: string };
}

export const THEMES: ThemeDef[] = [
  {
    id: "light", label: "Light", description: "Daylight office with blue accents.", classes: [],
    swatch: { canvas: "#D7E5FA", surface: "#FFFFFF", line: "#E2E5EA", text: "#0B1220", muted: "#4C5567", accent: "#1D57C9" },
  },
  {
    id: "dark", label: "Dark", description: "Moonlit lake with violet accents.", classes: ["dark"],
    swatch: { canvas: "#070B1D", surface: "#121A3A", line: "#2B356B", text: "#F8FAFC", muted: "#A9B6CC", accent: "#A996FF" },
  },
  {
    id: "savanna", label: "Savanna", description: "Sunset plains with terracotta accents.", classes: ["theme-savanna"],
    swatch: { canvas: "#F2EADB", surface: "#FFFCF6", line: "#E6DAC4", text: "#231C12", muted: "#6F624F", accent: "#A84B1B" },
  },
  {
    id: "graphite", label: "Graphite", description: "Misty peaks with steel blue accents.", classes: ["dark", "theme-graphite"],
    swatch: { canvas: "#0A0A0D", surface: "#17171C", line: "#2C2C35", text: "#FAFAFA", muted: "#A1A1AA", accent: "#86C8E3" },
  },
];

const ALL_CLASSES = ["dark", "theme-savanna", "theme-graphite"];

export function isThemeId(value: unknown): value is ThemeId {
  return THEMES.some((t) => t.id === value);
}

export function applyTheme(id: ThemeId): void {
  const root = document.documentElement;
  root.classList.remove(...ALL_CLASSES);
  const def = THEMES.find((t) => t.id === id) ?? THEMES[0];
  root.classList.add(...def.classes);
}

export function readStoredTheme(): ThemeId {
  try {
    const stored = localStorage.getItem("theme");
    return isThemeId(stored) ? stored : "light";
  } catch {
    return "light";
  }
}

export function storeTheme(id: ThemeId): void {
  try { localStorage.setItem("theme", id); } catch { /* storage unavailable */ }
}
