// The Supabase edge function: rules in core.ts, here only the database and the two ways of sending.
// Secrets it reads: APPROVE_KEY (long random text, never change it), APPROVE_SETUP_CODE,
// BREVO_API_KEY and SENDER_EMAIL for email, NJIWA_KEY and NJIWA_SENDER for SMS (optional).
import { createClient } from "npm:@supabase/supabase-js@2";
import { handle, Refusal, type Channel, type Env, type Person, type Request as Leave, type Store } from "./core.ts";

const db = createClient(Deno.env.get("SUPABASE_URL")!, Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!, { auth: { persistSession: false } });
const must = <T extends { error: unknown }>(r: T): T => { if (r.error) throw r.error; return r; };
const row = (r: Leave) => ({ id: r.id, org: r.org, ref: r.ref, token: r.token, step: r.step, status: r.status, data: r.data, at: new Date().toISOString() });

const store: Store = {
  async hit(key, limit, seconds) { return must(await db.rpc("approve_hit", { p_key: key, p_limit: limit, p_seconds: seconds })).data === true; },
  async forgive(key) { must(await db.from("approve_hits").delete().eq("key", key)); },
  async org(id) { return must(await db.from("approve_orgs").select("data").eq("id", id).maybeSingle()).data?.data ?? null; },
  async saveOrg(o) { must(await db.from("approve_orgs").upsert({ id: o.id, data: o })); },
  async person(id) { return (must(await db.from("approve_people").select("data").eq("id", id).maybeSingle()).data?.data as Person) ?? null; },
  async savePerson(p) { must(await db.from("approve_people").upsert({ id: p.id, data: p })); },
  async setCode(person, hash, until) { must(await db.from("approve_people").update({ code: hash, code_until: new Date(until).toISOString() }).eq("id", person)); },
  async takeCode(person, hash, now) {
    return (must(await db.from("approve_people").update({ code: null }).eq("id", person).eq("code", hash).gt("code_until", new Date(now).toISOString()).select("id")).data?.length ?? 0) > 0;
  },
  async byToken(hash) { return must(await db.from("approve_requests").select("*").eq("token", hash).maybeSingle()).data as Leave | null; },
  async list(org) { return must(await db.from("approve_requests").select("*").eq("org", org).order("created")).data as Leave[]; },
  async insert(r) {
    // finished requests are not kept for ever
    must(await db.from("approve_requests").delete().neq("status", "open").lt("at", new Date(Date.now() - 45 * 86_400_000).toISOString()));
    must(await db.from("approve_requests").insert(row(r)));
  },
  async update(r, was) { return (must(await db.from("approve_requests").update(row(r)).eq("id", r.id).eq("step", was.step).eq("status", was.status).select("id")).data?.length ?? 0) > 0; },
};

const get = (name: string) => Deno.env.get(name)?.trim() ?? "";
const channels: Channel[] = [];
if (get("BREVO_API_KEY") && get("SENDER_EMAIL")) channels.push("email");
if (get("NJIWA_KEY") && get("NJIWA_SENDER")) channels.push("sms");

const env: Env = {
  store, channels, key: get("APPROVE_KEY"), setupCode: get("APPROVE_SETUP_CODE"), iterations: 600_000, now: () => Date.now(),
  site: get("APPROVE_SITE") || "https://famon2050.github.io/Likizo/approve/",
  async send(channel, to, subject, text) {
    const res = channel === "email"
      ? await fetch("https://api.brevo.com/v3/smtp/email", { method: "POST", headers: { "api-key": get("BREVO_API_KEY"), "content-type": "application/json" }, body: JSON.stringify({ sender: { email: get("SENDER_EMAIL"), name: "Likizo" }, to: [{ email: to }], subject, textContent: text }) })
      : await fetch("https://njiwasms.com/api/v1/sms", { method: "POST", headers: { Authorization: `Bearer ${get("NJIWA_KEY")}`, "content-type": "application/json" }, body: JSON.stringify({ sender_id: get("NJIWA_SENDER"), to: [`+${to.replace(/\D/g, "")}`], message: text }) });
    if (!res.ok) throw new Error(`${channel} refused ${res.status}`);
  },
};

const cors = { "Access-Control-Allow-Origin": "*", "Access-Control-Allow-Headers": "content-type", "Access-Control-Allow-Methods": "POST, OPTIONS" };
const reply = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { ...cors, "Content-Type": "application/json", "Cache-Control": "no-store" } });

Deno.serve(async (req) => {
  if (req.method === "OPTIONS") return new Response(null, { status: 204, headers: cors });
  if (req.method !== "POST") return reply(405, { error: "Not allowed." });
  if (!env.key || env.key.length < 32 || !env.setupCode || !channels.length) return reply(503, { error: "Approvals are not set up on the server yet." });
  const raw = await req.text();
  if (raw.length > 20_000) return reply(413, { error: "Too large." });
  let body: unknown;
  try { body = JSON.parse(raw); } catch { return reply(400, { error: "Unreadable request." }); }
  // the last address is the one Supabase added itself; earlier ones can be made up by the caller
  const ip = req.headers.get("x-forwarded-for")?.split(",").pop()?.trim() || "unknown";
  try { return reply(200, await handle(env, body, ip, req.headers.get("user-agent") ?? "")); }
  catch (e) {
    if (e instanceof Refusal) return reply(e.status, { error: e.message });
    console.error(e);
    return reply(500, { error: "The server had a problem." });
  }
});
