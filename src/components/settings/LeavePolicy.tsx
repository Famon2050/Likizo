import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Archive, Plus } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";
import { Empty, LoadError, Notice, Skeleton } from "../ui/States";

interface LeaveTypeRow {
  id: string; name: string; entitlement: number | null; carry_forward: boolean; accrual: string; carry_cap: number | null;
  carry_expiry_months: number | null; notice_days: number | null; max_consecutive_days: number | null; in_use: number;
}
interface Draft { id: string | null; name: string; entitlement: string; accrual: string; carry_forward: boolean; carry_cap: string; carry_expiry_months: string; notice_days: string; max_consecutive_days: string; }

const text = (v: number | null) => (v === null ? "" : String(v));
const toDraft = (r: LeaveTypeRow): Draft => ({ id: r.id, name: r.name, entitlement: text(r.entitlement), accrual: r.accrual, carry_forward: r.carry_forward, carry_cap: text(r.carry_cap), carry_expiry_months: text(r.carry_expiry_months), notice_days: text(r.notice_days), max_consecutive_days: text(r.max_consecutive_days) });
const EMPTY: Draft = { id: null, name: "", entitlement: "", accrual: "none", carry_forward: false, carry_cap: "", carry_expiry_months: "", notice_days: "", max_consecutive_days: "" };
const days = (n: string) => `${n} ${Number(n) === 1 ? "day" : "days"}`;

/** The policy as sentences, so it can be read back before saving. */
export function describe(d: Draft): string[] {
  const name = d.name.trim() || "This leave";
  const out: string[] = [];
  out.push(d.entitlement.trim() ? `${name}: ${days(d.entitlement)} a year.` : `${name} has no yearly allowance.`);
  if (d.accrual === "monthly") out.push("A twelfth is added on the 1st of each month, when automatic accrual is on.");
  else if (d.accrual === "yearly") out.push("The full amount is added each January, when automatic accrual is on.");
  else out.push("Days are not added automatically.");
  if (!d.carry_forward) out.push("Unused days expire on 31 December.");
  else {
    out.push(d.carry_cap.trim() ? `Up to ${days(d.carry_cap)} carry into the next year.` : "All unused days carry into the next year.");
    if (d.carry_expiry_months) out.push(`Carried days expire after ${d.carry_expiry_months} ${d.carry_expiry_months === "1" ? "month" : "months"}.`);
  }
  out.push(Number(d.notice_days) > 0 ? `Ask at least ${days(d.notice_days)} ahead. A later request shows a warning.` : "No notice is required.");
  out.push(Number(d.max_consecutive_days) > 0 ? `One request can cover at most ${days(d.max_consecutive_days)} in a row, weekends included.` : "There is no limit on the length of one request.");
  return out;
}

