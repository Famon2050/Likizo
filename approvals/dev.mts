// The approval server on this computer, kept in memory, for trying the page and for the browser test.
// Messages are written to the terminal instead of being sent.  node --experimental-strip-types approvals/dev.mts
import { createServer } from "node:http";
import { handle, Refusal, type Env } from "./core.ts";
import { memoryStore } from "./memory.ts";

const env: Env = {
  store: memoryStore(Date.now), channels: ["email", "sms"], key: "development-key-only-development-key", setupCode: "setup-code",
  site: "http://local/approve/", now: Date.now, iterations: 1000,
  send: async (channel, to, subject, text) => { console.log(JSON.stringify({ channel, to, subject, text })); },
};

createServer((req, res) => {
  let raw = "";
  req.on("data", (d) => (raw += d));
  req.on("end", async () => {
    try { res.end(JSON.stringify(await handle(env, JSON.parse(raw), "local", req.headers["user-agent"] ?? ""))); }
    catch (e) { res.statusCode = e instanceof Refusal ? e.status : 500; res.end(JSON.stringify({ error: (e as Error).message })); }
  });
}).listen(8787, "127.0.0.1");
