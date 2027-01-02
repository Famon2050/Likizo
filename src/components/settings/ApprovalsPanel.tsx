import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice } from "../ui/States";

interface Person { id: string; name: string; role: string; email: string; phone: string }
interface Setup { people: Person[]; routes: Record<string, string[]> }
interface View { connected: boolean; channels: string[]; setup: Setup; departments: string[] }

export function ApprovalsPanel() {
  const [view, setView] = useState<View | null>(null);
  const [setup, setSetup] = useState<Setup>({ people: [], routes: {} });
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState("");

  const load = useCallback(() => invoke<View>("approval_view").then((v) => { setView(v); setSetup(v.setup); }), []);
  useEffect(() => { load()?.catch((e) => setError(String(e))); }, [load]);

  const run = async (action: () => Promise<unknown>, message: string) => {
    setBusy(true); setError(""); setDone("");
    try { await action(); setPassword(""); setCode(""); await load(); setDone(message); } catch (e) { setError(String(e)); }
    setBusy(false);
  };

  // approvers not yet saved need an id so that routes can point at them
  const add = () => setSetup((s) => ({ ...s, people: [...s.people, { id: crypto.randomUUID(), name: "", role: "", email: "", phone: "" }] }));
  const edit = (id: string, change: Partial<Person>) => setSetup((s) => ({ ...s, people: s.people.map((p) => (p.id === id ? { ...p, ...change } : p)) }));
  const remove = (id: string) => setSetup((s) => ({ people: s.people.filter((p) => p.id !== id), routes: Object.fromEntries(Object.entries(s.routes).map(([k, v]) => [k, v.filter((x) => x !== id)])) }));
  const choose = (department: string, step: number, id: string) => setSetup((s) => {
    const route = [...(s.routes[department] ?? [])];
    if (id) route[step] = id; else route.splice(step, 1);
    return { ...s, routes: { ...s.routes, [department]: route.filter(Boolean) } };
  });

  if (!view) return error ? <LoadError message={error} /> : <p className="text-body-sm text-ink-500">Loading…</p>;

  return (
    <div className="space-y-4">
      <div>
        <h2 className="text-h2 font-bold text-ink-900">Approvals</h2>
        <p className="text-body-sm text-ink-500">Send a leave request to whoever approves it. They answer on a web page with their own password and a code, and the proof is kept on the employee's record.</p>
      </div>
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}

      <form className="card space-y-3" onSubmit={(e) => { e.preventDefault(); run(() => invoke("approval_connect", { setupCode: code, password }), "Connected to the approval server."); }}>
        <h3 className="text-body font-semibold text-ink-900">{view.connected ? `Connected. Codes go by ${view.channels.join(" and ") || "email"}.` : "Connect to the approval server"}</h3>
        <Input label="Setup code" type="password" autoComplete="off" value={code} onChange={(e) => setCode(e.target.value)} helperText="Given by whoever set up the server. Needed once, or after the server's settings change." />
        <Input label="Your Likizo password" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />
        <Button type="submit" variant="secondary" isLoading={busy} disabled={busy || !code || !password}>{view.connected ? "Connect again" : "Connect"}</Button>
      </form>

      <form className="card space-y-4" onSubmit={(e) => { e.preventDefault(); run(() => invoke("approval_save_setup", { setup, password }), "Approvers saved."); }}>
        <h3 className="text-body font-semibold text-ink-900">Approvers</h3>
        {setup.people.length === 0 && <p className="text-body-sm text-ink-500">Nobody yet.</p>}
        {setup.people.map((p) => (
          <div key={p.id} className="grid grid-cols-2 gap-2 border-b border-ink-200 dark:border-dark-border pb-3">
            <Input label="Name" value={p.name} onChange={(e) => edit(p.id, { name: e.target.value })} />
            <Input label="Job" value={p.role} onChange={(e) => edit(p.id, { role: e.target.value })} />
            <Input label="Email" type="email" value={p.email} onChange={(e) => edit(p.id, { email: e.target.value })} />
            <Input label="Phone" value={p.phone} placeholder="+2557…" onChange={(e) => edit(p.id, { phone: e.target.value })} />
            <div><Button type="button" variant="ghost" size="sm" onClick={() => remove(p.id)}>Remove {p.name || "this person"}</Button></div>
          </div>
        ))}
        <Button type="button" variant="secondary" size="sm" onClick={add}>Add an approver</Button>

        <h3 className="text-body font-semibold text-ink-900">Who approves, in order</h3>
        {["", ...view.departments].map((d) => (
          <fieldset key={d} className="flex flex-wrap items-center gap-2">
            <legend className="text-label font-medium text-ink-700 mb-1">{d || "Everyone (unless set below)"}</legend>
            {[0, 1, 2].map((step) => (
              <select key={step} aria-label={`${d || "Everyone"}, approver ${step + 1}`} disabled={step > (setup.routes[d]?.length ?? 0)} value={setup.routes[d]?.[step] ?? ""} onChange={(e) => choose(d, step, e.target.value)}
                className="h-10 px-2 rounded-md border border-ink-200 dark:border-dark-border bg-white dark:bg-dark-bg text-body-sm text-ink-900 dark:text-dark-text disabled:opacity-40">
                <option value="">{step === 0 ? (d ? "Same as everyone" : "Nobody") : "Then nobody"}</option>
                {setup.people.map((p) => <option key={p.id} value={p.id}>{p.name || "Unnamed"}</option>)}
              </select>
            ))}
          </fieldset>
        ))}
        <Input label="Confirm with your Likizo password" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />
        <Button type="submit" isLoading={busy} disabled={busy || !password}>Save approvers</Button>
      </form>
    </div>
  );
}
