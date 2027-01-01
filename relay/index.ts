// The meeting point between a linked phone and its computer. It only ever holds text locked with a key it
// never sees. A mailbox number is 32 random hex characters, known to those two devices only.
import { createClient } from "npm:@supabase/supabase-js@2";

const db = createClient(Deno.env.get("SUPABASE_URL")!, Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!, { auth: { persistSession: false } });
const LARGEST = 4_000_000, MOST_ROWS = 400;
const cors = { "Access-Control-Allow-Origin": "*", "Access-Control-Allow-Headers": "content-type", "Access-Control-Allow-Methods": "POST, OPTIONS" };
const reply = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { ...cors, "Content-Type": "application/json", "Cache-Control": "no-store" } });

Deno.serve(async (req) => {
  if (req.method === "OPTIONS") return new Response(null, { status: 204, headers: cors });
  if (req.method !== "POST") return reply(405, { error: "Not allowed." });
  if (Number(req.headers.get("content-length") ?? 0) > LARGEST + 1000) return reply(413, { error: "Too large." });
  const { box, slot, body } = await req.json().catch(() => ({}));
  if (!/^[0-9a-f]{32}$/.test(box ?? "") || !["hello", "data", "changes"].includes(slot)) return reply(400, { error: "Unknown mailbox." });

  if (body === undefined) {
    const got = await db.from("relay").select("body").eq("box", box).eq("slot", slot).maybeSingle();
    if (got.error) return reply(502, { error: "The relay had a problem." });
    return reply(200, { body: got.data?.body ?? null });
  }
  if (typeof body !== "string" || body.length > LARGEST) return reply(413, { error: "Too large." });
  await db.from("relay").delete().lt("at", new Date(Date.now() - 45 * 86_400_000).toISOString());
  const own = await db.from("relay").select("slot", { count: "exact", head: true }).eq("box", box);
  if (!own.count) {
    const all = await db.from("relay").select("slot", { count: "exact", head: true });
    if ((all.count ?? 0) >= MOST_ROWS) return reply(503, { error: "The relay is full." });
  }
  const put = await db.from("relay").upsert({ box, slot, body, at: new Date().toISOString() });
  return put.error ? reply(502, { error: "The relay had a problem." }) : reply(200, { ok: true });
});
