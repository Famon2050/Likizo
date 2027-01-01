// Everything kept on the phone is one record, encrypted with a key made from the password. The password is
// never stored, so without it the record cannot be read.

export interface Vault { salt: string; iv: string; data: string; iterations: number }
export interface Store { read(): Promise<Vault | null>; write(v: Vault): Promise<void>; erase(): Promise<void> }
/** Held in memory only while unlocked, so new records can be saved without asking again. */
export interface Session { save(contents: unknown): Promise<void> }

export const MIN_PASSWORD = 8;
export const MAX_TRIES = 10;
const ITERATIONS = 600_000;

export const to64 = (b: ArrayBuffer | Uint8Array) => {
  const bytes = new Uint8Array(b as ArrayBuffer);
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
};
export const from64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

/** Turns away the passwords people guess first. */
export function weakPassword(password: string): string {
  if (password.length < MIN_PASSWORD) return `Use at least ${MIN_PASSWORD} characters.`;
  if (new Set(password).size < 4 || /^(password|likizo|qwerty)\d*$/i.test(password) || "01234567890123456789".includes(password) || "98765432109876543210".includes(password)) return "That password is too easy to guess.";
  return "";
}

async function keyFrom(password: string, salt: Uint8Array<ArrayBuffer>, iterations: number) {
  const base = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveKey"]);
  return crypto.subtle.deriveKey({ name: "PBKDF2", hash: "SHA-256", salt, iterations }, base, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
}

function session(key: CryptoKey, salt: string, iterations: number, store: Store): Session {
  return {
    save: async (contents) => {
      const iv = random(12);
      const data = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, new TextEncoder().encode(JSON.stringify(contents)));
      await store.write({ salt, iv: to64(iv), data: to64(data), iterations });
    },
  };
}

export async function create(password: string, contents: unknown, store: Store, iterations = ITERATIONS): Promise<Session> {
  const salt = random(16);
  const made = session(await keyFrom(password, salt, iterations), to64(salt), iterations, store);
  await made.save(contents);
  return made;
}

export type Attempt<T> = { ok: true; contents: T; session: Session } | { ok: false; left: number };

/** Counts wrong tries and wipes the phone's copy after too many. */
export async function attempt<T>(password: string, store: Store, tries: { get(): number; set(n: number): void }): Promise<Attempt<T>> {
  const vault = await store.read();
  if (!vault) return { ok: false, left: 0 };
  // counted before checking, so closing the app part way does not give a free try
  const used = tries.get() + 1;
  tries.set(used);
  try {
    const key = await keyFrom(password, from64(vault.salt), vault.iterations);
    const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv: from64(vault.iv) }, key, from64(vault.data));
    tries.set(0);
    return { ok: true, contents: JSON.parse(new TextDecoder().decode(plain)) as T, session: session(key, vault.salt, vault.iterations, store) };
  } catch {
    if (used >= MAX_TRIES) { await store.erase(); tries.set(0); return { ok: false, left: 0 }; }
    return { ok: false, left: MAX_TRIES - used };
  }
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

// "linked" is a new name, so a copy made by the first version (PIN only, no records) is simply left behind
export const phoneStore: Store = {
  read: async () => (await run<Vault | undefined>("readonly", (s) => s.get("linked"))) ?? null,
  write: async (v) => { await run("readwrite", (s) => s.put(v, "linked")); },
  erase: async () => { await run("readwrite", (s) => s.clear()); },
};
