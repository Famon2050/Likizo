import { format, isValid, parseISO } from "date-fns";
import { initials } from "../ui/Avatar";

export interface Person {
  id: string; employee_id: string; full_name: string; location_name: string | null; department: string | null;
  designation: string | null; status: string; current_balance: number; email: string | null; phone: string | null;
  photo: string | null; joining_date: string | null; on_leave_until: string | null; next_leave_from: string | null;
}

export const fmtDate = (v: string | null | undefined, pattern = "d MMM yyyy") => {
  if (!v) return "Not recorded";
  const d = parseISO(v);
  return isValid(d) ? format(d, pattern) : "Not recorded";
};

export function Face({ person, size = "w-11 h-11", away = false }: { person: { full_name: string; photo: string | null }; size?: string; away?: boolean }) {
  return (
    <span className={`${size} shrink-0 rounded-full overflow-hidden bg-emerald-50 text-emerald-500 flex items-center justify-center font-bold border-2 ${away ? "border-sand-500" : "border-transparent"}`}>
      {person.photo ? <img src={person.photo} alt="" className="w-full h-full object-cover" /> : initials(person.full_name)}
    </span>
  );
}
