import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { addDays, addWeeks, differenceInCalendarDays, eachDayOfInterval, format, isWeekend, parseISO, startOfWeek } from "date-fns";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { Button } from "../ui/Button";
import { Empty, LoadError, Skeleton } from "../ui/States";
import { fmt, iso, type Event } from "./shared";

const WEEKS = 6;
const LOOKS: Record<string, { label: string; color: string }> = {
  Approved: { label: "Approved leave", color: "var(--color-emerald-500)" },
  Returned: { label: "Returned", color: "var(--color-ink-300)" },
  "Returned (Late)": { label: "Returned late", color: "var(--color-warning-500)" },
  Absent: { label: "Did not return", color: "var(--color-danger-500)" },
};

/** Six weeks of who is away, one line per person. */
export function Timeline() {
  const [from, setFrom] = useState(() => startOfWeek(addWeeks(new Date(), -1), { weekStartsOn: 1 }));
  const [events, setEvents] = useState<Event[] | null>(null);
  const [error, setError] = useState("");
  const to = addDays(from, WEEKS * 7 - 1);

  const load = useCallback(() => {
    invoke<Event[]>("get_calendar_events", { startDate: iso(from), endDate: iso(addDays(from, WEEKS * 7 - 1)) })
      .then((e) => { setEvents(e.filter((x) => x.status !== "Registered")); setError(""); })
      .catch((e) => setError(String(e)));
  }, [from]);
  useEffect(load, [load]);

  const days = eachDayOfInterval({ start: from, end: to });
  const people = new Map<string, { name: string; events: Event[] }>();
  [...(events ?? [])].sort((a, b) => a.start_date.localeCompare(b.start_date)).forEach((e) => {
    const p = people.get(e.employee_id) ?? { name: e.employee_name, events: [] };
    p.events.push(e);
    people.set(e.employee_id, p);
  });
  const pct = (n: number) => `${(n / days.length) * 100}%`;
  const todayAt = differenceInCalendarDays(new Date(), from);

  return (
    <section aria-label="Timeline" className="card p-4 space-y-3">
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <h2 className="text-h3 font-bold text-ink-900">{format(from, "d MMM")} to {format(to, "d MMM yyyy")}</h2>
        <ul className="flex gap-3 flex-wrap" aria-label="Legend">
          {Object.values(LOOKS).map((l) => <li key={l.label} className="flex items-center gap-1.5 text-micro text-ink-700"><span aria-hidden className="w-3 h-3 rounded-sm" style={{ background: l.color }} />{l.label}</li>)}
        </ul>
        <div className="flex gap-1">
          <Button variant="ghost" size="sm" aria-label="Earlier" onClick={() => setFrom(addWeeks(from, -WEEKS / 2))}><ChevronLeft className="w-4 h-4" /></Button>
          <Button variant="secondary" size="sm" onClick={() => setFrom(startOfWeek(addWeeks(new Date(), -1), { weekStartsOn: 1 }))}>This week</Button>
          <Button variant="ghost" size="sm" aria-label="Later" onClick={() => setFrom(addWeeks(from, WEEKS / 2))}><ChevronRight className="w-4 h-4" /></Button>
        </div>
      </div>
      {error && <LoadError message={error} onRetry={load} />}
      {!events ? (!error && <Skeleton label="Loading timeline" blocks={["h-48"]} />) : people.size === 0 ? <Empty>Nobody is away in these weeks.</Empty> : (
        <div className="overflow-auto max-h-[28rem]" tabIndex={0} role="region" aria-label="Who is away">
          <div className="grid grid-cols-[11rem_1fr] sticky top-0 z-10" style={{ background: "var(--glass-solid)" }}>
            <span className="text-micro text-ink-500 self-end pb-1">{people.size} {people.size === 1 ? "person" : "people"}</span>
            <div className="grid grid-cols-6">
              {days.filter((_, i) => i % 7 === 0).map((d) => <span key={iso(d)} className="text-micro text-ink-500 border-l border-ink-200 pl-1 pb-1">{format(d, "d MMM")}</span>)}
            </div>
          </div>
          {[...people.entries()].map(([id, p]) => (
            <div key={id} className="grid grid-cols-[11rem_1fr] items-center border-t border-ink-100">
              <Link to={`/employees/${id}`} className="text-body-sm font-medium text-ink-900 truncate pr-2 hover:underline">{p.name}</Link>
              <ul className="relative h-8">
                {days.map((d, i) => isWeekend(d) && <li key={i} aria-hidden className="absolute inset-y-0 bg-ink-100" style={{ left: pct(i), width: pct(1) }} />)}
                {todayAt >= 0 && todayAt < days.length && <li aria-hidden className="absolute inset-y-0 w-0.5 bg-danger-500" style={{ left: pct(todayAt + 0.5) }} />}
                {p.events.map((e) => {
                  const start = Math.max(0, differenceInCalendarDays(parseISO(e.start_date), from));
                  const end = Math.min(days.length - 1, differenceInCalendarDays(parseISO(e.end_date), from));
                  const look = LOOKS[e.status] ?? LOOKS.Approved;
                  const text = `${p.name}: ${e.leave_type}, ${fmt(e.start_date)} to ${fmt(e.end_date)}, ${look.label.toLowerCase()}`;
                  return end >= start && (
                    <li key={e.id} title={text} aria-label={text} className="absolute top-1.5 h-5 rounded" style={{ left: pct(start), width: pct(end - start + 1), background: look.color }} />
                  );
                })}
              </ul>
            </div>
          ))}
        </div>
      )}
      <p className="text-micro text-ink-500">Shaded columns are weekends. The red line is today.</p>
    </section>
  );
}
