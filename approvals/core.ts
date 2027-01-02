// The approval server's rules, with no database or network of its own so that every rule can be tested.

export type Channel = "email" | "sms";
export type Decision = "approved" | "pending" | "rejected";
export interface Org { id: string; secret: string; name: string }
export interface Person { id: string; org: string; name: string; role: string; email: string; phone: string; password?: { salt: string; hash: string }; devices: string[] }
export interface Answer { step: number; name: string; role: string; decision: Decision; note: string; at: string; device: string; sentTo: string }
export interface Request {
  id: string; org: string; ref: string; token: string; step: number; status: "open" | "approved" | "rejected" | "withdrawn";
  data: { card: string; chain: string[]; answers: Answer[]; expires: number; session?: { hash: string; until: number } };
}
export interface Store {
  /** Counts one attempt and says whether it is still within the limit. Must be atomic. */
  hit(key: string, limit: number, seconds: number): Promise<boolean>;
  forgive(key: string): Promise<void>;
  org(id: string): Promise<Org | null>;
  saveOrg(o: Org): Promise<void>;
  person(id: string): Promise<Person | null>;
  savePerson(p: Person): Promise<void>;
  setCode(person: string, hash: string, until: number): Promise<void>;
  /** True once for the right code in time, then never again. */
  takeCode(person: string, hash: string, now: number): Promise<boolean>;
  byToken(hash: string): Promise<Request | null>;
  list(org: string): Promise<Request[]>;
  insert(r: Request): Promise<void>;
  /** Saves only if nobody has moved it on since it was read. */
  update(r: Request, was: { step: number; status: string }): Promise<boolean>;
}
export interface Env {
  store: Store; channels: Channel[]; key: string; setupCode: string; site: string; now: () => number; iterations: number;
  send: (channel: Channel, to: string, subject: string, text: string) => Promise<void>;
}

export class Refusal extends Error {
  status: number;
  constructor(status: number, message: string) { super(message); this.status = status; }
}

const DAYS = 86_400_000, LINK_LIFE = 7 * DAYS, CODE_LIFE = 5 * 60_000, SESSION_LIFE = 15 * 60_000;
const enc = new TextEncoder(), dec = new TextDecoder();
const to64 = (b: ArrayBuffer | Uint8Array) => btoa(String.fromCharCode(...new Uint8Array(b as ArrayBuffer)));
const from64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));
const token = () => to64(random(32)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
const sha = async (s: string) => to64(await crypto.subtle.digest("SHA-256", enc.encode(s)));
const mac = async (key: string, s: string) => to64(await crypto.subtle.sign("HMAC", await crypto.subtle.importKey("raw", enc.encode(key), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]), enc.encode(s)));
const cardKey = async (key: string) => crypto.subtle.importKey("raw", await crypto.subtle.digest("SHA-256", enc.encode(`card:${key}`)), "AES-GCM", false, ["encrypt", "decrypt"]);
async function lock(key: string, value: unknown) {
  const iv = random(12);
  const body = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await cardKey(key), enc.encode(JSON.stringify(value))));
  return to64(new Uint8Array([...iv, ...body]));
}
async function unlock(key: string, text: string) {
  const all = from64(text);
  return JSON.parse(dec.decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: all.slice(0, 12) }, await cardKey(key), all.slice(12))));
}
async function stretch(env: Env, password: string, salt: string) {
  const base = await crypto.subtle.importKey("raw", enc.encode(password), "PBKDF2", false, ["deriveBits"]);
  const bits = await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: from64(salt), iterations: env.iterations }, base, 256);
  // the server's key is mixed in, so a copy of the table alone is not enough to guess passwords
  return mac(env.key, to64(bits));
}
const same = (a: string, b: string) => a.length === b.length && [...a].reduce((d, c, i) => d | (c.charCodeAt(0) ^ b.charCodeAt(i)), 0) === 0;

const mask = (channel: Channel, to: string) => (channel === "email" ? to.replace(/^(.).*(@.*)$/, "$1•••$2") : `•••${to.slice(-3)}`);
const contact = (p: Person, c: Channel) => (c === "email" ? p.email : p.phone);
const usable = (env: Env, p: Person) => env.channels.filter((c) => contact(p, c));

