import { useCallback, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useNavigate } from "react-router-dom";
import { ArrowRight, CalendarDays, Clock, HardDrive, Users, UserMinus, FileText } from "lucide-react";
import { format, formatDistanceToNow, isValid, parseISO } from "date-fns";
import { useAuthStore } from "../lib/store";
import { Button } from "../components/ui/Button";
import { StatCard } from "../components/ui/StatCard";
import { TrendChart } from "../components/ui/TrendChart";
import { holidayIcon } from "../lib/holidayIcon";

interface PendingRequest { id: string; employee_name: string; leave_type: string; start_date: string; end_date: string; days_deducted: number; }
interface AuditEntry { id: string; action: string; details: string; created_at: string; }
interface Summary { pending_applications: number; currently_on_leave: number; pending_requests_list: PendingRequest[]; audit_logs: AuditEntry[]; }
interface Holiday { id: string; name: string; date: string; provisional: boolean; days_until: number; }
interface Month { month: string; leaveDays: number; requests: number; peopleOnLeave: number; absences: number; employees: number; }
interface Data { summary: Summary; stats: { total_employees: number; absences_this_month: number }; holidays: Holiday[]; months: Month[]; }

const day = (value: string) => { const d = parseISO(value); return isValid(d) ? format(d, "d MMM") : "no date"; };
const ago = (value: string) => { const d = parseISO(value); return isValid(d) ? formatDistanceToNow(d, { addSuffix: true }) : ""; };
const initials = (name: string) => name.split(" ").map((n) => n[0]).join("").slice(0, 2).toUpperCase();

/** "2 more than last month", "Same as last month". */
function compare(now: number, before: number) {
  const diff = now - before;
  return diff === 0 ? "Same as last month" : `${Math.abs(diff)} ${diff > 0 ? "more" : "fewer"} than last month`;
}

const dot = (action: string) =>
  /REJECT|CANCEL|DELETE/.test(action) ? "bg-danger-500" : /APPROVE|RETURN/.test(action) ? "bg-success-500" : /CREATE|IMPORT/.test(action) ? "bg-info-500" : "bg-warning-500";

function Panel({ title, icon, action, to, children, className = "" }: { title: string; icon?: ReactNode; action?: ReactNode; to?: string; children: ReactNode; className?: string }) {
  const navigate = useNavigate();
  return (
    <section aria-label={title} className={`card p-0 overflow-hidden flex flex-col ${className}`}>
      <header className="px-4 h-11 shrink-0 flex items-center justify-between gap-3 border-b border-ink-200">
        <h2 className="text-body-lg font-semibold text-ink-900 flex items-center gap-2">{icon}{title}</h2>
        {to && <Button variant="ghost" size="sm" onClick={() => navigate(to)} className="text-emerald-500 whitespace-nowrap shrink-0">View all <ArrowRight className="w-4 h-4 ml-1" /></Button>}
        {action}
      </header>
      {children}
    </section>
  );
}

const Empty = ({ children }: { children: ReactNode }) => <p className="flex-1 flex items-center justify-center p-6 text-center text-body text-ink-500">{children}</p>;

function Loading() {
  const block = "card animate-pulse";
  return (
    <div role="status" aria-label="Loading the dashboard" className="space-y-4">
      <div className="grid grid-cols-4 gap-4">{[0, 1, 2, 3].map((i) => <div key={i} className={`${block} h-24`} />)}</div>
      <div className="grid grid-cols-3 gap-4"><div className={`${block} h-48 col-span-2`} /><div className={`${block} h-48`} /></div>
      <div className="grid grid-cols-2 gap-4"><div className={`${block} h-44`} /><div className={`${block} h-44`} /></div>
    </div>
  );
}

