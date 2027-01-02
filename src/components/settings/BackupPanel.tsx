import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertCircle, CheckCircle2, FolderOpen, History, Lock, RotateCcw, ShieldCheck, X } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { DriveCard } from "./DriveCard";
import { AutoBackupCard } from "./AutoBackupCard";
import { useAuthStore } from "../../lib/store";
import { Modal } from "../ui/Modal";

interface BackupInfo { file_name: string; size_bytes: number; modified: string; }
interface BackupStatus { folder: string; last_backup_at: string | null; backups: BackupInfo[]; }
interface BackupResult { path: string; file_name: string; size_bytes: number; employees: number; applications: number; }
interface RestoreResult { employees: number; applications: number; previous_data: string; }

const size = (b: number) => (b > 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);
const ago = (iso: string | null) => {
  if (!iso) return null;
  const days = Math.floor((Date.now() - new Date(iso).getTime()) / 86400000);
  if (Number.isNaN(days)) return null;
  return days <= 0 ? "today" : days === 1 ? "yesterday" : `${days} days ago`;
};

export function BackupPanel() {
  const setUser = useAuthStore((s) => s.setUser);
  const [status, setStatus] = useState<BackupStatus | null>(null);
  const [pass, setPass] = useState("");
  const [pass2, setPass2] = useState("");
  const [account, setAccount] = useState("");
  const [restoreAccount, setRestoreAccount] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [made, setMade] = useState<BackupResult | null>(null);

  const [restoring, setRestoring] = useState<BackupInfo | null>(null);
  const [restorePass, setRestorePass] = useState("");
  const [sure, setSure] = useState(false);
  const [restoreError, setRestoreError] = useState("");
  const [restored, setRestored] = useState<RestoreResult | null>(null);

  const load = useCallback(() => {
    invoke<BackupStatus>("get_backup_status").then(setStatus).catch((e) => setError(String(e)));
  }, []);
  useEffect(() => { load(); }, [load]);

  const create = async () => {
    setError(""); setMade(null);
    if (pass.length < 8) { setError("Use a passphrase of at least 8 characters."); return; }
    if (pass !== pass2) { setError("The two passphrases do not match."); return; }
    setBusy(true);
    try {
      setMade(await invoke<BackupResult>("create_backup", { passphrase: pass, password: account }));
      setPass(""); setPass2(""); setAccount("");
      load();
    } catch (err) { setError(String(err)); }
    setBusy(false);
  };

  const restore = async () => {
    if (!restoring) return;
    setRestoreError(""); setBusy(true);
    try {
      setRestored(await invoke<RestoreResult>("restore_backup", { fileName: restoring.file_name, passphrase: restorePass, password: restoreAccount }));
    } catch (err) { setRestoreError(String(err)); }
    setBusy(false);
  };

  const last = ago(status?.last_backup_at ?? null);

  return (
    <div className="space-y-6 max-w-2xl">
      <div>
        <h2 className="text-h3 font-semibold text-ink-900 dark:text-dark-text">Backup & Restore</h2>
        <p className="text-body-sm text-ink-500 dark:text-dark-muted mt-1">
          Everything lives in one encrypted database on this computer. A backup is an encrypted copy protected by a passphrase of your choice, so it can be restored on another computer too.
        </p>
      </div>

      <div className={`flex items-center gap-3 p-4 rounded-lg border ${last ? "border-ink-200 dark:border-dark-border" : "border-warning-500/40 bg-warning-50"}`}>
        <History className={`w-5 h-5 shrink-0 ${last ? "text-emerald-500" : "text-warning-500"}`} />
        <div>
          <p className="text-body font-medium text-ink-900 dark:text-dark-text">{last ? `Last backup: ${last}` : "No backup has been made yet"}</p>
          <p className="text-body-sm text-ink-500 dark:text-dark-muted">Files are saved in <span className="font-mono">{status?.folder ?? "…"}</span></p>
        </div>
      </div>

      <DriveCard />
      <AutoBackupCard usualFolder={status?.folder ?? ""} onMade={load} />

      <div className="card space-y-4">
        <h3 className="text-body font-semibold text-ink-900 dark:text-dark-text flex items-center gap-2"><Lock className="w-4 h-4 text-emerald-500" /> Create a backup</h3>
        <div className="grid grid-cols-2 gap-4">
          <div>
            <Input label="Passphrase" type="password" autoComplete="new-password" value={pass} onChange={(e) => setPass(e.target.value)} />
          </div>
          <Input label="Repeat passphrase" type="password" autoComplete="new-password" value={pass2} onChange={(e) => setPass2(e.target.value)} />
        </div>
        <Input label="Your Likizo password" type="password" autoComplete="current-password" value={account} onChange={(e) => setAccount(e.target.value)} />
        <p className="text-body-sm text-warning-500">If you forget the passphrase the backup cannot be opened. For a backup made by hand, Likizo does not store it.</p>
        {error && <div className="bg-danger-50 text-danger-500 border border-danger-200 p-3 rounded-lg flex items-start gap-2 text-body-sm"><AlertCircle className="w-4 h-4 shrink-0 mt-0.5" /> <span className="break-words min-w-0">{error}</span></div>}
        {made && (
          <div className="bg-success-50 text-success-500 p-3 rounded-lg flex items-start gap-2 text-body-sm">
            <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5" />
            <span>Backup saved and verified: <strong>{made.file_name}</strong> ({size(made.size_bytes)}, {made.employees} employees, {made.applications} leave records). Copy it somewhere safe, such as a USB drive.</span>
          </div>
        )}
        <Button onClick={create} isLoading={busy && !restoring} disabled={busy || !account}><ShieldCheck className="w-4 h-4" /> Create backup now</Button>
      </div>

      <div className="card space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-body font-semibold text-ink-900 dark:text-dark-text flex items-center gap-2"><FolderOpen className="w-4 h-4 text-emerald-500" /> Backups on this computer</h3>
          <Button variant="ghost" size="sm" onClick={load}>Refresh</Button>
        </div>
        {!status || status.backups.length === 0 ? (
          <p className="text-body-sm text-ink-500 dark:text-dark-muted">
            None found. To restore a backup from another computer, copy the <span className="font-mono">.likizobak</span> file into the folder above, then press Refresh.
          </p>
        ) : (
          <div className="divide-y divide-ink-100 dark:divide-dark-border">
            {status.backups.map((b) => (
              <div key={b.file_name} className="py-3 flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <p className="text-body font-medium text-ink-900 dark:text-dark-text truncate">{b.file_name}</p>
                  <p className="text-body-sm text-ink-500 dark:text-dark-muted">{b.modified} · {size(b.size_bytes)}</p>
                </div>
                <Button variant="secondary" size="sm" onClick={() => { setRestoring(b); setRestorePass(""); setRestoreAccount(""); setSure(false); setRestoreError(""); setRestored(null); }}><RotateCcw className="w-4 h-4" /> Restore</Button>
              </div>
            ))}
          </div>
        )}
      </div>

      {restoring && (
        <Modal label="Restore backup" onClose={() => { if (!restored) setRestoring(null); }}>
          <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-md overflow-hidden">
            <div className="p-6 border-b border-ink-200 dark:border-dark-border flex justify-between items-center">
              <h2 className="text-h2 font-bold text-ink-900 dark:text-dark-text">{restored ? "Restore complete" : "Restore backup"}</h2>
              {!restored && <button onClick={() => setRestoring(null)} aria-label="Close" className="text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text"><X className="w-5 h-5" /></button>}
            </div>
            {restored ? (
              <div className="p-6 space-y-4">
                <div className="bg-success-50 text-success-500 p-3 rounded-lg text-body-sm">
                  Restored {restored.employees} employees and {restored.applications} leave records.
                </div>
                <p className="text-body-sm text-ink-500 dark:text-dark-muted">The data you had before was not deleted; it is kept here:</p>
                <p className="text-body-sm font-mono break-all text-ink-700 dark:text-dark-muted">{restored.previous_data}</p>
                <p className="text-body-sm text-ink-500 dark:text-dark-muted">Sign in again with the account from the backup.</p>
                <div className="flex justify-end"><Button onClick={() => setUser(null)}>Sign in again</Button></div>
              </div>
            ) : (
              <div className="p-6 space-y-4">
                <p className="text-body-sm text-ink-700 dark:text-dark-muted">Restoring <strong>{restoring.file_name}</strong> replaces <strong>all current data</strong> (employees, leave, balances, settings and users).</p>
                {restoreError && <div className="bg-danger-50 text-danger-500 p-3 rounded-md text-body-sm break-words">{restoreError}</div>}
                <Input label="Backup passphrase" type="password" autoComplete="off" value={restorePass} onChange={(e) => setRestorePass(e.target.value)} autoFocus />
                <Input label="Your Likizo password" type="password" autoComplete="current-password" value={restoreAccount} onChange={(e) => setRestoreAccount(e.target.value)} />
                <label className="flex items-start gap-2 cursor-pointer">
                  <input type="checkbox" className="mt-1" checked={sure} onChange={(e) => setSure(e.target.checked)} />
                  <span className="text-body-sm text-ink-700 dark:text-dark-muted">I understand. My current data will be kept aside (not deleted), and I will be signed out.</span>
                </label>
                <div className="flex justify-end gap-3">
                  <Button variant="ghost" onClick={() => setRestoring(null)}>Cancel</Button>
                  <Button variant="danger" onClick={restore} isLoading={busy} disabled={!sure || !restorePass || !restoreAccount || busy}><RotateCcw className="w-4 h-4" /> Restore</Button>
                </div>
              </div>
            )}
          </div>
        </Modal>
      )}
    </div>
  );
}
