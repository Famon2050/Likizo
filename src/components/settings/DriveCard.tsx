import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice } from "../ui/States";

interface Drive { on: boolean; email: string; last: string; error: string }

export function DriveCard() {
  const [drive, setDrive] = useState<Drive | null>(null);
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [noted, setNoted] = useState(false);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");

  const load = useCallback(() => invoke<Drive>("drive_status").then(setDrive), []);
  useEffect(() => { load()?.catch((e) => setError(String(e))); }, [load]);

  const run = async (name: string, action: () => Promise<unknown>) => {
    setBusy(name); setError("");
    try { await action(); setPassword(""); } catch (e) { setError(String(e)); }
    await load()?.catch(() => {});
    setBusy("");
  };

  return (
    <div className="card space-y-3">
      <h3 className="text-body font-semibold text-ink-900">Google Drive safety copy</h3>
      <p className="text-body-sm text-ink-500">Sends an encrypted copy of your records to your own Google Drive while Likizo is open, so a dead computer does not take them with it. On a new computer you need that Google account and your Likizo password.</p>
      {code && (
        <div className="rounded-lg border border-ink-200 dark:border-dark-border p-3 space-y-2">
          <p className="text-body-sm text-ink-900">Write this recovery code on paper and keep it away from the computer. It opens the copy if you forget your password, and it is shown only now.</p>
          <p className="font-mono text-h3 text-ink-900 break-all select-all">{code}</p>
          <label className="flex items-center gap-2 text-body-sm text-ink-900"><input type="checkbox" checked={noted} onChange={(e) => setNoted(e.target.checked)} /> I have written it down</label>
          <Button variant="secondary" disabled={!noted} onClick={() => { setCode(""); setNoted(false); }}>Done</Button>
        </div>
      )}
      {drive?.on && (
        <p className="text-body-sm text-ink-700">Connected to {drive.email}. {drive.last ? `Last copy: ${new Date(drive.last).toLocaleString()}.` : "No copy has been sent yet."}</p>
      )}
      {drive?.error && <LoadError message={drive.error} />}
      {error && <LoadError message={error} />}
      {busy === "on" && <Notice kind="ok">Finish in the browser window that opened, then come back here.</Notice>}
      {drive && (
        <div className="space-y-3">
          <Input label="Your Likizo password" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)}
            helperText={drive.on ? "Needed to turn the copy off." : "At least 10 characters. It will open the copy on a new computer."} />
          <div className="flex flex-wrap gap-2">
            {drive.on && <Button isLoading={busy === "now"} disabled={!!busy} onClick={() => run("now", () => invoke("drive_sync", { force: true }))}>Copy now</Button>}
            {drive.on
              ? <Button variant="ghost" disabled={!!busy || !password} onClick={() => run("off", () => invoke("drive_turn_off", { password }))}>Turn off</Button>
              : <Button isLoading={busy === "on"} disabled={!!busy || !password} onClick={() => run("on", async () => setCode(await invoke<string>("drive_turn_on", { password })))}>Connect Google Drive</Button>}
          </div>
        </div>
      )}
    </div>
  );
}
