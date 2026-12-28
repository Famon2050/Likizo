import type { PillStatus } from "../components/ui/StatusPill";

export const statusTone = (status: string): PillStatus => {
  switch (status) {
    case "Approved": return "success";
    case "Returned": return "primary";
    case "Returned (Late)": return "warning";
    case "Absent": return "solid-danger";
    case "Rejected": return "danger";
    case "Registered": return "info";
    default: return "neutral";
  }
};

/** Calendar days from one date to another, counting both. Nought when either is missing or out of order. */
export const spanDays = (start: string, end: string) => (start && end && end >= start ? Math.round((Date.parse(end) - Date.parse(start)) / 86_400_000) + 1 : 0);
