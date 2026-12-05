# Project Status

Last verified: this working tree, Windows x64, Rust 1.100.1 (MSVC), Node 24, cargo built with `--offline`.

Every statement below was checked by running a command in this workspace. Where something could not be verified, it
says so.

## Published repository

| Item | Value |
| --- | --- |
| Repository | <https://github.com/imajumder/repothink> (public), branch `main`; the remote still carries the old name, the project is CodeCursor |
| Push transport | HTTPS with the stored Git Credential Manager; there is no SSH key on this machine |
| Line endings | `.gitattributes` stores text with LF (Windows scripts and installer markup with CRLF); a CRLF checkout made `cargo fmt --check` disagree with the runner on the first CI run |
| Releases | <https://github.com/imajumder/repothink/releases/tag/v0.2.0> (current) and `v0.1.0`, each publishing the installer and its checksum, built by the `Release` workflow on `windows-latest` |
| Version | `v0.2.0`, tag on `7407938` |

## Verified build and test results

| Check | Command | Result |
| --- | --- | --- |
| Workspace tests | `cargo test --workspace --offline` | **133 passed, 0 failed** |
| Desktop shell | `cargo build --offline` in `src-tauri` | success |
| Desktop release | `cargo build --offline --release --features custom-protocol` in `src-tauri` | success, `codecursor-desktop.exe` 11 828 224 bytes |
| Frontend type check | `npm run typecheck` in `ui` | success |
| Frontend bundle | `npm run build` in `ui` | success: entry 85.5 kB (23.0 kB gzip), CSS 26.7 kB, react 157.6 kB, vendor 42.6 kB, graph 379.1 kB, charts 1.04 MB, monaco 2.76 MB plus its 230.6 kB worker |
| Command contract | `node ui/scripts/check-contract.mjs` | 17 commands, 17 invocations, 17 return types, no drift |
| Installer | `powershell -File scripts/build-release.ps1` (NSIS 3.13) | success, `dist/CodeCursor-Setup-x64.exe` 3 509 185 bytes, SHA-256 `AF56CE7117405014E61C1BD93CC8E5549A547E32DEFD57CAFB6B3189269508EE` |
| Formatting | `cargo fmt --all --check` | clean |
| Lints | `cargo clippy --offline --workspace --all-targets` | clean, no warnings |
| Silent install | copy the setup outside the project, `CodeCursor-Setup-x64.exe /S` | exit code 0, `%LOCALAPPDATA%\Programs\CodeCursor\codecursor-desktop.exe` present |
| Installed application | start the installed executable | log reads `frontend: dev=false embedded=true`, the window draws the indexed repository, and the ten views were clicked through by screenshot |
| Upgrade from CodeAtlas 0.1.0 | place `%APPDATA%\dev.codeatlas.desktop\codeatlas.db`, start 0.2.0 | log reads `database: adopted C:\Users\…\dev.codeatlas.desktop/codeatlas.db`; the new `codecursor.db` is a byte-identical copy (991 232 bytes) and the graph renders the previously indexed repository without re-indexing |
| UI against a real repository | index `clipforge` (183 files, 32 877 lines), screenshot every view in both themes | Overview, Architecture (all three layouts), Quality, Impact, Explorer, Search, Git, Assistant, Documentation and Settings render real values; health score 74 / grade C |
| GitHub Actions CI | push `7407938` and the follow-up documentation commit `24d6c00` to `main` | the badge for `main` reports success; workflow `CI` ran: Rust format, clippy with `-D warnings` and the 133 tests; frontend `npm ci`, contract, type check and bundle; desktop shell clippy and release build |
| GitHub release | push tag `v0.2.0` | workflow `Release` published `v0.2.0` with `CodeCursor-Setup-x64.exe` (3 509 886 bytes, SHA-256 `C4DAE08087C88FE4E3A959F1DAF69AACA4CC707BF110046BDC990F9E46A48813`, equal to the digest GitHub reports for the asset) and `SHA256SUMS.txt`. The locally built installer differs in hash (`AF56CE71…`) because the toolchain in this sandbox is not the runner image |

### Test counts per crate

| Crate | Unit | Integration | Total |
| --- | --- | --- | --- |
| `codecursor-sqlite` | - | 5 (`sqlite_smoke.rs`) | 5 |
| `codecursor-scanner` | 5 | 8 (`scan.rs`) | 13 |
| `codecursor-language` | 30 | - | 30 |
| `codecursor-resolver` | 27 | 1 (`resolve.rs`) | 28 |
| `codecursor-graph` | 5 | 7 (`graph.rs`) | 12 |
| `codecursor-storage` | 3 | 7 (`storage.rs`) | 10 |
| `codecursor-gitintel` | 3 | 2 (`history.rs`) | 5 |
| `codecursor-quality` | - | 7 (`rules.rs`) | 7 |
| `codecursor-indexer` | - | 4 (`pipeline.rs`) | 4 |
| `codecursor-search` | - | 4 (`query.rs`) | 4 |
| `codecursor-ai` | 7 | 4 (`providers.rs`) | 11 |
| `codecursor-app` | - | 4 (`service.rs`) | 4 |

