import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import { Check, Inbox as InboxIcon, RefreshCw, Reply } from "lucide-react";
import { Button } from "../ui/Button";
import { Empty, LoadError, Skeleton } from "../ui/States";
import { shortDate } from "../../lib/messaging";
import { StatusPill, type PillStatus } from "../ui/StatusPill";
import { MailAttachments } from "./MailAttachments";
import { LogRequestModal } from "../intake/LogRequestModal";

export interface Mail {
  uid: number; fromName: string; fromAddress: string; subject: string; date: string; unread: boolean; employeeId: string | null;
  messageKey: string; leave: boolean; state: MailState | null;
}
interface MailState { status: "new" | "logged" | "registered" | "handled" | "dismissed" | "follow_up"; reference: string | null; applicationId: string | null; }

const LABELS: Record<MailState["status"], [string, PillStatus]> = {
  new: ["New", "info"], logged: ["Logged", "warning"], registered: ["Registered", "success"],
  handled: ["Attended", "success"], dismissed: ["Dismissed", "neutral"], follow_up: ["Follow-up", "warning"],
};
const Label = ({ state }: { state: MailState }) => (
  <StatusPill status={LABELS[state.status][1]}>
    {(state.status === "registered" || state.status === "handled") && <Check className="w-3 h-3 mr-1 inline" aria-hidden />}
    {LABELS[state.status][0]}{state.reference ? ` ${state.reference}` : ""}
  </StatusPill>
);
type Full = Mail & { text: string; attachments: string[] };

/** The newest mail, read over IMAP. Nothing is deleted or marked as read on the server. */
export function Inbox({ onReply }: { onReply: (mail: Mail) => void }) {
  const [list, setList] = useState<Mail[] | null>(null);
  const [error, setError] = useState("");
  const [open, setOpen] = useState<Full | null>(null);
  const [opening, setOpening] = useState(0);
  const [loading, setLoading] = useState(false);
  const [all, setAll] = useState(false);
  const [logging, setLogging] = useState(false);

  const load = useCallback(() => {
    setLoading(true); setError("");
    invoke<Mail[]>("get_inbox").then(setList).catch((e) => setError(String(e))).finally(() => setLoading(false));
  }, []);
  useEffect(load, [load]);

  const read = async (uid: number) => {
    setOpening(uid); setError("");
    try { setOpen(await invoke<Full>("read_inbox_message", { uid })); } catch (e) { setError(String(e)); }
    setOpening(0);
  };

  // read the message again so its label matches what was just done
  const refresh = async () => { load(); if (open) await read(open.uid); };
  const attended = async (mail: Mail, handled: boolean) => {
    setError("");
    try { await invoke("mark_mail_handled", { key: mail.messageKey, handled }); await refresh(); } catch (e) { setError(String(e)); }
  };

  const shown = (list ?? []).filter((m) => all || m.leave);
  const others = (list ?? []).filter((m) => !m.leave).length;

  if (!list && !error) return <Skeleton label="Reading your inbox" blocks={["h-64"]} />;
  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-3">
        <p className="text-body-sm text-ink-500">
          {all ? "Every message" : "Leave messages only"}, from the newest 100. Reading here does not change your mailbox.
          {others > 0 && <button className="ml-2 underline font-medium text-ink-700" onClick={() => setAll(!all)}>{all ? "Show leave mail only" : `Missing one? Show ${others} other`}</button>}
        </p>
        <Button variant="secondary" size="sm" onClick={load} isLoading={loading}><RefreshCw className="w-4 h-4" /> Check again</Button>
      </div>
      {error && <LoadError message={error} onRetry={load} />}
      {list && (
        <div className="grid grid-cols-[20rem_1fr] gap-4 items-start">
          <ul className="card p-2 max-h-[32rem] overflow-y-auto" aria-label="Messages">
            {shown.length === 0 && <li><Empty><InboxIcon className="w-6 h-6 mx-auto mb-2" />No leave messages among the newest mail.</Empty></li>}
            {shown.map((m) => (
              <li key={m.uid}>
                <button onClick={() => read(m.uid)} aria-current={open?.uid === m.uid} className={`w-full text-left rounded-lg px-3 py-2 ${open?.uid === m.uid ? "bg-emerald-50" : "hover:bg-ink-100"}`}>
                  <span className="flex justify-between gap-2">
                    <span className={`truncate text-body text-ink-900 ${m.unread ? "font-bold" : ""}`}>{m.fromName || m.fromAddress}</span>
                    <span className="shrink-0 text-micro text-ink-500">{m.date ? shortDate(m.date) : ""}</span>
                  </span>
                  <span className={`block truncate text-body-sm ${m.unread ? "text-ink-900 font-medium" : "text-ink-500"}`}>{opening === m.uid ? "Opening…" : m.subject}</span>
                  {m.state && <span className="mt-1 block"><Label state={m.state} /></span>}
                  {m.unread && <span className="sr-only">Unread</span>}
                </button>
              </li>
            ))}
          </ul>
          <article className="card p-5 min-h-64">
            {!open ? <Empty>Choose a message to read it.</Empty> : (
              <div className="space-y-3">
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <h2 className="text-h3 font-bold text-ink-900 break-words">{open.subject}</h2>
                    <p className="text-body-sm text-ink-500 break-all">{open.fromName} &lt;{open.fromAddress}&gt;</p>
                    {open.employeeId && <Link className="text-body-sm underline text-ink-700" to={`/employees/${open.employeeId}`}>Open this employee’s record</Link>}
                  </div>
                  {open.employeeId && <Button size="sm" onClick={() => onReply(open)}><Reply className="w-4 h-4" /> Reply</Button>}
                </div>
                {open.state && (
                  <div className="flex flex-wrap items-center gap-2 rounded-lg bg-ink-50 p-3" aria-label="Where this request stands">
                    <Label state={open.state} />
                    {open.state.status === "new" && <Button size="sm" onClick={() => setLogging(true)}><InboxIcon className="w-4 h-4" /> Log intake</Button>}
                    {open.state.status === "follow_up" && <Button variant="ghost" size="sm" onClick={() => setLogging(true)}>Log as a new request</Button>}
                    {(open.state.status === "new" || open.state.status === "follow_up") && <Button variant="secondary" size="sm" onClick={() => attended(open, true)}><Check className="w-4 h-4" /> Mark attended</Button>}
                    {open.state.status === "handled" && <Button variant="ghost" size="sm" onClick={() => attended(open, false)}>Undo</Button>}
                    {open.state.status === "logged" && <Link className="text-body-sm underline font-medium" to="/intake">Register it in Intake</Link>}
                    {open.state.applicationId && <Link className="text-body-sm underline font-medium" to={`/applications/${open.state.applicationId}`}>Open {open.state.reference}</Link>}
                  </div>
                )}
                {open.attachments.length > 0 && <MailAttachments key={open.uid} mail={open} />}
                <p className="whitespace-pre-wrap break-words text-body text-ink-900 border-t border-ink-200 pt-3 max-h-96 overflow-y-auto">{open.text || "This message has no plain text. Open it in your mail program."}</p>
              </div>
            )}
          </article>
        </div>
      )}
      {logging && open && <LogRequestModal mail={open} onClose={() => setLogging(false)} onLogged={() => { setLogging(false); refresh(); }} />}
    </div>
  );
}
