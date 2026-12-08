//! Database schema and migrations.
//!
//! Version 1 introduces the repository index, the intelligence graph, git
//! intelligence, quality findings, AI conversations and the FTS5 search index.
//! Version 2 adds the sampled dependency history that drives the time-lapse.
//! Version 3 adds workspaces, per repository settings, the incremental parse
//! cache, check baselines, the watchlist and the health score of each run.
//! Version 4 adds the typed semantic relationship layer with evidence and
//! provenance on top of the existing import graph.

/// Current schema version written to PRAGMA user_version.
pub const SCHEMA_VERSION: i64 = 4;

/// Ordered migrations. Each entry is applied once and recorded in user_version.
pub const MIGRATIONS: &[(i64, &str)] = &[
    (1, MIGRATION_1),
    (2, MIGRATION_2),
    (3, MIGRATION_3),
    (4, MIGRATION_4),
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
