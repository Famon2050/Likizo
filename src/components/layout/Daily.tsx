import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { sendLeaveNotices } from "../../lib/notify";

/** Once when the app opens: due reminders, then new form answers if a form is connected and there is internet. */
export function Daily() {
  useEffect(() => {
    Promise.resolve(invoke("queue_reminders")).then(() => sendLeaveNotices()).catch(console.error);
    // offline or not connected is normal here; Intake has a button that says why
    Promise.resolve(invoke("check_form")).catch(() => {});
  }, []);
  return null;
}
