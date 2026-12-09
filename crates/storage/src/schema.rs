//! Database schema and migrations.
//!
//! Version 1 introduces the repository index, the intelligence graph, git
//! intelligence, quality findings, AI conversations and the FTS5 search index.
//! Version 2 adds the sampled dependency history that drives the time-lapse.
//! Version 3 adds workspaces, per repository settings, the incremental parse
//! cache, check baselines, the watchlist and the health score of each run.
//! Version 4 adds the typed semantic relationship layer with evidence and
//! provenance on top of the existing import graph. Version 5 adds saved
//! investigations and their evidence references. Version 6 adds persisted
//! coverage imports with their file and line records. Version 7 adds stored
//! architecture evaluations for new/resolved violation reporting. Version 8
//! records the names each import binds, for symbol-level test mapping.

/// Current schema version written to PRAGMA user_version.
pub const SCHEMA_VERSION: i64 = 8;

/// Ordered migrations. Each entry is applied once and recorded in user_version.
pub const MIGRATIONS: &[(i64, &str)] = &[
    (1, MIGRATION_1),
    (2, MIGRATION_2),
    (3, MIGRATION_3),
    (4, MIGRATION_4),
    (5, MIGRATION_5),
    (6, MIGRATION_6),
    (7, MIGRATION_7),
    (8, MIGRATION_8),
];

const MIGRATION_1: &str = r#"
CREATE TABLE repositories (
    id INTEGER PRIMARY KEY,
    root TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_indexed_at TEXT,
    last_index_status TEXT
);

