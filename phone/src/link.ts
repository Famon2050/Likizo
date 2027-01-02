// Talking to the computer through the relay. Both ends lock everything with the key from the code.
import { from64, to64 } from "./vault.ts";

export const RELAY = "https://bzaacwhmhobrhmyrdvfi.supabase.co/functions/v1/relay";
export interface Link { box: string; key: string }

export interface Person { id: string; code: string; name: string; department: string | null; designation: string | null; location: string | null; status: string; email: string | null; phone: string | null }
export interface Leave { id?: string; reference: string; employee: string; type: string | null; start: string | null; end: string | null; days: number | null; status: string }
export interface Snapshot {
  v: 1; at: string; organisation: string;
  employees: Person[];
  balances: { employee: string; type: string; days: number }[];
  leave: Leave[];
  holidays: { name: string; date: string }[];
  types?: { id: string; name: string }[];
  done?: { id: string; ok: boolean; message: string }[];
}
export type Message = Snapshot | { unlinked: true };

export function readCode(text: string): Link | null {
  const found = /^likizo1\.([0-9a-f]{32})\.([A-Za-z0-9_-]{43})$/.exec(text.trim());
  return found ? { box: found[1], key: found[2] } : null;
}

const keyFor = (key: string, use: KeyUsage) => crypto.subtle.importKey("raw", from64(key.replace(/-/g, "+").replace(/_/g, "/") + "="), "AES-GCM", false, [use]);

export async function lock(key: string, value: unknown): Promise<string> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const sealed = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await keyFor(key, "encrypt"), new TextEncoder().encode(JSON.stringify(value))));
  const all = new Uint8Array(12 + sealed.length);
  all.set(iv); all.set(sealed, 12);
  return to64(all);
}

export async function unlock<T>(key: string, text: string): Promise<T> {
  const bytes = from64(text);
  const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv: bytes.slice(0, 12) }, await keyFor(key, "decrypt"), bytes.slice(12));
  return JSON.parse(new TextDecoder().decode(plain)) as T;
}

async function relay(link: Link, slot: "hello" | "data" | "changes", body?: string): Promise<string | null> {
  const res = await fetch(RELAY, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ box: link.box, slot, body }), cache: "no-store", signal: AbortSignal.timeout(30_000) });
  const got = await res.json();
  if (!res.ok) throw new Error(got.error ?? "The link service had a problem.");
  return got.body ?? null;
}

export const sayHello = async (link: Link, device: string) => { await relay(link, "hello", await lock(link.key, { device })); };

/** The latest the computer left for this phone, or null if there is nothing yet. */
export async function fetchLatest(link: Link): Promise<Message | null> {
  const text = await relay(link, "data");
  return text ? unlock<Message>(link.key, text) : null;
}

export const sendChanges = async (link: Link, ops: unknown[]) => { await relay(link, "changes", await lock(link.key, { ops })); };
