# CodeCursor v0.6.0 - Architecture Proposal

## One knowledge engine

```
                    +----------------------------+
  repository files  |  scanner / language /     |
  git history       |  resolver / gitintel       |
  coverage reports  |  quality / coverage        |
                    +-------------+--------------+
                                  | facts
                                  v
                    +----------------------------+
                    |  indexer: one pipeline     |
                    |  parse cache, transactional|
                    +-------------+--------------+
                                  | snapshot
                                  v
                    +----------------------------+
                    |  SQLite: canonical rows    |
                    |  files, symbols, imports,  |
                    |  edges, findings, history, |
                    |  semantic_relationships    |
                    +-------------+--------------+
                                  | queries
                                  v
                    +----------------------------+
                    |  AppService (crates/app)   |
                    |  one shared service layer  |
                    +----+----------+------------+
                         |          |            |
                    Tauri UI     CLI         integration tests
```

The desktop, the CLI and the tests keep reading the same `AppService`. New intelligence systems
(architecture policy, change radar, incident investigation, drift, archaeology) are service methods
over this database, not separate indexes.

## Semantic relationship layer (implemented in this increment)

The existing graph (`edges`) stays the fast path-based import graph. Above it, a typed relationship
table records *why* two things are related:

- Entities are referenced by `(kind, ref)`, where `ref` is an existing identity: a file path, a
  symbol id or qualified name, an external package name. No entity is copied.
- Relationships are written inside the same transaction as the snapshot, derived from rows that
  were just stored (`imports` joined to source and target files, `symbols` joined to files).
- Each row records detection method, analyzer and version, path and line range, resolution status
  and a confidence category. `first_seen` is preserved across reindexing; `last_seen` advances.

This satisfies "shared intelligence model" without migrating the existing screens off `edges`.

## New crates and modules

| Location | Purpose | Status |
| --- | --- | --- |
| `crates/architecture` | Policy model, TOML parsing/validation, rule evaluation | Implemented, tested |
| `crates/app/src/architecture.rs` | Load/save `.codecursor/architecture.toml`, evaluate via the service | Implemented, tested |
| `crates/app/src/change.rs` | Change Radar assembly (diff, impact, coverage, risk factors) | Planned |
| `crates/app/src/incident.rs` | Stack-trace parsing and investigation bundles | Planned |
| `crates/app/src/drift.rs` | Snapshot metrics and comparison | Planned |
| `crates/language/src/frameworks/` | Framework adapters over parser output | Planned |

## Evidence and confidence

A relationship may only be created when an analyzer produced evidence. Confidence is categorical:

| Category | Meaning |
| --- | --- |
| DIRECT | Stated literally by the source: an import specifier, a definition, a stack frame. |
| PARSED | Derived from the parser's structured output with no heuristic step. |
| INFERRED | A documented heuristic (for example a test naming convention); must be labelled in the UI. |
| OBSERVED | Imported evidence from an external report (coverage) or recorded history. |
| UNKNOWN | Resolution failed; the row records the attempt, not a claimed target. |

No percentage confidence is assigned without a calibration methodology.

## Performance and safety

- All relationship queries are parameterised and `LIMIT`-bounded by the caller-facing API.
- Population is set-based SQL inside the existing snapshot transaction, so indexing cost grows with
  rows, not with per-file round trips.
- Traversal APIs in later phases must carry depth and node caps, like the existing impact query.
- Migrations are ordered, transactional and only additive.
