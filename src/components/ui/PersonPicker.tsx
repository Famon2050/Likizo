import { useId, useState } from "react";
import { Search } from "lucide-react";
import { Face } from "./Face";

export interface PickPerson { id: string; employee_id: string; full_name: string; department?: string | null; designation?: string | null; photo?: string | null; }

/** Find one person by typing part of their name, number or department. */
export function PersonPicker({ label, people, value, onChange, extra }: {
  label: string; people: PickPerson[]; value: string; onChange: (id: string) => void;
  /** A last choice that is not a person, such as someone not on file. */
  extra?: { id: string; label: string };
}) {
  const id = useId();
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const chosen = people.find((p) => p.id === value);
  const q = query.trim().toLowerCase();
  const found = people.filter((p) => `${p.full_name} ${p.employee_id} ${p.department ?? ""}`.toLowerCase().includes(q)).slice(0, 8);
  const options = [...found.map((p) => p.id), ...(extra ? [extra.id] : [])];

  const pick = (next: string) => { onChange(next); setOpen(false); setQuery(""); };
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault(); setOpen(true);
      setAt((n) => (options.length ? (n + (e.key === "ArrowDown" ? 1 : -1) + options.length) % options.length : 0));
    } else if (e.key === "Enter" && open) {
      e.preventDefault();
      if (options[at]) pick(options[at]);
    } else if (e.key === "Escape" && open) {
      e.preventDefault(); e.stopPropagation(); setOpen(false);
    }
  };

  const shown = chosen ? chosen.full_name : extra && value === extra.id ? extra.label : "";
  const row = (n: number) => `flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left cursor-pointer ${n === at ? "bg-emerald-50" : ""}`;

  return (
    <div className="relative flex flex-col gap-1.5">
      <label htmlFor={id} className="text-label font-medium text-ink-700">{label}</label>
      <div className="relative flex items-center">
        {chosen ? <Face name={chosen.full_name} photo={chosen.photo} className="absolute left-2 w-7 h-7 text-micro" /> : <Search className="absolute left-3 w-4 h-4 text-ink-500" aria-hidden />}
        <input id={id} role="combobox" aria-expanded={open} aria-controls={`${id}-list`} aria-autocomplete="list" aria-activedescendant={open && options[at] ? `${id}-${options[at]}` : undefined}
          className="input !h-11 !pl-11" autoComplete="off" placeholder="Type a name, staff number or department"
          value={open ? query : shown} onKeyDown={key}
          onFocus={() => { setOpen(true); setAt(0); }} onClick={() => setOpen(true)} onBlur={() => { setOpen(false); setQuery(""); }}
          onChange={(e) => { setQuery(e.target.value); setOpen(true); setAt(0); }} />
      </div>
      {open && (
        <ul id={`${id}-list`} role="listbox" aria-label={label} className="absolute top-full z-20 mt-1 w-full max-h-64 overflow-y-auto rounded-xl border border-ink-200 p-1 shadow-e3" style={{ background: "var(--glass-solid)" }}>
          {found.map((p, n) => (
            <li key={p.id} id={`${id}-${p.id}`} role="option" aria-selected={p.id === value} className={row(n)} onMouseDown={(e) => { e.preventDefault(); pick(p.id); }} onMouseEnter={() => setAt(n)}>
              <Face name={p.full_name} photo={p.photo} />
              <span className="min-w-0">
                <span className="block truncate text-body font-medium text-ink-900">{p.full_name}</span>
                <span className="block truncate text-micro text-ink-500">{[p.employee_id, p.designation, p.department].filter(Boolean).join(", ")}</span>
              </span>
            </li>
          ))}
          {extra && (
            <li id={`${id}-${extra.id}`} role="option" aria-selected={value === extra.id} className={row(found.length)} onMouseDown={(e) => { e.preventDefault(); pick(extra.id); }} onMouseEnter={() => setAt(found.length)}>
              <span className="text-body font-medium text-emerald-500">{extra.label}</span>
            </li>
          )}
          {found.length === 0 && !extra && <li role="presentation" className="px-3 py-2 text-body-sm text-ink-500">Nobody matches.</li>}
        </ul>
      )}
    </div>
  );
}
