import type { PillStatus } from "../components/ui/StatusPill";

export type Provider = "wesend" | "swalasms";
export const PROVIDER_NAME: Record<Provider, string> = { wesend: "WeSendSMS", swalasms: "SwalaSMS" };
export const providerName = (p: string) => PROVIDER_NAME[p as Provider] ?? "";

export interface SmsAccountSetup { hasToken: boolean; sender: string }

export interface MessageSetup {
  sms: { provider: Provider } & Record<Provider, SmsAccountSetup>;
  options: { smsOnDecision: boolean; reminders: boolean; sendAutomatically: boolean };
  departments: string[];
  emailReady: boolean;
}

export interface Draft {
  requestId: string;
  audience: { kind: "everyone" | "department" | "people"; department: string; employeeIds: string[] };
  email: boolean;
  sms: boolean;
  subject: string;
  body: string;
  smsBody: string;
}

export type Suite = "email" | "sms";

export const newDraft = (suite: Suite = "email"): Draft => ({
  requestId: crypto.randomUUID().slice(0, 36),
  audience: { kind: "everyone", department: "", employeeIds: [] },
  email: suite === "email",
  sms: suite === "sms",
  subject: "",
  body: "",
  smsBody: "",
});

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
export const shortDate = (v: string) => {
  const d = new Date(v);
  return Number.isNaN(d.getTime()) ? "—" : d.toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
};

/** One SMS holds 160 plain characters (70 with other symbols); longer texts are split into parts. */
export function smsParts(text: string): number {
  if (!text) return 0;
  const plain = /^[\x20-\x7E\r\n]*$/.test(text);
  const [single, multi] = plain ? [160, 153] : [70, 67];
  return text.length <= single ? 1 : Math.ceil(text.length / multi);
}

/** "Delivered" is only ever shown when the provider confirms it; WeSendSMS never does. */
export const STATUS: Record<string, [string, PillStatus]> = {
  queued: ["Waiting", "warning"], sending: ["Sending", "info"], sent: ["Sent", "success"], accepted: ["At provider", "info"],
  submitted: ["Sent", "success"], delivered: ["Delivered", "success"], partial: ["Partly sent", "warning"], failed: ["Failed", "danger"],
  needs_review: ["Check with provider", "danger"], skipped: ["No address", "neutral"],
};
export const statusLabel = (s: string): [string, PillStatus] => STATUS[s] ?? [s, "neutral"];

/** A message written by hand can only fill in these two. */
export const usableByHand = (text: string) => [...text.matchAll(/\{\{\s*(\w+)\s*\}\}/g)].every((m) => m[1] === "employee_name" || m[1] === "company");