export function Dashboard() {
  const user = useAuthStore((state) => state.user);
  const navigate = useNavigate();
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState("");
  const [backupAge, setBackupAge] = useState<number | null | undefined>(undefined); // days; null = never
  const [range, setRange] = useState(12);

  const load = useCallback(async () => {
    setError("");
    try {
      // silent catch-up of leave accrual first, so the figures include it (does nothing unless turned on)
      await invoke("run_accrual_auto").catch(console.error);
      const [summary, stats, holidays, months] = await Promise.all([
        invoke<Summary>("get_dashboard_summary"),
        invoke<Data["stats"]>("get_home_stats"),
        invoke<Holiday[]>("get_upcoming_holidays", { limit: 3 }),
        invoke<Month[]>("get_dashboard_trends"),
      ]);
      setData({ summary, stats, holidays, months });
    } catch (err) { setError(String(err)); }
  }, []);

  useEffect(() => {
    load();
    invoke<{ last_backup_at: string | null }>("get_backup_status")
      .then((b) => setBackupAge(b.last_backup_at ? Math.floor((Date.now() - new Date(b.last_backup_at).getTime()) / 86400000) : null))
      .catch(console.error);
  }, [load]);

  const firstName = user?.full_name?.split(" ")[0] ?? "";
  const months = data?.months ?? [];
  const none: Month = { month: "", leaveDays: 0, requests: 0, peopleOnLeave: 0, absences: 0, employees: 0 };
  const now = months[months.length - 1] ?? none;
  const before = months[months.length - 2] ?? none;
  const last6 = (pick: (m: Month) => number) => months.slice(-6).map(pick);
  const shown = months.slice(-range).map((m) => ({ label: format(parseISO(`${m.month}-01`), "MMM"), value: m.leaveDays }));

  return (
    <div className="space-y-3">
      <div>
        <h1 className="text-h1 font-bold tracking-tight text-ink-900">
          Welcome back{firstName && <>, <span className="text-emerald-500">{firstName}</span></>}
        </h1>
        <p className="text-body text-ink-500">Here is what needs your attention today.</p>
      </div>

      {error && (
        <div role="alert" className="bg-danger-50 text-danger-500 p-3 rounded-lg flex items-center gap-3 text-body-sm">
          <span className="flex-1">{error}</span><Button variant="secondary" size="sm" onClick={load}>Try again</Button>
        </div>
      )}

      {(data?.stats.total_employees ?? 0) > 0 && backupAge !== undefined && (backupAge === null || backupAge > 30) && (
        <div className="bg-warning-50 text-warning-500 p-3 rounded-lg flex items-center gap-3 text-body-sm">
          <HardDrive className="w-4 h-4 shrink-0" />
          <span className="flex-1">{backupAge === null ? "You have not made a backup yet." : `Your last backup was ${backupAge} days ago.`} A backup protects your HR data if this computer fails.</span>
          <button onClick={() => navigate("/settings?tab=backup")} className="font-semibold underline whitespace-nowrap">Back up now</button>
        </div>
      )}

      {!data ? (!error && <Loading />) : (
        <>
          <div className="grid grid-cols-4 gap-3">
            <StatCard icon={<Users className="w-5 h-5" />} tone="bg-emerald-50 text-emerald-500" label="Employees" value={data.stats.total_employees}
              note={compare(now.employees, before.employees)} trend={last6((m) => m.employees)} onClick={() => navigate("/employees")} />
            <StatCard icon={<Clock className="w-5 h-5" />} tone="bg-warning-50 text-warning-500" label="Pending requests" value={data.summary.pending_applications}
              note={`${now.requests} received this month`} trend={last6((m) => m.requests)} onClick={() => navigate("/applications")} />
            <StatCard icon={<UserMinus className="w-5 h-5" />} tone="bg-info-50 text-info-500" label="On leave today" value={data.summary.currently_on_leave}
              note={`${now.peopleOnLeave} ${now.peopleOnLeave === 1 ? "person" : "people"} this month`} trend={last6((m) => m.peopleOnLeave)} onClick={() => navigate("/absence")} />
            <StatCard icon={<FileText className="w-5 h-5" />} tone="bg-success-50 text-success-500" label="Absences this month" value={data.stats.absences_this_month}
              note={compare(now.absences, before.absences)} trend={last6((m) => m.absences)} onClick={() => navigate("/calendar")} />
          </div>

          <div className="grid grid-cols-3 gap-3">
            <Panel title="Leave days by month" className="col-span-2" action={
              <select aria-label="Period" value={range} onChange={(e) => setRange(Number(e.target.value))} className="input w-auto h-7 py-0 text-body-sm">
                <option value={12}>Last 12 months</option><option value={6}>Last 6 months</option>
              </select>}>
              {shown.every((p) => p.value === 0)
                ? <Empty>The chart fills in as leave is approved.</Empty>
                : <div className="px-3 py-2"><TrendChart name="Days of leave" data={shown} height={136} /></div>}
            </Panel>

            <Panel title="Next holidays" icon={<CalendarDays className="w-4 h-4 text-emerald-500" />} to="/holidays">
              {data.holidays.length === 0 ? <Empty>No holidays recorded. Open Holidays to add them.</Empty> : (
                <ul className="divide-y divide-ink-100">
                  {data.holidays.slice(0, 3).map((h) => {
                    const Icon = holidayIcon(h.name);
                    return (
                      <li key={h.id} className="px-4 py-1 flex items-center gap-3">
                        <Icon className="w-5 h-5 shrink-0 text-emerald-500" />
                        <div className="min-w-0 flex-1">
                          <p className="text-body-sm font-medium text-ink-900 truncate">{h.name}</p>
                          <p className="text-micro text-ink-500">{format(parseISO(h.date), "EEE d MMM")}{h.provisional ? ", provisional" : ""}</p>
                        </div>
                        <span className="text-micro text-ink-500 whitespace-nowrap">{h.days_until === 0 ? "Today" : h.days_until === 1 ? "Tomorrow" : `In ${h.days_until} days`}</span>
                      </li>
                    );
                  })}
                </ul>
              )}
            </Panel>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <Panel title="Waiting for your decision" to="/applications">
              {data.summary.pending_requests_list.length === 0 ? <Empty>Nothing is waiting. You are up to date.</Empty> : (
                <ul className="divide-y divide-ink-100">
                  {data.summary.pending_requests_list.slice(0, 3).map((r) => (
                    <li key={r.id} className="px-4 py-2 flex items-center gap-3">
                      <span aria-hidden className="w-9 h-9 shrink-0 rounded-full bg-emerald-50 text-emerald-500 flex items-center justify-center text-body-sm font-bold">{initials(r.employee_name)}</span>
                      <div className="min-w-0 flex-1">
                        <p className="text-body font-medium text-ink-900 truncate">{r.employee_name}</p>
                        <p className="text-body-sm text-ink-500">{r.leave_type}, {r.days_deducted} {r.days_deducted === 1 ? "day" : "days"}, {r.start_date === r.end_date ? day(r.start_date) : `${day(r.start_date)} to ${day(r.end_date)}`}</p>
                      </div>
                      <Button size="sm" onClick={() => navigate(`/applications/${r.id}`)} aria-label={`Review request from ${r.employee_name}`}>Review</Button>
                    </li>
                  ))}
                </ul>
              )}
            </Panel>

            <Panel title="Recent activity" to="/audit">
              {data.summary.audit_logs.length === 0 ? <Empty>No activity yet.</Empty> : (
                <ol className="px-4 py-1">
                  {data.summary.audit_logs.slice(0, 4).map((log, i) => (
                    <li key={log.id} className="relative flex gap-3 py-1.5">
                      {i < Math.min(data.summary.audit_logs.length, 4) - 1 && <span aria-hidden className="absolute left-[4px] top-5 -bottom-2 w-px bg-ink-200" />}
                      <span aria-hidden className={`mt-1.5 w-[9px] h-[9px] shrink-0 rounded-full ${dot(log.action)}`} />
                      <p className="min-w-0 flex-1 text-body-sm text-ink-900 truncate" title={log.details}>{log.details}</p>
                      <span className="text-micro text-ink-500 whitespace-nowrap">{ago(log.created_at)}</span>
                    </li>
                  ))}
                </ol>
              )}
            </Panel>
          </div>
        </>
      )}
    </div>
  );
}
