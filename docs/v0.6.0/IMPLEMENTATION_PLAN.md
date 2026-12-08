# CodeCursor v0.6.0 - Implementation Plan

## Baseline (audited)

| Item | Actual state |
| --- | --- |
| Version | 0.5.0 (UI overhaul uncommitted on top of `f31c1e3`, the v0.4.0 release commit) |
| Workspace | 14 crates in `crates/` plus the Tauri shell in `src-tauri` |
| Shared service layer | `AppService` in `crates/app`; desktop, CLI and tests all call it |
| Tauri contract | 35 commands, checked by `ui/scripts/check-contract.mjs` |
| Database | SQLite schema v3 (`files`, `symbols`, `imports`, `edges`, `commits`, `quality_findings`, history, workspaces, settings, parse cache, baselines, watchlist) |
| Rust tests | 167 passed |
| Frontend | React 18 + Vite + Tailwind + TanStack Query + Zustand, 12 screens, English/Hindi resources (560 keys each) |
| Documented limitations | Structural parsing, polling instead of a native watcher, plain-HTTP model transport, no TLS crate |

The audit was performed against the source in this working tree, not the README. The 0.5.0 interface
overhaul is uncommitted user work and is preserved.

## Principles for this release

1. Extend the existing pipeline and `AppService`; do not create a second indexer or graph.
2. Reuse existing file and symbol rows as the entity identity; new layers reference them, never copy them.
3. Every derived relationship carries detection method, provenance, resolution status and confidence.
4. Rust owns analysis; React only presents service results.
5. A capability that cannot be done reliably for all inputs gets an explicit supported subset and diagnostics.

## Phase checklist

Legend: `[x]` implemented and tested in this increment, `[~]` foundation implemented, remainder
documented, `[ ]` specified and deferred.

### Phase 0 - Audit
- [x] Source, schema, commands, UI structure, tests and working tree inspected.
- [x] Baseline checks run (Rust suite, typecheck, contract, i18n, theme, bundle).

### Phase 1 - Foundation (unified intelligence model)
- [x] Schema v4 migration: `semantic_relationships` with evidence columns and indexes.
- [x] Typed entity references that reuse existing file and symbol identities.
- [x] Relationship population derived from real index facts inside the snapshot transaction.
- [x] Query API on the storage layer and `AppService` with bounded limits.
- [~] API endpoint, service, database model, environment-variable and test entities: the
  relationship vocabulary accepts them, but no analyzer produces them yet.
- [ ] Additional migrations for policy snapshots, coverage records and saved investigations
  (each lands with the feature that needs it).

### Phase 2 - Architecture Constitution
- [x] `codecursor-architecture` policy crate (TOML model, validation with line diagnostics, rule evaluation).
- [x] `.codecursor/architecture.toml` loading and saving through `AppService` (invalid documents are never written).
- [x] `codecursor architecture-check` with JSON output and CI exit codes (exit 1 on error-severity violations).
- [x] Architecture Rules screen: TOML editor with dirty tracking, Rust-side validation diagnostics, compliance evaluation, violations with evidence paths, layers/rules inspector (three Tauri commands).
- [ ] Visual rule builder (the TOML editor and the same backend model are the supported path for now).

### Phase 3 - Change intelligence
- [x] Change Radar service over working tree, staged changes and revision pairs (`git diff`, bounded depth).
- [x] Covered: direct/indirect dependents, affected files with depth and origin, cycles, architecture
  violations touching the change, historical churn, candidate tests and a documented deterministic
  classification.
- [x] Coverage import (LCOV, Cobertura) with a validating XML subset parser and longest-suffix path remapping.
- [x] CLI: `codecursor change-impact <repo> [base] [target]` (or `staged`) and
  `codecursor coverage-import <repo> <report>`, both with `--json`.
- [ ] Change Radar screen with Overview, Dependencies, Architecture, Tests and History tabs.
- [ ] API entry-point impact (no route model yet; reported as a limitation).

### Phase 4 - Investigation
- [x] Stack-trace parsers for Rust, Python, JavaScript/TypeScript (V8), Java, Go and .NET, with
  explicit unresolved/ambiguous frames and a documented supported subset.
- [x] Incident investigation service: path resolution, containing symbol, bounded source context, direct
  dependencies/dependents, impact, ownership, churn and candidate tests, with FACT / CORRELATION /
  HYPOTHESIS evidence.
- [x] CLI: `codecursor investigate <repo> <trace-file>` with `--json`.
- [ ] Incident Mode screen and saved local investigations (persistence needs its own migration).

### Phase 5 - Behaviour
- [x] Explicit framework adapters over indexed source: Express/Fastify route calls, FastAPI/Flask
  decorators and fetch/axios client references, with literal-path matching between clients and
  endpoints.
- [x] `AppService::flow` with bounded file, line and entry caps, and explicit limitations; CLI
  `codecursor flow <repo> [path]` with `--json`.
- [ ] Data Flow Explorer screen (canvas, filters, inspector, lazy neighbourhood expansion).
- [ ] Deeper flow (service -> repository -> database, handler call chains) - the current parser
  output has no persisted call arguments or route model to support it honestly.

### Phase 6 - Evolution
- [x] Architecture drift over the existing time-lapse frames (no duplicate snapshot store): metric
  timeline (files, edges, cycles, cycle members, health, density, fan extremes, policy compliance)
  and a frame comparison (edge deltas with samples, new/removed cycles, new/resolved violations).
- [x] CLI: `codecursor drift <repo> [from] [to]` with `--json`.
- [ ] Drift screen (trend charts, snapshot timeline, revision selector, before/after).
- [ ] Code Archaeology workspace over real Git history (service, screen, diff panel).

### Phase 7 - AI investigation layer
- [ ] Evidence bundle for the assistant, navigable citations and deterministic fallback.

### Phase 8 - UI polish
- [~] Existing 12 screens use the shared design system (0.5.0).
- [ ] Navigation regrouped for the new screens; universal inspector extended to new entity kinds.

### Phase 9 - Hardening
- [x] Existing regression suite kept green after the foundation change.
- [ ] Migration test from a real v3 database followed by a fresh index (added with the migration test below).
- [x] Migration v3 -> v4 covered by the storage test suite.

### Phase 10 - Release
- [ ] Version 0.6.0 synchronised, changelog, release notes, status, README and in-app docs updated.
- [ ] Release build, NSIS installer and SHA-256 checksum generated and verified.

## Definition of done for this increment

- Schema v4 migrates an existing database in place without data loss.
- Relationships are generated from stored imports and symbols, never fabricated.
- Queries are parameterised and bounded.
- `cargo test --workspace --offline`, frontend typecheck, contract, i18n and theme checks pass.
