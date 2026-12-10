# CodeCursor v0.8.0 - Implementation Plan and Phase 0 Audit

Runtime Intelligence. This document records the audited baseline, the v0.7 reconciliation, the technical debt found
and the phase checklist. `[ ]` not started, `[/]` in progress, `[x]` implemented and tested, `[!]` blocked/deferred.

## Baseline (verified 2026-12-10)

| Fact | Value |
| --- | --- |
| Branch | `main`, working tree has uncommitted HTTPS transport work on top of the v0.7.0 tag |
| Release tag | `v0.7.0` -> `bec907c` (pushed); `main` = `bec907c` + local changes |
| Version | 0.7.0 (Cargo, Tauri, UI, NSIS, install.ps1 synchronized) |
| Workspace | 15 crates in `crates/` plus the Tauri shell in `src-tauri` |
| Database | main index DB schema v8 |
| Tauri contract | 75 commands (75 invocations, 75 return types) |
| Rust tests | 234 passed, 1 ignored (network HTTPS round trip) |
| Clippy / rustfmt | 0 warnings / clean |
| Frontend | 20 screens, 1041 English = 1041 Hindi keys, 15 theme tokens |
| Bundle | entry 394.39 kB (gzip 100.58), monaco 2 355.33 kB (gzip 607.67), charts 1 040.15, graph 379.06 |
| Accessibility | Lighthouse 100 on the shell (both themes reviewed) |

Checks run for this audit: `cargo test --workspace --offline`, `cargo fmt --all --check`,
`cargo clippy --offline --workspace --all-targets`, `npm run typecheck`, `npm run build`,
`node scripts/check-contract.mjs`, `node scripts/check-i18n.mjs`, `node scripts/check-theme.mjs`.

## v0.7 reconciliation (masterplan 1.2)

| # | Item | Actual state |
| --- | --- | --- |
| 1 | Coverage persistence, schema v6 | Done and tested: `coverage_imports`, `coverage_file_records`, `coverage_line_records`; schema is now **v8** (v7 architecture evaluations, v8 import names) |
| 2 | Coverage comparison | Done and tested end-to-end (two stored LCOV reports compared: gained/lost lines, repository isolation) |
| 3 | Test Intelligence Tauri commands | Five: `test_intelligence`, `test_impact`, `store_coverage`, `coverage_imports`, `compare_coverage` |
| 4 | Investigation persistence | Schema v5, service CRUD + staleness, saved from Incident Mode, managed in the Investigations screen |
| 5 | Architecture visual editor | Done: visual layer/rule editor, Rust serialization, ordering, layer graph, exceptions, named rulesets |
| 6 | Code Archaeology | Service + CLI + screen (file-level; symbol history documented as deferred) |
| 7 | AI investigation integration | Rust context assembler for seven modules, validated citations, hardened prompt, saved conversations, context preview, retry |
| 8 | Current command-contract count | **75** |
| 9 | Current database schema | **v8** |
| 10 | Existing deferred features | Deeper Data Flow chains, symbol-level archaeology, per-test line attribution, frontend interaction tests |

Post-release changes are preserved: HTTPS transport (rustls + Mozilla roots), the coverage comparison test and the
documentation updates. Historical v0.7.0 release records are not overwritten; current-state documents were updated.

## Technical debt and inconsistencies found

1. **Second database boundary needed.** Runtime telemetry is high volume; it must not bloat the repository index DB.
   The plan introduces a separate runtime database with its own schema version (see ARCHITECTURE_PROPOSAL.md).
2. **No frontend test runner.** Vitest/Testing Library/Playwright are not installed and the npm cache has metadata
   only. Runtime screen interactions will be documented as unverified unless packages become available.
3. **OTLP Protobuf unavailable offline.** `prost`, `prost-types`, `opentelemetry-proto` and `tonic` are not in the
   cargo cache. The masterplan permits documenting this and delivering a complete JSON path rather than a partial
   binary decoder.
4. **No recorded performance benchmarks.** The `bench` harness exists but no numbers are recorded; the runtime
   performance plan defines targets and a measurement method instead of claiming results.
5. **Time-lapse frames are lossy** (no author, symbols or findings per frame). Drift documents this; runtime
   comparison does not depend on it.
6. **Dynamic i18n lookups** (`nav.*`, `view.*`, severity and recommendation tables) are reported as unused by the
   checker. Documented false positives, not dead resources.
7. **Documentation drift.** Several current-state documents carried earlier counts; they were reconciled during this
   audit.
8. **Installed app vs working tree.** The installed desktop build predates the latest uncommitted HTTPS work; a
   rebuild is required before release validation.

## Phase checklist

