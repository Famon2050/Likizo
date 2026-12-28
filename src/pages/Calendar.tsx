import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  format, startOfMonth, endOfMonth, startOfWeek, endOfWeek, eachDayOfInterval, isSameMonth, isToday,
  addMonths, subMonths, isWeekend, parseISO,
} from "date-fns";
import { ChevronLeft, ChevronRight, LayoutGrid, Flame, X, AlertCircle } from "lucide-react";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";

interface StatItem { label: string; count: number; }
interface AdvancedStats { top_people: StatItem[]; top_cities: StatItem[]; monthly_trends: StatItem[]; }
interface CalendarEvent {
  id: string; employee_id: string; employee_name: string; leave_type: string; location_name: string | null;
  start_date: string; end_date: string; status: string;
}
interface Holiday { name: string; date: string; }

const TYPE_COLORS: { match: string; cls: string; dot: string }[] = [
  { match: "annual", cls: "bg-info-500 border-info-600 text-white", dot: "bg-info-500" },
  { match: "sick", cls: "bg-danger-500 border-danger-600 text-white", dot: "bg-danger-500" },
  { match: "compassionate", cls: "bg-[#7C3AED] border-[#6D28D9] text-white", dot: "bg-[#7C3AED]" },
  { match: "maternity", cls: "bg-[#DB2777] border-[#BE185D] text-white", dot: "bg-[#DB2777]" },
  { match: "paternity", cls: "bg-[#BE185D] border-[#9D174D] text-white", dot: "bg-[#BE185D]" },
  { match: "study", cls: "bg-[#0891B2] border-[#0E7490] text-white", dot: "bg-[#0891B2]" },
  { match: "unpaid", cls: "bg-ink-500 border-ink-700 text-white", dot: "bg-ink-500" },
  { match: "emergency", cls: "bg-[#EA580C] border-[#C2410C] text-white", dot: "bg-[#EA580C]" },
];
const FALLBACK = { cls: "bg-success-500 border-success-600 text-white", dot: "bg-success-500" };
const colorFor = (type: string) => TYPE_COLORS.find((c) => type.toLowerCase().includes(c.match)) ?? FALLBACK;

/** Pending requests are dashed, people marked absent get a red ring. */
const eventClass = (e: CalendarEvent) => {
  if (e.status === "Registered") return "bg-white dark:bg-dark-surface border-2 border-dashed border-info-500 text-info-500";
  return `${colorFor(e.leave_type).cls} ${e.status === "Absent" ? "ring-2 ring-danger-500 ring-offset-1 ring-offset-white dark:ring-offset-dark-surface" : ""}`;
};

/** Green (quiet) through yellow and orange to blood red (busiest). The number is always shown too. */
const HEAT = [
  "",
  "bg-[#22C55E] text-[#052E16]",
  "bg-[#A3E635] text-[#1A2E05]",
  "bg-[#FACC15] text-[#422006]",
  "bg-[#F97316] text-[#1C0A00]",
  "bg-[#8A0303] text-white",
];
const LEVELS = HEAT.length - 1;
// Up to five people away, the level is simply the number, so one absence never shows as red.
// Busier months spread the five colours between one person and that month's peak.
const heatLevel = (n: number, peak: number) => (n === 0 ? 0 : Math.ceil((n * LEVELS) / Math.max(peak, LEVELS)));

/** "1", "2–3" …: which head counts each colour stands for this month. */
function heatRanges(peak: number): string[] {
  const top = Math.max(peak, LEVELS);
  return Array.from({ length: LEVELS }, (_, i) => {
    const from = Math.floor((i * top) / LEVELS) + 1;
    const to = Math.floor(((i + 1) * top) / LEVELS);
    return from === to ? `${from}` : `${from}–${to}`;
  });
}

const iso = (d: Date) => format(d, "yyyy-MM-dd");

/** Names listed in a day cell before "+N more"; choosing the day shows everyone. */
const SHOWN = 6;

/** One entry per person, with how many of their records cover the day. */
function byPerson(events: CalendarEvent[]): [CalendarEvent, number][] {
  const found = new Map<string, [CalendarEvent, number]>();
  for (const e of events) {
    const entry = found.get(e.employee_id);
    if (entry) entry[1] += 1;
    else found.set(e.employee_id, [e, 1]);
  }
  return [...found.values()];
}

