import { useCallback, useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { addDays, addMonths, differenceInCalendarDays, eachDayOfInterval, endOfMonth, format, getDay, isWeekend, parseISO, startOfMonth } from "date-fns";
import { AlertTriangle, CalendarClock, CheckCircle2, ChevronLeft, ChevronRight, Palmtree, UserX, X } from "lucide-react";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";
import { Modal } from "../components/ui/Modal";
import { Tabs } from "../components/ui/Tabs";
import { initials } from "../components/ui/Avatar";
import { Empty, LoadError, Skeleton } from "../components/ui/States";
import { Timeline } from "../components/absence/Timeline";
import { fmt, iso, type AbsenceRecord, type Event } from "../components/absence/shared";

function MonthView() {
  const [month, setMonth] = useState(() => startOfMonth(new Date()));
  const [events, setEvents] = useState<Event[]>([]);
  const [picked, setPicked] = useState(() => iso(new Date()));
  const [error, setError] = useState("");

  const load = useCallback(() => {
    invoke<Event[]>("get_calendar_events", { startDate: iso(month), endDate: iso(endOfMonth(month)) })
      // requests nobody has decided on yet are not absences
      .then((e) => { setEvents(e.filter((x) => x.status !== "Registered")); setError(""); })
      .catch((e) => setError(String(e)));
  }, [month]);
  useEffect(load, [load]);

  const days = eachDayOfInterval({ start: month, end: endOfMonth(month) });
  const on = (day: string) => events.filter((e) => e.start_date <= day && e.end_date >= day);
  const move = (by: number) => { const next = addMonths(month, by); setMonth(next); setPicked(iso(next)); };

  return (
    <section aria-label="Month view" className="card p-4 space-y-3">
      <div className="flex items-center justify-between">
        <h2 className="text-body-lg font-semibold text-ink-900">{format(month, "MMMM yyyy")}</h2>
        <div className="flex gap-1">
          <Button variant="ghost" size="sm" aria-label="Previous month" onClick={() => move(-1)}><ChevronLeft className="w-4 h-4" /></Button>
          <Button variant="ghost" size="sm" aria-label="Next month" onClick={() => move(1)}><ChevronRight className="w-4 h-4" /></Button>
        </div>
      </div>
      {error && <LoadError message={error} onRetry={load} />}
      <div className="grid grid-cols-7 gap-1 text-center">
        {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((d) => <span key={d} className="text-micro text-ink-500">{d}</span>)}
        {Array.from({ length: (getDay(month) + 6) % 7 }, (_, i) => <span key={`pad${i}`} />)}
        {days.map((d) => {
          const key = iso(d);
          const count = isWeekend(d) ? 0 : on(key).length;
          return (
            <button key={key} onClick={() => setPicked(key)} aria-pressed={picked === key}
              aria-label={`${format(d, "d MMMM")}: ${count} on leave`}
              className={`h-11 rounded-lg border flex flex-col items-center justify-center ${picked === key ? "border-emerald-500" : "border-transparent"} ${count ? "bg-emerald-50" : "hover:bg-ink-100"}`}>
              <span className={`text-body-sm tnum ${isWeekend(d) ? "text-ink-500" : "text-ink-900"}`}>{d.getDate()}</span>
              {count > 0 && <span className="text-micro font-bold text-emerald-500 tnum">{count} out</span>}
            </button>
          );
        })}
      </div>
      <div className="border-t border-ink-200 pt-2">
        <p className="text-label text-ink-500">{format(parseISO(picked), "EEEE d MMMM")}</p>
        {on(picked).length === 0 ? <p className="text-body-sm text-ink-500 py-1">Nobody is on leave.</p> : (
          <ul className="max-h-28 overflow-auto">
            {on(picked).map((e) => <li key={e.id} className="text-body-sm text-ink-900 py-0.5">{e.employee_name} <span className="text-ink-500">({e.leave_type}, until {fmt(e.end_date)})</span></li>)}
          </ul>
        )}
      </div>
    </section>
  );
}

export function Absence() {
  const [records, setRecords] = useState<AbsenceRecord[] | null>(null);
  const [soon, setSoon] = useState<Event[]>([]);
  const [selected, setSelected] = useState<AbsenceRecord | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [modalError, setModalError] = useState("");
  const [version, setVersion] = useState(0);
  const [params, setParams] = useSearchParams();
  const tab = params.get("tab") ?? "today";
  const setTab = (next: string) => setParams({ tab: next }, { replace: true });

  const load = useCallback(() => {
    invoke<AbsenceRecord[]>("get_absences").then((r) => { setRecords(r); setError(""); }).catch((e) => setError(String(e)));
    const now = new Date();
    invoke<Event[]>("get_calendar_events", { startDate: iso(addDays(now, 1)), endDate: iso(addDays(now, 14)) })
      .then((e) => setSoon(e.filter((x) => x.status === "Approved" && x.start_date > iso(now)).sort((a, b) => a.start_date.localeCompare(b.start_date))))
      .catch(console.error);
  }, []);
  useEffect(load, [load]);

  const confirm = async (status: "on_time" | "late" | "not_returned") => {
    if (!selected) return;
    setBusy(true); setModalError("");
    try {
      await invoke("confirm_return", { req: { application_id: selected.id, return_status: status } });
      setSelected(null);
      setVersion((v) => v + 1);
      load();
    } catch (err) { setModalError(String(err)); }
    setBusy(false);
  };

  // ISO dates compare correctly as strings, which avoids time-zone surprises.
  const today = iso(new Date());
  const approved = (records ?? []).filter((r) => r.status === "Approved");
  const out = approved.filter((r) => r.reporting_date >= today);
  const overdue = approved.filter((r) => r.reporting_date < today);
  const absent = (records ?? []).filter((r) => r.status === "Absent");
  const groups = [
    { title: "Out today", tone: "text-emerald-500", rows: out, empty: "Everyone is at work.", action: "Confirm return",
      note: (r: AbsenceRecord) => (r.reporting_date === today ? "Due back today" : `Back on ${fmt(r.reporting_date)}`) },
    { title: "Overdue returns", tone: "text-danger-500", rows: overdue, empty: "No one is overdue.", action: "Resolve",
      note: (r: AbsenceRecord) => { const n = differenceInCalendarDays(new Date(), parseISO(r.reporting_date)); return `Was due ${fmt(r.reporting_date)}, ${n} ${n === 1 ? "day" : "days"} ago`; } },
    { title: "Marked absent", tone: "text-danger-500", rows: absent, empty: "", action: "They are back",
      note: (r: AbsenceRecord) => `Was due ${fmt(r.reporting_date)}` },
  ].filter((g) => g.rows.length > 0 || g.empty);
  const wasAbsent = selected?.status === "Absent";
  const open = (r: AbsenceRecord) => { setModalError(""); setSelected(r); };

  const tiles = [
    { label: "Out today", value: out.length, icon: Palmtree, tone: "text-emerald-500", to: "today" },
    { label: "Overdue returns", value: overdue.length, icon: AlertTriangle, tone: overdue.length ? "text-danger-500" : "text-ink-500", to: "returns" },
    { label: "Marked absent", value: absent.length, icon: UserX, tone: absent.length ? "text-danger-500" : "text-ink-500", to: "returns" },
    { label: "Leaving within 14 days", value: soon.length, icon: CalendarClock, tone: "text-emerald-500", to: "timeline" },
  ];

  const now = (
    <div className="grid grid-cols-[1fr_22rem] gap-3 items-start">
      <div className="space-y-3 min-w-0">
        <section aria-label="Away now" className="card p-4">
          <h2 className="text-h3 font-bold text-ink-900 mb-3">Away now</h2>
          {out.length === 0 ? <Empty>Everyone is at work.</Empty> : (
            <ul className="grid grid-cols-2 gap-3">
              {out.map((r) => {
                const whole = Math.max(1, differenceInCalendarDays(parseISO(r.reporting_date), parseISO(r.start_date)));
                const gone = Math.min(whole, Math.max(0, differenceInCalendarDays(new Date(), parseISO(r.start_date))));
                const left = whole - gone;
                return (
                  <li key={r.id} className="rounded-xl border border-ink-200 p-3 space-y-2">
                    <div className="flex items-center gap-3">
                      <span aria-hidden className="w-10 h-10 rounded-full bg-emerald-50 text-emerald-500 font-bold flex items-center justify-center shrink-0">{initials(r.employee_name)}</span>
                      <div className="min-w-0">
                        <p className="text-body font-semibold text-ink-900 truncate">{r.employee_name}</p>
                        <p className="text-body-sm text-ink-500">{left === 0 ? "Due back today" : `${left} ${left === 1 ? "day" : "days"} until ${fmt(r.reporting_date)}`}</p>
                      </div>
                    </div>
                    <div aria-hidden className="h-1.5 rounded-full bg-ink-100 overflow-hidden"><div className="h-full bg-emerald-500" style={{ width: `${(gone / whole) * 100}%` }} /></div>
                    <Button variant="secondary" size="sm" onClick={() => open(r)}>Confirm return</Button>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
        <section aria-label="Leaving soon" className="card p-4">
          <h2 className="text-h3 font-bold text-ink-900">Leaving soon</h2>
          {soon.length === 0 ? <Empty>No approved leave starts in the next 14 days.</Empty> : (
            <ul className="divide-y divide-ink-100 mt-1">
              {soon.map((e) => (
                <li key={e.id} className="py-2 flex items-center gap-3">
                  <span className="w-16 shrink-0 text-body-sm font-semibold text-emerald-500 tnum">{fmt(e.start_date)}</span>
                  <span className="flex-1 min-w-0 truncate text-body text-ink-900">{e.employee_name}</span>
                  <span className="text-body-sm text-ink-500">{e.leave_type}, until {fmt(e.end_date)}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
      <MonthView key={version} />
    </div>
  );

  const returns = (
    <div className="grid grid-cols-3 gap-3 items-start">
      {groups.map((g) => (
        <section key={g.title} aria-label={g.title} className="card p-0 overflow-hidden">
          <h2 className="px-4 py-2.5 border-b border-ink-200 flex justify-between text-body-lg font-semibold text-ink-900">
            {g.title} <span className={`tnum ${g.rows.length ? g.tone : "text-ink-500"}`}>{g.rows.length}</span>
          </h2>
          {g.rows.length === 0 ? <Empty>{g.empty}</Empty> : (
            <ul className="divide-y divide-ink-100 max-h-[26rem] overflow-auto">
              {g.rows.map((r) => (
                <li key={r.id} className="px-4 py-2 space-y-1">
                  <p className="text-body font-medium text-ink-900 truncate">{r.employee_name}</p>
                  <p className="text-body-sm text-ink-500">{g.note(r)}</p>
                  <Button variant="secondary" size="sm" onClick={() => open(r)}>{g.action}</Button>
                </li>
              ))}
            </ul>
          )}
        </section>
      ))}
    </div>
  );

  return (
    <div className="space-y-3">
      <PageHeader title="Absence and return" subtitle="Who is away, who is late back, and what is coming." />
      {error && <LoadError message={error} onRetry={load} />}
      {!records ? (!error && <Skeleton label="Loading absences" />) : (
        <>
          <div className="grid grid-cols-4 gap-3">
            {tiles.map((t) => (
              <button key={t.label} onClick={() => setTab(t.to)} className="card px-4 py-3 text-left flex items-center justify-between gap-3">
                <span><span className="block text-label text-ink-500">{t.label}</span><span className={`block text-h1 font-bold tnum ${t.tone}`}>{t.value}</span></span>
                <t.icon className={`w-6 h-6 ${t.tone}`} aria-hidden />
              </button>
            ))}
          </div>
          <Tabs value={tab} onChange={setTab} tabs={[
            { id: "today", label: "Today", content: now },
            { id: "timeline", label: "Timeline", content: <Timeline key={version} /> },
            { id: "returns", label: `Returns (${overdue.length + absent.length + out.length})`, content: returns },
          ]} />
        </>
      )}

      {selected && (
        <Modal label="Confirm return" onClose={() => setSelected(null)}>
          <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-md p-6 space-y-4">
            <div className="flex justify-between items-center">
              <h2 className="text-h2 font-bold text-ink-900">{wasAbsent ? "Employee is back" : "Confirm return"}</h2>
              <button onClick={() => setSelected(null)} aria-label="Close" className="text-ink-500"><X className="w-5 h-5" /></button>
            </div>
            <p className="text-body text-ink-700">{selected.employee_name} was expected on {fmt(selected.reporting_date)}.</p>
            {modalError && <LoadError message={modalError} />}
            <div className="space-y-2">
              {!wasAbsent && <Button variant="secondary" className="w-full justify-start h-11" onClick={() => confirm("on_time")} disabled={busy}><CheckCircle2 className="w-5 h-5 text-success-500 mr-2" /> Returned on time</Button>}
              <Button variant="secondary" className="w-full justify-start h-11" onClick={() => confirm("late")} disabled={busy}><AlertTriangle className="w-5 h-5 text-warning-500 mr-2" /> Returned late</Button>
              {!wasAbsent && <Button variant="danger" className="w-full justify-start h-11" onClick={() => confirm("not_returned")} disabled={busy}><X className="w-5 h-5 mr-2" /> Not returned (absent)</Button>}
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
