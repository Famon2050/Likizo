import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "./ui/Button";
import { Input } from "./ui/Input";

/** A new computer: connect the Google account, then open the copy with a password or the recovery code. */
export function RestoreFromDrive({ onRestored }: { onRestored: (r: { employees: number; applications: number }) => void }) {
  const [email, setEmail] = useState("");
  const [secret, setSecret] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (action: () => Promise<void>) => {
    setBusy(true); setError("");
    try { await action(); } catch (e) { setError(String(e)); }
    setBusy(false);
  };

  return (
    <div className="space-y-3 rounded-lg border border-ink-200 dark:border-dark-border p-3">
      <h3 className="text-body font-semibold text-ink-900 dark:text-dark-text">From Google Drive</h3>
      {!email ? (
        <Button type="button" isLoading={busy} disabled={busy} onClick={() => run(async () => setEmail(await invoke<string>("drive_restore_connect")))}>Connect Google account</Button>
      ) : (
        <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); run(async () => onRestored(await invoke("drive_restore", { secret }))); }}>
          <p className="text-body-sm text-ink-700 dark:text-dark-muted">Connected to {email}.</p>
          <Input label="Likizo password or recovery code" type="password" autoComplete="off" value={secret} onChange={(e) => setSecret(e.target.value)} />
          <Button type="submit" isLoading={busy} disabled={busy || !secret}>Restore from Drive</Button>
        </form>
      )}
      {error && <p role="alert" className="bg-danger-50 text-danger-500 p-3 rounded-lg text-body-sm break-words">{error}</p>}
    </div>
  );
}
