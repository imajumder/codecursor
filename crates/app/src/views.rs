//! View models returned by the service layer.
//!
//! These are the only shapes the CLI and the Tauri commands serialise, so the
//! frontend always receives data that came straight out of the index.

use codecursor_graph::{Cycle, GraphSnapshot, GraphStats, ImpactReport, SnapshotNode};
use codecursor_quality::{QualitySummary, RuleDefinition};
use codecursor_storage::types::{
    CoChange, CommitRecord, FileRecord, FindingRecord, HotFile, ImportRecord, IndexRun,
    LanguageStat, RepositoryCounts, RepositoryRecord, SymbolRecord,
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
}