function text(v: unknown, max: number, what: string, required = true): string {
  if (typeof v !== "string" || v.length > max || (required && !v.trim())) throw new Refusal(400, `${what} is missing or too long.`);
  return v.trim();
}

/** Sends the next person their own link. The message carries nothing about the employee. */
async function invite(env: Env, r: Request, orgName: string) {
  const person = (await env.store.person(r.data.chain[r.step]))!;
  const t = token();
  r.token = await sha(t);
  r.data.expires = env.now() + LINK_LIFE;
  delete r.data.session;
  return { link: `${env.site}#${t}`, person, deliver: async () => {
    let sent = false;
    for (const c of usable(env, person)) {
      await env.send(c, contact(person, c), `${orgName}: a leave request needs your decision`, `${orgName} asks you to decide on a leave request. Open it here within 7 days: ${env.site}#${t}\nNever share your code or password.`).then(() => { sent = true; }).catch(() => {});
    }
    return sent;
  } };
}

// ------------------------------------------------------------- the computer

async function asOrg(env: Env, body: any): Promise<Org> {
  const org = await env.store.org(text(body.org, 64, "Organisation"));
  if (!org || !same(org.secret, await sha(text(body.secret, 128, "Secret")))) throw new Refusal(401, "This computer is not connected. Connect it again.");
  return org;
}

async function register(env: Env, body: any, ip: string) {
  if (!(await env.store.hit(`register:${ip}`, 5, 3600))) throw new Refusal(429, "Too many tries. Wait an hour.");
  if (!same(await sha(String(body.setupCode ?? "")), await sha(env.setupCode))) throw new Refusal(401, "That setup code is not right.");
  const id = text(body.org, 64, "Organisation"), secret = text(body.secret, 128, "Secret");
  if (!/^[0-9a-f]{32}$/.test(id) || secret.length < 32) throw new Refusal(400, "Bad registration.");
  await env.store.saveOrg({ id, secret: await sha(secret), name: text(body.name, 100, "Name") });
  return { ok: true, channels: env.channels };
}

async function savePerson(env: Env, org: Org, raw: any): Promise<Person> {
  const id = `${org.id}:${text(raw.id, 64, "Approver")}`;
  const next: Person = { id, org: org.id, name: text(raw.name, 100, "Name"), role: text(raw.role ?? "", 100, "Job", false), email: text(raw.email ?? "", 200, "Email", false).toLowerCase(), phone: text(raw.phone ?? "", 30, "Phone", false), devices: [] };
  if (!usable(env, next).length) throw new Refusal(400, `${next.name} needs ${env.channels.includes("sms") ? "an email or phone number" : "an email address"}.`);
  const old = await env.store.person(id);
  if (old) {
    const moved = old.email !== next.email || old.phone !== next.phone;
    // a changed contact starts over, and the old one is told, so nobody can quietly take an approver's place
    if (!moved) { next.password = old.password; next.devices = old.devices; }
    else for (const c of usable(env, old)) await env.send(c, contact(old, c), `${org.name}: your approval contact changed`, `The email or phone used for your leave approvals at ${org.name} was changed. If you did not expect this, speak to your administrator.`).catch(() => {});
  }
  await env.store.savePerson(next);
  return next;
}

async function submit(env: Env, body: any) {
  const org = await asOrg(env, body);
  const ref = text(body.ref, 64, "Request");
  if (!(await env.store.hit(`send:${org.id}`, 40, 3600))) throw new Refusal(429, "Too many requests sent this hour.");
  if (!Array.isArray(body.chain) || body.chain.length < 1 || body.chain.length > 3) throw new Refusal(400, "Choose one to three approvers.");
  if (JSON.stringify(body.card ?? null).length > 4000 || typeof body.card !== "object" || !body.card) throw new Refusal(400, "The card is missing or too long.");
  const chain: string[] = [];
  for (const raw of body.chain) chain.push((await savePerson(env, org, raw)).id);
  for (const old of (await env.store.list(org.id)).filter((r) => r.ref === ref && r.status === "open")) await env.store.update({ ...old, status: "withdrawn" }, old);
  const r: Request = { id: crypto.randomUUID(), org: org.id, ref, token: "", step: 0, status: "open", data: { card: await lock(env.key, body.card), chain, answers: [], expires: 0 } };
  const next = await invite(env, r, org.name);
  await env.store.insert(r);
  return { link: next.link, sent: await next.deliver() };
}

