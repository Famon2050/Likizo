import { useCallback, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import { Check, Copy, Download, Image as ImageIcon, MessageCircle, Printer, Sparkles } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice, Skeleton } from "../ui/States";
import { FileViewer } from "../share/FileViewer";
import { headerPicture, poster } from "../../lib/poster";
import type { GoogleStatus, Mapping } from "../../lib/google";

const FIELDS: { key: keyof Mapping; label: string }[] = [
  { key: "email", label: "Email address" },
  { key: "staffNo", label: "Staff number" },
  { key: "leaveType", label: "Leave type" },
  { key: "start", label: "Start date" },
  { key: "end", label: "End date" },
  { key: "reason", label: "Reason" },
];

const TEMPLATES = [
  { id: "leave", name: "Leave request", text: "Three pages, with cover and declaration" },
  { id: "quick", name: "Emergency leave", text: "One short page for sudden leave" },
  { id: "swahili", name: "Ombi la likizo", text: "The leave request in Kiswahili" },
  { id: "cancel", name: "Change or cancel", text: "For leave already asked for" },
  { id: "return", name: "Return to work", text: "Staff say they are back" },
  { id: "details", name: "Staff details", text: "New phone, address or next of kin" },
  { id: "feedback", name: "Staff feedback", text: "Anonymous, no email collected" },
];
const FEEDS_INTAKE = ["leave", "quick", "swahili"];

function Step({ n, title, done, children }: { n: number; title: string; done: boolean; children: ReactNode }) {
  return (
    <section className="card p-5 flex gap-4" aria-label={title}>
      <span aria-hidden className={`w-9 h-9 shrink-0 rounded-full flex items-center justify-center text-body font-bold ${done ? "bg-success-500 text-white" : "bg-emerald-50 text-emerald-500"}`}>
        {done ? <Check className="w-4 h-4" /> : n}
      </span>
      <div className="min-w-0 flex-1 space-y-3">
        <h2 className="text-h3 font-bold text-ink-900">{title}{done && <span className="sr-only"> (done)</span>}</h2>
        {children}
      </div>
    </section>
  );
}

