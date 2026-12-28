import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useParams, useNavigate, useSearchParams, Link } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { eachDayOfInterval, format, parseISO } from "date-fns";
import { ArrowLeft, ChevronLeft, ChevronRight, FileText, Languages, Mail, Pencil, Phone } from "lucide-react";
import { Button } from "../components/ui/Button";
import { StatusPill, type PillStatus } from "../components/ui/StatusPill";
import { Documents } from "../components/employees/Documents";
import { AdjustBalanceModal } from "../components/employees/AdjustBalanceModal";
import { rowLink } from "../lib/rowLink";
import { PhotoButton } from "../components/ui/Avatar";
import { Empty, LoadError, Notice, Skeleton } from "../components/ui/States";
import { Tabs } from "../components/ui/Tabs";
import { Compose } from "../components/messages/Compose";
import { newDraft, shortDate, statusLabel, type Draft, type MessageSetup, type Suite } from "../lib/messaging";
import { fmtDate } from "../components/employees/shared";
import { ProfileReport } from "../components/share/ProfileReport";
import { LanguagePreference } from "../components/employees/LanguagePreference";

interface LeaveBalance { leave_type_id: string; leave_type_name: string; balance: number; }
interface Application { id: string; reference: string; leave_type: string; start_date: string; end_date: string; days_deducted: number; status: string; }
interface LedgerEntry { id: string; date: string; leave_type: string; amount: number; reason: string; }
interface Activity { id: string; action: string; details: string; created_at: string; }
interface Profile {
  id: string; employee_id: string; full_name: string; gender: string | null; terms_of_employment: string | null;
  location_name: string | null; department: string | null; designation: string | null; joining_date: string | null; status: string;
  email: string | null; phone: string | null; photo: string | null; language: string;
  extra: string | null;
  balances: LeaveBalance[]; history: Application[]; ledger: LedgerEntry[];
}

const statusTone = (status: string): PillStatus => {
  switch (status) {
    case "Approved": return "success";
    case "Returned": return "primary";
    case "Returned (Late)": return "warning";
    case "Absent": return "solid-danger";
    case "Rejected": return "danger";
    case "Registered": return "info";
    default: return "neutral";
  }
};

/** One contact detail that can be changed where it is shown. */
function Contact({ icon, label, type, value, save }: { icon: ReactNode; label: string; type: string; value: string | null; save: (v: string) => Promise<unknown> }) {
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true); setError("");
    try { await save(draft ?? ""); setDraft(null); } catch (err) { setError(String(err)); }
    setSaving(false);
  };
  return (
    <div className="flex items-start gap-3">
      <span className="mt-0.5 text-emerald-500">{icon}</span>
      <div className="min-w-0 flex-1">
        <p className="text-micro text-ink-500">{label}</p>
        {draft === null ? (
          <button onClick={() => { setError(""); setDraft(value ?? ""); }} aria-label={value ? `${value}, edit ${label.toLowerCase()}` : `Add ${label.toLowerCase()}`} className="flex items-center gap-2 text-body text-ink-900 text-left break-all hover:underline">
            {value || <span className="text-ink-500">Add {label.toLowerCase()}</span>} <Pencil className="w-3 h-3 shrink-0 text-ink-500" />
          </button>
        ) : (
          <form onSubmit={submit} onKeyDown={(e) => e.key === "Escape" && setDraft(null)} className="space-y-2">
            <input autoFocus type={type} aria-label={label} className="input h-8 text-body-sm" value={draft} onChange={(e) => setDraft(e.target.value)} />
            <div className="flex gap-2"><Button size="sm" type="submit" isLoading={saving}>Save</Button><Button size="sm" variant="ghost" type="button" onClick={() => setDraft(null)}>Cancel</Button></div>
          </form>
        )}
        {error && <p className="text-body-sm text-danger-500">{error}</p>}
      </div>
    </div>
  );
}

interface Sent { channel: Suite; text: string; status: string; at: string; }

const TAKEN = ["Approved", "Returned", "Returned (Late)", "Absent"];
const PLANNED = "Registered";

