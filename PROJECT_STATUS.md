# Project Status

Last verified: this working tree, Windows x64, Rust 1.100.1 (MSVC), Node 24, cargo built with `--offline`.

Every statement below was checked by running a command in this workspace. Where something could not be verified, it
says so.

## Verified build and test results

| Check | Command | Result |
| --- | --- | --- |
| Workspace tests | `cargo test --workspace --offline` | **127 passed, 0 failed** |
| Desktop shell | `cargo build --offline` in `src-tauri` | success |
| Desktop release | `cargo build --offline --release --features custom-protocol` in `src-tauri` | success, `codeatlas-desktop.exe` 11 992 064 bytes |
| Frontend type check | `npm run typecheck` in `ui` | success |
| Frontend bundle | `npm run build` in `ui` | success: entry 55 kB, react 152 kB, vendor 43 kB, charts 1.0 MB, graph 1.8 MB, monaco 2.8 MB plus its worker |
| Command contract | `node scripts/check-contract.mjs` in `ui` | 17 commands, 17 invocations, no drift |
| Installer | `makensis scripts/installer.nsi` (NSIS 3.13) | success, `dist/CodeAtlas-Setup-x64.exe` 3 833 502 bytes, SHA-256 `4FB1326776F32667230160EB72C66F3868CD64CF97D6B2DD3231AF8D3D775FC0` |
| CLI end to end | `cargo run -p codeatlas-cli -- index .` etc. | works on this repository: 114 files, 1434 symbols, 330 imports, 86 edges, 148 findings |
| Formatting | `cargo fmt --all --check` | clean |
| Lints | `cargo clippy --offline --workspace --all-targets` | clean, no warnings |

### Test counts per crate

| Crate | Unit | Integration | Total |
| --- | --- | --- | --- |
| `codeatlas-sqlite` | - | 5 (`sqlite_smoke.rs`) | 5 |
| `codeatlas-scanner` | 5 | 8 (`scan.rs`) | 13 |
| `codeatlas-language` | 30 | - | 30 |
| `codeatlas-resolver` | 27 | 1 (`resolve.rs`) | 28 |
| `codeatlas-graph` | 5 | 7 (`graph.rs`) | 12 |
| `codeatlas-storage` | 3 | 7 (`storage.rs`) | 10 |
| `codeatlas-gitintel` | 3 | 2 (`history.rs`) | 5 |
| `codeatlas-quality` | - | 2 (`rules.rs`) | 2 |
| `codeatlas-indexer` | - | 3 (`pipeline.rs`) | 3 |
| `codeatlas-search` | - | 4 (`query.rs`) | 4 |
| `codeatlas-ai` | 7 | 4 (`providers.rs`) | 11 |
| `codeatlas-app` | - | 4 (`service.rs`) | 4 |

## Feature status

| Area | Status | Evidence |
| --- | --- | --- |
| Repository scanning, excludes, gitignore, hashing, line counts | Done | scanner tests, CLI index report |
| Structural parsing, 15 languages, parse status and diagnostics | Done | 28 language tests |
| Import resolution with five statuses and provenance | Done | 28 resolver tests |
| Dependency graph, cycles, hubs, entry points, impact | Done | 12 graph tests |
| SQLite persistence, schema v1, FTS5 search index | Done | 15 sqlite/storage tests |
| Search with filters and ranking | Done | 4 search tests |
| Git intelligence (commits, churn, hotspots, co-change, authors) | Done | 5 gitintel tests, CLI git output |
| Quality rules (11) and health score | Done | 2 quality tests, CLI quality output |
| Indexing pipeline with runs, cancellation and reports | Done | 3 pipeline tests, CLI |
| Assistant grounding, offline fallback, provider transport | Done for plain HTTP providers | 11 ai tests including a loopback HTTP server test |
| Shared service layer (desktop, CLI, tests) | Done | 4 app service tests |
| CLI: index, overview, architecture, search, file, impact, quality, git, ask, repos, rules, version | Done | smoke run on this repo |
| Desktop shell with 17 commands and per-command database access | Done | release build |
| React UI with ten screens, real data only, backend notice when the bridge is missing | Done | typecheck and bundle |
| Desktop window rendering | The packaged and the installed executable were started and photographed: sidebar, Overview screen and empty-state card, log line `frontend: dev=false embedded=true` | The screens were not clicked through; navigation and data loading are covered by the service tests and the contract check |
| NSIS installer, icons, checksums | Done | `dist/CodeAtlas-Setup-x64.exe` installed silently into a scratch folder (`/S /D=...`), the installed executable rendered the interface, and `uninstall.exe /S` removed the files and the `HKCU` uninstall key |

