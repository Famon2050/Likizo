import assert from "node:assert/strict";
import { handle, type Env } from "./core.ts";
import { memoryStore } from "./memory.ts";

let clock = Date.parse("2027-01-02T08:00:00Z");
const now = () => clock;
const store = memoryStore(now);
const mail: { to: string; subject: string; text: string }[] = [];
const env: Env = { store, channels: ["email"], key: "k".repeat(40), setupCode: "setup-123", site: "https://x.test/approve/", now, iterations: 1000, send: async (_c, to, subject, text) => { mail.push({ to, subject, text }); } };
const ask = (body: object, ip = "1.1.1.1") => handle(env, body, ip, "Test browser") as Promise<any>;
const refused = (p: Promise<unknown>, status: number) => assert.rejects(p, (e: any) => e.status === status, `expected ${status}`);
const code = () => /code is (\d{6})/.exec(mail.at(-1)!.subject)![1];
const org = "a".repeat(32), secret = "s".repeat(40), mine = { org, secret };
const tokenOf = (link: string) => link.split("#")[1];

await refused(ask({ action: "register", setupCode: "guess", org, secret, name: "Acme" }), 401);
await ask({ action: "register", setupCode: "setup-123", org, secret, name: "Acme" });
await refused(ask({ action: "poll", org, secret: "x".repeat(40) }), 401);

const boss = { id: "p1", name: "Head", role: "Head of Finance", email: "Head@acme.test" };
const senior = { id: "p2", name: "Senior HR", email: "senior@acme.test" };
const card = { employee: "Amina Juma", type: "Annual", days: 4 };
const sent = await ask({ action: "send", ...mine, ref: "app1", card, chain: [boss, senior] });
assert.ok(sent.sent && mail[0].to === "head@acme.test" && !mail[0].text.includes("Amina"), "the message says nothing about the employee");
assert.ok(!JSON.stringify(store.requests).includes("Amina") && !JSON.stringify(store.requests).includes(tokenOf(sent.link)), "card and link are not stored in clear");

const t = tokenOf(sent.link), pass = "harbour-lantern-7";
const seen = await ask({ action: "open", token: t });
assert.deepEqual([seen.hasPassword, seen.channels[0].to, "card" in seen], [false, "h•••@acme.test", false]);
await refused(ask({ action: "enter", token: t, password: pass, code: "000000" }), 401);
await ask({ action: "code", token: t, channel: "email" });
const first = code();
await refused(ask({ action: "enter", token: t, password: "short", code: first }), 400);
const inside = await ask({ action: "enter", token: t, password: pass, code: first });
assert.equal(inside.card.employee, "Amina Juma");

// pending keeps the link open; the code is spent, and a known device needs only the password
await ask({ action: "answer", token: t, session: inside.session, decision: "pending", note: "Check cover" });
await refused(ask({ action: "answer", token: t, session: inside.session, decision: "approved" }), 401);
await refused(ask({ action: "enter", token: t, password: pass, device: "another", code: first }), 401);
const back = await ask({ action: "enter", token: t, password: pass, device: inside.device });
await ask({ action: "answer", token: t, session: back.session, decision: "approved", note: "Fine" });
await refused(ask({ action: "open", token: t }), 404);

const second = /(https:\S+)/.exec(mail.at(-1)!.text)![1];
assert.equal(mail.at(-1)!.to, "senior@acme.test");
let view = (await ask({ action: "poll", ...mine })).requests[0];
assert.deepEqual([view.status, view.step, view.waitingOn], ["open", 1, "Senior HR"]);

// five wrong tries lock the approver out, even with the right password afterwards
const t2 = tokenOf(second);
await ask({ action: "code", token: t2, channel: "email" });
const right = code();
for (let i = 0; i < 5; i++) await refused(ask({ action: "enter", token: t2, password: pass, code: "111111" === right ? "222222" : "111111" }), 401);
await refused(ask({ action: "enter", token: t2, password: pass, code: right }), 429);
clock += 16 * 60_000;
await refused(ask({ action: "enter", token: t2, password: pass, code: right }), 401); // and the old code has run out
await ask({ action: "code", token: t2, channel: "email" });
const in2 = await ask({ action: "enter", token: t2, password: "quiet-river-pilot", code: code() });
assert.equal(in2.earlier[0].note, "Fine");
clock += 16 * 60_000;
await refused(ask({ action: "answer", token: t2, session: in2.session, decision: "approved" }), 401); // signed out again
const in3 = await ask({ action: "enter", token: t2, password: "quiet-river-pilot", device: in2.device });
await ask({ action: "answer", token: t2, session: in3.session, decision: "rejected", note: "Year end" });
await refused(ask({ action: "open", token: t2 }), 410);
view = (await ask({ action: "poll", ...mine })).requests[0];
assert.deepEqual([view.status, view.answers.map((a: any) => a.decision), view.answers[1].sentTo], ["rejected", ["approved", "rejected"], "senior@acme.test"]);

// no more than three codes in a quarter of an hour
const again = tokenOf((await ask({ action: "send", ...mine, ref: "app2", card, chain: [boss] })).link);
for (let i = 0; i < 3; i++) await ask({ action: "code", token: again, channel: "email" });
await refused(ask({ action: "code", token: again, channel: "email" }), 429);

// withdrawn and expired links stop working
await ask({ action: "withdraw", ...mine, ref: "app2" });
await refused(ask({ action: "open", token: again }), 410);
const old = tokenOf((await ask({ action: "send", ...mine, ref: "app3", card, chain: [boss] })).link);
const fresh = tokenOf((await ask({ action: "resend", ...mine, ref: "app3" })).link);
await refused(ask({ action: "open", token: old }), 404);
clock += 8 * 86_400_000;
await refused(ask({ action: "open", token: fresh }), 410);

// changing an approver's contact drops their password and tells the old address
const moved = await ask({ action: "send", ...mine, ref: "app4", card, chain: [{ ...boss, email: "new@acme.test" }] });
assert.ok(mail.some((m) => m.to === "head@acme.test" && m.subject.includes("changed")));
assert.equal((await ask({ action: "open", token: tokenOf(moved.link) })).hasPassword, false);

// one address cannot hammer the server
for (let i = 0; i < 60; i++) await ask({ action: "open", token: "nothing" }, "9.9.9.9").catch(() => {});
await refused(ask({ action: "open", token: "nothing" }, "9.9.9.9"), 429);
await refused(ask({ action: "constructor" }), 400);
console.log("approval server: all checks passed");