export function Calendar() {
  const [currentDate, setCurrentDate] = useState(new Date());
  const [events, setEvents] = useState<CalendarEvent[]>([]);
  const [holidays, setHolidays] = useState<Holiday[]>([]);
  const [viewMode, setViewMode] = useState<"month" | "heatmap">("month");
  const [stats, setStats] = useState<AdvancedStats | null>(null);
  const [selected, setSelected] = useState<Date | null>(null);
  const [error, setError] = useState("");

  const monthStart = startOfMonth(currentDate);
  const days = useMemo(
    () => eachDayOfInterval({ start: startOfWeek(monthStart, { weekStartsOn: 1 }), end: endOfWeek(endOfMonth(currentDate), { weekStartsOn: 1 }) }),
    [currentDate, monthStart],
  );
  const rangeStart = iso(days[0]);
  const rangeEnd = iso(days[days.length - 1]);

  const loadCalendar = useCallback(() => {
    setError("");
    invoke<CalendarEvent[]>("get_calendar_events", { startDate: rangeStart, endDate: rangeEnd }).then(setEvents).catch((e) => setError(String(e)));
    invoke<Holiday[]>("get_holidays", { startDate: rangeStart, endDate: rangeEnd }).then(setHolidays).catch(console.error);
  }, [rangeStart, rangeEnd]);

  useEffect(() => { loadCalendar(); }, [loadCalendar]);

  useEffect(() => {
    if (viewMode === "heatmap") invoke<AdvancedStats>("get_advanced_stats").then(setStats).catch((e) => setError(String(e)));
  }, [viewMode]);

  const eventsOn = useCallback((day: Date) => {
    const key = iso(day);
    return events.filter((e) => e.start_date <= key && e.end_date >= key);
  }, [events]);

  const holidayOn = (day: Date) => holidays.find((h) => h.date === iso(day));

  const dayCounts = useMemo(() => days.map((d) => byPerson(eventsOn(d)).length), [days, eventsOn]);
  const maxCount = Math.max(0, ...dayCounts.filter((_, i) => isSameMonth(days[i], currentDate)));

  const goto = (d: Date) => { setSelected(null); setCurrentDate(d); };
  const selectedEvents = selected ? eventsOn(selected) : [];
  const selectedHoliday = selected ? holidayOn(selected) : undefined;

  const legendTypes = useMemo(() => {
    const seen = new Map<string, string>();
    events.forEach((e) => { if (!seen.has(e.leave_type)) seen.set(e.leave_type, colorFor(e.leave_type).dot); });
    return [...seen.entries()];
  }, [events]);

  const statCard = (title: string, items: StatItem[] | undefined, bar: string, unit = "days") => (
    <div className="card p-6">
      <h3 className="text-h3 font-semibold text-ink-900 dark:text-dark-text mb-4">{title}</h3>
      {!items || items.length === 0 ? (
        <p className="text-ink-500 dark:text-dark-muted text-body">No approved leave recorded yet.</p>
      ) : (
        <div className="space-y-4">
          {items.map((p) => (
            <div key={p.label}>
              <div className="flex justify-between text-body-sm mb-1">
                <span className="font-medium text-ink-900 dark:text-dark-text">{p.label}</span>
                <span className="text-ink-500 dark:text-dark-muted tnum">{p.count} {unit}</span>
              </div>
              <div className="h-2 bg-ink-100 dark:bg-dark-bg rounded-full overflow-hidden">
                <div className={`h-full ${bar}`} style={{ width: `${(p.count / Math.max(1, ...items.map((x) => x.count))) * 100}%` }} />
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );

  return (
    <div className="space-y-4">
      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
        <PageHeader title="Calendar" subtitle="View scheduled leaves across the organisation." />

        <div className="flex flex-wrap items-center gap-3">
          <div className="flex bg-ink-100 dark:bg-dark-bg p-1 rounded-lg">
            {([["month", "Month", LayoutGrid], ["heatmap", "Heatmap", Flame]] as const).map(([id, label, Icon]) => (
              <button
                key={id}
                onClick={() => setViewMode(id)}
                className={`flex items-center gap-2 px-3 py-1.5 text-body-sm font-medium rounded-md transition-colors ${viewMode === id ? "bg-white dark:bg-dark-surface shadow-sm text-ink-900 dark:text-dark-text" : "text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text"}`}
              >
                <Icon className="w-4 h-4" /> {label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-2 bg-white dark:bg-dark-surface border border-ink-200 dark:border-dark-border rounded-lg p-1 shadow-sm">
            <Button variant="ghost" size="sm" onClick={() => goto(subMonths(currentDate, 1))} className="px-2 h-8" aria-label="Previous month"><ChevronLeft className="w-4 h-4" /></Button>
            <span className="text-body font-medium text-ink-900 dark:text-dark-text w-32 text-center">{format(currentDate, "MMMM yyyy")}</span>
            <Button variant="ghost" size="sm" onClick={() => goto(addMonths(currentDate, 1))} className="px-2 h-8" aria-label="Next month"><ChevronRight className="w-4 h-4" /></Button>
          </div>

          <Button variant="secondary" onClick={() => goto(new Date())}>Today</Button>
        </div>
      </div>

      {error && (
        <div className="bg-danger-50 text-danger-500 border border-danger-200 p-3 rounded-lg flex items-center gap-2 text-body-sm">
          <AlertCircle className="w-4 h-4 shrink-0" /> {error}
        </div>
      )}

      <div className="flex gap-4 items-start">
        <div className="flex-1 min-w-0 flex flex-col gap-4">
          <div className="card p-0 overflow-hidden">
            <div className="grid grid-cols-7 border-b border-ink-200 dark:border-dark-border bg-white dark:bg-dark-surface">
              {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((d, i) => (
                <div key={d} className={`px-4 py-3 text-label font-semibold text-center uppercase tracking-wider ${i >= 5 ? "text-ink-400" : "text-ink-700 dark:text-dark-muted"}`}>{d}</div>
              ))}
            </div>

            <div className="grid grid-cols-7 auto-rows-[minmax(7rem,auto)] bg-ink-100 dark:bg-dark-border gap-px">
              {days.map((day, idx) => {
                const dayEvents = eventsOn(day);
                const inMonth = isSameMonth(day, currentDate);
                const people = byPerson(dayEvents);
                const holiday = holidayOn(day);
                const isSel = selected !== null && iso(selected) === iso(day);
                const level = viewMode === "heatmap" && inMonth ? heatLevel(dayCounts[idx], maxCount) : 0;
                const base = !inMonth ? "bg-ink-50 text-ink-400" : isWeekend(day) ? "bg-ink-50/70 dark:bg-dark-bg/60" : "bg-white dark:bg-dark-surface";

                return (
                  <button
                    type="button"
                    key={iso(day)}
                    onClick={() => setSelected(day)}
                    className={`flex flex-col p-1.5 text-left min-w-0 transition-[filter,background-color] ${level > 0 ? `${HEAT[level]} hover:brightness-110` : `${base} hover:bg-ink-50 dark:hover:bg-dark-bg`} ${isSel ? (level > 0 ? "ring-4 ring-inset ring-current" : "ring-2 ring-inset ring-emerald-500") : ""}`}
                    aria-label={`${format(day, "EEEE d MMMM")}, ${people.length} on leave${holiday ? `, ${holiday.name}` : ""}`}
                  >
                    <div className="flex justify-between items-center mb-1 gap-1">
                      <span className={`w-6 h-6 shrink-0 flex items-center justify-center rounded-full text-body-sm font-semibold ${isToday(day) ? "bg-emerald-500 text-white" : level > 0 ? "" : inMonth ? "text-ink-900 dark:text-dark-text" : ""}`}>
                        {format(day, "d")}
                      </span>
                      {holiday && <span className={`text-[10px] leading-tight font-medium truncate ${level > 0 ? "" : "text-warning-500"}`} title={holiday.name}>{holiday.name}</span>}
                    </div>

                    {viewMode === "month" ? (
                      <div className="space-y-0.5">
                        {people.slice(0, SHOWN).map(([ev, records]) => (
                          <div key={ev.id} className={`flex gap-1 px-1.5 py-0.5 rounded text-[11px] font-medium border ${eventClass(ev)}`} title={`${ev.employee_name} · ${ev.leave_type} (${ev.status})${records > 1 ? ` · ${records} records overlap` : ""}`}>
                            <span className="flex-1 truncate">{ev.employee_name}</span>
                            {records > 1 && <span className="shrink-0 font-bold">×{records}</span>}
                          </div>
                        ))}
                        {people.length > SHOWN && <div className="text-[11px] font-bold text-ink-500 dark:text-dark-muted pl-1">+{people.length - SHOWN} more</div>}
                      </div>
                    ) : (
                      dayEvents.length > 0 && inMonth && (
                        <div className="flex-1 flex items-center justify-center">
                          <span className="text-h2 font-bold tnum">{people.length}</span>
                        </div>
                      )
                    )}
                  </button>
                );
              })}
            </div>
          </div>

          {viewMode === "month" ? (
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-body-sm text-ink-500 dark:text-dark-muted">
              {legendTypes.map(([name, dot]) => (
                <span key={name} className="flex items-center gap-1.5"><span className={`w-2.5 h-2.5 rounded-full ${dot}`} /> {name}</span>
              ))}
              <span className="flex items-center gap-1.5"><span className="w-2.5 h-2.5 rounded-sm border-2 border-dashed border-info-500" /> Pending approval</span>
              <span className="flex items-center gap-1.5"><span className="w-2.5 h-2.5 rounded-sm ring-2 ring-danger-500" /> Marked absent</span>
            </div>
          ) : (
            <>
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-body-sm text-ink-700 dark:text-dark-muted" aria-label="Colour key: people on leave per day">
                <span>People on leave:</span>
                <span className="flex items-center gap-1.5"><span className="w-7 h-5 rounded border border-ink-200 dark:border-dark-border" /> none</span>
                {heatRanges(maxCount).map((range, i) => (
                  <span key={range} className={`min-w-9 px-2 h-5 rounded flex items-center justify-center font-semibold tnum ${HEAT[i + 1]}`}>{range}</span>
                ))}
                <span className="text-ink-500 dark:text-dark-muted">{maxCount > 0 ? `Busiest day this month: ${maxCount}. ` : ""}Includes requests awaiting approval.</span>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                {statCard("Most leave taken, all time", stats?.top_people, "bg-emerald-500")}
                {statCard("Leave by location", stats?.top_cities, "bg-info-500")}
                {statCard("Last six months with leave", stats?.monthly_trends.map((m) => ({ ...m, label: format(parseISO(`${m.label}-01`), "MMMM yyyy") })), "bg-[#7C3AED]")}
              </div>
            </>
          )}
        </div>

        {selected && (
          <aside className="w-72 shrink-0 card p-0 overflow-hidden flex flex-col sticky top-0 max-h-[75vh]">
            <div className="p-4 border-b border-ink-200 dark:border-dark-border flex justify-between items-start bg-ink-50 dark:bg-dark-bg">
              <div>
                <h3 className="text-body font-semibold text-ink-900 dark:text-dark-text">{format(selected, "EEEE")}</h3>
                <p className="text-body-sm text-ink-500 dark:text-dark-muted">{format(selected, "d MMMM yyyy")}</p>
                {selectedHoliday && <p className="text-body-sm text-warning-500 font-medium mt-1">{selectedHoliday.name}</p>}
              </div>
              <button onClick={() => setSelected(null)} aria-label="Close" className="text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text"><X className="w-4 h-4" /></button>
            </div>
            <div className="overflow-y-auto divide-y divide-ink-100 dark:divide-dark-border">
              {selectedEvents.length === 0 ? (
                <p className="p-4 text-body-sm text-ink-500 dark:text-dark-muted">Nobody is on leave.</p>
              ) : selectedEvents.map((ev) => (
                <div key={ev.id} className="p-4">
                  <p className="text-body font-medium text-ink-900 dark:text-dark-text">{ev.employee_name}</p>
                  <p className="text-body-sm text-ink-500 dark:text-dark-muted flex items-center gap-1.5"><span className={`w-2 h-2 rounded-full ${colorFor(ev.leave_type).dot}`} /> {ev.leave_type} · {ev.status}</p>
                  <p className="text-body-sm text-ink-500 dark:text-dark-muted">{format(parseISO(ev.start_date), "d MMM")} – {format(parseISO(ev.end_date), "d MMM yyyy")}{ev.location_name ? ` · ${ev.location_name}` : ""}</p>
                </div>
              ))}
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
