/** How the app looks on this computer: kept in this browser profile, applied to <html>. */
import { create } from "zustand";

export const FONTS = [
  { id: "jakarta", label: "Jakarta", note: "The standard Likizo font", stack: '"Plus Jakarta Sans Variable"' },
  { id: "inter", label: "Inter", note: "Compact and crisp", stack: '"Inter Variable"' },
  { id: "readable", label: "Atkinson", note: "Easiest to tell letters apart", stack: '"Atkinson Hyperlegible"' },
  { id: "nunito", label: "Nunito", note: "Soft and rounded", stack: '"Nunito Variable"' },
  { id: "serif", label: "Source Serif", note: "Reads like a printed page", stack: '"Source Serif 4 Variable"' },
] as const;

export const SIZES = [
  { id: "small", label: "Small", scale: 0.93 },
  { id: "normal", label: "Normal", scale: 1 },
  { id: "large", label: "Large", scale: 1.1 },
  { id: "larger", label: "Larger", scale: 1.2 },
] as const;

export interface Prefs {
  font: (typeof FONTS)[number]["id"];
  size: (typeof SIZES)[number]["id"];
  contrast: "normal" | "high";
  motion: "normal" | "reduced";
  background: "picture" | "plain";
}

export const DEFAULT_PREFS: Prefs = { font: "jakarta", size: "normal", contrast: "normal", motion: "normal", background: "picture" };

function read(): Prefs {
  try {
    const stored = JSON.parse(localStorage.getItem("likizo_prefs") || "{}") as Partial<Prefs>;
    const pick = <K extends keyof Prefs>(key: K, allowed: readonly string[]): Prefs[K] =>
      (allowed.includes(stored[key] as string) ? stored[key] : DEFAULT_PREFS[key]) as Prefs[K];
    return {
      font: pick("font", FONTS.map((f) => f.id)),
      size: pick("size", SIZES.map((s) => s.id)),
      contrast: pick("contrast", ["normal", "high"]),
      motion: pick("motion", ["normal", "reduced"]),
      background: pick("background", ["picture", "plain"]),
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

function apply(p: Prefs) {
  const root = document.documentElement;
  const font = FONTS.find((f) => f.id === p.font)!;
  root.style.setProperty("--font-sans", `${font.stack}, system-ui, sans-serif`);
  root.style.setProperty("--text-scale", String(SIZES.find((s) => s.id === p.size)!.scale));
  root.classList.toggle("contrast-high", p.contrast === "high");
  root.classList.toggle("reduce-motion", p.motion === "reduced");
  root.classList.toggle("no-picture", p.background === "plain");
}

const initial = read();
apply(initial);

export const usePrefs = create<{ prefs: Prefs; set: (patch: Partial<Prefs>) => void }>((set, get) => ({
  prefs: initial,
  set: (patch) => {
    const prefs = { ...get().prefs, ...patch };
    apply(prefs);
    try { localStorage.setItem("likizo_prefs", JSON.stringify(prefs)); } catch { /* storage unavailable */ }
    set({ prefs });
  },
}));
