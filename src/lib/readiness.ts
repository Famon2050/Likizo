/** What a new workspace still needs before daily work. Each check reads real data. */
import { invoke } from "@tauri-apps/api/core";

export type ReadyId = "organisation" | "leave" | "holidays" | "people" | "messages" | "backup";

export const READY_ITEMS: { id: ReadyId; label: string; path: string; optional?: boolean }[] = [
  { id: "organisation", label: "Organisation name and details", path: "/settings?tab=general" },
  { id: "leave", label: "Leave types and rules", path: "/settings?tab=leave" },
  { id: "holidays", label: "Public holidays", path: "/holidays" },
  { id: "people", label: "Your employees", path: "/import" },
  { id: "messages", label: "Email for notifications", path: "/messages/email?tab=settings", optional: true },
  { id: "backup", label: "A first backup", path: "/settings?tab=backup" },
];

export async function readiness(): Promise<Partial<Record<ReadyId, boolean>>> {
  const checks: Record<ReadyId, () => Promise<boolean>> = {
    organisation: async () => (await invoke<{ key: string; value: string }[]>("get_settings")).some((s) => s.key === "org_name" && s.value.trim() !== ""),
    leave: async () => (await invoke<unknown[]>("get_leave_type_rows")).length > 0,
    holidays: async () => (await invoke<unknown[]>("get_holidays_for_year", { year: new Date().getFullYear() })).length > 0,
    people: async () => (await invoke<unknown[]>("get_employees")).length > 0,
    messages: async () => Boolean((await invoke<{ emailReady?: boolean }>("get_message_setup")).emailReady),
    backup: async () => Boolean((await invoke<{ last_backup_at?: string | null }>("get_backup_status")).last_backup_at),
  };
  const out: Partial<Record<ReadyId, boolean>> = {};
  // a check that fails is left unknown rather than shown as done or missing
  await Promise.all(READY_ITEMS.map(async ({ id }) => { try { out[id] = await checks[id](); } catch { /* unknown */ } }));
  return out;
}
