// What the screens show, worked out from the records. No screen code here, so it can be tested.
import type { Leave, Snapshot } from "./link.ts";

export const today = (now = new Date()) => `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;

export function summary(s: Snapshot, day: string) {
  const byStart = (a: Leave, b: Leave) => (a.start ?? "").localeCompare(b.start ?? "");
  const approved = s.leave.filter((l) => l.status === "Approved" && l.start && l.end);
  return {
    away: approved.filter((l) => l.start! <= day && day <= l.end!).sort(byStart),
    coming: approved.filter((l) => l.start! > day).sort(byStart),
    waiting: s.leave.filter((l) => l.status === "Registered").sort(byStart),
    staff: s.employees.filter((e) => e.status === "Active").length,
  };
}

export const niceDay = (iso: string | null) => (iso ? new Date(`${iso.slice(0, 10)}T12:00:00`).toLocaleDateString(undefined, { day: "numeric", month: "short" }) : "?");
