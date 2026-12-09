//! The CodeCursor indexing pipeline.
//!
//! One call walks a repository, analyzes every supported file, resolves imports,
//! builds the dependency graph, evaluates quality rules, collects git history and
//! persists a consistent snapshot. Every number reported back is derived from the
//! data that was actually stored: nothing is estimated.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use codecursor_core::{Language, ParseStatus, ScanSettings, SymbolKind};
use codecursor_gitintel::{GitError, GitIntelligence};
use codecursor_graph::{DependencyGraph, GraphStats};
use codecursor_language::ParsedFile;
use codecursor_quality::{analyze, FileFact, QualityInput, QualityReport, QualitySettings};
use codecursor_resolver::{resolve_repository_with_crates, ResolutionStats, SourceModule};
use codecursor_scanner::{scan_repository, CancellationToken, ScanStats, ScanWarning};
use codecursor_storage::types::{
    IndexPayload, IndexRunCounters, IndexedCommit, IndexedCommitFile, IndexedEdge, IndexedFile,
    IndexedFinding, IndexedImport, IndexedSymbol, LanguageStat, SearchRow,
};
use codecursor_storage::Database;
use serde::{Deserialize, Serialize};

pub use codecursor_gitintel::{changed_files, resolve_revision, GitFilter, GitPathChange};

/// Errors raised while indexing.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("{0}")]
    Core(#[from] codecursor_core::Error),

    #[error(transparent)]
    Storage(#[from] codecursor_storage::StorageError),

    #[error("cannot serialize index options: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub type Result<T, E = IndexError> = std::result::Result<T, E>;

/// Stages reported to the UI while indexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Scanning,
    Parsing,
    Resolving,
    Graphing,
    Quality,
    Git,
    Storing,
    Done,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Scanning => "scanning",
            Stage::Parsing => "parsing",
            Stage::Resolving => "resolving",
            Stage::Graphing => "graphing",
            Stage::Quality => "quality",
            Stage::Git => "git",
            Stage::Storing => "storing",
            Stage::Done => "done",
        }
    }
}

/// Progress tick for long running index runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexProgress {
    pub stage: String,
    pub processed: usize,
    pub total: usize,
    pub message: String,
}

impl IndexProgress {
    fn new(stage: Stage, processed: usize, total: usize, message: impl Into<String>) -> Self {
        Self {
            stage: stage.as_str().to_string(),
            processed,
            total,
            message: message.into(),
        }
    }
}

/// Options controlling an index run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexOptions {
    pub scan: ScanSettings,
    pub quality: QualitySettings,
    pub include_git: bool,
    pub git_max_commits: usize,
    /// Optional restriction of the git history (branch, author, dates).
    pub git_filter: codecursor_gitintel::GitFilter,
    /// Languages to keep; empty keeps every scanned language.
    pub included_languages: Vec<String>,
    pub analyze_files: bool,
    /// Reuse the analysis of files whose content hash did not change.
    pub incremental: bool,
    pub watch: bool,
    pub watch_interval_ms: u64,
}

impl Default for IndexOptions {
    fn default() -> Self {
        Self {
            scan: ScanSettings::default(),
            quality: QualitySettings::default(),
            include_git: true,
            git_max_commits: 200,
            git_filter: codecursor_gitintel::GitFilter::default(),
            included_languages: Vec::new(),
            analyze_files: true,
            incremental: true,
            watch: false,
            watch_interval_ms: 1000,
        }
    }
}

/// Parsed analyses kept between runs, keyed by path with their content hash.
pub type ParseCache = BTreeMap<String, (String, ParsedFile)>;

/// Version of the serialized cache entries; a mismatch is dropped, not guessed.
const PARSE_CACHE_VERSION: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedParse {
    version: u32,
    parsed: ParsedFile,
}

/// Load the persisted analyses of a repository.
pub fn load_parse_cache(database: &Database, repository_id: i64) -> ParseCache {
    let mut cache = ParseCache::new();
    let Ok(entries) = database.parse_cache(repository_id) else {
        return cache;
    };
    for (path, hash, json) in entries {
        let Ok(entry) = serde_json::from_str::<CachedParse>(&json) else {
            continue;
        };
        if entry.version == PARSE_CACHE_VERSION {
            cache.insert(path, (hash, entry.parsed));
        }
    }
    cache
}

