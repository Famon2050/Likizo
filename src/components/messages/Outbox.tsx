import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, RotateCcw, Send } from "lucide-react";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";
import { StatusPill } from "../ui/StatusPill";
import { Empty, LoadError, Notice, Skeleton } from "../ui/States";
import { rowLink } from "../../lib/rowLink";
import { plural, shortDate, providerName, statusLabel as label, type Suite } from "../../lib/messaging";

interface EmailRow { id: string; to_address: string; subject: string; body: string; status: string; created_at: string; error: string | null }
interface SmsRow { provider: string; batch: string; body: string; first: string; count: number; status: string; error: string | null; createdAt: string }
interface Row { key: string; channel: "Email" | "SMS"; to: string; text: string; status: string; error: string | null; at: string; html?: string; via?: string }
interface Report { emailsSent: number; emailsFailed: number; sms: { accepted: number; waiting: number; failed: number }; errors: string[] }

export function Outbox({ suite, first }: { suite: Suite; first: string }) {
  const [rows, setRows] = useState<Row[] | null>(null);
  const [error, setError] = useState("");
  const [done, setDone] = useState(first);
  const [busy, setBusy] = useState("");
  const [open, setOpen] = useState<Row | null>(null);

  const load = useCallback(async () => {
    try {
      const [mail, sms] = await Promise.all([invoke<EmailRow[]>("get_email_queue"), invoke<SmsRow[]>("get_sms_outbox")]);
      const mine = suite === "email" ? "Email" : "SMS";
      setRows([
        ...mail.map((m): Row => ({ key: m.id, channel: "Email", to: m.to_address, text: m.subject, status: m.status, error: m.status === "sent" ? null : m.error, at: m.created_at, html: m.body })),
        ...sms.map((s): Row => ({ key: s.batch, channel: "SMS", to: s.count > 1 ? `${s.first} and ${s.count - 1} more` : s.first, text: s.body, status: s.status, error: s.error, at: s.createdAt, via: providerName(s.provider) })),
      ].filter((r) => r.channel === mine).sort((a, b) => b.at.localeCompare(a.at)));
    } catch (e) { setError(String(e)); setRows([]); }
  }, [suite]);

  useEffect(() => { load(); }, [load]);
  // the background check changes statuses; show them without being asked
  useEffect(() => { window.addEventListener("likizo:sms-checked", load); return () => window.removeEventListener("likizo:sms-checked", load); }, [load]);

  const run = async (name: string, action: () => Promise<string>) => {
    setBusy(name); setError(""); setDone("");
    try { setDone(await action()); } catch (e) { setError(String(e)); }
    setBusy(""); await load();
  };

  const send = () => run("send", async () => {
    const r = await invoke<Report>("send_outbox", { applicationId: null, automatic: false });
    if (r.errors.length) throw new Error(r.errors.join(" "));
    const n = r.emailsSent + r.sms.accepted;
    return n === 0 ? "Nothing was sent. Check that email or SMS is set up." : `Sent ${plural(r.emailsSent, "email")} and handed ${plural(r.sms.accepted, "text send")} to your SMS provider.`;
  });
  const retry = () => run("retry", async () => {
    const [mail, sms] = [await invoke<number>("retry_failed_emails"), await invoke<number>("retry_sms")];
    return mail + sms === 0 ? "Nothing had failed." : `${mail + sms} moved back to Waiting. Press Send waiting.`;
  });
  const refresh = () => run("refresh", async () => `Checked ${plural(await invoke<number>("refresh_sms"), "text")} with the provider.`);

  const count = (...s: string[]) => (rows ?? []).filter((r) => s.includes(r.status)).length;

  if (!rows) return <Skeleton label="Loading the outbox" />;
  return (
    <div className="space-y-3">
      {error && <LoadError message={error} onRetry={load} />}
      {done && <Notice kind="ok">{done}</Notice>}
      <div className="flex items-center justify-between gap-3">
        <p className="text-body text-ink-700">{count("queued", "sending")} waiting, {count("failed", "needs_review")} need attention</p>
        <div className="flex gap-2">
          {suite === "sms" && <Button variant="ghost" onClick={refresh} isLoading={busy === "refresh"} disabled={busy !== "" || count("accepted", "submitted", "partial") === 0}><RefreshCw className="w-4 h-4" /> Check SMS status</Button>}
          <Button variant="secondary" onClick={retry} isLoading={busy === "retry"} disabled={busy !== "" || count("failed", "sending") === 0}><RotateCcw className="w-4 h-4" /> Retry failed</Button>
          <Button onClick={send} isLoading={busy === "send"} disabled={busy !== "" || count("queued") === 0}><Send className="w-4 h-4" /> Send waiting</Button>
        </div>
      </div>
      <div className="card p-0 overflow-hidden">
        {rows.length === 0 ? <Empty>Nothing yet. Messages you write, and leave notices, appear here.</Empty> : (
          <table className="w-full text-left table-fixed">
            <thead>
              <tr className="border-b border-ink-200 text-label text-ink-700">
                <th className="px-4 py-3 w-56 font-medium">To</th><th className="px-4 py-3 font-medium">Message</th>
                <th className="px-4 py-3 w-36 font-medium">When</th><th className="px-4 py-3 w-40 font-medium">Status</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.key} {...rowLink(() => setOpen(r))} className="border-b border-ink-100 last:border-0 cursor-pointer hover:bg-ink-50">
                  
                  <td className="px-4 py-3 text-body text-ink-900 truncate">{r.to}</td>
                  <td className="px-4 py-3 text-body text-ink-700 truncate">{r.text}</td>
                  <td className="px-4 py-3 text-body-sm text-ink-500">{shortDate(r.at)}</td>
                  <td className="px-4 py-3"><StatusPill status={label(r.status)[1]}>{label(r.status)[0]}</StatusPill>{r.via && <span className="block mt-1 text-micro text-ink-500">{r.via}</span>}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
      {open && (
        <Modal label="Message" onClose={() => setOpen(null)}>
          <div className="bg-white rounded-2xl shadow-e3 w-full max-w-2xl p-6 space-y-3">
            <h2 className="text-h3 font-bold text-ink-900 break-words">{open.channel} to {open.to}</h2>
            <p className="text-body-sm text-ink-500">{shortDate(open.at)}, {label(open.status)[0].toLowerCase()}{open.via ? `, ${open.via}` : ""}</p>
            {open.error && <p className="rounded-lg bg-danger-50 text-danger-500 p-3 text-body-sm break-words">{open.error}</p>}
            {open.html !== undefined
              ? <><p className="text-body font-medium text-ink-900">{open.text}</p><iframe title="Email preview" sandbox="" srcDoc={open.html} className="w-full h-64 bg-white rounded-lg border border-ink-200" /></>
              : <p className="rounded-lg bg-ink-100 p-3 text-body text-ink-900 whitespace-pre-wrap">{open.text}</p>}
            <div className="flex justify-end"><Button variant="secondary" onClick={() => setOpen(null)}>Close</Button></div>
          </div>
        </Modal>
      )}
    </div>
  );
}
