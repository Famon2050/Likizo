import { useCallback, useEffect, useState } from "react";
import { formatDay } from "../lib/dates";
import { useParams, useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { sendLeaveNotices } from "../lib/notify";
import { ArrowLeft, Check, X, ArrowRight, Ban, CalendarClock, CheckCircle2, XCircle, AlertTriangle, Loader2, Eye, FileText } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { StatusPill } from "../components/ui/StatusPill";
import { ApprovalCard } from "../components/ApprovalCard";
import { Face } from "../components/ui/Face";
import { FileViewer } from "../components/share/FileViewer";
import { statusTone as tone, spanDays } from "../lib/status";
import { useBalances } from "../lib/useBalances";
import type { Shown } from "../lib/share";
import { Modal } from "../components/ui/Modal";

interface AppDetail {
  id: string; reference: string; employee_id: string; employee_name: string; leave_type_id: string; leave_type: string;
  start_date: string; end_date: string; reporting_date: string; days_deducted: number; status: string; created_at: string;
}
interface TimelineEntry { id: string; action: string; details: string; created_at: string; }
interface Check { status: "pass" | "warn" | "fail"; message: string; }
interface Preview { days_deducted: number; checks: Check[]; }

const ACTIONS: Record<string, string> = {
  REGISTER_APPLICATION: "Registered", DECISION_Approved: "Approved", DECISION_Rejected: "Rejected", AMEND_APPLICATION: "Dates changed",
  CANCEL_APPLICATION: "Cancelled", CONFIRM_RETURN: "Return confirmed",
};

const fmt = formatDay;

export function ApplicationDetail() {
  const { id } = useParams();
  const navigate = useNavigate();
  const [app, setApp] = useState<AppDetail | null>(null);
  const [timeline, setTimeline] = useState<TimelineEntry[]>([]);
  const [activeTab, setActiveTab] = useState("summary");
  const [modal, setModal] = useState<"approve" | "reject" | "cancel" | "amend" | null>(null);
  const [reason, setReason] = useState("");
  const [isProcessing, setIsProcessing] = useState(false);
  const [error, setError] = useState("");

  const [docs, setDocs] = useState<{ id: string; name: string; reference: string | null }[]>([]);
  const [viewing, setViewing] = useState("");
  const balances = useBalances(app?.employee_id ?? "");
  useEffect(() => {
    if (!app) return;
    // only the papers kept for this request; the page works without them
    invoke<{ id: string; name: string; reference: string | null }[]>("get_documents", { employeeId: app.employee_id })
      .then((list) => setDocs((list ?? []).filter((d) => d.reference === app.reference))).catch(() => {});
  }, [app]);

  // amend form
  const [dates, setDates] = useState({ start_date: "", end_date: "", reporting_date: "" });
  const [checks, setChecks] = useState<Check[]>([]);
  const [newDays, setNewDays] = useState(0);
  const [validating, setValidating] = useState(false);

  const load = useCallback(() => {
    invoke<AppDetail>("get_application_detail", { id }).then(setApp).catch((e) => setError(String(e)));
    invoke<TimelineEntry[]>("get_application_timeline", { id }).then(setTimeline).catch(console.error);
  }, [id]);
  useEffect(() => { load(); }, [load]);

  const close = () => { setModal(null); setReason(""); setError(""); };

  const run = async (fn: () => Promise<void>) => {
    setIsProcessing(true); setError("");
    try { await fn(); close(); load(); } catch (err) { setError(String(err)); }
    setIsProcessing(false);
  };

  const decide = (decision: string) => run(() => invoke("process_decision", { req: { id, decision, reason } }).then(() => sendLeaveNotices(id)));
  const cancelLeave = () => run(() => invoke("cancel_application", { req: { id, reason: reason.trim() || null } }).then(() => sendLeaveNotices(id)));
  const amend = () => run(() => invoke("amend_application", { req: { id, ...dates } }));

  const openAmend = () => {
    if (!app) return;
    setDates({ start_date: app.start_date, end_date: app.end_date, reporting_date: app.reporting_date });
    setChecks([]); setNewDays(app.days_deducted); setError(""); setModal("amend");
  };

  // live validation of the proposed dates (the request itself is excluded from the overlap/balance checks)
  useEffect(() => {
    if (modal !== "amend" || !app || !dates.start_date || !dates.end_date || !dates.reporting_date) return;
    let cancelled = false;
    setValidating(true);
    const timer = setTimeout(() => {
      invoke<Preview>("validate_application", { req: { employee_id: app.employee_id, leave_type_id: app.leave_type_id, ...dates, exclude_application_id: app.id } })
        .then((r) => { if (!cancelled) { setChecks(r.checks); setNewDays(r.days_deducted); } })
        .catch((e) => { if (!cancelled) setChecks([{ status: "fail", message: String(e) }]); })
        .finally(() => { if (!cancelled) setValidating(false); });
    }, 300);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [modal, app, dates]);

  if (!app) return <div className="p-12 text-center text-ink-500 dark:text-dark-muted">{error || "Loading..."}</div>;

  const open = app.status === "Registered" || app.status === "Approved";
  const changed = app.start_date !== dates.start_date || app.end_date !== dates.end_date || app.reporting_date !== dates.reporting_date;
  const canAmend = changed && !validating && checks.length > 0 && !checks.some((c) => c.status === "fail");

  return (
    <div className="max-w-5xl mx-auto space-y-6">
      <button onClick={() => navigate("/applications")} className="flex items-center gap-2 text-body text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text transition-colors">
        <ArrowLeft className="w-4 h-4" /> Back to Applications
      </button>

      <header className="card p-5 space-y-4">
        <div className="flex flex-wrap justify-between items-start gap-4">
          <div className="flex items-center gap-4">
            <Face name={app.employee_name} className="w-14 h-14 text-h3" />
            <div>
              <div className="flex flex-wrap items-center gap-3">
                <h1 className="text-h1 font-bold text-ink-900">{app.employee_name}</h1>
                <StatusPill status={tone(app.status)}>{app.status}</StatusPill>
              </div>
              <p className="text-body text-ink-700">{app.leave_type} leave, <span className="font-mono">{app.reference}</span></p>
              <button className="text-body-sm underline text-ink-700" onClick={() => navigate(`/employees/${app.employee_id}`)}>Open profile</button>
            </div>
          </div>

        {open && (
          <div className="flex flex-wrap gap-3">
            <Button variant="ghost" onClick={openAmend}><CalendarClock className="w-4 h-4" /> Change dates</Button>
            <Button variant="ghost" onClick={() => { setError(""); setModal("cancel"); }}><Ban className="w-4 h-4" /> Cancel leave</Button>
            {app.status === "Registered" && (
              <>
                <Button variant="danger" onClick={() => { setError(""); setModal("reject"); }}><X className="w-4 h-4" /> Reject</Button>
                <Button onClick={() => { setError(""); setModal("approve"); }}><Check className="w-4 h-4" /> Grant</Button>
              </>
            )}
          </div>
        )}
        </div>

        <dl className="grid grid-cols-5 gap-2">
          {[
            ["First day away", fmt(app.start_date)], ["Last day away", fmt(app.end_date)], ["Back at work", fmt(app.reporting_date)],
            ["Days counted", `${app.days_deducted} of ${spanDays(app.start_date, app.end_date)}`],
            [`${app.leave_type} days left`, balances ? String(balances[app.leave_type_id] ?? 0) : "…"],
          ].map(([k, v]) => (
            <div key={k} className="rounded-xl bg-ink-50 px-3 py-2">
              <dt className="text-micro text-ink-500">{k}</dt>
              <dd className="text-h3 font-bold text-ink-900 tnum">{v}</dd>
            </div>
          ))}
        </dl>
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-label font-medium text-ink-700">Documents</span>
          {docs.length === 0 && <span className="text-body-sm text-ink-500">None kept for this request.</span>}
          {docs.map((d) => <Button key={d.id} variant="secondary" size="sm" onClick={() => setViewing(d.id)} aria-label={`View ${d.name}`}><Eye className="w-3 h-3" /> {d.name}</Button>)}
          <Button variant="ghost" size="sm" onClick={() => navigate(`/employees/${app.employee_id}?tab=documents`)}><FileText className="w-3 h-3" /> Add a document</Button>
        </div>
      </header>

      <ApprovalCard applicationId={app.id} waiting={app.status === "Registered"} onChange={load} />

      {viewing && <FileViewer title="Document" load={() => invoke<Shown>("document_content", { id: viewing })} onClose={() => setViewing("")} />}

      <div className="card p-0 overflow-hidden">
        <div className="flex border-b border-ink-200 dark:border-dark-border px-6 gap-6">
          {["summary", "timeline", "ledger"].map((tab) => (
            <button key={tab} onClick={() => setActiveTab(tab)} className={`py-4 text-body font-medium border-b-2 capitalize transition-colors ${activeTab === tab ? "border-emerald-500 text-emerald-500" : "border-transparent text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text"}`}>
              {tab}
            </button>
          ))}
        </div>

        <div className="p-6">
          {activeTab === "summary" && <p className="text-body text-ink-700">Registered on {new Date(app.created_at).toLocaleString()}. {app.status === "Registered" ? "It is waiting for your decision: use Grant or Reject above." : "See Timeline for what has happened since."}</p>}

          {activeTab === "timeline" && (
            timeline.length === 0 ? <p className="text-body text-ink-500 dark:text-dark-muted">No history recorded for this request.</p> : (
              <ol className="relative border-l-2 border-ink-200 dark:border-dark-border ml-2 space-y-6 max-w-2xl">
                {timeline.map((t) => (
                  <li key={t.id} className="pl-6 relative">
                    <span className="absolute -left-[7px] top-1.5 w-3 h-3 rounded-full bg-emerald-500 ring-4 ring-white dark:ring-dark-surface" />
                    <p className="text-body font-medium text-ink-900 dark:text-dark-text">{ACTIONS[t.action] ?? t.action}</p>
                    <p className="text-body-sm text-ink-700 dark:text-dark-muted break-words">{t.details}</p>
                    <p className="text-micro text-ink-500 dark:text-dark-muted mt-0.5">{new Date(t.created_at).toLocaleString()}</p>
                  </li>
                ))}
              </ol>
            )
          )}

          {activeTab === "ledger" && (
            <div className="max-w-xl">
              <div className="bg-ink-50 border border-ink-200 dark:border-dark-border rounded-lg p-6 flex items-center justify-between">
                <div>
                  <p className="text-label text-ink-500 dark:text-dark-muted mb-1">Ledger Impact</p>
                  <p className="text-h2 font-bold text-ink-900 dark:text-dark-text tnum">{["Approved", "Returned", "Returned (Late)", "Absent"].includes(app.status) ? `-${app.days_deducted} days` : "0 days"}</p>
                </div>
                <div className="text-right">
                  <p className="text-label text-ink-500 dark:text-dark-muted mb-1">Leave Type</p>
                  <p className="text-body font-medium text-emerald-500">{app.leave_type}</p>
                </div>
              </div>
              <div className="mt-6 flex items-center gap-3 text-body-sm text-ink-500 dark:text-dark-muted bg-white border border-ink-200 dark:border-dark-border p-4 rounded-lg">
                <ArrowRight className="w-4 h-4 shrink-0 text-ink-400" />
                {app.status === "Registered" && <span>These days are pending deduction. They will be deducted once the request is approved.</span>}
                {["Approved", "Returned", "Returned (Late)", "Absent"].includes(app.status) && <span>These days have been deducted from the employee's balance.</span>}
                {app.status === "Rejected" && <span>No days were deducted because this request was rejected.</span>}
                {app.status === "Cancelled" && <span>This leave was cancelled. Any days that had been deducted were returned to the balance.</span>}
              </div>
            </div>
          )}
        </div>
      </div>

      {modal && (
        <Modal label="Update application" onClose={() => setModal(null)}>
          <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-md overflow-hidden">
            <div className={`p-1 ${modal === "approve" ? "bg-success-500" : modal === "amend" ? "bg-info-500" : "bg-danger-500"}`} />
            <div className="p-6 space-y-4">
              <h2 className="text-h2 font-bold text-ink-900 dark:text-dark-text">
                {modal === "approve" ? "Grant Leave" : modal === "reject" ? "Reject Leave" : modal === "cancel" ? "Cancel Leave" : "Change Dates"}
              </h2>
              {error && <div className="bg-danger-50 text-danger-500 p-3 rounded-md text-body-sm break-words">{error}</div>}

              {modal === "cancel" && (
                <p className="text-body-sm text-ink-700 dark:text-dark-muted">
                  {app.status === "Approved" ? `The ${app.days_deducted} deducted day(s) go back to ${app.employee_name}'s balance.` : "This request has not been approved, so no balance changes."}{" "}
                  The employee is notified by email.
                </p>
              )}
              {(modal === "reject" || modal === "cancel") && (
                <div>
                  <label className="text-label text-ink-700 dark:text-dark-muted font-medium mb-1 block">Reason{modal === "reject" ? " (Required)" : " (optional)"}</label>
                  <textarea className="input h-24 py-2" value={reason} onChange={(e) => setReason(e.target.value)} placeholder={modal === "reject" ? "Why is this being rejected?" : "Why is this being cancelled?"} />
                </div>
              )}

              {modal === "amend" && (
                <>
                  <div className="grid grid-cols-2 gap-4">
                    <Input label="Start Date" type="date" value={dates.start_date} onChange={(e) => setDates({ ...dates, start_date: e.target.value })} />
                    <Input label="End Date" type="date" min={dates.start_date} value={dates.end_date} onChange={(e) => setDates({ ...dates, end_date: e.target.value })} />
                  </div>
                  <Input label="Reporting Date" type="date" min={dates.end_date} value={dates.reporting_date} onChange={(e) => setDates({ ...dates, reporting_date: e.target.value })} />
                  <div className="bg-ink-50 rounded-lg p-3 space-y-2">
                    <p className="text-label text-ink-700 dark:text-dark-muted font-medium flex items-center gap-2">Checks {validating && <Loader2 className="w-3.5 h-3.5 animate-spin" />}</p>
                    {checks.length === 0 ? <p className="text-body-sm text-ink-500 dark:text-dark-muted">Change a date to see the checks.</p> : checks.map((c, i) => (
                      <div key={i} className="flex items-start gap-2">
                        {c.status === "pass" && <CheckCircle2 className="w-4 h-4 text-success-500 shrink-0 mt-0.5" />}
                        {c.status === "fail" && <XCircle className="w-4 h-4 text-danger-500 shrink-0 mt-0.5" />}
                        {c.status === "warn" && <AlertTriangle className="w-4 h-4 text-warning-500 shrink-0 mt-0.5" />}
                        <span className={`text-body-sm ${c.status === "fail" ? "text-danger-500 font-medium" : "text-ink-700 dark:text-dark-muted"}`}>{c.message}</span>
                      </div>
                    ))}
                    {changed && checks.length > 0 && <p className="text-body-sm text-ink-900 dark:text-dark-text pt-1 border-t border-ink-200 dark:border-dark-border">Days: {app.days_deducted} → <strong>{newDays}</strong>{app.status === "Approved" ? ` (balance ${newDays > app.days_deducted ? "−" : "+"}${Math.abs(newDays - app.days_deducted)})` : ""}</p>}
                  </div>
                </>
              )}

              <div className="flex justify-end gap-3 pt-2">
                <Button variant="ghost" onClick={close}>Keep as is</Button>
                {modal === "approve" && <Button isLoading={isProcessing} onClick={() => decide("Approved")}>Confirm Grant</Button>}
                {modal === "reject" && <Button variant="danger" isLoading={isProcessing} disabled={!reason.trim()} onClick={() => decide("Rejected")}>Confirm Reject</Button>}
                {modal === "cancel" && <Button variant="danger" isLoading={isProcessing} onClick={cancelLeave}><Ban className="w-4 h-4" /> Cancel leave</Button>}
                {modal === "amend" && <Button isLoading={isProcessing} disabled={!canAmend} onClick={amend}>Save changes</Button>}
              </div>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
