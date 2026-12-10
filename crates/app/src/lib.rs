//! Application service layer.
//!
//! The CLI, the desktop shell and the tests all call into this crate, so every
//! screen in CodeCursor is backed by a single, testable implementation of the
//! repository intelligence queries.

pub mod alerts;
pub mod archaeology;
pub mod architecture;
pub mod assistant;
pub mod change;
pub mod check;
pub mod conversations;
pub mod coverage;
pub mod diff;
pub mod drift;
pub mod export;
pub mod flow;
pub mod history;
pub mod incident;
pub mod intelligence;
pub mod investigation_context;
pub mod investigations;
pub mod ownership;
pub mod runtime;
pub mod secrets;
pub mod settings;
pub mod test_intelligence;
pub mod trace;
pub mod views;

use std::path::Path;

use codecursor_core::ResolutionStatus;
use codecursor_graph::DependencyGraph;
use codecursor_indexer::{index_repository as run_index, IndexOptions, IndexProgress, IndexReport};
use codecursor_quality::{
    grade, health_score, weighted_findings, weighted_per_kloc, HealthScale, RULES,
};
use codecursor_resolver::ResolvedImport;
use codecursor_scanner::CancellationToken;
use codecursor_search::{search as run_search, suggest as run_suggest};
use codecursor_storage::types::{FileFilter, SymbolRecord};
use codecursor_storage::Database;

pub use codecursor_ai::AiConfig;
pub use codecursor_graph::ImpactReport;
pub use codecursor_indexer::Stage;
pub use codecursor_runtime::{
    BehaviourComparison, BehaviourSummary, DatasetCompatibility, OperationDelta,
    OperationRegression, OperationStats, PerformanceFilter, PerformanceView, RuntimeDataset,
    RuntimeGraph, RuntimeGraphEdge, RuntimeGraphFilter, RuntimeGraphNode, RuntimeGraphSummary,
    RuntimeMapping, RuntimeSpan, RuntimeTrace, ServiceStats, TimelinePoint, TraceComparison,
    TraceFilter,
};
pub use codecursor_search::{ParsedQuery, SearchOutcome};
pub use codecursor_storage::types::{
    ArchitectureEvaluation, CommitRecord, ConversationRecord, CoverageFileRecord, CoverageImport,
    FileRecord, FindingRecord, HistoryFrame, IndexRun, InvestigationEvidence, LanguageStat,
    MessageRecord, NewArchitectureEvaluation, NewEvidence, NewInvestigation, NewMessage,
    RelationshipRecord, RepositoryCounts, RepositoryRecord, SavedInvestigation,
};
pub use views::*;

