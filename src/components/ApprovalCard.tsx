import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useNavigate } from "react-router-dom";
import { Button } from "./ui/Button";
import { Input } from "./ui/Input";
import { LoadError, Notice } from "./ui/States";
import { sendLeaveNotices } from "../lib/notify";
import { syncApprovals } from "../lib/useApprovalSync";

interface Answer { step: number; name: string; role: string; decision: string; note: string; at: string }
interface Track { status: string; step: number; steps: number; waitingOn: string; expired: boolean; answers: Answer[]; link: string; outcome: string }
interface Progress { connected: boolean; chain: { id: string; name: string; role: string }[]; track: Track | null }

const WORD: Record<string, string> = { approved: "Approved", pending: "Pending", rejected: "Rejected" };

/** Sending a waiting request to the people who approve it, and seeing where it is. */
export function ApprovalCard({ applicationId, waiting, onChange }: { applicationId: string; waiting: boolean; onChange: () => void }) {
  const navigate = useNavigate();
  const [progress, setProgress] = useState<Progress | null>(null);
  const [note, setNote] = useState("");
  const [from, setFrom] = useState("");
  const [how, setHow] = useState("");
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState("");

  const load = useCallback(() => invoke<Progress>("approval_progress", { applicationId })?.then(setProgress).catch((e) => setError(String(e))), [applicationId]);
  useEffect(() => {
    load();
    const answered = () => { load(); onChange(); };
    window.addEventListener("likizo:approvals", answered);
    return () => window.removeEventListener("likizo:approvals", answered);
  }, [load, onChange]);

  const run = async (name: string, action: () => Promise<string>) => {
    setBusy(name); setError(""); setDone("");
    try { setDone(await action()); } catch (e) { setError(String(e)); }
    await load();
    setBusy("");
  };
  const record = (decision: string) => run(decision, async () => {
    await invoke("approval_record", { applicationId, decision, from, note: how });
    sendLeaveNotices(applicationId);
    onChange();
    return "Recorded.";
  });
  const posted = (r: { sent: boolean }) => (r.sent ? "Sent. You can also copy the link and share it yourself." : "The message could not be sent. Copy the link and share it yourself.");

  const track = progress?.track;
  const open = track?.status === "open" && waiting;
  // nothing to show once leave is decided, unless it went through approvers
  if (!progress || (!waiting && !track)) return null;

  return (
    <section className="card p-5 space-y-3">
      <h2 className="text-body font-semibold text-ink-900">Approval</h2>
      {!progress.connected ? (
        <p className="text-body-sm text-ink-700">Does someone else approve leave? <button className="underline" onClick={() => navigate("/settings?tab=approvals")}>Set up approvers</button>.</p>
      ) : (
        <>
          {track?.answers.map((a, i) => (
            <p key={i} className="text-body-sm text-ink-900">
              <strong>{WORD[a.decision]}</strong> by {a.name}{a.role && `, ${a.role}`} on {new Date(a.at).toLocaleString()}{a.note && `: ${a.note}`}
            </p>
          ))}
          {open && <p className="text-body-sm text-ink-700">{track.expired ? `The link sent to ${track.waitingOn} has expired. Send it again.` : `Waiting for ${track.waitingOn}${track.steps > 1 ? ` (approver ${track.step + 1} of ${track.steps})` : ""}.`}</p>}
          {track?.outcome && <Notice kind="ok">{track.outcome}{track.status !== "withdrawn" && " The proof is under Documents on the employee's record."}</Notice>}
          {track?.status === "withdrawn" && !track.outcome && waiting && <p className="text-body-sm text-ink-700">The last request was withdrawn.</p>}
          {error && <LoadError message={error} />}
          {done && <Notice kind="ok">{done}</Notice>}
          {open ? (
            <div className="flex flex-wrap gap-2">
              <Button variant="secondary" size="sm" isLoading={busy === "check"} disabled={!!busy} onClick={() => run("check", async () => ((await syncApprovals()) ? "An answer arrived." : "No final answer yet."))}>Check now</Button>
              {track.link && <Button variant="secondary" size="sm" disabled={!!busy} onClick={() => run("copy", async () => { await navigator.clipboard.writeText((await invoke<Progress>("approval_progress", { applicationId })).track?.link ?? ""); return "Link copied. It opens only with the approver's own code."; })}>Copy link</Button>}
              <Button variant="ghost" size="sm" isLoading={busy === "resend"} disabled={!!busy} onClick={() => run("resend", async () => posted(await invoke("approval_resend", { applicationId })))}>Send again</Button>
              <Button variant="ghost" size="sm" disabled={!!busy} onClick={() => run("withdraw", async () => { await invoke("approval_withdraw", { applicationId }); return "Withdrawn. The link no longer opens."; })}>Withdraw</Button>
            </div>
          ) : waiting && (progress.chain.length === 0 ? (
            <p className="text-body-sm text-ink-700">No approver is set for this department. <button className="underline" onClick={() => navigate("/settings?tab=approvals")}>Add one</button>.</p>
          ) : (
            <div className="space-y-3">
              <p className="text-body-sm text-ink-700">Goes to {progress.chain.map((p) => p.name).join(", then ")}.</p>
              <Input label="Note for the approver (optional)" value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} />
              <Button isLoading={busy === "send"} disabled={!!busy} onClick={() => run("send", async () => posted(await invoke("approval_send", { applicationId, note })))}>Send for approval</Button>
            </div>
          ))}
          {waiting && !open && (
            <details>
              <summary className="text-body-sm text-ink-700 cursor-pointer">Got the answer another way?</summary>
              <div className="space-y-3 mt-3">
                <Input label="Who answered" value={from} onChange={(e) => setFrom(e.target.value)} />
                <Input label="How it reached you" placeholder="Phone call, signed note…" value={how} maxLength={500} onChange={(e) => setHow(e.target.value)} />
                <div className="flex flex-wrap gap-2">
                  <Button variant="secondary" size="sm" disabled={!!busy || !from.trim() || !how.trim()} onClick={() => record("Approved")}>Record approved</Button>
                  <Button variant="secondary" size="sm" disabled={!!busy || !from.trim() || !how.trim()} onClick={() => record("Rejected")}>Record rejected</Button>
                </div>
              </div>
            </details>
          )}
        </>
      )}
    </section>
  );
}
