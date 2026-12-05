//! CodeCursor desktop shell.
//!
//! The Tauri commands below adapt the shared service layer to the WebView. A
//! connection is opened per command because the SQLite handle is not thread
//! safe; opening the same database file is cheap and keeps the state Send.

use std::path::PathBuf;

use codecursor_app::{
    AiConfig, AppService, ArchitectureView, AssistantAnswer, FileDetail, FileRecord, FileSource,
    GitView, ImpactReport, Overview, QualityView, RepositoryRecord,
    RepositorySummary, SearchOutcome,
};
use codecursor_indexer::{IndexOptions, IndexReport};
use codecursor_scanner::CancellationToken;
use codecursor_storage::types::{FileFilter, FileSort};
use serde::Deserialize;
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
    let request = options.unwrap_or(IndexRequest { include_git: true, max_commits: default_commits() });
    let index_options = IndexOptions {
        include_git: request.include_git,
        git_max_commits: request.max_commits.clamp(1, 5000),
        ..IndexOptions::default()
    };
    let report = service(&state)?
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
