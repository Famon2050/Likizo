import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PlugZap, Send } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice, Skeleton } from "../ui/States";

const DEFAULTS: Record<string, string> = {
  smtp_host: "", smtp_port: "587", smtp_encryption: "starttls", smtp_user: "", smtp_pass: "", smtp_from_name: "", smtp_from_email: "",
};
const PORTS: Record<string, string> = { starttls: "587", ssl: "465", none: "25" };
const isEmail = (v: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v.trim());

/** The outgoing mail server, with its two tests. */
export function MailServerForm({ onSaved }: { onSaved: () => void }) {
  const [values, setValues] = useState(DEFAULTS);
  const [saved, setSaved] = useState(DEFAULTS);
  const [hints, setHints] = useState({ org: "", reports: "" });
  const [password, setPassword] = useState("");
  const [testTo, setTestTo] = useState("");
  const [busy, setBusy] = useState("");
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  const [ready, setReady] = useState(false);
  // keys the database already holds, so that shown defaults get written once
  const stored = useRef(new Set<string>());

  const load = useCallback(async () => {
    const rows = await invoke<{ key: string; value: string }[]>("get_settings");
    const map = { ...DEFAULTS };
    let org = "", reports = "";
    for (const { key, value } of rows) {
      if (key in DEFAULTS) map[key] = value;
      if (key === "org_name") org = value;
      if (key === "report_email") reports = value;
    }
    stored.current = new Set(rows.map((r) => r.key));
    setValues(map); setSaved(map); setHints({ org, reports }); setReady(true);
  }, []);
  useEffect(() => { load().catch((e) => { setResult({ ok: false, text: String(e) }); setReady(true); }); }, [load]);

  const dirty = Object.keys(DEFAULTS).some((k) => values[k] !== saved[k]);
  const set = (key: string, value: string) => { setResult(null); setValues((p) => ({ ...p, [key]: value })); };
  const security = (value: string) => {
    setResult(null);
    setValues((p) => {
      const usual = Object.values(PORTS).includes(p.smtp_port) || !p.smtp_port.trim();
      return { ...p, smtp_encryption: value, smtp_port: usual ? PORTS[value] : p.smtp_port };
    });
  };
  const serverChanged = Boolean(saved.smtp_host) && ["smtp_host", "smtp_port", "smtp_encryption"].some((k) => values[k] !== saved[k]);

  const persist = async () => {
    if (values.smtp_port.trim() && !/^\d+$/.test(values.smtp_port.trim())) throw "The port must be a number.";
    if (values.smtp_from_email.trim() && !isEmail(values.smtp_from_email)) throw `"${values.smtp_from_email}" is not a valid email address.`;
    const changed = Object.keys(DEFAULTS)
      .filter((key) => values[key] !== saved[key] || !stored.current.has(key))
      .map((key) => ({ key, value: values[key] }));
    await invoke("save_settings", { settings: changed, password: password || null });
    setPassword("");
    await load();
    onSaved();
  };
  const run = async (name: string, action: () => Promise<string>) => {
    setBusy(name); setResult(null);
    try { if (dirty) await persist(); setResult({ ok: true, text: await action() }); }
    catch (e) { setResult({ ok: false, text: String(e) }); }
    setBusy("");
  };
  const target = (testTo || hints.reports || values.smtp_from_email || values.smtp_user).trim();

  if (!ready) return <Skeleton label="Loading the mail server" blocks={["h-64"]} />;
  return (
    <section className="card p-5 space-y-4" aria-labelledby="smtp-heading">
      <div>
        <h2 id="smtp-heading" className="text-h3 font-bold text-ink-900">Sending mail</h2>
        <p className="text-body-sm text-ink-500">Likizo sends through your own mail server. Gmail and Microsoft 365 need an app password.</p>
      </div>
      <div className="grid grid-cols-3 gap-3">
        <div className="col-span-2"><Input label="SMTP server" placeholder="smtp.gmail.com" value={values.smtp_host} onChange={(e) => set("smtp_host", e.target.value)} /></div>
        <Input label="Port" inputMode="numeric" value={values.smtp_port} onChange={(e) => set("smtp_port", e.target.value)} />
      </div>
      <div className="flex flex-col gap-1.5">
        <label htmlFor="smtp-security" className="text-label text-ink-700 font-medium">Security</label>
        <select id="smtp-security" className="input" value={values.smtp_encryption} onChange={(e) => security(e.target.value)}>
          <option value="starttls">STARTTLS (port 587, most providers)</option>
          <option value="ssl">SSL / TLS (port 465)</option>
          <option value="none">None (port 25, internal relay only)</option>
        </select>
      </div>
      <Input label="Username" autoComplete="off" value={values.smtp_user} onChange={(e) => set("smtp_user", e.target.value)} />
      <Input label="App password" type="password" autoComplete="new-password" helperText="Stored only in the encrypted database and never shown again." value={values.smtp_pass} onChange={(e) => set("smtp_pass", e.target.value)} />
      <div className="grid grid-cols-2 gap-3">
        <Input label="From name" placeholder={hints.org || "Company HR"} value={values.smtp_from_name} onChange={(e) => set("smtp_from_name", e.target.value)} />
        <Input label="From email" type="email" placeholder={values.smtp_user || "hr@company.com"} value={values.smtp_from_email} onChange={(e) => set("smtp_from_email", e.target.value)} />
      </div>
      {serverChanged && <Input label="Your Likizo password" type="password" autoComplete="current-password" helperText="Needed to change the mail server once account recovery is set up." value={password} onChange={(e) => setPassword(e.target.value)} />}
      <div className="pt-3 border-t border-ink-200 space-y-3">
        <Input label="Send a test email to" type="email" placeholder={target || "you@company.com"} value={testTo} onChange={(e) => setTestTo(e.target.value)} />
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => run("save", async () => "Mail server saved.")} isLoading={busy === "save"} disabled={!dirty || busy !== ""}>Save server</Button>
          <Button variant="secondary" isLoading={busy === "connect"} disabled={!values.smtp_host.trim() || busy !== ""}
            onClick={() => run("connect", async () => { await invoke("test_smtp_connection"); return "Connected to the mail server and signed in."; })}>
            <PlugZap className="w-4 h-4" /> Test connection
          </Button>
          <Button variant="secondary" isLoading={busy === "send"} disabled={!values.smtp_host.trim() || busy !== ""}
            onClick={() => run("send", async () => {
              if (!isEmail(target)) throw "Enter the address that should receive the test email.";
              await invoke("send_test_email", { to: target });
              return `Test email sent to ${target}. Check that inbox and its spam folder.`;
            })}>
            <Send className="w-4 h-4" /> Send test email
          </Button>
        </div>
        {result && (result.ok ? <Notice kind="ok">{result.text}</Notice> : <LoadError message={result.text} />)}
      </div>
    </section>
  );
}
