import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice } from "../ui/States";
import { MailServerForm } from "./MailServerForm";
import { PROVIDER_NAME, type MessageSetup, type Provider, type Suite, plural } from "../../lib/messaging";

interface Account { balance: { sms_credits: number; balance_tzs: number } | null; senders: string[] }
type Option = keyof MessageSetup["options"];

const OPTIONS: Record<Option, [string, string]> = {
  sendAutomatically: ["Send leave messages at once", "Otherwise they wait in the outbox until you press Send waiting."],
  smsOnDecision: ["Text people about decisions", "An SMS as well as the email when leave is approved, rejected or cancelled."],
  reminders: ["Return reminders", "Reminds people two days before they report back, and tells you when someone has not."],
};

function Automatic({ keys, setup, onChanged }: { keys: Option[]; setup: MessageSetup; onChanged: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const change = async (key: Option, value: boolean) => {
    setBusy(true); setError("");
    try { await invoke("save_message_options", { options: { ...setup.options, [key]: value } }); onChanged(); } catch (e) { setError(String(e)); }
    setBusy(false);
  };
  return (
    <section className="card p-5 space-y-4">
      <h2 className="text-h3 font-bold text-ink-900">Automatic messages</h2>
      {error && <LoadError message={error} />}
      {keys.map((key) => (
        <label key={key} className="flex items-start gap-3 cursor-pointer">
          <input type="checkbox" className="mt-1" checked={setup.options[key]} disabled={busy} onChange={(e) => change(key, e.target.checked)} />
          <span><span className="block text-body font-medium text-ink-900">{OPTIONS[key][0]}</span><span className="block text-body-sm text-ink-500">{OPTIONS[key][1]}</span></span>
        </label>
      ))}
    </section>
  );
}

function Signature({ suite, saved, onSaved }: { suite: Suite; saved: string; onSaved: (value: string) => void }) {
  const [value, setValue] = useState(saved);
  const [error, setError] = useState("");
  const [done, setDone] = useState(false);
  useEffect(() => setValue(saved), [saved]);
  const save = async () => {
    setError(""); setDone(false);
    try { await invoke("save_settings", { settings: [{ key: `${suite}_signature`, value }], password: null }); onSaved(value); setDone(true); } catch (e) { setError(String(e)); }
  };
  return (
    <section className="card p-5 space-y-3">
      <label htmlFor="signature" className="block text-h3 font-bold text-ink-900">Signature</label>
      <p className="text-body-sm text-ink-500">Added to the end of every new {suite === "email" ? "email" : "SMS"} you write here. Leave empty for none.</p>
      <textarea id="signature" className={`input py-2 ${suite === "email" ? "h-24" : "h-16"}`} maxLength={suite === "email" ? 600 : 160} value={value} onChange={(e) => { setValue(e.target.value); setDone(false); }} />
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">Signature saved.</Notice>}
      <Button variant="secondary" onClick={save} disabled={value === saved}>Save signature</Button>
    </section>
  );
}

function InboxServer() {
  const [server, setServer] = useState({ host: "", port: "", usual: "" });
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState(false);
  const load = useCallback(() => { invoke<typeof server>("get_inbox_server").then(setServer).catch((e) => setError(String(e))); }, []);
  useEffect(load, [load]);
  return (
    <form className="card p-5 space-y-3" onSubmit={async (e) => {
      e.preventDefault(); setError(""); setDone(false);
      try { await invoke("save_inbox_server", { host: server.host, port: server.port, password }); setPassword(""); setDone(true); load(); } catch (err) { setError(String(err)); }
    }}>
      <h2 className="text-h3 font-bold text-ink-900">Reading mail</h2>
      <p className="text-body-sm text-ink-500">The inbox uses the same username and app password as sending. Leave the server empty to use {server.usual || "the one that matches your sending server"}.</p>
      <div className="grid grid-cols-3 gap-3">
        <div className="col-span-2"><Input label="IMAP server" placeholder={server.usual} value={server.host} onChange={(e) => setServer({ ...server, host: e.target.value })} /></div>
        <Input label="Port" inputMode="numeric" placeholder="993" value={server.port} onChange={(e) => setServer({ ...server, port: e.target.value })} />
      </div>
      <Input label="Your Likizo password" type="password" autoComplete="current-password" helperText="Needed because your mail password is sent to this server." value={password} onChange={(e) => setPassword(e.target.value)} required />
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">Inbox server saved.</Notice>}
      <Button type="submit" variant="secondary">Save inbox server</Button>
    </form>
  );
}

const HELP: Record<Provider, string> = {
  wesend: "Create it in WeSendSMS with messages:write, messages:read and account:read.",
  swalasms: "Create it in SwalaSMS, with a daily message limit. A sandbox key (swl_test_…) sends nothing and always reports delivered.",
};

function SmsAccount({ provider, setup, onChanged }: { provider: Provider; setup: MessageSetup; onChanged: () => void }) {
  const saved = setup.sms[provider];
  const name = PROVIDER_NAME[provider];
  const [token, setToken] = useState("");
  const [sender, setSender] = useState(saved.sender);
  const [account, setAccount] = useState<Account | null>(null);
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const [busy, setBusy] = useState("");
  useEffect(() => setSender(saved.sender), [saved.sender]);

  const run = async (label: string, action: () => Promise<string>) => {
    setBusy(label); setError(""); setDone("");
    try { setDone(await action()); } catch (e) { setError(String(e)); }
    onChanged();
    setBusy("");
  };
  const connect = () => run("connect", async () => {
    await invoke("save_sms_setup", { provider, token, sender });
    setToken("");
    const found = await invoke<Account>("get_sms_account", { provider });
    setAccount(found);
    return found.senders.length ? `Connected. ${plural(found.senders.length, "approved sender")} found.` : `Connected, but this account has no approved sender name yet. Ask ${name} to approve one.`;
  });
  const choose = (value: string) => run("sender", async () => {
    setSender(value);
    await invoke("save_sms_setup", { provider, token: "", sender: value });
    return value ? `Texts through ${name} will be sent as ${value}.` : "No sender chosen.";
  });
  const remove = () => run("remove", async () => { await invoke("remove_sms_token", { provider }); setAccount(null); return "The key was removed."; });

  return (
    <section className="card p-5 space-y-3" aria-label={`${name} account`}>
      <h2 className="text-h3 font-bold text-ink-900">{name}{setup.sms.provider === provider && <span className="ml-2 text-body-sm font-medium text-success-500">in use</span>}</h2>
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      <Input label={`${name} API key`} type="password" autoComplete="off" placeholder={saved.hasToken ? "Saved. Type to replace it" : "Paste your key"} value={token} onChange={(e) => setToken(e.target.value)} helperText={HELP[provider]} />
      {account && account.senders.length > 0 ? (
        <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Send as
          <select className="input" value={sender} onChange={(e) => choose(e.target.value)}>
            <option value="">Choose a sender</option>
            {account.senders.map((s) => <option key={s}>{s}</option>)}
          </select>
        </label>
      ) : <p className="text-body-sm text-ink-700">{saved.sender ? `Sending as ${saved.sender}.` : "Connect to choose your sender name."}</p>}
      {account?.balance && <p className="text-body-sm text-ink-700">Balance: {account.balance.sms_credits.toLocaleString()} SMS credits</p>}
      <div className="flex gap-2">
        <Button onClick={connect} isLoading={busy === "connect"} disabled={busy !== "" || (!token && !saved.hasToken)}>{token ? "Save and connect" : "Check connection"}</Button>
        {saved.hasToken && <Button variant="ghost" onClick={remove} disabled={busy !== ""}>Remove key</Button>}
      </div>
    </section>
  );
}

export function SuiteSettings({ suite, setup, signature, onSignature, onChanged }: {
  suite: Suite; setup: MessageSetup; signature: string; onSignature: (v: string) => void; onChanged: () => void;
}) {
  return (
    <div className="grid grid-cols-2 gap-4 items-start">
      <div className="space-y-4">
        {suite === "email" ? <MailServerForm onSaved={onChanged} /> : (Object.keys(PROVIDER_NAME) as Provider[]).map((p) => <SmsAccount key={p} provider={p} setup={setup} onChanged={onChanged} />)}
        {suite === "email" && <InboxServer />}
      </div>
      <div className="space-y-4">
        <Automatic keys={suite === "email" ? ["sendAutomatically", "reminders"] : ["smsOnDecision", "reminders", "sendAutomatically"]} setup={setup} onChanged={onChanged} />
        <Signature suite={suite} saved={signature} onSaved={onSignature} />
      </div>
    </div>
  );
}
