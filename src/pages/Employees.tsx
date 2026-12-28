import { useCallback, useEffect, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { addDays, format } from "date-fns";
import { LayoutGrid, List, Plus, Scale, Search, Upload } from "lucide-react";
import { Button } from "../components/ui/Button";
import { StatusPill } from "../components/ui/StatusPill";
import { AddEmployeeModal } from "../components/employees/AddEmployeeModal";
import { AdjustBalanceModal } from "../components/employees/AdjustBalanceModal";
import { PageHeader } from "../components/ui/PageHeader";
import { Tabs } from "../components/ui/Tabs";
import { Empty, LoadError, Skeleton } from "../components/ui/States";
import { Face, fmtDate, type Person } from "../components/employees/shared";
import { rowLink } from "../lib/rowLink";

const MISSING: [keyof Person, string][] = [["email", "an email address"], ["phone", "a phone number"], ["photo", "a photo"]];

function Overview({ people, show }: { people: Person[]; show: (filter: Record<string, string>) => void }) {
  const away = people.filter((p) => p.on_leave_until);
  const horizon = format(addDays(new Date(), 14), "yyyy-MM-dd");
  const leaving = people.filter((p) => p.next_leave_from && p.next_leave_from <= horizon).sort((a, b) => a.next_leave_from!.localeCompare(b.next_leave_from!));
  const departments = [...new Set(people.map((p) => p.department ?? ""))]
    .map((name) => ({ name, total: people.filter((p) => (p.department ?? "") === name).length, away: away.filter((p) => (p.department ?? "") === name).length }))
    .sort((a, b) => b.total - a.total);
  const biggest = Math.max(1, ...departments.map((d) => d.total));
  const row = (p: Person, note: string) => (
    <li key={p.id}>
      <Link to={`/employees/${p.id}`} className="flex items-center gap-3 rounded-lg p-2 hover:bg-ink-100">
        <Face person={p} away={!!p.on_leave_until} />
        <span className="min-w-0 flex-1"><span className="block truncate text-body font-medium text-ink-900">{p.full_name}</span><span className="block truncate text-body-sm text-ink-500">{p.department || "No department"}</span></span>
        <span className="text-body-sm text-ink-700 whitespace-nowrap">{note}</span>
      </Link>
    </li>
  );

  return (
    <div className="space-y-4">
      {/* everyone at a glance: a ring marks who is away */}
      <section className="card p-5" aria-labelledby="today-heading">
        <h2 id="today-heading" className="text-h2 font-bold text-ink-900">
          <span className="tnum">{people.length - away.length}</span> of <span className="tnum">{people.length}</span> at work today
        </h2>
        <div className="mt-2 h-3 rounded-full overflow-hidden bg-sand-500" role="img" aria-label={`${away.length} on leave`}>
          <div className="h-full bg-brand-primary" style={{ width: `${people.length ? ((people.length - away.length) / people.length) * 100 : 0}%` }} />
        </div>
        <ul className="mt-4 flex flex-wrap gap-2">
          {[...away, ...people.filter((p) => !p.on_leave_until)].slice(0, 28).map((p) => (
            <li key={p.id}><Link to={`/employees/${p.id}`} title={`${p.full_name}${p.on_leave_until ? ", on leave" : ""}`} aria-label={`${p.full_name}${p.on_leave_until ? ", on leave" : ""}`}><Face person={p} away={!!p.on_leave_until} /></Link></li>
          ))}
          {people.length > 28 && <li><button className="h-11 px-3 text-body-sm font-medium underline" onClick={() => show({})}>{people.length - 28} more</button></li>}
        </ul>
      </section>

      <div className="grid grid-cols-2 gap-4 items-start">
        <section className="card p-4" aria-labelledby="away-heading">
          <h3 id="away-heading" className="text-h3 font-bold text-ink-900 px-2">On leave now</h3>
          {away.length === 0 ? <Empty>Nobody is on leave today.</Empty> : <ul>{away.map((p) => row(p, `until ${fmtDate(p.on_leave_until, "d MMM")}`))}</ul>}
        </section>
        <section className="card p-4" aria-labelledby="soon-heading">
          <h3 id="soon-heading" className="text-h3 font-bold text-ink-900 px-2">Leaving in the next 14 days</h3>
          {leaving.length === 0 ? <Empty>No leave starts in the next 14 days.</Empty> : <ul>{leaving.map((p) => row(p, `from ${fmtDate(p.next_leave_from, "d MMM")}`))}</ul>}
        </section>
        <section className="card p-5 space-y-2" aria-labelledby="dept-heading">
          <h3 id="dept-heading" className="text-h3 font-bold text-ink-900">Departments</h3>
          {departments.map((d) => (
            <button key={d.name} className="block w-full text-left group" onClick={() => show({ department: d.name || "-" })}>
              <span className="flex justify-between text-body text-ink-900"><span className="group-hover:underline">{d.name || "No department"}</span><span className="text-body-sm text-ink-500">{d.total} {d.total === 1 ? "person" : "people"}{d.away ? `, ${d.away} away` : ""}</span></span>
              <span className="flex h-2 rounded-full bg-ink-200 overflow-hidden" aria-hidden>
                <span className="bg-brand-primary" style={{ width: `${((d.total - d.away) / biggest) * 100}%` }} /><span className="bg-sand-500" style={{ width: `${(d.away / biggest) * 100}%` }} />
              </span>
            </button>
          ))}
        </section>
        <section className="card p-5 space-y-2" aria-labelledby="gaps-heading">
          <h3 id="gaps-heading" className="text-h3 font-bold text-ink-900">Records to complete</h3>
          {MISSING.map(([key, what]) => {
            const n = people.filter((p) => !p[key]).length;
            return (
              <button key={key} disabled={!n} onClick={() => show({ missing: key })} className="w-full flex justify-between gap-3 rounded-lg border border-ink-200 px-3 py-2 text-body text-ink-900 enabled:hover:border-emerald-500 text-left">
                <span>Without {what}</span><strong className="tnum">{n}</strong>
              </button>
            );
          })}
        </section>
      </div>
    </div>
  );
}

function Directory({ people, onAdjust }: { people: Person[]; onAdjust: (p: Person) => void }) {
  const navigate = useNavigate();
  const [params, setParams] = useSearchParams();
  const [view, setView] = useState<"cards" | "table">("cards");
  const q = params.get("q") ?? "";
  const department = params.get("department") ?? "";
  const missing = params.get("missing") as keyof Person | null;
  const away = params.get("away") === "1";
  const set = (key: string, value: string) => setParams((p) => { const next = new URLSearchParams(p); next.set("tab", "people"); if (value) next.set(key, value); else next.delete(key); return next; }, { replace: true });

  const needle = q.toLowerCase();
  const shown = people.filter((p) =>
    (p.full_name.toLowerCase().includes(needle) || p.employee_id.toLowerCase().includes(needle))
    && (!department || (p.department || "-") === department)
    && (!away || p.on_leave_until)
    && (!missing || !p[missing]));
  const departments = [...new Set(people.map((p) => p.department || "-"))].sort();

  return (
    <div className="space-y-3">
      <div className="card p-3 flex flex-wrap items-center gap-3">
        <div className="relative w-72">
          <Search className="w-4 h-4 text-ink-500 absolute left-3 top-1/2 -translate-y-1/2" />
          <input type="search" aria-label="Search by name or ID" placeholder="Search by name or ID" value={q} onChange={(e) => set("q", e.target.value)} className="input pl-9 text-body" />
        </div>
        <select aria-label="Department" className="input w-48 text-body" value={department} onChange={(e) => set("department", e.target.value)}>
          <option value="">All departments</option>
          {departments.map((d) => <option key={d} value={d}>{d === "-" ? "No department" : d}</option>)}
        </select>
        <label className="flex items-center gap-2 text-body text-ink-900"><input type="checkbox" checked={away} onChange={(e) => set("away", e.target.checked ? "1" : "")} /> On leave now</label>
        {missing && <button className="pill pill-warning" onClick={() => set("missing", "")}>Without {MISSING.find(([k]) => k === missing)?.[1]} ✕</button>}
        <span className="ml-auto text-body-sm text-ink-500">{shown.length} shown</span>
        <div className="flex gap-1" role="group" aria-label="Layout">
          <Button size="sm" variant={view === "cards" ? "primary" : "ghost"} aria-label="Cards" aria-pressed={view === "cards"} onClick={() => setView("cards")}><LayoutGrid className="w-4 h-4" /></Button>
          <Button size="sm" variant={view === "table" ? "primary" : "ghost"} aria-label="Table" aria-pressed={view === "table"} onClick={() => setView("table")}><List className="w-4 h-4" /></Button>
        </div>
      </div>

      {shown.length === 0 ? <div className="card"><Empty>Nobody matches. Clear the search or filters.</Empty></div> : view === "cards" ? (
        <ul className="grid grid-cols-3 gap-3">
          {shown.map((p) => (
            <li key={p.id} className="card p-0 overflow-hidden flex flex-col">
              <Link to={`/employees/${p.id}`} className="flex items-center gap-3 p-4 hover:bg-ink-100 flex-1">
                <Face person={p} size="w-14 h-14" away={!!p.on_leave_until} />
                <span className="min-w-0"><span className="block truncate text-body-lg font-semibold text-ink-900">{p.full_name}</span><span className="block truncate text-body-sm text-ink-500">{p.designation || "No designation"}</span><span className="block truncate text-body-sm text-ink-500">{p.employee_id} · {p.department || "No department"}</span></span>
              </Link>
              <div className="border-t border-ink-200 px-4 py-2 flex items-center justify-between gap-2">
                <span className={`text-body font-bold tnum ${p.current_balance < 0 ? "text-danger-500" : "text-ink-900"}`}>{p.current_balance} <span className="text-body-sm font-normal text-ink-500">days</span></span>
                {p.on_leave_until ? <StatusPill status="warning">Back after {fmtDate(p.on_leave_until, "d MMM")}</StatusPill> : <StatusPill status={p.status === "Active" ? "success" : "neutral"}>{p.status === "Active" ? "At work" : p.status}</StatusPill>}
                <Button variant="ghost" size="sm" aria-label={`Adjust balance of ${p.full_name}`} onClick={() => onAdjust(p)}><Scale className="w-4 h-4" /></Button>
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <div className="card p-0 overflow-hidden">
          <table className="w-full text-left">
            <thead><tr>{["ID", "Name", "Department", "City", "Balance", "Today", ""].map((h, i) => <th key={i} className="px-4 py-3 text-label font-medium text-ink-700 border-b border-ink-200">{h}</th>)}</tr></thead>
            <tbody>
              {shown.map((p) => (
                <tr key={p.id} className="border-b border-ink-200 last:border-0 cursor-pointer hover:bg-ink-100" {...rowLink(() => navigate(`/employees/${p.id}`))}>
                  <td className="px-4 py-2 text-body-sm font-mono text-ink-700">{p.employee_id}</td>
                  <td className="px-4 py-2 text-body font-medium text-ink-900">{p.full_name}</td>
                  <td className="px-4 py-2 text-body-sm text-ink-700">{p.department || "–"}</td>
                  <td className="px-4 py-2 text-body-sm text-ink-700">{p.location_name || "–"}</td>
                  <td className={`px-4 py-2 text-body tnum ${p.current_balance < 0 ? "text-danger-500" : "text-ink-900"}`}>{p.current_balance}</td>
                  <td className="px-4 py-2 text-body-sm text-ink-700">{p.on_leave_until ? "On leave" : p.status === "Active" ? "At work" : p.status}</td>
                  <td className="px-4 py-2 text-right"><Button variant="ghost" size="sm" onClick={(e) => { e.stopPropagation(); onAdjust(p); }}><Scale className="w-4 h-4" /> Adjust</Button></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

export function Employees() {
  const [params, setParams] = useSearchParams();
  // the top bar search arrives as ?q=, which means the directory
  const tab = params.get("tab") ?? (params.get("q") ? "people" : "overview");
  const [people, setPeople] = useState<Person[] | null>(null);
  const [error, setError] = useState("");
  const [adding, setAdding] = useState(false);
  const [adjusting, setAdjusting] = useState<Person | null>(null);

  const load = useCallback(() => {
    setError("");
    invoke<Person[]>("get_employees").then(setPeople).catch((e) => setError(String(e)));
  }, []);
  useEffect(load, [load]);

  return (
    <div className="space-y-4">
      <div className="flex justify-between items-center gap-3">
        <PageHeader title="Employees" subtitle="Who is in, who is away, and everyone’s record." />
        <div className="flex gap-2">
          <Link to="/import" className="btn btn-secondary"><Upload className="w-4 h-4" /> Import</Link>
          <Button onClick={() => setAdding(true)}><Plus className="w-4 h-4" /> New employee</Button>
        </div>
      </div>
      {error && <LoadError message={error} onRetry={load} />}
      {!people && !error && <Skeleton label="Loading employees" />}
      {people && (people.length === 0 ? (
        <div className="card"><Empty>No employees yet. Add one, or import your list.</Empty></div>
      ) : (
        <Tabs value={tab} onChange={(id) => setParams({ tab: id }, { replace: true })} tabs={[
          { id: "overview", label: "Overview", content: <Overview people={people} show={(f) => setParams({ tab: "people", ...f })} /> },
          { id: "people", label: `People (${people.length})`, content: <Directory people={people} onAdjust={setAdjusting} /> },
        ]} />
      ))}
      {adding && <AddEmployeeModal onClose={() => setAdding(false)} onSuccess={() => { setAdding(false); load(); }} />}
      {adjusting && <AdjustBalanceModal employee={adjusting} onClose={() => setAdjusting(null)} onSuccess={() => { setAdjusting(null); load(); }} />}
    </div>
  );
}
