//! Types exchanged between the indexer, the storage layer and the app.

use serde::{Deserialize, Serialize};

/// One indexed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedFile {
    pub path: String,
    pub language: String,
    pub size_bytes: u64,
    pub line_count: u32,
    pub content_hash: String,
    pub parse_status: String,
    pub symbol_count: u32,
    pub imported_count: u32,
    pub dependent_count: u32,
    pub cycle_member: bool,
}

/// One indexed symbol. Parent indices refer to earlier symbols of the same file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedSymbol {
    pub path: String,
    pub name: String,
    pub qualified_name: String,
    pub kind: String,
    pub line_start: u32,
    pub line_end: u32,
    pub exported: bool,
    pub signature: Option<String>,
    pub parent: Option<usize>,
}

/// One import statement with its resolution outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedImport {
    pub path: String,
    pub line: u32,
    pub specifier: String,
    pub kind: String,
    pub status: String,
    pub package: Option<String>,
    pub target: Option<String>,
    pub detail: String,
    /// Names the import binds, as the resolver read them.
    #[serde(default)]
    pub names: Vec<String>,
}

/// One resolved dependency edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub line: u32,
    pub status: String,
}

/// One file touched by a commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedCommitFile {
    pub path: String,
    pub change_type: String,
    pub insertions: u32,
    pub deletions: u32,
}

/// One git commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedCommit {
    pub sha: String,
    pub author: String,
    pub email: String,
    pub committed_at: String,
    pub summary: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub files: Vec<IndexedCommitFile>,
}

/// One quality finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedFinding {
    pub rule_id: String,
    pub severity: String,
    pub path: String,
    pub line: u32,
    pub message: String,
    pub detail: String,
}

/// One row of the full text search index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchRow {
    pub kind: String,
    pub path: String,
    pub name: String,
    pub detail: String,
}

/// Everything produced by one indexing run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexPayload {
    pub files: Vec<IndexedFile>,
    pub symbols: Vec<IndexedSymbol>,
    pub imports: Vec<IndexedImport>,
    pub edges: Vec<IndexedEdge>,
    pub findings: Vec<IndexedFinding>,
    pub search_rows: Vec<SearchRow>,
}

/// Summary counters persisted for one indexing run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexRunCounters {
    pub files_indexed: u32,
    pub symbols_indexed: u32,
    pub imports_indexed: u32,
    pub edges_indexed: u32,
    pub unresolved_imports: u32,
    pub external_imports: u32,
    pub reused_files: u32,
    pub duration_ms: u64,
}

/// A stored indexing run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexRun {
    pub id: i64,
    pub repository_id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: String,
    pub duration_ms: u64,
    pub files_indexed: u32,
    pub symbols_indexed: u32,
    pub imports_indexed: u32,
    pub edges_indexed: u32,
    pub unresolved_imports: u32,
    pub external_imports: u32,
    pub health_score: Option<u32>,
    pub reused_files: u32,
    pub error: Option<String>,
    pub settings_json: String,
}

/// A stored repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryRecord {
    pub id: i64,
    pub root: String,
    pub name: String,
    pub created_at: String,
    pub last_indexed_at: Option<String>,
    pub last_index_status: Option<String>,
}

/// A stored file row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    pub id: i64,
    pub path: String,
    pub language: String,
    pub size_bytes: u64,
    pub line_count: u32,
    pub content_hash: String,
    pub parse_status: String,
    pub symbol_count: u32,
    pub imported_count: u32,
    pub dependent_count: u32,
    pub cycle_member: bool,
}

/// A stored symbol row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolRecord {
    pub id: i64,
    pub file_id: i64,
    pub path: String,
    pub name: String,
    pub qualified_name: String,
    pub kind: String,
    pub line_start: u32,
    pub line_end: u32,
    pub exported: bool,
    pub signature: Option<String>,
}

