import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice, Skeleton } from "../ui/States";
import { useAuthStore } from "../../lib/store";

interface SignIn { id: string; fullName: string; email: string; role: string; active: boolean }

export function SignInsPanel() {
  const me = useAuthStore((s) => s.user);
  const [rows, setRows] = useState<SignIn[] | null>(null);
  const [form, setForm] = useState({ fullName: "", email: "", newPassword: "" });
  const [password, setPassword] = useState("");
  const [resetting, setResetting] = useState("");
  const [fresh, setFresh] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => { invoke<SignIn[]>("list_users").then(setRows).catch((e) => setError(String(e))); }, []);
  useEffect(load, [load]);

  const admin = rows?.find((r) => r.id === me?.user_id)?.role === "HR Admin";
  const run = async (action: () => Promise<string>) => {
    setError(""); setDone(""); setBusy(true);
    try { setDone(await action()); } catch (e) { setError(String(e)); }
    setBusy(false); load();
  };

  if (!rows) return error ? <LoadError message={error} onRetry={load} /> : <Skeleton label="Loading sign-ins" />;
  return (
    <div className="space-y-4 max-w-2xl">
      <div>
        <h2 className="text-h3 font-semibold text-ink-900">Who can sign in</h2>
        <p className="text-body-sm text-ink-500 mt-1">Give each person their own sign-in, so the audit trail shows who did what. An HR Officer does the same work as you but cannot manage sign-ins. Everyone uses this computer.</p>
      </div>
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      {admin && <Input label="Your Likizo password" type="password" autoComplete="current-password" helperText="Needed for any change on this page." value={password} onChange={(e) => setPassword(e.target.value)} />}
      <ul className="divide-y divide-ink-100">
        {rows.map((r) => (
          <li key={r.id} className="py-3 space-y-2">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <p className="text-body font-medium text-ink-900 truncate">{r.fullName}{!r.active && <span className="ml-2 text-body-sm text-danger-500">switched off</span>}</p>
                <p className="text-body-sm text-ink-500 truncate">{r.email}, {r.role}</p>
              </div>
              {admin && r.role !== "HR Admin" && (
                <div className="flex gap-2 shrink-0">
                  <Button variant="ghost" size="sm" onClick={() => { setResetting(resetting === r.id ? "" : r.id); setFresh(""); }}>New password</Button>
                  <Button variant="secondary" size="sm" disabled={busy || !password} onClick={() => run(async () => { await invoke("set_user_active", { id: r.id, active: !r.active, password }); return r.active ? `${r.fullName} can no longer sign in.` : `${r.fullName} can sign in again.`; })}>{r.active ? "Switch off" : "Switch on"}</Button>
                </div>
              )}
            </div>
            {resetting === r.id && (
              <form className="flex items-end gap-2" onSubmit={(e) => { e.preventDefault(); run(async () => { await invoke("reset_user_password", { id: r.id, newPassword: fresh, password }); setResetting(""); return `New password saved for ${r.fullName}.`; }); }}>
                <Input label={`New password for ${r.fullName}`} type="password" autoComplete="new-password" value={fresh} onChange={(e) => setFresh(e.target.value)} />
                <Button type="submit" disabled={busy || !password || fresh.length < 8}>Save</Button>
              </form>
            )}
          </li>
        ))}
      </ul>
      {admin ? (
        <form className="card space-y-3" onSubmit={(e) => { e.preventDefault(); run(async () => { await invoke("add_user", { ...form, password }); const name = form.fullName; setForm({ fullName: "", email: "", newPassword: "" }); return `${name} can now sign in. Ask them to set up account recovery under their profile.`; }); }}>
          <h3 className="text-body font-semibold text-ink-900">Add a person</h3>
          <Input label="Full name" value={form.fullName} onChange={(e) => setForm({ ...form, fullName: e.target.value })} required />
          <Input label="Email" type="email" value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} required />
          <Input label="Their first password" type="password" autoComplete="new-password" helperText="At least 8 characters. They can change it after signing in." value={form.newPassword} onChange={(e) => setForm({ ...form, newPassword: e.target.value })} required />
          <Button type="submit" isLoading={busy} disabled={busy || !password}>Add sign-in</Button>
        </form>
      ) : <p className="text-body-sm text-ink-700">Only the HR Admin can change this list.</p>}
    </div>
  );
}
