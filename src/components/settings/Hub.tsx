import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { ArrowRight, CheckCircle2, Circle, Compass, Search } from "lucide-react";
import { Button } from "../ui/Button";
import { ALL_TABS, FINDABLE, GROUPS, type Tab } from "./sections";
import { READY_ITEMS, readiness, type ReadyId } from "../../lib/readiness";
import { STEPS, useTour } from "../../lib/tour";
import { useAuthStore } from "../../lib/store";
import { FONTS, SIZES, usePrefs } from "../../lib/prefs";
import { THEMES } from "../../lib/themes";

export function SettingsNav({ active, onPick }: { active: Tab; onPick: (t: Tab) => void }) {
  return (
    <nav aria-label="Settings sections" className="card p-2 w-52 shrink-0 space-y-2 sticky top-0">
      {GROUPS.map((g) => (
        <div key={g.name || "top"}>
          {g.name && <p className="px-3 pt-1 pb-1 text-micro font-semibold text-ink-500">{g.name}</p>}
          {g.tabs.map((t) => (
            <button key={t.id} onClick={() => onPick(t.id)} aria-current={active === t.id ? "page" : undefined}
              className={`w-full flex items-center gap-3 px-3 h-9 rounded-lg text-body font-medium ${active === t.id ? "bg-brand-primary text-white" : "text-ink-700 hover:bg-ink-100"}`}>
              <t.icon className="w-4 h-4 shrink-0" /> {t.label}
            </button>
          ))}
        </div>
      ))}
    </nav>
  );
}

export function SettingsSearch({ onPick }: { onPick: (t: Tab) => void }) {
  const [query, setQuery] = useState("");
  const navigate = useNavigate();
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const found = words.length === 0 ? [] : FINDABLE.filter((f) => words.every((w) => `${f.label} ${f.words}`.toLowerCase().includes(w))).slice(0, 6);
  const pick = (f: (typeof FINDABLE)[number]) => { setQuery(""); if (f.tab) onPick(f.tab); else navigate(f.to!); };

  return (
    <div className="relative w-64">
      <Search aria-hidden className="w-4 h-4 absolute left-3 top-3 text-ink-500" />
      <input type="search" className="input !pl-9" aria-label="Search settings" placeholder="Search settings" value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => { if (e.key === "Enter" && found[0]) pick(found[0]); if (e.key === "Escape") setQuery(""); }} />
      {words.length > 0 && (
        <ul aria-label="Search results" className="absolute z-30 mt-1 w-full rounded-lg border border-ink-200 shadow-e3 p-1" style={{ background: "var(--glass-solid)" }}>
          {found.length === 0 ? <li className="px-3 py-2 text-body-sm text-ink-500">No setting matches.</li> : found.map((f) => (
            <li key={f.label}><button onClick={() => pick(f)} className="w-full text-left px-3 py-2 rounded-md text-body-sm text-ink-900 hover:bg-ink-100">
              {f.label} <span className="text-ink-500">{f.tab ? `in ${ALL_TABS.find((t) => t.id === f.tab)!.label}` : "opens another page"}</span>
            </button></li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function SettingsHome({ settings, onPick }: { settings: Record<string, string>; onPick: (t: Tab) => void }) {
  const [done, setDone] = useState<Partial<Record<ReadyId, boolean>> | null>(null);
  const navigate = useNavigate();
  const theme = useAuthStore((s) => s.theme);
  const { prefs } = usePrefs();
  useEffect(() => { readiness().then(setDone); }, []);

  const count = done ? READY_ITEMS.filter((i) => done[i.id]).length : 0;
  const share = count / READY_ITEMS.length;
  const now: Partial<Record<Tab, string>> = {
    general: settings.org_name || "No name yet",
    backup: done?.backup === undefined ? "" : done.backup ? "A backup exists" : "No backup yet",
    appearance: `${THEMES.find((t) => t.id === theme)?.label}, ${FONTS.find((f) => f.id === prefs.font)?.label}, ${SIZES.find((s) => s.id === prefs.size)?.label.toLowerCase()} text`,
  };

  return (
    <div className="space-y-3">
      <section aria-label="Workspace readiness" className="card p-4 flex gap-5 items-center">
        <div aria-hidden className="w-24 h-24 shrink-0 rounded-full flex items-center justify-center" style={{ background: `conic-gradient(var(--color-emerald-500) ${share * 360}deg, var(--color-ink-200) 0)` }}>
          <div className="w-[76px] h-[76px] rounded-full flex items-center justify-center text-h2 font-bold text-ink-900 tnum" style={{ background: "var(--glass-solid)" }}>{count}/{READY_ITEMS.length}</div>
        </div>
        <div className="flex-1 min-w-0">
          <h2 className="text-h3 font-bold text-ink-900">{done && count === READY_ITEMS.length ? "Your workspace is ready" : "Getting your workspace ready"}</h2>
          <ul className="grid grid-cols-2 gap-x-4 mt-2">
            {READY_ITEMS.map((i) => (
              <li key={i.id}>
                <button onClick={() => navigate(i.path)} className="flex items-center gap-2 text-left text-body-sm text-ink-900 py-1 hover:underline">
                  {done?.[i.id] ? <CheckCircle2 className="w-4 h-4 shrink-0 text-success-500" aria-label="Done" /> : <Circle className="w-4 h-4 shrink-0 text-ink-500" aria-label="Not done" />}
                  {i.label}{i.optional && <span className="text-ink-500">(optional)</span>}
                </button>
              </li>
            ))}
          </ul>
        </div>
      </section>
      <div className="grid grid-cols-2 gap-3">
        {ALL_TABS.filter((t) => t.id !== "home").map((t) => (
          <button key={t.id} onClick={() => onPick(t.id)} className="card p-4 text-left flex gap-3 items-start hover:!border-emerald-500">
            <span className="w-10 h-10 rounded-xl bg-emerald-50 text-emerald-500 flex items-center justify-center shrink-0"><t.icon className="w-5 h-5" /></span>
            <span className="flex-1 min-w-0">
              <span className="block text-body-lg font-semibold text-ink-900">{t.label}</span>
              <span className="block text-body-sm text-ink-500">{t.about}</span>
              {now[t.id] && <span className="block text-body-sm font-medium text-ink-900 truncate mt-1">{now[t.id]}</span>}
            </span>
            <ArrowRight aria-hidden className="w-4 h-4 text-ink-500 shrink-0" />
          </button>
        ))}
      </div>
    </div>
  );
}

export function SettingsHelp() {
  const go = useTour((s) => s.go);
  return (
    <div className="space-y-4 max-w-2xl">
      <h2 className="text-h3 font-semibold text-ink-900">Tutorial</h2>
      <p className="text-body text-ink-700">The guided tour walks through getting the workspace ready. It stays in a corner of the screen while you work.</p>
      <Button onClick={() => go(0)}><Compass className="w-4 h-4 mr-2" /> Start the tour</Button>
      <ol className="divide-y divide-ink-200">
        {STEPS.map((s, i) => (
          <li key={s.title} className="py-2 flex items-start justify-between gap-3">
            <div><p className="text-body font-medium text-ink-900">{i + 1}. {s.title}</p><p className="text-body-sm text-ink-500">{s.body}</p></div>
            <Button variant="ghost" size="sm" aria-label={`Show step ${i + 1}: ${s.title}`} onClick={() => go(i)}>Show</Button>
          </li>
        ))}
      </ol>
    </div>
  );
}
