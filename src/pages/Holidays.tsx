import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { eachDayOfInterval, endOfMonth, format, getDay, parseISO, isWeekend } from "date-fns";
import { holidayIcon } from "../lib/holidayIcon";
import {
  ChevronLeft, ChevronRight, Sparkles, Upload, Globe, Plus, Pencil, Trash2, X, AlertCircle, CheckCircle2, Info, Check,
} from "lucide-react";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { parseHolidayCsv, parseIcs, parseNager, type HolidayParseResult } from "../lib/holidayImport";
import { PageHeader } from "../components/ui/PageHeader";
import { Modal } from "../components/ui/Modal";

interface Holiday { id: string; name: string; date: string; provisional: boolean; source: string; scope: string; }
interface Notice { kind: "ok" | "error" | "info"; text: string; }
interface ImportSummary { added: number; updated: number; existing: number; invalid: number; }
interface Draft { id: string | null; name: string; date: string; provisional: boolean; scope: string; }

function YearCalendar({ year, rows, onPick }: { year: number; rows: Holiday[]; onPick: (h: Holiday) => void }) {
  return (
    <div className="grid grid-cols-4 gap-3">
      {Array.from({ length: 12 }, (_, m) => {
        const first = new Date(year, m, 1);
        const here = rows.filter((h) => Number(h.date.slice(5, 7)) === m + 1);
        return (
          <section key={m} aria-label={format(first, "MMMM")} className="card p-3">
            <h2 className="text-body font-semibold text-ink-900 mb-1">{format(first, "MMMM")}</h2>
            <div className="grid grid-cols-7 text-center text-micro tnum">
              {["M", "T", "W", "T", "F", "S", "S"].map((d, i) => <span key={i} aria-hidden className="text-ink-500">{d}</span>)}
              {Array.from({ length: (getDay(first) + 6) % 7 }, (_, i) => <span key={`pad${i}`} />)}
              {eachDayOfInterval({ start: first, end: endOfMonth(first) }).map((d) => {
                const marked = here.some((h) => h.date === format(d, "yyyy-MM-dd"));
                return <span key={d.getDate()} className={`leading-5 rounded-full ${marked ? "bg-brand-primary text-white font-bold" : isWeekend(d) ? "text-ink-500" : "text-ink-900"}`}>{d.getDate()}</span>;
              })}
            </div>
            <ul className="mt-2 space-y-1">
              {here.map((h) => {
                const Icon = holidayIcon(h.name);
                return (
                  <li key={h.id}>
                    <button onClick={() => onPick(h)} className="w-full flex items-start gap-1.5 text-left text-micro text-ink-900 hover:underline">
                      <Icon className="w-3.5 h-3.5 shrink-0 text-emerald-500" />
                      <span>{parseISO(h.date).getDate()} {h.name}{h.scope !== "National" ? ` (${h.scope})` : ""}{h.provisional ? ", provisional" : ""}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

const SOURCE_LABEL: Record<string, string> = {
  generated: "Generated", manual: "Added by you", ics: "Calendar file", csv: "CSV file", online: "Online", import: "Imported",
};

export function Holidays() {
  const thisYear = new Date().getFullYear();
  const [year, setYear] = useState(thisYear);
  const [rows, setRows] = useState<Holiday[]>([]);
  const [busy, setBusy] = useState("");
  const [notice, setNotice] = useState<Notice | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [draftError, setDraftError] = useState("");
  const [deleting, setDeleting] = useState<Holiday | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const [view, setView] = useState<"calendar" | "list">("calendar");
  const [city, setCity] = useState("");
  const [cities, setCities] = useState<string[]>([]);
  useEffect(() => { invoke<{ name: string }[]>("get_locations").then((l) => setCities(l.map((x) => x.name))).catch(console.error); }, []);
  // a city's calendar is the national holidays plus its own
  const shown = city ? rows.filter((r) => r.scope === "National" || r.scope === city) : rows;

  const load = useCallback(() => {
    invoke<Holiday[]>("get_holidays_for_year", { year }).then(setRows).catch((e) => setNotice({ kind: "error", text: String(e) }));
  }, [year]);

  useEffect(() => { load(); }, [load]);

  const summarize = (s: ImportSummary, extra: string[] = []) => {
    const parts = [`${s.added} added`];
    if (s.updated) parts.push(`${s.updated} date${s.updated === 1 ? "" : "s"} corrected`);
    if (s.existing) parts.push(`${s.existing} already present`);
    if (s.invalid) parts.push(`${s.invalid} unreadable`);
    const warn = extra.length ? ` ${extra.length} warning${extra.length === 1 ? "" : "s"}: ${extra.slice(0, 2).join(" ")}` : "";
    return `${parts.join(", ")}.${warn}`;
  };

  const runImport = async (parsed: HolidayParseResult, source: "ics" | "csv" | "online") => {
    if (parsed.rows.length === 0) {
      setNotice({ kind: "error", text: parsed.warnings[0] ?? "Nothing to import." });
      return;
    }
    const s = await invoke<ImportSummary>("import_holidays", { rows: parsed.rows, source });
    setNotice({ kind: s.added + s.updated > 0 ? "ok" : "info", text: summarize(s, parsed.warnings) });
    load();
  };

  const guard = async (key: string, fn: () => Promise<void>) => {
    setBusy(key); setNotice(null);
    try { await fn(); } catch (err) { setNotice({ kind: "error", text: String(err) }); }
    setBusy("");
  };

  const generate = () => guard("generate", async () => {
    const r = await invoke<{ added: number; existing: number }>("generate_holidays", { year });
    setNotice({
      kind: r.added > 0 ? "ok" : "info",
      text: r.added > 0 ? `Added ${r.added} holiday${r.added === 1 ? "" : "s"} for ${year}${r.existing ? ` (${r.existing} already present)` : ""}. Eid and Maulid are provisional until the moon is sighted.` : `${year} is already up to date.`,
    });
    load();
  });

  const onFile = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    guard("file", async () => {
      const text = await file.text();
      const isIcs = /\.ics$/i.test(file.name) || text.includes("BEGIN:VCALENDAR");
      await runImport(isIcs ? parseIcs(text) : parseHolidayCsv(text), isIcs ? "ics" : "csv");
    });
  };

  const fetchOnline = () => guard("online", async () => {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), 15000);
    let json: unknown;
    try {
      const res = await fetch(`https://date.nager.at/api/v3/PublicHolidays/${year}/TZ`, { signal: ctl.signal });
      if (!res.ok) throw new Error(`The service answered with status ${res.status}.`);
      json = await res.json();
    } catch (err) {
      const reason = err instanceof Error ? err.message : String(err);
      throw new Error(`Could not get the holiday list online (${reason}). Check your internet connection, or use Generate or Import file instead.`);
    } finally {
      clearTimeout(timer);
    }
    await runImport(parseNager(json), "online");
  });

  const openAdd = () => { setDraftError(""); setDraft({ id: null, name: "", date: `${year}-01-01`, provisional: false, scope: city || "National" }); };
  const openEdit = (h: Holiday) => { setDraftError(""); setDraft({ id: h.id, name: h.name, date: h.date, provisional: h.provisional, scope: h.scope }); };

  const saveDraft = async () => {
    if (!draft) return;
    setDraftError("");
    try {
      await invoke("save_holiday", { holiday: { id: draft.id, name: draft.name, date: draft.date, provisional: draft.provisional, scope: draft.scope } });
      const savedYear = Number(draft.date.slice(0, 4));
      setDraft(null);
      if (savedYear && savedYear !== year) setYear(savedYear); else load();
    } catch (err) { setDraftError(String(err)); }
  };

  const confirmDate = (h: Holiday) => guard("confirm", async () => {
    await invoke("save_holiday", { holiday: { id: h.id, name: h.name, date: h.date, provisional: false, scope: h.scope } });
    load();
  });

  const doDelete = async () => {
    if (!deleting) return;
    const h = deleting;
    setDeleting(null);
    await guard("delete", async () => { await invoke("delete_holiday", { id: h.id }); load(); });
  };

  const provisionalCount = rows.filter((r) => r.provisional).length;

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap justify-between items-end gap-4">
        <PageHeader title="Public holidays" subtitle="Holidays are excluded when leave days are counted. Weekends are always excluded." />
        <div className="flex items-center gap-2 bg-white dark:bg-dark-surface border border-ink-200 dark:border-dark-border rounded-lg p-1 shadow-sm">
          <Button variant="ghost" size="sm" className="px-2 h-8" aria-label="Previous year" onClick={() => setYear(year - 1)}><ChevronLeft className="w-4 h-4" /></Button>
          <span className="text-body font-semibold text-ink-900 dark:text-dark-text w-16 text-center tnum">{year}</span>
          <Button variant="ghost" size="sm" className="px-2 h-8" aria-label="Next year" onClick={() => setYear(year + 1)}><ChevronRight className="w-4 h-4" /></Button>
        </div>
      </div>

      <div className="flex flex-wrap gap-3">
        <Button onClick={generate} isLoading={busy === "generate"} disabled={busy !== ""}><Sparkles className="w-4 h-4" /> Generate {year}</Button>
        <Button variant="secondary" onClick={() => fileRef.current?.click()} isLoading={busy === "file"} disabled={busy !== ""}><Upload className="w-4 h-4" /> Import calendar file</Button>
        <Button variant="secondary" onClick={fetchOnline} isLoading={busy === "online"} disabled={busy !== ""}><Globe className="w-4 h-4" /> Fetch online</Button>
        <Button variant="secondary" onClick={openAdd} disabled={busy !== ""}><Plus className="w-4 h-4" /> Add holiday</Button>
        <input ref={fileRef} type="file" accept=".ics,.csv,.txt,text/calendar,text/csv" className="hidden" onChange={onFile} />
      </div>

      <div className="flex items-center gap-3">
        <div role="group" aria-label="View" className="flex gap-1">
          {(["calendar", "list"] as const).map((v) => <Button key={v} size="sm" variant={view === v ? "primary" : "secondary"} aria-pressed={view === v} onClick={() => setView(v)}>{v === "calendar" ? "Year calendar" : "List"}</Button>)}
        </div>
        <label className="flex items-center gap-2 text-body-sm text-ink-700">City
          <select className="input w-auto h-8 py-0 text-body-sm" value={city} onChange={(e) => setCity(e.target.value)}>
            <option value="">All cities</option>
            {cities.map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
        </label>
        <span className="text-body-sm text-ink-500 tnum">{shown.length} {shown.length === 1 ? "holiday" : "holidays"}</span>
      </div>

      {notice && (
        <div className={`p-3 rounded-lg flex items-start gap-2 text-body-sm ${notice.kind === "ok" ? "bg-success-50 text-success-500" : notice.kind === "error" ? "bg-danger-50 text-danger-500 border border-danger-200" : "bg-info-50 text-info-500"}`}>
          {notice.kind === "ok" ? <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5" /> : <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />}
          <span className="break-words min-w-0">{notice.text}</span>
        </div>
      )}

      {provisionalCount > 0 && (
        <div className="bg-warning-50 text-warning-500 p-3 rounded-lg flex items-start gap-2 text-body-sm">
          <Info className="w-4 h-4 shrink-0 mt-0.5" />
          <span>
            {provisionalCount} holiday{provisionalCount === 1 ? " is" : "s are"} provisional. Eid and Maulid follow the moon, so the computed date can be a day off.
            When the government announces the date, correct it with the pencil and press <strong>Confirm</strong>. Importing an official calendar file also corrects them automatically.
          </span>
        </div>
      )}

      {view === "calendar" && (
        <>
          {shown.length === 0 && <p className="card p-4 text-body text-ink-500">No holidays recorded for {year}. Press Generate {year} to add them.</p>}
          <YearCalendar year={year} rows={shown} onPick={openEdit} />
        </>
      )}
      {view === "list" && <div className="card p-0 overflow-hidden">
        <table className="w-full text-left border-collapse">
          <thead className="bg-ink-50 dark:bg-dark-bg">
            <tr>
              {["Date", "Day", "Holiday", "Source"].map((h) => <th key={h} className="px-6 py-3 text-label font-medium text-ink-700 dark:text-dark-muted border-b border-ink-200 dark:border-dark-border">{h}</th>)}
              <th className="px-6 py-3 text-label font-medium text-ink-700 dark:text-dark-muted border-b border-ink-200 dark:border-dark-border text-right">Actions</th>
            </tr>
          </thead>
          <tbody>
            {shown.length === 0 ? (
              <tr><td colSpan={5} className="p-10 text-center text-ink-500 dark:text-dark-muted">No holidays recorded for {year}. Press <strong>Generate {year}</strong> to add them.</td></tr>
            ) : shown.map((h) => {
              const d = parseISO(h.date);
              const weekend = isWeekend(d);
              return (
                <tr key={h.id} className="border-b border-ink-100 dark:border-dark-border last:border-0 hover:bg-ink-50/50 dark:hover:bg-dark-bg transition-colors">
                  <td className="px-6 py-3 text-body font-medium text-ink-900 dark:text-dark-text whitespace-nowrap tnum">{format(d, "d MMM yyyy")}</td>
                  <td className="px-6 py-3 text-body-sm text-ink-500 dark:text-dark-muted whitespace-nowrap">
                    {format(d, "EEEE")}{weekend && <span className="ml-2 text-micro text-ink-400">weekend</span>}
                  </td>
                  <td className="px-6 py-3 text-body text-ink-900 dark:text-dark-text">
                    {h.name}
                    {h.scope !== "National" && <span className="ml-2 pill pill-info">{h.scope} only</span>}
                    {h.provisional && <span className="ml-2 pill pill-warning">Provisional</span>}
                  </td>
                  <td className="px-6 py-3 text-body-sm text-ink-500 dark:text-dark-muted">{SOURCE_LABEL[h.source] ?? h.source}</td>
                  <td className="px-6 py-3 text-right whitespace-nowrap">
                    {h.provisional && (
                      <Button variant="ghost" size="sm" onClick={() => confirmDate(h)} disabled={busy !== ""} aria-label={`Confirm date of ${h.name}`}><Check className="w-4 h-4" /> Confirm</Button>
                    )}
                    <Button variant="ghost" size="sm" onClick={() => openEdit(h)} aria-label={`Edit ${h.name}`}><Pencil className="w-4 h-4" /></Button>
                    <Button variant="ghost" size="sm" onClick={() => setDeleting(h)} aria-label={`Delete ${h.name}`}><Trash2 className="w-4 h-4" /></Button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>}

      <p className="text-body-sm text-ink-500 dark:text-dark-muted">
        Changing a holiday does not recalculate leave that was already registered: those requests keep the days they were registered with.
        "Fetch online" contacts the public Nager.Date service and needs an internet connection; everything else works offline.
      </p>

      {draft && (
        <Modal label="Holiday" onClose={() => setDraft(null)}>
          <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-md overflow-hidden">
            <div className="p-6 border-b border-ink-200 dark:border-dark-border flex justify-between items-center">
              <h2 className="text-h2 font-bold text-ink-900 dark:text-dark-text">{draft.id ? "Edit holiday" : "Add holiday"}</h2>
              <button onClick={() => setDraft(null)} aria-label="Close" className="text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text"><X className="w-5 h-5" /></button>
            </div>
            <div className="p-6 space-y-4">
              {draftError && <div className="bg-danger-50 text-danger-500 p-3 rounded-md text-body-sm">{draftError}</div>}
              <Input label="Name" value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} autoFocus />
              <Input label="Date" type="date" value={draft.date} onChange={(e) => setDraft({ ...draft, date: e.target.value })} />
              <label className="flex flex-col gap-1.5">
                <span className="text-label text-ink-700 font-medium">Where it applies</span>
                <select className="input" value={draft.scope} onChange={(e) => setDraft({ ...draft, scope: e.target.value })}>
                  <option value="National">The whole country</option>
                  {cities.map((c) => <option key={c} value={c}>{c} only</option>)}
                </select>
              </label>
              <label className="flex items-start gap-2 cursor-pointer">
                <input type="checkbox" className="mt-1" checked={draft.provisional} onChange={(e) => setDraft({ ...draft, provisional: e.target.checked })} />
                <span className="text-body-sm text-ink-700 dark:text-dark-muted">Provisional: the date may still change (for example, waiting for the moon sighting).</span>
              </label>
            </div>
            <div className="p-6 pt-0 flex justify-end gap-3">
              {draft.id && <Button variant="ghost" className="mr-auto" onClick={() => { const h = rows.find((r) => r.id === draft.id); setDraft(null); if (h) setDeleting(h); }}><Trash2 className="w-4 h-4" /> Delete</Button>}
              <Button variant="ghost" onClick={() => setDraft(null)}>Cancel</Button>
              <Button onClick={saveDraft}>Save</Button>
            </div>
          </div>
        </Modal>
      )}

      {deleting && (
        <Modal label="Delete holiday" onClose={() => setDeleting(null)}>
          <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-sm p-6 space-y-4">
            <h2 className="text-h3 font-bold text-ink-900 dark:text-dark-text">Delete {deleting.name}?</h2>
            <p className="text-body-sm text-ink-500 dark:text-dark-muted">
              It will no longer be excluded from leave calculations. A generated holiday you delete is not added back when you press Generate again.
            </p>
            <div className="flex justify-end gap-3">
              <Button variant="ghost" onClick={() => setDeleting(null)}>Cancel</Button>
              <Button variant="danger" onClick={doDelete}><Trash2 className="w-4 h-4" /> Delete</Button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
