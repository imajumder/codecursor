# CodeCursor 0.7.0 - Implementation Report

Last verified: 2026-12-10, Windows x64, Rust 1.100.1 (MSVC), Node 24, offline build.

## 1. Features implemented

**Intelligence foundation**
- Semantic relationship layer with evidence and provenance (schema v4).
- Saved investigations with stable evidence references and staleness marking (schema v5).
- Imported coverage persistence: revisions, fingerprints, file and line records, remapping status (schema v6).
- Stored architecture evaluations with new/resolved violation reporting (schema v7).
- Imported names persisted per import, enabling symbol-level test mapping (schema v8).

**Architecture governance**
- Versioned `.codecursor/architecture.toml`: nine rule categories, validation with TOML line numbers, deterministic evaluation, documented compliance formula.
- Visual layer/rule editor driven by the Rust model, Rust serialization and re-validation, layer ordering, rule exceptions, Cytoscape layer graph, three-panel layout with inspector and persistent metrics band.
- Named rulesets under `.codecursor/architecture/` with save, activate and delete.
- CLI `architecture-check` with JSON output and CI exit codes.

**Change intelligence**
- Change Radar over working tree, staged index and revision ranges; dependents by depth, cycles, architecture violations, churn, candidate tests and a documented deterministic classification.
- Five desktop tabs, Cytoscape dependency graph, History tab (churn, contributors, commits, co-changes), coverage import dialog with explicit ambiguous/unmatched paths, JSON and Markdown export through the native save dialog, and saving the report as an investigation.

**Investigation**
- Six-dialect stack-trace parsing, frame resolution, containing symbol, bounded source context, dependencies, dependents, ownership, churn and candidate tests, with FACT / CORRELATION / HYPOTHESIS evidence.
- Incident Mode workspace with trace paste/import, frame list and evidence inspector; saved investigations can be reopened as historical snapshots.

**Behaviour and evolution**
- Data Flow adapters (Express/Fastify, FastAPI/Flask, fetch/axios) with literal client-to-endpoint matching, a filterable Cytoscape workspace, inspector and bounded expansion.
- Architecture Drift over stored time-lapse frames: metric trend chart, frame timeline, comparison of edge, cycle and policy changes.
- Code Archaeology: per-file history, introduction, contributors, co-changes, rename events, per-commit diff, and an Ask-AI entry point.
- Test Intelligence: discovery adapters, cases, file and symbol mappings with confidence, relationship graph, coverage comparison, ranked test impact, and an explicit bounded test runner.

**Cross-cutting**
- Universal `Inspector` frame and `SourceLink` line navigation used across the screens.
- Grounded AI investigation context assembled in Rust, validated citations, hardened structured prompt, saved conversations, context preview and retry.
- DPAPI-protected API keys at rest.
- Navigation regrouped; Intelligence Overview pulse on the home screen.
- Custom undecorated window chrome merged into the top bar, maximized start, no overscroll.

## 2. Features partially implemented

- Data Flow: file-level adapters only; no service -> repository -> database chain (no parser evidence).
- Code Archaeology: file-level history; symbol-level tracking across revisions is not implemented.
- Test Intelligence: file-level test-to-source mapping; per-test line attribution is not derivable from aggregate reports.
- AI layer: HTTPS transport is implemented with rustls; a live HTTPS round trip was verified once with an ignored
  network test.
- Universal inspector: adopted in all screens with a selected-entity panel; not every screen has such a panel.

## 3. Features deferred

- Frontend interaction tests (no test runner installable offline).
- Manual dark/light and window-resize review (no interactive review executed from this shell).
- Coverage-aware per-test attribution and deeper flow chains.

## 4. Rust modules added or changed

