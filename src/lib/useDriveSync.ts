import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

/** Copies changed records to Google Drive while Likizo is open. Does nothing when that is off. */
export function useDriveSync() {
  useEffect(() => {
    const send = () => { invoke("drive_sync", { force: false })?.catch(() => {}); };
    const first = window.setTimeout(send, 20_000), every = window.setInterval(send, 60_000);
    return () => { clearTimeout(first); clearInterval(every); };
  }, []);
}
