// pnpm phone:test
import assert from "node:assert/strict";
import { attempt, MAX_TRIES, seal, unseal, weakPin, type Store, type Vault } from "./src/vault.ts";

const contents = { created: "2027-01-01", owner: "Amina" };
const vault = await seal("482915", contents, 1000);
assert.deepEqual(await unseal("482915", vault), contents);
assert.equal(await unseal("482916", vault), null);
assert.equal(await unseal("482915", { ...vault, data: `AAAA${vault.data.slice(4)}` }), null, "altered data is refused");
assert.ok(!JSON.stringify(vault).includes("Amina"), "nothing readable is stored");
for (const bad of ["12345", "000000", "123456", "654321", "12a456"]) assert.ok(weakPin(bad), bad);
assert.equal(weakPin("482915"), "");

let kept: Vault | null = vault, count = 0;
const store: Store = { read: async () => kept, write: async (v) => { kept = v; }, erase: async () => { kept = null; } };
const tries = { get: () => count, set: (n: number) => { count = n; } };
assert.deepEqual(await attempt("111222", store, tries), { ok: false, left: MAX_TRIES - 1 });
assert.equal((await attempt("482915", store, tries)).ok, true);
assert.equal(count, 0, "a right PIN clears the count");
for (let i = 1; i < MAX_TRIES; i++) await attempt("111222", store, tries);
assert.ok(kept, "still there before the last try");
assert.deepEqual(await attempt("111222", store, tries), { ok: false, left: 0 });
assert.equal(kept, null, "erased after too many wrong tries");
console.log("phone: all checks passed");
