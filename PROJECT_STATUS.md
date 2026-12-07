# Project Status

Last verified: this working tree (0.4.0), 2026-12-07, Windows x64, Rust 1.100.1 (MSVC), Node 24, cargo built with
`--offline`. Every statement below was checked by running a command in this workspace unless it is listed under "not
verified".

In this sandbox the system temp directory is not writable by child processes, so the test and frontend commands were
run with `TEMP`/`TMP` pointing at a folder inside the workspace. That is an environment restriction, not a project
setting.

## Published repository

| Item | Value |
| --- | --- |
| Repository | <https://github.com/imajumder/repothink> (public), branch `main`; the remote still carries the old name, the project is CodeCursor |
| Line endings | `.gitattributes` stores text with LF (Windows scripts and installer markup with CRLF) |
| Tags in this checkout | `v0.1.0`, `v0.2.0` |
| Version | `0.4.0` in the working tree (unreleased); the latest tag in this clone is `v0.2.0` |

An earlier revision of this document claimed a `v0.3.0` release. No such tag exists in this checkout, so the claim
is not repeated; the 0.3.0 features (time-lapse, removal simulation) are present in the working tree and covered by
the tests below.

## Verified build and test results

| Check | Command | Result |
| --- | --- | --- |
| Workspace tests | `cargo test --workspace --offline` | **167 passed, 0 failed** (38 binaries) |
| Desktop shell | `cargo check --offline` in `src-tauri` | success |
| Desktop release | `cargo build --offline --release --features custom-protocol` in `src-tauri` | success |
| Frontend type check | `npm run typecheck` in `ui` | success |
| Frontend bundle | `npm run build` in `ui` | success: entry 166.54 kB (44.63 kB gzip), CSS 28.20 kB, react 160.38 kB, vendor 42.55 kB, graph 379.06 kB, charts 1 040.15 kB, monaco 2 760.11 kB plus its 230.61 kB worker |
| Command contract | `node ui/scripts/check-contract.mjs` | 35 commands, 35 invocations, 35 return types, no drift |
| Interface resources | `node ui/scripts/check-i18n.mjs` | 434 English keys, 434 Hindi keys; every statically referenced key exists |
| Formatting | `cargo fmt --all --check` | clean |
| Lints | `cargo clippy --offline --workspace --all-targets` | clean, no warnings |
| Version consistency | `node scripts/sync-version.mjs` | `0.4.0` everywhere (Cargo, Tauri, UI, NSIS, install.ps1) |
| Installer build | `makensis scripts\installer.nsi` | success: `dist/CodeCursor-Setup-x64.exe` 3 749 181 bytes, SHA-256 `AF342FFCC346B5CC061E9CD8E79DE36135DF226F2B0F00D7189810A4ED7EB50E`, `dist/SHA256SUMS.txt` rewritten |

### Test coverage added in 0.4.0

The suite grew from 142 to 167 tests. The new ones cover: parse-cache reuse and eviction, the schema 3 upgrade
(including a write after the upgrade), secret detection and redaction, git branch/author/date filters, bulk removal
and rename proposals, ownership shares and bus factor, commit-to-commit graph diffs, check baselines and drift,
workspace and per-repository settings, the language filter of a run, watchlist crossings, read-only SQL rejection,
and every export format.

## Not verified in this environment

| Item | Why | What exists instead |
| --- | --- | --- |
| Installing and running the setup | The installer was built but not executed in this session | The NSIS script and the silent-install path are unchanged from the previously verified release; the new artifact is in `dist/` with its checksum |
| Clicking through the new screens | No interactive desktop window in this session | Type check, production bundle, command contract and Rust service tests cover the data and the shapes |
| Playwright end-to-end tests | The npm registry is unreachable, so `@playwright/test` and browsers cannot be installed | `ui/scripts/check-contract.mjs` plus the type check and the bundle |
| Reading Actions logs or publishing a release | No authenticated GitHub access in this session | The `CI` and `Release` workflows are checked in |
| HTTPS model providers | No TLS implementation is linked | HTTPS base URLs fail with an explicit `TlsUnsupported` error; local HTTP runtimes work |
| Code signing | No certificate available | `dist/SHA256SUMS.txt` publishes the checksum for verification |

