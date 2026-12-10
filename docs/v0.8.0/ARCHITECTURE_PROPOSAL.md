# CodeCursor v0.8.0 - Architecture Proposal

## Principles

1. Extend the existing workspace; never rewrite it.
2. One repository knowledge model. Runtime evidence is a **separate store**, joined to the repository index by
   repository id and normalized paths - never a second repository graph.
3. STATIC, OBSERVED and INFERRED remain distinct everywhere: in storage, service results, graph edge kinds, the
   inspector and the AI context.
4. Rust computes; React presents.

## Layering

```
 telemetry files / OTLP receiver
            |
            v
 +--------------------------+      +-----------------------------+
 | codecursor-runtime       |      | repository index (existing) |
 | OTLP JSON decode         |      | files, symbols, imports,    |
 | normalize -> validate    |      | edges, findings, history    |
 | hierarchy, aggregation   |      +--------------+--------------+
 | comparison, correlation  |                     |
 +------------+-------------+                     |
              |                                   |
              v                                   v
 +-----------------------------------------------------------+
 | codecursor-app: AppService                                |
 |  runtime services + correlation with the repository index |
 +----------------------------+------------------------------+
                              |
              +---------------+---------------+
              |                               |
              v                               v
 +---------------------------+    +---------------------------+
 | runtime.db (separate)     |    | index.db (existing)       |
 | datasets, traces, spans,  |    | unchanged schema v8       |
 | events, mappings,         |    |                           |
 | diagnostics, receiver     |    |                           |
 +---------------------------+    +---------------------------+
                              |
                              v
                    Tauri commands | CLI | tests
                              |
                              v
              React Runtime group (6 screens) + Inspector
```

## New crate: `codecursor-runtime`

Pure domain logic, no database, no Tauri:

- `otlp` - OTLP JSON decoding into typed request structs.
- `model` - Dataset, Trace, Span, Event, Link, AttributeValue, RuntimeMapping, Observation, confidence.
- `validate` - ID shapes, timestamps, parent references, limits, diagnostics.
- `aggregate` - inclusive/exclusive duration, percentiles, error rates, service/operation grouping.
- `compare` - dataset compatibility and behavioural classifications.
- `correlate` - source attribute extraction, path normalization, deterministic matching.

Dependencies: `serde`, `serde_json`, `thiserror`, `sha2` (fingerprint), `base64` (bytes attributes).
The project's existing crates are reused where they already own a concept (`codecursor-core` for shared error and
language types).

## Storage

`crates/storage/src/runtime.rs` plus `runtime_schema.rs`, built on the existing `codecursor-sqlite` wrapper:

- Separate database file, own `PRAGMA user_version` (runtime schema v1).
- Location: `runtime/runtime.db` beside the main database in the established CodeCursor data directory. This keeps
  one storage-location configuration; the masterplan's `%LOCALAPPDATA%` suggestion is superseded by the existing
  configuration (documented deviation).
- `RuntimeStore` owns its connection; `AppService` opens it alongside the main `Database` (`in_memory` tests get an
  in-memory runtime DB).
- No runtime table is added to the repository index database.

## Service layer

`AppService` runtime methods (names follow existing conventions):

```
import_runtime_traces(repository_id, path, options) -> RuntimeImportView
list_runtime_datasets(repository_id)               -> Vec<RuntimeDataset>
get_runtime_dataset(dataset_id)                    -> Option<RuntimeDataset>
delete_runtime_dataset(dataset_id)                 -> bool
query_runtime_traces(dataset_id, filter, page)     -> PagedRuntimeTraces
get_runtime_trace(dataset_id, trace_id)            -> Option<RuntimeTraceView>
query_runtime_graph(repository_id, dataset_id, filter) -> RuntimeGraphView
query_runtime_performance(dataset_id, filter)      -> RuntimePerformanceView
compare_runtime_datasets(repository_id, baseline, candidate) -> RuntimeComparisonView
runtime_mappings(dataset_id, filter)               -> Vec<RuntimeMapping>
```

The receiver lifecycle is desktop state in `src-tauri` (`start_runtime_receiver`, `stop_runtime_receiver`,
`runtime_receiver_status`), backed by the same import pipeline.

## Desktop shell

- Commands registered in `src-tauri`, typed returns, contract-checked.
- Import uses the existing native save/dialog infrastructure (`dialog.rs`) for file selection.
- Receiver: an explicitly started, loopback-bound HTTP listener with a generated bearer token, request and span
  limits, and orderly shutdown on disable or application exit. Synchronous `std::net` listener with a bounded
  worker set, because the service layer is synchronous; no new async runtime is added to it.

## Frontend

- `Runtime` navigation group with six screens (see UI_SPECIFICATION.md).
- `api.ts` typed contracts for every runtime command.
- Existing `Inspector` frame extended with runtime entity kinds (dataset, trace, span, service, mapping, aggregate).
- Cytoscape for the execution graph, ECharts for performance, existing tables/components elsewhere.
- English and Hindi resources for every new string.

## Evidence semantics in the graph

| Edge | Style | Meaning |
| --- | --- | --- |
| Static | Solid, directional, neutral | Resolved repository import |
| Observed | Dashed, directional, with observation count | Trace-evidenced service or span relationship |
| Inferred | Dotted, warning tone | Heuristic correlation |
| Unresolved | Faint, no arrowhead | Insufficient evidence |

Colour is never the only differentiator; the legend names each style and the inspector shows provenance.

## Documented deviations

1. Runtime DB path follows the existing data directory instead of `%LOCALAPPDATA%`.
2. OTLP Protobuf is deferred: `prost`/`opentelemetry-proto`/`tonic` are not available offline, and a partial binary
   decoder is explicitly disallowed by the masterplan.
3. Percentiles use the nearest-rank method (no histogram crate is available offline).
4. The receiver is synchronous rather than a tokio/axum service, to keep one execution model in the service layer.
