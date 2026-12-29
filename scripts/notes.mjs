// The release notes for this version, taken from CHANGELOG.md, for the update screen.
import { appendFileSync, readFileSync } from "node:fs";

const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const part = readFileSync("CHANGELOG.md", "utf8").split(/^## /m).find((p) => p.split("\n")[0].trim() === version);
const body = part?.split("\n").slice(1).join("\n").trim() || "Improvements and fixes.";
if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `body<<NOTES_END\n${body}\nNOTES_END\n`);
else console.log(body);
