import { useState, type FormEvent } from "react";
import type { Person, Snapshot } from "./link";
import { today } from "./views";

export interface Request { employee: string; leaveType: string; start: string; end: string; reason: string; grant: boolean }

/** A leave request taken by phone, message or in person while away from the office. */
export function NewLeave({ data, who, onAdd, onCancel }: { data: Snapshot; who: Person | null; onAdd: (r: Request) => void; onCancel: () => void }) {
  const types = data.types ?? [];
  const [r, setR] = useState<Request>({ employee: who?.id ?? "", leaveType: types[0]?.id ?? "", start: today(), end: today(), reason: "", grant: false });
  const [error, setError] = useState("");
  const set = (change: Partial<Request>) => setR((x) => ({ ...x, ...change }));
  const submit = (e: FormEvent) => {
    e.preventDefault();
    const problem = !r.employee ? "Choose who the leave is for." : !r.leaveType ? "Choose a leave type." : !r.start || !r.end ? "Choose both dates." : r.end < r.start ? "The end date is before the start date." : "";
    if (problem) return setError(problem);
    onAdd(r);
  };
  return (
    <form className="form" onSubmit={submit}>
      <h1>New leave</h1>
      <label>Employee
        <select value={r.employee} onChange={(e) => set({ employee: e.target.value })}>
          <option value="">Choose…</option>
          {data.employees.filter((p) => p.status !== "Left").map((p) => <option key={p.id} value={p.id}>{p.name} ({p.code})</option>)}
        </select>
      </label>
      <label>Leave type
        <select value={r.leaveType} onChange={(e) => set({ leaveType: e.target.value })}>
          {types.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
        </select>
      </label>
      <label>First day away<input type="date" value={r.start} onChange={(e) => set({ start: e.target.value, end: r.end < e.target.value ? e.target.value : r.end })} /></label>
      <label>Last day away<input type="date" value={r.end} min={r.start} onChange={(e) => set({ end: e.target.value })} /></label>
      <label>Reason<textarea value={r.reason} maxLength={500} rows={2} onChange={(e) => set({ reason: e.target.value })} /></label>
      <label className="check"><input type="checkbox" checked={r.grant} onChange={(e) => set({ grant: e.target.checked })} />Grant it now (for emergencies)</label>
      <p>{r.grant ? "The computer checks the balance and rules, then grants it. If a check fails it stays in Intake." : "It goes to Intake on the computer."}</p>
      {types.length === 0 && <p className="error">Update the computer to 1.5.0 and sync once to add leave from here.</p>}
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={types.length === 0}>Save</button>
      <button type="button" className="quiet" onClick={onCancel}>Cancel</button>
    </form>
  );
}

export function Decision({ onGrant, onReject }: { onGrant: () => void; onReject: (reason: string) => void }) {
  const [rejecting, setRejecting] = useState(false);
  const [reason, setReason] = useState("");
  if (rejecting) return (
    <div className="decide-reason">
      <label>Why? (the employee may be told)<input value={reason} maxLength={300} onChange={(e) => setReason(e.target.value)} autoFocus /></label>
      <div className="decide"><button className="quiet" onClick={() => setRejecting(false)}>Back</button><button className="bad" onClick={() => onReject(reason)}>Reject</button></div>
    </div>
  );
  return <div className="decide"><button onClick={onGrant}>Grant</button><button className="quiet" onClick={() => setRejecting(true)}>Reject</button></div>;
}
