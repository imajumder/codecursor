# CodeCursor v0.8.0 - Runtime Data Model

Runtime evidence lives in a **separate SQLite database** from the repository index. All timestamps are
`u64` Unix nanoseconds (never floating point), all durations are `u64` nanoseconds, and OTLP decimal strings are
parsed as integers without precision loss.

## Domain types (`codecursor-runtime`)

```rust
pub struct RuntimeDataset {
    pub id: i64,
    pub repository_id: i64,
    pub name: String,
    pub import_source: String,        // file | receiver
    pub format: String,               // otlp-json
    pub fingerprint: String,          // sha256 of the canonical payload
    pub source_revision: Option<String>,
    pub indexed_revision: Option<String>, // repository HEAD when imported/mapped
    pub observed_start: Option<u64>,
    pub observed_end: Option<u64>,
    pub imported_at: String,
    pub service_count: u32,
    pub trace_count: u32,
    pub span_count: u32,
    pub status: String,               // complete | partial | failed
    pub diagnostics_json: String,
}

pub struct RuntimeTrace {
    pub dataset_id: i64,
    pub trace_id: String,             // 32 lowercase hex chars
    pub root_span_id: Option<String>,
    pub start: u64,
    pub end: u64,
    pub duration: u64,
    pub root_service: Option<String>,
    pub status: String,
    pub span_count: u32,
}

pub struct RuntimeSpan {
    pub dataset_id: i64,
    pub trace_id: String,
    pub span_id: String,              // 16 lowercase hex chars
    pub parent_span_id: Option<String>,
    pub name: String,
    pub kind: String,                 // internal | server | client | producer | consumer
    pub start: u64,
    pub end: u64,
    pub duration: u64,
    pub service: Option<String>,
    pub operation: Option<String>,
    pub status_code: String,          // unset | ok | error
    pub status_description: Option<String>,
    pub resource_attributes_json: String,
    pub scope_json: String,
    pub attributes_json: String,
    pub events_json: String,
    pub links_json: String,
}

pub struct RuntimeMapping {
    pub dataset_id: i64,
    pub repository_id: i64,
    pub span_id: String,
    pub target_type: String,          // file | symbol | service
    pub target_id: String,            // indexed path or qualified symbol
    pub method: String,               // exact_path | prefix_mapping | unique_symbol | service_mapping | heuristic
    pub confidence: Confidence,
    pub diagnostics: String,
    pub source_path: Option<String>,
    pub source_line: Option<u32>,
    pub source_function: Option<String>,
    pub mapped_at: String,
}

pub enum Confidence { ExactSource, UniqueSymbol, ServiceMapped, Inferred, Unmapped }
```

Attribute values keep their OpenTelemetry type (`str`, `bool`, `int`, `double`, `bytes`, `array`, `kvlist`) with a
bounded nesting depth.

## Runtime database schema (v1)

```sql
CREATE TABLE runtime_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE runtime_datasets (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    import_source TEXT NOT NULL,
    format TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    source_revision TEXT,
    indexed_revision TEXT,
    observed_start INTEGER,
    observed_end INTEGER,
    imported_at TEXT NOT NULL,
    service_count INTEGER NOT NULL,
    trace_count INTEGER NOT NULL,
    span_count INTEGER NOT NULL,
    status TEXT NOT NULL,
    diagnostics_json TEXT NOT NULL DEFAULT '[]'
);
CREATE UNIQUE INDEX runtime_datasets_fingerprint ON runtime_datasets(repository_id, fingerprint);
CREATE INDEX runtime_datasets_repository ON runtime_datasets(repository_id, imported_at);

CREATE TABLE runtime_traces (
    dataset_id INTEGER NOT NULL REFERENCES runtime_datasets(id) ON DELETE CASCADE,
    trace_id TEXT NOT NULL,
    root_span_id TEXT,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    duration INTEGER NOT NULL,
    root_service TEXT,
    status TEXT NOT NULL,
    span_count INTEGER NOT NULL,
    PRIMARY KEY (dataset_id, trace_id)
);
CREATE INDEX runtime_traces_start ON runtime_traces(dataset_id, start);

CREATE TABLE runtime_spans (
    dataset_id INTEGER NOT NULL REFERENCES runtime_datasets(id) ON DELETE CASCADE,
    trace_id TEXT NOT NULL,
    span_id TEXT NOT NULL,
    parent_span_id TEXT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    duration INTEGER NOT NULL,
    service TEXT,
    operation TEXT,
    status_code TEXT NOT NULL,
    status_description TEXT,
    resource_attributes_json TEXT NOT NULL DEFAULT '{}',
    scope_json TEXT NOT NULL DEFAULT '{}',
    attributes_json TEXT NOT NULL DEFAULT '{}',
    events_json TEXT NOT NULL DEFAULT '[]',
    links_json TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (dataset_id, trace_id, span_id)
);
CREATE INDEX runtime_spans_trace ON runtime_spans(dataset_id, trace_id, start);
CREATE INDEX runtime_spans_service ON runtime_spans(dataset_id, service, operation);
CREATE INDEX runtime_spans_start ON runtime_spans(dataset_id, start);

CREATE TABLE runtime_mappings (
    id INTEGER PRIMARY KEY,
    dataset_id INTEGER NOT NULL REFERENCES runtime_datasets(id) ON DELETE CASCADE,
    repository_id INTEGER NOT NULL,
    span_id TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    method TEXT NOT NULL,
    confidence TEXT NOT NULL,
    diagnostics TEXT NOT NULL DEFAULT '',
    source_path TEXT,
    source_line INTEGER,
    source_function TEXT,
    mapped_at TEXT NOT NULL
);
CREATE INDEX runtime_mappings_span ON runtime_mappings(dataset_id, span_id);
CREATE INDEX runtime_mappings_target ON runtime_mappings(target_type, target_id);

CREATE TABLE runtime_import_diagnostics (
    id INTEGER PRIMARY KEY,
    dataset_id INTEGER REFERENCES runtime_datasets(id) ON DELETE CASCADE,
    severity TEXT NOT NULL,
    message TEXT NOT NULL,
    context TEXT
);

CREATE TABLE runtime_receiver_sessions (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL,
    started_at TEXT NOT NULL,
    stopped_at TEXT,
    address TEXT NOT NULL,
    accepted INTEGER NOT NULL DEFAULT 0,
    rejected INTEGER NOT NULL DEFAULT 0,
    spans INTEGER NOT NULL DEFAULT 0
);
```

Events and links are stored as bounded JSON on the span row rather than separate tables: they are read with their
span and never queried independently. Attributes are bounded JSON (see SECURITY_AND_PRIVACY.md).

## Identity and integrity

- Dataset identity: `(repository_id, fingerprint)` unique - repeated imports are detected, never silently multiplied.
- Trace identity: `(dataset_id, trace_id)`; span identity: `(dataset_id, trace_id, span_id)`.
- Deleting a dataset cascades to traces, spans, mappings and diagnostics.
- Repository deletion removes the repository's datasets through the service (the runtime DB has no FK to the main DB).
- Imports are transactional: a dataset row and all of its children commit together, or the dataset is marked
  `partial`/`failed` with diagnostics.

## Limits (defaults)

| Limit | Value |
| --- | --- |
| Request / file size | 50 MiB |
| Spans per import | 500 000 |
| Attributes per span or resource | 128 |
| Attribute value size | 8 KiB |
| Attribute nesting depth | 4 |
| Events per span | 64 |
| Links per span | 64 |
| Trace depth | 128 |
| Page size for lists | 50 (max 500) |
| Graph nodes per query | 500 |
