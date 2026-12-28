import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import { Search, SlidersHorizontal, UserRound, X } from "lucide-react";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";
import { Empty, LoadError, Skeleton } from "../components/ui/States";
import { AdjustBalanceModal } from "../components/employees/AdjustBalanceModal";
import { initials } from "../components/ui/Avatar";
import { formatDay } from "../lib/dates";

interface TypeBalance { leave_type_id: string; available: number; pending: number; used: number; }
interface Person { id: string; employee_id: string; full_name: string; department: string | null; location_name: string | null; balances: TypeBalance[]; }
interface LeaveType { id: string; name: string; entitlement: number; }
interface Board { types: LeaveType[]; people: Person[]; }
interface Entry { id: string; date: string; leave_type: string; amount: number; reason: string; }

/** Where a balance stands against the yearly entitlement, from worst to most piled up. */
const BANDS = [
  { id: "over", label: "Overdrawn", bar: "bg-danger-500", about: "below zero" },
  { id: "none", label: "Nothing left", bar: "bg-ink-400", about: "no days" },
  { id: "low", label: "Running low", bar: "bg-warning-500", about: "a quarter or less" },
  { id: "ok", label: "Comfortable", bar: "bg-success-500", about: "in between" },
  { id: "high", label: "Piling up", bar: "bg-brand-primary", about: "over three quarters" },
] as const;
type Band = (typeof BANDS)[number]["id"];

function bandOf(days: number, entitlement: number): Band {
  if (days < 0) return "over";
  if (days === 0) return "none";
  if (entitlement <= 0) return "ok";
  return days <= entitlement * 0.25 ? "low" : days > entitlement * 0.75 ? "high" : "ok";
}

const num = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1));
const days = (n: number) => `${num(n)} ${Math.abs(n) === 1 ? "day" : "days"}`;

/** Used, waiting and still free, against the entitlement or whatever the person has if that is more. */
function Meter({ b, entitlement }: { b: TypeBalance; entitlement: number }) {
  const free = Math.max(0, b.available - b.pending);
  const scale = Math.max(entitlement, b.used + Math.max(b.available, b.pending), 1);
  const part = (n: number) => ({ width: `${(Math.max(0, n) / scale) * 100}%` });
  return (
    <div className="flex h-2.5 w-full gap-px overflow-hidden rounded-full bg-ink-100" role="img"
      aria-label={`${days(b.used)} used this year, ${days(b.pending)} waiting for a decision, ${days(free)} free`}>
      <span className="bg-ink-400" style={part(b.used)} />
      <span className="bg-info-500" style={part(b.pending)} />
      <span className="bg-success-500" style={part(free)} />
    </div>
  );
}