/// Persist the analyses of a repository, replacing the previous set.
pub fn save_parse_cache(database: &Database, repository_id: i64, cache: &ParseCache) -> Result<()> {
    let mut entries: Vec<(String, String, String)> = Vec::with_capacity(cache.len());
    for (path, (hash, parsed)) in cache {
        let json = serde_json::to_string(&CachedParse {
            version: PARSE_CACHE_VERSION,
            parsed: parsed.clone(),
        })?;
        entries.push((path.clone(), hash.clone(), json));
    }
    database.replace_parse_cache(repository_id, &entries)?;
    Ok(())
}

/// Git history summary stored with the run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitSummary {
    pub is_repository: bool,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub commits: u32,
    pub truncated: bool,
    pub error: Option<String>,
}

/// Report returned after a successful run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexReport {
    pub repository_id: i64,
    pub run_id: i64,
    pub root: String,
    pub name: String,
    pub counters: IndexRunCounters,
    pub languages: Vec<LanguageStat>,
    pub resolution: ResolutionStats,
    pub graph: GraphStats,
    pub quality: QualityReport,
    pub git: GitSummary,
    pub scan: ScanStats,
    pub diagnostics: Vec<String>,
    pub warnings: Vec<String>,
    pub duration_ms: u64,
}

/// Everything produced before persistence, kept separate so it can be tested.
pub struct IndexSnapshot {
    pub payload: IndexPayload,
    pub commits: Vec<IndexedCommit>,
    pub in_memory_parse: Vec<ParseStatus>,
    /// Files whose analysis came from the cache instead of being parsed again.
    pub reused_files: u32,
    pub counters: IndexRunCounters,
    pub languages: Vec<LanguageStat>,
    pub resolution: ResolutionStats,
    pub graph: GraphStats,
    pub quality: QualityReport,
    pub git: GitSummary,
    pub scan: ScanStats,
    pub diagnostics: Vec<String>,
    pub warnings: Vec<String>,
}

/// Run the full pipeline for one repository root.
/// Workspace crate identifiers and their source roots, read from the
/// Cargo.toml files of the scanned tree. Only crates whose lib.rs is indexed are
/// registered, and a manifest that cannot be read is skipped instead of guessed.
fn workspace_crates(root: &Path, paths: &[String]) -> BTreeMap<String, String> {
    let mut crates = BTreeMap::new();
    for path in paths.iter().filter(|path| path.ends_with("Cargo.toml")) {
        let Ok(text) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        let Ok(manifest) = toml::from_str::<toml::Value>(&text) else {
            continue;
        };
        let Some(package) = manifest
            .get("package")
            .and_then(|package| package.get("name"))
            .and_then(|name| name.as_str())
        else {
            continue;
        };
        let directory = path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        let lib = manifest
            .get("lib")
            .and_then(|lib| lib.get("path"))
            .and_then(|path| path.as_str())
            .unwrap_or("src/lib.rs")
            .replace('\\', "/");
        let lib_path = if directory.is_empty() {
            lib
        } else {
            format!("{directory}/{lib}")
        };
        if !paths.iter().any(|entry| entry == &lib_path) {
            continue;
        }
        let source_root = lib_path
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        let crate_name = manifest
            .get("lib")
            .and_then(|lib| lib.get("name"))
            .and_then(|name| name.as_str())
            .unwrap_or(package);
        crates.insert(crate_name.replace('-', "_"), source_root);
    }
    crates
}

