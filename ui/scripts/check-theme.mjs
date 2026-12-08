/**
 * Guards theme parity: every custom token defined for the dark theme must also
 * exist for the light theme, and vice versa. Values may differ; the key sets
 * must not, or a screen silently falls back to an undefined colour.
 */
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");

function block(selector) {
  const start = css.indexOf(selector);
  if (start < 0) throw new Error("missing selector " + selector);
  const open = css.indexOf("{", start);
  const close = css.indexOf("}", open);
  if (open < 0 || close < 0) throw new Error("unterminated block " + selector);
  return css.slice(open + 1, close);
}

function tokens(body) {
  const found = new Set();
  for (const match of body.matchAll(/(--[\w-]+)\s*:/g)) found.add(match[1]);
  return found;
}

const dark = tokens(block(":root"));
const light = tokens(block('[data-theme="light"]'));

const missingInLight = [...dark].filter((token) => !light.has(token)).sort();
const missingInDark = [...light].filter((token) => !dark.has(token)).sort();

if (missingInLight.length > 0 || missingInDark.length > 0) {
  if (missingInLight.length > 0) {
    console.error("missing in [data-theme=\"light\"]: " + missingInLight.join(", "));
  }
  if (missingInDark.length > 0) {
    console.error("missing in :root: " + missingInDark.join(", "));
  }
  process.exit(1);
}

console.log("theme ok: " + dark.size + " tokens in both themes");
