import { format, isValid, parseISO } from "date-fns";

export interface AbsenceRecord { id: string; reference: string; employee_name: string; start_date: string; end_date: string; reporting_date: string; status: string; }
export interface Event { id: string; employee_id: string; employee_name: string; leave_type: string; location_name: string | null; start_date: string; end_date: string; status: string; }

export const fmt = (v: string) => { const d = parseISO(v); return isValid(d) ? format(d, "d MMM") : "no date"; };
export const iso = (d: Date) => format(d, "yyyy-MM-dd");