pub fn index_repository(
    root: &Path,
    database: &Database,
    options: &IndexOptions,
    cancel: &CancellationToken,
    mut progress: impl FnMut(IndexProgress),
) -> Result<IndexReport> {
    let started = Instant::now();
    let canonical_path = codecursor_scanner::validate_repository(root)?;
    let root_string = normalize_root(&canonical_path);
    let name = repository_name(&canonical_path);
    let repository = database.upsert_repository(&root_string, &name)?;
    let run_id = database.begin_run(repository.id, &serde_json::to_string(options)?)?;
    let mut cache = if options.incremental {
        load_parse_cache(database, repository.id)
    } else {
        ParseCache::new()
    };

    let outcome =
        build_snapshot_cached(&canonical_path, options, cancel, &mut progress, &mut cache);
    let snapshot = match outcome {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let counters = IndexRunCounters::default();
            let message = error.to_string();
            database
                .finish_run(run_id, "failed", &counters, None, Some(&message))
                .ok();
            database
                .mark_repository_indexed(repository.id, "failed")
                .ok();
            return Err(error);
        }
    };

    progress(IndexProgress::new(
        Stage::Storing,
        0,
        0,
        "writing index snapshot",
    ));
    database.store_index_with_run(repository.id, Some(run_id), &snapshot.payload)?;
    if !snapshot.commits.is_empty() {
        database.store_commits(repository.id, &snapshot.commits)?;
    }
    save_parse_cache(database, repository.id, &cache)?;
    database.finish_run(
        run_id,
        "success",
        &snapshot.counters,
        Some(snapshot.quality.score),
        None,
    )?;
    database.mark_repository_indexed(repository.id, "success")?;
    progress(IndexProgress::new(Stage::Done, 0, 0, "index complete"));

    if options.watch {
        let mut previous = file_fingerprint(&snapshot.payload);
        loop {
            if cancel.is_cancelled() {
                break;
            }
            sleep(Duration::from_millis(options.watch_interval_ms.max(1)));
            if cancel.is_cancelled() {
                break;
            }
            progress(IndexProgress::new(
                Stage::Scanning,
                0,
                0,
                "watching for changes",
            ));
            let outcome = match build_snapshot_cached(
                &canonical_path,
                options,
                cancel,
                &mut progress,
                &mut cache,
            ) {
                Ok(outcome) => outcome,
                Err(_error) => {
                    progress(IndexProgress::new(
                        Stage::Done,
                        0,
                        0,
                        "watch iteration failed",
                    ));
                    break;
                }
            };
            let fingerprint = file_fingerprint(&outcome.payload);
            if fingerprint != previous {
                progress(IndexProgress::new(
                    Stage::Storing,
                    0,
                    0,
                    "changes detected; storing updated index",
                ));
                database.store_index_with_run(repository.id, Some(run_id), &outcome.payload)?;
                if !outcome.commits.is_empty() {
                    database.store_commits(repository.id, &outcome.commits)?;
                }
                save_parse_cache(database, repository.id, &cache)?;
                database.finish_run(
                    run_id,
                    "success",
                    &outcome.counters,
                    Some(outcome.quality.score),
                    None,
                )?;
                database.mark_repository_indexed(repository.id, "success")?;
                previous = fingerprint;
            }
            progress(IndexProgress::new(Stage::Done, 0, 0, "index complete"));
        }
    }

    Ok(IndexReport {
        repository_id: repository.id,
        run_id,
        root: root_string,
        name,
        counters: snapshot.counters,
        languages: snapshot.languages,
        resolution: snapshot.resolution,
        graph: snapshot.graph,
        quality: snapshot.quality,
        git: snapshot.git,
        scan: snapshot.scan,
        diagnostics: snapshot.diagnostics,
        warnings: snapshot.warnings,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// Stable key used to identify a repository folder across runs.
pub fn repository_key(path: &Path) -> String {
    normalize_root(path)
}

fn file_fingerprint(payload: &IndexPayload) -> BTreeMap<String, String> {
    payload
        .files
        .iter()
        .map(|file| (file.path.clone(), file.content_hash.clone()))
        .collect()
}

fn normalize_root(path: &Path) -> String {
    let raw = path.display().to_string();
    let replaced = raw.replace('\\', "/");
    match replaced.strip_suffix('/') {
        Some(trimmed) if !trimmed.is_empty() => trimmed.to_string(),
        _ => replaced,
    }
}

fn repository_name(path: &Path) -> String {
    path.file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| normalize_root(path))
}

/// Build the snapshot without touching the database.
pub fn build_snapshot(
    root: &Path,
    options: &IndexOptions,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(IndexProgress),
) -> Result<IndexSnapshot> {
    build_snapshot_cached(root, options, cancel, progress, &mut ParseCache::new())
}

/// Build the snapshot, reusing cached analyses for unchanged files.
///
/// The cache is keyed by path and stores the content hash it was parsed from,
/// so a changed file is always re-parsed. Entries for files that no longer
/// exist are dropped at the end of the run.
pub fn build_snapshot_cached(
    root: &Path,
    options: &IndexOptions,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(IndexProgress),
    cache: &mut ParseCache,
) -> Result<IndexSnapshot> {
    let started = Instant::now();
    progress(IndexProgress::new(
        Stage::Scanning,
        0,
        0,
        "walking repository",
    ));
    let mut outcome = scan_repository(root, &options.scan, cancel, |tick| {
        progress(IndexProgress::new(
            Stage::Scanning,
            tick.files_seen,
            tick.files_seen,
            tick.current_path.clone(),
        ));
    })?;
    if !options.included_languages.is_empty() {
        let allowed: BTreeSet<&str> = options
            .included_languages
            .iter()
            .map(String::as_str)
            .collect();
        outcome
            .files
            .retain(|file| allowed.contains(file.language.as_str()));
    }

    let mut diagnostics: Vec<String> = Vec::new();
    let warnings: Vec<String> = outcome
        .warnings
        .iter()
        .map(|warning: &ScanWarning| format!("{}: {}", warning.path, warning.message))
        .collect();

    let total_files = outcome.files.len();
    let mut parsed: Vec<Option<ParsedFile>> = Vec::with_capacity(total_files);
    let mut parse_statuses: Vec<ParseStatus> = Vec::with_capacity(total_files);
    let mut contents_parsed = 0usize;
    let mut reused_files = 0u32;

    progress(IndexProgress::new(
        Stage::Parsing,
        0,
        total_files,
        "analyzing files",
    ));
    for (index, file) in outcome.files.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(codecursor_core::Error::Cancelled.into());
        }
        if index % 64 == 0 {
            progress(IndexProgress::new(
                Stage::Parsing,
                index,
                total_files,
                file.path.clone(),
            ));
        }
        if file.is_binary {
            parsed.push(None);
            parse_statuses.push(ParseStatus::Skipped);
            continue;
        }
        if file.too_large {
            parsed.push(None);
            parse_statuses.push(ParseStatus::TooLarge);
            continue;
        }
        if !options.analyze_files {
            parsed.push(None);
            parse_statuses.push(ParseStatus::Skipped);
            continue;
        }
        if !language_supported(file.language) {
            parse_statuses.push(ParseStatus::Unsupported);
            parsed.push(None);
            continue;
        }
        // An unchanged file keeps the analysis from the previous run.
        if options.incremental {
            if let (Some(hash), Some((cached_hash, cached))) =
                (file.content_hash.as_ref(), cache.get(&file.path))
            {
                if cached_hash == hash {
                    parse_statuses.push(cached.status);
                    parsed.push(Some(cached.clone()));
                    contents_parsed += 1;
                    reused_files += 1;
                    continue;
                }
            }
        }
        let full = root.join(&file.path);
        let analyzed = match fs::read_to_string(&full) {
            Ok(source) => {
                let result = codecursor_language::analyze(&file.path, &source, file.language);
                match result {
                    Some(analyzed) => {
                        for diagnostic in &analyzed.diagnostics {
                            if diagnostics.len() < 200 {
                                diagnostics.push(format!(
                                    "{}:{} {}",
                                    file.path, diagnostic.line, diagnostic.message
                                ));
                            }
                        }
                        contents_parsed += 1;
                        parse_statuses.push(analyzed.status);
                        if let Some(hash) = &file.content_hash {
                            cache.insert(file.path.clone(), (hash.clone(), analyzed.clone()));
                        }
                        Some(analyzed)
                    }
                    None => {
                        parse_statuses.push(ParseStatus::Unsupported);
                        None
                    }
                }
            }
            Err(error) => {
                if diagnostics.len() < 200 {
                    diagnostics.push(format!("{}: cannot read file ({})", file.path, error));
                }
                parse_statuses.push(ParseStatus::Skipped);
                None
            }
        };
        parsed.push(analyzed);
    }

    // A file that disappeared must not come back from the cache later.
    let present: BTreeSet<&str> = outcome
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    cache.retain(|path, _| present.contains(path.as_str()));

    let paths: Vec<String> = outcome.files.iter().map(|file| file.path.clone()).collect();
    let modules: Vec<SourceModule<'_>> = outcome
        .files
        .iter()
        .zip(parsed.iter())
        .filter_map(|(file, analyzed)| {
            analyzed.as_ref().map(|parsed| SourceModule {
                path: &file.path,
                language: file.language,
                parsed,
            })
        })
        .collect();

    progress(IndexProgress::new(
        Stage::Resolving,
        0,
        modules.len(),
        "resolving imports",
    ));
    let workspace = workspace_crates(root, &paths);
    let resolution = resolve_repository_with_crates(&paths, &modules, &workspace);

    progress(IndexProgress::new(
        Stage::Graphing,
        0,
        paths.len(),
        "building graph",
    ));
    let graph = DependencyGraph::build(&paths, &resolution.imports);
    let graph_stats = graph.stats();
    let mut cycle_members: BTreeSet<String> = BTreeSet::new();
    for cycle in graph.cycles() {
        for file in &cycle.files {
            cycle_members.insert(file.clone());
        }
    }

    let mut git = GitSummary::default();
    let mut commits: Vec<IndexedCommit> = Vec::new();
    if options.include_git {
        progress(IndexProgress::new(Stage::Git, 0, 0, "reading git history"));
        match codecursor_gitintel::inspect(root, options.git_max_commits, &options.git_filter) {
            Ok(history) => {
                git = summarize_git(&history);
                commits = convert_commits(history);
            }
            Err(GitError::NotAvailable) => {
                git.error = Some("git executable not found on PATH".to_string());
            }
            Err(error) => {
                git.error = Some(error.to_string());
            }
        }
    }

    let hot_files: Vec<(String, u32)> = {
        let mut counter: BTreeMap<String, u32> = BTreeMap::new();
        for commit in &commits {
            for file in &commit.files {
                *counter.entry(file.path.clone()).or_insert(0) += 1;
            }
        }
        let mut listed: Vec<(String, u32)> = counter.into_iter().collect();
        listed.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        listed.truncate(50);
        listed
    };

    progress(IndexProgress::new(
        Stage::Quality,
        0,
        paths.len(),
        "evaluating quality rules",
    ));
    let quality = {
        let facts: Vec<FileFact<'_>> = outcome
            .files
            .iter()
            .zip(parsed.iter())
            .map(|(file, analyzed)| FileFact {
                path: &file.path,
                language: file.language,
                line_count: file.line_count,
                parse_status: match analyzed {
                    Some(parsed_file) => parsed_file.status,
                    None => ParseStatus::Unsupported,
                },
                symbols: analyzed
                    .as_ref()
                    .map(|value| value.symbols.as_slice())
                    .unwrap_or(&[]),
                imports: analyzed
                    .as_ref()
                    .map(|value| value.imports.as_slice())
                    .unwrap_or(&[]),
                exports: analyzed
                    .as_ref()
                    .map(|value| value.exports.as_slice())
                    .unwrap_or(&[]),
                is_test: is_test_path(&file.path),
                secret_hits: &file.secret_hits,
            })
            .collect();
        analyze(&QualityInput {
            files: facts,
            graph: &graph,
            imports: &resolution.imports,
            hot_files: &hot_files,
            settings: &options.quality,
        })
    };

    // Build the persistence payload.
    let mut symbols: Vec<IndexedSymbol> = Vec::new();
    let mut imports: Vec<IndexedImport> = Vec::new();
    let mut edges: Vec<IndexedEdge> = Vec::new();
    let mut search_rows: Vec<SearchRow> = Vec::new();
    let mut files: Vec<IndexedFile> = Vec::with_capacity(total_files);

    let mut edges_by_source: BTreeMap<&str, u32> = BTreeMap::new();
    for import in &resolution.imports {
        if import.is_edge() {
            *edges_by_source.entry(import.importer.as_str()).or_insert(0) += 1;
            if let Some(target) = &import.target {
                edges.push(IndexedEdge {
                    source: import.importer.clone(),
                    target: target.clone(),
                    kind: import.import_kind.clone(),
                    line: import.line,
                    status: import.status.as_str().to_string(),
                });
            }
        }
    }

    for (file, analyzed) in outcome.files.iter().zip(parsed.iter()) {
        let symbol_count = analyzed
            .as_ref()
            .map(|value| value.symbols.len() as u32)
            .unwrap_or(0);
        let imported_count = edges_by_source
            .get(file.path.as_str())
            .copied()
            .unwrap_or(0);
        let dependent_count = graph.dependents(&file.path).len() as u32;
        let parse_status = match analyzed {
            Some(parsed_file) => parsed_file.status,
            None => ParseStatus::Unsupported,
        };
        files.push(IndexedFile {
            path: file.path.clone(),
            language: file.language.as_str().to_string(),
            size_bytes: file.size_bytes,
            line_count: file.line_count,
            content_hash: file.content_hash.clone().unwrap_or_default(),
            parse_status: parse_status.as_str().to_string(),
            symbol_count,
            imported_count,
            dependent_count,
            cycle_member: cycle_members.contains(&file.path),
        });

        search_rows.push(SearchRow {
            kind: "file".to_string(),
            path: file.path.clone(),
            name: file_base_name(&file.path).to_string(),
            detail: file.language.as_str().to_string(),
        });

        if let Some(analyzed) = analyzed {
            for symbol in analyzed.symbols.iter() {
                let parent = symbol.parent;
                symbols.push(IndexedSymbol {
                    path: file.path.clone(),
                    name: symbol.name.clone(),
                    qualified_name: symbol.qualified_name.clone(),
                    kind: symbol_kind(symbol.kind).to_string(),
                    line_start: symbol.line_start,
                    line_end: symbol.line_end,
                    exported: symbol.exported,
                    signature: symbol.signature.clone(),
                    parent,
                });
                search_rows.push(SearchRow {
                    kind: "symbol".to_string(),
                    path: file.path.clone(),
                    name: symbol.name.clone(),
                    detail: symbol_kind(symbol.kind).to_string(),
                });
            }
            for import in &analyzed.imports {
                search_rows.push(SearchRow {
                    kind: "import".to_string(),
                    path: file.path.clone(),
                    name: import.specifier.clone(),
                    detail: import.kind.as_str().to_string(),
                });
            }
        }
    }

    for import in &resolution.imports {
        imports.push(IndexedImport {
            path: import.importer.clone(),
            line: import.line,
            specifier: import.specifier.clone(),
            kind: import.import_kind.clone(),
            status: import.status.as_str().to_string(),
            package: import.package.clone(),
            target: import.target.clone(),
            detail: import.detail.clone(),
            names: import
                .names
                .iter()
                .map(|name| name.imported.clone())
                .collect(),
        });
    }

    let findings: Vec<IndexedFinding> = quality
        .findings
        .iter()
        .map(|finding| IndexedFinding {
            rule_id: finding.rule_id.clone(),
            severity: finding.severity.clone(),
            path: finding.path.clone(),
            line: finding.line,
            message: finding.message.clone(),
            detail: finding.detail.clone(),
        })
        .collect();

    let languages = language_stats(&files);
    let counters = IndexRunCounters {
        files_indexed: files.len() as u32,
        symbols_indexed: symbols.len() as u32,
        imports_indexed: imports.len() as u32,
        edges_indexed: edges.len() as u32,
        unresolved_imports: resolution.stats.unresolved as u32,
        external_imports: resolution.stats.external as u32,
        reused_files,
        duration_ms: started.elapsed().as_millis() as u64,
    };

    if diagnostics.is_empty() && contents_parsed == 0 && total_files > 0 {
        diagnostics
            .push("no files could be analyzed; see the supported languages list".to_string());
    }

    Ok(IndexSnapshot {
        payload: IndexPayload {
            files,
            symbols,
            imports,
            edges,
            findings,
            search_rows,
        },
        commits,
        in_memory_parse: parse_statuses,
        reused_files,
        counters,
        languages,
        resolution: resolution.stats.clone(),
        graph: graph_stats,
        quality,
        git,
        scan: outcome.stats.clone(),
        diagnostics,
        warnings,
    })
}

