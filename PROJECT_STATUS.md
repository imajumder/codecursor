# Project Status

Last verified: this working tree (0.7.0), 2026-12-09, Windows x64, Rust 1.100.1 (MSVC), Node 24, cargo built with
`--offline`. Every statement below was checked by running a command in this workspace unless it is listed under "not
verified".

In this sandbox the system temp directory is not writable by child processes, so the test and frontend commands were
run with `TEMP`/`TMP` pointing at a folder inside the workspace. That is an environment restriction, not a project
setting.

## v0.7.0 release

Investigation Intelligence, building on the 0.6.0 foundation:

- Six new desktop workspaces: Change Radar, Incident Mode, Data Flow, Architecture Drift, Code Archaeology and Test
  Intelligence (19 screens in total). The Architecture rules screen gained a visual layer/rule editor, layer
  ordering, a Cytoscape layer graph and a three-panel inspector layout.
- Schema v5 adds saved investigations and their evidence references; reports are marked historical when the index
  moves on and are never silently refreshed.
- The AI investigation layer assembles context from every module in Rust, cites only grounded evidence and uses a
  hardened structured prompt; seven screens hand their investigation to the assistant.
- Test Intelligence engine and the Code Archaeology service, with CLI commands `tests` and `archaeology`.
- The window is undecorated with custom controls merged into the top bar, opens maximized, and the shell no longer
  overscrolls. Monaco loads only the grammars the scanner can classify.
- Navigation regrouped into Workspace / Understand / Investigate / Govern / Evolution / Analyze / Knowledge / System,
  with an Intelligence Overview pulse on the home screen.
- Deferred and documented in `docs/v0.7.0/`: coverage persistence and comparison, a standalone Investigations list,
  deeper Data Flow chains, symbol-level archaeology and remote HTTPS model transport.

## v0.6.0 release

The 0.6.0 release extends the platform toward a Software Intelligence System. Implemented and
verified in this build:

- SQLite schema v4 adds `semantic_relationships`: typed edges between existing entities with evidence,
  provenance, resolution status and categorical confidence. The migration is additive and covered by a
  v3 -> v4 storage test that checks existing rows survive.
- Relationships are populated from stored imports and symbols during each snapshot, attributed to the index run,
  with `first_seen` preserved across reindexing and stale rows removed when their evidence disappears.
- `AppService::relationships` exposes bounded, filtered queries shared by the desktop, CLI and tests.
- Architecture Constitution (Phase 2 backend): the new `codecursor-architecture` crate validates a versioned
  `.codecursor/architecture.toml` policy (layers plus nine rule categories, unknown rule types rejected with TOML line
  numbers) and evaluates it deterministically against the stored file graph, reporting each violation with its
  evidence path. `AppService` loads, validates and saves the policy (invalid documents are never written) and
  `codecursor architecture-check <repo> [--json]` exits 1 on error-severity violations. The workspace now has 15
  crates.
- Architecture Rules screen in the desktop: TOML editor with dirty tracking, validation diagnostics, compliance
  evaluation with violations and evidence paths, and a layers/rules inspector. Visual rule builder still open.
- Change intelligence backend: Change Radar over working-tree, staged and revision-range changes (dependents by
  depth, cycles, architecture violations, churn, candidate tests, documented impact classification), coverage import
  for LCOV and Cobertura with path remapping, and the `change-impact` / `coverage-import` CLI commands.
- Incident Mode backend: stack-trace parsing for six dialects, frame resolution against the index, source context,
  dependencies, ownership, churn and candidate tests, with FACT/CORRELATION/HYPOTHESIS evidence, exposed as
  `codecursor investigate <repo> <trace-file>`.
- Data Flow foundation: framework adapters for Express/Fastify route calls, FastAPI/Flask decorators and fetch/axios
  client references, exposed through `AppService::flow` and `codecursor flow <repo> [path]`, with literal
  client-to-endpoint matching and explicit limitations.
