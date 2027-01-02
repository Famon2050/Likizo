// Builds the phone app:  pnpm phone:build  (output in phone/dist)
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

const root = fileURLToPath(new URL(".", import.meta.url));
const out = join(root, "dist");

/** Writes the service worker with the exact files of this build, so the app opens with no signal. */
function offline(): Plugin {
  return {
    name: "likizo-offline",
    apply: "build",
    closeBundle() {
      const files = (readdirSync(out, { recursive: true, withFileTypes: true })).filter((e) => e.isFile()).map((e) => join(e.parentPath, e.name)).filter((f) => !f.endsWith("sw.js"));
      const hash = createHash("sha256");
      for (const f of files.sort()) hash.update(readFileSync(f));
      const list = ["./", ...files.map((f) => `./${relative(out, f).split("\\").join("/")}`)];
      writeFileSync(join(out, "sw.js"), readFileSync(join(root, "sw.template.js"), "utf8").replace("__VERSION__", hash.digest("hex").slice(0, 12)).replace("__FILES__", JSON.stringify(list)));
    },
  };
}

export default defineConfig({ root, base: "./", plugins: [react(), offline()], build: { outDir: out, emptyOutDir: true, rollupOptions: { input: { app: join(root, "index.html"), approve: join(root, "approve/index.html") } } } });
