import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import mark from "./mark.webp";
import { attempt, phoneStore, seal, weakPin, type Contents } from "./vault";

export const THEMES = [
  { id: "white", name: "White", dot: "#ffffff" },
  { id: "grey", name: "Grey", dot: "#5b6875" },
  { id: "cyan", name: "Cyan", dot: "#0b7a92" },
  { id: "navy", name: "Navy", dot: "#132a5e" },
  { id: "green", name: "Green", dot: "#1f6b45" },
  { id: "burgundy", name: "Burgundy", dot: "#7a1f38" },
];
const AWAY_LIMIT = 2 * 60_000;

const kept = (key: string, fallback: string) => { try { return localStorage.getItem(key) ?? fallback; } catch { return fallback; } };
const keep = (key: string, value: string) => { try { localStorage.setItem(key, value); } catch { /* not remembered */ } };
const tries = { get: () => Number(kept("likizo_tries", "0")) || 0, set: (n: number) => keep("likizo_tries", String(n)) };

interface InstallPrompt extends Event { prompt(): Promise<void> }

function Pin({ label, value, onChange, focus }: { label: string; value: string; onChange: (v: string) => void; focus?: boolean }) {
  return (
    <label>{label}
      <input type="password" inputMode="numeric" autoComplete="off" autoFocus={focus} value={value} onChange={(e) => onChange(e.target.value.replace(/\D/g, "").slice(0, 12))} />
    </label>
  );
}

function Start({ onReady }: { onReady: (c: Contents) => void }) {
  const [name, setName] = useState("");
  const [pin, setPin] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const problem = !name.trim() ? "Type your name." : weakPin(pin) || (pin !== again ? "The two PINs are not the same." : "");
    if (problem) return setError(problem);
    setBusy(true); setError("");
    try {
      const contents = { created: new Date().toISOString(), owner: name.trim() };
      await phoneStore.write(await seal(pin, contents));
      tries.set(0);
      navigator.storage?.persist?.().catch(() => {});
      onReady(contents);
    } catch { setError("This phone would not keep the data. Turn off private browsing and try again."); setBusy(false); }
  };
  return (
    <form className="gate" onSubmit={submit}>
      <img src={mark} alt="" />
      <h1>Set up Likizo</h1>
      <p>Choose a PIN for this phone. If you forget it, the phone's copy is erased and brought over again from the computer.</p>
      <label>Your name<input value={name} onChange={(e) => setName(e.target.value)} maxLength={60} autoFocus /></label>
      <Pin label="New PIN, at least 6 digits" value={pin} onChange={setPin} />
      <Pin label="The same PIN again" value={again} onChange={setAgain} />
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy}>{busy ? "Locking your phone's copy…" : "Set PIN"}</button>
    </form>
  );
}

function Locked({ onOpen, onErased }: { onOpen: (c: Contents) => void; onErased: () => void }) {
  const [pin, setPin] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true); setError("");
    const result = await attempt(pin, phoneStore, tries).catch(() => null);
    setBusy(false); setPin("");
    if (!result) return setError("The phone's copy could not be read. Close Likizo and open it again.");
    if (result.ok) return onOpen(result.contents);
    if (result.left === 0) return onErased();
    setError(`Wrong PIN. ${result.left} ${result.left === 1 ? "try" : "tries"} left before this phone's copy is erased.`);
  };
  return (
    <form className="gate" onSubmit={submit}>
      <img src={mark} alt="" />
      <h1>Likizo is locked</h1>
      <Pin label="Your PIN" value={pin} onChange={setPin} focus />
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy || pin.length < 6}>{busy ? "Checking…" : "Unlock"}</button>
    </form>
  );
}

function Home({ contents, onLock, onErased }: { contents: Contents; onLock: () => void; onErased: () => void }) {
  const [theme, setTheme] = useState(() => kept("likizo_theme", "white"));
  const [online, setOnline] = useState(navigator.onLine);
  const [install, setInstall] = useState<InstallPrompt | null>(null);
  useEffect(() => { document.documentElement.dataset.theme = theme; keep("likizo_theme", theme); }, [theme]);
  useEffect(() => {
    const net = () => setOnline(navigator.onLine);
    const offer = (e: Event) => { e.preventDefault(); setInstall(e as InstallPrompt); };
    window.addEventListener("online", net); window.addEventListener("offline", net); window.addEventListener("beforeinstallprompt", offer);
    return () => { window.removeEventListener("online", net); window.removeEventListener("offline", net); window.removeEventListener("beforeinstallprompt", offer); };
  }, []);
  const erase = async () => {
    if (!window.confirm("Erase Likizo's copy on this phone? Nothing on the office computer changes.")) return;
    await phoneStore.erase();
    onErased();
  };
  return (
    <div className="home">
      <header><img src={mark} alt="" /><strong>Likizo</strong><button className="quiet" onClick={onLock}>Lock</button></header>
      <main>
        <h1>Hello, {contents.owner}</h1>
        <p className="status" role="status">{online ? "Online" : "Offline. Likizo keeps working."}</p>
        {install && <button onClick={() => { install.prompt(); setInstall(null); }}>Add Likizo to your home screen</button>}
        <section>
          <h2>No records on this phone yet</h2>
          <p>Bringing employees and leave across from the office computer comes in the next step.</p>
        </section>
        <section>
          <h2>Colour</h2>
          <div className="themes">
            {THEMES.map((t) => (
              <button key={t.id} aria-pressed={theme === t.id} onClick={() => setTheme(t.id)}><span style={{ background: t.dot }} />{t.name}</button>
            ))}
          </div>
        </section>
        <button className="quiet danger" onClick={erase}>Erase this phone's copy</button>
      </main>
    </div>
  );
}

export function App() {
  const [state, setState] = useState<"loading" | "new" | "locked" | "open">("loading");
  const [contents, setContents] = useState<Contents | null>(null);
  const [notice, setNotice] = useState("");
  const left = useRef(0);

  const lock = useCallback(() => { setContents(null); setState((s) => (s === "open" ? "locked" : s)); }, []);
  const open = (c: Contents) => { setContents(c); setNotice(""); setState("open"); };
  const erased = (why: string) => { setContents(null); setNotice(why); setState("new"); };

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
      {state === "new" && <Start onReady={open} />}
      {state === "locked" && <Locked onOpen={open} onErased={() => erased("Too many wrong tries. This phone's copy was erased.")} />}
      {state === "open" && contents && <Home contents={contents} onLock={lock} onErased={() => erased("This phone's copy was erased.")} />}
    </>
  );
}
