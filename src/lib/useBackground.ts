import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

const SMS_EVERY_MS = 60_000;
const BACKUP_EVERY_MS = 30 * 60_000;

/** While someone is signed in: follow texts that are on their way, and make the day's backup. */
export function useBackground() {
  useEffect(() => {
    // a failure here is shown where it matters (the outbox, the backup page), not as a pop-up
    const texts = () => invoke<number>("refresh_sms").then((n) => { if (n > 0) window.dispatchEvent(new Event("likizo:sms-checked")); }).catch(() => {});
    const backup = () => invoke("run_auto_backup").catch(() => {}).finally(() => window.dispatchEvent(new Event("likizo:backup-checked")));
    texts(); backup();
    const a = setInterval(texts, SMS_EVERY_MS);
    const b = setInterval(backup, BACKUP_EVERY_MS);
    return () => { clearInterval(a); clearInterval(b); };
  }, []);
}
