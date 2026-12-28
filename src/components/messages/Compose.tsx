import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Send } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";
import { LoadError } from "../ui/States";
import { type Draft, type MessageSetup, plural, smsParts, usableByHand, PROVIDER_NAME } from "../../lib/messaging";

interface Employee { id: string; full_name: string }
interface Preview {
  people: number; emailCount: number; smsCount: number; noEmail: string[]; noPhone: string[];
  sampleSubject: string; sampleEmail: string; sampleSms: string; otherLanguages: string;
}
interface Quote { recipient_count: number; segments: number; sms_units: number; cost_tzs: number }

const names = (list: string[]) => (list.length <= 4 ? list.join(", ") : `${list.slice(0, 4).join(", ")} and ${list.length - 4} more`);

export function Compose({ draft, setDraft, setup, signature, onQueued, toName }: { toName?: string; draft: Draft; setDraft: (d: Draft) => void; setup: MessageSetup; signature: string; onQueued: (text: string) => void }) {
  // the signature is added on the way out, so the box only holds what was typed
  const signed = (): Draft => !signature.trim() ? draft : draft.email
    ? { ...draft, body: `${draft.body.trimEnd()}\n\n${signature.trim()}` }
    : { ...draft, smsBody: `${draft.smsBody.trimEnd()}\n${signature.trim()}` };
  const [employees, setEmployees] = useState<Employee[]>([]);
  const [templates, setTemplates] = useState<{ id: string; name: string; subject: string; body_text: string }[]>([]);
  const [find, setFind] = useState("");
  const [preview, setPreview] = useState<Preview | null>(null);
  const [quote, setQuote] = useState<Quote | string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const smsReady = setup.sms[setup.sms.provider].hasToken && setup.sms[setup.sms.provider].sender !== "";

  useEffect(() => { invoke<Employee[]>("get_employees").then(setEmployees).catch((e) => setError(String(e))); }, []);

  useEffect(() => {
    invoke<typeof templates>("get_email_templates")
      .then((all) => setTemplates(all.filter((t) => t.name.startsWith("SMS: ") === draft.sms && usableByHand(t.subject + t.body_text))))
      .catch(() => setTemplates([]));
  }, [draft.sms]);
  const fromTemplate = (id: string) => {
    const t = templates.find((x) => x.id === id);
    if (!t) return;
    // a template written as HTML goes into the box as plain words
    const text = /<[a-z]/i.test(t.body_text) ? new DOMParser().parseFromString(t.body_text.replace(/<\/(p|div|li|h\d)>|<br\s*\/?>/gi, "$&\n"), "text/html").body.textContent?.trim() ?? "" : t.body_text;
    change(draft.sms ? { smsBody: text } : { subject: t.subject, body: text });
  };

  const change = (patch: Partial<Draft>) => { setError(""); setDraft({ ...draft, ...patch }); };
  const audience = (patch: Partial<Draft["audience"]>) => change({ audience: { ...draft.audience, ...patch } });
  const togglePerson = (id: string) => {
    const ids = draft.audience.employeeIds;
    audience({ employeeIds: ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id] });
  };

  const review = async () => {
    setError("");
    if (draft.email && (!draft.subject.trim() || !draft.body.trim())) return setError("Write a subject and a message for the email.");
    if (draft.sms && !draft.smsBody.trim()) return setError("Write the SMS text.");
    setBusy(true);
    try {
      const p = await invoke<Preview>("preview_message", { draft: signed() });
      setPreview(p);
      setQuote(null);
      if (draft.sms && p.smsCount > 0) invoke<Quote>("quote_message", { draft: signed() }).then(setQuote).catch((e) => setQuote(String(e)));
    } catch (e) { setError(String(e)); }
    setBusy(false);
  };

  const send = async () => {
    setBusy(true);
    try {
      const q = await invoke<{ emails: number; texts: number }>("compose_message", { draft: signed() });
      setPreview(null);
      const what = [q.emails ? plural(q.emails, "email") : "", q.texts ? `${q.texts} SMS` : ""].filter(Boolean).join(" and ");
      // from here the message is in the outbox, so a sending problem is reported there, not as a failed draft
      try {
        const report = await invoke<{ errors: string[] }>("send_outbox", { applicationId: null, automatic: false });
        onQueued(report.errors.length ? `${what} put in the outbox. Not everything could go yet: ${report.errors.join(" ")}` : `${what} put in the outbox and sending started. Check the status below.`);
      } catch (e) {
        onQueued(`${what} put in the outbox, but sending failed: ${String(e)}`);
      }
    } catch (e) { setError(String(e)); setPreview(null); }
    setBusy(false);
  };

  const choice = (id: Draft["audience"]["kind"], label: string) => (
    <label className="flex items-center gap-2 text-body text-ink-900 cursor-pointer">
      <input type="radio" name="audience" checked={draft.audience.kind === id} onChange={() => audience({ kind: id })} /> {label}
    </label>
  );
  const shown = employees.filter((e) => e.full_name.toLowerCase().includes(find.trim().toLowerCase()));

  return (
    <div className={`grid gap-4 items-start ${toName ? "" : "grid-cols-[18rem_1fr]"}`}>
      {!toName && <section className="card p-5 space-y-3" aria-labelledby="to-heading">
        <h2 id="to-heading" className="text-h3 font-bold text-ink-900">To</h2>
        {choice("everyone", "All active employees")}
        {choice("department", "One department")}
        {draft.audience.kind === "department" && (
          <select className="input" aria-label="Department" value={draft.audience.department} onChange={(e) => audience({ department: e.target.value })}>
            <option value="">{setup.departments.length ? "Choose a department" : "No departments recorded"}</option>
            {setup.departments.map((d) => <option key={d}>{d}</option>)}
          </select>
        )}
        {choice("people", "Chosen people")}
        {draft.audience.kind === "people" && (
          <div className="space-y-2">
            <input className="input" aria-label="Find a person" placeholder="Find a person" value={find} onChange={(e) => setFind(e.target.value)} />
            <div className="max-h-52 overflow-y-auto space-y-1 pr-1">
              {shown.map((e) => (
                <label key={e.id} className="flex items-center gap-2 text-body-sm text-ink-900 cursor-pointer">
                  <input type="checkbox" checked={draft.audience.employeeIds.includes(e.id)} onChange={() => togglePerson(e.id)} /> {e.full_name}
                </label>
              ))}
              {shown.length === 0 && <p className="text-body-sm text-ink-500">Nobody by that name.</p>}
            </div>
            <p className="text-body-sm text-ink-500">{plural(draft.audience.employeeIds.length, "person", "people")} chosen</p>
          </div>
        )}
      </section>}

      <section className="card p-4 space-y-3" aria-label="Message">
        {toName && <p className="text-body text-ink-900">To <strong>{toName}</strong></p>}
        {error && <LoadError message={error} />}
        {templates.length > 0 && (
          <label className="flex items-center gap-3 text-label font-medium text-ink-700">
            Start from a template
            <select className="input max-w-72" value="" onChange={(e) => fromTemplate(e.target.value)}>
              <option value="">Choose one</option>
              {templates.map((t) => <option key={t.id} value={t.id}>{t.name.replace("SMS: ", "")}</option>)}
            </select>
          </label>
        )}
        {draft.sms && !smsReady && <p className="text-body-sm text-warning-500">Add your {PROVIDER_NAME[setup.sms.provider]} key and sender under Settings before sending.</p>}
        {draft.email && (
          <div className="space-y-3">
            <Input label="Email subject" value={draft.subject} onChange={(e) => change({ subject: e.target.value })} />
            <div className="flex flex-col gap-1.5">
              <label htmlFor="email-body" className="text-label font-medium text-ink-700">Email message</label>
              <textarea id="email-body" className="input h-40 py-2" value={draft.body} onChange={(e) => change({ body: e.target.value })} />
            </div>
          </div>
        )}
        {draft.sms && (
          <div className="flex flex-col gap-1.5">
            <label htmlFor="sms-body" className="text-label font-medium text-ink-700">SMS text</label>
            <textarea id="sms-body" className="input h-28 py-2" maxLength={4020} value={draft.smsBody} onChange={(e) => change({ smsBody: e.target.value })} />
            <p className="text-body-sm text-ink-500">{signed().smsBody.length} characters{signature.trim() ? " with your signature" : ""}, {plural(smsParts(signed().smsBody), "part")} per person</p>
          </div>
        )}
        <div className="flex items-center justify-between gap-3">
          <p className="text-body-sm text-ink-500">Type {"{{employee_name}}"} to put each person’s name in.{signature.trim() ? " Your signature is added at the end." : ""}</p>
          <Button onClick={review} isLoading={busy}><Send className="w-4 h-4" /> Review and send</Button>
        </div>
      </section>

      {preview && (
        <Modal label="Review message" onClose={() => setPreview(null)}>
          <div className="bg-white rounded-2xl shadow-e3 w-full max-w-xl p-6 space-y-4">
            <h2 className="text-h2 font-bold text-ink-900">Send this message?</h2>
            {preview.otherLanguages && <p className="text-body-sm text-ink-700">Some of them read another language ({preview.otherLanguages}). A message you write yourself is sent as written, to everyone.</p>}
            {draft.email && <p className="text-body text-ink-900">Email to {plural(preview.emailCount, "person", "people")}{preview.noEmail.length > 0 && <span className="text-warning-500">. No email address: {names(preview.noEmail)}</span>}</p>}
            {draft.sms && <p className="text-body text-ink-900">SMS to {plural(preview.smsCount, "person", "people")}{preview.noPhone.length > 0 && <span className="text-warning-500">. No Tanzanian mobile number: {names(preview.noPhone)}</span>}</p>}
            {draft.sms && preview.smsCount > 0 && (
              <p className="text-body-sm text-ink-700" role="status">
                {quote === null ? "Working out the cost…" : typeof quote === "string" ? `No price available: ${quote}` : `${PROVIDER_NAME[setup.sms.provider]}: ${quote.cost_tzs > 0 ? `TZS ${quote.cost_tzs.toLocaleString()} for ` : "about "}${plural(quote.sms_units, "SMS unit")}${draft.smsBody.includes("{{") ? " (estimate, as names differ in length)" : ""}.`}
              </p>
            )}
            {draft.email && preview.emailCount > 0 && (
              <div>
                <p className="text-label text-ink-500">{preview.sampleSubject}</p>
                <iframe title="Email preview" sandbox="" srcDoc={preview.sampleEmail} className="w-full h-32 bg-white rounded-lg border border-ink-200" />
              </div>
            )}
            {draft.sms && preview.smsCount > 0 && <p className="rounded-lg bg-ink-100 p-3 text-body-sm text-ink-900 whitespace-pre-wrap">{preview.sampleSms}</p>}
            <div className="flex justify-end gap-3">
              <Button variant="ghost" onClick={() => setPreview(null)}>Keep editing</Button>
              <Button onClick={send} isLoading={busy} disabled={(draft.email ? preview.emailCount : 0) + (draft.sms ? preview.smsCount : 0) === 0}>Send now</Button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
