import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import mark from "./mark.webp";
import { fetchLatest, readCode, sayHello, sendChanges, type Link, type Leave, type Person, type Snapshot } from "./link";
import { Decision, NewLeave, type Request } from "./Forms";
import { settle, type Box, type Op } from "./outbox";
import { Scan } from "./Scan";
import { niceDay, summary, today } from "./views";
import { attempt, create, MIN_PASSWORD, phoneStore, weakPassword, type Session } from "./vault";

export const THEMES = [
  { id: "white", name: "White", dot: "#ffffff" },
  { id: "grey", name: "Grey", dot: "#5b6875" },
  { id: "cyan", name: "Cyan", dot: "#0b7a92" },
  { id: "navy", name: "Navy", dot: "#132a5e" },
  { id: "green", name: "Green", dot: "#1f6b45" },
  { id: "burgundy", name: "Burgundy", dot: "#7a1f38" },
];
const AWAY_LIMIT = 2 * 60_000;

interface Contents { link: Link; data: Snapshot; box?: Box }
interface Open { contents: Contents; session: Session }

const kept = (key: string, fallback: string) => { try { return localStorage.getItem(key) ?? fallback; } catch { return fallback; } };
const keep = (key: string, value: string) => { try { localStorage.setItem(key, value); } catch { /* not remembered */ } };
const tries = { get: () => Number(kept("likizo_tries", "0")) || 0, set: (n: number) => keep("likizo_tries", String(n)) };
const deviceName = () => (/iPhone|iPad/.test(navigator.userAgent) ? "iPhone" : /Android/.test(navigator.userAgent) ? "Android phone" : "Web browser");

/** First screen after installing: join the computer, like linking WhatsApp Web the other way round. */
function LinkUp({ onLinked }: { onLinked: (c: Contents) => void }) {
  const [step, setStep] = useState<"start" | "scan" | "waiting">("start");
  const [typed, setTyped] = useState("");
  const [error, setError] = useState("");
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);

  const join = async (link: Link) => {
    setStep("waiting"); setError("");
    try {
      await sayHello(link, deviceName());
      // the computer answers within a few seconds while its code is on screen
      for (let i = 0; i < 40 && alive.current; i++) {
        const got = await fetchLatest(link);
        if (got && !("unlinked" in got)) return onLinked({ link, data: got });
        await new Promise((r) => setTimeout(r, 2000));
      }
      throw new Error("The computer did not answer. Keep the code open on the computer and try again.");
    } catch (e) {
      if (!alive.current) return;
      setStep("start");
      setError(e instanceof TypeError || (e as Error).name === "TimeoutError" ? "No connection. Both the phone and the computer need internet to link." : (e as Error).message);
    }
  };
  const use = (text: string) => {
    const link = readCode(text);
    if (link) join(link);
    return !!link;
  };
  const submit = (e: FormEvent) => { e.preventDefault(); if (!use(typed)) setError("That is not a link code from Likizo."); };

  if (step === "scan") return <div className="gate"><h1>Scan the code</h1><Scan accept={use} onCancel={() => setStep("start")} /></div>;
  return (
    <div className="gate">
      <img src={mark} alt="" />
      <h1>Link to your computer</h1>
      {step === "waiting" ? <p role="status" className="pulse">Linking and bringing your records across…</p> : (
        <>
          <ol>
            <li>Open Likizo on your computer.</li>
            <li>Click your name, then the <b>Phone</b> tab.</li>
            <li>Click <b>Link a phone</b>, then scan the code.</li>
          </ol>
          {error && <p className="error" role="alert">{error}</p>}
          <button onClick={() => { setError(""); setStep("scan"); }}>Scan the code</button>
          <details>
            <summary>The camera does not work</summary>
            <form onSubmit={submit}>
              <label>Type or paste the code<input value={typed} onChange={(e) => setTyped(e.target.value)} autoCapitalize="off" autoCorrect="off" spellCheck={false} /></label>
              <button className="quiet">Link with this code</button>
            </form>
          </details>
        </>
      )}
    </div>
  );
}

