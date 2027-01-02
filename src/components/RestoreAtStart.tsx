import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RotateCcw } from "lucide-react";
import { Button } from "./ui/Button";
import { Input } from "./ui/Input";
import { RestoreFromDrive } from "./RestoreFromDrive";
import { Modal } from "./ui/Modal";

interface BackupInfo { file_name: string; size_bytes: number; modified: string; }
interface Found { folder: string; backups: BackupInfo[]; }

/** Getting data back without an account: a new computer, or a database that will not open. */
export function RestoreAtStart({ onClose }: { onClose: () => void }) {
  const [found, setFound] = useState<Found | null>(null);
  const [file, setFile] = useState("");
  const [passphrase, setPassphrase] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState<{ employees: number; applications: number } | null>(null);

  const look = () => {
    setError("");
    invoke<Found>("list_recovery_backups")
      .then((f) => { setFound(f); setFile(f.backups[0]?.file_name ?? ""); })
      .catch((e) => setError(String(e)));
  };
  useEffect(look, []);

  const restore = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true); setError("");
    try { setDone(await invoke("restore_at_start", { fileName: file, passphrase })); }
    catch (err) { setError(String(err)); }
    setBusy(false);
  };

  return (
    <Modal label="Restore a backup" onClose={() => { if (!done) onClose(); }}>
      <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-md p-6 space-y-4 text-left">
        <h2 className="text-h2 font-bold text-ink-900 dark:text-dark-text">Restore a backup</h2>
        {done ? (
          <>
            <p role="status" className="bg-success-50 text-success-500 p-3 rounded-lg text-body-sm">
              Restored {done.employees} employees and {done.applications} leave records.
            </p>
            <p className="text-body-sm text-ink-700 dark:text-dark-muted">Sign in with the email and password used on the computer the backup came from.</p>
            <div className="flex justify-end"><Button onClick={() => window.location.replace("/login")}>Go to sign in</Button></div>
          </>
        ) : (
          <>
          <RestoreFromDrive onRestored={setDone} />
          <h3 className="text-body font-semibold text-ink-900 dark:text-dark-text">From a backup file</h3>
          <form onSubmit={restore} className="space-y-4">
            {found && found.backups.length === 0 && (
              <p className="text-body-sm text-ink-700 dark:text-dark-muted">
                No backup found. Copy your <span className="font-mono">.likizobak</span> file into <span className="font-mono break-all">{found.folder}</span>, then press Look again.
              </p>
            )}
            {found && found.backups.length > 0 && (
              <>
                <label className="block text-label font-medium text-ink-700 dark:text-dark-muted">
                  Backup file, newest first
                  <select className="mt-1.5 w-full h-10 px-3 rounded-md border border-ink-200 dark:border-dark-border bg-white dark:bg-dark-bg text-body text-ink-900 dark:text-dark-text" value={file} onChange={(e) => setFile(e.target.value)}>
                    {found.backups.map((b) => <option key={b.file_name} value={b.file_name}>{b.modified} · {b.file_name}</option>)}
                  </select>
                </label>
                <Input label="Backup passphrase" type="password" autoComplete="off" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
              </>
            )}
            {error && <p role="alert" className="bg-danger-50 text-danger-500 p-3 rounded-lg text-body-sm break-words">{error}</p>}
            <div className="flex justify-end gap-3">
              <Button type="button" variant="ghost" onClick={onClose}>Cancel</Button>
              <Button type="button" variant="secondary" onClick={look}>Look again</Button>
              {found && found.backups.length > 0 && <Button type="submit" isLoading={busy} disabled={busy || !file || !passphrase}><RotateCcw className="w-4 h-4" /> Restore</Button>}
            </div>
          </form>
          </>
        )}
      </div>
    </Modal>
  );
}
