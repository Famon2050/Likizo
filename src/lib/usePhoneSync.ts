import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

/** Keeps a linked phone up to date while Likizo is open. Does nothing when none is linked. */
export function usePhoneSync() {
  useEffect(() => {
    const send = () => { invoke("phone_send")?.catch(() => {}); };
    const first = window.setTimeout(send, 15_000), every = window.setInterval(send, 5 * 60_000);
    return () => { clearTimeout(first); clearInterval(every); };
  }, []);
}
