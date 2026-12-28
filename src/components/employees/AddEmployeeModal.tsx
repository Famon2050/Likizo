import { format } from "date-fns";
import { useState, useEffect, useRef, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Camera, X } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";
import { Face } from "../ui/Face";
import { LoadError } from "../ui/States";
import { shrinkImage } from "../../lib/image";

interface Option { id: string; name: string; }

/** Tidies a name typed all in one case, and leaves names such as "McDonald" alone. */
const tidyName = (name: string) => name.trim().split(/\s+/)
  .map((w) => (w === w.toLowerCase() || w === w.toUpperCase() ? w.charAt(0).toUpperCase() + w.slice(1).toLowerCase() : w)).join(" ");

const TERMS = ["Permanent", "Contract", "Probation", "Internship"];

const Part = ({ title, children }: { title: string; children: ReactNode }) => (
  <fieldset className="space-y-3">
    <legend className="w-full border-b border-ink-200 pb-1 mb-3 text-h3 font-bold text-ink-900">{title}</legend>
    {children}
  </fieldset>
);

const Choice = ({ label, options, value, onChange }: { label: string; options: string[]; value: string; onChange: (v: string) => void }) => (
  <fieldset>
    <legend className="text-label font-medium text-ink-700 mb-1.5">{label}</legend>
    <div className="flex gap-1 rounded-xl border border-ink-200 p-1">
      {options.map((o) => (
        <label key={o} className={`flex-1 cursor-pointer rounded-lg px-2 py-1.5 text-center text-body-sm has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-emerald-500 ${value === o ? "bg-brand-primary text-white" : "text-ink-700 hover:bg-ink-100"}`}>
          <input type="radio" name={label} className="sr-only" checked={value === o} onChange={() => onChange(o)} />{o}
        </label>
      ))}
    </div>
  </fieldset>
);

