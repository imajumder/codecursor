//! Schema and migrations of the separate runtime telemetry database.
//!
//! Runtime telemetry grows much faster than the repository index, so it has
//! its own SQLite file and its own `PRAGMA user_version`, independent of the
//! main database schema. Migrations are ordered, additive and applied inside a
//! transaction.

/// Current runtime schema version.
pub const RUNTIME_SCHEMA_VERSION: i64 = 1;

/// Ordered runtime migrations.
pub const RUNTIME_MIGRATIONS: &[(i64, &str)] = &[(1, RUNTIME_MIGRATION_1)];

const RUNTIME_MIGRATION_1: &str = r#"
CREATE TABLE runtime_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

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

CREATE UNIQUE INDEX runtime_datasets_fingerprint
    ON runtime_datasets(repository_id, fingerprint);
CREATE INDEX runtime_datasets_repository
    ON runtime_datasets(repository_id, imported_at);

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
"#;
