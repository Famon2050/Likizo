// pnpm phone:test
import assert from "node:assert/strict";
import { lock, readCode, unlock, type Snapshot } from "./src/link.ts";
import { settle } from "./src/outbox.ts";
import { summary } from "./src/views.ts";
import { attempt, create, MAX_TRIES, weakPassword, type Store, type Vault } from "./src/vault.ts";

let kept: Vault | null = null, count = 0;
const store: Store = { read: async () => kept, write: async (v) => { kept = v; }, erase: async () => { kept = null; } };
const tries = { get: () => count, set: (n: number) => { count = n; } };

const made = await create("blue-river-42", { owner: "Amina" }, store, 1000);
assert.ok(!JSON.stringify(kept).includes("Amina"), "nothing readable is stored");
await made.save({ owner: "Amina", n: 2 });
const opened = await attempt<{ n: number }>("blue-river-42", store, tries);
assert.ok(opened.ok && opened.contents.n === 2, "new records are saved without the password again");
for (const bad of ["short1", "aaaaaaaa", "12345678", "password1", "likizo2027"]) assert.ok(weakPassword(bad), bad);
assert.equal(weakPassword("blue-river-42"), "");
for (let i = 1; i < MAX_TRIES; i++) await attempt("wrong-one", store, tries);
assert.ok(kept, "still there before the last try");
assert.deepEqual(await attempt("wrong-one", store, tries), { ok: false, left: 0 });
assert.equal(kept, null, "erased after too many wrong tries");

const link = readCode(`likizo1.${"ab".repeat(16)}.${"A".repeat(43)}`)!;
assert.ok(link);
assert.equal(readCode("https://example.com"), null);
assert.deepEqual(await unlock(link.key, await lock(link.key, { a: 1 })), { a: 1 });
await assert.rejects(unlock("B".repeat(43), await lock(link.key, { a: 1 })));

const leave = (reference: string, start: string, end: string, status: string) => ({ reference, employee: "1", type: "Annual", start, end, days: 1, status });
const s = summary({ employees: [{ status: "Active" }, { status: "Left" }], leave: [leave("a", "2027-01-01", "2027-01-03", "Approved"), leave("b", "2027-02-01", "2027-02-02", "Approved"), leave("c", "2027-01-02", "2027-01-02", "Registered"), leave("d", "2027-01-01", "2027-01-01", "Rejected")] } as unknown as Snapshot, "2027-01-02");
assert.deepEqual([s.away.map((l) => l.reference), s.coming.map((l) => l.reference), s.waiting.map((l) => l.reference), s.staff], [["a"], ["b"], ["c"], 1]);
const op = (id: string) => ({ id, at: "", label: id, kind: "decide" as const, application: "a", decision: "Approved" as const, reason: "" });
const settled = settle({ waiting: [op("x"), op("y")], finished: [] }, [{ id: "x", ok: false, message: "already approved" }, { id: "other", ok: true, message: "" }]);
assert.deepEqual([settled.waiting.map((o) => o.id), settled.finished], [["y"], [{ id: "x", label: "x", ok: false, message: "already approved" }]]);
console.log("phone: all checks passed");
