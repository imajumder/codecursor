// Checks that every t("...") key has an English resource and that the
// translation resources have exactly the same keys as English.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const source = resolve(here, "../src");

function flatten(value, prefix = "", out = {}) {
  for (const [key, entry] of Object.entries(value)) {
    const full = prefix ? `${prefix}.${key}` : key;
    if (entry && typeof entry === "object" && !Array.isArray(entry)) {
      flatten(entry, full, out);
    } else {
      out[full] = entry;
    }
  }
  return out;
}

const english = flatten(JSON.parse(readFileSync(join(source, "i18n/en.json"), "utf8")));
const hindi = flatten(JSON.parse(readFileSync(join(source, "i18n/hi.json"), "utf8")));

const used = new Set();
function walk(directory) {
  for (const entry of readdirSync(directory)) {
    const full = join(directory, entry);
    if (statSync(full).isDirectory()) {
      walk(full);
    } else if (/\.(ts|tsx)$/.test(entry) && entry !== "i18n.tsx") {
      const text = readFileSync(full, "utf8");
      for (const match of text.matchAll(/\bt\(\s*["']([^"']+)["']/g)) {
        used.add(match[1]);
      }
    }
  }
}
walk(source);

const englishKeys = new Set(Object.keys(english));
const hindiKeys = new Set(Object.keys(hindi));
const missingEnglish = [...used].filter((key) => !englishKeys.has(key)).sort();
const unusedEnglish = [...englishKeys].filter((key) => !used.has(key)).sort();
const missingHindi = [...englishKeys].filter((key) => !hindiKeys.has(key)).sort();
const extraHindi = [...hindiKeys].filter((key) => !englishKeys.has(key)).sort();

let failures = 0;
if (missingEnglish.length > 0) {
  failures += 1;
  console.error("used in code but missing from en.json:\n  " + missingEnglish.join("\n  "));
}
if (missingHindi.length > 0) {
  failures += 1;
  console.error("missing from hi.json:\n  " + missingHindi.join("\n  "));
}
if (extraHindi.length > 0) {
  failures += 1;
  console.error("in hi.json but not in en.json:\n  " + extraHindi.join("\n  "));
}
if (unusedEnglish.length > 0) {
  console.warn("defined but not used:\n  " + unusedEnglish.join("\n  "));
}

if (failures > 0) process.exit(1);
console.log(
  `i18n ok: ${used.size} keys used, ${englishKeys.size} English, ${hindiKeys.size} Hindi`,
);
