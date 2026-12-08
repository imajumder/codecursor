# CodeCursor v0.6.0 - Test Plan

## Baseline

- `cargo test --workspace --offline`: 167 passed before this increment.
- `npx tsc --noEmit`, `check-contract.mjs` (35 commands), `check-i18n.mjs` (560/560),
  `check-theme.mjs` (15 tokens), `vite build`: green before this increment.

## Tests for the semantic evidence foundation (this increment)

Storage integration tests in `crates/storage/tests/storage.rs`:

1. **Migration from v3**: open a database created at schema v3 with a repository, file and symbol,
   run the migration, then assert the existing rows survive and `semantic_relationships` exists.
2. **Population from a snapshot**: store an index payload with a resolved import, an external
   import and a symbol, then assert the exact relationship rows (kinds, refs, relation, detection,
   resolution, confidence, line range).
3. **Upsert and retention**: store the same relationship twice; `first_seen` is unchanged,
   `last_seen` advances, and there is still exactly one row. Store a snapshot without the import;
   the stale relationship is removed.
4. **Bounded filtered query**: filter by source and relation and assert the limit is honoured.

## Tests for the Architecture Constitution (implemented)

`crates/architecture` unit tests (13):

1. The documented example parses and validates.
2. An unknown rule type is rejected with its TOML line.
3. Unknown layer references and duplicate layer ids are reported.
4. An unsupported policy version is rejected.
5. Layer globs match nested paths and reject others.
6. Forbidden dependency names the violating edge.
7. Layer direction flags upward dependencies.
8. Cycles are found once per strongly connected component.
9. Fan-in and fan-out thresholds are enforced.
10. Protected modules reject unlisted importers.
11. Restricted external packages and path exclusions apply.
12. Compliance counts failing rules, not violations (1 of 2 rules = 50.0%).
13. `[architecture] forbid_cycles` adds one implicit rule.

`crates/app/tests/service.rs`: a policy is validated, an invalid document is not written, a valid one is saved and
evaluated against the real indexed fixture (cycle violation).

## Tests for change intelligence (implemented)

`crates/app` unit tests:

1. LCOV parsing (hit/missed lines, rate), rejection of a `DA:` record outside `SF:`.
2. Cobertura parsing (class paths, hit lines) and rejection of unbalanced tags / unquoted attributes.
3. Remapping absolute CI paths and merging two records of the same file.
4. Format detection by extension and content.
5. Test-path recognition and test/source stem matching (the naming heuristic).

`crates/app/tests/service.rs` integration test on the indexed fixture:

6. A modified tracked file is reported by the working-tree diff; `b.ts` is a direct dependent at
   depth 1; the `a <-> b` cycle drives the classification to `critical`; the imported coverage maps
   to `src/a.ts` and its two missed lines are counted; the missing architecture policy is reported
   as a limitation instead of a silent pass.

## Tests for Incident Mode (implemented)

`crates/app/src/trace.rs` unit tests:

1. Python `File "...", line N, in f` frames and the final exception line.
2. V8 frames with a function, without one, and with `async`.
3. Rust panic header plus a backtrace `N: fn` / `at path:line:col` pair.
4. Java, Go and .NET frames.
5. `path:line[:column]` splitting for Windows drive paths and scoped packages.
6. Arbitrary text is not turned into frames; unparseable frame-like lines are kept as unparsed.

`crates/app/src/incident.rs` unit test:

7. Exact match, absolute-path suffix match, unique basename suffix, and ambiguous basenames.

`crates/app/tests/service.rs` integration test on the indexed fixture:

8. A Python-style frame pointing at `src/a.ts:2` resolves to that file, finds symbol `a`, lists `src/b.ts`
   as a dependent, includes source context, and produces FACT and CORRELATION evidence; a missing path
   stays unresolved; the exception line is captured.

## Tests for Data Flow (implemented subset)

`crates/app/src/flow.rs` unit tests:

1. Express routes are detected with method, path, line and a named handler; `app.use` and a route
   string inside `console.log` are ignored.
2. Python decorators are labelled FastAPI or Flask from the file's imports, the handler is taken from
   the following `def`, and an unknown framework is marked `INFERRED`; `@app.route` is `ANY`.
3. Client references are found anywhere in a line (`await fetch(...)`), axios methods keep their verb,
   non-literal URLs are ignored, and a host-prefixed URL is reduced to its path for matching.

## Tests for Architecture Drift (implemented)

`crates/app/src/drift.rs` unit tests:

1. Fan-in/fan-out extremes count distinct neighbours (duplicates and self edges do not inflate).
2. Density is edges/files, with the documented rounding and the zero-files case.

`crates/app/tests/service.rs` integration test:

3. Two stored frames (one edge, then the same edge plus its reverse) compare as: one edge added,
   one new cycle, health delta -1, and the new cycle names both files. A repository without a
   policy reports `policy_evaluated = false`.

## Required tests for the deferred phases

| Phase | Tests |
| --- | --- |
| Architecture Constitution | TOML parse, unknown rule rejection, line diagnostics, each rule category, violation path attribution, CLI exit codes, service parity |
| Change Radar | Diff source selection, dependents/depth, risk factors, LCOV and Cobertura import, candidate-test confidence labels |
| Incident Mode | Per-runtime stack parsers, unresolved frames, symbol resolution, correlation classification (FACT/CORRELATION/HYPOTHESIS) |
| Data Flow | Express/Fastify/FastAPI/Flask fixtures, adapter isolation, unresolved diagnostics, lazy expansion bounds |
| Drift | Metric definitions, snapshot preservation, before/after comparison, first-snapshot attribution |
| Archaeology | Real git fixture history, file timeline, related changes, diff retrieval |
| AI layer | Context budget, citations resolve to evidence, deterministic fallback, no fabricated facts |

## Frontend

No new screens in this increment, so the existing checks stay the gate: typecheck, production
bundle, contract and i18n parity. Future screens must add: renders with real backend data, loading,
empty and error states, filters, navigation, inspector, graph controls, theme switch and translation
keys.

## Environment limitations (recorded, not hidden)

- No Playwright/Vitest in the offline environment; UI verification is typecheck, bundle, contract,
  i18n and theme parity.
- No interactive desktop review is available from this shell; visual theme and resize checks are
  documented as unverified.