### Phase 0 - Repository audit and release reconciliation
- [x] Repository, services, schema, contracts and UI inspected.
- [x] Baseline checks executed and recorded above.
- [x] v0.7 reconciliation table completed.
- [x] Ten required planning documents produced under `docs/v0.8.0/`.
- [ ] **User approval of these findings** before Phase 1.

### Phase 1 - Runtime domain and storage
- [x] `codecursor-runtime` crate: domain types (dataset, trace, span, mapping, confidence, attribute
  values, IDs, limits), validation helpers and unit tests.
- [x] `RuntimeStore`: separate SQLite database (`runtime/runtime.db` beside the index), own
  `PRAGMA user_version`, transactional ordered migrations.
- [x] Dataset/trace/span/mapping persistence in one transaction, computed counts, deletion with
  cascade, indexes for repository, trace, service and start-time queries.
- [x] `AppService` owns the runtime store (`in_memory()` opens an in-memory runtime DB).
- [x] Tests: fresh schema, idempotent migration, reopen, duplicate fingerprint, invalid identity,
  reversed timestamps, deletion, repository isolation, service integration.
- [ ] Migration from an older runtime schema and a failed-migration rollback test: runtime schema
  v1 is the first version, so both become testable when v2 is introduced.

### Phase 2 - OpenTelemetry ingestion
- [ ] OTLP/HTTP JSON decoder for `ExportTraceServiceRequest`.
- [ ] Normalization, validation, diagnostics, fingerprint, duplicate handling.
- [ ] Bounded import with partial-import status.
- [ ] Protobuf: [!] deferred (no `prost`/`opentelemetry-proto` offline; no partial decoder).

### Phase 3 - Source and service correlation
- [x] Canonical and deprecated code attributes, configurable aliases (`.codecursor/runtime.toml`,
  validated and saved through `AppService`).
- [x] Path normalization and prefix mappings with traversal protection; telemetry paths never
  touch the filesystem.
- [x] Deterministic matching precedence, symbol/line validation, innermost-symbol tie-break,
  revision-mismatch downgrade, service mappings, ambiguity diagnostics.
- [x] Mapping provenance (method, confidence, diagnostics, path/line/function) persisted in
  `runtime_mappings` and queried by the service.
- [x] Tests: 9 correlation unit tests and an end-to-end service test.

### Phase 4 - Trace Explorer
- [ ] Paginated trace list with filters.
- [ ] Waterfall with hierarchy, selection and inspector.
- [ ] Source navigation for verified mappings only.

### Phase 5 - Runtime execution graph
- [x] Observed relationship extraction (parent/child spans) at file level, with service-level
  aggregation when no verified file mapping exists.
- [x] Static / observed / combined modes with distinct edge classes (`both`, `observed`, `static`,
  `service`), a legend and shapes as well as colours.
- [x] Filters (service, minimum observations, resolved only, edge types), bounded result with an
  explicit expand step, node/edge caps, search dimming, fit/reset and inspector navigation.
- [x] Static-vs-observed summary (both / observed only / static only / unresolved), observation window
  and the explicit caveats that static-only does not mean unused.
- [x] Tests: 4 graph unit tests.

### Phase 6 - Performance intelligence
- [x] Aggregation per service/operation/kind with min, max, mean, median, p90, p95, errors.
- [x] Exclusive duration subtracts the union of direct children (overlaps merged, clamped,
  inconsistent timing reported); trace duration is never the sum of nested spans.
- [x] Nearest-rank percentiles with the documented formula, the sample count always shown and
  insufficient samples marked below the configurable minimum.
- [x] Error analytics, operation ranking, service comparison, timeline buckets, dashboard with
  ECharts and the operation inspector.
- [x] Tests: 5 performance unit tests with known fixture values.

### Phase 7 - Behavioural regression
- [x] Baseline/candidate selectors, repository and revision checks, shared-service compatibility,
  sampling/partial-import warnings.
- [x] Metric and relationship comparison: operation medians (p95 only above the sample minimum),
  error rates, new and gone operations, new and gone service interactions, dataset metadata.
- [x] Evidence-based classifications with documented thresholds (5% median change, 1 percentage
  point error rate) and `INSUFFICIENT_EVIDENCE` below the sample minimum.
- [x] Behaviour Changes screen and the explicit "observation, not causation" caveat.
- [x] Tests: 3 regression unit tests.

### Phase 8 - Local OTLP receiver
- [x] Opt-in and disabled by default; started only by an explicit command.
- [x] Bound to `127.0.0.1` only (ephemeral or chosen port), per-session bearer token, 50 MiB
  request cap, 60 requests/minute, JSON content type only (Protobuf answered `415`).