## Not verified in this environment

| Item | Why | What exists instead |
| --- | --- | --- |
| Installing into `%LOCALAPPDATA%\Programs` from this terminal | The same installer completes into a workspace folder, but an ordinary child process cannot write inside `%LOCALAPPDATA%` here: the desktop application also had to fall back to its executable folder for its database and WebView2 data | Start `dist/CodeAtlas-Setup-x64.exe` from File Explorer. The installer now names the folder it cannot write and appends every attempt to `%TEMP%\codeatlas-install.log` |
| Playwright end-to-end tests | The npm registry is unreachable, so `@playwright/test` and browsers cannot be installed | `ui/scripts/check-contract.mjs` verifies the frontend/backend command contract; the remaining UI verification is the type check and bundle |
| Vitest + Testing Library unit tests | Same reason (`vitest`, `jsdom` and `@testing-library/*` are not in the npm cache) | The Node contract check plus Rust integration tests that cover every data shape the UI renders |
| GitHub Actions runs | The workflows are committed but cannot be executed from this machine | Workflows are written against the same commands that were run locally |
| HTTPS model providers | No TLS implementation is linked | HTTPS base URLs fail with an explicit `TlsUnsupported` error; local HTTP runtimes work and are covered by a loopback server test |
| Code signing | No certificate available | `dist/SHA256SUMS.txt` publishes the checksum for verification |

## Documented substitutions

| Planned dependency | Used instead | Consequence |
| --- | --- | --- |
| `rusqlite` with bundled SQLite | FFI to `winsqlite3.dll` with transactions, prepared statements and FTS5 | The SQLite version follows Windows; FTS5 is available on supported builds |
| Tree-sitter grammars | Hand written structural analysers | Fewer grammar constructs recognised; unknown syntax yields `partial` or `syntax errors` with diagnostics instead of wrong facts |
| `notify` watcher | No watcher; the index is refreshed by running an index | No live updates while the app is open |
| `ignore` + `globset` | Own gitignore matcher | Nested `.gitignore` files and negation are supported; exotic patterns may differ from git |
| `git2` | Git CLI with fixed argument vectors | Requires `git` on `PATH`; read-only commands only |
| `reqwest` | Small HTTP/1.1 client | No TLS, no proxy support, no streaming |

## Known defects / open work

1. No incremental indexing: a run re-indexes the whole repository. Fix: reuse unchanged files by hash.
2. Git history is read for the default branch only; there is no branch or author filtering in the UI yet.
3. The monaco chunk carries every basic language definition (2.8 MB). Fix: import only the languages the scanner
   can classify.


## Reproducing the checks

```powershell
cargo test --workspace --offline
cd ui; npm run typecheck; npm run build; node scripts/check-contract.mjs; cd ..
cargo run --offline -p codeatlas-cli -- index .
cargo run --offline -p codeatlas-cli -- overview .
cargo run --offline -p codeatlas-cli -- quality . --limit 10
powershell -File scripts/build-release.ps1 -SkipFrontend -SkipDesktop
```

The last command re-runs only the installer step and rewrites `dist/SHA256SUMS.txt`.

