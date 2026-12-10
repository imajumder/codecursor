//! CodeCursor desktop shell.
//!
//! The Tauri commands below adapt the shared service layer to the WebView. A
//! connection is opened per command because the SQLite handle is not thread
//! safe; opening the same database file is cheap and keeps the state Send.

use std::path::PathBuf;

use codecursor_app::{
    AiConfig, AppService, ArchitectureView, AssistantAnswer, BulkRemovalSimulation, CommitDiff,
    FileDetail, FileRecord, FileSource, GitView, HistoryView, ImpactReport, Overview,
    OwnershipView, QualityView, RemovalSimulation, RenameSimulation, RepositoryRecord,
    RepositorySummary, SearchOutcome, SqlQueryResult,
};
use codecursor_app::alerts::{AlertView, WatchlistInput};
use codecursor_app::architecture::{
    ArchitectureCheckView, ArchitectureEvaluationView, ArchitecturePolicyView, Policy, PolicyText,
    RulesetSummary,
};
use codecursor_app::change::{ChangeHistoryView, ChangeRadarView};
use codecursor_app::conversations::ConversationView;
use codecursor_app::coverage::{CoverageComparison, CoverageImportView};
use codecursor_app::{ConversationRecord, NewMessage};
use codecursor_app::test_intelligence::TestImpactView;
use codecursor_app::CoverageImport;
use codecursor_app::coverage::CoverageReport;
use codecursor_app::archaeology::{ArchaeologyDiffView, ArchaeologyView};
use codecursor_app::drift::DriftView;
use codecursor_app::flow::FlowView;
use codecursor_app::incident::IncidentView;
use codecursor_app::intelligence::IntelligenceOverview;
use codecursor_app::runtime::{
    PagedRuntimeTraces, RetentionApplied, RetentionView, RuntimeConfigView, RuntimeImportPreview,
    RuntimeImportView, RuntimeOverviewView, RuntimeTraceView,
};
use codecursor_runtime::RetentionPolicy;
use codecursor_app::{
    BehaviourComparison, PerformanceFilter, PerformanceView, RuntimeDataset, RuntimeGraph,
    RuntimeGraphFilter, TraceComparison, TraceFilter,
};
use codecursor_app::test_intelligence::TestIntelligenceView;
use codecursor_app::investigations::{InvestigationDetail, InvestigationSummary};
use codecursor_app::NewInvestigation;
use codecursor_app::export::{ExportFormat, ExportKind};
use codecursor_app::settings::RepositorySettings;
use codecursor_indexer::{IndexOptions, IndexReport};
use codecursor_scanner::CancellationToken;
use codecursor_storage::types::{FileFilter, FileSort, WorkspaceRecord};
use serde::Deserialize;
use tauri::{Manager, State};

mod dialog;
mod process;
mod receiver;

use codecursor_runtime::receiver::ReceiverStatus;
use receiver::ReceiverManager;

use process::TestRunView;

struct AppState {
    /// `None` when no writable location was found; `startup_error` explains why.
    database_path: Option<PathBuf>,
    startup_error: Option<String>,
}

type CommandResult<T> = Result<T, String>;