function NewPassword({ contents, onReady }: { contents: Contents; onReady: (o: Open) => void }) {
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const problem = weakPassword(password) || (password !== again ? "The two passwords are not the same." : "");
    if (problem) return setError(problem);
    setBusy(true); setError("");
    try {
      const session = await create(password, contents, phoneStore);
      tries.set(0);
      navigator.storage?.persist?.().catch(() => {});
      onReady({ contents, session });
    } catch { setError("This phone would not keep the data. Turn off private browsing and try again."); setBusy(false); }
  };
  return (
    <form className="gate" onSubmit={submit}>
      <div className="tick" aria-hidden>✓</div>
      <h1>Linked to {contents.data.organisation || "your computer"}</h1>
      <p>Now make a password for this phone. If you forget it, erase the phone's copy and link again.</p>
      <label>New password, at least {MIN_PASSWORD} characters<input type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} autoFocus /></label>
      <label>The same password again<input type="password" autoComplete="new-password" value={again} onChange={(e) => setAgain(e.target.value)} /></label>
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy}>{busy ? "Locking your records…" : "Create password"}</button>
    </form>
  );
}

function Locked({ onOpen, onErased }: { onOpen: (o: Open) => void; onErased: () => void }) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true); setError("");
    const result = await attempt<Contents>(password, phoneStore, tries).catch(() => null);
    setBusy(false); setPassword("");
    if (!result) return setError("The phone's copy could not be read. Close Likizo and open it again.");
    if (result.ok) return onOpen(result);
    if (result.left === 0) return onErased();
    setError(`Wrong password. ${result.left} ${result.left === 1 ? "try" : "tries"} left before this phone's copy is erased.`);
  };
  const forgot = async () => {
    if (!window.confirm("Erase this phone's copy and link again? Nothing on the computer changes.")) return;
    await phoneStore.erase();
    onErased();
  };
  return (
    <form className="gate" onSubmit={submit}>
      <img src={mark} alt="" />
      <h1>Likizo is locked</h1>
      <label>Your password<input type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} autoFocus /></label>
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy || !password}>{busy ? "Checking…" : "Unlock"}</button>
      <button type="button" className="link" onClick={forgot}>I forgot my password</button>
    </form>
  );
}

function LeaveList({ title, list, data, empty, onPick }: { title: string; list: Snapshot["leave"]; data: Snapshot; empty: string; onPick: (p: Person) => void }) {
  return (
    <section>
      <h2>{title}</h2>
      {list.length === 0 ? <p>{empty}</p> : list.map((l) => {
        const who = data.employees.find((e) => e.id === l.employee);
        return (
          <button key={l.reference} className="row" disabled={!who} onClick={() => who && onPick(who)}>
            <strong>{who?.name ?? l.reference}</strong>
            <span>{l.type ?? "Leave"}, {niceDay(l.start)} to {niceDay(l.end)}</span>
          </button>
        );
      })}
    </section>
  );
}

