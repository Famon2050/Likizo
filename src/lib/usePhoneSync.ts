import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { sendLeaveNotices } from "./notify";

export interface PhoneSync { linked: boolean; applied: number; decided: string[] }

/** Runs one exchange with the phone and sends the usual notices for leave it decided. */
export async function syncPhone(force = false): Promise<PhoneSync | undefined> {
  const got = await invoke<PhoneSync>("phone_send", { force });
  got?.decided?.forEach((id) => sendLeaveNotices(id));
  return got;
}

/** Keeps a linked phone up to date while Likizo is open. Does nothing when none is linked. */
export function usePhoneSync() {
  useEffect(() => {
    const send = () => { syncPhone().catch(() => {}); };
    const first = window.setTimeout(send, 8_000), every = window.setInterval(send, 60_000);
    return () => { clearTimeout(first); clearInterval(every); };
  }, []);
}
