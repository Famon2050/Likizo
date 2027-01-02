import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { sendLeaveNotices } from "./notify";

/** Collects approvers' answers and sends the usual notices. Asks the server only while something is out. */
export async function syncApprovals(): Promise<number> {
  const decided = await invoke<string[]>("approval_sync");
  decided?.forEach((id) => sendLeaveNotices(id));
  if (decided?.length) window.dispatchEvent(new Event("likizo:approvals"));
  return decided?.length ?? 0;
}

export function useApprovalSync() {
  useEffect(() => {
    const check = () => { syncApprovals().catch(() => {}); };
    const first = window.setTimeout(check, 12_000), every = window.setInterval(check, 60_000);
    return () => { clearTimeout(first); clearInterval(every); };
  }, []);
}