/** The newest request for each leave record. */
async function latest(env: Env, org: string) {
  const byRef = new Map<string, Request>();
  for (const r of await env.store.list(org)) byRef.set(r.ref, r);
  return byRef;
}

async function poll(env: Env, body: any) {
  const org = await asOrg(env, body);
  const out = [];
  for (const r of (await latest(env, org.id)).values()) {
    const person = await env.store.person(r.data.chain[r.step]);
    out.push({ ref: r.ref, status: r.status, step: r.step, steps: r.data.chain.length, waitingOn: person?.name ?? "", expired: r.status === "open" && env.now() > r.data.expires, answers: r.data.answers });
  }
  return { requests: out, channels: env.channels };
}

async function change(env: Env, body: any, what: "withdraw" | "resend") {
  const org = await asOrg(env, body);
  const r = (await latest(env, org.id)).get(text(body.ref, 64, "Request"));
  if (!r || r.status !== "open") throw new Refusal(409, "That request is no longer open.");
  const was = { step: r.step, status: r.status };
  if (what === "withdraw") {
    if (!(await env.store.update({ ...r, status: "withdrawn" }, was))) throw new Refusal(409, "It was just answered. Check again.");
    return { ok: true };
  }
  if (!(await env.store.hit(`send:${org.id}`, 40, 3600))) throw new Refusal(429, "Too many requests sent this hour.");
  const next = await invite(env, r, org.name);
  if (!(await env.store.update(r, was))) throw new Refusal(409, "It was just answered. Check again.");
  return { link: next.link, sent: await next.deliver() };
}

// ------------------------------------------------------------- the approver

async function visit(env: Env, body: any) {
  const r = await env.store.byToken(await sha(text(body.token, 100, "Link")));
  if (!r) throw new Refusal(404, "This link is not valid. It may have been replaced by a newer one.");
  if (r.status === "withdrawn") throw new Refusal(410, "This request was withdrawn. There is nothing to do.");
  if (r.status !== "open") throw new Refusal(410, "This request has already been decided.");
  if (env.now() > r.data.expires) throw new Refusal(410, "This link has expired. Ask for a new one.");
  const person = (await env.store.person(r.data.chain[r.step]))!;
  const org = (await env.store.org(r.org))!;
  return { r, person, org };
}

const deviceHash = (env: Env, device: unknown) => mac(env.key, `device:${String(device ?? "")}`);

async function open(env: Env, body: any) {
  const { person, org } = await visit(env, body);
  return {
    organisation: org.name, name: person.name, hasPassword: !!person.password,
    knownDevice: person.devices.includes(await deviceHash(env, body.device)),
    channels: usable(env, person).map((c) => ({ channel: c, to: mask(c, contact(person, c)) })),
  };
}

async function sendCode(env: Env, body: any) {
  const { person, org } = await visit(env, body);
  const channel = usable(env, person).find((c) => c === body.channel);
  if (!channel) throw new Refusal(400, "Choose where to send the code.");
  if (!(await env.store.hit(`code:${person.id}`, 3, 900))) throw new Refusal(429, "Three codes were sent already. Wait 15 minutes.");
  // six digits with every number equally likely
  let n = 0;
  do { n = crypto.getRandomValues(new Uint32Array(1))[0]; } while (n >= 4_294_000_000);
  const code = String(n % 1_000_000).padStart(6, "0");
  await env.store.setCode(person.id, await mac(env.key, `code:${person.id}:${code}`), env.now() + CODE_LIFE);
  await env.send(channel, contact(person, channel), `${org.name}: your code is ${code}`, `Your code is ${code}. It works once, for 5 minutes. ${org.name} will never ask you to share it.`)
    .catch(() => { throw new Refusal(502, "The code could not be sent. Try again."); });
  return { ok: true };
}

