import { Check } from "lucide-react";
import { useAuthStore } from "../../lib/store";
import { THEMES, type ThemeDef } from "../../lib/themes";

/** A miniature app window drawn from the theme's own colours. */
export function ThemePreview({ theme }: { theme: ThemeDef }) {
  const s = theme.swatch;
  return (
    <div className="rounded-lg overflow-hidden border" style={{ background: s.canvas, borderColor: s.line }} aria-hidden>
      <div className="flex gap-1.5 p-2 h-[74px]">
        <div className="w-1/4 rounded-md p-1.5 space-y-1" style={{ background: s.surface, border: `1px solid ${s.line}` }}>
          <div className="h-1.5 rounded-full" style={{ background: s.accent }} />
          <div className="h-1.5 rounded-full w-3/4" style={{ background: s.line }} />
          <div className="h-1.5 rounded-full w-2/3" style={{ background: s.line }} />
        </div>
        <div className="flex-1 rounded-md p-1.5 space-y-1.5" style={{ background: s.surface, border: `1px solid ${s.line}` }}>
          <div className="h-2 rounded-full w-1/2" style={{ background: s.text }} />
          <div className="h-1.5 rounded-full w-5/6" style={{ background: s.muted }} />
          <div className="flex gap-1.5 pt-1">
            <div className="h-3.5 w-9 rounded" style={{ background: s.accent }} />
            <div className="h-3.5 w-9 rounded" style={{ border: `1px solid ${s.line}` }} />
          </div>
        </div>
      </div>
    </div>
  );
}

export function ThemePicker() {
  const theme = useAuthStore((s) => s.theme);
  const setTheme = useAuthStore((s) => s.setTheme);

  return (
    <div role="radiogroup" aria-label="Theme" className="grid grid-cols-1 sm:grid-cols-2 gap-4">
      {THEMES.map((t) => {
        const selected = t.id === theme;
        return (
          <button
            key={t.id}
            type="button"
            role="radio"
            aria-checked={selected}
            onClick={() => setTheme(t.id)}
            className={`text-left rounded-xl border-2 p-3 transition-colors bg-white dark:bg-dark-surface ${selected ? "border-emerald-500" : "border-ink-200 dark:border-dark-border hover:border-ink-300"}`}
          >
            <ThemePreview theme={t} />
            <div className="flex items-start justify-between gap-2 mt-3">
              <div>
                <p className="text-body font-semibold text-ink-900 dark:text-dark-text">{t.label}</p>
                <p className="text-body-sm text-ink-500 dark:text-dark-muted">{t.description}</p>
              </div>
              {selected && <span className="shrink-0 w-5 h-5 rounded-full bg-emerald-500 text-white flex items-center justify-center"><Check className="w-3.5 h-3.5" /></span>}
            </div>
          </button>
        );
      })}
    </div>
  );
}
