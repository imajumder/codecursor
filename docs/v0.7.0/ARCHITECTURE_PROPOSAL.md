# CodeCursor v0.7.0 - Architecture Proposal

## Shape

The v0.6 architecture is kept: one Rust workspace, one SQLite knowledge base, one `AppService`, and the
Tauri/React desktop on top of it. v0.7 adds capability, not a second pipeline.

```
analyzers (scanner, language, resolver, gitintel, quality, architecture, flow, trace)
        -> indexer (one pipeline, parse cache, transactional snapshot)
        -> SQLite (files, symbols, imports, edges, findings, history, semantic_relationships,
                   saved_investigations, investigation_evidence)
        -> AppService (architecture, change, coverage, incident, flow, drift, investigations)
        -> Tauri commands | CLI | integration tests
        -> React screens (TanStack Query + Zustand, no analysis in TypeScript)
```

## New modules added in v0.7.0

| Location | Purpose | Status |
| --- | --- | --- |
| `crates/storage` schema v5, read/write | Saved investigations and evidence references | Implemented |
| `crates/app/src/investigations.rs` | Validation, staleness, reopen/rename/delete | Implemented |
| `ui/src/monaco.ts` | Selective language contributions | Implemented |

## Planned modules (deferred)

| Location | Purpose |
| --- | --- |
| `crates/app/src/test_intelligence.rs` | Test discovery adapters and source mapping |
| `crates/app/src/archaeology.rs` | Per-file commit history, co-change, diffs |
| `ui/src/views/Investigations.tsx` | Saved investigation list and detail |
| `ui/src/views/ChangeRadar.tsx`, `IncidentMode.tsx`, `DataFlow.tsx`, `Drift.tsx`, `Archaeology.tsx` | Remaining workspaces |

## Principles

- Rust computes repository facts; React presents them.
- Saved investigations store a result snapshot plus stable evidence pointers, never a copy of the graph.
- Every relationship and finding carries provenance and a categorical confidence.
- Analysis is bounded (frames, files, entries, depth) and reports what it could not do.