function PersonView({ who, data, onBack, onNew }: { who: Person; data: Snapshot; onBack: () => void; onNew: () => void }) {
  const balances = data.balances.filter((b) => b.employee === who.id);
  const leave = data.leave.filter((l) => l.employee === who.id);
  return (
    <>
      <button className="quiet back" onClick={onBack}>Back</button>
      <div>
        <h1>{who.name}</h1>
        <p>{[who.designation, who.department, who.location].filter(Boolean).join(", ") || who.code}</p>
      </div>
      {(who.phone || who.email) && <div className="contact">
        {who.phone && <a href={`tel:${who.phone}`}>Call</a>}
        {who.phone && <a href={`sms:${who.phone}`}>Text</a>}
        {who.email && <a href={`mailto:${who.email}`}>Email</a>}
      </div>}
      <button onClick={onNew}>New leave for {who.name.split(" ")[0]}</button>
      <section>
        <h2>Leave balance</h2>
        {balances.length === 0 ? <p>No days recorded yet.</p> : balances.map((b) => <div key={b.type} className="pair"><span>{b.type}</span><b>{b.days} days</b></div>)}
      </section>
      <section>
        <h2>Recent and coming leave</h2>
        {leave.length === 0 ? <p>None.</p> : leave.map((l) => <div key={l.reference} className="pair"><span>{l.type ?? "Leave"}, {niceDay(l.start)} to {niceDay(l.end)}</span><b>{l.status === "Registered" ? "Waiting" : l.status}</b></div>)}
      </section>
    </>
  );
}

