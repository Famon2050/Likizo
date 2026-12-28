import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice } from "../ui/States";

interface Auto { enabled: boolean; folder: string; hasPassphrase: boolean; lastDay: string; error: string }

export function AutoBackupCard({ usualFolder, onMade }: { usualFolder: string; onMade: () => void }) {
  const [saved, setSaved] = useState<Auto | null>(null);
  const [enabled, setEnabled] = useState(false);
  const [folder, setFolder] = useState("");
  const [pass, setPass] = useState("");
  const [account, setAccount] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState("");

  const load = useCallback(async () => {
    const s = await invoke<Auto>("get_auto_backup");
    setSaved(s); setEnabled(s.enabled); setFolder(s.folder);
  }, []);
  useEffect(() => { load().catch((e) => setError(String(e))); }, [load]);

  const save = async (e: React.FormEvent) => {
    e.preventDefault(); setError(""); setDone(""); setBusy(true);
    try {
      await invoke("save_auto_backup", { enabled, folder, passphrase: pass, password: account });
      setPass(""); setAccount("");
      const made = await invoke<string | null>("run_auto_backup");
      setDone(made ? `Saved, and today's backup is made: ${made}` : "Saved. Daily backups are off.");
      onMade();
    } catch (err) { setError(String(err)); }
    await load().catch(() => {});
    window.dispatchEvent(new Event("likizo:backup-checked"));
    setBusy(false);
  };

  return (
    <form onSubmit={save} className="card space-y-3">
      <h3 className="text-body font-semibold text-ink-900">Daily backup</h3>
      <p className="text-body-sm text-ink-500">Made once a day while Likizo is open and signed in. The newest 14 are kept. Choose a USB drive or a synced cloud folder, so a broken computer does not take the backups with it.</p>
      <label className="flex items-center gap-2 cursor-pointer text-body text-ink-900">
        <input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} /> Back up every day
      </label>
      <Input label="Folder" placeholder={usualFolder} helperText="Full path. Leave empty to use the folder shown above." value={folder} onChange={(e) => setFolder(e.target.value)} />
      <Input label="Backup passphrase" type="password" autoComplete="new-password" placeholder={saved?.hasPassphrase ? "Saved. Type to replace it" : "At least 8 characters"} value={pass} onChange={(e) => setPass(e.target.value)}
        helperText="Write it down somewhere safe. You need it to restore, and it cannot be recovered." />
      <Input label="Confirm with your Likizo password" type="password" autoComplete="current-password" value={account} onChange={(e) => setAccount(e.target.value)} />
      {saved?.error && <LoadError message={saved.error} />}
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      <Button type="submit" variant="secondary" isLoading={busy} disabled={busy || !account}>Save daily backup</Button>
    </form>
  );
}
