// Contract check: the commands the frontend invokes must be exactly the commands
// the Tauri shell registers. Runs with plain Node, no test framework needed.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const rust = readFileSync(resolve(here, "../../src-tauri/src/lib.rs"), "utf8");
const ts = readFileSync(resolve(here, "../src/api.ts"), "utf8");

const open = rust.indexOf("generate_handler![");
if (open < 0) {
  console.error("could not find generate_handler! in the Tauri shell");
  process.exit(1);
}
const close = rust.indexOf("]", open);
const registered = rust
  .slice(open + "generate_handler![".length, close)
  .split(",")
  .map((entry) => entry.trim())
  .filter((entry) => entry.length > 0);

const invoked = [];
for (const line of ts.split("\n")) {
  const at = line.indexOf("invoke<");
  if (at < 0) continue;
  const arrow = line.indexOf(">(", at);
  if (arrow < 0) continue;
  const quote = line.indexOf(String.fromCharCode(34), arrow);
  if (quote < 0) continue;
  const end = line.indexOf(String.fromCharCode(34), quote + 1);
  if (end < 0) continue;
  invoked.push(line.slice(quote + 1, end));
}

const missing = invoked.filter((name) => !registered.includes(name));
const unused = registered.filter((name) => !invoked.includes(name));
const repeated = invoked.filter((name, index) => invoked.indexOf(name) !== index);

let failures = 0;
if (missing.length > 0) {
  failures += 1;
  console.error("invoked but not registered: " + missing.join(", "));
}
if (unused.length > 0) {
  failures += 1;
  console.error("registered but never invoked: " + unused.join(", "));
}
if (repeated.length > 0) {
  failures += 1;
  console.error("invoked more than once: " + repeated.join(", "));
}

if (failures > 0) {
  process.exit(1);
}
console.log("contract ok: " + registered.length + " commands, " + invoked.length + " invocations");
