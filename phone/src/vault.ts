// Everything kept on the phone is one record, encrypted with a key made from the PIN. The PIN and the
// key are never stored, so without the PIN the record cannot be read.

export interface Vault { salt: string; iv: string; data: string; iterations: number }
/** What is inside, once unlocked. Records from the computer are added from milestone 2. */
export interface Contents { created: string; owner: string }
export interface Store { read(): Promise<Vault | null>; write(v: Vault): Promise<void>; erase(): Promise<void> }

export const PIN_LENGTH = 6;
export const MAX_TRIES = 10;
const ITERATIONS = 600_000;

const to64 = (b: ArrayBuffer | Uint8Array) => btoa(String.fromCharCode(...new Uint8Array(b as ArrayBuffer)));
const from64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

/** Turns away the PINs people guess first. */
export function weakPin(pin: string): string {
  if (!/^\d+$/.test(pin) || pin.length < PIN_LENGTH) return `Use at least ${PIN_LENGTH} digits.`;
  const steps = new Set([...pin].slice(1).map((d, i) => Number(d) - Number(pin[i])));
  if (steps.size === 1 && [0, 1, -1].includes([...steps][0])) return "That PIN is too easy to guess.";
  return "";
}

async function keyFrom(pin: string, salt: Uint8Array<ArrayBuffer>, iterations: number) {
  const base = await crypto.subtle.importKey("raw", new TextEncoder().encode(pin), "PBKDF2", false, ["deriveKey"]);
  return crypto.subtle.deriveKey({ name: "PBKDF2", hash: "SHA-256", salt, iterations }, base, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
}

export async function seal(pin: string, contents: Contents, iterations = ITERATIONS): Promise<Vault> {
  const salt = random(16), iv = random(12);
  const data = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await keyFrom(pin, salt, iterations), new TextEncoder().encode(JSON.stringify(contents)));
  return { salt: to64(salt), iv: to64(iv), data: to64(data), iterations };
}

/** Gives back the contents, or null when the PIN is wrong or the record was altered. */
export async function unseal(pin: string, v: Vault): Promise<Contents | null> {
  try {
    const key = await keyFrom(pin, from64(v.salt), v.iterations);
    const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv: from64(v.iv) }, key, from64(v.data));
    return JSON.parse(new TextDecoder().decode(plain));
  } catch { return null; }
}

export type Attempt = { ok: true; contents: Contents } | { ok: false; left: number };

/** Counts wrong tries and wipes the phone's copy after too many. */
export async function attempt(pin: string, store: Store, tries: { get(): number; set(n: number): void }): Promise<Attempt> {
  const vault = await store.read();
  if (!vault) return { ok: false, left: 0 };
  // counted before checking, so closing the app part way does not give a free try
  const used = tries.get() + 1;
  tries.set(used);
  const contents = await unseal(pin, vault);
  if (contents) { tries.set(0); return { ok: true, contents }; }
  if (used >= MAX_TRIES) { await store.erase(); tries.set(0); return { ok: false, left: 0 }; }
  return { ok: false, left: MAX_TRIES - used };
}

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open("likizo-phone", 1);
    req.onupgradeneeded = () => req.result.createObjectStore("kept");
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function run<T>(mode: IDBTransactionMode, work: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("kept", mode), req = work(tx.objectStore("kept"));
    tx.oncomplete = () => { db.close(); resolve(req.result); };
    tx.onerror = tx.onabort = () => { db.close(); reject(tx.error); };
  });
}

export const phoneStore: Store = {
  read: async () => (await run<Vault | undefined>("readonly", (s) => s.get("vault"))) ?? null,
  write: async (v) => { await run("readwrite", (s) => s.put(v, "vault")); },
  erase: async () => { await run("readwrite", (s) => s.delete("vault")); },
};