- [x] Orderly shutdown: stop flag, joined thread, socket released, session counters recorded in
  `runtime_receiver_sessions`, automatic stop when the application exits.
- [x] Receiver panel in the Trace Explorer: start/stop, live address, token, counters, last status
  and the exporter environment variables (built in Rust) with copy.
- [x] Tests: 5 receiver unit tests (parsing, validation, token/config, responses, rate window).

### Phase 9 - AI and existing intelligence integration
- [x] Runtime investigation contexts assembled in Rust from stored objects: `runtime_trace`,
  `runtime_span`, `runtime_performance`, `runtime_graph`, `runtime_behaviour` (dataset, trace,
  span, operation, mapping and comparison ids all come from the database, never from the model).
- [x] AI entry points from Trace Explorer (span or trace), Performance (operation), Execution Graph
  (node/edge) and Behaviour Changes (comparison).
- [x] Prompt asks for VERIFIED / CORRELATION / HYPOTHESIS / RECOMMENDATION / UNKNOWN labels and never
  a root-cause claim; file citations remain validated against the bundle.
- [x] Offline deterministic fallback leads with the investigation summary and notes.
- [x] Remote transmission stays an explicit user action; local providers still work.
- [!] "Show related runtime traces" from Incident Mode: incident evidence carries no runtime
  dataset reference yet, so no fabricated link is offered.

### Phase 10 - UI and product integration
- [x] Runtime navigation group with six working screens: Runtime Overview, Trace Explorer, Execution Graph,
  Performance, Behaviour Changes, Runtime Datasets.
- [x] Universal Inspector reused for spans, graph nodes/edges and performance operations.
- [x] Runtime Overview totals (datasets, traces, spans, services, mapped/unmapped, errors, storage), latest
  dataset, receiver start/stop and quick actions, with an onboarding empty state.
- [x] Dataset manager: rename, compare handoff, delete with confirmation, storage usage.
- [x] Empty and error states on every runtime screen; English and Hindi resources; in-app documentation
  sections for Runtime Intelligence and the runtime screens.
- [!] Retention settings and preview (Part 11.2) are planned for Phase 11.

### Phase 11 - Security and performance hardening
- [x] Import limits, attribute redaction and receiver security (Phases 2 and 8).
- [x] Retention policy stored per repository, with an explicit preview and an explicit apply;
  whole datasets only, newest always kept, nothing pruned silently.
- [x] Retention panel in the Datasets screen (age, spans, storage, auto-prune preference).
- [x] Large-dataset harness at 1k / 10k / 100k spans with recorded insert, size, lookup, waterfall,
  performance, graph and comparison timings (`PERFORMANCE_PLAN.md`).
- [!] Memory usage is not measured; the database size is reported instead.

### Phase 12 - Release validation
- [ ] Full gates, version 0.8.0, installer, checksum, installation verification.

## Scope decisions to review

1. **OTLP JSON first and only in v0.8.0**, Protobuf deferred with a documented reason (no offline decoder dependency).
2. **Separate runtime database** `runtime/runtime.db` beside the main database, same SQLite wrapper, own version.
3. **No new visualization libraries**: Cytoscape for execution graphs, ECharts for performance.
4. **Receiver uses a synchronous loopback HTTP listener** in the desktop shell, disabled by default, token required.
5. **Service mappings via `.codecursor/runtime.toml`** validated by Rust, stored per repository.

## Gap closure (after approval)

A full recheck against the masterplan found and closed:

- [x] CLI runtime commands (`runtime import|datasets|trace|graph|performance|compare`, with `--json`).
- [x] Import preview before committing and the duplicate choice (skip or import under a new name).
- [x] Resource attributes and instrumentation scope in the span inspector.
- [x] Execution graph time window, branch focus and mapped/unmapped service distinction.
- [x] Runtime dataset export (JSON; attributes opt-in) saved through the native dialog.
- [x] Configurable attribute exclusions, applied during import.
- [x] Correlation configuration editor for `.codecursor/runtime.toml`.
- [x] Latency distribution in the performance report and screen.
- [x] Runtime evidence opened from the assistant (dataset + trace handoff into Trace Explorer).
- [x] Trace links in the Behaviour Changes table.
- [x] Dataset repository reassignment with explicit confirmation.

Still open and documented:

- [!] Incident Mode -> related runtime traces: incident evidence carries no runtime dataset reference, and the
  handoff needs an operation filter.
- [!] Behaviour Changes source references for changed operations.
- [!] OTLP Protobuf (no decoder crate available offline; a partial decoder is not allowed).
- [!] Frontend interaction tests (no runner available offline).