- Architecture Drift backend: compares stored time-lapse frames into a metric timeline and a detailed comparison
  (edge deltas, new/removed cycles, new/resolved violations, compliance), exposed as `codecursor drift`.
- Shell: overscroll and scroll chaining are disabled everywhere, and the main window opens maximized, never
  fullscreen.
- Verified for this increment: **209 Rust tests pass** (42 new in total across the six increments), clippy clean with
  no warnings, fmt clean; frontend contract **38/38/38**, i18n **601/601**, theme **15 tokens**, typecheck,
  production bundle and the Tauri shell check green.
- The v0.6.0 implementation plan, architecture proposal, data model, UI specification, test plan and release
  checklist are in `docs/v0.6.0/`. Deferred from this build: the Change Radar, Incident Mode and Data Flow and
  Drift screens, saved local investigations, the visual rule builder, Code Archaeology and the AI investigation
  layer. They are specified there; no placeholder screen stands in for them.

## Published repository

| Item | Value |
| --- | --- |
| Repository | <https://github.com/imajumder/codecursor> (public), branch `main` |
| Line endings | `.gitattributes` stores text with LF (Windows scripts and installer markup with CRLF) |
| Tags in this checkout | `v0.1.0`, `v0.2.0`, `v0.4.0` |
| Version | `0.7.0` in the working tree (unreleased); the latest tag in this clone is `v0.6.0` after the 0.6.0 release was tagged in this session |

An earlier revision of this document claimed a `v0.3.0` release. No such tag exists in this checkout, so the claim
is not repeated; the 0.3.0 features (time-lapse, removal simulation) are present in the working tree and covered by
the tests below. `v0.4.0` was tagged and released from commit `f31c1e3`; the 0.5.0 interface overhaul is uncommitted
on top of it.

## Verified build and test results

| Check | Command | Result |
| --- | --- | --- |
| Workspace tests | `cargo test --workspace --offline` | **220 passed, 0 failed** (41 binaries) |
| Desktop release | `cargo build --offline --release --features custom-protocol` in `src-tauri` | success |
| Frontend type check | `npm run typecheck` in `ui` | success |
| Frontend bundle | `npm run build` in `ui` | success: entry 352.90 kB (90.83 kB gzip), CSS 36.43 kB (7.15 gzip), react 165.57 kB, vendor 42.55 kB, graph 379.06 kB, charts 1 040.15 kB, monaco 2 355.33 kB (gzip 607.67) plus its 230.61 kB worker |
| Command contract | `node ui/scripts/check-contract.mjs` | 56 commands, 56 invocations, 56 return types, no drift |
| Interface resources | `node ui/scripts/check-i18n.mjs` | 918 English keys, 918 Hindi keys; every statically referenced key exists (790 are found statically; `nav.*`, `view.*`, `severity.*`, the recommendation tables and the quick-action labels are resolved dynamically and reported as false positives) |
| Theme parity | `node ui/scripts/check-theme.mjs` | 15 custom tokens in both `:root` and `[data-theme="light"]` |
| Formatting | `cargo fmt --all --check` | clean |
| Lints | `cargo clippy --offline --workspace --all-targets` | clean, no warnings |
| Version consistency | `node scripts/sync-version.mjs` | `0.7.0` everywhere (Cargo, Tauri, UI, NSIS, install.ps1) |
| Installer build | `makensis scripts\installer.nsi` | success: `dist/CodeCursor-Setup-x64.exe` 3 760 699 bytes, SHA-256 `8AC87262774937EC92E163EB16B0A91A0C70BAFCA109E00BA9B4DDB8B5C8A376`, `dist/SHA256SUMS.txt` rewritten |
| Installer build | `makensis scripts\installer.nsi` | success: `dist/CodeCursor-Setup-x64.exe` 4 073 675 bytes, SHA-256 `8D8F88EC58E6D0186150804E74A011911466A8E48C6064BBCED2EA6DBDC3DD12`, `dist/SHA256SUMS.txt` rewritten |