fn language_stats(files: &[IndexedFile]) -> Vec<LanguageStat> {
    let mut accumulator: BTreeMap<String, (u32, u64)> = BTreeMap::new();
    for file in files {
        let entry = accumulator.entry(file.language.clone()).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += file.line_count as u64;
    }
    let mut stats: Vec<LanguageStat> = accumulator
        .into_iter()
        .map(|(language, (files, lines))| LanguageStat {
            language,
            files,
            lines,
        })
        .collect();
    stats.sort_by(|left, right| {
        right
            .lines
            .cmp(&left.lines)
            .then_with(|| left.language.cmp(&right.language))
    });
    stats
}

fn summarize_git(history: &GitIntelligence) -> GitSummary {
    GitSummary {
        is_repository: history.is_repository,
        head: history.head.clone(),
        branch: history.branch.clone(),
        commits: history.commit_count() as u32,
        truncated: history.truncated,
        error: None,
    }
}

fn convert_commits(history: GitIntelligence) -> Vec<IndexedCommit> {
    history
        .commits
        .into_iter()
        .map(|commit| {
            let files: Vec<IndexedCommitFile> = commit
                .files
                .into_iter()
                .map(|file| IndexedCommitFile {
                    path: file.path,
                    change_type: file.change_type,
                    insertions: file.insertions,
                    deletions: file.deletions,
                })
                .collect();
            IndexedCommit {
                sha: commit.sha,
                author: commit.author,
                email: commit.email,
                committed_at: commit.committed_at,
                summary: commit.summary,
                files_changed: files.len() as u32,
                insertions: commit.insertions,
                deletions: commit.deletions,
                files,
            }
        })
        .collect()
}