fn service(state: &State<'_, AppState>) -> CommandResult<AppService> {
    match &state.database_path {
        Some(path) => AppService::open(path).map_err(|error| error.to_string()),
        None => Err(state
            .startup_error
            .clone()
            .unwrap_or_else(|| "the index database is unavailable".to_string())),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GitFilterRequest {
    branch: Option<String>,
    author: Option<String>,
    since: Option<String>,
    until: Option<String>,
}

impl GitFilterRequest {
    fn into_filter(self) -> codecursor_indexer::GitFilter {
        codecursor_indexer::GitFilter {
            branch: self.branch,
            author: self.author,
            since: self.since,
            until: self.until,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexRequest {
    #[serde(default = "default_true")]
    include_git: bool,
    #[serde(default = "default_commits")]
    max_commits: usize,
    #[serde(default)]
    git_filter: Option<GitFilterRequest>,
}

fn default_true() -> bool {
    true
}

fn default_commits() -> usize {
    200
}

#[tauri::command(rename_all = "camelCase")]
fn list_repositories(state: State<'_, AppState>) -> CommandResult<Vec<RepositorySummary>> {
    service(&state)?.repositories().map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn add_repository(state: State<'_, AppState>, root: String) -> CommandResult<RepositoryRecord> {
    service(&state)?.add_repository(&root).map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn remove_repository(state: State<'_, AppState>, repository_id: i64) -> CommandResult<()> {
    service(&state)?.remove_repository(repository_id).map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn index_repository(
    state: State<'_, AppState>,
    root: String,
    options: Option<IndexRequest>,
) -> CommandResult<IndexReport> {
    let request = options.unwrap_or(IndexRequest {
        include_git: true,
        max_commits: default_commits(),
        git_filter: None,
    });
    let index_options = IndexOptions {
        include_git: request.include_git,
        git_max_commits: request.max_commits.clamp(1, 5000),
        git_filter: request
            .git_filter
            .map(GitFilterRequest::into_filter)
            .unwrap_or_default(),
        ..IndexOptions::default()
    };
    let service = service(&state)?;
    let record = service
        .add_repository(&root)
        .map_err(|error| error.to_string())?;
    let mut index_options = index_options;
    service
        .apply_repository_settings(record.id, &mut index_options)
        .map_err(|error| error.to_string())?;
    let report = service
        .index(&root, &index_options, &CancellationToken::new(), |_| {})
        .map_err(|error| error.to_string())?;
    Ok(report)
}

#[tauri::command(rename_all = "camelCase")]
fn repository_overview(state: State<'_, AppState>, repository_id: i64) -> CommandResult<Overview> {
    service(&state)?.overview(repository_id).map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_architecture(
    state: State<'_, AppState>,
    repository_id: i64,
    max_nodes: usize,
) -> CommandResult<ArchitectureView> {
    service(&state)?
        .architecture(repository_id, max_nodes)
        .map_err(|error| error.to_string())
}

fn parse_sort(value: &str) -> FileSort {
    match value {
        "lines" => FileSort::Lines,
        "size" => FileSort::Size,
        "dependents" => FileSort::Dependents,
        "dependencies" => FileSort::Dependencies,
        _ => FileSort::Path,
    }
}

#[tauri::command(rename_all = "camelCase")]
fn repository_files(
    state: State<'_, AppState>,
    repository_id: i64,
    language: Option<String>,
    sort: String,
    limit: usize,
) -> CommandResult<Vec<FileRecord>> {
    let filter = FileFilter::new().with_sort(parse_sort(&sort)).with_limit(limit.clamp(1, 2000));
    let filter = match language {
        Some(value) if !value.trim().is_empty() => filter.with_language(&value),
        _ => filter,
    };
    service(&state)?
        .files(repository_id, &filter)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_file(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
    depth: usize,
) -> CommandResult<FileDetail> {
    service(&state)?
        .file_detail(repository_id, &path, depth)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_file_source(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
) -> CommandResult<FileSource> {
    service(&state)?
        .file_source(repository_id, &path, 6000)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_search(
    state: State<'_, AppState>,
    repository_id: i64,
    query: String,
    limit: usize,
) -> CommandResult<SearchOutcome> {
    service(&state)?
        .search(repository_id, &query, limit.clamp(1, 200))
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_impact(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
    depth: usize,
) -> CommandResult<ImpactReport> {
    service(&state)?
        .impact(repository_id, &path, depth)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_removal(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
) -> CommandResult<RemovalSimulation> {
    service(&state)?
        .simulate_removal(repository_id, &path)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_history(state: State<'_, AppState>, repository_id: i64) -> CommandResult<HistoryView> {
    service(&state)?
        .history(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn build_repository_history(
    state: State<'_, AppState>,
    repository_id: i64,
    branch: Option<String>,
) -> CommandResult<HistoryView> {
    service(&state)?
        .build_history_on(
            repository_id,
            branch.as_deref(),
            &CancellationToken::new(),
            |_| {},
        )
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_removal_many(
    state: State<'_, AppState>,
    repository_id: i64,
    paths: Vec<String>,
) -> CommandResult<BulkRemovalSimulation> {
    service(&state)?
        .simulate_removal_many(repository_id, &paths)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_rename_simulation(
    state: State<'_, AppState>,
    repository_id: i64,
    old_path: String,
    new_path: String,
) -> CommandResult<RenameSimulation> {
    service(&state)?
        .simulate_rename(repository_id, &old_path, &new_path)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_commit_diff(
    state: State<'_, AppState>,
    repository_id: i64,
    base: String,
    head: String,
    include_graph: bool,
) -> CommandResult<CommitDiff> {
    service(&state)?
        .commit_diff(repository_id, &base, &head, include_graph)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_ownership(
    state: State<'_, AppState>,
    repository_id: i64,
    limit: usize,
) -> CommandResult<OwnershipView> {
    service(&state)?
        .ownership(repository_id, limit.clamp(1, 5000))
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn list_workspaces(state: State<'_, AppState>) -> CommandResult<Vec<WorkspaceRecord>> {
    service(&state)?
        .workspaces()
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_workspace(
    state: State<'_, AppState>,
    name: String,
    description: String,
) -> CommandResult<WorkspaceRecord> {
    service(&state)?
        .create_workspace(&name, &description)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn remove_workspace(state: State<'_, AppState>, workspace_id: i64) -> CommandResult<()> {
    service(&state)?
        .remove_workspace(workspace_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn assign_repository(
    state: State<'_, AppState>,
    workspace_id: i64,
    repository_id: i64,
) -> CommandResult<()> {
    service(&state)?
        .assign_repository(workspace_id, repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn unassign_repository(
    state: State<'_, AppState>,
    workspace_id: i64,
    repository_id: i64,
) -> CommandResult<()> {
    service(&state)?
        .unassign_repository(workspace_id, repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_settings(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<RepositorySettings> {
    service(&state)?
        .repository_settings(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_repository_settings(
    state: State<'_, AppState>,
    repository_id: i64,
    settings: RepositorySettings,
) -> CommandResult<()> {
    service(&state)?
        .save_repository_settings(repository_id, &settings)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn run_sql(
    state: State<'_, AppState>,
    repository_id: i64,
    query: String,
) -> CommandResult<SqlQueryResult> {
    let service = service(&state)?;
    // The console is opened for one repository; make sure it exists.
    service
        .repository_summary(repository_id)
        .map_err(|error| error.to_string())?;
    service
        .run_readonly_sql(&query, 500)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn export_report(
    state: State<'_, AppState>,
    repository_id: i64,
    what: String,
    format: String,
    path: Option<String>,
) -> CommandResult<String> {
    let kind = ExportKind::from_str(&what)
        .ok_or_else(|| format!("unknown report {what}: use snapshot, findings or time-lapse"))?;
    let format = ExportFormat::from_str(&format)
        .ok_or_else(|| format!("unknown format {format}: use json, csv or markdown"))?;
    let content = service(&state)?
        .export_report(repository_id, kind, format)
        .map_err(|error| error.to_string())?;
    if let Some(path) = path {
        std::fs::write(&path, &content)
            .map_err(|error| format!("cannot write {path}: {error}"))?;
    }
    Ok(content)
}

#[tauri::command(rename_all = "camelCase")]
fn repository_alerts(state: State<'_, AppState>, repository_id: i64) -> CommandResult<AlertView> {
    service(&state)?
        .alerts(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_watchlist(
    state: State<'_, AppState>,
    repository_id: i64,
    entries: Vec<WatchlistInput>,
) -> CommandResult<()> {
    service(&state)?
        .save_watchlist(repository_id, &entries)
        .map_err(|error| error.to_string())
}

// The window is undecorated, so the interface draws its own controls. The
// frontend has no @tauri-apps/api package (offline), so these go through the
// same invoke bridge as every other command.

#[tauri::command]
fn window_minimize(window: tauri::WebviewWindow) -> CommandResult<()> {
    window.minimize().map_err(|error| error.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::WebviewWindow) -> CommandResult<bool> {
    if window.is_maximized().map_err(|error| error.to_string())? {
        window
            .unmaximize()
            .map_err(|error| error.to_string())?;
    } else {
        window.maximize().map_err(|error| error.to_string())?;
    }
    window.is_maximized().map_err(|error| error.to_string())
}

#[tauri::command]
fn window_is_maximized(window: tauri::WebviewWindow) -> CommandResult<bool> {
    window.is_maximized().map_err(|error| error.to_string())
}

#[tauri::command]
fn window_close(window: tauri::WebviewWindow) -> CommandResult<()> {
    window.close().map_err(|error| error.to_string())
}

/// Explicit, bounded test run in the repository root. Arguments are passed as
/// a list, never through a shell.
#[tauri::command(rename_all = "camelCase")]
fn run_tests(
    state: State<'_, AppState>,
    repository_id: i64,
    executable: String,
    arguments: Vec<String>,
) -> CommandResult<TestRunView> {
    let repository = service(&state)?
        .database()
        .repository(repository_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("repository not found: {repository_id}"))?;
    process::run(
        std::path::Path::new(&repository.root),
        &executable,
        &arguments,
        std::time::Duration::from_secs(120),
        256 * 1024,
    )
}

/// Native save dialog: writes `contents` to the path the user chooses.
#[tauri::command(rename_all = "camelCase")]
fn save_text_file(suggested_name: String, contents: String) -> CommandResult<Option<String>> {
    let Some(path) = dialog::choose_save_path(&suggested_name)? else {
        return Ok(None);
    };
    std::fs::write(&path, contents).map_err(|error| error.to_string())?;
    Ok(Some(path))
}

#[tauri::command(rename_all = "camelCase")]
fn repository_quality(state: State<'_, AppState>, repository_id: i64) -> CommandResult<QualityView> {
    service(&state)?.quality(repository_id).map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn architecture_rulesets(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<Vec<RulesetSummary>> {
    service(&state)?
        .architecture_rulesets(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_architecture_ruleset(
    state: State<'_, AppState>,
    repository_id: i64,
    name: String,
    text: String,
) -> CommandResult<RulesetSummary> {
    service(&state)?
        .save_architecture_ruleset(repository_id, &name, &text)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn activate_architecture_ruleset(
    state: State<'_, AppState>,
    repository_id: i64,
    name: String,
) -> CommandResult<ArchitecturePolicyView> {
    service(&state)?
        .activate_architecture_ruleset(repository_id, &name)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn delete_architecture_ruleset(
    state: State<'_, AppState>,
    repository_id: i64,
    name: String,
) -> CommandResult<bool> {
    service(&state)?
        .delete_architecture_ruleset(repository_id, &name)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn architecture_policy(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<ArchitecturePolicyView> {
    service(&state)?
        .architecture_policy(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_architecture_policy(
    state: State<'_, AppState>,
    repository_id: i64,
    text: String,
) -> CommandResult<ArchitecturePolicyView> {
    service(&state)?
        .save_architecture_policy(repository_id, &text)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn architecture_check(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<ArchitectureCheckView> {
    service(&state)?
        .architecture_check(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn architecture_evaluate(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<ArchitectureEvaluationView> {
    service(&state)?
        .architecture_evaluate(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn serialize_architecture_policy(policy: Policy) -> CommandResult<PolicyText> {
    Ok(codecursor_app::architecture::policy_text(&policy))
}

#[tauri::command(rename_all = "camelCase")]
fn change_radar(
    state: State<'_, AppState>,
    repository_id: i64,
    base: Option<String>,
    target: Option<String>,
    staged: bool,
    depth: usize,
    coverage_path: Option<String>,
) -> CommandResult<ChangeRadarView> {
    let service = service(&state)?;
    let coverage = match coverage_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
    {
        Some(path) => Some(
            service
                .import_coverage(repository_id, std::path::Path::new(path))
                .map_err(|error| error.to_string())?,
        ),
        None => None,
    };
    service
        .change_radar(
            repository_id,
            base.as_deref(),
            target.as_deref(),
            staged,
            depth,
            coverage.as_ref(),
        )
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn investigate(
    state: State<'_, AppState>,
    repository_id: i64,
    text: String,
) -> CommandResult<IncidentView> {
    service(&state)?
        .investigate(repository_id, &text)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn store_coverage(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
) -> CommandResult<CoverageImportView> {
    service(&state)?
        .store_coverage(repository_id, std::path::Path::new(&path))
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn coverage_imports(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<Vec<CoverageImport>> {
    service(&state)?
        .coverage_imports(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn compare_coverage(
    state: State<'_, AppState>,
    repository_id: i64,
    base_id: i64,
    head_id: i64,
) -> CommandResult<CoverageComparison> {
    service(&state)?
        .compare_coverage(repository_id, base_id, head_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn test_impact(
    state: State<'_, AppState>,
    repository_id: i64,
    paths: Vec<String>,
) -> CommandResult<TestImpactView> {
    service(&state)?
        .test_impact(repository_id, &paths)
        .map_err(|error| error.to_string())
}

/// Starts the optional OTLP receiver on loopback. It is never started
/// implicitly.
#[tauri::command(rename_all = "camelCase")]
fn export_runtime_dataset(
    state: State<'_, AppState>,
    dataset_id: i64,
    include_attributes: bool,
    trace_limit: usize,
) -> CommandResult<String> {
    service(&state)?
        .export_runtime_dataset(dataset_id, include_attributes, trace_limit)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_overview(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<RuntimeOverviewView> {
    service(&state)?
        .runtime_overview(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn reassign_runtime_dataset(
    state: State<'_, AppState>,
    id: i64,
    repository_id: i64,
) -> CommandResult<bool> {
    service(&state)?
        .reassign_runtime_dataset(id, repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn rename_runtime_dataset(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> CommandResult<bool> {
    service(&state)?
        .rename_runtime_dataset(id, &name)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_config(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<RuntimeConfigView> {
    service(&state)?
        .runtime_config(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_runtime_config(
    state: State<'_, AppState>,
    repository_id: i64,
    text: String,
) -> CommandResult<RuntimeConfigView> {
    service(&state)?
        .save_runtime_config(repository_id, &text)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_retention(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<RetentionView> {
    service(&state)?
        .runtime_retention(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_runtime_retention(
    state: State<'_, AppState>,
    repository_id: i64,
    policy: RetentionPolicy,
) -> CommandResult<RetentionView> {
    service(&state)?
        .save_runtime_retention(repository_id, &policy)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn apply_runtime_retention(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<RetentionApplied> {
    service(&state)?
        .apply_runtime_retention(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn delete_runtime_dataset(state: State<'_, AppState>, id: i64) -> CommandResult<bool> {
    service(&state)?
        .delete_runtime_dataset(id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn start_runtime_receiver(
    state: State<'_, AppState>,
    receiver: State<'_, ReceiverManager>,
    repository_id: i64,
    port: Option<u16>,
) -> CommandResult<ReceiverStatus> {
    let path = state.database_path.clone().ok_or_else(|| {
        state
            .startup_error
            .clone()
            .unwrap_or_else(|| "the index database is unavailable".to_string())
    })?;
    receiver.start(path, repository_id, port)
}

#[tauri::command(rename_all = "camelCase")]
fn stop_runtime_receiver(
    receiver: State<'_, ReceiverManager>,
) -> CommandResult<ReceiverStatus> {
    receiver.stop()
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_receiver_status(
    receiver: State<'_, ReceiverManager>,
) -> CommandResult<ReceiverStatus> {
    receiver.status()
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_datasets(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<Vec<RuntimeDataset>> {
    service(&state)?
        .runtime_datasets(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn import_runtime_traces(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
    name: Option<String>,
    duplicate: Option<String>,
) -> CommandResult<RuntimeImportView> {
    let policy = match duplicate.as_deref() {
        Some("named") => codecursor_app::runtime::DuplicatePolicy::ImportNamed(
            name.clone().unwrap_or_else(|| "runtime import".to_string()),
        ),
        Some("fail") => codecursor_app::runtime::DuplicatePolicy::Fail,
        _ => codecursor_app::runtime::DuplicatePolicy::Skip,
    };
    service(&state)?
        .import_runtime_traces(repository_id, std::path::Path::new(&path), name.as_deref(), policy)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn preview_runtime_import(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
) -> CommandResult<RuntimeImportPreview> {
    service(&state)?
        .preview_runtime_import(repository_id, std::path::Path::new(&path))
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn query_runtime_traces(
    state: State<'_, AppState>,
    dataset_id: i64,
    filter: TraceFilter,
    limit: usize,
    offset: usize,
) -> CommandResult<PagedRuntimeTraces> {
    service(&state)?
        .query_runtime_traces(dataset_id, &filter, limit, offset)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn compare_runtime_behaviour(
    state: State<'_, AppState>,
    repository_id: i64,
    baseline_id: i64,
    candidate_id: i64,
    min_samples: u32,
) -> CommandResult<BehaviourComparison> {
    service(&state)?
        .compare_runtime_behaviour(repository_id, baseline_id, candidate_id, min_samples)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn query_runtime_performance(
    state: State<'_, AppState>,
    dataset_id: i64,
    filter: PerformanceFilter,
) -> CommandResult<PerformanceView> {
    service(&state)?
        .query_runtime_performance(dataset_id, &filter)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn query_runtime_graph(
    state: State<'_, AppState>,
    repository_id: i64,
    dataset_id: i64,
    filter: RuntimeGraphFilter,
) -> CommandResult<RuntimeGraph> {
    service(&state)?
        .query_runtime_graph(repository_id, dataset_id, &filter)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_trace(
    state: State<'_, AppState>,
    dataset_id: i64,
    trace_id: String,
) -> CommandResult<Option<RuntimeTraceView>> {
    service(&state)?
        .runtime_trace(dataset_id, &trace_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn runtime_trace_services(
    state: State<'_, AppState>,
    dataset_id: i64,
) -> CommandResult<Vec<String>> {
    service(&state)?
        .runtime_trace_services(dataset_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn compare_runtime_traces(
    state: State<'_, AppState>,
    dataset_id: i64,
    left: String,
    right: String,
) -> CommandResult<TraceComparison> {
    service(&state)?
        .compare_runtime_traces(dataset_id, &left, &right)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn intelligence_overview(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<IntelligenceOverview> {
    service(&state)?
        .intelligence_overview(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn test_intelligence(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<TestIntelligenceView> {
    service(&state)?
        .test_intelligence(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn archaeology(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
) -> CommandResult<ArchaeologyView> {
    service(&state)?
        .archaeology(repository_id, &path)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn archaeology_diff(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
    commit: String,
) -> CommandResult<ArchaeologyDiffView> {
    service(&state)?
        .archaeology_diff(repository_id, &path, &commit)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn drift(
    state: State<'_, AppState>,
    repository_id: i64,
    from: Option<u32>,
    to: Option<u32>,
) -> CommandResult<DriftView> {
    service(&state)?
        .drift(repository_id, from, to)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn flow(
    state: State<'_, AppState>,
    repository_id: i64,
    scope: Option<String>,
) -> CommandResult<FlowView> {
    service(&state)?
        .flow(repository_id, scope.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn update_investigation(
    state: State<'_, AppState>,
    id: i64,
    title: Option<String>,
    description: Option<String>,
) -> CommandResult<bool> {
    service(&state)?
        .update_investigation(id, title.as_deref(), description.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn delete_investigation(state: State<'_, AppState>, id: i64) -> CommandResult<bool> {
    service(&state)?
        .delete_investigation(id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_conversation(
    state: State<'_, AppState>,
    repository_id: i64,
    title: String,
    messages: Vec<NewMessage>,
) -> CommandResult<ConversationView> {
    service(&state)?
        .save_conversation(repository_id, &title, &messages)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn conversations(
    state: State<'_, AppState>,
    repository_id: i64,
) -> CommandResult<Vec<ConversationRecord>> {
    service(&state)?
        .conversations(repository_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn conversation(state: State<'_, AppState>, id: i64) -> CommandResult<Option<ConversationView>> {
    service(&state)?
        .conversation(id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn delete_conversation(state: State<'_, AppState>, id: i64) -> CommandResult<bool> {
    service(&state)?
        .delete_conversation(id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn context_preview(
    state: State<'_, AppState>,
    repository_id: i64,
    question: String,
    context_kind: Option<String>,
    context_subject: Option<String>,
) -> CommandResult<String> {
    service(&state)?
        .context_preview(
            repository_id,
            &question,
            context_kind.as_deref(),
            context_subject.as_deref(),
        )
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn investigations(
    state: State<'_, AppState>,
    repository_id: i64,
    kind: Option<String>,
) -> CommandResult<Vec<InvestigationSummary>> {
    service(&state)?
        .investigations(repository_id, kind.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn investigation(
    state: State<'_, AppState>,
    id: i64,
) -> CommandResult<Option<InvestigationDetail>> {
    service(&state)?
        .investigation(id)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_investigation(
    state: State<'_, AppState>,
    repository_id: i64,
    input: NewInvestigation,
) -> CommandResult<InvestigationDetail> {
    service(&state)?
        .save_investigation(repository_id, &input)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn render_change_report(view: ChangeRadarView) -> CommandResult<String> {
    Ok(codecursor_app::change::change_report_markdown(&view))
}

#[tauri::command(rename_all = "camelCase")]
fn change_history(
    state: State<'_, AppState>,
    repository_id: i64,
    paths: Vec<String>,
    limit: usize,
) -> CommandResult<ChangeHistoryView> {
    service(&state)?
        .change_history(repository_id, &paths, limit)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn import_coverage(
    state: State<'_, AppState>,
    repository_id: i64,
    path: String,
) -> CommandResult<CoverageReport> {
    service(&state)?
        .import_coverage(repository_id, std::path::Path::new(&path))
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn repository_git(
    state: State<'_, AppState>,
    repository_id: i64,
    limit: usize,
) -> CommandResult<GitView> {
    service(&state)?
        .git(repository_id, limit.clamp(1, 500))
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn ask_repository(
    state: State<'_, AppState>,
    repository_id: i64,
    question: String,
    context_kind: Option<String>,
    context_subject: Option<String>,
) -> CommandResult<AssistantAnswer> {
    let service = service(&state)?;
    let investigation = match context_kind.as_deref() {
        Some(kind) => service
            .investigation_context(repository_id, kind, context_subject.as_deref())
            .map_err(|error| error.to_string())?,
        None => None,
    };
    service
        .ask_with_context(repository_id, &question, 20, investigation)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn ai_config(state: State<'_, AppState>) -> CommandResult<AiConfig> {
    service(&state)?.ai_config().map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn save_ai_config(state: State<'_, AppState>, config: AiConfig) -> CommandResult<()> {
    service(&state)?
        .save_ai_config(&config)
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn choose_directory(app: tauri::AppHandle) -> CommandResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().blocking_pick_folder();
    Ok(picked.map(|path| path.to_string()))
}

fn candidate_database_paths(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(explicit) = std::env::var("CODECURSOR_DB") {
        if !explicit.trim().is_empty() {
            candidates.push(PathBuf::from(explicit));
        }
    }
    if let Ok(directory) = app.path().app_data_dir() {
        candidates.push(directory.join("codecursor.db"));
    }
    if let Ok(directory) = app.path().local_data_dir() {
        candidates.push(directory.join("CodeCursor").join("codecursor.db"));
    }
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
    {
        candidates.push(directory.join("codecursor.db"));
    }
    candidates.push(std::env::temp_dir().join("CodeCursor").join("codecursor.db"));
    candidates
}

/// Copies an index database written by an earlier release name into the current
/// location, so an upgrade keeps the repositories that were already indexed.
fn adopt_legacy_database(app: &tauri::AppHandle) -> Option<PathBuf> {
    const LEGACY: [&str; 2] = ["dev.codeatlas.desktop/codeatlas.db", "CodeAtlas/codeatlas.db"];
    let target_dir = app.path().app_data_dir().ok()?;
    let target = target_dir.join("codecursor.db");
    if target.exists() {
        return None;
    }
    // The legacy folder sits next to the current one, not inside it, so the
    // search starts one level above the per-app directory.
    let roots = [
        target_dir.parent().map(|path| path.to_path_buf()),
        app.path()
            .local_data_dir()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.to_path_buf())),
    ];
    for root in roots.into_iter().flatten() {
        for relative in LEGACY {
            let source = root.join(relative);
            if !source.is_file() {
                continue;
            }
            if std::fs::create_dir_all(&target_dir).is_err() || std::fs::copy(&source, &target).is_err() {
                continue;
            }
            for suffix in ["-wal", "-shm"] {
                let from = PathBuf::from(format!("{}{suffix}", source.display()));
                if from.is_file() {
                    let to = PathBuf::from(format!("{}{suffix}", target.display()));
                    let _ = std::fs::copy(from, to);
                }
            }
            log_line(&format!("database: adopted {}", source.display()));
            return Some(source);
        }
    }
    None
}

/// Opens the first writable database location, in order of preference.
/// The application still starts when none works: the commands report the reason.
fn open_database(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    adopt_legacy_database(app);
    let mut failures: Vec<String> = Vec::new();
    for candidate in candidate_database_paths(app) {
        if let Some(parent) = candidate.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                failures.push(format!("{}: {error}", candidate.display()));
                continue;
            }
        }
        match AppService::open(&candidate) {
            Ok(_) => {
                log_line(&format!("database: {}", candidate.display()));
                return Ok(candidate);
            }
            Err(error) => failures.push(format!("{}: {error}", candidate.display())),
        }
    }
    Err(format!(
        "no writable database location ({})",
        failures.join("; ")
    ))
}

/// Directories for the WebView2 browser data, in order of preference. Tauri
/// would otherwise insist on the app local data directory, which may be
/// read only on a locked down machine.
fn webview_data_directories(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(explicit) = std::env::var("CODECURSOR_WEBVIEW_DATA_DIR") {
        if !explicit.trim().is_empty() {
            candidates.push(PathBuf::from(explicit));
        }
    }
    if let Ok(directory) = app.path().app_local_data_dir() {
        candidates.push(directory.join("webview2"));
    }
    if let Ok(directory) = app.path().local_data_dir() {
        candidates.push(directory.join("CodeCursor").join("webview2"));
    }
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
    {
        candidates.push(directory.join("webview2"));
    }
    candidates.push(std::env::temp_dir().join("CodeCursor").join("webview2"));
    candidates
}

/// Creates the main window, falling back to the next writable browser data
/// directory when WebView2 cannot start in the preferred one.
fn create_main_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(mut window_config) = app.config().app.windows.first().cloned() else {
        return Ok(());
    };

    // A packaged build must serve the frontend embedded in the executable. The
    // generated context only embeds it when the build was not marked as a dev
    // build, so check what actually landed in the binary instead of relying on a
    // compile-time flag.
    let embedded = app
        .asset_resolver()
        .get(String::from("index.html"))
        .is_some();
    window_config.url = tauri::WebviewUrl::App("index.html".into());
    log_line(&format!(
        "frontend: dev={} embedded={} url={:?}",
        cfg!(dev),
        embedded,
        window_config.url
    ));
    if cfg!(dev) {
        log_line("warning: this is a dev build; rebuild with --features custom-protocol to embed the frontend");
    }

    let mut last_error: Option<tauri::Error> = None;
    for candidate in webview_data_directories(app.handle()) {
        if let Err(error) = std::fs::create_dir_all(&candidate) {
            record_failure(&format!(
                "webview data directory {}: {error}",
                candidate.display()
            ));
            continue;
        }
        let builder =
            tauri::webview::WebviewWindowBuilder::from_config(app.handle(), &window_config)?;
        log_line(&format!("webview data directory: {}", candidate.display()));
        match builder.data_directory(candidate.clone()).build() {
            Ok(window) => {
                let _ = window.maximize();
                let _ = window.show();
                let _ = window.set_focus();
                log_line(&format!(
                    "window created: title={:?} visible={:?} url={:?}",
                    window.title(),
                    window.is_visible(),
                    window.url().map(|url| url.to_string())
                ));
                return Ok(());
            }
            Err(error) => {
                record_failure(&format!(
                    "webview at {}: {error}",
                    candidate.display()
                ));
                last_error = Some(error);
            }
        }
    }

    match last_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Every location that should receive the startup log, in order of preference.
fn log_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(directory) = std::env::var("CODECURSOR_LOG_DIR") {
        if !directory.trim().is_empty() {
            paths.push(PathBuf::from(directory).join("codecursor-startup.log"));
        }
    }
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
    {
        paths.push(directory.join("codecursor-startup.log"));
    }
    if let Ok(directory) = std::env::var("LOCALAPPDATA") {
        paths.push(
            PathBuf::from(directory)
                .join("CodeCursor")
                .join("codecursor-startup.log"),
        );
    }
    paths.push(std::env::temp_dir().join("codecursor-startup.log"));
    paths
}

/// Appends one line to every writable log location. A GUI build has no console,
/// so this file is the only record of what happened during startup.
fn log_line(message: &str) {
    use std::io::Write;

    let line = format!("[codecursor] {message}\n");
    eprintln!("{line}");
    for path in log_paths() {
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

fn record_failure(message: &str) {
    log_line(&format!("failure: {message}"));
}

/// Shows a native message box, so a windowless failure is still visible.
#[cfg(windows)]
fn show_error_dialog(message: &str) {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            window: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let body = wide(message);
    let caption = wide("CodeCursor could not start");
    // MB_OK | MB_ICONERROR
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            caption.as_ptr(),
            0x0000_0010,
        );
    }
}

#[cfg(not(windows))]
fn show_error_dialog(message: &str) {
    eprintln!("{message}");
}

/// Launch the desktop application.
pub fn run() {
    std::panic::set_hook(Box::new(|info| record_failure(&info.to_string())));

    log_line(&format!(
        "start: exe={:?} temp={:?} local={:?}",
        std::env::current_exe().ok(),
        std::env::temp_dir(),
        std::env::var("LOCALAPPDATA").ok()
    ));

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Err(error) = create_main_window(app) {
                record_failure(&format!("the main window could not be created: {error}"));
                let hint = log_paths()
                    .first()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                show_error_dialog(&format!(
                    "CodeCursor could not open its window.\n\n{error}\n\nDetails were written to:\n{hint}"
                ));
                return Err(error.into());
            }

            let state = match open_database(app.handle()) {
                Ok(path) => {
                    eprintln!("CodeCursor database: {}", path.display());
                    AppState {
                        database_path: Some(path),
                        startup_error: None,
                    }
                }
                Err(message) => {
                    record_failure(&message);
                    AppState {
                        database_path: None,
                        startup_error: Some(message),
                    }
                }
            };
            app.manage(state);
            app.manage(ReceiverManager::new());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_repositories,
            add_repository,
            remove_repository,
            index_repository,
            repository_overview,
            repository_architecture,
            repository_files,
            repository_file,
            repository_file_source,
            repository_search,
            repository_impact,
            repository_removal,
            repository_history,
            build_repository_history,
            repository_removal_many,
            repository_rename_simulation,
            repository_commit_diff,
            repository_ownership,
            list_workspaces,
            save_workspace,
            remove_workspace,
            assign_repository,
            unassign_repository,
            repository_settings,
            save_repository_settings,
            run_sql,
            export_report,
            repository_alerts,
            save_watchlist,
            repository_quality,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            architecture_policy,
            save_architecture_policy,
            architecture_rulesets,
            save_architecture_ruleset,
            activate_architecture_ruleset,
            delete_architecture_ruleset,
            architecture_check,
            architecture_evaluate,
            serialize_architecture_policy,
            change_radar,
            change_history,
            render_change_report,
            investigate,
            flow,
            drift,
            archaeology,
            archaeology_diff,
            test_intelligence,
            test_impact,
            store_coverage,
            coverage_imports,
            compare_coverage,
            runtime_datasets,
            runtime_overview,
            export_runtime_dataset,
            rename_runtime_dataset,
            reassign_runtime_dataset,
            delete_runtime_dataset,
            runtime_config,
            save_runtime_config,
            runtime_retention,
            save_runtime_retention,
            apply_runtime_retention,
            start_runtime_receiver,
            stop_runtime_receiver,
            runtime_receiver_status,
            import_runtime_traces,
            preview_runtime_import,
            query_runtime_traces,
            query_runtime_graph,
            query_runtime_performance,
            compare_runtime_behaviour,
            runtime_trace,
            runtime_trace_services,
            compare_runtime_traces,
            intelligence_overview,
            investigations,
            investigation,
            save_investigation,
            save_conversation,
            conversations,
            conversation,
            delete_conversation,
            context_preview,
            update_investigation,
            delete_investigation,
            import_coverage,
            repository_git,
            ask_repository,
            ai_config,
            save_ai_config,
            save_text_file,
            run_tests,
            choose_directory
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        record_failure(&format!("the application stopped: {error}"));
        let hint = log_paths()
            .first()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        show_error_dialog(&format!(
            "CodeCursor stopped unexpectedly.\n\n{error}\n\nDetails were written to:\n{hint}"
        ));
        std::process::exit(1);
    } else {
        log_line("the window was closed");
    }
}
