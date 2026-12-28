import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError } from "../ui/States";
import type { GoogleStatus } from "../../lib/google";

/** Google sign-in for the signed-in person. */
export function GoogleLink() {
  const [status, setStatus] = useState<GoogleStatus | null>(null);
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => setStatus(await invoke<GoogleStatus>("get_google_status")), []);
  useEffect(() => { load().catch((e) => setError(String(e))); }, [load]);

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true); setError("");
    try { await action(); setPassword(""); await load(); } catch (e) { setError(String(e)); }
    setBusy(false);
  };

  return (
    <section className="max-w-md space-y-3 pt-6 mt-6 border-t border-ink-200" aria-labelledby="google-heading">
      <h2 id="google-heading" className="text-h3 font-bold text-ink-900">Google sign-in</h2>
      {error && <LoadError message={error} />}
      {status?.linkedEmail != null ? (
        <>
          <p className="text-body text-ink-900">Linked to {status.linkedEmail || "a Google account"}. You can use it on the sign-in screen.</p>
          <Button variant="secondary" isLoading={busy} onClick={() => run(() => invoke("unlink_google"))}>Unlink Google</Button>
        </>
      ) : status && !status.ready ? (
        <p className="text-body-sm text-ink-700">First add your Google project under <Link className="underline" to="/settings?tab=google">Settings, Google</Link>.</p>
      ) : (
        <form className="space-y-3" onSubmit={(e) => { e.preventDefault(); run(() => invoke("link_google", { password })); }}>
          <Input label="Your Likizo password" type="password" value={password} onChange={(e) => setPassword(e.target.value)} required />
          <div className="flex gap-2">
            <Button type="submit" isLoading={busy}>Link Google account</Button>
            {busy && <Button type="button" variant="ghost" onClick={() => { invoke("google_cancel").catch(() => {}); }}>Cancel</Button>}
          </div>
        </form>
      )}
    </section>
  );
}