## Feature status

| Area | Status | Evidence |
| --- | --- | --- |
| Repository scanning, excludes, gitignore, hashing, line counts | Done | scanner tests |
| Secrets scanning without storing values | Done | scanner unit tests, quality rule test |
| Structural parsing, 15 classified languages, parse status and diagnostics | Done | 30 language tests |
| Import resolution with five statuses and provenance | Done | 28 resolver tests |
| Dependency graph, cycles, hubs, entry points, impact | Done | 12 graph tests |
| SQLite persistence, schema v3 with in-place migration, FTS5 search | Done | 12 storage tests including the v1 upgrade |
| Incremental parsing with a content-hash cache | Done | indexer pipeline test: unchanged files reused, changed file re-parsed, deleted file evicted |
| Watch loop (polling) and desktop auto-refresh | Done | watch fingerprint unit test; the UI toggle is covered by type check and bundle |
| Git ref filtering (branch, author, dates) | Done | 3 gitintel integration tests against a real repository |
| Git intelligence (commits, churn, hotspots, co-change, authors) | Done | gitintel tests, CLI output |
| Commit-to-commit diff (files, imports, edges) | Done | app service test with two real commits |
| Dependency time-lapse | Done | 2 history unit tests, a service test over real commits, storage tests |
| Removal simulation (single and bulk) and rename simulation | Done | 3 app service tests |
| Ownership and bus factor | Done | app service test plus a unit test |
| Quality rules (12) and density health score | Done | 8 quality tests, CLI quality output |
| Quality gate (`check`) with baselines and drift | Done | app service test: pass, new findings, resolved findings, minimum score |
| Workspaces and per-repository settings | Done | app service tests including the language filter |
| Read-only SQL | Done | 6 sqlite tests, app service test |
| Exports (JSON, CSV, Markdown) | Done | app tests and unit tests for CSV/Markdown escaping |
| Watchlist alerts | Done | crossing unit tests and an app service test |
| i18n (English and Hindi resources) | Done for the migrated interface | `check-i18n.mjs`, type check and bundle |
| Assistant grounding, offline fallback, provider transport | Done for plain HTTP providers | 11 ai tests including a loopback HTTP server test |
| Shared service layer (desktop, CLI, tests) | Done | 26 app tests |
| CLI: index, overview, architecture, search, file, impact, remove-sim, rename-sim, commit-diff, ownership, history, history-build, quality, check, sql, export, git, ask, repos, rules, workspaces, version | Done | smoke run on this repository |
| Desktop shell with 35 commands | Done | `cargo check` and a release build in `src-tauri`; contract check |
| React UI: twelve views, ownership screen, workspaces, SQL console, watchlist, exports, dark and light themes, command palette | Done | typecheck, bundle and contract check |

## Known defects / open work

1. No native file system watcher: the index is refreshed by polling (`--watch`, desktop auto-refresh), as documented.
2. Git filters reindex the repository; the stored commit rows are not filtered in place.
3. The monaco chunk carries every basic language definition (2.76 MB). Fix: import only the languages the scanner can classify.
4. Rust imports of other workspace crates are classified as external packages, so cross-crate dependency edges are missing from the graph.
5. i18n covers the interface chrome and the migrated screens; the documentation content of the Docs screen and a few long hint paragraphs stay English.
6. Release artifacts (installer, checksums) must be rebuilt at release time; the version strings are now synchronised by `scripts/sync-version.mjs`.

## Reproducing the checks

```powershell
# In this sandbox only: point TEMP inside the workspace first.
$env:TEMP = "$PWD\.tmp-test"; $env:TMP = $env:TEMP

cargo test --workspace --offline
cargo fmt --all --check
cargo clippy --offline --workspace --all-targets
cd ui; npm run typecheck; npm run build; node scripts/check-contract.mjs; node scripts/check-i18n.mjs; cd ..
node scripts/sync-version.mjs
cargo run --offline -p codecursor-cli -- index .
cargo run --offline -p codecursor-cli -- check . --min-score 60
cargo run --offline -p codecursor-cli -- ownership . --limit 10
```
