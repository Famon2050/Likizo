import { format } from "date-fns";

/** One way of showing a date everywhere: "3 Mar 2025". Takes "yyyy-MM-dd" or a full timestamp. */
export function formatDay(value: string | null | undefined): string {
  if (!value) return "—";
  const d = new Date(value.length === 10 ? `${value}T00:00:00` : value);
  return Number.isNaN(d.getTime()) ? "—" : format(d, "d MMM yyyy");
}