async function enter(env: Env, body: any) {
  const { r, person } = await visit(env, body);
  if (!(await env.store.hit(`try:${person.id}`, 5, 900))) throw new Refusal(429, "Too many wrong tries. Wait 15 minutes.");
  const password = typeof body.password === "string" ? body.password.slice(0, 200) : "";
  const known = person.devices.includes(await deviceHash(env, body.device));
  const creating = !person.password || body.reset === true;
  const wrong = new Refusal(401, "That code or password is not right.");
  if (creating && (password.length < 10 || new Set(password).size < 5)) {
    await env.store.forgive(`try:${person.id}`);
    throw new Refusal(400, "Use at least 10 characters, not all alike.");
  }
  if (!creating && !same(await stretch(env, password, person.password!.salt), person.password!.hash)) throw wrong;
  // a new password or a new device also needs a code
  if ((creating || !known) && !(await env.store.takeCode(person.id, await mac(env.key, `code:${person.id}:${String(body.code ?? "")}`), env.now()))) throw wrong;

  if (creating) {
    const salt = to64(random(16));
    person.password = { salt, hash: await stretch(env, password, salt) };
    // a new password forgets every device that knew the old one
    person.devices = [];
  }
  const device = known && !creating ? String(body.device) : token();
  if (!person.devices.includes(await deviceHash(env, device))) person.devices = [...person.devices, await deviceHash(env, device)].slice(-5);
  await env.store.savePerson(person);
  await env.store.forgive(`try:${person.id}`);

  const session = token();
  r.data.session = { hash: await sha(session), until: env.now() + SESSION_LIFE };
  if (!(await env.store.update(r, r))) throw new Refusal(409, "This request just changed. Open the link again.");
  return { session, device, card: await unlock(env.key, r.data.card), earlier: r.data.answers.map(({ name, role, decision, note, at }) => ({ name, role, decision, note, at })), step: r.step, steps: r.data.chain.length };
}

async function answer(env: Env, body: any, agent: string) {
  const { r, person, org } = await visit(env, body);
  const s = r.data.session;
  if (!s || env.now() > s.until || !same(s.hash, await sha(String(body.session ?? "")))) throw new Refusal(401, "Please sign in again.");
  const decision = body.decision as Decision;
  if (!["approved", "pending", "rejected"].includes(decision)) throw new Refusal(400, "Choose Approve, Pending or Reject.");
  const note = text(body.note ?? "", 500, "Note", false);
  const was = { step: r.step, status: r.status };
  const channels = usable(env, person).map((c) => contact(person, c)).join(", ");
  const entry: Answer = { step: r.step, name: person.name, role: person.role, decision, note, at: new Date(env.now()).toISOString(), device: agent.slice(0, 160), sentTo: channels };
  // "pending" may be said more than once; only the latest is kept
  r.data.answers = [...r.data.answers.filter((a) => !(a.step === r.step && a.decision === "pending")), entry];
  delete r.data.session;
  let next: Awaited<ReturnType<typeof invite>> | null = null;
  if (decision === "rejected") r.status = "rejected";
  else if (decision === "approved") {
    if (r.step + 1 < r.data.chain.length) { r.step += 1; next = await invite(env, r, org.name); }
    else r.status = "approved";
  }
  if (!(await env.store.update(r, was))) throw new Refusal(409, "This request just changed. Open the link again.");
  if (next) await next.deliver();
  return { ok: true };
}

export async function handle(env: Env, body: any, ip: string, agent: string): Promise<unknown> {
  const computer: Record<string, () => Promise<unknown>> = {
    register: () => register(env, body, ip), send: () => submit(env, body), poll: () => poll(env, body),
    withdraw: () => change(env, body, "withdraw"), resend: () => change(env, body, "resend"),
  };
  const approver: Record<string, () => Promise<unknown>> = { open: () => open(env, body), code: () => sendCode(env, body), enter: () => enter(env, body), answer: () => answer(env, body, agent) };
  const action = String(body?.action ?? "");
  if (Object.hasOwn(computer, action)) return computer[action]();
  if (Object.hasOwn(approver, action)) {
    if (!(await env.store.hit(`ip:${ip}`, 60, 60))) throw new Refusal(429, "Too many requests. Wait a minute.");
    return approver[action]();
  }
  throw new Refusal(400, "Unknown request.");
}
