//! CodeCursor command line interface.
//!
//! Every command is a thin wrapper over the shared service layer, so the CLI and
//! the desktop application always report the same numbers.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use codecursor_app::AppService;
use codecursor_indexer::IndexOptions;
use codecursor_quality::RULES;
use codecursor_scanner::CancellationToken;

struct Args {
    command: String,
    positional: Vec<String>,
    json: bool,
    no_git: bool,
    max_commits: usize,
    depth: usize,
    limit: usize,
    db: PathBuf,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            command: String::new(),
            positional: Vec::new(),
            json: false,
            no_git: false,
            max_commits: 200,
            depth: 4,
            limit: 20,
            db: default_database_path(),
        }
    }
}

fn default_database_path() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local)
                .join("CodeCursor")
                .join("codecursor.db");
        }
    }
    PathBuf::from(".codecursor").join("codecursor.db")
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut iterator = std::env::args().skip(1).peekable();
    while let Some(value) = iterator.next() {
        match value.as_str() {
            "--json" => args.json = true,
            "--no-git" => args.no_git = true,
            "--db" => {
                args.db = PathBuf::from(iterator.next().ok_or("--db needs a path")?);
            }
            "--max-commits" => {
                args.max_commits = iterator
                    .next()
                    .ok_or("--max-commits needs a number")?
                    .parse()
                    .map_err(|_| "--max-commits must be a number")?;
            }
            "--depth" => {
                args.depth = iterator
                    .next()
                    .ok_or("--depth needs a number")?
                    .parse()
                    .map_err(|_| "--depth must be a number")?;
            }
            "--limit" => {
                args.limit = iterator
                    .next()
                    .ok_or("--limit needs a number")?
                    .parse()
                    .map_err(|_| "--limit must be a number")?;
            }
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag: {}", other));
            }
            other => {
                if args.command.is_empty() {
                    args.command = other.to_string();
                } else {
                    args.positional.push(other.to_string());
                }
            }
        }
    }
    if args.command.is_empty() {
        print_help();
        std::process::exit(0);
    }
    Ok(args)
}