export function GooglePanel() {
  const [status, setStatus] = useState<GoogleStatus | null>(null);
  const [organisation, setOrganisation] = useState("");
  const [clientId, setClientId] = useState("");
  const [secret, setSecret] = useState("");
  const [address, setAddress] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const [busy, setBusy] = useState("");
  const [showing, setShowing] = useState(false);
  const [template, setTemplate] = useState("leave");
  const [other, setOther] = useState("");

  const load = useCallback(async () => {
    const s = await invoke<GoogleStatus>("get_google_status");
    setStatus(s);
    setClientId(s.clientId);
    const rows = await invoke<{ key: string; value: string }[]>("get_settings").catch(() => []);
    setOrganisation(rows.find((r) => r.key === "org_name")?.value ?? "");
  }, []);
  useEffect(() => { load().catch((e) => setError(String(e))); }, [load]);

  const run = async (name: string, action: () => Promise<string>) => {
    setBusy(name); setError(""); setDone("");
    try { setDone(await action()); await load(); } catch (e) { setError(String(e)); }
    setBusy("");
  };
  const copy = (text: string, note: string) => run("copy", async () => { await navigator.clipboard.writeText(text); return note; });
  const savePicture = (name: string, url: string) => run(name, async () => `Saved to ${await invoke<string>("save_picture", { name, data: url.split(",")[1] })}`);

  if (!status) return error ? <LoadError message={error} /> : <Skeleton label="Loading Google settings" />;
  const ready = status.ready;
  const builtIn = status.builtIn;
  const step = builtIn ? 0 : 1;
  const link = status.form?.link ?? "";
  const waiting = busy === "create" || busy === "connect";
  const invite = `Need leave? Fill in this short form${organisation ? ` for ${organisation}` : ""}: ${link}\nUnahitaji likizo? Jaza fomu hii fupi.`;

  return (
    <div className="space-y-4 max-w-3xl">
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}

      {!builtIn && <Step n={1} title="Your Google project" done={ready}>
        <p className="text-body-sm text-ink-700">Once only. In Google Cloud, make an OAuth client of type “Desktop app”, turn on the Google Forms API, and publish the app to production. Left in Testing, access stops after 7 days.</p>
        <div className="grid grid-cols-2 gap-3">
          <Input label="Client ID" value={clientId} onChange={(e) => setClientId(e.target.value)} placeholder="….apps.googleusercontent.com" />
          <Input label="Client secret" type="password" autoComplete="off" value={secret} onChange={(e) => setSecret(e.target.value)} placeholder={status.hasSecret ? "Saved. Type to replace it" : ""} />
        </div>
        <Button variant="secondary" isLoading={busy === "client"} disabled={busy !== "" || (clientId === status.clientId && !secret)}
          onClick={() => run("client", async () => { await invoke("save_google_client", { clientId, clientSecret: secret }); setSecret(""); return "Saved."; })}>
          Save client
        </Button>
      </Step>}

      <Step n={step + 1} title="Make a form" done={!!status.form}>
        <div className="grid grid-cols-2 gap-2" role="radiogroup" aria-label="Form template">
          {TEMPLATES.map((t) => (
            <button key={t.id} type="button" role="radio" aria-checked={template === t.id} onClick={() => { setTemplate(t.id); setOther(""); }}
              className="rounded-xl border border-ink-200 p-3 text-left hover:bg-ink-50 aria-checked:border-emerald-500 aria-checked:ring-2 aria-checked:ring-emerald-500">
              <span className="block text-body font-semibold text-ink-900">{t.name}</span>
              <span className="block text-micro text-ink-700">{t.text}</span>
            </button>
          ))}
        </div>
        <p className="text-body-sm text-ink-500">{FEEDS_INTAKE.includes(template) ? "Answers to this form arrive in Intake." : "Answers to this form are read in Google. Your leave form stays connected."}</p>
        <div className="flex flex-wrap gap-2">
          <Button disabled={!ready || busy !== ""} isLoading={busy === "create"} onClick={() => {
            const connects = FEEDS_INTAKE.includes(template);
            if (connects && status.form && !window.confirm("Make a new form and use it instead of the current one? The old form stays in your Google account.")) return;
            run("create", async () => {
              const made = await invoke<string>("create_leave_form", { template });
              setOther(connects ? "" : made);
              return connects ? "Your form is made and connected. Share it below." : "Your form is made. Copy its link here.";
            });
          }}><Sparkles className="w-4 h-4" /> Create this form</Button>
          {waiting && <Button variant="ghost" onClick={() => { invoke("google_cancel").catch(() => {}); }}>Cancel</Button>}
        </div>
        {other && (
          <div className="flex flex-wrap items-center gap-2 rounded-lg bg-ink-50 px-3 py-2">
            <span className="flex-1 min-w-0 break-all text-body-sm text-ink-700">{other}</span>
            <Button variant="secondary" size="sm" onClick={() => copy(other, "Link copied.")}><Copy className="w-4 h-4" /> Copy link</Button>
          </div>
        )}
        <p className="text-body-sm text-ink-500">{ready ? "Google opens in your browser. Choose your account and allow Likizo to manage the form it makes. It cannot see your other files." : "Finish step 1 first."}</p>

        {!builtIn && <details className="rounded-xl border border-ink-200 p-3">
          <summary className="cursor-pointer text-body font-medium text-ink-900">I already have a form</summary>
          <div className="mt-3 space-y-3">
            {!status.formsEmail ? (
              <>
                <p className="text-body-sm text-ink-700">Connect the account that owns it. This way Likizo can only read the form and its answers.</p>
                <Button variant="secondary" disabled={!ready || busy !== ""} isLoading={busy === "connect"} onClick={() => run("connect", async () => `Connected as ${await invoke<string>("connect_forms")}.`)}>Connect Google Forms</Button>
              </>
            ) : (
              <div className="flex gap-2 items-end">
                <Input label="Form address (from the edit screen)" value={address} onChange={(e) => setAddress(e.target.value)} placeholder="https://docs.google.com/forms/d/…/edit" />
                <Button variant="secondary" className="whitespace-nowrap" disabled={!address.trim() || busy !== ""} isLoading={busy === "form"} onClick={() => run("form", async () => { await invoke("set_form", { address }); setAddress(""); return "Form found. Check the matching below."; })}>Use this form</Button>
              </div>
            )}
          </div>
        </details>}
      </Step>

      <Step n={step + 2} title="Share it with staff" done={!!status.lastCheck}>
        {!status.form ? <p className="text-body-sm text-ink-500">The link, poster and message appear here once there is a form.</p> : (
          <>
            <p className="text-body text-ink-900"><strong>{status.form.title}</strong> <span className="text-body-sm text-ink-500">connected as {status.formsEmail}</span></p>
            {link && (
              <>
                <p className="rounded-lg bg-ink-50 px-3 py-2 text-body-sm text-ink-700 break-all">{link}</p>
                <div className="flex flex-wrap gap-2">
                  <Button onClick={() => copy(link, "Link copied.")}><Copy className="w-4 h-4" /> Copy link</Button>
                  <Button variant="secondary" onClick={() => copy(invite, "Message copied. Paste it in your WhatsApp group.")}><MessageCircle className="w-4 h-4" /> Copy WhatsApp message</Button>
                  <Button variant="secondary" onClick={() => setShowing(true)}><Printer className="w-4 h-4" /> Quick poster</Button>
                  <Link to="/posters" className="self-center text-body-sm font-semibold underline text-ink-700">Design your own poster</Link>
                  <Button variant="secondary" disabled={busy !== ""} onClick={() => savePicture("leave-form-header.png", headerPicture(organisation))}><ImageIcon className="w-4 h-4" /> Save header picture</Button>
                </div>
              </>
            )}
            <p className="text-body-sm text-ink-500">Before sharing, open the form in Google and check two things: under Publish, responders are “Anyone with the link” (or your organisation); and under the palette icon, add the header picture and your colour.</p>
            <details className="rounded-xl border border-ink-200 p-3">
              <summary className="cursor-pointer text-body font-medium text-ink-900">Which question fills what</summary>
              <div className="mt-3 space-y-3">
                <div className="grid grid-cols-2 gap-3">
                  {FIELDS.map((f) => (
                    <label key={f.key} className="flex flex-col gap-1.5 text-label font-medium text-ink-700">{f.label}
                      <select className="input" value={status.mapping[f.key]} onChange={(e) => setStatus({ ...status, mapping: { ...status.mapping, [f.key]: e.target.value } })}>
                        <option value="">Not asked</option>
                        {status.form!.questions.map((q) => <option key={q.id} value={q.id}>{q.title}</option>)}
                      </select>
                    </label>
                  ))}
                </div>
                <p className="text-body-sm text-ink-500">Dates must be “Date” questions. “Collect email addresses” should be “Verified” so nobody can send as someone else.</p>
                <Button disabled={busy !== ""} isLoading={busy === "map"} onClick={() => run("map", async () => { await invoke("save_form_mapping", { mapping: status.mapping }); return "Matching saved."; })}>Save matching</Button>
              </div>
            </details>
          </>
        )}
        {status.formsEmail && <Button variant="ghost" disabled={busy !== ""} onClick={() => run("disconnect", async () => { await invoke("disconnect_forms"); return "Google Forms disconnected."; })}>Disconnect Google Forms</Button>}
      </Step>

      {showing && link && (
        <FileViewer title="leave-poster.png" onClose={() => setShowing(false)} load={async () => ({ name: "leave-poster.png", data: (await poster(organisation, link)).split(",")[1] })}
          actions={<Button size="sm" onClick={async () => { setShowing(false); savePicture("leave-poster.png", await poster(organisation, link)); }}><Download className="w-4 h-4" /> Save picture</Button>} />
      )}
    </div>
  );
}