/// A stored import row with its resolved target path when known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub id: i64,
    pub path: String,
    pub line: u32,
    pub specifier: String,
    pub kind: String,
    pub status: String,
    pub package: Option<String>,
    pub target: Option<String>,
    pub detail: String,
    /// Names the import binds, when the resolver identified them.
    pub imported_names: Vec<String>,
}

/// A stored dependency edge row with file paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeRecord {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub line: u32,
    pub status: String,
}

/// A stored commit row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitRecord {
    pub id: i64,
    pub sha: String,
    pub author: String,
    pub email: String,
    pub committed_at: String,
    pub summary: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
}

/// A stored commit file row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitFileRecord {
    pub path: String,
    pub change_type: String,
    pub insertions: u32,
    pub deletions: u32,
}

/// A stored quality finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingRecord {
    pub rule_id: String,
    pub severity: String,
    pub path: String,
    pub line: u32,
    pub message: String,
    pub detail: String,
}

/// One full text search hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub kind: String,
    pub path: String,
    pub name: String,
    pub detail: String,
    pub score: f64,
}

/// Aggregated counters used by the overview screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryCounts {
    pub files: u32,
    pub symbols: u32,
    pub imports: u32,
    pub edges: u32,
    pub total_lines: u64,
    pub unresolved_imports: u32,
    pub external_imports: u32,
    pub cycle_members: u32,
}

/// A language breakdown row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageStat {
    pub language: String,
    pub files: u32,
    pub lines: u64,
}
/// A file with the most commit activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotFile {
    pub path: String,
    pub commits: u32,
    pub churn: i64,
}

/// Two files that historically change together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoChange {
    pub left: String,
    pub right: String,
    pub commits: u32,
}

/// How a file list should be ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileSort {
    #[default]
    Path,
    Lines,
    Size,
    Dependents,
    Dependencies,
}

/// Filter applied when listing indexed files.
#[derive(Debug, Clone, Default)]
pub struct FileFilter {
    pub language: Option<String>,
    pub directory: Option<String>,
    pub sort: FileSort,
    pub limit: Option<usize>,
}

impl FileFilter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    pub fn with_directory(mut self, directory: impl Into<String>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    pub fn with_sort(mut self, sort: FileSort) -> Self {
        self.sort = sort;
        self
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }
}

/// One sampled moment in a repository's dependency history.
///
/// Frames keep compact path lists rather than a full index snapshot so a
/// forty frame time-lapse costs a few megabytes instead of a re-index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryFrame {
    pub ordinal: u32,
    pub commit_sha: String,
    pub committed_at: String,
    pub summary: String,
    pub node_count: u32,
    pub edge_count: u32,
    pub cycle_count: u32,
    pub cycle_members: u32,
    pub health: u32,
    pub nodes: Vec<String>,
    pub edges: Vec<(String, String)>,
    pub truncated: bool,
}

/// One commit that could not be reconstructed into a frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySkip {
    pub commit_sha: String,
    pub reason: String,
}

/// Provenance of a stored history: when it was built and what was left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryMeta {
    pub built_at: String,
    pub commits: u32,
    pub skipped: Vec<HistorySkip>,
}

/// A named group of repositories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceRecord {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub repository_ids: Vec<i64>,
}

/// One watched path with a metric threshold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchlistEntry {
    pub id: i64,
    pub path: String,
    pub metric: String,
    pub threshold: i64,
    pub created_at: String,
}

/// A typed relationship between two existing entities, with its evidence.
///
/// Entities are referenced by kind and identity (a file path, a symbol's
/// qualified name, a package) so the source rows stay the single source of
/// truth. `confidence` is categorical, never a percentage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipRecord {
    pub id: i64,
    pub run_id: Option<i64>,
    pub source_kind: String,
    pub source_ref: String,
    pub target_kind: String,
    pub target_ref: String,
    pub relation: String,
    pub detection: String,
    pub source_path: Option<String>,
    pub start_line: Option<u32>,
    pub end_line: Option<u32>,
    pub analyzer: String,
    pub analyzer_version: String,
    pub resolution: String,
    pub confidence: String,
    pub first_seen: String,
    pub last_seen: String,
}

