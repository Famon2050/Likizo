import { invoke } from "@tauri-apps/api/core";

/**
 * Sends the messages a change just created, if automatic sending is on. Anything that cannot go now
 * stays in the outbox with its reason, so a failure here is not worth interrupting the person for.
 */
export function sendLeaveNotices(applicationId: string | null = null): void {
  invoke("send_outbox", { applicationId, automatic: true })?.catch?.((e) => console.error(e));
}
