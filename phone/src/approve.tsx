import { StrictMode, useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/plus-jakarta-sans";
import "./style.css";
import "./approve.css";

const SERVER = "https://bzaacwhmhobrhmyrdvfi.supabase.co/functions/v1/approve";

interface Opened { organisation: string; name: string; hasPassword: boolean; knownDevice: boolean; channels: { channel: "email" | "sms"; to: string }[] }
interface Card { employee: string; code?: string; job?: string; department?: string; type: string; start: string; end: string; back?: string; days: number; balance?: number; reason?: string; reference: string; note?: string }
interface Earlier { name: string; role: string; decision: string; note: string; at: string }
interface Inside { session: string; card: Card; earlier: Earlier[]; step: number; steps: number }

class Closed extends Error {}
async function ask<T>(body: object): Promise<T> {
  const res = await fetch(SERVER, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => { throw new Error("No internet. Try again."); });
  const got = await res.json().catch(() => ({}));
  if (!res.ok) throw new (res.status === 404 || res.status === 410 ? Closed : Error)(got.error || "The server had a problem.");
  return got as T;
}

// the device is remembered so that a code is not needed every time on the same phone or computer
const remembered = () => { try { return localStorage.getItem("likizo-approver") ?? ""; } catch { return ""; } };
const remember = (v: string) => { try { localStorage.setItem("likizo-approver", v); } catch { /* a code will be asked for next time */ } };
const day = (d: string) => new Date(`${d}T00:00:00`).toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short", year: "numeric" });

function Page({ title, children }: { title?: string; children: ReactNode }) {
  return <main className="approval">{title && <p className="from">{title}</p>}{children}</main>;
}

function SignIn({ token, opened, onIn }: { token: string; opened: Opened; onIn: (i: Inside) => void }) {
  const [reset, setReset] = useState(false);
  const creating = !opened.hasPassword || reset;
  const needsCode = creating || !opened.knownDevice;
  const [sentTo, setSentTo] = useState("");
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (action: () => Promise<void>) => {
    setBusy(true); setError("");
    try { await action(); } catch (e) { setError((e as Error).message); }
    setBusy(false);
  };
  const send = (channel: string, to: string) => run(async () => { await ask({ action: "code", token, channel }); setSentTo(to); });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (creating && password !== again) return setError("The two passwords do not match.");
    run(async () => {
      const got = await ask<Inside & { device: string }>({ action: "enter", token, password, code, reset, device: remembered() });
      remember(got.device);
      onIn(got);
    });
  };

  return (
    <Page title={opened.organisation}>
      <h1>Hello, {opened.name}</h1>
      <p>{creating ? "A leave request is waiting for you. First, prove it is you and choose an approval password." : "A leave request is waiting for your decision."}</p>
      {needsCode && (
        <div className="stack">
          {opened.channels.map((c) => <button key={c.channel} type="button" className={sentTo ? "quiet" : ""} disabled={busy} onClick={() => send(c.channel, c.to)}>{sentTo === c.to ? "Send a new code" : `Send my code to ${c.to}`}</button>)}
          {sentTo && <p role="status">A code was sent to {sentTo}. It works for 5 minutes.</p>}
        </div>
      )}
      <form className="stack" onSubmit={submit}>
        {needsCode && <label>6-digit code<input inputMode="numeric" autoComplete="one-time-code" pattern="\d{6}" maxLength={6} required value={code} onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))} /></label>}
        <label>{creating ? "Choose an approval password" : "Your approval password"}<input type="password" autoComplete={creating ? "new-password" : "current-password"} required minLength={creating ? 10 : 1} value={password} onChange={(e) => setPassword(e.target.value)} /></label>
        {creating && <label>Type it again<input type="password" autoComplete="new-password" required value={again} onChange={(e) => setAgain(e.target.value)} /></label>}
        {creating && <p>At least 10 characters. Do not share it, not even with the person who sent the request.</p>}
        {error && <p className="error" role="alert">{error}</p>}
        <button disabled={busy}>{busy ? "Checking…" : "Open the request"}</button>
      </form>
      {opened.hasPassword && !reset && <button className="link" onClick={() => { setReset(true); setError(""); setPassword(""); }}>I forgot my password</button>}
    </Page>
  );
}