/// Errors raised by the service layer.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Storage(#[from] codecursor_storage::StorageError),

    #[error(transparent)]
    Index(#[from] codecursor_indexer::IndexError),

    #[error(transparent)]
    Search(#[from] codecursor_search::SearchError),

    #[error(transparent)]
    Core(#[from] codecursor_core::Error),

    #[error(transparent)]
    Ai(#[from] codecursor_ai::AiError),

    #[error("cannot create the data directory: {0}")]
    Io(#[from] std::io::Error),

    #[error("repository not found: {0}")]
    RepositoryNotFound(String),

    #[error("file not found in the index: {0}")]
    FileNotFound(String),

    #[error("invalid input: {0}")]
    Invalid(String),
}

pub type Result<T, E = AppError> = std::result::Result<T, E>;

/// Entry point for every repository operation.
pub struct AppService {
    database: Database,
    /// Runtime telemetry lives in its own database, next to the index.
    runtime: codecursor_storage::runtime::RuntimeStore,
}

impl AppService {
    /// Open (or create) the index database at the given path.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let runtime_path = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("runtime")
            .join("runtime.db");
        if let Some(parent) = runtime_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(Self {
            database: Database::open(path)?,
            runtime: codecursor_storage::runtime::RuntimeStore::open(runtime_path)?,
        })
    }

    /// In-memory databases, used by the tests.
    pub fn in_memory() -> Result<Self> {
        Ok(Self {
            database: Database::open_in_memory()?,
            runtime: codecursor_storage::runtime::RuntimeStore::open_in_memory()?,
        })
    }

    pub fn database(&self) -> &Database {
        &self.database
    }

    /// The runtime telemetry store (a separate database).
    pub fn runtime(&self) -> &codecursor_storage::runtime::RuntimeStore {
        &self.runtime
    }

    /// Register a folder as a repository without indexing it yet.
    pub fn add_repository(&self, root: impl AsRef<Path>) -> Result<RepositoryRecord> {
        let canonical = codecursor_scanner::validate_repository(root.as_ref())?;
        let key = codecursor_indexer::repository_key(&canonical);
        let name = canonical
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| key.clone());
        Ok(self.database.upsert_repository(&key, &name)?)
    }

    pub fn repositories(&self) -> Result<Vec<RepositorySummary>> {
        let records = self.database.list_repositories()?;
        let mut summaries = Vec::with_capacity(records.len());
        for record in records {
            summaries.push(self.summary_for(record)?);
        }
        Ok(summaries)
    }

    pub fn repository_summary(&self, repository_id: i64) -> Result<RepositorySummary> {
        let record = self.require_repository(repository_id)?;
        self.summary_for(record)
    }

    fn summary_for(&self, record: RepositoryRecord) -> Result<RepositorySummary> {
        let counts = self.database.counts(record.id)?;
        let languages = self.database.language_stats(record.id)?;
        let parse_status = self
            .database
            .parse_status_breakdown(record.id)?
            .into_iter()
            .map(|(status, files)| ParseStatusCount { status, files })
            .collect();
        let cycles = if counts.edges == 0 {
            0
        } else {
            self.load_graph(record.id)?.stats().cycles as u32
        };
        Ok(RepositorySummary {
            repository: record,
            counts,
            languages,
            parse_status,
            cycles,
        })
    }

    pub fn repository_by_path(&self, root: impl AsRef<Path>) -> Result<Option<RepositoryRecord>> {
        let canonical = codecursor_scanner::validate_repository(root.as_ref())?;
        let key = codecursor_indexer::repository_key(&canonical);
        Ok(self.database.repository_by_root(&key)?)
    }

    /// Resolve a repository selector: an existing folder path or a stored id/name.
    pub fn resolve_repository(&self, selector: &str) -> Result<RepositoryRecord> {
        let candidate = Path::new(selector);
        if candidate.is_dir() {
            if let Some(record) = self.repository_by_path(candidate)? {
                return Ok(record);
            }
            return self.add_repository(candidate);
        }
        if let Ok(id) = selector.parse::<i64>() {
            if let Some(record) = self.database.repository(id)? {
                return Ok(record);
            }
        }
        let matches: Vec<RepositoryRecord> = self
            .database
            .list_repositories()?
            .into_iter()
            .filter(|record| record.name.eq_ignore_ascii_case(selector))
            .collect();
        match matches.len() {
            0 => Err(AppError::RepositoryNotFound(selector.to_string())),
            1 => Ok(matches.into_iter().next().expect("single match")),
            _ => Err(AppError::Invalid(format!(
                "several repositories are named {}; pass the full path or id",
                selector
            ))),
        }
    }

    fn require_repository(&self, repository_id: i64) -> Result<RepositoryRecord> {
        match self.database.repository(repository_id)? {
            Some(record) => Ok(record),
            None => Err(AppError::RepositoryNotFound(repository_id.to_string())),
        }
    }

    pub fn remove_repository(&self, repository_id: i64) -> Result<()> {
        // Runtime evidence lives in its own database, so it is removed first.
        for dataset in self.runtime().datasets(repository_id, 500)? {
            self.runtime().delete_dataset(dataset.id)?;
        }
        self.database.remove_repository(repository_id)?;
        Ok(())
    }

    /// Index a repository folder, persisting a fresh snapshot.
    pub fn index(
        &self,
        root: impl AsRef<Path>,
        options: &IndexOptions,
        cancel: &CancellationToken,
        progress: impl FnMut(IndexProgress),
    ) -> Result<IndexReport> {
        Ok(run_index(
            root.as_ref(),
            &self.database,
            options,
            cancel,
            progress,
        )?)
    }

    /// Rebuild the dependency graph from the stored snapshot.
    pub fn load_graph(&self, repository_id: i64) -> Result<DependencyGraph> {
        let files: Vec<String> = self
            .database
            .all_files(repository_id)?
            .into_iter()
            .map(|file| file.path)
            .collect();
        let imports = self.database.all_imports(repository_id)?;
        let resolved: Vec<ResolvedImport> = imports
            .into_iter()
            .map(|import| ResolvedImport {
                importer: import.path,
                specifier: import.specifier,
                line: import.line,
                import_kind: import.kind,
                status: ResolutionStatus::from_str(&import.status),
                target: import.target,
                package: import.package,
                names: Vec::new(),
                detail: import.detail,
            })
            .collect();
        Ok(DependencyGraph::build(&files, &resolved))
    }

    pub fn overview(&self, repository_id: i64) -> Result<Overview> {
        let repository = self.repository_summary(repository_id)?;
        let graph = self.load_graph(repository_id)?;
        let summary = self.database.finding_summary(repository_id)?;
        let mut quality = codecursor_quality::QualitySummary::default();
        for (rule_id, severity, count) in summary {
            quality.total += count;
            match severity.as_str() {
                "error" => quality.errors += count,
                "warning" => quality.warnings += count,
                _ => quality.infos += count,
            }
            *quality.by_rule.entry(rule_id).or_insert(0) += count;
        }
        let health = health_score_view(&quality, &repository.counts);
        let commits = self.database.commit_count(repository_id)?;
        let git = GitHead {
            is_repository: commits > 0 || repository.repository.last_index_status.is_some(),
            head: None,
            branch: None,
            commits,
        };
        Ok(Overview {
            repository,
            graph: graph.stats(),
            quality,
            health,
            git,
            recent_runs: self.database.recent_runs(repository_id, 5)?,
        })
    }

    pub fn architecture(&self, repository_id: i64, max_nodes: usize) -> Result<ArchitectureView> {
        let graph = self.load_graph(repository_id)?;
        let stats = graph.stats();
        let snapshot = graph.to_snapshot(max_nodes.clamp(1, 5000));
        let cycles = graph.cycles();
        let member: std::collections::BTreeSet<String> = cycles
            .iter()
            .flat_map(|cycle| cycle.files.iter().cloned())
            .collect();
        let mut nodes = Vec::with_capacity(snapshot.nodes.len());
        for node in &snapshot.nodes {
            let record = self.database.file_by_path(repository_id, &node.id)?;
            nodes.push(GraphNodeInfo {
                node: node.clone(),
                cycle_member: member.contains(&node.id),
                line_count: record.as_ref().map(|file| file.line_count).unwrap_or(0),
                symbol_count: record.as_ref().map(|file| file.symbol_count).unwrap_or(0),
                parse_status: record
                    .as_ref()
                    .map(|file| file.parse_status.clone())
                    .unwrap_or_else(|| "unknown".to_string()),
            });
        }
        Ok(ArchitectureView {
            stats,
            snapshot,
            nodes,
            cycles,
        })
    }

    pub fn file_detail(&self, repository_id: i64, path: &str, depth: usize) -> Result<FileDetail> {
        let file = self
            .database
            .file_by_path(repository_id, path)?
            .ok_or_else(|| AppError::FileNotFound(path.to_string()))?;
        let symbols: Vec<SymbolRecord> = self.database.symbols_for_file(file.id)?;
        let imports = self.database.imports_for_file(file.id)?;
        let graph = self.load_graph(repository_id)?;
        let dependents: Vec<String> = graph
            .dependents(path)
            .into_iter()
            .map(|edge| edge.from.clone())
            .collect();
        let dependencies: Vec<String> = graph
            .dependencies(path)
            .into_iter()
            .map(|edge| edge.to.clone())
            .collect();
        let impact = graph.impact(path, depth.clamp(1, 12));
        Ok(FileDetail {
            file,
            symbols,
            imports,
            dependents,
            dependencies,
            impact,
        })
    }

    /// Read the source of an indexed file so the UI can display it.
    ///
    /// The path must resolve inside the repository root; the amount of text is
    /// capped so a single request cannot flood the frontend.
    pub fn file_source(
        &self,
        repository_id: i64,
        path: &str,
        max_lines: usize,
    ) -> Result<FileSource> {
        let record = self.require_repository(repository_id)?;
        let root = Path::new(&record.root)
            .canonicalize()
            .map_err(|_| AppError::RepositoryNotFound(record.root.clone()))?;
        let candidate = root.join(path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let resolved = candidate
            .canonicalize()
            .map_err(|_| AppError::FileNotFound(path.to_string()))?;
        if !resolved.starts_with(&root) {
            return Err(AppError::Invalid(format!(
                "{} is outside the repository",
                path
            )));
        }
        let metadata = std::fs::metadata(&resolved)?;
        let bytes = metadata.len();
        if bytes > 4 * 1024 * 1024 {
            return Err(AppError::Invalid(format!(
                "{} is too large to display",
                path
            )));
        }
        let text = std::fs::read_to_string(&resolved)
            .map_err(|error| AppError::Invalid(error.to_string()))?;
        let total_lines = text.lines().count() as u32;
        let limit = max_lines.clamp(1, 20000);
        let lines: Vec<String> = text
            .lines()
            .take(limit)
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect();
        Ok(FileSource {
            path: path.to_string(),
            language: codecursor_core::Language::from_path(path)
                .as_str()
                .to_string(),
            truncated: (lines.len() as u32) < total_lines,
            lines,
            total_lines,
            bytes,
        })
    }

    pub fn impact(&self, repository_id: i64, path: &str, depth: usize) -> Result<ImpactReport> {
        let graph = self.load_graph(repository_id)?;
        if graph.node_index(path).is_none() {
            return Err(AppError::FileNotFound(path.to_string()));
        }
        Ok(graph.impact(path, depth.clamp(1, 12)))
    }

    /// What deleting one file would break, computed without touching the index.
    pub fn simulate_removal(&self, repository_id: i64, path: &str) -> Result<RemovalSimulation> {
        let graph = self.load_graph(repository_id)?;
        if graph.node_index(path).is_none() {
            return Err(AppError::FileNotFound(path.to_string()));
        }
        let incoming = graph.dependents(path);
        let mut direct: Vec<String> = incoming.iter().map(|edge| edge.from.clone()).collect();
        direct.sort();
        direct.dedup();
        let impact = graph.impact(path, 12);
        let orphaned: Vec<String> = direct
            .iter()
            .filter(|dependent| {
                graph
                    .dependencies(dependent)
                    .iter()
                    .all(|edge| edge.to == path)
            })
            .cloned()
            .collect();
        let cycles_affected = graph
            .cycles()
            .iter()
            .filter(|cycle| cycle.files.iter().any(|file| file == path))
            .count() as u32;
        let outgoing = graph.dependencies(path).len() as u32;
        let broken = incoming.len() as u32;
        Ok(RemovalSimulation {
            path: path.to_string(),
            direct_dependents: direct,
            transitive_dependents: impact.transitive_dependents,
            broken_edges: broken,
            orphaned,
            cycles_affected,
            remaining_nodes: graph.node_count().saturating_sub(1) as u32,
            remaining_edges: {
                let self_edges: u32 = graph
                    .dependencies(path)
                    .iter()
                    .filter(|edge| edge.to == path)
                    .count() as u32;
                (graph.edge_count() as u32)
                    .saturating_sub(broken.saturating_add(outgoing).saturating_sub(self_edges))
            },
        })
    }

    /// What deleting several files at once would break.
    pub fn simulate_removal_many(
        &self,
        repository_id: i64,
        paths: &[String],
    ) -> Result<BulkRemovalSimulation> {
        if paths.is_empty() {
            return Err(AppError::Invalid(
                "give at least one file path to remove".to_string(),
            ));
        }
        let graph = self.load_graph(repository_id)?;
        let mut removed: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for path in paths {
            if graph.node_index(path).is_none() {
                return Err(AppError::FileNotFound(path.clone()));
            }
            removed.insert(path.clone());
        }

        let mut broken: Vec<BrokenEdge> = Vec::new();
        for path in &removed {
            for edge in graph.dependents(path) {
                if !removed.contains(&edge.from) {
                    broken.push(BrokenEdge {
                        from: edge.from.clone(),
                        to: edge.to.clone(),
                        kind: edge.kind.clone(),
                        line: edge.line,
                    });
                }
            }
        }
        broken.sort_by(|left, right| {
            left.from
                .cmp(&right.from)
                .then(left.line.cmp(&right.line))
                .then(left.to.cmp(&right.to))
        });
        broken.dedup();

        let direct: std::collections::BTreeSet<String> =
            broken.iter().map(|edge| edge.from.clone()).collect();
        let orphaned: Vec<String> = direct
            .iter()
            .filter(|dependent| {
                let dependencies = graph.dependencies(dependent);
                !dependencies.is_empty()
                    && dependencies.iter().all(|edge| removed.contains(&edge.to))
            })
            .cloned()
            .collect();

        let mut transitive: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for path in &removed {
            transitive.extend(graph.impact(path, 12).transitive_dependents);
        }
        for path in &removed {
            transitive.remove(path);
        }

        let cycles_affected = graph
            .cycles()
            .iter()
            .filter(|cycle| cycle.files.iter().any(|file| removed.contains(file)))
            .count() as u32;
        let incident = graph
            .edges()
            .iter()
            .filter(|edge| removed.contains(&edge.from) || removed.contains(&edge.to))
            .count() as u32;
        let removed_count = removed.len() as u32;

        Ok(BulkRemovalSimulation {
            removed: removed.into_iter().collect(),
            broken_edges: broken,
            orphaned,
            transitive_dependents: transitive.into_iter().collect(),
            cycles_affected,
            remaining_nodes: (graph.node_count() as u32).saturating_sub(removed_count),
            remaining_edges: (graph.edge_count() as u32).saturating_sub(incident),
        })
    }

    /// What renaming one file would require from its importers.
    pub fn simulate_rename(
        &self,
        repository_id: i64,
        old_path: &str,
        new_path: &str,
    ) -> Result<RenameSimulation> {
        if old_path == new_path {
            return Err(AppError::Invalid(
                "the new path is the same as the old one".to_string(),
            ));
        }
        let new_path = new_path.replace('\\', "/");
        if new_path.trim().is_empty()
            || new_path.starts_with('/')
            || new_path.contains(':')
            || new_path.split('/').any(|segment| segment == "..")
        {
            return Err(AppError::Invalid(format!(
                "{} is not a repository-relative path",
                new_path
            )));
        }
        let new_path = new_path.as_str();
        let graph = self.load_graph(repository_id)?;
        if graph.node_index(old_path).is_none() {
            return Err(AppError::FileNotFound(old_path.to_string()));
        }
        if graph.node_index(new_path).is_some() {
            return Err(AppError::Invalid(format!(
                "{} is already indexed; choose a path that does not exist",
                new_path
            )));
        }

        let mut references: Vec<RenameReference> = Vec::new();
        for import in self
            .database
            .all_imports(repository_id)?
            .iter()
            .filter(|import| import.target.as_deref() == Some(old_path))
        {
            let (proposed_specifier, reason) =
                propose_specifier(&import.path, &import.specifier, new_path);
            references.push(RenameReference {
                importer: import.path.clone(),
                line: import.line,
                specifier: import.specifier.clone(),
                proposed_specifier,
                reason,
            });
        }
        references.sort_by(|left, right| {
            left.importer
                .cmp(&right.importer)
                .then(left.line.cmp(&right.line))
        });

        let dependents: Vec<String> = graph
            .dependents(old_path)
            .iter()
            .map(|edge| edge.from.clone())
            .collect::<std::collections::BTreeSet<String>>()
            .into_iter()
            .collect();
        let cycles_affected = graph
            .cycles()
            .iter()
            .filter(|cycle| cycle.files.iter().any(|file| file == old_path))
            .count() as u32;

        Ok(RenameSimulation {
            old_path: old_path.to_string(),
            new_path: new_path.to_string(),
            broken_if_unchanged: references.len() as u32,
            references,
            dependents,
            cycles_affected,
        })
    }

    pub fn search(&self, repository_id: i64, query: &str, limit: usize) -> Result<SearchOutcome> {
        Ok(run_search(&self.database, repository_id, query, limit)?)
    }

    pub fn suggest(&self, repository_id: i64, prefix: &str, limit: usize) -> Result<Vec<String>> {
        Ok(run_suggest(&self.database, repository_id, prefix, limit)?)
    }

    pub fn files(&self, repository_id: i64, filter: &FileFilter) -> Result<Vec<FileRecord>> {
        Ok(self.database.list_files(repository_id, filter)?)
    }

    pub fn quality(&self, repository_id: i64) -> Result<QualityView> {
        let counts = self.counts(repository_id)?;
        let findings: Vec<FindingRecord> = self.database.findings(repository_id, None)?;
        let rows = self.database.finding_summary(repository_id)?;
        let mut summary = codecursor_quality::QualitySummary::default();
        for (rule_id, severity, count) in rows {
            summary.total += count;
            match severity.as_str() {
                "error" => summary.errors += count,
                "warning" => summary.warnings += count,
                _ => summary.infos += count,
            }
            *summary.by_rule.entry(rule_id).or_insert(0) += count;
        }
        Ok(QualityView {
            health: health_score_view(&summary, &counts),
            summary,
            findings,
            rules: RULES.to_vec(),
        })
    }

    /// Typed relationships with their evidence, bounded by `limit`.
    ///
    /// `source_kind`/`source_ref` narrow to one entity (for example `file` and
    /// a path); `relation` narrows to `imports`, `contains` or `consumes`.
    pub fn relationships(
        &self,
        repository_id: i64,
        source_kind: Option<&str>,
        source_ref: Option<&str>,
        relation: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RelationshipRecord>> {
        Ok(self.database().relationships(
            repository_id,
            source_kind,
            source_ref,
            relation,
            limit,
        )?)
    }

    pub fn git(&self, repository_id: i64, limit: usize) -> Result<GitView> {
        let total_commits = self.database.commit_count(repository_id)?;
        let commits = self.database.commits(repository_id, limit.clamp(1, 500))?;
        let hot_files = self.database.hot_files(repository_id, 15)?;
        let co_changes = self.database.co_changes(repository_id, 15)?;
        let authors = self
            .database
            .author_stats(repository_id)?
            .into_iter()
            .map(|(author, commits)| AuthorCount { author, commits })
            .collect();
        let head = commits.first().map(|commit| commit.sha.clone());
        Ok(GitView {
            repository: GitHead {
                is_repository: total_commits > 0,
                head,
                branch: None,
                commits: total_commits,
            },
            commits,
            hot_files,
            co_changes,
            authors,
            total_commits,
        })
    }

    pub fn latest_run(&self, repository_id: i64) -> Result<Option<IndexRun>> {
        Ok(self.database.latest_run(repository_id)?)
    }

    pub fn language_stats(&self, repository_id: i64) -> Result<Vec<LanguageStat>> {
        Ok(self.database.language_stats(repository_id)?)
    }

    /// Run one read-only SQL statement against the index database.
    pub fn run_readonly_sql(&self, query: &str, limit: usize) -> Result<SqlQueryResult> {
        let rows = self.database.query_readonly(query, limit.clamp(1, 2000))?;
        Ok(SqlQueryResult {
            columns: rows.columns,
            rows: rows.rows,
            truncated: rows.truncated,
        })
    }

    pub fn counts(&self, repository_id: i64) -> Result<RepositoryCounts> {
        Ok(self.database.counts(repository_id)?)
    }

    /// Read the stored assistant configuration (disabled by default). A
    /// protected API key is decrypted in memory only.
    pub fn ai_config(&self) -> Result<AiConfig> {
        let mut config = match self.database.setting("ai.config")? {
            Some(value) => serde_json::from_str::<AiConfig>(&value).unwrap_or_default(),
            None => AiConfig::default(),
        };
        if let Some(key) = &config.api_key {
            if secrets::is_protected(key) {
                config.api_key = secrets::reveal_secret(key);
            }
        }
        Ok(config)
    }

    /// Store the assistant configuration. The API key is encrypted at rest on
    /// Windows and is never written in plaintext there.
    pub fn save_ai_config(&self, config: &AiConfig) -> Result<()> {
        config.validate()?;
        let mut stored = config.clone();
        if let Some(key) = &config.api_key {
            let trimmed = key.trim();
            if !trimmed.is_empty() && !secrets::is_protected(trimmed) {
                match secrets::protect_secret(trimmed) {
                    Some(protected) => stored.api_key = Some(protected),
                    None => {
                        #[cfg(windows)]
                        return Err(AppError::Invalid(
                            "the API key could not be protected with Windows DPAPI".to_string(),
                        ));
                        #[cfg(not(windows))]
                        {
                            stored.api_key = Some(trimmed.to_string());
                        }
                    }
                }
            }
        }
        let encoded =
            serde_json::to_string(&stored).map_err(|error| AppError::Invalid(error.to_string()))?;
        self.database.set_setting("ai.config", &encoded)?;
        Ok(())
    }
}

/// Pairs a score with the evidence a reader needs to judge it.
fn health_score_view(
    summary: &codecursor_quality::QualitySummary,
    counts: &RepositoryCounts,
) -> HealthScore {
    let scale = HealthScale::new(counts.files, counts.total_lines);
    let score = health_score(summary, scale);
    HealthScore {
        score,
        grade: grade(score).to_string(),
        weighted: weighted_findings(summary),
        per_kloc: weighted_per_kloc(summary, scale),
        files: counts.files,
        lines: counts.total_lines,
    }
}

/// Rewrite a relative JavaScript/TypeScript specifier after a rename.
///
/// Returns the proposed specifier, or the reason it cannot be computed
/// exactly. Python and Rust module paths use their own syntax and are always
/// reported for manual editing instead of being approximated.
fn propose_specifier(
    importer: &str,
    specifier: &str,
    new_path: &str,
) -> (Option<String>, Option<String>) {
    if importer.ends_with(".py") || importer.ends_with(".rs") {
        return (
            None,
            Some("module path uses its own syntax: update the import manually".to_string()),
        );
    }
    if !specifier.starts_with('.') {
        return (
            None,
            Some(
                "non-relative specifier: update the package or alias mapping manually".to_string(),
            ),
        );
    }
    let from: Vec<&str> = importer
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if from.len() < 2 {
        return (None, Some("importer has no directory".to_string()));
    }
    let from_dir = &from[..from.len() - 1];
    let to: Vec<&str> = new_path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let mut common = 0usize;
    while common < from_dir.len() && common < to.len() && from_dir[common] == to[common] {
        common += 1;
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..from_dir.len() {
        parts.push("..".to_string());
    }
    let mut tail: Vec<String> = to[common..].iter().map(|part| part.to_string()).collect();
    if tail.is_empty() {
        return (
            None,
            Some("target is the importer's own directory".to_string()),
        );
    }
    let last = tail.last().cloned().unwrap_or_default();
    let (stem, extension) = match last.rsplit_once('.') {
        Some((stem, extension)) => (stem.to_string(), Some(extension.to_string())),
        None => (last.clone(), None),
    };
    let specifier_has_extension = specifier
        .rsplit('/')
        .next()
        .map(|name| name.contains('.'))
        .unwrap_or(false);
    if !specifier_has_extension {
        if stem == "index" {
            // A directory import keeps pointing at the directory.
            tail.pop();
        } else if extension.is_some() {
            let len = tail.len();
            tail[len - 1] = stem;
        }
    }
    parts.extend(tail);
    let mut joined = parts.join("/");
    if !joined.starts_with('.') {
        joined = format!("./{joined}");
    }
    (Some(joined), None)
}