export function LeavePolicy({ onChanged }: { onChanged?: () => void }) {
  const [rows, setRows] = useState<LeaveTypeRow[] | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const [busy, setBusy] = useState(false);
  const [archiving, setArchiving] = useState(false);

  const load = useCallback(async (select?: string) => {
    try {
      const r = await invoke<LeaveTypeRow[]>("get_leave_type_rows");
      setRows(r);
      const pick = r.find((x) => x.id === select || x.name === select) ?? r[0];
      setDraft(pick ? toDraft(pick) : null);
    } catch (e) { setError(String(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  const change = (patch: Partial<Draft>) => { setSaved(""); setError(""); setDraft((d) => (d ? { ...d, ...patch } : d)); };

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!draft) return;
    setError(""); setSaved("");
    const number = (value: string, label: string, whole = false) => {
      const v = value.trim();
      if (v === "") return null;
      if (!(whole ? /^\d+$/ : /^\d+(\.\d+)?$/).test(v)) throw new Error(`${label} must be ${whole ? "a whole number" : "a number"}, or empty.`);
      return Number(v);
    };
    setBusy(true);
    try {
      await invoke("save_leave_type", { leaveType: {
        id: draft.id, name: draft.name, entitlement: number(draft.entitlement, "Days per year"), accrual: draft.accrual, carry_forward: draft.carry_forward,
        carry_cap: draft.carry_forward ? number(draft.carry_cap, "The carry-forward limit") : null,
        carry_expiry_months: draft.carry_forward ? number(draft.carry_expiry_months, "Expiry", true) : null,
        notice_days: number(draft.notice_days, "Notice days", true),
        max_consecutive_days: number(draft.max_consecutive_days, "Longest single leave", true),
      } });
      await load(draft.id ?? draft.name.trim());
      setSaved("Policy saved.");
      onChanged?.();
    } catch (err) { setError(err instanceof Error ? err.message : String(err)); }
    setBusy(false);
  };

  const archive = async () => {
    setArchiving(false);
    if (!draft?.id) return;
    try { await invoke("archive_leave_type", { id: draft.id }); await load(); onChanged?.(); } catch (err) { setError(String(err)); }
  };

  if (!rows) return error ? <LoadError message={error} onRetry={() => load()} /> : <Skeleton label="Loading leave policy" blocks={["h-72"]} />;
  const current = rows.find((r) => r.id === draft?.id);

  return (
    <div className="grid grid-cols-[11rem_1fr] gap-4">
      <nav aria-label="Leave types" className="space-y-1">
        {rows.map((r) => (
          <button key={r.id} onClick={() => { setError(""); setSaved(""); setDraft(toDraft(r)); }} aria-current={draft?.id === r.id}
            className={`w-full text-left px-3 py-2 rounded-lg text-body-sm font-medium ${draft?.id === r.id ? "bg-emerald-50 text-emerald-500" : "text-ink-700 hover:bg-ink-100"}`}>{r.name}</button>
        ))}
        <Button variant="secondary" size="sm" className="w-full" onClick={() => { setError(""); setSaved(""); setDraft({ ...EMPTY }); }}><Plus className="w-4 h-4 mr-1" /> Add type</Button>
      </nav>

      {!draft ? <Empty>No leave types yet. Add one, or load the standard set under Starter data.</Empty> : (
        <form onSubmit={save} className="space-y-3 min-w-0">
          {error && <LoadError message={error} />}
          {saved && <Notice kind="ok">{saved}</Notice>}
          <div className="grid grid-cols-2 gap-3">
            <Input label="Name" value={draft.name} onChange={(e) => change({ name: e.target.value })} required />
            <Input label="Days per year" inputMode="decimal" value={draft.entitlement} onChange={(e) => change({ entitlement: e.target.value })} />
            <Input label="Notice days" inputMode="numeric" placeholder="None" value={draft.notice_days} onChange={(e) => change({ notice_days: e.target.value })} />
            <Input label="Longest single leave (days)" inputMode="numeric" placeholder="No limit" value={draft.max_consecutive_days} onChange={(e) => change({ max_consecutive_days: e.target.value })} />
            <label className="flex flex-col gap-1.5 col-span-2">
              <span className="text-label text-ink-700 font-medium">Accrual</span>
              <select className="input" value={draft.accrual} onChange={(e) => change({ accrual: e.target.value })}>
                <option value="none">Off</option>
                <option value="monthly">Monthly</option>
                <option value="yearly">Each January</option>
              </select>
            </label>
          </div>
          <label className="flex items-center gap-2 text-body-sm text-ink-900">
            <input type="checkbox" checked={draft.carry_forward} onChange={(e) => change({ carry_forward: e.target.checked })} /> Carry unused days into the next year
          </label>
          {draft.carry_forward && (
            <div className="grid grid-cols-2 gap-3">
              <Input label="Carry at most (days)" inputMode="decimal" placeholder="No limit" value={draft.carry_cap} onChange={(e) => change({ carry_cap: e.target.value })} />
              <label className="flex flex-col gap-1.5">
                <span className="text-label text-ink-700 font-medium">Carried days expire after</span>
                <select className="input" value={draft.carry_expiry_months} onChange={(e) => change({ carry_expiry_months: e.target.value })}>
                  <option value="">Never</option>
                  {[1, 2, 3, 4, 5, 6, 9, 12].map((m) => <option key={m} value={m}>{m} {m === 1 ? "month" : "months"}</option>)}
                </select>
              </label>
            </div>
          )}
          <div className="rounded-lg bg-emerald-50 p-3" aria-live="polite">
            <h3 className="text-label font-semibold text-ink-900 mb-1">In plain words</h3>
            <p className="text-body-sm text-ink-900">{describe(draft).join(" ")}</p>
          </div>
          <div className="flex justify-between items-center">
            {current ? <Button type="button" variant="ghost" size="sm" onClick={() => setArchiving(true)}><Archive className="w-4 h-4 mr-1" /> Archive</Button> : <span />}
            <Button type="submit" isLoading={busy}>{draft.id ? "Save policy" : "Add leave type"}</Button>
          </div>
        </form>
      )}

      {archiving && current && (
        <Modal label="Archive leave type" onClose={() => setArchiving(false)}>
          <div className="bg-white dark:bg-dark-surface rounded-xl shadow-e3 w-full max-w-sm p-6 space-y-4">
            <h2 className="text-h3 font-bold text-ink-900">Archive {current.name}?</h2>
            <p className="text-body-sm text-ink-500">It will no longer be offered for new requests.{current.in_use > 0 ? " Its records and balances are kept." : ""}</p>
            <div className="flex justify-end gap-3">
              <Button variant="ghost" onClick={() => setArchiving(false)}>Cancel</Button>
              <Button variant="danger" onClick={archive}>Archive</Button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