fn print_help() {
    println!("CodeCursor - see the architecture behind the code");
    println!();
    println!("USAGE: codecursor <command> [arguments] [flags]");
    println!();
    println!("COMMANDS");
    println!("  index <path>              index a repository folder");
    println!("  repos                     list registered repositories");
    println!("  overview <repo>           counts, graph and quality summary");
    println!("  architecture <repo>       file graph, nodes, edges and cycles");
    println!("  search <repo> <query>     full text search (kind:, lang:, path: filters)");
    println!("  file <repo> <path>        symbols, imports and impact of one file");
    println!("  impact <repo> <path>      import impact analysis");
    println!("  quality <repo>            quality findings and score");
    println!("  git <repo>                commits, hotspots and co-changes");
    println!("  ask <repo> <question>     grounded assistant answer");
    println!("  rules                     list the quality rules");
    println!("  version                   print the version");
    println!();
    println!("FLAGS");
    println!("  --db <path>               database file (default: %LOCALAPPDATA%/CodeCursor/codecursor.db)");
    println!("  --json                    print machine readable JSON");
    println!("  --no-git                  skip git history while indexing");
    println!("  --max-commits <n>         commit walk limit while indexing (default 200)");
    println!("  --depth <n>               impact analysis depth (default 4)");
    println!("  --limit <n>               result limit (default 20)");
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {}", error);
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    let service = AppService::open(&args.db).map_err(|error| error.to_string())?;
    match args.command.as_str() {
        "version" | "--version" => {
            println!("codecursor {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "rules" => {
            for rule in RULES {
                println!(
                    "{:<20} {:<8} {}",
                    rule.id,
                    rule.severity.as_str(),
                    rule.name
                );
            }
            Ok(())
        }
        "repos" => {
            let repositories = service.repositories().map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&repositories);
            }
            if repositories.is_empty() {
                println!("no repositories registered; run: codecursor index <path>");
                return Ok(());
            }
            for summary in repositories {
                println!(
                    "[{}] {}  {}  files={} symbols={} edges={} cycles={} status={}",
                    summary.repository.id,
                    summary.repository.name,
                    summary.repository.root,
                    summary.counts.files,
                    summary.counts.symbols,
                    summary.counts.edges,
                    summary.cycles,
                    summary
                        .repository
                        .last_index_status
                        .as_deref()
                        .unwrap_or("never")
                );
            }
            Ok(())
        }
        "index" => {
            let target = args.positional.first().ok_or("index needs a folder path")?;
            let options = IndexOptions {
                include_git: !args.no_git,
                git_max_commits: args.max_commits,
                ..IndexOptions::default()
            };
            let mut last_stage = String::new();
            let report = service
                .index(
                    Path::new(target),
                    &options,
                    &CancellationToken::new(),
                    |tick| {
                        if tick.stage != last_stage {
                            eprintln!("[{}] {}", tick.stage, tick.message);
                            last_stage = tick.stage.clone();
                        }
                    },
                )
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&report);
            }
            println!("indexed {} in {} ms", report.name, report.duration_ms);
            println!(
                "  files={} symbols={} imports={} edges={}",
                report.counters.files_indexed,
                report.counters.symbols_indexed,
                report.counters.imports_indexed,
                report.counters.edges_indexed
            );
            println!(
                "  resolved={} partial={} unresolved={} external={} ambiguous={}",
                report.resolution.resolved,
                report.resolution.partially_resolved,
                report.resolution.unresolved,
                report.resolution.external,
                report.resolution.ambiguous
            );
            println!(
                "  quality score={} findings={} (errors={} warnings={} infos={})",
                report.quality.score,
                report.quality.summary.total,
                report.quality.summary.errors,
                report.quality.summary.warnings,
                report.quality.summary.infos
            );
            if let Some(error) = &report.git.error {
                println!("  git: {}", error);
            } else {
                println!("  git commits stored={}", report.git.commits);
            }
            for diagnostic in report.diagnostics.iter().take(5) {
                println!("  note: {}", diagnostic);
            }
            Ok(())
        }
        "overview" => {
            let id = repository_id(&service, &args)?;
            let overview = service.overview(id).map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&overview);
            }
            println!(
                "{} ({})",
                overview.repository.repository.name, overview.repository.repository.root
            );
            println!(
                "  files={} lines={} symbols={} imports={} edges={}",
                overview.repository.counts.files,
                overview.repository.counts.total_lines,
                overview.repository.counts.symbols,
                overview.repository.counts.imports,
                overview.repository.counts.edges
            );
            println!(
                "  graph: edges={} cycles={} roots={} leaves={}",
                overview.graph.edges,
                overview.graph.cycles,
                overview.graph.roots,
                overview.graph.leaves
            );
            println!(
                "  quality: score={} grade={} findings={} unresolved imports={} external={}",
                overview.health.score,
                overview.health.grade,
                overview.quality.total,
                overview.repository.counts.unresolved_imports,
                overview.repository.counts.external_imports
            );
            println!("  commits stored={}", overview.git.commits);
            for language in overview.repository.languages.iter().take(8) {
                println!(
                    "  language {}: {} files, {} lines",
                    language.language, language.files, language.lines
                );
            }
            Ok(())
        }
        "architecture" => {
            let id = repository_id(&service, &args)?;
            let view = service
                .architecture(id, args.limit.max(1) * 50)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{} nodes, {} edges, {} cycles, average out degree {:.2}",
                view.stats.nodes,
                view.stats.edges,
                view.stats.cycles,
                view.stats.average_out_degree
            );
            for node in view.nodes.iter().take(args.limit) {
                println!(
                    "  {} [{}] in={} out={} lines={} symbols={}{}",
                    node.node.id,
                    node.node.language,
                    node.node.in_degree,
                    node.node.out_degree,
                    node.line_count,
                    node.symbol_count,
                    if node.cycle_member { " cycle" } else { "" }
                );
            }
            for cycle in &view.cycles {
                println!("  cycle: {}", cycle.files.join(" -> "));
            }
            Ok(())
        }
        "search" => {
            let id = repository_id(&service, &args)?;
            let query = args.positional.join(" ");
            if query.trim().is_empty() {
                return Err("search needs a query".to_string());
            }
            let outcome = service
                .search(id, &query, args.limit)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&outcome);
            }
            if outcome.hits.is_empty() {
                println!("no matches for {}", query);
                return Ok(());
            }
            for hit in &outcome.hits {
                println!("  {:<7} {:<45} {}", hit.kind, hit.path, hit.name);
            }
            Ok(())
        }
        "file" => {
            let id = repository_id(&service, &args)?;
            let path = args.positional.get(1).ok_or("file needs a path")?;
            let detail = service
                .file_detail(id, path, args.depth)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&detail);
            }
            println!(
                "{} [{}] {} lines, {} symbols",
                detail.file.path,
                detail.file.language,
                detail.file.line_count,
                detail.file.symbol_count
            );
            for symbol in &detail.symbols {
                println!(
                    "  {} {} ({}:{}-{})",
                    symbol.kind,
                    symbol.qualified_name,
                    symbol.path,
                    symbol.line_start,
                    symbol.line_end
                );
            }
            for import in &detail.imports {
                println!(
                    "  import {} [{}] -> {}",
                    import.specifier,
                    import.status,
                    import.target.as_deref().unwrap_or("-")
                );
            }
            println!("  dependents: {}", detail.dependents.len());
            println!("  dependencies: {}", detail.dependencies.len());
            println!("  total affected: {}", detail.impact.total_affected);
            Ok(())
        }
        "impact" => {
            let id = repository_id(&service, &args)?;
            let path = args.positional.get(1).ok_or("impact needs a file path")?;
            let report = service
                .impact(id, path, args.depth)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&report);
            }
            println!(
                "{} affects {} files within depth {}",
                report.root, report.total_affected, report.max_depth
            );
            for (depth, files) in &report.by_depth {
                println!("  depth {}: {}", depth, files.join(", "));
            }
            Ok(())
        }
        "quality" => {
            let id = repository_id(&service, &args)?;
            let view = service.quality(id).map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "score {} (grade {}) | {} findings ({} errors, {} warnings, {} infos) across {} rules",
                view.health.score,
                view.health.grade,
                view.summary.total,
                view.summary.errors,
                view.summary.warnings,
                view.summary.infos,
                view.rules.len()
            );
            for finding in view.findings.iter().take(args.limit) {
                println!(
                    "  [{}] {} {}:{} {}",
                    finding.severity, finding.rule_id, finding.path, finding.line, finding.message
                );
            }
            Ok(())
        }
        "git" => {
            let id = repository_id(&service, &args)?;
            let view = service
                .git(id, args.limit)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!("{} commits stored", view.total_commits);
            for commit in &view.commits {
                println!(
                    "  {} {} {}",
                    &commit.sha[..commit.sha.len().min(8)],
                    commit.committed_at,
                    commit.summary
                );
            }
            for file in &view.hot_files {
                println!(
                    "  hot {} commits={} churn={}",
                    file.path, file.commits, file.churn
                );
            }
            Ok(())
        }
        "ask" => {
            let id = repository_id(&service, &args)?;
            let question = args.positional[1..].join(" ");
            if question.trim().is_empty() {
                return Err("ask needs a question".to_string());
            }
            let answer = service
                .ask(id, &question, args.limit)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&answer);
            }
            println!("{}", answer.text);
            println!();
            if answer.fallback {
                println!("(offline answer, no model was called)");
            } else {
                println!(
                    "({} / {} in {} ms)",
                    answer.provider.as_deref().unwrap_or("provider"),
                    answer.model.as_deref().unwrap_or("model"),
                    answer.latency_ms
                );
            }
            Ok(())
        }
        other => Err(format!("unknown command: {} (try --help)", other)),
    }
}

fn repository_id(service: &AppService, args: &Args) -> Result<i64, String> {
    let selector = args
        .positional
        .first()
        .ok_or("this command needs a repository")?;
    Ok(service
        .resolve_repository(selector)
        .map_err(|error| error.to_string())?
        .id)
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let encoded = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    println!("{}", encoded);
    Ok(())
}
