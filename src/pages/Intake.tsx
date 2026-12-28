import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link, useNavigate } from "react-router-dom";
import { ArrowRight, FileText, Inbox, Mail, PenLine, RefreshCw, RotateCcw, Sheet } from "lucide-react";
import { formatDay } from "../lib/dates";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";
import { StatusPill } from "../components/ui/StatusPill";
import { Tabs } from "../components/ui/Tabs";
import { Empty, LoadError, Notice, Skeleton } from "../components/ui/States";
import { LogRequestModal } from "../components/intake/LogRequestModal";

interface IntakeItem {
  id: string; full_name: string; received_date: string; expected_days: number | null; reason: string | null;
  age_days: number; employee_pk: string | null; leave_type_id: string | null;
  start_date: string | null; end_date: string | null; note: string | null; source: string;
}
interface Past {
  id: string; full_name: string; source: string; received_date: string; status: string; closed_at: string;
  application_id: string | null; reference: string | null;
}

type Way = "manual" | "form" | "email";
const wayOf = (source: string): Way => (source === "Google Form" ? "form" : source === "Email" ? "email" : "manual");
const WAYS = {
  manual: { label: "By hand", about: "Paper, phone or in person", icon: PenLine },
  form: { label: "Google Form", about: "Answers sent through your form", icon: Sheet },
  email: { label: "Email", about: "Leave messages in your inbox", icon: Mail },
} as const;

