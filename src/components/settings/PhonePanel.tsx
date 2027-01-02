import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import QRCode from "qrcode";
import { Check, Copy, Smartphone } from "lucide-react";
import { syncPhone } from "../../lib/usePhoneSync";
import { Button } from "../ui/Button";
import { LoadError, Notice, Skeleton } from "../ui/States";

interface PhoneStatus { linked: boolean; name: string; linkedAt: string; lastSent: string }
const PAGE = "famon2050.github.io/Likizo";
const when = (iso: string) => (iso ? new Date(iso).toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" }) : "not yet");
const WAIT = 3 * 60_000;

/** Links one phone, the way a chat app links a computer: show a code, scan it, done. */
export function PhonePanel() {
  const [status, setStatus] = useState<PhoneStatus | null>(null);
  const [code, setCode] = useState<{ text: string; picture: string; until: number } | null>(null);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState("");

  const load = useCallback(() => invoke<PhoneStatus>("phone_status").then(setStatus).catch((e) => setError(String(e))), []);
  useEffect(() => { load(); }, [load]);

  // while the code is on screen, look for the phone's answer
  useEffect(() => {
    if (!code) return;
    let live = true, timer = 0;
    const look = async () => {
      if (Date.now() > code.until) { setCode(null); setError("The code expired. Make a new one."); return; }
      try {
        const name = await invoke<string | null>("phone_check_link");
        if (!live) return;
        if (name) { setCode(null); setError(""); setDone(`${name} is linked. Now make a password on the phone.`); load(); return; }
        setError("");
      } catch (e) { if (live) setError(String(e)); }
      if (live) timer = window.setTimeout(look, 2500);
    };
    timer = window.setTimeout(look, 2500);
    return () => { live = false; clearTimeout(timer); };
  }, [code, load]);

  const run = async (name: string, action: () => Promise<string>) => {
    setBusy(name); setError(""); setDone("");
    try { setDone(await action()); await load(); } catch (e) { setError(String(e)); }
    setBusy("");
  };
  const start = () => run("link", async () => {
    const text = await invoke<string>("phone_start_link");
    setCode({ text, picture: await QRCode.toDataURL(text, { width: 300, margin: 2 }), until: Date.now() + WAIT });
    return "";
  });

  if (!status) return error ? <LoadError message={error} /> : <Skeleton label="Loading phone settings" />;
  return (
    <div className="card p-5 max-w-2xl space-y-4">
      <div className="flex items-center gap-3">
        <span className={`w-10 h-10 rounded-full flex items-center justify-center ${status.linked ? "bg-success-500 text-white" : "bg-emerald-50 text-emerald-500"}`} aria-hidden>
          {status.linked ? <Check className="w-5 h-5" /> : <Smartphone className="w-5 h-5" />}
        </span>
        <div>
          <h2 className="text-h3 font-bold text-ink-900">{status.linked ? `${status.name} is linked` : "Use Likizo on your phone"}</h2>
          <p className="text-body-sm text-ink-500">{status.linked ? `Linked ${when(status.linkedAt)}. Records last sent ${when(status.lastSent)}.` : "Look up staff, balances and who is away while you travel."}</p>
        </div>
      </div>
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}

      {code ? (
        <div className="flex flex-wrap gap-5 items-start">
          <img src={code.picture} alt="Code to scan with the Likizo phone app" className="w-64 h-64 rounded-xl border border-ink-200 bg-white" />
          <div className="flex-1 min-w-52 space-y-3">
            <ol className="list-decimal pl-5 text-body text-ink-700 space-y-1">
              <li>On the phone, open <strong>{PAGE}</strong> and add it to the home screen.</li>
              <li>Open Likizo there and tap <strong>Scan the code</strong>.</li>
              <li>Point the camera at this code.</li>
            </ol>
            <p className="text-body-sm text-ink-500" role="status">Waiting for the phone… Keep this screen open. Do not share or photograph the code: it opens your records.</p>
            <div className="flex flex-wrap gap-2">
              <Button variant="secondary" size="sm" onClick={() => navigator.clipboard.writeText(code.text).then(() => setDone("Code copied. Paste it only into your own phone."))}><Copy className="w-4 h-4" /> Copy code instead</Button>
              <Button variant="ghost" size="sm" onClick={() => setCode(null)}>Cancel</Button>
            </div>
          </div>
        </div>
      ) : status.linked ? (
        <div className="flex flex-wrap gap-2">
          <Button isLoading={busy === "send"} disabled={busy !== ""} onClick={() => run("send", async () => { const got = await syncPhone(true); return got?.applied ? `Done. ${got.applied} change(s) from the phone were applied, and the latest records sent.` : "Sent. Open Likizo on the phone to see the latest."; })}>Sync now</Button>
          <Button variant="secondary" disabled={busy !== ""} onClick={() => { if (window.confirm("Link a different phone? The current one stops receiving records.")) run("link", async () => { await invoke("phone_unlink"); const text = await invoke<string>("phone_start_link"); setCode({ text, picture: await QRCode.toDataURL(text, { width: 300, margin: 2 }), until: Date.now() + WAIT }); return ""; }); }}>Link a different phone</Button>
          <Button variant="danger" isLoading={busy === "unlink"} disabled={busy !== ""} onClick={() => { if (window.confirm("Unlink this phone? It erases its copy the next time it is online.")) run("unlink", async () => (await invoke<boolean>("phone_unlink")) ? "Unlinked. The phone erases its copy the next time it is online." : "Unlinked here, but there is no internet, so the phone was not told. Erase it from the phone's Settings."); }}>Unlink</Button>
        </div>
      ) : (
        <Button isLoading={busy === "link"} disabled={busy !== ""} onClick={start}><Smartphone className="w-4 h-4" /> Link a phone</Button>
      )}
      <p className="text-body-sm text-ink-500">What you grant, reject or add on the phone is applied here while Likizo is open and signed in. While a phone is linked, names, contacts, balances and leave are sent to it through an online relay, locked so that only your phone can read them.</p>
    </div>
  );
}