function Dashboard({ open, onLock, onErased }: { open: Open; onLock: () => void; onErased: (why: string) => void }) {
  const [data, setData] = useState(open.contents.data);
  const [tab, setTab] = useState<"home" | "staff" | "settings">("home");
  const [who, setWho] = useState<Person | null>(null);
  const [find, setFind] = useState("");
  const [status, setStatus] = useState("");
  const [theme, setTheme] = useState(() => kept("likizo_theme", "white"));
  useEffect(() => { document.documentElement.dataset.theme = theme; keep("likizo_theme", theme); }, [theme]);

  const [box, setBox] = useState<Box>(() => open.contents.box ?? { waiting: [], finished: [] });
  const [adding, setAdding] = useState(false);
  const saving = useRef<Promise<unknown>>(Promise.resolve());
  // one write at a time, so an older copy never lands on top of a newer one
  const persist = useCallback(() => (saving.current = saving.current.then(() => open.session.save(open.contents)).catch(() => setStatus("This phone could not save. Free some space."))), [open]);
  const change = useCallback((next: Box) => { open.contents.box = next; setBox(next); return persist(); }, [open, persist]);
  const send = useCallback(async () => {
    const waiting = open.contents.box?.waiting ?? [];
    if (navigator.onLine) await sendChanges(open.contents.link, waiting).catch(() => {});
  }, [open]);

  const refresh = useCallback(async () => {
    if (!navigator.onLine) return setStatus("Offline. Showing the last records.");
    setStatus("Checking for new records…");
    try {
      const got = await fetchLatest(open.contents.link);
      if (got && "unlinked" in got) { await phoneStore.erase(); return onErased("This phone was unlinked on the computer, so its copy was erased."); }
      if (got) {
        open.contents.data = got;
        setData(got);
        await change(settle(open.contents.box ?? { waiting: [], finished: [] }, got.done ?? []));
      }
      if (open.contents.box?.waiting.length) {
        await send();
      }
      setStatus("");
    } catch { setStatus("Could not check for new records. Showing the last ones."); }
  }, [open, onErased, change, send]);
  useEffect(() => {
    refresh();
    window.addEventListener("online", refresh);
    // while something is waiting for the computer, look more often
    const every = window.setInterval(() => { if (!document.hidden && open.contents.box?.waiting.length) refresh(); }, 20_000);
    return () => { window.removeEventListener("online", refresh); clearInterval(every); };
  }, [refresh, open]);

  const latest = () => open.contents.box ?? { waiting: [], finished: [] };
  const queue = async (op: Op) => { await change({ ...latest(), waiting: [...latest().waiting, op] }); await send(); };
  const stamp = () => ({ id: crypto.randomUUID(), at: new Date().toISOString() });
  const nameOf = (id: string) => data.employees.find((e) => e.id === id)?.name ?? "Employee";
  const decide = (l: Leave, decision: "Approved" | "Rejected", reason: string) => {
    const label = `${decision === "Approved" ? "Grant" : "Reject"}: ${nameOf(l.employee)}, ${niceDay(l.start)} to ${niceDay(l.end)}`;
    if (decision === "Approved" && !window.confirm(`Grant ${nameOf(l.employee)} ${l.type ?? "leave"}, ${niceDay(l.start)} to ${niceDay(l.end)}?`)) return;
    queue({ ...stamp(), label, kind: "decide", application: l.id!, decision, reason });
  };
  const add = (r: Request) => {
    queue({ ...stamp(), label: `${r.grant ? "Grant now" : "Intake"}: ${nameOf(r.employee)}, ${niceDay(r.start)} to ${niceDay(r.end)}`, kind: "intake", ...r });
    setAdding(false); setWho(null); setTab("home"); window.scrollTo(0, 0);
  };
  const undo = async (id: string) => { await change({ ...latest(), waiting: latest().waiting.filter((o) => o.id !== id) }); await send(); };
  const chosen = new Set(box.waiting.flatMap((o) => (o.kind === "decide" ? [o.application] : [])));

  const s = summary(data, today());
  const pick = (p: Person) => { setWho(p); window.scrollTo(0, 0); };
  const go = (t: typeof tab) => { setTab(t); setWho(null); setAdding(false); window.scrollTo(0, 0); };
  const wanted = find.trim().toLowerCase();
  const people = data.employees.filter((e) => !wanted || `${e.name} ${e.code} ${e.department ?? ""}`.toLowerCase().includes(wanted));
  const erase = async () => {
    if (!window.confirm(`Unlink this phone and erase its copy?${box.waiting.length ? ` ${box.waiting.length} change(s) not yet applied will be lost.` : ""} Also click Unlink on the computer.`)) return;
    await phoneStore.erase();
    onErased("This phone's copy was erased.");
  };

  return (
    <div className="home">
      <header><img src={mark} alt="" /><strong>{data.organisation || "Likizo"}</strong><button className="quiet" onClick={onLock}>Lock</button></header>
      <main>
        {adding ? <NewLeave data={data} who={who} onAdd={add} onCancel={() => setAdding(false)} /> : who ? <PersonView who={who} data={data} onBack={() => setWho(null)} onNew={() => { setAdding(true); window.scrollTo(0, 0); }} /> : tab === "home" ? (
          <>
            <div className="stats">
              <div><b>{s.away.length}</b><span>Away today</span></div>
              <div><b>{s.waiting.length}</b><span>Waiting</span></div>
              <div><b>{s.staff}</b><span>Staff</span></div>
            </div>
            <p className="status" role="status">{status || `Records from ${new Date(data.at).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}`}</p>
            <button onClick={() => { setAdding(true); window.scrollTo(0, 0); }}>New leave</button>
            {box.waiting.length > 0 && <section>
              <h2>Waiting for the computer</h2>
              <p>Applied when Likizo is open and signed in there.</p>
              {box.waiting.map((o) => <div key={o.id} className="pair"><span>{o.label}</span><button className="link" onClick={() => undo(o.id)}>Undo</button></div>)}
            </section>}
            <LeaveList title="Away today" list={s.away} data={data} empty="Everyone is in." onPick={pick} />
            <section>
              <h2>Waiting for a decision</h2>
              {s.waiting.filter((l) => !chosen.has(l.id!)).length === 0 ? <p>Nothing is waiting.</p> : s.waiting.filter((l) => !chosen.has(l.id!)).map((l) => (
                <div key={l.reference} className="request">
                  <strong>{nameOf(l.employee)}</strong>
                  <span>{l.type ?? "Leave"}, {niceDay(l.start)} to {niceDay(l.end)}{l.days ? `, ${l.days} days` : ""}. Balance: {data.balances.find((b) => b.employee === l.employee && b.type === l.type)?.days ?? 0}</span>
                  {l.id && <Decision onGrant={() => decide(l, "Approved", "")} onReject={(why) => decide(l, "Rejected", why)} />}
                </div>
              ))}
            </section>
            <LeaveList title="Coming up" list={s.coming.slice(0, 5)} data={data} empty="No approved leave ahead." onPick={pick} />
            {data.holidays.length > 0 && <section><h2>Next holidays</h2>{data.holidays.slice(0, 3).map((h) => <div key={h.date + h.name} className="pair"><span>{h.name}</span><b>{niceDay(h.date)}</b></div>)}</section>}
            {box.finished.length > 0 && <section>
              <h2>Done by the computer</h2>
              {box.finished.slice(0, 5).map((d) => <div key={d.id} className="request"><strong className={d.ok ? "" : "error"}>{d.message}</strong><span>{d.label}</span></div>)}
            </section>}
            <button className="quiet" onClick={refresh}>Check for new records</button>
          </>
        ) : tab === "staff" ? (
          <>
            <input type="search" aria-label="Find an employee" placeholder="Find by name, number or department" value={find} onChange={(e) => setFind(e.target.value)} />
            <section>
              {people.length === 0 ? <p>{data.employees.length ? "No one matches." : "There are no employees yet."}</p> : people.map((p) => (
                <button key={p.id} className="row" onClick={() => pick(p)}><strong>{p.name}</strong><span>{[p.designation, p.department].filter(Boolean).join(", ") || p.code}</span></button>
              ))}
            </section>
          </>
        ) : (
          <>
            <section>
              <h2>Colour</h2>
              <div className="themes">
                {THEMES.map((t) => <button key={t.id} aria-pressed={theme === t.id} onClick={() => setTheme(t.id)}><span style={{ background: t.dot }} />{t.name}</button>)}
              </div>
            </section>
            <section><h2>Linked computer</h2><p>{data.organisation || "Likizo"}. Records on this phone are locked with your password.</p></section>
            <button className="quiet danger" onClick={erase}>Unlink this phone</button>
          </>
        )}
      </main>
      <nav>
        {([["home", "Home"], ["staff", "Staff"], ["settings", "Settings"]] as const).map(([id, name]) => <button key={id} aria-current={tab === id ? "page" : undefined} onClick={() => go(id)}>{name}</button>)}
      </nav>
    </div>
  );
}