export function AddEmployeeModal({ onClose, onSuccess }: { onClose: () => void; onSuccess: () => void }) {
  const [locations, setLocations] = useState<Option[]>([]);
  const [leaveTypes, setLeaveTypes] = useState<Option[]>([]);
  const [known, setKnown] = useState<{ departments: string[]; positions: string[] }>({ departments: [], positions: [] });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [photo, setPhoto] = useState("");
  const [phone, setPhone] = useState("");
  const picture = useRef<HTMLInputElement>(null);
  const [form, setForm] = useState({
    employee_id: "", full_name: "", gender: "Male", terms_of_employment: "Permanent",
    location_id: "", department: "", designation: "", joining_date: format(new Date(), "yyyy-MM-dd"),
    opening_balance: "0", leave_type_id: "", email: "",
  });
  const set = (patch: Partial<typeof form>) => setForm((f) => ({ ...f, ...patch }));

  useEffect(() => {
    const fail = (e: unknown) => setError(String(e));
    invoke<Option[]>("get_locations").then((list) => { setLocations(list); set({ location_id: list[0]?.id ?? "" }); }).catch(fail);
    invoke<Option[]>("get_leave_types").then((list) => { setLeaveTypes(list); set({ leave_type_id: (list.find((l) => l.name.toLowerCase() === "annual") ?? list[0])?.id ?? "" }); }).catch(fail);
    invoke<{ department: string | null; designation: string | null }[]>("get_employees").then((list) => {
      const unique = (values: (string | null)[]) => [...new Set(values.filter((v): v is string => !!v))].sort();
      setKnown({ departments: unique(list.map((e) => e.department)), positions: unique(list.map((e) => e.designation)) });
    }).catch(fail);
  }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault(); setSaving(true); setError("");
    // checked before anything is saved, so a bad number does not leave half a record
    if (phone.trim() && !/^[0-9+ ()-]{1,30}$/.test(phone.trim())) { setError("A phone number uses digits, spaces and + - ( ) only."); setSaving(false); return; }
    const employee_id = form.employee_id.trim() || `TMP-${Date.now().toString().slice(-6)}`;
    try {
      const id = await invoke<string>("create_employee", { emp: { ...form, employee_id, full_name: tidyName(form.full_name), opening_balance: parseFloat(form.opening_balance) || 0 } });
      // the record exists now; a photo or phone that fails can be added from the profile
      if (phone.trim()) await invoke("set_employee_phone", { id, phone }).catch(console.error);
      if (photo) await invoke("set_employee_photo", { id, photo }).catch(console.error);
      onSuccess();
    } catch (err) { setError(String(err)); setSaving(false); }
  };

  const place = locations.find((l) => l.id === form.location_id)?.name;

  return (
    <Modal label="Add new employee" onClose={onClose}>
      <form onSubmit={submit} className="card bg-white w-full max-w-4xl p-0 overflow-hidden grid grid-cols-[1fr_17rem]">
        <div className="p-6 space-y-5 min-w-0">
          <div>
            <h2 className="text-h2 font-bold text-ink-900">Add an employee</h2>
            <p className="text-body-sm text-ink-500">Only the name, location and joining date are needed now.</p>
          </div>
          {error && <LoadError message={error} />}

          <Part title="Who they are">
            <div className="grid grid-cols-[1fr_11rem] gap-3">
              <Input label="Full name" placeholder="e.g. Steven Sylvester" value={form.full_name} onChange={(e) => set({ full_name: e.target.value })} required />
              <Choice label="Gender" options={["Male", "Female"]} value={form.gender} onChange={(gender) => set({ gender })} />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <Input label="Email" type="email" placeholder="name@company.com" value={form.email} onChange={(e) => set({ email: e.target.value })} />
              <Input label="Phone" type="tel" placeholder="+255 7…" value={phone} onChange={(e) => setPhone(e.target.value)} />
            </div>
          </Part>

          <Part title="Their job">
            <div className="grid grid-cols-3 gap-3">
              <Input label="Employee ID" placeholder="Blank for temporary" value={form.employee_id} onChange={(e) => set({ employee_id: e.target.value })} />
              <Input label="Department" list="departments" value={form.department} onChange={(e) => set({ department: e.target.value })} />
              <Input label="Position" list="positions" value={form.designation} onChange={(e) => set({ designation: e.target.value })} />
              <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Location
                <select className="input" value={form.location_id} onChange={(e) => set({ location_id: e.target.value })} required>
                  {locations.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
                </select>
              </label>
              <Input label="Joining date" type="date" value={form.joining_date} onChange={(e) => set({ joining_date: e.target.value })} required />
            </div>
            <datalist id="departments">{known.departments.map((d) => <option key={d} value={d} />)}</datalist>
            <datalist id="positions">{known.positions.map((d) => <option key={d} value={d} />)}</datalist>
            <Choice label="Terms of employment" options={TERMS} value={form.terms_of_employment} onChange={(terms_of_employment) => set({ terms_of_employment })} />
          </Part>

          <Part title="Starting leave balance">
            <div className="grid grid-cols-2 gap-3">
              <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Leave type
                <select className="input" value={form.leave_type_id} onChange={(e) => set({ leave_type_id: e.target.value })} required>
                  {leaveTypes.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
                </select>
              </label>
              <Input label="Days they start with" type="number" step="0.5" value={form.opening_balance} onChange={(e) => set({ opening_balance: e.target.value })} required />
            </div>
          </Part>
        </div>

        <aside aria-label="Staff card preview" className="bg-ink-50 border-l border-ink-200 p-5 flex flex-col gap-4">
          <div className="flex justify-end">
            <button type="button" onClick={onClose} aria-label="Close" className="text-ink-500 hover:text-ink-900"><X className="w-5 h-5" /></button>
          </div>
          <div className="rounded-2xl border border-ink-200 shadow-e3 overflow-hidden text-center" style={{ background: "var(--glass-solid)" }}>
            <div aria-hidden className="mx-auto mt-2 h-2 w-12 rounded-full bg-ink-200" />
            <div className="flex justify-center py-3"><Face name={form.full_name.trim() || "?"} photo={photo} className="w-24 h-24 text-h1" /></div>
            <Button type="button" variant="ghost" size="sm" onClick={() => picture.current?.click()}><Camera className="w-4 h-4" /> {photo ? "Change photo" : "Add photo"}</Button>
            <p className="px-3 text-h3 font-bold text-ink-900 break-words">{form.full_name.trim() ? tidyName(form.full_name) : "Their name"}</p>
            <p className="px-3 text-body-sm text-ink-500">{[form.designation, form.department].filter(Boolean).join(", ") || "Position and department"}</p>
            <p className="px-3 pb-3 text-micro text-ink-500">{[place, form.terms_of_employment].filter(Boolean).join(", ")}</p>
            <p className="bg-brand-primary text-white text-micro px-2 py-1.5 truncate">{form.employee_id.trim() || "Temporary ID"}</p>
          </div>
          <input ref={picture} type="file" accept="image/png,image/jpeg,image/webp" className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (file) shrinkImage(file, 256, "image/jpeg").then(setPhoto).catch((err) => setError(String(err)));
            }} />
          <div className="mt-auto flex flex-col gap-2">
            <Button type="submit" isLoading={saving}>Save employee</Button>
            <Button type="button" variant="ghost" onClick={onClose}>Cancel</Button>
          </div>
        </aside>
      </form>
    </Modal>
  );
}
