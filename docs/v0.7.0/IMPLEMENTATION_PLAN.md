# CodeCursor v0.7.0 - Implementation Plan

## Baseline audited (Phase 0)

The checkout is the 0.6.0 release (`628bca3`, tagged `v0.6.0`) plus uncommitted v0.7.0 work:

| Fact | Value |
| --- | --- |
| Workspace | 15 crates in `crates/` plus the Tauri shell |
| Schema | v5 in this working tree (v4 at the 0.6.0 tag): saved investigations added |
| Tauri commands | 38 |
| Rust tests | 211 in this working tree (209 at the 0.6.0 tag) |
| Frontend | React 18, 13 screens, 601 English / 601 Hindi keys |
| Checks | `cargo test/fmt/clippy` clean; typecheck, contract, i18n, theme and bundle green |

### Feature-completion matrix (actual observations)

| Capability | Backend | CLI | Database | Tauri | React | Tests |
| --- | --- | --- | --- | --- | --- | --- |
| Semantic relationship layer | Yes | No | Yes (v4) | No | No | Storage tests |
| Architecture Constitution engine | Yes | Yes (`architecture-check`) | File-based | Yes (4 commands) | Yes (Architecture rules, TOML + visual) | 14 crate + service |
| Change Radar | Yes | Yes (`change-impact`) | No new tables | Yes (2 commands) | Yes (4 tabs) | Unit + service |
| Coverage import (LCOV/Cobertura) | Yes | Yes (`coverage-import`) | Not persisted | No | No | Unit + service |
| Incident investigation | Yes | Yes (`investigate`) | Not persisted | No | No | Unit + service |
| Data Flow adapters | Yes (file level) | Yes (`flow`) | No | No | No | 4 unit |
| Architecture Drift | Yes | Yes (`drift`) | Reuses history frames | No | No | Unit + service |
| Saved investigations | Yes (storage + service) | No | Yes (v5) | No | No | Storage + service |
| Test Intelligence | No | No | No | No | No | - |
| Code Archaeology | No | No | No | No | No | - |
| AI investigation layer | Partial (existing grounding) | Yes (`ask`) | Existing | Yes | Assistant screen | 11 AI tests |
| Monaco selective languages | - | - | - | - | Yes | Bundle measured |

### Phase 0 findings

- **Monaco bundle**: fixed. Only the twelve grammars the scanner can classify are loaded
  (`ui/src/monaco.ts`); the monaco chunk dropped from 2,760.11 kB to 2,355.33 kB (gzip 700.49 -> 607.67 kB).
- **Cross-crate imports classified as external**: still reproducible; deferred. It needs workspace crate
  names in the resolver and would touch every resolution status.
- **Polling instead of a native watcher**: unchanged by design; the masterplan does not make it mandatory.
- **HTTPS AI transport**: implemented with rustls and webpki-roots (both cached locally); the ring provider is used with a documented deprecation allow, and certificates are always validated.
- **Docs Hindi localisation**: content stays English by design; chrome is translated.

## Phase checklist

Legend: `[ ]` not started, `[/]` in progress, `[x]` implemented and tested, `[!]` blocked or deferred.

### Phase 0 - Audit
- [x] Repository, services, schema, contracts, UI and tests inspected.
- [x] Baseline checks run.
- [x] Monaco selective-language fix implemented and measured.
- [x] Workspace-crate imports resolve inside the workspace: Cargo.toml manifests give each crate identifier its
  source root, threaded through `ModuleIndex`; covered by a resolver test.

### Phase 1 - Shared UI infrastructure and persistence
- [x] Schema v5: `saved_investigations` and `investigation_evidence`.
- [x] Storage save/list/reopen/rename/delete with cascade, bounded list query.
- [x] `AppService`: save with validation, list with staleness, reopen, update, delete.
- [x] Migration v4 -> v5 test preserving existing data; v1 -> v5 upgrade fixtures updated.
- [!] Coverage persistence tables (coverage is still imported per request, not stored).
- [!] Shared investigation UI components and the universal inspector extension.

### Phase 2 - Architecture Constitution visual rule builder
- [x] TOML editor, Rust validation and evaluation (v0.6.0).
- [x] Visual layer editor (add, rename with rule-reference cascade, patterns, delete) and rule editor
  (add, category, from/to/paths, severity, threshold, duplicate, delete).
- [x] One canonical model: Rust serializes the edited model and re-validates the text before it
  replaces the editor content (`serialize_architecture_policy`, 39 commands total).