const WORD: Record<string, string> = { approved: "Approved", pending: "Pending", rejected: "Rejected" };

function Request({ token, organisation, inside, onDone, onExpired }: { token: string; organisation: string; inside: Inside; onDone: (d: string) => void; onExpired: () => void }) {
  const { card } = inside;
  const [note, setNote] = useState("");
  const [chosen, setChosen] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const decide = async () => {
    setBusy(true); setError("");
    try { await ask({ action: "answer", token, session: inside.session, decision: chosen, note }); onDone(chosen); }
    catch (e) { const message = (e as Error).message; if (message.includes("sign in")) onExpired(); else setError(message); setBusy(false); }
  };
  const rows: [string, string | undefined][] = [
    ["Leave", card.type], ["First day away", day(card.start)], ["Last day away", day(card.end)], ["Back at work", card.back && day(card.back)],
    ["Days counted", String(card.days)], ["Days available", card.balance === undefined ? undefined : String(card.balance)], ["Reason", card.reason], ["Reference", card.reference],
  ];
  return (
    <Page title={organisation}>
      <article className="leave">
        <h1>{card.employee}</h1>
        <p>{[card.job, card.department, card.code].filter(Boolean).join(", ")}</p>
        <dl>{rows.filter(([, v]) => v).map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
        {card.note && <p className="said">From HR: {card.note}</p>}
        {inside.earlier.map((a, i) => <p key={i} className="said">{WORD[a.decision]} by {a.name}{a.role && `, ${a.role}`}{a.note && `: ${a.note}`}</p>)}
        {inside.steps > 1 && <p>You are approver {inside.step + 1} of {inside.steps}.</p>}
      </article>
      <label>Note (optional)<textarea rows={2} maxLength={500} value={note} onChange={(e) => setNote(e.target.value)} /></label>
      {error && <p className="error" role="alert">{error}</p>}
      {chosen ? (
        <div className="stack">
          <p role="status">Send <strong>{WORD[chosen]}</strong>? {chosen === "pending" ? "You can still decide later from the same link." : "This cannot be changed afterwards."}</p>
          <button disabled={busy} onClick={decide}>Yes, send it</button>
          <button className="quiet" disabled={busy} onClick={() => setChosen("")}>Back</button>
        </div>
      ) : (
        <div className="verdict">
          <button className="yes" onClick={() => setChosen("approved")}>Approve</button>
          <button className="wait" onClick={() => setChosen("pending")}>Pending</button>
          <button className="no" onClick={() => setChosen("rejected")}>Reject</button>
        </div>
      )}
    </Page>
  );
}

function Approval() {
  const [token] = useState(() => location.hash.slice(1));
  const [opened, setOpened] = useState<Opened | null>(null);
  const [inside, setInside] = useState<Inside | null>(null);
  const [done, setDone] = useState("");
  const [closed, setClosed] = useState("");
  const [error, setError] = useState("");

  const look = useCallback(() => {
    setError(""); setInside(null);
    ask<Opened>({ action: "open", token, device: remembered() }).then(setOpened).catch((e: Error) => (e instanceof Closed ? setClosed(e.message) : setError(e.message)));
  }, [token]);
  useEffect(() => { if (token) look(); else setClosed("Open the link exactly as it was sent to you."); }, [token, look]);

  if (closed) return <Page><h1>Nothing to do here</h1><p>{closed}</p></Page>;
  if (done) return <Page><div className="tick">✓</div><h1>{WORD[done]}</h1><p role="status">Your answer was recorded. You can close this page.</p></Page>;
  if (error) return <Page><p className="error" role="alert">{error}</p><button onClick={look}>Try again</button></Page>;
  if (!opened) return <Page><p>Opening…</p></Page>;
  if (!inside) return <SignIn token={token} opened={opened} onIn={setInside} />;
  return <Request token={token} organisation={opened.organisation} inside={inside} onDone={setDone} onExpired={look} />;
}

// a different link pasted into the same tab starts afresh
addEventListener("hashchange", () => location.reload());
createRoot(document.getElementById("root")!).render(<StrictMode><Approval /></StrictMode>);
