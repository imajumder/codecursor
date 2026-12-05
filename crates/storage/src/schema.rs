//! Database schema and migrations.
//!
//! Version 1 introduces the repository index, the intelligence graph, git
//! intelligence, quality findings, AI conversations and the FTS5 search index.

/// Current schema version written to PRAGMA user_version.
pub const SCHEMA_VERSION: i64 = 1;

/// Ordered migrations. Each entry is applied once and recorded in user_version.
pub const MIGRATIONS: &[(i64, &str)] = &[(1, MIGRATION_1)];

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