export function Intake() {
  const navigate = useNavigate();
  const [items, setItems] = useState<IntakeItem[] | null>(null);
  const [past, setPast] = useState<Past[]>([]);
  const [only, setOnly] = useState<Way | null>(null);
  const [logging, setLogging] = useState(false);
  const [checking, setChecking] = useState(false);
  const [done, setDone] = useState("");
  const [error, setError] = useState("");

  const load = useCallback(() => {
    invoke<IntakeItem[]>("get_intake").then(setItems).catch((e) => { setItems([]); setError(String(e)); });
    invoke<Past[]>("get_intake_history").then(setPast).catch((e) => setError(String(e)));
  }, []);
  useEffect(load, [load]);

  const act = async (work: () => Promise<string>) => {
    setError(""); setDone("");
    try { setDone(await work()); load(); } catch (e) { setError(String(e)); }
  };

  const checkForm = async () => {
    setChecking(true);
    await act(async () => {
      const r = await invoke<{ added: number; flagged: number }>("check_form");
      return r.added === 0 ? "No new answers on the form." : `${r.added} new from the form${r.flagged ? `, ${r.flagged} to check` : ""}.`;
    });
    setChecking(false);
  };

  const register = (item: IntakeItem) => {
    const q = new URLSearchParams({ intake: item.id });
    if (item.employee_pk) q.set("employee", item.employee_pk);
    if (item.leave_type_id) q.set("type", item.leave_type_id);
    if (item.start_date && item.end_date) { q.set("start", item.start_date); q.set("end", item.end_date); }
    navigate(`/applications/register?${q}`);
  };

  const dismiss = (item: IntakeItem) => {
    if (!window.confirm(`Move ${item.full_name} to history without registering leave?`)) return;
    act(async () => { await invoke("dismiss_intake", { id: item.id }); return "Moved to history."; });
  };

  const clearAll = () => {
    if (!window.confirm("Move every waiting request to history? Nothing is deleted, and you can put each one back.")) return;
    act(async () => `${await invoke<number>("clear_intake")} moved to history.`);
  };

  const waiting = items ?? [];
  const shown = only ? waiting.filter((i) => wayOf(i.source) === only) : waiting;

  const desk = (
    <div className="space-y-3">
      {only && <p className="text-body-sm text-ink-500">Showing {WAYS[only].label.toLowerCase()} only. <button className="underline font-medium text-ink-700" onClick={() => setOnly(null)}>Show all</button></p>}
      {shown.length === 0 ? <div className="card"><Empty><Inbox className="w-8 h-8 mx-auto mb-2" />Nothing is waiting. New requests appear here.</Empty></div> : (
        <ul className="grid grid-cols-1 xl:grid-cols-2 gap-3">
          {shown.map((item) => {
            const way = WAYS[wayOf(item.source)];
            return (
              <li key={item.id} className="card p-4 space-y-2">
                <div className="flex items-start gap-3">
                  <span className="rounded-lg bg-emerald-50 text-emerald-500 p-2" title={way.label}><way.icon className="w-4 h-4" aria-hidden /></span>
                  <div className="min-w-0 flex-1">
                    <p className="text-body font-semibold text-ink-900 truncate">{item.full_name}</p>
                    <p className="text-body-sm text-ink-500">{way.label}, {formatDay(item.received_date)}</p>
                  </div>
                  <StatusPill status={item.age_days > 5 ? "danger" : item.age_days > 2 ? "warning" : "neutral"}>
                    {item.age_days === 0 ? "Today" : `Waiting ${item.age_days} ${item.age_days === 1 ? "day" : "days"}`}
                  </StatusPill>
                </div>
                <p className="text-body text-ink-700 line-clamp-2">{item.reason || "No reason given"}</p>
                <p className="text-body-sm text-ink-500">
                  {item.start_date && item.end_date ? `${formatDay(item.start_date)} to ${formatDay(item.end_date)}` : "Dates not given"}
                  {item.expected_days ? `, ${item.expected_days} ${item.expected_days === 1 ? "day" : "days"}` : ""}
                </p>
                {item.note && <p className="text-body-sm text-warning-500">{item.note}</p>}
                <div className="flex gap-2 pt-1">
                  <Button size="sm" onClick={() => register(item)}><FileText className="w-3 h-3" /> Register leave</Button>
                  <Button variant="ghost" size="sm" onClick={() => dismiss(item)}>Dismiss</Button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {waiting.length > 0 && <Button variant="ghost" size="sm" onClick={clearAll}>Clear the inbox</Button>}
    </div>
  );

  const history = (
    <div className="card p-0 overflow-x-auto">
      {past.length === 0 ? <Empty>Registered and dismissed requests are kept here.</Empty> : (
        <table className="w-full text-left">
          <thead><tr className="text-label text-ink-700 border-b border-ink-200">
            <th className="px-4 py-3 font-medium">Name</th><th className="px-4 py-3 font-medium">Came by</th>
            <th className="px-4 py-3 font-medium">Received</th><th className="px-4 py-3 font-medium">Outcome</th><th className="px-4 py-3"><span className="sr-only">Actions</span></th>
          </tr></thead>
          <tbody>
            {past.map((p) => (
              <tr key={p.id} className="border-b border-ink-100 last:border-0 text-body text-ink-700">
                <td className="px-4 py-2.5 font-medium text-ink-900">{p.full_name}</td>
                <td className="px-4 py-2.5">{WAYS[wayOf(p.source)].label}</td>
                <td className="px-4 py-2.5">{formatDay(p.received_date)}</td>
                <td className="px-4 py-2.5">
                  <StatusPill status={p.status === "Registered" ? "success" : "neutral"}>{p.status}</StatusPill>
                  {p.application_id && <Link className="ml-2 underline" to={`/applications/${p.application_id}`}>{p.reference}</Link>}
                </td>
                <td className="px-4 py-2.5 text-right">
                  {p.status === "Dismissed" && <Button variant="ghost" size="sm" onClick={() => act(async () => { await invoke("restore_intake", { id: p.id }); return "Put back in the inbox."; })}><RotateCcw className="w-3 h-3" /> Put back</Button>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );

  return (
    <div className="space-y-5">
      <PageHeader title="Intake" subtitle="Every leave request, however it arrives, waits here until it is registered." />
      <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
        {(Object.keys(WAYS) as Way[]).map((id) => {
          const way = WAYS[id];
          const count = waiting.filter((i) => wayOf(i.source) === id).length;
          return (
            <section key={id} className={`card p-4 space-y-3 ${only === id ? "ring-2 ring-emerald-500" : ""}`} aria-label={way.label}>
              <button className="w-full flex items-center gap-3 text-left" aria-pressed={only === id} onClick={() => setOnly(only === id ? null : id)}>
                <span className="rounded-xl bg-emerald-50 text-emerald-500 p-2.5"><way.icon className="w-5 h-5" aria-hidden /></span>
                <span className="flex-1 min-w-0">
                  <span className="block text-h3 font-bold text-ink-900">{way.label}</span>
                  <span className="block text-body-sm text-ink-500">{way.about}</span>
                </span>
                <span className="text-h1 font-bold tnum text-ink-900">{count}<span className="sr-only"> waiting</span></span>
              </button>
              {id === "manual" && <Button size="sm" onClick={() => setLogging(true)}><PenLine className="w-3 h-3" /> Log a request</Button>}
              {id === "form" && <Button variant="secondary" size="sm" onClick={checkForm} isLoading={checking}><RefreshCw className="w-3 h-3" /> Check the form</Button>}
              {id === "email" && <Button variant="secondary" size="sm" onClick={() => navigate("/messages/email?tab=inbox")}>Open leave mail <ArrowRight className="w-3 h-3" /></Button>}
            </section>
          );
        })}
      </div>

      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      {items === null ? <Skeleton label="Loading the inbox" blocks={["h-40"]} /> : (
        <Tabs tabs={[{ id: "waiting", label: `Waiting (${waiting.length})`, content: desk }, { id: "history", label: "History", content: history }]} />
      )}

      {logging && <LogRequestModal onClose={() => setLogging(false)} onLogged={() => { setLogging(false); setDone("Request logged."); load(); }} />}
    </div>
  );
}
