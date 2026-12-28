import { ThemePicker } from "../ui/ThemePicker";
import { Button } from "../ui/Button";
import { DEFAULT_PREFS, FONTS, SIZES, usePrefs } from "../../lib/prefs";

/** A row of choices where exactly one is on. */
function Choice<T extends string>({ label, hint, value, options, onChange }: {
  label: string; hint: string; value: T; options: readonly { id: T; label: string }[]; onChange: (v: T) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 flex-wrap py-3 border-t border-ink-200">
      <div>
        <p className="text-body font-semibold text-ink-900">{label}</p>
        <p className="text-body-sm text-ink-500">{hint}</p>
      </div>
      <div role="radiogroup" aria-label={label} className="flex rounded-lg border border-ink-200 p-1 gap-1">
        {options.map((o) => (
          <button key={o.id} role="radio" aria-checked={value === o.id} onClick={() => onChange(o.id)}
            className={`px-3 h-8 rounded-md text-body-sm font-medium ${value === o.id ? "bg-brand-primary text-white" : "text-ink-700 hover:bg-ink-100"}`}>
            {o.label}
          </button>
        ))}
      </div>
    </div>
  );
}

export function Appearance() {
  const { prefs, set } = usePrefs();
  return (
    <div className="space-y-5">
      <section aria-label="Theme" className="space-y-3">
        <h3 className="text-body-lg font-semibold text-ink-900">Theme</h3>
        <ThemePicker />
      </section>

      <section aria-label="Font" className="space-y-3">
        <h3 className="text-body-lg font-semibold text-ink-900">Font</h3>
        <div role="radiogroup" aria-label="Font" className="grid grid-cols-5 gap-2">
          {FONTS.map((f) => (
            <button key={f.id} role="radio" aria-checked={prefs.font === f.id} onClick={() => set({ font: f.id })}
              className={`rounded-xl border-2 p-3 text-left ${prefs.font === f.id ? "border-emerald-500 bg-emerald-50" : "border-ink-200 hover:border-ink-300"}`}>
              <span aria-hidden className="block text-[30px] leading-9 text-ink-900" style={{ fontFamily: f.stack }}>Ag</span>
              <span className="block text-body-sm font-semibold text-ink-900">{f.label}</span>
              <span className="block text-micro text-ink-500">{f.note}</span>
            </button>
          ))}
        </div>
      </section>

      <section aria-label="Reading and comfort">
        <Choice label="Text size" hint="Makes all writing in the app smaller or larger." value={prefs.size} options={SIZES} onChange={(size) => set({ size })} />
        <Choice label="Contrast" hint="High gives darker text, clear borders and solid panels." value={prefs.contrast}
          options={[{ id: "normal", label: "Normal" }, { id: "high", label: "High" }]} onChange={(contrast) => set({ contrast })} />
        <Choice label="Background" hint="The picture behind the panels." value={prefs.background}
          options={[{ id: "picture", label: "Picture" }, { id: "plain", label: "Plain" }]} onChange={(background) => set({ background })} />
        <Choice label="Movement" hint="Reduced turns off animations." value={prefs.motion}
          options={[{ id: "normal", label: "Normal" }, { id: "reduced", label: "Reduced" }]} onChange={(motion) => set({ motion })} />
      </section>

      <p role="status" className="text-body-sm text-ink-500">Changes apply at once and are remembered on this computer.</p>
      <Button variant="secondary" size="sm" onClick={() => set(DEFAULT_PREFS)}>Reset to standard</Button>
    </div>
  );
}