export function Balances() {
  const [board, setBoard] = useState<Board | null>(null);
  const [typeId, setTypeId] = useState("");
  const [band, setBand] = useState<Band | null>(null);
  const [search, setSearch] = useState("");
  const [department, setDepartment] = useState("");
  const [sort, setSort] = useState<"name" | "most" | "least">("name");
  const [selected, setSelected] = useState("");
  const [ledger, setLedger] = useState<Entry[]>([]);
  const [adjusting, setAdjusting] = useState<Person | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    invoke<Board>("get_balance_board").then((b) => { setBoard(b); setTypeId((id) => id || b.types[0]?.id || ""); }).catch((e) => setError(String(e)));
  }, []);
  useEffect(load, [load]);
  useEffect(() => {
    setLedger([]);
    if (selected) invoke<Entry[]>("get_ledger", { employeeId: selected }).then(setLedger).catch((e) => setError(String(e)));
  }, [selected, board]);

  const index = board ? Math.max(0, board.types.findIndex((t) => t.id === typeId)) : 0;
  const type = board?.types[index];
  const people = useMemo(() => board?.people ?? [], [board]);
  const departments = useMemo(() => [...new Set(people.map((p) => p.department).filter(Boolean) as string[])].sort(), [people]);
  const inDepartment = people.filter((p) => !department || p.department === department);

  const rows = type ? inDepartment
    .map((p) => ({ p, b: p.balances[index], band: bandOf(p.balances[index].available, type.entitlement) }))
    .filter((r) => (!band || r.band === band) && `${r.p.full_name} ${r.p.employee_id}`.toLowerCase().includes(search.trim().toLowerCase()))
    .sort((a, b) => sort === "name" ? a.p.full_name.localeCompare(b.p.full_name) : sort === "most" ? b.b.available - a.b.available : a.b.available - b.b.available) : [];

  const owed = inDepartment.reduce((sum, p) => sum + Math.max(0, p.balances[index]?.available ?? 0), 0);
  const waiting = inDepartment.reduce((sum, p) => sum + (p.balances[index]?.pending ?? 0), 0);
  const counts = (id: Band) => type ? inDepartment.filter((p) => bandOf(p.balances[index].available, type.entitlement) === id).length : 0;
  const person = people.find((p) => p.id === selected);

  if (!board) return <div className="space-y-4"><PageHeader title="Leave balances" subtitle="Who has how many days." />{error ? <LoadError message={error} onRetry={load} /> : <Skeleton label="Loading balances" />}</div>;

  return (
    <div className="space-y-4">
      <PageHeader title="Leave balances" subtitle="Who has how many days, what is already spoken for, and who needs a nudge." />
      {error && <LoadError message={error} onRetry={load} />}
      {!type ? <div className="card"><Empty>Add a leave type under Settings, Leave policy, to see balances.</Empty></div> : (
        <>
          <div className="flex flex-wrap gap-2" role="group" aria-label="Leave type">
            {board.types.map((t) => (
              <button key={t.id} aria-pressed={t.id === type.id} onClick={() => { setTypeId(t.id); setBand(null); }}
                className={`rounded-full px-4 py-1.5 text-body font-medium border ${t.id === type.id ? "bg-emerald-500 border-emerald-500 text-white" : "card border-ink-200 text-ink-700 hover:bg-ink-50"}`}>
                {t.name}
              </button>
            ))}
          </div>

          <section className="card p-5 flex flex-wrap items-center gap-x-8 gap-y-4" aria-label={`${type.name} summary`}>
            <div>
              <p className="text-display font-bold tnum text-ink-900 leading-none">{num(owed)}</p>
              <p className="text-body-sm text-ink-500 mt-1">{type.name} days owed to staff{waiting > 0 ? `, ${num(waiting)} waiting for a decision` : ""}</p>
            </div>
            <div className="flex-1 min-w-[24rem] space-y-3">
              <div className="flex h-4 gap-0.5 overflow-hidden rounded-full bg-ink-100" aria-hidden>
                {BANDS.map((x) => counts(x.id) > 0 && <span key={x.id} className={x.bar} style={{ flexGrow: counts(x.id) }} />)}
              </div>
              <div className="flex flex-wrap gap-2" role="group" aria-label="Show only">
                {BANDS.map((x) => (
                  <button key={x.id} aria-pressed={band === x.id} title={x.about} onClick={() => setBand(band === x.id ? null : x.id)}
                    className={`flex items-center gap-2 rounded-lg border px-3 py-1 text-body-sm text-ink-700 ${band === x.id ? "border-emerald-500 bg-emerald-50 font-semibold" : "border-ink-200 hover:bg-ink-50"}`}>
                    <span className={`w-2.5 h-2.5 rounded-full ${x.bar}`} aria-hidden /> {x.label} <span className="tnum font-bold text-ink-900">{counts(x.id)}</span>
                  </button>
                ))}
              </div>
            </div>
          </section>

          <div className="flex flex-wrap gap-2">
            <label className="relative flex-1 min-w-60">
              <span className="sr-only">Search by name or ID</span>
              <Search className="w-4 h-4 text-ink-500 absolute left-3 top-1/2 -translate-y-1/2" aria-hidden />
              <input className="input w-full !pl-9" placeholder="Search by name or ID" value={search} onChange={(e) => setSearch(e.target.value)} />
            </label>
            <select className="input !w-auto" aria-label="Department" value={department} onChange={(e) => setDepartment(e.target.value)}>
              <option value="">All departments</option>
              {departments.map((d) => <option key={d}>{d}</option>)}
            </select>
            <select className="input !w-auto" aria-label="Order" value={sort} onChange={(e) => setSort(e.target.value as typeof sort)}>
              <option value="name">By name</option><option value="most">Most days first</option><option value="least">Fewest days first</option>
            </select>
          </div>

          <div className="flex gap-4 items-start">
            <div className="flex-1 min-w-0 space-y-2">
              <p className="flex flex-wrap gap-x-4 text-micro text-ink-500">
                <span className="flex items-center gap-1.5"><span className="w-2.5 h-2.5 rounded-sm bg-ink-400" />Used this year</span>
                <span className="flex items-center gap-1.5"><span className="w-2.5 h-2.5 rounded-sm bg-info-500" />Waiting for a decision</span>
                <span className="flex items-center gap-1.5"><span className="w-2.5 h-2.5 rounded-sm bg-success-500" />Still free</span>
              </p>
              {rows.length === 0 ? <div className="card"><Empty>{people.length === 0 ? "Add employees to see their balances." : "Nobody matches."}</Empty></div> : (
                <ul className="space-y-2">
                  {rows.map(({ p, b, band: at }) => (
                    <li key={p.id}>
                      <button onClick={() => setSelected(selected === p.id ? "" : p.id)} aria-expanded={selected === p.id}
                        className={`card w-full flex items-center gap-4 px-4 py-3 text-left hover:bg-ink-50 ${selected === p.id ? "ring-2 ring-emerald-500" : ""}`}>
                        <span className="w-10 h-10 shrink-0 rounded-full bg-emerald-50 text-emerald-500 flex items-center justify-center text-body font-bold" aria-hidden>{initials(p.full_name)}</span>
                        <span className="w-48 shrink-0 min-w-0">
                          <span className="block truncate text-body font-semibold text-ink-900">{p.full_name}</span>
                          <span className="block truncate text-body-sm text-ink-500">{[p.employee_id, p.department].filter(Boolean).join(", ")}</span>
                        </span>
                        <span className="flex-1 min-w-24"><Meter b={b} entitlement={type.entitlement} /></span>
                        <span className="w-28 shrink-0 text-right">
                          <span className={`block text-h2 font-bold tnum ${b.available < 0 ? "text-danger-500" : "text-ink-900"}`}>{num(b.available)}</span>
                          <span className="block text-micro text-ink-500">{BANDS.find((x) => x.id === at)?.label}</span>
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>

            {person && (
              <aside className="card w-80 shrink-0 sticky top-0 max-h-[75vh] overflow-y-auto p-4 space-y-4" aria-label={`${person.full_name} balances`}>
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <h2 className="text-h3 font-bold text-ink-900 break-words">{person.full_name}</h2>
                    <p className="text-body-sm text-ink-500">{[person.employee_id, person.location_name].filter(Boolean).join(", ")}</p>
                  </div>
                  <button onClick={() => setSelected("")} aria-label="Close" className="text-ink-500 hover:text-ink-900"><X className="w-4 h-4" /></button>
                </div>
                <ul className="space-y-3">
                  {board.types.map((t, i) => (
                    <li key={t.id}>
                      <p className="flex justify-between text-body-sm mb-1">
                        <span className="font-medium text-ink-900">{t.name}</span>
                        <span className="tnum text-ink-700">{days(person.balances[i].available)}{t.entitlement > 0 ? ` of ${num(t.entitlement)}` : ""}</span>
                      </p>
                      <Meter b={person.balances[i]} entitlement={t.entitlement} />
                    </li>
                  ))}
                </ul>
                <div className="flex gap-2">
                  <Button size="sm" onClick={() => setAdjusting(person)}><SlidersHorizontal className="w-3 h-3" /> Adjust</Button>
                  <Link to={`/employees/${person.id}`} className="inline-flex items-center gap-1.5 text-body-sm font-medium underline text-ink-700"><UserRound className="w-3 h-3" /> Open record</Link>
                </div>
                <div>
                  <h3 className="text-body font-semibold text-ink-900 mb-1">Recent changes</h3>
                  {ledger.length === 0 ? <p className="text-body-sm text-ink-500">None recorded.</p> : (
                    <ul className="divide-y divide-ink-200">
                      {ledger.slice(0, 8).map((e) => (
                        <li key={e.id} className="py-2 flex gap-3">
                          <span className="min-w-0 flex-1">
                            <span className="block text-body-sm text-ink-900">{e.reason}</span>
                            <span className="block text-micro text-ink-500">{e.leave_type}, {formatDay(e.date)}</span>
                          </span>
                          <span className={`text-body font-bold tnum ${e.amount < 0 ? "text-danger-500" : "text-success-500"}`}>{e.amount > 0 ? "+" : ""}{num(e.amount)}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              </aside>
            )}
          </div>
        </>
      )}

      {adjusting && (
        <AdjustBalanceModal
          employee={{ id: adjusting.id, employee_id: adjusting.employee_id, full_name: adjusting.full_name, location_name: adjusting.location_name }}
          onClose={() => setAdjusting(null)}
          onSuccess={() => { setAdjusting(null); load(); }}
        />
      )}
    </div>
  );
}