fn language_supported(language: Language) -> bool {
    matches!(
        language,
        Language::JavaScript
            | Language::Jsx
            | Language::TypeScript
            | Language::Tsx
            | Language::Python
            | Language::Rust
    )
}

fn file_base_name(path: &str) -> &str {
    match path.rsplit('/').next() {
        Some(name) => name,
        None => path,
    }
}

fn is_test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let segments: Vec<&str> = lower.split('/').collect();
    let directories = &segments[..segments.len().saturating_sub(1)];
    if directories
        .iter()
        .any(|segment| matches!(*segment, "test" | "tests" | "__tests__" | "spec" | "e2e"))
    {
        return true;
    }
    let name = segments.last().copied().unwrap_or("");
    name.contains(".test.")
        || name.contains(".spec.")
        || name.starts_with("test_")
        || name.ends_with("_test.py")
        || name.ends_with("_test.rs")
}

fn symbol_kind(kind: SymbolKind) -> &'static str {
    kind.as_str()
}

#[cfg(test)]
mod watch_tests {
    use super::*;
    use codecursor_storage::types::IndexedFile;

    fn file(path: &str, hash: &str) -> IndexedFile {
        IndexedFile {
            path: path.to_string(),
            language: "rust".to_string(),
            size_bytes: 1,
            line_count: 1,
            content_hash: hash.to_string(),
            parse_status: "parsed".to_string(),
            symbol_count: 0,
            imported_count: 0,
            dependent_count: 0,
            cycle_member: false,
        }
    }

    fn payload(files: Vec<IndexedFile>) -> IndexPayload {
        IndexPayload {
            files,
            ..Default::default()
        }
    }

    #[test]
    fn fingerprint_detects_added_changed_and_removed_files() {
        let before = payload(vec![file("a.rs", "h1"), file("b.rs", "h2")]);
        let after = payload(vec![file("a.rs", "h1"), file("c.rs", "h4")]);
        let before_map = file_fingerprint(&before);
        let after_map = file_fingerprint(&after);
        assert_eq!(before_map.get("a.rs"), Some(&"h1".to_string()));
        assert!(after_map.contains_key("a.rs"));
        assert!(after_map.contains_key("c.rs"));
        assert!(!after_map.contains_key("b.rs"));
        assert!(before_map != after_map);
    }
}