/** A year of leave, a row per month: filled days were taken or approved, outlined days still await a decision. */
function YearRibbon({ history }: { history: Application[] }) {
  const [year, setYear] = useState(new Date().getFullYear());
  const days = new Map<string, { planned: boolean; label: string }>();
  for (const a of history) {
    const planned = a.status === PLANNED;
    if ((!planned && !TAKEN.includes(a.status)) || !a.start_date || !a.end_date || a.end_date < a.start_date) continue;
    for (const d of eachDayOfInterval({ start: parseISO(a.start_date), end: parseISO(a.end_date) })) days.set(format(d, "yyyy-MM-dd"), { planned, label: `${a.leave_type}, ${a.status}` });
  }
  const count = [...days.keys()].filter((k) => k.startsWith(`${year}-`)).length;
  return (
    <section className="card p-5" aria-labelledby="ribbon-heading">
      <div className="flex items-center justify-between gap-3">
        <h2 id="ribbon-heading" className="text-h3 font-bold text-ink-900">Leave in {year}</h2>
        <div className="flex items-center gap-1">
          <span className="text-body-sm text-ink-500 mr-2">{count} calendar {count === 1 ? "day" : "days"} away</span>
          <Button variant="ghost" size="sm" aria-label="Previous year" onClick={() => setYear(year - 1)}><ChevronLeft className="w-4 h-4" /></Button>
          <Button variant="ghost" size="sm" aria-label="Next year" onClick={() => setYear(year + 1)}><ChevronRight className="w-4 h-4" /></Button>
        </div>
      </div>
      <div className="mt-3 space-y-1" role="img" aria-label={`${count} days of leave in ${year}; the same leave is listed under Leave history`}>
        {Array.from({ length: 12 }, (_, m) => (
          <div key={m} className="flex items-center gap-2">
            <span className="w-8 text-micro text-ink-500">{format(new Date(year, m, 1), "MMM")}</span>
            <div className="flex-1 grid gap-0.5" style={{ gridTemplateColumns: "repeat(31, minmax(0, 1fr))" }}>
              {Array.from({ length: new Date(year, m + 1, 0).getDate() }, (_, d) => {
                const date = new Date(year, m, d + 1);
                const hit = days.get(format(date, "yyyy-MM-dd"));
                const weekend = date.getDay() === 0 || date.getDay() === 6;
                return <span key={d} title={hit ? `${d + 1} ${format(date, "MMM")}: ${hit.label}` : undefined}
                  className={`h-3.5 rounded-sm ${hit ? (hit.planned ? "border-2 border-brand-primary" : "bg-brand-primary") : weekend ? "bg-ink-300/40" : "bg-ink-200"}`} />;
              })}
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}

/** Email or text this one person, with what has been sent to them before. */
function PersonMessages({ person }: { person: { id: string; full_name: string; email: string | null; phone: string | null } }) {
  const [suite, setSuite] = useState<Suite>("email");
  const [draft, setDraft] = useState<Draft>(() => ({ ...newDraft("email"), audience: { kind: "people", department: "", employeeIds: [person.id] } }));
  const [setup, setSetup] = useState<MessageSetup | null>(null);
  const [signatures, setSignatures] = useState<Record<string, string>>({});
  const [sent, setSent] = useState<Sent[]>([]);
  const [done, setDone] = useState("");
  const [error, setError] = useState("");

  const load = useCallback(() => {
    invoke<Sent[]>("get_employee_messages", { id: person.id }).then(setSent).catch((e) => setError(String(e)));
  }, [person.id]);
  useEffect(() => {
    load();
    invoke<MessageSetup>("get_message_setup").then(setSetup).catch((e) => setError(String(e)));
    invoke<{ key: string; value: string }[]>("get_settings").then((rows) => setSignatures(Object.fromEntries(rows.map((r) => [r.key, r.value])))).catch((e) => setError(String(e)));
  }, [load]);

  const change = (next: Suite) => { setSuite(next); setDone(""); setDraft({ ...newDraft(next), audience: draft.audience }); };
  const address = suite === "email" ? person.email : person.phone;

  return (
    <div className="grid grid-cols-[1fr_20rem] gap-4 items-start">
      <div className="space-y-3">
        <div className="flex gap-2" role="group" aria-label="Send by">
          <Button variant={suite === "email" ? "primary" : "secondary"} aria-pressed={suite === "email"} onClick={() => change("email")}><Mail className="w-4 h-4" /> Email</Button>
          <Button variant={suite === "sms" ? "primary" : "secondary"} aria-pressed={suite === "sms"} onClick={() => change("sms")}><Phone className="w-4 h-4" /> SMS</Button>
          <Link className="ml-auto self-center text-body-sm font-medium underline" to={`/messages/${suite}`}>Open the {suite === "email" ? "Email" : "SMS"} suite</Link>
        </div>
        {error && <LoadError message={error} />}
        {done && <Notice kind="ok">{done}</Notice>}
        {!address ? <div className="card"><Empty>{person.full_name} has no {suite === "email" ? "email address" : "phone number"} yet. Add it under Overview.</Empty></div>
          : setup && <Compose key={suite} toName={`${person.full_name} (${address})`} draft={draft} setDraft={setDraft} setup={setup} signature={signatures[`${suite}_signature`] ?? ""}
              onQueued={(text) => { setDone(text); setDraft({ ...newDraft(suite), audience: draft.audience }); load(); }} />}
      </div>
      <section className="card p-4" aria-labelledby="sent-heading">
        <h2 id="sent-heading" className="text-h3 font-bold text-ink-900 mb-2">Email and text history</h2>
        {sent.length === 0 ? <Empty>Nothing yet.</Empty> : (
          <ul className="divide-y divide-ink-200 max-h-96 overflow-y-auto">
            {sent.map((m, i) => (
              <li key={i} className="py-2">
                <p className="text-body-sm text-ink-900 line-clamp-2">{m.text || "(no subject)"}</p>
                <p className="text-micro text-ink-500">{m.status === "received" ? "Received from them" : `${m.channel === "email" ? "Email" : "SMS"} to them`} · {shortDate(m.at)}{m.status === "received" ? "" : ` · ${statusLabel(m.status)[0]}`}</p>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

const TH = "px-4 py-2 text-label font-medium text-ink-500 border-b border-ink-200";
const TD = "px-4 py-2.5 text-body-sm";

export function EmployeeProfile() {
  const { id } = useParams();
  const navigate = useNavigate();
  const [profile, setProfile] = useState<Profile | null>(null);
  const [activity, setActivity] = useState<Activity[]>([]);
  const [error, setError] = useState("");
  const [photoError, setPhotoError] = useState("");
  const [params, setParams] = useSearchParams();
  const tab = params.get("tab") ?? "overview";
  const setTab = (next: string) => setParams({ tab: next }, { replace: true });
  const [entitlements, setEntitlements] = useState<Record<string, number>>({});
  const [adjusting, setAdjusting] = useState(false);
  const [reporting, setReporting] = useState(false);

  const load = useCallback(async () => {
    try {
      const [p, a] = await Promise.all([invoke<Profile>("get_employee_profile", { id }), invoke<Activity[]>("get_employee_activity", { id })]);
      setProfile(p); setActivity(a); setError("");
    } catch (e) { setError(String(e)); }
  }, [id]);

  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    // only used to draw how much is left; the page works without it
    invoke<{ id: string; entitlement: number | null }[]>("get_leave_type_rows")
      .then((rows) => setEntitlements(Object.fromEntries(rows.map((r) => [r.id, r.entitlement ?? 0])))).catch(() => {});
  }, []);

  const back = <Button variant="ghost" size="sm" onClick={() => navigate("/employees")}><ArrowLeft className="w-4 h-4 mr-2" /> Employees</Button>;
  if (error) return <div className="space-y-3">{back}<LoadError message={error} onRetry={load} /></div>;
  if (!profile) return <Skeleton label="Loading profile" blocks={["h-32", "h-80"]} />;

  const savePhoto = async (photo: string) => {
    setPhotoError("");
    try { await invoke("set_employee_photo", { id: profile.id, photo }); await load(); } catch (e) { setPhotoError(String(e)); }
  };
  const today = format(new Date(), "yyyy-MM-dd");
  const current = profile.history.find((a) => a.status === "Approved" && a.start_date <= today && a.end_date >= today);
  const next = profile.history.filter((a) => (a.status === "Approved" || a.status === PLANNED) && a.start_date > today).sort((a, b) => a.start_date.localeCompare(b.start_date))[0];
  const facts = [["City", profile.location_name || "Not assigned"], ["Joined", fmtDate(profile.joining_date)], ["Terms", profile.terms_of_employment || "Not recorded"], ["Gender", profile.gender || "Not recorded"], ["Status", profile.status]];

  let imported: [string, string][] = [];
  try { imported = Object.entries(JSON.parse(profile.extra || "{}") as Record<string, string>); } catch { /* an unreadable note is not worth failing the page */ }

  const overview = (
    <div className="space-y-4">
      <section aria-label="Leave balances" className="card p-5">
        <div className="flex items-center justify-between mb-3">
          <h2 className="text-h3 font-bold text-ink-900">Days left</h2>
          <Button variant="secondary" size="sm" onClick={() => setAdjusting(true)}>Adjust</Button>
        </div>
        {profile.balances.length === 0 ? <Empty>No leave types yet.</Empty> : (
          <dl className="grid grid-cols-4 gap-x-5 gap-y-4">
            {profile.balances.map((b) => {
              const full = entitlements[b.leave_type_id] ?? 0;
              return (
                <div key={b.leave_type_id}>
                  <dt className="text-body-sm text-ink-500 truncate">{b.leave_type_name}</dt>
                  <dd className={`text-h1 font-bold tnum ${b.balance < 0 ? "text-danger-500" : "text-ink-900"}`}>{b.balance}{full > 0 && <span className="text-body-sm font-normal text-ink-500"> of {full}</span>}</dd>
                  {full > 0 && <dd className="h-2 rounded-full bg-ink-200 overflow-hidden" aria-hidden><div className="h-full bg-brand-primary" style={{ width: `${Math.min(100, Math.max(0, (b.balance / full) * 100))}%` }} /></dd>}
                </div>
              );
            })}
          </dl>
        )}
      </section>
      <div className="grid grid-cols-[1fr_20rem] gap-4 items-start">
        <YearRibbon history={profile.history} />
        <div className="space-y-4">
          <section aria-label="Contacts" className="card p-4 space-y-3">
            <h2 className="text-h3 font-bold text-ink-900">Contacts</h2>
            <Contact icon={<Mail className="w-4 h-4" />} label="Email address" type="email" value={profile.email}
              save={async (email) => { await invoke("set_employee_email", { id: profile.id, email }); await load(); }} />
            <Contact icon={<Phone className="w-4 h-4" />} label="Phone number" type="tel" value={profile.phone}
              save={async (phone) => { await invoke("set_employee_phone", { id: profile.id, phone }); await load(); }} />
          </section>
          <LanguagePreference id={profile.id} value={profile.language} onSaved={load} />
          <section aria-label="Details" className="card p-4">
            <dl className="divide-y divide-ink-200">
              {facts.map(([k, v]) => <div key={k} className="flex justify-between gap-3 py-1.5 text-body-sm"><dt className="text-ink-500">{k}</dt><dd className="text-ink-900 font-medium text-right">{v}</dd></div>)}
            </dl>
          </section>
          {imported.length > 0 && (
            <section aria-label="Imported details" className="card p-4">
              <h2 className="text-h3 font-bold text-ink-900">Imported details</h2>
              <dl className="divide-y divide-ink-200 mt-1">
                {imported.map(([k, v]) => <div key={k} className="flex justify-between gap-3 py-1.5 text-body-sm"><dt className="text-ink-500">{k}</dt><dd className="text-ink-900 font-medium text-right break-words min-w-0">{v}</dd></div>)}
              </dl>
            </section>
          )}
        </div>
      </div>
    </div>
  );

  const history = (
    <div className="card p-0 overflow-hidden">
      {profile.history.length === 0 ? <Empty>No leave recorded yet.</Empty> : (
            <table className="w-full text-left">
              <thead><tr>{["Reference", "Type", "Dates", "Days", "Status"].map((h) => <th key={h} className={TH}>{h}</th>)}</tr></thead>
              <tbody>
                {profile.history.map((a) => (
                  <tr key={a.id} className="border-b border-ink-100 last:border-0 cursor-pointer hover:bg-ink-50" {...rowLink(() => navigate(`/applications/${a.id}`))}>
                    <td className={`${TD} font-mono text-ink-700`}>{a.reference}</td>
                    <td className={`${TD} text-ink-900 font-medium`}>{a.leave_type}</td>
                    <td className={`${TD} text-ink-500`}>{fmtDate(a.start_date)} to {fmtDate(a.end_date)}</td>
                    <td className={`${TD} tnum text-ink-900`}>{a.days_deducted}</td>
                    <td className={TD}><StatusPill status={statusTone(a.status)}>{a.status}</StatusPill></td>
                  </tr>
                ))}
              </tbody>
            </table>
      )}
    </div>
  );
  const ledger = (
    <div className="card p-0 overflow-hidden">
      {profile.ledger.length === 0 ? <Empty>No balance changes yet.</Empty> : (
            <table className="w-full text-left">
              <thead><tr>{["Date", "Type", "Reason", "Days"].map((h) => <th key={h} className={TH}>{h}</th>)}</tr></thead>
              <tbody>
                {profile.ledger.map((l) => (
                  <tr key={l.id} className="border-b border-ink-100 last:border-0">
                    <td className={`${TD} text-ink-500`}>{fmtDate(l.date)}</td>
                    <td className={`${TD} text-ink-900`}>{l.leave_type}</td>
                    <td className={`${TD} text-ink-700`}>{l.reason}</td>
                    <td className={`${TD} font-bold tnum ${l.amount < 0 ? "text-danger-500" : "text-success-500"}`}>{l.amount > 0 ? "+" : ""}{l.amount}</td>
                  </tr>
                ))}
              </tbody>
            </table>
      )}
    </div>
  );
  const timeline = (
    <div className="card p-2">
      {activity.length === 0 ? <Empty>Nothing has been recorded for this person yet.</Empty> : (
            <ol className="px-4 py-2">
              {activity.map((a, i) => (
                <li key={a.id} className="relative flex gap-3 py-2">
                  {i < activity.length - 1 && <span aria-hidden className="absolute left-[4px] top-5 -bottom-2 w-px bg-ink-200" />}
                  <span aria-hidden className="mt-1.5 w-[9px] h-[9px] shrink-0 rounded-full bg-emerald-500" />
                  <p className="min-w-0 flex-1 text-body-sm text-ink-900">{a.details}</p>
                  <time className="text-micro text-ink-500 whitespace-nowrap">{fmtDate(a.created_at)}</time>
                </li>
              ))}
            </ol>
      )}
    </div>
  );

  return (
    <div className="space-y-4">
      {back}
      <header className="relative overflow-hidden rounded-xl border border-ink-200">
        <div aria-hidden className="h-24" style={{ background: "var(--bg-image) center / cover" }} />
        <div className="card rounded-none border-0 border-t flex flex-wrap items-end gap-x-5 gap-y-3 px-6 py-4">
          <div className="-mt-24 w-40 shrink-0 rounded-2xl border border-ink-200 shadow-e3 overflow-hidden text-center" style={{ background: "var(--glass-solid)" }}>
            <div aria-hidden className="mx-auto mt-2 h-2 w-12 rounded-full bg-ink-200" />
            <div className="flex justify-center py-3"><PhotoButton src={profile.photo} name={profile.full_name} onPick={savePhoto} onError={setPhotoError} /></div>
            <p className="bg-brand-primary text-white text-micro px-2 py-1.5 truncate">{profile.employee_id}</p>
          </div>
          <div className="min-w-[14rem] flex-1">
            <h1 className="text-h1 font-bold tracking-tight text-ink-900 break-words">{profile.full_name}</h1>
            <p className="text-body-lg text-ink-700">{profile.designation || "No designation"}, {profile.department || "no department"}</p>
            <p className="mt-1">{current
              ? <StatusPill status="warning">On leave until {fmtDate(current.end_date, "d MMM")}</StatusPill>
              : <StatusPill status="success">{profile.status === "Active" ? "At work" : profile.status}</StatusPill>}
              {next && <span className="ml-2 text-body-sm text-ink-500">Next leave {fmtDate(next.start_date, "d MMM")}</span>}</p>
            {photoError && <p className="text-body-sm text-danger-500">{photoError}</p>}
          </div>
          <div className="flex flex-wrap justify-end gap-2 ml-auto">
            <Button variant="secondary" onClick={() => { const card = document.getElementById("preferences"); card?.scrollIntoView({ block: "center" }); card?.querySelector<HTMLButtonElement>('[aria-pressed="true"]')?.focus(); }}><Languages className="w-4 h-4" /> Preferences</Button>
            <Button variant="secondary" onClick={() => setReporting(true)}><FileText className="w-4 h-4" /> Leave report</Button>
            <Button onClick={() => navigate(`/applications/register?employee=${profile.id}`)}>New request</Button>
          </div>
        </div>
      </header>

      <Tabs value={tab} onChange={setTab} tabs={[
        { id: "overview", label: "Overview", content: overview },
        { id: "history", label: `Leave history (${profile.history.length})`, content: history },
        { id: "documents", label: "Documents", content: <Documents key={profile.id} employeeId={profile.id} records={profile.history} /> },
        { id: "messages", label: "Messages", content: <PersonMessages key={profile.id} person={profile} /> },
        { id: "ledger", label: `Balance changes (${profile.ledger.length})`, content: ledger },
        { id: "timeline", label: "Timeline", content: timeline },
      ]} />

      {reporting && <ProfileReport person={profile} onClose={() => setReporting(false)} />}

      {adjusting && (
        <AdjustBalanceModal
          employee={{ id: profile.id, employee_id: profile.employee_id, full_name: profile.full_name, location_name: profile.location_name }}
          onClose={() => setAdjusting(false)}
          onSuccess={() => { setAdjusting(false); load(); }}
        />
      )}
    </div>
  );
}
