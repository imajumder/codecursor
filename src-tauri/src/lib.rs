//! CodeAtlas desktop shell.
//!
//! The Tauri commands below adapt the shared service layer to the WebView. A
//! connection is opened per command because the SQLite handle is not thread
//! safe; opening the same database file is cheap and keeps the state Send.

use std::path::PathBuf;

use codeatlas_app::{
    AiConfig, AppService, ArchitectureView, AssistantAnswer, FileDetail, FileRecord, FileSource,
    GitView, ImpactReport, Overview, QualityView, RepositoryRecord,
    RepositorySummary, SearchOutcome,
};
use codeatlas_indexer::{IndexOptions, IndexReport};
use codeatlas_scanner::CancellationToken;
use codeatlas_storage::types::{FileFilter, FileSort};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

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
struct IndexRequest {
    #[serde(default = "default_true")]
    include_git: bool,
    #[serde(default = "default_commits")]
    max_commits: usize,
}

fn default_true() -> bool {
    true
}

fn default_commits() -> usize {
    200
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexOutcome {
    report: IndexReport,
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
) -> CommandResult<IndexOutcome> {
    let request = options.unwrap_or(IndexRequest { include_git: true, max_commits: default_commits() });
    let index_options = IndexOptions {
        include_git: request.include_git,
        git_max_commits: request.max_commits.clamp(1, 5000),
        ..IndexOptions::default()
    };
    let report = service(&state)?
        .index(&root, &index_options, &CancellationToken::new(), |_| {})
        .map_err(|error| error.to_string())?;
    Ok(IndexOutcome { report })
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
fn repository_quality(state: State<'_, AppState>, repository_id: i64) -> CommandResult<QualityView> {
    service(&state)?.quality(repository_id).map_err(|error| error.to_string())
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
) -> CommandResult<AssistantAnswer> {
    service(&state)?
        .ask(repository_id, &question, 20)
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
    if let Ok(explicit) = std::env::var("CODEATLAS_DB") {
        if !explicit.trim().is_empty() {
            candidates.push(PathBuf::from(explicit));
        }
    }
    if let Ok(directory) = app.path().app_data_dir() {
        candidates.push(directory.join("codeatlas.db"));
    }
    if let Ok(directory) = app.path().local_data_dir() {
        candidates.push(directory.join("CodeAtlas").join("codeatlas.db"));
    }
    candidates.push(std::env::temp_dir().join("CodeAtlas").join("codeatlas.db"));
    candidates
}

/// Opens the first writable database location, in order of preference.
/// The application still starts when none works: the commands report the reason.
fn open_database(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let mut failures: Vec<String> = Vec::new();
    for candidate in candidate_database_paths(app) {
        if let Some(parent) = candidate.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                failures.push(format!("{}: {error}", candidate.display()));
                continue;
            }
        }
        match AppService::open(&candidate) {
            Ok(_) => return Ok(candidate),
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
    if let Ok(explicit) = std::env::var("CODEATLAS_WEBVIEW_DATA_DIR") {
        if !explicit.trim().is_empty() {
            candidates.push(PathBuf::from(explicit));
        }
    }
    if let Ok(directory) = app.path().app_local_data_dir() {
        candidates.push(directory.join("webview2"));
    }
    if let Ok(directory) = app.path().local_data_dir() {
        candidates.push(directory.join("CodeAtlas").join("webview2"));
    }
    candidates.push(std::env::temp_dir().join("CodeAtlas").join("webview2"));
    candidates
}

/// Creates the main window, falling back to the next writable browser data
/// directory when WebView2 cannot start in the preferred one.
fn create_main_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(window_config) = app.config().app.windows.first().cloned() else {
        return Ok(());
    };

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
        match builder.data_directory(candidate.clone()).build() {
            Ok(_) => {
                eprintln!("CodeAtlas webview data: {}", candidate.display());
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

/// Records a startup failure where it can still be read on a GUI build.
fn record_failure(message: &str) {
    let text = format!("CodeAtlas failed to start: {message}\n");
    eprintln!("{text}");
    let path = std::env::temp_dir().join("codeatlas-crash.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = file.write_all(text.as_bytes());
    }
}

/// Launch the desktop application.
pub fn run() {
    std::panic::set_hook(Box::new(|info| record_failure(&info.to_string())));

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Err(error) = create_main_window(app) {
                record_failure(&format!("the main window could not be created: {error}"));
                return Err(error.into());
            }

            let state = match open_database(app.handle()) {
                Ok(path) => {
                    eprintln!("CodeAtlas database: {}", path.display());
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
            repository_quality,
            repository_git,
            ask_repository,
            ai_config,
            save_ai_config,
            choose_directory
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        record_failure(&error.to_string());
        std::process::exit(1);
    }
}