export function App() {
  const [state, setState] = useState<"loading" | "new" | "password" | "locked" | "open">("loading");
  const [linked, setLinked] = useState<Contents | null>(null);
  const [open, setOpen] = useState<Open | null>(null);
  const [notice, setNotice] = useState("");
  const left = useRef(0);

  const lock = useCallback(() => { setOpen(null); setState((s) => (s === "open" ? "locked" : s)); }, []);
  const unlocked = (o: Open) => { setOpen(o); setLinked(null); setNotice(""); setState("open"); };
  const erased = useCallback((why: string) => { setOpen(null); setNotice(why); setState("new"); }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = kept("likizo_theme", "white");
    phoneStore.read().then((v) => setState(v ? "locked" : "new")).catch(() => setState("new"));
  }, []);
  // locks itself when the app has been out of sight for a while
  useEffect(() => {
    const seen = () => {
      if (document.hidden) left.current = Date.now();
      else if (left.current && Date.now() - left.current > AWAY_LIMIT) lock();
    };
    document.addEventListener("visibilitychange", seen);
    return () => document.removeEventListener("visibilitychange", seen);
  }, [lock]);

  if (state === "loading") return null;
  return (
    <>
      {notice && <p className="notice" role="status">{notice}</p>}
      {state === "new" && <LinkUp onLinked={(c) => { setNotice(""); setLinked(c); setState("password"); }} />}
      {state === "password" && linked && <NewPassword contents={linked} onReady={unlocked} />}
      {state === "locked" && <Locked onOpen={unlocked} onErased={() => erased("This phone's copy was erased. Link it again.")} />}
      {state === "open" && open && <Dashboard open={open} onLock={lock} onErased={erased} />}
    </>
  );
}