CREATE TABLE index_runs (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    status TEXT NOT NULL,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    files_indexed INTEGER NOT NULL DEFAULT 0,
    symbols_indexed INTEGER NOT NULL DEFAULT 0,
    imports_indexed INTEGER NOT NULL DEFAULT 0,
    edges_indexed INTEGER NOT NULL DEFAULT 0,
    unresolved_imports INTEGER NOT NULL DEFAULT 0,
    external_imports INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    settings_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE files (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    language TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    line_count INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    parse_status TEXT NOT NULL,
    symbol_count INTEGER NOT NULL DEFAULT 0,
    imported_count INTEGER NOT NULL DEFAULT 0,
    dependent_count INTEGER NOT NULL DEFAULT 0,
    cycle_member INTEGER NOT NULL DEFAULT 0,
    UNIQUE(repository_id, path)
);

CREATE TABLE symbols (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    qualified_name TEXT NOT NULL,
    kind TEXT NOT NULL,
    line_start INTEGER NOT NULL,
    line_end INTEGER NOT NULL,
    exported INTEGER NOT NULL DEFAULT 0,
    signature TEXT,
    parent_symbol_id INTEGER REFERENCES symbols(id) ON DELETE CASCADE
);

CREATE TABLE imports (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    line INTEGER NOT NULL,
    specifier TEXT NOT NULL,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    package TEXT,
    target_file_id INTEGER REFERENCES files(id) ON DELETE SET NULL,
    detail TEXT NOT NULL DEFAULT ''
);

CREATE TABLE edges (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    source_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    target_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    line INTEGER NOT NULL,
    status TEXT NOT NULL,
    UNIQUE(source_file_id, target_file_id, line, kind)
);

CREATE TABLE commits (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    sha TEXT NOT NULL,
    author TEXT NOT NULL,
    email TEXT NOT NULL,
    committed_at TEXT NOT NULL,
    summary TEXT NOT NULL,
    files_changed INTEGER NOT NULL DEFAULT 0,
    insertions INTEGER NOT NULL DEFAULT 0,
    deletions INTEGER NOT NULL DEFAULT 0,
    UNIQUE(repository_id, sha)
);

CREATE TABLE commit_files (
    id INTEGER PRIMARY KEY,
    commit_id INTEGER NOT NULL REFERENCES commits(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    change_type TEXT NOT NULL,
    insertions INTEGER NOT NULL DEFAULT 0,
    deletions INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE quality_findings (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    rule_id TEXT NOT NULL,
    severity TEXT NOT NULL,
    path TEXT NOT NULL,
    line INTEGER NOT NULL,
    message TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT ''
);

CREATE TABLE ai_conversations (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE ai_messages (
    id INTEGER PRIMARY KEY,
    conversation_id INTEGER NOT NULL REFERENCES ai_conversations(id) ON DELETE CASCADE,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    context_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE TABLE app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE search_index USING fts5(
    entry_kind UNINDEXED,
    repository_id UNINDEXED,
    path,
    name,
    detail,
    tokenize = 'unicode61'
);

CREATE INDEX idx_files_repository ON files(repository_id, path);
CREATE INDEX idx_symbols_file ON symbols(file_id, line_start);
CREATE INDEX idx_symbols_repository_name ON symbols(repository_id, name);
CREATE INDEX idx_imports_file ON imports(file_id);
CREATE INDEX idx_imports_target ON imports(target_file_id);
CREATE INDEX idx_edges_source ON edges(source_file_id);
CREATE INDEX idx_edges_target ON edges(target_file_id);
CREATE INDEX idx_commits_repository ON commits(repository_id, committed_at DESC);
CREATE INDEX idx_commit_files_commit ON commit_files(commit_id);
CREATE INDEX idx_findings_repository ON quality_findings(repository_id, rule_id);
"#;

const MIGRATION_2: &str = r#"
CREATE TABLE history_frames (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    commit_sha TEXT NOT NULL,
    committed_at TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    node_count INTEGER NOT NULL DEFAULT 0,
    edge_count INTEGER NOT NULL DEFAULT 0,
    cycle_count INTEGER NOT NULL DEFAULT 0,
    cycle_members INTEGER NOT NULL DEFAULT 0,
    health INTEGER NOT NULL DEFAULT 0,
    nodes_json TEXT NOT NULL DEFAULT '[]',
    edges_json TEXT NOT NULL DEFAULT '[]',
    truncated INTEGER NOT NULL DEFAULT 0,
    UNIQUE(repository_id, ordinal)
);

CREATE INDEX idx_history_repository ON history_frames(repository_id, ordinal);

CREATE TABLE history_meta (
    repository_id INTEGER PRIMARY KEY REFERENCES repositories(id) ON DELETE CASCADE,
    built_at TEXT NOT NULL,
    commits INTEGER NOT NULL DEFAULT 0,
    frames INTEGER NOT NULL DEFAULT 0,
    skipped_json TEXT NOT NULL DEFAULT '[]'
);
"#;

const MIGRATION_3: &str = r#"
-- Groups of repositories managed together.
CREATE TABLE workspaces (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE workspace_repositories (
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    PRIMARY KEY (workspace_id, repository_id)
);

-- Per repository index and quality configuration, stored as typed JSON by the
-- application layer so the storage layer stays independent of its shape.
CREATE TABLE repository_settings (
    repository_id INTEGER PRIMARY KEY REFERENCES repositories(id) ON DELETE CASCADE,
    settings_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL
);

-- Parsed files keyed by content hash: an unchanged file is never parsed twice.
CREATE TABLE parse_cache (
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    parsed_json TEXT NOT NULL,
    PRIMARY KEY (repository_id, path)
);

-- A stored quality baseline used by `codecursor check` for drift detection.
CREATE TABLE check_baselines (
    repository_id INTEGER PRIMARY KEY REFERENCES repositories(id) ON DELETE CASCADE,
    baseline_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

-- Paths watched for metric thresholds, plus the last value seen so an alert
-- fires on a crossing instead of on every query.
CREATE TABLE watchlist (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    metric TEXT NOT NULL,
    threshold INTEGER NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE watchlist_state (
    watchlist_id INTEGER PRIMARY KEY REFERENCES watchlist(id) ON DELETE CASCADE,
    last_value INTEGER NOT NULL,
    last_alert_at TEXT
);

-- The health score and reused file count of a run, so score crossings can be
-- detected between two runs without recomputing the index.
ALTER TABLE index_runs ADD COLUMN health_score INTEGER;
ALTER TABLE index_runs ADD COLUMN reused_files INTEGER NOT NULL DEFAULT 0;
"#;

// Typed relationships between existing entities (files, symbols, external
// packages) with the evidence that established each one. Entities are
// referenced by kind and identity, never copied, so the file and symbol tables
// stay the single source of truth.
const MIGRATION_4: &str = r#"
CREATE TABLE semantic_relationships (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    run_id INTEGER,
    source_kind TEXT NOT NULL,
    source_ref TEXT NOT NULL,
    target_kind TEXT NOT NULL,
    target_ref TEXT NOT NULL,
    relation TEXT NOT NULL,
    detection TEXT NOT NULL,
    source_path TEXT,
    start_line INTEGER,
    end_line INTEGER,
    analyzer TEXT NOT NULL,
    analyzer_version TEXT NOT NULL,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    resolution TEXT NOT NULL,
    confidence TEXT NOT NULL,
    UNIQUE(repository_id, source_kind, source_ref, target_kind, target_ref,
           relation, source_path, start_line)
);

CREATE INDEX semantic_relationships_source
    ON semantic_relationships(repository_id, source_kind, source_ref);
CREATE INDEX semantic_relationships_target
    ON semantic_relationships(repository_id, target_kind, target_ref);
CREATE INDEX semantic_relationships_relation
    ON semantic_relationships(repository_id, relation);
"#;

// A saved investigation is a result snapshot plus stable pointers to the
// repository evidence it came from. The graph itself is never copied here.
const MIGRATION_5: &str = r#"
CREATE TABLE saved_investigations (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    revision TEXT,
    run_id INTEGER,
    payload_version INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX saved_investigations_repository
    ON saved_investigations(repository_id, updated_at);

CREATE TABLE investigation_evidence (
    id INTEGER PRIMARY KEY,
    investigation_id INTEGER NOT NULL REFERENCES saved_investigations(id) ON DELETE CASCADE,
    evidence_type TEXT NOT NULL,
    path TEXT,
    start_line INTEGER,
    end_line INTEGER,
    symbol TEXT,
    commit_sha TEXT,
    relationship TEXT,
    classification TEXT NOT NULL,
    label TEXT NOT NULL
);

CREATE INDEX investigation_evidence_investigation
    ON investigation_evidence(investigation_id);
"#;

// Imported coverage reports are kept per repository and revision. A path is
// the stable file identity (file rows are replaced by every index snapshot);
// the report's own path is kept next to it so remapping stays explainable.
const MIGRATION_6: &str = r#"
CREATE TABLE coverage_imports (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    format TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    revision TEXT,
    imported_at TEXT NOT NULL,
    source_path TEXT NOT NULL,
    file_count INTEGER NOT NULL,
    lines_total INTEGER NOT NULL,
    lines_hit INTEGER NOT NULL,
    diagnostics_json TEXT NOT NULL DEFAULT '[]'
);

CREATE INDEX coverage_imports_repository
    ON coverage_imports(repository_id, imported_at);

CREATE TABLE coverage_file_records (
    id INTEGER PRIMARY KEY,
    import_id INTEGER NOT NULL REFERENCES coverage_imports(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    report_path TEXT NOT NULL,
    remap_status TEXT NOT NULL,
    lines_total INTEGER NOT NULL,
    lines_hit INTEGER NOT NULL
);

CREATE INDEX coverage_file_records_import
    ON coverage_file_records(import_id);

CREATE TABLE coverage_line_records (
    id INTEGER PRIMARY KEY,
    import_id INTEGER NOT NULL REFERENCES coverage_imports(id) ON DELETE CASCADE,
    file_path TEXT NOT NULL,
    line INTEGER NOT NULL,
    hits INTEGER NOT NULL
);

CREATE INDEX coverage_line_records_import
    ON coverage_line_records(import_id, file_path);
"#;

// One row per explicit policy evaluation. The violations are stored as JSON so
// the next evaluation can report what is new and what was resolved.
const MIGRATION_7: &str = r#"
CREATE TABLE architecture_evaluations (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    evaluated_at TEXT NOT NULL,
    compliance REAL NOT NULL,
    violations INTEGER NOT NULL,
    errors INTEGER NOT NULL,
    warnings INTEGER NOT NULL,
    infos INTEGER NOT NULL,
    violations_json TEXT NOT NULL DEFAULT '[]'
);

CREATE INDEX architecture_evaluations_repository
    ON architecture_evaluations(repository_id, id);
"#;

// The names an import binds ("login" from `import { login } from "./auth"`).
// They let Test Intelligence map a test to the exact source symbols it names,
// without parsing anything twice.
const MIGRATION_8: &str = r#"
ALTER TABLE imports ADD COLUMN names_json TEXT NOT NULL DEFAULT '[]';
"#;