## Feature status

| Area | Status | Evidence |
| --- | --- | --- |
| Repository scanning, excludes, gitignore, hashing, line counts | Done | scanner tests, CLI index report |
| Structural parsing, 15 languages, parse status and diagnostics | Done | 30 language tests |
| Import resolution with five statuses and provenance | Done | 28 resolver tests |
| Dependency graph, cycles, hubs, entry points, impact | Done | 12 graph tests |
| SQLite persistence, schema v1, FTS5 search index | Done | 15 sqlite/storage tests |
| Search with filters and ranking | Done | 4 search tests |
| Git intelligence (commits, churn, hotspots, co-change, authors) | Done | 5 gitintel tests, CLI git output |
| Quality rules (11) and density health score | Done | 7 quality tests, CLI quality output, on-screen score for `clipforge` |
| Indexing pipeline with runs, cancellation and reports | Done | 4 pipeline tests, CLI |
| Assistant grounding, offline fallback, provider transport | Done for plain HTTP providers | 11 ai tests including a loopback HTTP server test |
| Shared service layer (desktop, CLI, tests) | Done | 4 app service tests |
| CLI: index, overview, architecture, search, file, impact, quality, git, ask, repos, rules, version | Done | smoke run on this repository |
| Desktop shell with 17 commands and per-command database access | Done | release build, installed run |
| React UI: ten views, collapsible sidebar, dark and light themes, command palette, real data only | Done | typecheck, bundle, clicked-through screenshots |
| Architecture view: three layouts, degree-mapped nodes, cycle rings, neighbourhood focus, in-place inspector | Done | screenshots of Nerve, Rings and Flow on `clipforge`; double-click opens the Explorer |
| Upgrade path from CodeAtlas | Done | legacy database adopted on first start of the installed 0.2.0 |
| NSIS installer, icons, checksums | Done | `dist/CodeCursor-Setup-x64.exe` installed silently (`/S`, exit 0), the installed executable rendered the interface, `uninstall.exe /S` removed the executable and the `HKCU` uninstall key (the startup log stays in the folder), and a reinstall put it back |

## Not verified in this environment

| Item | Why | What exists instead |
| --- | --- | --- |
| Renaming the GitHub repository to `codecursor` | No `gh` CLI and no authenticated REST access on this machine, and the repository settings are not reachable anonymously | The code, product name, installer and database are renamed; renaming the repository is a settings action for its owner, after which `git remote set-url origin https://github.com/imajumder/codecursor.git` follows |
| Playwright end-to-end tests | The npm registry is unreachable, so `@playwright/test` and browsers cannot be installed | `ui/scripts/check-contract.mjs` verifies the frontend/backend command contract; the remaining UI verification is the type check, the bundle and screenshot sessions |
| Vitest + Testing Library unit tests | Same reason (`vitest`, `jsdom` and `@testing-library/*` are not in the npm cache) | The Node contract check plus Rust integration tests that cover every data shape the UI renders |
| Reading Actions job logs from this machine | The unauthenticated GitHub API allows 60 requests per hour | Run results are read from the `CI` workflow badge and the published release assets (`releases.atom`, `/releases/expanded_assets/<tag>`) |
| HTTPS model providers | No TLS implementation is linked | HTTPS base URLs fail with an explicit `TlsUnsupported` error; local HTTP runtimes work |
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
| `cytoscape-elk` for the layered graph layout | Built-in `breadthfirst` layout from Cytoscape core | The graph chunk drops from 1.8 MB to 379 kB and the layout always fits the canvas; the layered pictures are less optimised for long edges |

## Known defects / open work

1. No incremental indexing: a run re-indexes the whole repository. Fix: reuse unchanged files by hash.
2. Git history is read for the default branch only; there is no branch or author filtering in the UI yet.
3. The monaco chunk carries every basic language definition (2.76 MB). Fix: import only the languages the scanner
   can classify.
4. Synthetic input does not reach the sidebar footer buttons on this machine (see below), so the theme toggle was
   verified through Settings: click injection at the bottom edge of the window is unreliable, not the buttons.

## Reproducing the checks

```powershell
cargo test --workspace --offline
cargo fmt --all --check
cargo clippy --offline --workspace --all-targets
cd ui; npm run typecheck; npm run build; node scripts/check-contract.mjs; cd ..
cargo run --offline -p codecursor-cli -- index .
cargo run --offline -p codecursor-cli -- overview .
cargo run --offline -p codecursor-cli -- quality . --limit 10
powershell -File scripts/build-release.ps1
```

The last command rebuilds the frontend, the release binary and `dist/CodeCursor-Setup-x64.exe` and rewrites
`dist/SHA256SUMS.txt`.