Added: `crates/architecture` (`lib`, `policy`, `evaluate`); `crates/app/src/{architecture,archaeology,change,conversations,coverage,drift,flow,incident,intelligence,investigation_context,investigations,secrets,test_intelligence,trace}.rs`.
Changed: `crates/storage` (schema, read, write, types), `crates/indexer` (run attribution, workspace crate map, import names), `crates/resolver` (workspace crate resolution), `crates/gitintel` (working tree changes, renames, file diff), `crates/ai` (investigation context, prompt), `crates/cli` (new commands), `crates/graph` (unchanged behaviour, reused).

## 5. Database migrations

| Version | Content |
| --- | --- |
| v4 | `semantic_relationships` with evidence columns and indexes |
| v5 | `saved_investigations`, `investigation_evidence` |
| v6 | `coverage_imports`, `coverage_file_records`, `coverage_line_records` |
| v7 | `architecture_evaluations` |
| v8 | `imports.names_json` |

All are additive, transactional and covered by upgrade tests (v1 and v4-v6 downgrade fixtures reach the current schema).

## 6. New Tauri commands

The contract grew from 35 (v0.6 baseline) to **75** commands, including architecture policy/rulesets/evaluation, change radar/history/report rendering, coverage import and comparison, incident investigation, data flow, drift, archaeology and diff, test intelligence/impact/run, saved investigations and conversations, assistant context preview, native save dialog, and window controls.

## 7. Frontend screens

20 views: Overview, Architecture, Architecture rules, Quality, Impact, Change Radar, Incident Mode, Test Intelligence, Investigations, Data Flow, Architecture Drift, Code Archaeology, Time-lapse, Ownership, Explorer, Search, Git, Assistant, Documentation, Settings.

## 8. New CLI commands (0.7.0)

`architecture-check`, `change-impact`, `coverage-import`, `investigate`, `flow`, `drift`, `archaeology`, `tests`, `bench`.

## 9. Test results

- Rust: **231 tests passed**, 0 failed.
- Clippy: 0 warnings. `cargo fmt --all --check`: clean.
- Frontend: typecheck clean, command contract 75/75/75, i18n 1041 English = 1041 Hindi, theme 15 tokens, production bundle succeeded.
- Tauri shell: `cargo check` clean.

## 10. Performance measurements

- Monaco chunk: 2,760.11 kB (gzip 700.49) -> 2,355.33 kB (gzip 607.67) after selective language loading.
- No other performance claim is made. `codecursor bench <repo>` measures nine services on a real repository; its numbers are machine-specific and were not recorded here.

## 11. Security considerations

- Secret values are never stored; API keys are DPAPI-encrypted at rest and decrypted only in memory.
- Coverage and trace imports are size-capped and validated; XML uses a bounded subset parser.
- Git runs with fixed argument lists and `--` before user paths; no shell is used anywhere.
- SQL is parameterised; the read-only console restrictions are unchanged.
- Test execution is an explicit action with an argument list, repository-root working directory, 120 s timeout and 256 KB output cap.
- Repository content is framed as untrusted evidence in the AI prompt.
- No formal security audit was performed.

## 12. Installer status

`dist/CodeCursor-Setup-x64.exe` was built and installed for 0.7.0 (last installer: 4,040,610 bytes,
SHA-256 `8C197E3219567AE870EC2EA5572785E8B6925854A6CC7A12635CE8786ECA9F62`). The section-2 work after that build is verified in
the tree but not yet in an installer; a rebuild is required to ship it.

## 13. Known limitations

See `KNOWN_LIMITATIONS.md`: no frontend test runner, structural parsing, polling instead of a native watcher,
aggregate coverage cannot attribute tests, file-level archaeology and test mapping, Data Flow limited to literal
framework syntax.

## 14. Artifact paths

- Installer: `dist/CodeCursor-Setup-x64.exe`
- Checksum: `dist/SHA256SUMS.txt`
- Release binary: `src-tauri/target/release/codecursor-desktop.exe`
- Frontend bundle: `ui/dist/`
- Planning documents: `docs/v0.7.0/`