/// Rows returned by a read-only query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SqlRows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub truncated: bool,
}

/// A stored assistant conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationRecord {
    pub id: i64,
    pub repository_id: i64,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub messages: u32,
}

/// One stored assistant message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: i64,
    pub conversation_id: i64,
    pub role: String,
    pub content: String,
    pub context_json: String,
    pub created_at: String,
}

/// A message to persist with a conversation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewMessage {
    pub role: String,
    pub content: String,
    pub context_json: String,
}

/// One persisted coverage report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageImport {
    pub id: i64,
    pub repository_id: i64,
    pub format: String,
    pub fingerprint: String,
    pub revision: Option<String>,
    pub imported_at: String,
    pub source_path: String,
    pub file_count: u32,
    pub lines_total: u32,
    pub lines_hit: u32,
    pub diagnostics_json: String,
}

/// File-level record of a coverage import. `path` is the indexed identity,
/// `report_path` what the report wrote, `remap_status` is
/// `mapped`, `unmatched` or `ambiguous`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageFileRecord {
    pub id: i64,
    pub import_id: i64,
    pub path: String,
    pub report_path: String,
    pub remap_status: String,
    pub lines_total: u32,
    pub lines_hit: u32,
}

/// Line-level record of a coverage import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageLineRecord {
    pub id: i64,
    pub import_id: i64,
    pub file_path: String,
    pub line: u32,
    pub hits: u32,
}

/// A file to persist with a coverage import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewCoverageFile {
    pub path: String,
    pub report_path: String,
    pub remap_status: String,
    pub lines_total: u32,
    pub lines_hit: u32,
    pub lines: Vec<(u32, u64)>,
}

/// A coverage import to persist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewCoverageImport {
    pub format: String,
    pub fingerprint: String,
    pub revision: Option<String>,
    pub source_path: String,
    pub file_count: u32,
    pub lines_total: u32,
    pub lines_hit: u32,
    pub diagnostics_json: String,
    pub files: Vec<NewCoverageFile>,
}

/// One stored architecture evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchitectureEvaluation {
    pub id: i64,
    pub repository_id: i64,
    pub evaluated_at: String,
    pub compliance: f64,
    pub violations: u32,
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
    pub violations_json: String,
}

/// An evaluation to store.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewArchitectureEvaluation {
    pub compliance: f64,
    pub violations: u32,
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
    pub violations_json: String,
}

/// Churn of one path over the stored commit history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathCommitStats {
    pub path: String,
    pub commits: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub last_committed_at: Option<String>,
}

/// A saved investigation: a result snapshot for one repository revision plus
/// the evidence it references. The repository graph itself is not copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedInvestigation {
    pub id: i64,
    pub repository_id: i64,
    pub kind: String,
    pub title: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub revision: Option<String>,
    pub run_id: Option<i64>,
    pub payload_version: i64,
    pub payload_json: String,
}

/// One stable pointer to the repository evidence an investigation used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvestigationEvidence {
    pub id: i64,
    pub investigation_id: i64,
    pub evidence_type: String,
    pub path: Option<String>,
    pub start_line: Option<u32>,
    pub end_line: Option<u32>,
    pub symbol: Option<String>,
    pub commit_sha: Option<String>,
    pub relationship: Option<String>,
    pub classification: String,
    pub label: String,
}

/// Evidence to attach to a new investigation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewEvidence {
    pub evidence_type: String,
    pub path: Option<String>,
    pub start_line: Option<u32>,
    pub end_line: Option<u32>,
    pub symbol: Option<String>,
    pub commit_sha: Option<String>,
    pub relationship: Option<String>,
    pub classification: String,
    pub label: String,
}

/// A new investigation to persist.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewInvestigation {
    pub kind: String,
    pub title: String,
    pub description: String,
    pub revision: Option<String>,
    pub run_id: Option<i64>,
    pub payload_version: i64,
    pub payload_json: String,
    pub evidence: Vec<NewEvidence>,
}
