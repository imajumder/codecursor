// Contract check: the commands the frontend invokes must be exactly the commands
// the Tauri shell registers, and the type the frontend expects must be the type the
// command returns. Runs with plain Node, no test framework needed.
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

// Every invoke<T>("command") in the frontend, with the type it expects back.
const invocations = [];
for (const line of ts.split("\n")) {
  const at = line.indexOf("invoke<");
  if (at < 0) continue;
  const arrow = line.indexOf(">(", at);
  if (arrow < 0) continue;
  const quoted = line.indexOf(String.fromCharCode(34), arrow);
  if (quoted < 0) continue;
  const end = line.indexOf(String.fromCharCode(34), quoted + 1);
  if (end < 0) continue;
  invocations.push({
    command: line.slice(quoted + 1, end),
    expected: line.slice(at + "invoke<".length, arrow).trim(),
  });
}
const invoked = invocations.map((entry) => entry.command);

// The declared return type of one command: CommandResult<...> after the signature.
function returnType(command) {
  const signature = rust.indexOf("fn " + command + "(");
  if (signature < 0) return null;
  const arrow = rust.indexOf("-> CommandResult<", signature);
  if (arrow < 0) return null;
  const start = arrow + "-> CommandResult<".length;
  let depth = 1;
  for (let index = start; index < rust.length; index += 1) {
    const character = rust[index];
    if (character === "<") depth += 1;
    if (character === ">") {
      depth -= 1;
      if (depth === 0) return rust.slice(start, index).trim();
    }
  }
  return null;
}

// Compare Rust and TypeScript type names, not their notation: Vec<X> is X[].
function comparable(type) {
  return type
    .replace(/\s+/g, "")
    .replace(/Vec<([^<>]*)>/g, "$1[]")
    .replace(/Option<([^<>]*)>/g, "$1|null")
    .replace(/^\(\)$/, "void")
    .replace(/String/g, "string")
    .replace(/\bbool\b/g, "boolean")
    .replace(/i64|u32|u64|usize|f64/g, "number");
}

const missing = invoked.filter((name) => !registered.includes(name));
const unused = registered.filter((name) => !invoked.includes(name));
const repeated = invoked.filter((name, index) => invoked.indexOf(name) !== index);
const mismatched = [];
for (const entry of invocations) {
  const actual = returnType(entry.command);
  if (actual === null) {
    mismatched.push(entry.command + ": no CommandResult return type");
    continue;
  }
  if (comparable(actual) !== comparable(entry.expected)) {
    mismatched.push(entry.command + ": the shell returns " + actual + ", the frontend expects " + entry.expected);
  }
}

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
if (mismatched.length > 0) {
  failures += 1;
  console.error("return type mismatch:");
  for (const line of mismatched) console.error("  " + line);
}

if (failures > 0) {
  process.exit(1);
}
console.log(
  "contract ok: " +
    registered.length +
    " commands, " +
    invoked.length +
    " invocations, " +
    invocations.length +
    " return types"
);