- [x] Dirty TOML blocks the visual mode with an explicit discard action instead of losing edits.
- [x] Round-trip test: all nine rule types serialize -> parse -> compare equal.
- [x] Cytoscape layer graph from the Rust compliance report: aggregated layer pairs, red edges for
  pairs carrying violations, selection details, unassigned-file membership list.
- [x] Layer ordering (move up/down; order is the first-match order).
- [!] Three-panel screen layout and rule exceptions (exceptions deferred as agreed).

### Phase 3 - Change Radar interactive workspace
- [x] Backend and CLI exist (v0.6.0).
- [x] Desktop Change Radar screen: change source (working tree / staged / revision range), depth, optional
  LCOV/Cobertura report, deterministic impact summary and four tabs - Overview (factors, changed files,
  limitations), Dependencies (Cytoscape graph plus the depth tree with origin), Tests (candidate tests by confidence,
  coverage summary and remapping diagnostics), Architecture (violations with evidence paths and source navigation).
  Two Tauri commands.
- [x] Coverage ambiguity is explicit: an equally-matching path is never assigned; it is reported.
- [x] History tab: per-path churn, contributors, recent commits and co-change pairs from the stored Git snapshot.
- [x] Native save dialog (Win32 `GetSaveFileNameW`) for exporting the JSON report.
- [!] Saving the report as a stored investigation, and a dedicated coverage import dialog.

### Phase 4 - Incident Mode and saved investigations
- [/] Backend, CLI and persistence exist.
- [!] Incident Mode screen and saved-investigation UI.

### Phase 5 - Data Flow Explorer
- [/] File-level adapters and CLI exist.
- [!] Interactive Cytoscape canvas, filters and inspector.

### Phase 6 - Architecture Drift monitor
- [/] Drift service and CLI exist.
- [!] Drift screen with trend charts and comparison controls.

### Phase 7 - Code Archaeology
- [!] Not started (needs a per-file commit history query and a workspace).

### Phase 8 - Test Intelligence
- [x] Discovery adapters (Jest/Vitest/Mocha, pytest/unittest, Rust attributes) and test case extraction.
- [x] File-level source mapping with `PARSED` (import edge) and `INFERRED` (unique name stem) confidence.
- [x] Coverage persistence (schema v6), import with revision/fingerprint, listing and line-level comparison.
- [x] Test impact ranking with a documented deterministic score and coverage context.
- [x] Desktop workspace tabs: Explorer, relationship graph, Coverage comparison, Test Impact.
- [!] Symbol-level mapping, per-test line attribution (aggregate reports cannot provide it), history tab and test execution.

### Phase 9 - Unified AI investigation layer
- [x] Hardened structured system prompt: untrusted repository content, fixed answer sections.
- [x] Validated citations built only from the context bundle, navigable to Explorer.
- [x] Cross-module investigation context assembled in Rust by `investigation_context` for
  change, incident, data flow, drift, archaeology, test intelligence and architecture rules.
- [x] Contextual entry points from seven screens carry the module kind and subject.
- [!] Conversation list/persistence, context preview and retry.

### Phase 10 - Application-wide UI integration
- [x] Navigation regrouped: Workspace, Understand, Investigate, Govern, Evolution, Analyze, Knowledge, System.
- [x] Intelligence Overview pulse on the Overview screen: architecture compliance, potential change impact,
  saved investigations (with historical count), time-lapse frames, coverage state, and quick actions into
  each module. One Rust service (`intelligence_overview`) and command, no frontend computation.
- [!] A standalone Investigations list screen (saved reports are currently managed inside Incident Mode), so
  no navigation entry is exposed for it yet.

### Phase 11 - Security and performance hardening
- [/] Existing safeguards preserved (bounded imports, read-only SQL, secret redaction).
- [x] Monaco bundle reduced.
- [!] Remaining performance items.

### Phase 12 - Testing and release validation
- [x] Rust suite (220 tests), clippy (no warnings) and formatting green after the v0.7.0 changes.
- [x] Frontend typecheck, contract (56/56/56), i18n (918/918), theme (15 tokens) and bundle green.
- [x] Version 0.7.0 synchronised; NSIS installer built with SHA-256 checksum; installed locally over 0.6.0
  and verified (registry and executable both report 0.7.0).
- [!] Frontend interaction tests (no test runner in the offline environment).
- [!] Push, tag and public release: not authorized by the user.

## Rule

`[x]` is only used where the code exists and a test or check covers it. Deferred work is listed with `[!]`, never
replaced by a placeholder screen.
