import { useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircle2, Printer } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import type { RecoveryState } from "../../lib/setup";

const QUESTIONS = [
  "What was the name of your first school?",
  "In which town did your parents meet?",
  "What was the first job you were paid for?",
  "What did your family call you as a child?",
];

interface Props {
  recovery: RecoveryState;
  emailReady: boolean;
  onChanged: () => void;
  /** The password, when the caller already has it from a moment ago. */
  knownPassword?: string;
}

function Block({ title, done, children }: { title: string; done: boolean; children: ReactNode }) {
  return (
    <section className="rounded-xl border border-ink-200 p-4 space-y-3">
      <h3 className="text-body-lg font-semibold text-ink-900 flex items-center gap-2">
        {title} {done && <CheckCircle2 className="w-4 h-4 text-success-500" aria-label="set" />}
      </h3>
      {children}
    </section>
  );
}

export function RecoveryPanel({ recovery, emailReady, onChanged, knownPassword = "" }: Props) {
  const [typed, setTyped] = useState("");
  const password = knownPassword || typed;
  const [address, setAddress] = useState(recovery.email);
  const [code, setCode] = useState("");
  const [sent, setSent] = useState(false);
  const [question, setQuestion] = useState(recovery.question || QUESTIONS[0]);
  const [answer, setAnswer] = useState("");
  const [printed, setPrinted] = useState("");
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const run = async (name: string, action: () => Promise<void>) => {
    setBusy(name); setError(""); setNotice("");
    try {
      if (!password) throw "Type your password first.";
      await action();
      onChanged();
    } catch (err) { setError(String(err)); }
    setBusy("");
  };

  return (
    <div className="space-y-4">
      {!knownPassword && <Input label="Your password (needed to change recovery methods)" type="password" value={typed} onChange={(e) => setTyped(e.target.value)} />}
      {error && <div role="alert" className="bg-danger-50 text-danger-500 p-3 rounded-lg text-body-sm">{error}</div>}
      {notice && <div role="status" className="bg-success-50 text-success-500 p-3 rounded-lg text-body-sm">{notice}</div>}

      <Block title="Recovery email" done={recovery.emailVerified}>
        {!emailReady && <p className="text-body-sm text-warning-500">Set up email first, so a code can be sent to this address.</p>}
        <div className="flex items-end gap-2">
          <Input label="An address that is neither your personal nor your business email" type="email" value={address} onChange={(e) => setAddress(e.target.value)} />
          <Button variant="secondary" className="shrink-0" disabled={!emailReady || !address} isLoading={busy === "send"}
            onClick={() => run("send", async () => { await invoke("start_recovery_email", { password, address }); setSent(true); setNotice(`Code sent to ${address}. It expires in 15 minutes.`); })}>
            Send code
          </Button>
        </div>
        {sent && !recovery.emailVerified && (
          <div className="flex items-end gap-2">
            <Input label="6-digit code" inputMode="numeric" maxLength={6} value={code} onChange={(e) => setCode(e.target.value)} />
            <Button className="shrink-0" isLoading={busy === "confirm"} disabled={code.trim().length !== 6}
              onClick={() => run("confirm", async () => { await invoke("confirm_recovery_email", { code }); setSent(false); setNotice("Recovery email confirmed."); })}>
              Confirm
            </Button>
          </div>
        )}
      </Block>

      <Block title="Security question" done={!!recovery.question}>
        <div className="flex flex-col gap-1.5">
          <label htmlFor="rq" className="text-label text-ink-700 font-medium">Choose one or write your own</label>
          <input id="rq" list="rq-list" className="input text-body" value={question} onChange={(e) => setQuestion(e.target.value)} />
          <datalist id="rq-list">{QUESTIONS.map((q) => <option key={q} value={q} />)}</datalist>
        </div>
        <div className="flex items-end gap-2">
          <Input label="Answer" value={answer} onChange={(e) => setAnswer(e.target.value)} />
          <Button variant="secondary" className="shrink-0" isLoading={busy === "question"} disabled={!answer.trim()}
            onClick={() => run("question", async () => { await invoke("set_security_question", { password, question, answer }); setAnswer(""); setNotice("Security question saved."); })}>
            Save question
          </Button>
        </div>
        <p className="text-body-sm text-ink-500">Asked together with the printed code. It cannot reset the password on its own.</p>
      </Block>

      <Block title="Printed recovery code" done={recovery.hasPrintedCode}>
        {printed ? (
          <>
            <p className="font-mono text-h2 tracking-wider text-ink-900 select-all" data-testid="recovery-code">{printed}</p>
            <p className="text-body-sm text-warning-500">Write it down or print it now. It is shown only once and works once.</p>
            <Button variant="secondary" onClick={() => window.print()}><Printer className="w-4 h-4" /> Print</Button>
          </>
        ) : (
          <Button variant="secondary" isLoading={busy === "print"}
            onClick={() => run("print", async () => { setPrinted(await invoke<string>("new_recovery_code", { password })); })}>
            {recovery.hasPrintedCode ? "Replace the code" : "Create the code"}
          </Button>
        )}
      </Block>
    </div>
  );
}
