import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FileText, Mail, MessagesSquare, X } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";
import { LoadError } from "../ui/States";
import { PersonPicker, type PickPerson } from "../ui/PersonPicker";
import { LeaveTiles } from "../ui/LeaveTiles";
import { Face } from "../ui/Face";
import { useBalances } from "../../lib/useBalances";
import { spanDays } from "../../lib/status";
import { formatDay } from "../../lib/dates";

export interface FromMail { messageKey: string; fromName: string; fromAddress: string; subject: string; employeeId: string | null; }
type Person = PickPerson;
interface Option { id: string; name: string; }

const NEW = "new";

const CHANNELS = [
  { value: "Paper", label: "Paper form", icon: FileText },
  { value: "Verbal", label: "In person or phone", icon: MessagesSquare },
  { value: "Email", label: "Email", icon: Mail },
];

/** Logs a request by hand, or from a leave email when `mail` is given. */
export function LogRequestModal({ mail, onClose, onLogged }: { mail?: FromMail; onClose: () => void; onLogged: () => void }) {
  const [people, setPeople] = useState<Person[]>([]);
  const [leaveTypes, setLeaveTypes] = useState<Option[]>([]);
  const [locations, setLocations] = useState<Option[]>([]);
  const [who, setWho] = useState("");
  const [form, setForm] = useState({
    first_name: "", middle_name: "", last_name: "", employee_id: "", location_id: "", designation: "",
    leave_type_id: "", reason: mail?.subject ?? "", expected_days: "1", received_via: mail ? "Email" : "Paper", start_date: "", end_date: "",
  });
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const set = (patch: Partial<typeof form>) => setForm((f) => ({ ...f, ...patch }));
  const balances = useBalances(who === NEW ? "" : who);
  // choosing dates fills in the number of days, which can still be changed
  const setDates = (patch: { start_date?: string; end_date?: string }) => setForm((f) => {
    const next = { ...f, ...patch };
    const days = spanDays(next.start_date, next.end_date);
    return days ? { ...next, expected_days: String(days) } : next;
  });

  useEffect(() => {
    const fail = (e: unknown) => setError(String(e));
    invoke<Person[]>("get_employees").then((list) => {
      setPeople(list);
      if (mail?.employeeId) setWho(mail.employeeId);
    }).catch(fail);
    invoke<Option[]>("get_leave_types").then((list) => {
      setLeaveTypes(list);
      // a type named in the subject ("sick leave") is the better first guess
      const named = list.find((l) => mail?.subject.toLowerCase().includes(l.name.toLowerCase()));
      set({ leave_type_id: (named ?? list.find((l) => l.name.toLowerCase() === "annual") ?? list[0])?.id ?? "" });
    }).catch(fail);
    invoke<Option[]>("get_locations").then((list) => { setLocations(list); set({ location_id: list[0]?.id ?? "" }); }).catch(fail);
  }, [mail]);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true); setError("");
    const person = people.find((p) => p.id === who);
    const names = person?.full_name.trim().split(/\s+/) ?? [];
    const item = {
      ...form,
      ...(person ? { first_name: names[0], middle_name: names.slice(1, -1).join(" "), last_name: names.length > 1 ? names[names.length - 1] : "", employee_id: person.employee_id, location_id: "", designation: "" } : {}),
      expected_days: Number(form.expected_days) || null,
      message_key: mail?.messageKey ?? null,
    };
    try {
      await invoke("log_intake", { item });
      onLogged();
    } catch (err) {
      setError(String(err));
      setSaving(false);
    }
  };

  const person = people.find((p) => p.id === who);
  const type = leaveTypes.find((l) => l.id === form.leave_type_id);
  const left = balances && form.leave_type_id ? balances[form.leave_type_id] ?? 0 : null;
  const asked = Number(form.expected_days) || 0;
  const name = person?.full_name ?? [form.first_name, form.last_name].filter(Boolean).join(" ");

  return (
    <Modal label="Log a leave request" onClose={onClose}>
      <form onSubmit={submit} className="card bg-white w-full max-w-4xl p-0 overflow-hidden grid grid-cols-[1fr_17rem]">
        <div className="p-6 space-y-4 min-w-0">
          <div>
            <h2 className="text-h2 font-bold text-ink-900">Log a leave request</h2>
            {mail ? <p className="text-body-sm text-ink-500 break-words">From {mail.fromName || mail.fromAddress}: “{mail.subject}”</p>
              : <p className="text-body-sm text-ink-500">It goes to Intake, where you check it and register it.</p>}
          </div>
          {error && <LoadError message={error} />}

          <PersonPicker label="Who is asking?" people={people} value={who} onChange={setWho} extra={{ id: NEW, label: "Someone not on file yet" }} />
          {mail && !mail.employeeId && who && <p className="text-body-sm text-ink-500">If this person has no email address on file, {mail.fromAddress} will be saved as theirs.</p>}

          {who === NEW && (
            <fieldset className="rounded-xl border border-ink-200 p-3 space-y-3">
              <legend className="px-1 text-label font-medium text-ink-700">New person</legend>
              <div className="grid grid-cols-3 gap-3">
                <Input label="First name" value={form.first_name} onChange={(e) => set({ first_name: e.target.value })} required />
                <Input label="Middle name" value={form.middle_name} onChange={(e) => set({ middle_name: e.target.value })} />
                <Input label="Last name" value={form.last_name} onChange={(e) => set({ last_name: e.target.value })} required />
              </div>
              <div className="grid grid-cols-3 gap-3">
                <Input label="Employee ID (optional)" value={form.employee_id} onChange={(e) => set({ employee_id: e.target.value })} />
                <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Job location
                  <select className="input" value={form.location_id} onChange={(e) => set({ location_id: e.target.value })} required>
                    {locations.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
                  </select>
                </label>
                <Input label="Job position" value={form.designation} onChange={(e) => set({ designation: e.target.value })} required />
              </div>
            </fieldset>
          )}

          <LeaveTiles types={leaveTypes} value={form.leave_type_id} onChange={(id) => set({ leave_type_id: id })} balances={balances} />

          <div className="grid grid-cols-[1fr_1fr_7rem] gap-3">
            <Input label="From (if known)" type="date" value={form.start_date} onChange={(e) => setDates({ start_date: e.target.value })} />
            <Input label="To (if known)" type="date" min={form.start_date || undefined} value={form.end_date} onChange={(e) => setDates({ end_date: e.target.value })} />
            <Input label="Days" type="number" min="0.5" step="0.5" value={form.expected_days} onChange={(e) => set({ expected_days: e.target.value })} required />
          </div>

          {!mail && (
            <fieldset>
              <legend className="text-label font-medium text-ink-700 mb-1.5">How did it arrive?</legend>
              <div className="grid grid-cols-3 gap-2">
                {CHANNELS.map((c) => (
                  <label key={c.value} className={`flex items-center gap-2 cursor-pointer rounded-xl border px-3 py-2 text-body text-ink-900 has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-emerald-500 ${form.received_via === c.value ? "border-emerald-500 bg-emerald-50" : "border-ink-200 hover:bg-ink-50"}`}>
                    <input type="radio" name="channel" className="sr-only" checked={form.received_via === c.value} onChange={() => set({ received_via: c.value })} />
                    <c.icon className="w-4 h-4 text-emerald-500" aria-hidden />{c.label}
                  </label>
                ))}
              </div>
            </fieldset>
          )}

          <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Reason
            <textarea className="input !h-20 py-2" value={form.reason} onChange={(e) => set({ reason: e.target.value })} required />
          </label>
        </div>

        <aside aria-label="Summary" className="bg-ink-50 border-l border-ink-200 p-5 flex flex-col gap-4">
          <div className="flex justify-end">
            <button type="button" onClick={onClose} aria-label="Close" className="text-ink-500 hover:text-ink-900"><X className="w-5 h-5" /></button>
          </div>
          <div className="flex flex-col items-center text-center gap-2">
            <Face name={name || "?"} photo={person?.photo} className="w-20 h-20 text-h2" />
            <p className="text-h3 font-bold text-ink-900 break-words">{name || "No one chosen yet"}</p>
            {person && <p className="text-body-sm text-ink-500">{[person.designation, person.department].filter(Boolean).join(", ")}</p>}
          </div>
          <dl className="divide-y divide-ink-200 text-body-sm">
            {[["Leave", type?.name ?? "Not chosen"], ["From", form.start_date ? formatDay(form.start_date) : "Not known"], ["To", form.end_date ? formatDay(form.end_date) : "Not known"], ["Days asked", String(asked)]].map(([k, v]) => (
              <div key={k} className="flex justify-between gap-2 py-2"><dt className="text-ink-500">{k}</dt><dd className="font-medium text-ink-900 text-right">{v}</dd></div>
            ))}
          </dl>
          {left !== null && (
            <p className={`rounded-xl px-3 py-2 text-body-sm ${asked > left ? "bg-warning-50 text-warning-500" : "bg-success-50 text-success-500"}`}>
              {asked > left ? `Only ${left} days left, ${asked} asked.` : `${left} days left, ${left - asked} after this.`}
            </p>
          )}
          <div className="mt-auto flex flex-col gap-2">
            <Button type="submit" isLoading={saving} disabled={!who}>Log request</Button>
            <Button type="button" variant="ghost" onClick={onClose}>Cancel</Button>
          </div>
        </aside>
      </form>
    </Modal>
  );
}