### Test coverage added in 0.4.0

The suite grew from 142 to 167 tests. The new ones cover: parse-cache reuse and eviction, the schema 3 upgrade
(including a write after the upgrade), secret detection and redaction, git branch/author/date filters, bulk removal
and rename proposals, ownership shares and bus factor, commit-to-commit graph diffs, check baselines and drift,
workspace and per-repository settings, the language filter of a run, watchlist crossings, read-only SQL rejection,
and every export format.

0.5.0 is a frontend-only overhaul: the Rust suite is unchanged at 167 tests, and the interface is covered by the
type check, the production bundle, the command contract check, the i18n parity check and the new theme parity check.

## Not verified in this environment

| Item | Why | What exists instead |
| --- | --- | --- |
| Installing and running the setup | The installer was built but not executed in this session | The NSIS script and the silent-install path are unchanged from the previously verified release; the new artifact is in `dist/` with its checksum |
| Clicking through the new screens | No interactive desktop window in this session | Type check, production bundle, command contract and Rust service tests cover the data and the shapes |
| Window resize at 1100x700 and 1440x900 | No interactive desktop window in this session | Every page uses responsive breakpoints and the Monaco editor runs with `automaticLayout`; only the type check covers this |
| Manual dark/light review of every screen | No interactive desktop window in this session | Both themes share all 15 tokens (enforced by `check-theme.mjs`) and every colour goes through a semantic utility |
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
| i18n (English and Hindi resources) | Done for the interface | `check-i18n.mjs` (560 keys per language), type check and bundle |
| Theme parity (dark and light) | Done | `check-theme.mjs`: 15 tokens in both themes |
| Assistant grounding, offline fallback, provider transport | Done for plain HTTP providers | 11 ai tests including a loopback HTTP server test |
| Shared service layer (desktop, CLI, tests) | Done | 26 app tests |
| CLI: index, overview, architecture, search, file, impact, remove-sim, rename-sim, commit-diff, ownership, history, history-build, quality, check, sql, export, git, ask, repos, rules, workspaces, version | Done | smoke run on this repository |
| Desktop shell with 35 commands | Done | `cargo check` and a release build in `src-tauri`; contract check |
| React UI: twelve views redesigned on one design system, universal command palette, keyboard navigation, persisted workspace, ownership analytics, assistant workspace, documentation reader, dark and light themes | Done | typecheck, bundle, contract check and theme parity check |

## Known defects / open work

1. No native file system watcher: the index is refreshed by polling (`--watch`, desktop auto-refresh), as documented.
2. Git filters reindex the repository; the stored commit rows are not filtered in place.
3. The monaco chunk carries every basic language definition (2.76 MB). Fix: import only the languages the scanner can classify.
4. Rust imports of other workspace crates are classified as external packages, so cross-crate dependency edges are missing from the graph.
5. i18n covers the interface chrome; the documentation content of the Docs screen stays English by design and a few long hint paragraphs are English.
6. Geist is not installed and cannot be fetched offline, so the type stack falls back to Inter / Segoe UI Variable and JetBrains Mono / Cascadia Mono.
7. 0.5.0 is not yet committed, tagged or published; the installer and checksum in `dist/` are the release candidates. Version strings are synchronised by `scripts/sync-version.mjs`.

## Reproducing the checks

```powershell
# In this sandbox only: point TEMP inside the workspace first.
$env:TEMP = "$PWD\.tmp-test"; $env:TMP = $env:TEMP

cargo test --workspace --offline
cargo fmt --all --check
cargo clippy --offline --workspace --all-targets
cd ui; npm run typecheck; npm run build; node scripts/check-contract.mjs; node scripts/check-i18n.mjs; node scripts/check-theme.mjs; cd ..
node scripts/sync-version.mjs
cargo run --offline -p codecursor-cli -- index .
cargo run --offline -p codecursor-cli -- check . --min-score 60
cargo run --offline -p codecursor-cli -- ownership . --limit 10
```
