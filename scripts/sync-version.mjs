// Keeps every version string in one place: the workspace Cargo.toml.
//
//   node scripts/sync-version.mjs          check that every target agrees
//   node scripts/sync-version.mjs --write  rewrite the targets from Cargo.toml
//
// The release workflow runs the check mode before it builds, so a tag can never
// ship an installer whose version disagrees with the binary it contains.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const write = process.argv.includes("--write");

function read(relative) {
  return readFileSync(resolve(root, relative), "utf8");
}

const cargo = read("Cargo.toml");
const section = cargo.indexOf("[workspace.package]");
const versionLine = cargo.slice(section).match(/^version = "([^"]+)"/m);
if (!versionLine) {
  console.error("could not read the version from Cargo.toml [workspace.package]");
  process.exit(1);
}
const version = versionLine[1];

// Each target: file, a matcher that captures the current value, and the replacement.
const targets = [
  {
    file: "src-tauri/Cargo.toml",
    pattern: /(\[package\][\s\S]*?^version = ")([^"]+)(")/m,
    replace: (_all, before, _old, after) => before + version + after,
  },
  {
    file: "src-tauri/tauri.conf.json",
    pattern: /("version":\s*")([^"]+)(")/,
    replace: (_all, before, _old, after) => before + version + after,
  },
  {
    file: "ui/package.json",
    pattern: /("version":\s*")([^"]+)(")/,
    replace: (_all, before, _old, after) => before + version + after,
  },
  {
    file: "scripts/installer.nsi",
    pattern: /(!define APP_VERSION ")([^"]+)(")/,
    replace: (_all, before, _old, after) => before + version + after,
  },
  {
    file: "scripts/installer.nsi",
    pattern: /(VIProductVersion ")(\d+\.\d+\.\d+)\.\d+(")/,
    replace: (_all, before, _old, after) => before + version + ".0" + after,
  },
  {
    file: "scripts/install.ps1",
    pattern: /(\$appVersion = ")([^"]+)(")/,
    replace: (_all, before, _old, after) => before + version + after,
  },
];

let mismatches = 0;
for (const target of targets) {
  const text = read(target.file);
  const match = text.match(target.pattern);
  if (!match) {
    console.error(`${target.file}: could not find the version string`);
    mismatches += 1;
    continue;
  }
  if (match[2] === version || (target.file.endsWith(".nsi") && match[2] === version)) {
    continue;
  }
  mismatches += 1;
  if (write) {
    writeFileSync(resolve(root, target.file), text.replace(target.pattern, (...all) => target.replace(...all)));
    console.log(`${target.file}: ${match[2]} -> ${version}`);
  } else {
    console.error(`${target.file}: ${match[2]} but Cargo.toml says ${version}`);
  }
}

if (write) {
  console.log(`version ${version} written everywhere`);
} else if (mismatches > 0) {
  console.error(`${mismatches} version mismatch(es); run: node scripts/sync-version.mjs --write`);
  process.exit(1);
} else {
  console.log(`version ${version} is consistent`);
}
