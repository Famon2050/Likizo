import { useEffect, useRef, useState } from "react";
import { Check, Palette } from "lucide-react";
import { useAuthStore } from "../../lib/store";
import { THEMES } from "../../lib/themes";

/** Quick theme switcher for the top bar. */
export function ThemeMenu() {
  const theme = useAuthStore((s) => s.theme);
  const setTheme = useAuthStore((s) => s.setTheme);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDown = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => { document.removeEventListener("mousedown", onDown); document.removeEventListener("keydown", onKey); };
  }, []);

  return (
    <div className="relative" ref={ref}>
      <button
        onClick={() => setOpen(!open)}
        aria-label="Change theme"
        aria-haspopup="menu"
        aria-expanded={open}
        className="p-2 text-ink-500 dark:text-dark-muted hover:bg-ink-50 dark:hover:bg-dark-bg rounded-full transition-colors"
      >
        <Palette className="w-5 h-5" />
      </button>

      {open && (
        <div role="menu" className="absolute right-0 mt-2 w-56 bg-white dark:bg-dark-surface border border-ink-200 dark:border-dark-border rounded-xl shadow-e3 z-50 p-1.5">
          {THEMES.map((t) => (
            <button
              key={t.id}
              role="menuitemradio"
              aria-checked={t.id === theme}
              onClick={() => { setTheme(t.id); setOpen(false); }}
              className="w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left hover:bg-ink-50 dark:hover:bg-dark-bg transition-colors"
            >
              <span className="flex -space-x-1">
                {[t.swatch.canvas, t.swatch.surface, t.swatch.accent].map((c, i) => (
                  <span key={i} className="w-4 h-4 rounded-full border border-black/10" style={{ background: c }} />
                ))}
              </span>
              <span className="flex-1 text-body font-medium text-ink-900 dark:text-dark-text">{t.label}</span>
              {t.id === theme && <Check className="w-4 h-4 text-emerald-500" />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
