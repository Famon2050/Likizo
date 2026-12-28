import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useNavigate } from "react-router-dom";
import { ChevronRight, Plus, Search } from "lucide-react";
import { Button } from "../components/ui/Button";
import { StatusPill } from "../components/ui/StatusPill";
import { PageHeader } from "../components/ui/PageHeader";
import { Empty, LoadError, Skeleton } from "../components/ui/States";
import { Face } from "../components/ui/Face";
import { formatDay } from "../lib/dates";
import { rowLink } from "../lib/rowLink";
import { statusTone } from "../lib/status";

interface Application { id: string; reference: string; employee_name: string; leave_type: string; start_date: string; end_date: string; days_deducted: number; status: string; current: boolean; }

const GROUPS = [
  { id: "all", label: "All", has: () => true },
  { id: "waiting", label: "Waiting for a decision", has: (s: string) => s === "Registered" },
  { id: "approved", label: "Approved", has: (s: string) => s === "Approved" },
  { id: "done", label: "Returned", has: (s: string) => s === "Returned" || s === "Returned (Late)" },
  { id: "absent", label: "Absent", has: (s: string) => s === "Absent" },
  { id: "closed", label: "Rejected or cancelled", has: (s: string) => s === "Rejected" || s === "Cancelled" },
];
const TH = "px-4 py-2.5 text-label font-medium text-ink-500 border-b border-ink-200";

export function Applications() {
  const navigate = useNavigate();
  const [apps, setApps] = useState<Application[] | null>(null);
  const [error, setError] = useState("");
  const [search, setSearch] = useState("");
  const [group, setGroup] = useState("all");
  const [everything, setEverything] = useState(false);

  const load = useCallback(() => {
    setError("");
    invoke<Application[]>("get_applications").then(setApps).catch((e) => setError(String(e)));
  }, []);
  useEffect(load, [load]);

  const q = search.trim().toLowerCase();
  const listed = (apps ?? []).filter((a) => everything || a.current);
  const finished = (apps ?? []).filter((a) => a.current && !["Registered", "Approved", "Absent"].includes(a.status)).length;
  const hidden = (apps ?? []).length - listed.length;
  const clear = () => invoke("clear_list", { list: "applications" }).then(() => { setEverything(false); load(); }).catch((e) => setError(String(e)));
  const found = listed.filter((a) => `${a.employee_name} ${a.reference} ${a.leave_type}`.toLowerCase().includes(q));
  const chosen = GROUPS.find((g) => g.id === group)!;
  const shown = found.filter((a) => chosen.has(a.status));

  return (
    <div className="space-y-4">
      <div className="flex justify-between items-center gap-4">
        <PageHeader title="Applications" subtitle="Open requests stay here. Finished ones drop off after 7 days." />
        <Button onClick={() => navigate("/applications/register")}><Plus className="w-4 h-4" /> New application</Button>
      </div>

      <div role="group" aria-label="Show" className="grid grid-cols-6 gap-2">
        {GROUPS.map((g) => (
          <button key={g.id} aria-pressed={group === g.id} onClick={() => setGroup(g.id)}
            className={`card !p-3 text-left ${group === g.id ? "!border-emerald-500 ring-1 ring-emerald-500" : ""}`}>
            <span className="block text-h1 font-bold tnum text-ink-900">{apps ? found.filter((a) => g.has(a.status)).length : "…"}</span>
            <span className="block text-micro text-ink-500">{g.label}</span>
          </button>
        ))}
      </div>

      <div className="flex items-center gap-3 flex-wrap">
      <div className="relative flex-1 min-w-[340px] max-w-md">
        <Search className="w-4 h-4 text-ink-500 absolute left-3 top-1/2 -translate-y-1/2" aria-hidden />
        <input className="input !pl-9" aria-label="Search applications" placeholder="Search by name, reference or leave type" value={search} onChange={(e) => setSearch(e.target.value)} />
      </div>
        <span className="ml-auto text-body-sm text-ink-500">{hidden > 0 && !everything ? `${hidden} older not shown` : ""}</span>
        <Button variant="secondary" size="sm" aria-pressed={everything} onClick={() => setEverything(!everything)}>{everything ? "Show recent only" : "View all applications"}</Button>
        {!everything && <Button variant="secondary" size="sm" disabled={finished === 0} onClick={clear}>Clear finished</Button>}
      </div>

      {error && <LoadError message={error} onRetry={load} />}
      {!apps ? (!error && <Skeleton label="Loading applications" blocks={["h-96"]} />) : (
        <div className="card p-0 overflow-hidden">
          {shown.length === 0 ? <Empty>{apps.length === 0 ? "No applications yet. Register the first one with New application." : hidden > 0 && !everything ? "Nothing recent matches. Try View all applications." : "Nothing matches."}</Empty> : (
            <table className="w-full text-left">
              <thead><tr>{["Employee", "Leave", "Dates", "Days", "Status"].map((h) => <th key={h} className={TH}>{h}</th>)}<th className={TH}><span className="sr-only">Open</span></th></tr></thead>
              <tbody>
                {shown.map((a) => (
                  <tr key={a.id} className="border-b border-ink-100 last:border-0 cursor-pointer hover:bg-ink-50" {...rowLink(() => navigate(`/applications/${a.id}`))}>
                    <td className="px-4 py-2.5">
                      <div className="flex items-center gap-3">
                        <Face name={a.employee_name} />
                        <div><p className="text-body font-medium text-ink-900">{a.employee_name}</p><p className="text-micro font-mono text-ink-500">{a.reference}</p></div>
                      </div>
                    </td>
                    <td className="px-4 py-2.5 text-body text-ink-900">{a.leave_type}</td>
                    <td className="px-4 py-2.5 text-body-sm text-ink-700">{formatDay(a.start_date)} to {formatDay(a.end_date)}</td>
                    <td className="px-4 py-2.5 text-body font-bold tnum text-ink-900">{a.days_deducted}</td>
                    <td className="px-4 py-2.5"><StatusPill status={statusTone(a.status)}>{a.status}</StatusPill></td>
                    <td className="px-4 py-2.5 text-ink-500"><ChevronRight className="w-4 h-4" aria-hidden /></td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}
    </div>
  );
}
