//! View models returned by the service layer.
//!
//! These are the only shapes the CLI and the Tauri commands serialise, so the
//! frontend always receives data that came straight out of the index.

use codecursor_graph::{Cycle, GraphSnapshot, GraphStats, ImpactReport, SnapshotNode};
use codecursor_quality::{QualitySummary, RuleDefinition};
use codecursor_storage::types::{
    CoChange, CommitRecord, FileRecord, FindingRecord, HistoryFrame, HistorySkip, HotFile,
    ImportRecord, IndexRun, LanguageStat, RepositoryCounts, RepositoryRecord, SymbolRecord,
};
use serde::{Deserialize, Serialize};

/// Aggregate description of one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositorySummary {
    pub repository: RepositoryRecord,
    pub counts: RepositoryCounts,
    pub languages: Vec<LanguageStat>,
    pub parse_status: Vec<ParseStatusCount>,
    pub cycles: u32,
}

/// File count for one parse status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseStatusCount {
    pub status: String,
    pub files: u32,
}

/// Health score with the evidence behind it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthScore {
    pub score: u32,
    pub grade: String,
    pub weighted: u32,
    pub per_kloc: f64,
    pub files: u32,
    pub lines: u64,
}

/// Git pointers stored with the run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHead {
    pub is_repository: bool,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub commits: u32,
}

/// Overview screen payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Overview {
    pub repository: RepositorySummary,
    pub graph: GraphStats,
    pub quality: QualitySummary,
    pub health: HealthScore,
    pub git: GitHead,
    pub recent_runs: Vec<IndexRun>,
}

/// Node metadata for the architecture canvas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNodeInfo {
    pub node: SnapshotNode,
    pub cycle_member: bool,
    pub line_count: u32,
    pub symbol_count: u32,
    pub parse_status: String,
}

/// Architecture view payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchitectureView {
    pub stats: GraphStats,
    pub snapshot: GraphSnapshot,
    pub nodes: Vec<GraphNodeInfo>,
    pub cycles: Vec<Cycle>,
}

/// Everything the file inspector shows for one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDetail {
    pub file: FileRecord,
    pub symbols: Vec<SymbolRecord>,
    pub imports: Vec<ImportRecord>,
    pub dependents: Vec<String>,
    pub dependencies: Vec<String>,
    pub impact: ImpactReport,
}

/// Quality screen payload.
///
/// Rules use static string ids, so this payload is serialise-only.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QualityView {
    pub health: HealthScore,
    pub summary: QualitySummary,
    pub findings: Vec<FindingRecord>,
    pub rules: Vec<RuleDefinition>,
}

/// Commit count per author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorCount {
    pub author: String,
    pub commits: u32,
}

/// Git intelligence payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitView {
    pub repository: GitHead,
    pub commits: Vec<CommitRecord>,
    pub hot_files: Vec<HotFile>,
    pub co_changes: Vec<CoChange>,
    pub authors: Vec<AuthorCount>,
    pub total_commits: u32,
}

/// Source text of one indexed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSource {
    pub path: String,
    pub language: String,
    pub lines: Vec<String>,
    pub total_lines: u32,
    pub truncated: bool,
    pub bytes: u64,
}

/// One navigable evidence reference in an assistant answer. Every citation
/// comes from the context bundle, so it exists in the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantCitation {
    pub path: String,
    /// 0 when the reference is the file itself rather than a line.
    pub line: u32,
    /// `file`, `symbol` or `finding`.
    pub kind: String,
}

/// Assistant answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantAnswer {
    pub text: String,
    pub fallback: bool,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub latency_ms: u64,
    pub context_chars: usize,
    pub sources: Vec<String>,
    pub citations: Vec<AssistantCitation>,
}

/// What the time-lapse can show, and why it cannot show anything yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryAvailability {
    pub available: bool,
    pub reason: Option<String>,
    pub built_at: Option<String>,
    pub commits: u32,
    pub sampled: u32,
    pub oldest: Option<String>,
    pub newest: Option<String>,
}

/// Time-lapse payload: sampled frames plus the commits that were skipped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryView {
    pub repository: RepositoryRecord,
    pub frames: Vec<HistoryFrame>,
    pub availability: HistoryAvailability,
    pub skipped: Vec<HistorySkip>,
}

/// What deleting one file would break right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovalSimulation {
    pub path: String,
    pub direct_dependents: Vec<String>,
    pub transitive_dependents: Vec<String>,
    pub broken_edges: u32,
    pub orphaned: Vec<String>,
    pub cycles_affected: u32,
    pub remaining_nodes: u32,
    pub remaining_edges: u32,
}

/// One author's share of a file's commits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthorShare {
    pub author: String,
    pub commits: u32,
    pub share: f64,
}

/// Ownership of one file, joined with its current fan-in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileOwnership {
    pub path: String,
    pub commits: u32,
    pub authors: Vec<AuthorShare>,
    pub bus_factor: u32,
    pub top_author: Option<String>,
    pub top_share: f64,
    pub dependents: u32,
    pub risk: bool,
}

/// Ownership payload: per file rows plus the repository bus factor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnershipView {
    pub repository: RepositoryRecord,
    pub bus_factor: u32,
    pub contributors: u32,
    pub risky_files: Vec<String>,
    pub files: Vec<FileOwnership>,
}

/// Rows returned by the read-only SQL console.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SqlQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub truncated: bool,
}

/// One import that appeared or disappeared between two commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportDelta {
    pub path: String,
    pub line: u32,
    pub specifier: String,
    pub status: String,
    pub target: Option<String>,
}

/// One dependency edge that appeared or disappeared between two commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeDelta {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub line: u32,
}

/// Import and edge changes between two reconstructed commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitGraphDiff {
    pub imports_added: Vec<ImportDelta>,
    pub imports_removed: Vec<ImportDelta>,
    pub edges_added: Vec<EdgeDelta>,
    pub edges_removed: Vec<EdgeDelta>,
    pub nodes_base: u32,
    pub nodes_head: u32,
    pub edges_base: u32,
    pub edges_head: u32,
}

/// Files (always) and graph relationships (on request) changed by one commit range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitDiff {
    pub base: String,
    pub head: String,
    pub files: Vec<PathChange>,
    pub graph: Option<CommitGraphDiff>,
}

/// One file changed between two revisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathChange {
    pub path: String,
    pub change_type: String,
}

/// One import edge that a deletion would break.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokenEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub line: u32,
}

/// What deleting several files at once would break.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkRemovalSimulation {
    pub removed: Vec<String>,
    pub broken_edges: Vec<BrokenEdge>,
    pub orphaned: Vec<String>,
    pub transitive_dependents: Vec<String>,
    pub cycles_affected: u32,
    pub remaining_nodes: u32,
    pub remaining_edges: u32,
}

/// One import that refers to a file being renamed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameReference {
    pub importer: String,
    pub line: u32,
    pub specifier: String,
    /// The rewritten specifier, when it can be computed exactly.
    pub proposed_specifier: Option<String>,
    /// Why no rewrite was proposed, when it could not be computed.
    pub reason: Option<String>,
}

/// What renaming one file would require.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameSimulation {
    pub old_path: String,
    pub new_path: String,
    pub references: Vec<RenameReference>,
    pub dependents: Vec<String>,
    pub cycles_affected: u32,
    pub broken_if_unchanged: u32,
}
