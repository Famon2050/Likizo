// The extra build settings for a signed release. The public key comes from the environment,
// because the packaging step needs it in the config as well as inside the program.
import { writeFileSync } from "node:fs";

const pubkey = (process.env.LIKIZO_UPDATE_KEY ?? "").trim();
if (!pubkey) throw new Error("LIKIZO_UPDATE_KEY is not set.");
writeFileSync("src-tauri/tauri.release.conf.json", JSON.stringify({ bundle: { createUpdaterArtifacts: true }, plugins: { updater: { pubkey } } }, null, 2) + "\n");
