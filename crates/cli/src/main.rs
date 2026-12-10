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
    watch: bool,
    watch_interval_ms: u64,
    db: PathBuf,
    branch: Option<String>,
    author: Option<String>,
    since: Option<String>,
    until: Option<String>,
    baseline: Option<PathBuf>,
    write_baseline: Option<PathBuf>,
    fail_on: Option<String>,
    min_score: Option<u32>,
    max_findings: Option<u32>,
    what: Option<String>,
    format: Option<String>,
    out: Option<PathBuf>,
    graph: bool,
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
            watch: false,
            watch_interval_ms: 1000,
            db: default_database_path(),
            branch: None,
            author: None,
            since: None,
            until: None,
            baseline: None,
            write_baseline: None,
            fail_on: None,
            min_score: None,
            max_findings: None,
            what: None,
            format: None,
            out: None,
            graph: false,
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
            "--watch" => args.watch = true,
            "--watch-interval" => {
                args.watch_interval_ms = iterator
                    .next()
                    .ok_or("--watch-interval needs a number")?
                    .parse()
                    .map_err(|_| "--watch-interval must be a number")?;
            }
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
            "--branch" => {
                args.branch = Some(iterator.next().ok_or("--branch needs a name")?);
            }
            "--author" => {
                args.author = Some(iterator.next().ok_or("--author needs a pattern")?);
            }
            "--since" => {
                args.since = Some(iterator.next().ok_or("--since needs a date")?);
            }
            "--until" => {
                args.until = Some(iterator.next().ok_or("--until needs a date")?);
            }
            "--baseline" => {
                args.baseline = Some(PathBuf::from(
                    iterator.next().ok_or("--baseline needs a file")?,
                ));
            }
            "--write-baseline" => {
                args.write_baseline = Some(PathBuf::from(
                    iterator.next().ok_or("--write-baseline needs a file")?,
                ));
            }
            "--fail-on" => {
                args.fail_on = Some(iterator.next().ok_or("--fail-on needs a mode")?);
            }
            "--min-score" => {
                args.min_score = Some(
                    iterator
                        .next()
                        .ok_or("--min-score needs a number")?
                        .parse()
                        .map_err(|_| "--min-score must be a number")?,
                );
            }
            "--max-findings" => {
                args.max_findings = Some(
                    iterator
                        .next()
                        .ok_or("--max-findings needs a number")?
                        .parse()
                        .map_err(|_| "--max-findings must be a number")?,
                );
            }
            "--what" => {
                args.what = Some(iterator.next().ok_or("--what needs a report kind")?);
            }
            "--format" => {
                args.format = Some(iterator.next().ok_or("--format needs a format")?);
            }
            "--out" => {
                args.out = Some(PathBuf::from(iterator.next().ok_or("--out needs a file")?));
            }
            "--graph" => args.graph = true,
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
    println!("  remove-sim <repo> <path>...  what deleting files would break");
    println!("  rename-sim <repo> <old> <new>  imports a rename would require");
    println!("  commit-diff <repo> <base> <head>  files and graph changes between commits");
    println!("  ownership <repo>          per file contributors and bus factor");
    println!("  check <repo>              quality gate against a baseline (exit 1 on drift)");
    println!("  sql <repo> <query>        run one read-only SELECT");
    println!("  export <repo>             export a report (--what, --format, --out)");
    println!("  workspaces                list workspace groups");
    println!("  history <repo>            stored dependency time-lapse");
    println!("  history-build <repo>      rebuild the time-lapse from git");
    println!("  quality <repo>            quality findings and score");
    println!(
        "  architecture-check <repo> evaluate .codecursor/architecture.toml (exit 1 on errors)"
    );
    println!("  change-impact <repo> [base] [target]  impact of pending or range changes");
    println!("  coverage-import <repo> <report>      import LCOV or Cobertura line coverage");
    println!("  investigate <repo> <trace-file>   investigate a stack trace against the index");
    println!("  flow <repo> [path]        supported API endpoints and client references");
    println!("  drift <repo> [from] [to]  compare two stored time-lapse frames");
    println!("  archaeology <repo> <path>  commit history, churn and co-changes of a file");
    println!("  tests <repo>              discovered test files, cases and source mappings");
    println!("  bench <repo>              time each intelligence service on this repository");
    println!("  runtime <sub> <repo> ...  runtime: import <file> | datasets | trace <ds> <trace> | graph <ds> | performance <ds> | compare <ds> <ds>");
    println!("  git <repo>                commits, hotspots and co-changes");
    println!("  ask <repo> <question>     grounded assistant answer");
    println!("  rules                     list the quality rules");
    println!("  version                   print the version");
    println!();
    println!("FLAGS");
    println!("  --db <path>               database file (default: %LOCALAPPDATA%/CodeCursor/codecursor.db)");
    println!("  --json                    print machine readable JSON");
    println!("  --no-git                  skip git history while indexing");
    println!("  --watch                   keep watching for changes and re-index");
    println!("  --watch-interval <ms>    polling interval in ms for --watch (default 1000)");
    println!("  --max-commits <n>         commit walk limit while indexing (default 200)");
    println!("  --branch <name>           read git history from this branch or revision");
    println!("  --author <pattern>        only commits by this author (name or email)");
    println!("  --since <date>            only commits after this date");
    println!("  --until <date>            only commits before this date");
    println!("  --depth <n>               impact analysis depth (default 4)");
    println!("  --limit <n>               result limit (default 20)");
    println!("  --graph                   include import and edge deltas in commit-diff");
    println!("  --baseline <file>         check against this baseline JSON");
    println!("  --write-baseline <file>   store the current index as the baseline");
    println!("  --fail-on <mode>          check failure mode: drift, new, score, any");
    println!("  --min-score <n>           fail when the health score is below n");
    println!("  --max-findings <n>        fail when there are more than n findings");
    println!("  --what <kind>             export kind: snapshot, findings, time-lapse");
    println!("  --format <format>         export format: json, csv, markdown");
    println!("  --out <file>              write the export to a file instead of stdout");
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {}", error);
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args = parse_args()?;
    let service = AppService::open(&args.db).map_err(|error| error.to_string())?;
    match args.command.as_str() {
        "version" | "--version" => {
            println!("codecursor {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
        }
        "repos" => {
            let repositories = service.repositories().map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&repositories);
            }
            if repositories.is_empty() {
                println!("no repositories registered; run: codecursor index <path>");
                return Ok(ExitCode::SUCCESS);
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
            Ok(ExitCode::SUCCESS)
        }
        "index" => {
            let target = args.positional.first().ok_or("index needs a folder path")?;
            let mut options = IndexOptions {
                include_git: !args.no_git,
                git_max_commits: args.max_commits,
                git_filter: codecursor_indexer::GitFilter {
                    branch: args.branch.clone(),
                    author: args.author.clone(),
                    since: args.since.clone(),
                    until: args.until.clone(),
                },
                watch: args.watch,
                watch_interval_ms: args.watch_interval_ms,
                ..IndexOptions::default()
            };
            let record = service
                .resolve_repository(target)
                .map_err(|error| error.to_string())?;
            service
                .apply_repository_settings(record.id, &mut options)
                .map_err(|error| error.to_string())?;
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
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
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
                return Ok(ExitCode::SUCCESS);
            }
            for hit in &outcome.hits {
                println!("  {:<7} {:<45} {}", hit.kind, hit.path, hit.name);
            }
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
        }
        "history" => {
            let id = repository_id(&service, &args)?;
            let view = service.history(id).map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            if view.frames.is_empty() {
                println!(
                    "no time-lapse stored: {}",
                    view.availability
                        .reason
                        .as_deref()
                        .unwrap_or("run: codecursor history-build <repo>")
                );
                return Ok(ExitCode::SUCCESS);
            }
            println!(
                "{} frames from {} commits | files now={} edges now={} skipped={}",
                view.frames.len(),
                view.availability.commits,
                view.frames
                    .last()
                    .map(|frame| frame.node_count)
                    .unwrap_or(0),
                view.frames
                    .last()
                    .map(|frame| frame.edge_count)
                    .unwrap_or(0),
                view.skipped.len()
            );
            for frame in view.frames.iter().take(args.limit) {
                println!(
                    "  #{:<2} {} {} files={} edges={} cycles={} health={}",
                    frame.ordinal,
                    &frame.commit_sha[..frame.commit_sha.len().min(7)],
                    frame.summary,
                    frame.node_count,
                    frame.edge_count,
                    frame.cycle_count,
                    frame.health
                );
            }
            for skip in &view.skipped {
                println!(
                    "  skipped {}: {}",
                    &skip.commit_sha[..skip.commit_sha.len().min(7)],
                    skip.reason
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "history-build" => {
            let id = repository_id(&service, &args)?;
            let mut last_stage = String::new();
            let view = service
                .build_history_on(
                    id,
                    args.branch.as_deref(),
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
                return print_json(&view);
            }
            println!(
                "built {} frames from {} commits ({} skipped)",
                view.frames.len(),
                view.availability.commits,
                view.skipped.len()
            );
            Ok(ExitCode::SUCCESS)
        }
        "architecture-check" => {
            let id = repository_id(&service, &args)?;
            let view = service
                .architecture_check(id)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "architecture compliance {:.1}% | {} rules ({} evaluated) | {} violations ({} errors, {} warnings, {} infos)",
                view.report.compliance,
                view.report.total_rules,
                view.report.evaluated_rules,
                view.report.violations.len(),
                view.report.counts.errors,
                view.report.counts.warnings,
                view.report.counts.infos
            );
            println!(
                "  graph: {} files, {} edges, {} external dependencies",
                view.files, view.edges, view.external
            );
            for violation in &view.report.violations {
                println!(
                    "  [{}] {} {} -> {} : {}",
                    violation.severity,
                    violation.rule_id,
                    violation.source,
                    violation.target,
                    violation.message
                );
                if !violation.path.is_empty() {
                    println!("      path: {}", violation.path.join(" -> "));
                }
            }
            if view.report.passing() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(1))
            }
        }
        "change-impact" => {
            let id = repository_id(&service, &args)?;
            let first = args.positional.get(1).map(String::as_str);
            let second = args.positional.get(2).map(String::as_str);
            let staged = first == Some("staged");
            let (base, target) = if staged {
                (None, None)
            } else {
                (first, second)
            };
            let view = service
                .change_radar(id, base, target, staged, 3, None)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{}: {} impact ({}) | {} changed | direct {} indirect {} total {}",
                view.repository,
                view.classification,
                view.scope,
                view.changed.len(),
                view.direct,
                view.indirect,
                view.affected_total
            );
            for factor in &view.factors {
                println!(
                    "  {:<24} {:>6}  {}",
                    factor.label, factor.value, factor.detail
                );
            }
            for violation in &view.violations {
                println!(
                    "  violation [{}] {}: {}",
                    violation.severity, violation.rule_id, violation.message
                );
            }
            for test in &view.tests {
                println!(
                    "  test [{}] {} - {}",
                    test.confidence, test.path, test.reason
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "coverage-import" => {
            let id = repository_id(&service, &args)?;
            let path = args
                .positional
                .get(1)
                .ok_or("coverage-import needs a coverage report path")?;
            let report = service
                .import_coverage(id, std::path::Path::new(path))
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&report);
            }
            println!(
                "{} coverage: {} files, {}/{} lines covered ({:.1}%)",
                report.format,
                report.files.len(),
                report.lines_hit,
                report.lines_total,
                report.rate() * 100.0
            );
            Ok(ExitCode::SUCCESS)
        }
        "archaeology" => {
            let id = repository_id(&service, &args)?;
            let path = args
                .positional
                .get(1)
                .ok_or("archaeology needs a file path")?;
            let view = service
                .archaeology(id, path)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{}: {} | {} commits, +{} -{}, last {}",
                view.repository,
                view.path,
                view.commits,
                view.insertions,
                view.deletions,
                view.last_committed_at.as_deref().unwrap_or("-")
            );
            if let Some(introduced) = &view.introduction {
                let short: String = introduced.sha.chars().take(7).collect();
                println!(
                    "  introduced {} {} {}",
                    short, introduced.committed_at, introduced.summary
                );
            }
            for commit in &view.history {
                let short: String = commit.sha.chars().take(7).collect();
                println!(
                    "  {} {} [{} +{} -{}] {}",
                    short,
                    commit.committed_at,
                    commit.change_type,
                    commit.insertions,
                    commit.deletions,
                    commit.summary
                );
            }
            for contributor in &view.contributors {
                println!(
                    "  contributor {} {} commits ({:.0}%)",
                    contributor.author,
                    contributor.commits,
                    contributor.share * 100.0
                );
            }
            for pair in &view.co_changes {
                println!(
                    "  co-change {} + {} ({}x)",
                    pair.left, pair.right, pair.commits
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "drift" => {
            let id = repository_id(&service, &args)?;
            let from = args.positional.get(1).and_then(|value| value.parse().ok());
            let to = args.positional.get(2).and_then(|value| value.parse().ok());
            let view = service
                .drift(id, from, to)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{}: {} frame(s), policy {}",
                view.repository,
                view.frames.len(),
                if view.policy_evaluated {
                    "evaluated"
                } else {
                    "not configured"
                }
            );
            for frame in &view.frames {
                let short: String = frame.commit_sha.chars().take(7).collect();
                println!(
                    "  #{:<3} {} files={} edges={} cycles={} health={}{}",
                    frame.ordinal,
                    short,
                    frame.files,
                    frame.edges,
                    frame.cycles,
                    frame.health,
                    frame
                        .compliance
                        .map(|value| format!(" compliance={value:.1}%"))
                        .unwrap_or_default()
                );
            }
            if let Some(comparison) = &view.comparison {
                println!(
                    "  #{} -> #{}: files {:+} edges {:+} cycles {:+} health {:+}",
                    comparison.from,
                    comparison.to,
                    comparison.files_delta,
                    comparison.edges_delta,
                    comparison.cycles_delta,
                    comparison.health_delta
                );
                println!(
                    "  edges +{} -{} | new cycles {} | removed cycles {} | new violations {} | resolved {}",
                    comparison.edges_added,
                    comparison.edges_removed,
                    comparison.new_cycle_total,
                    comparison.removed_cycle_total,
                    comparison.new_violation_total,
                    comparison.resolved_violation_total
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "runtime" => {
            use codecursor_app::runtime::DuplicatePolicy;
            use codecursor_app::{PerformanceFilter, RuntimeGraphFilter};

            let sub = args.positional.first().map(String::as_str).ok_or(
                "runtime needs a subcommand: import, datasets, trace, graph, performance, compare",
            )?;
            let selector = args.positional.get(1).ok_or("runtime needs a repository")?;
            let id = service
                .resolve_repository(selector)
                .map_err(|error| error.to_string())?
                .id;
            let dataset_id = |index: usize| -> Result<i64, String> {
                args.positional
                    .get(index)
                    .ok_or_else(|| "this subcommand needs a dataset id".to_string())?
                    .parse()
                    .map_err(|_| "the dataset id must be a number".to_string())
            };
            match sub {
                "import" => {
                    let path = args
                        .positional
                        .get(2)
                        .ok_or("runtime import needs a traces file")?;
                    let view = service
                        .import_runtime_traces(
                            id,
                            std::path::Path::new(path),
                            None,
                            DuplicatePolicy::Skip,
                        )
                        .map_err(|error| error.to_string())?;
                    if args.json {
                        return print_json(&view);
                    }
                    if view.skipped {
                        println!(
                            "identical content is already stored as dataset #{}",
                            view.duplicate_of.unwrap_or(0)
                        );
                    } else {
                        println!(
                            "dataset #{} `{}`: {} traces, {} spans, {} ({} rejected)",
                            view.dataset.id,
                            view.dataset.name,
                            view.dataset.trace_count,
                            view.dataset.span_count,
                            view.dataset.status,
                            view.rejected
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                "datasets" => {
                    let list = service
                        .runtime_datasets(id)
                        .map_err(|error| error.to_string())?;
                    if args.json {
                        return print_json(&list);
                    }
                    for entry in &list {
                        println!(
                            "#{:<4} {:<24} {:<8} {:>7} traces {:>8} spans  {}  {}",
                            entry.id,
                            entry.name,
                            entry.status,
                            entry.trace_count,
                            entry.span_count,
                            entry.imported_at,
                            entry.source_revision.as_deref().unwrap_or("-")
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                "trace" => {
                    let dataset = dataset_id(2)?;
                    let trace_id = args
                        .positional
                        .get(3)
                        .ok_or("runtime trace needs a trace id")?;
                    let view = service
                        .runtime_trace(dataset, trace_id)
                        .map_err(|error| error.to_string())?
                        .ok_or("no such trace in this dataset")?;
                    if args.json {
                        return print_json(&view);
                    }
                    println!(
                        "trace {} in dataset #{}: {} spans, {} ns, status {}",
                        view.trace.trace_id,
                        dataset,
                        view.spans.len(),
                        view.trace.duration,
                        view.trace.status
                    );
                    for span in &view.spans {
                        println!(
                            "  {:<16} {:<30} {:>10} ns  {}  {}",
                            span.span_id,
                            span.name,
                            span.duration,
                            span.service.as_deref().unwrap_or("-"),
                            span.status_code
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                "graph" => {
                    let dataset = dataset_id(2)?;
                    let view = service
                        .query_runtime_graph(id, dataset, &RuntimeGraphFilter::default())
                        .map_err(|error| error.to_string())?;
                    if args.json {
                        return print_json(&view);
                    }
                    println!(
                        "{} nodes, {} edges | both {} observed-only {} static-only {} unresolved {}",
                        view.nodes.len(),
                        view.edges.len(),
                        view.summary.both,
                        view.summary.observed_only,
                        view.summary.static_only,
                        view.summary.unresolved
                    );
                    for edge in view.edges.iter().take(args.limit) {
                        println!(
                            "  {:<8} {} -> {} ({}x)",
                            edge.kind, edge.source, edge.target, edge.observations
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                "performance" => {
                    let dataset = dataset_id(2)?;
                    let view = service
                        .query_runtime_performance(dataset, &PerformanceFilter::default())
                        .map_err(|error| error.to_string())?;
                    if args.json {
                        return print_json(&view);
                    }
                    println!(
                        "{} spans, {} traces, {} services, {} errors, median {} ns",
                        view.spans, view.traces, view.services, view.error_spans, view.median_ns
                    );
                    for operation in view.operations.iter().take(args.limit) {
                        println!(
                            "  {:<30} {:<16} n={:<6} median={:<10} p95={:<10} errors={}",
                            operation.operation,
                            operation.service.as_deref().unwrap_or("-"),
                            operation.samples,
                            operation.median_ns,
                            operation.p95_ns,
                            operation.error_rate
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                "compare" => {
                    let baseline = dataset_id(2)?;
                    let candidate: i64 = args
                        .positional
                        .get(3)
                        .ok_or("runtime compare needs a candidate dataset id")?
                        .parse()
                        .map_err(|_| "the dataset id must be a number".to_string())?;
                    let view = service
                        .compare_runtime_behaviour(id, baseline, candidate, 20)
                        .map_err(|error| error.to_string())?;
                    if args.json {
                        return print_json(&view);
                    }
                    println!(
                        "comparable {} | latency up {} down {} | errors up {} | new {} gone {} | insufficient {}",
                        view.compatibility.comparable,
                        view.summary.latency_increased,
                        view.summary.latency_decreased,
                        view.summary.error_rate_increased,
                        view.summary.newly_observed,
                        view.summary.no_longer_observed,
                        view.summary.insufficient
                    );
                    for operation in view
                        .operations
                        .iter()
                        .filter(|entry| entry.classification != "UNCHANGED")
                        .take(args.limit)
                    {
                        println!(
                            "  {:<20} {:<30} median {} -> {} ns  errors {:.2} -> {:.2}",
                            operation.classification,
                            operation.operation,
                            operation.baseline_median_ns,
                            operation.candidate_median_ns,
                            operation.baseline_error_rate,
                            operation.candidate_error_rate
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                other => Err(format!("unknown runtime subcommand: {other}")),
            }
        }
        "bench" => {
            let id = repository_id(&service, &args)?;
            println!("timings (single run, milliseconds):");
            let start = std::time::Instant::now();
            service.overview(id).map_err(|error| error.to_string())?;
            report_timing("overview", start);
            let start = std::time::Instant::now();
            service.quality(id).map_err(|error| error.to_string())?;
            report_timing("quality", start);
            let start = std::time::Instant::now();
            if service.architecture_check(id).is_ok() {
                report_timing("architecture-check", start);
            } else {
                println!("  {:<22} skipped (no valid policy)", "architecture-check");
            }
            let start = std::time::Instant::now();
            service
                .change_radar(id, None, None, false, 3, None)
                .map_err(|error| error.to_string())?;
            report_timing("change-radar", start);
            let start = std::time::Instant::now();
            service.flow(id, None).map_err(|error| error.to_string())?;
            report_timing("data-flow", start);
            let start = std::time::Instant::now();
            service
                .drift(id, None, None)
                .map_err(|error| error.to_string())?;
            report_timing("drift", start);
            let start = std::time::Instant::now();
            service
                .test_intelligence(id)
                .map_err(|error| error.to_string())?;
            report_timing("test-intelligence", start);
            let start = std::time::Instant::now();
            service
                .relationships(id, None, None, None, 1000)
                .map_err(|error| error.to_string())?;
            report_timing("relationships", start);
            let start = std::time::Instant::now();
            service
                .context_bundle(id, "benchmark", 20)
                .map_err(|error| error.to_string())?;
            report_timing("assistant-context", start);
            Ok(ExitCode::SUCCESS)
        }
        "tests" => {
            let id = repository_id(&service, &args)?;
            let view = service
                .test_intelligence(id)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{}: {} test file(s), {} case(s), {} mapped, {} unmapped",
                view.repository,
                view.test_files.len(),
                view.cases,
                view.mapped,
                view.unmapped
            );
            for framework in &view.frameworks {
                println!("  framework {} {}", framework.0, framework.1);
            }
            for test in &view.test_files {
                println!(
                    "  {} [{}] {} case(s)",
                    test.path,
                    test.framework,
                    test.cases.len()
                );
                for source in &test.mapped_sources {
                    println!("      -> {} ({})", source.path, source.confidence);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "flow" => {
            let id = repository_id(&service, &args)?;
            let view = service
                .flow(id, args.positional.get(1).map(String::as_str))
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{}: {} file(s) scanned, {} endpoint(s), {} client reference(s)",
                view.repository,
                view.files_scanned,
                view.endpoints.len(),
                view.clients.len()
            );
            for endpoint in &view.endpoints {
                println!(
                    "  endpoint {:<6} {:<32} {}:{} [{}] handler={}",
                    endpoint.method,
                    endpoint.route,
                    endpoint.path,
                    endpoint.line,
                    endpoint.framework,
                    endpoint.handler.as_deref().unwrap_or("-")
                );
            }
            for client in &view.clients {
                println!(
                    "  client   {:<6} {:<32} {}:{} -> {}",
                    client.method,
                    client.target,
                    client.path,
                    client.line,
                    client.matched_endpoint.as_deref().unwrap_or("unlinked")
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "investigate" => {
            let id = repository_id(&service, &args)?;
            let path = args
                .positional
                .get(1)
                .ok_or("investigate needs a trace file")?;
            let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
            if metadata.len() as usize > codecursor_app::incident::MAX_TRACE_BYTES {
                return Err("the trace file is too large".to_string());
            }
            let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
            let view = service
                .investigate(id, &text)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            if let Some(error) = &view.error {
                println!("error: {error}");
            }
            println!(
                "{}: {} frame(s), {} resolved, {} ambiguous, {} unresolved",
                view.repository,
                view.frames.len(),
                view.resolved,
                view.ambiguous,
                view.unresolved
            );
            for entry in &view.frames {
                println!(
                    "  [{}] {} {}:{} {}",
                    entry.status,
                    entry.frame.language,
                    entry.file.as_deref().unwrap_or(&entry.frame.raw),
                    entry
                        .frame
                        .line
                        .map(|line| line.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    entry.symbol.as_deref().unwrap_or("")
                );
                for item in &entry.evidence {
                    println!("      {} {}", item.category, item.statement);
                }
            }
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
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
            Ok(ExitCode::SUCCESS)
        }
        "remove-sim" => {
            let id = repository_id(&service, &args)?;
            let paths: Vec<String> = args.positional[1..].to_vec();
            if paths.is_empty() {
                return Err("remove-sim needs at least one file path".to_string());
            }
            if paths.len() == 1 {
                let report = service
                    .simulate_removal(id, &paths[0])
                    .map_err(|error| error.to_string())?;
                if args.json {
                    return print_json(&report);
                }
                println!(
                    "deleting {} would break {} edges and orphan {} files",
                    report.path,
                    report.broken_edges,
                    report.orphaned.len()
                );
                println!(
                    "  direct dependents={} transitive={} cycles affected={}",
                    report.direct_dependents.len(),
                    report.transitive_dependents.len(),
                    report.cycles_affected
                );
                println!(
                    "  remaining nodes={} edges={}",
                    report.remaining_nodes, report.remaining_edges
                );
                for file in &report.orphaned {
                    println!("  orphaned: {}", file);
                }
            } else {
                let report = service
                    .simulate_removal_many(id, &paths)
                    .map_err(|error| error.to_string())?;
                if args.json {
                    return print_json(&report);
                }
                println!(
                    "deleting {} files would break {} edges and orphan {} files",
                    report.removed.len(),
                    report.broken_edges.len(),
                    report.orphaned.len()
                );
                println!(
                    "  transitive dependents={} cycles affected={}",
                    report.transitive_dependents.len(),
                    report.cycles_affected
                );
                println!(
                    "  remaining nodes={} edges={}",
                    report.remaining_nodes, report.remaining_edges
                );
                for edge in &report.broken_edges {
                    println!(
                        "  broken: {} -> {} (line {})",
                        edge.from, edge.to, edge.line
                    );
                }
                for file in &report.orphaned {
                    println!("  orphaned: {}", file);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "rename-sim" => {
            let id = repository_id(&service, &args)?;
            let old = args
                .positional
                .get(1)
                .ok_or("rename-sim needs the current path")?;
            let new = args
                .positional
                .get(2)
                .ok_or("rename-sim needs the new path")?;
            let report = service
                .simulate_rename(id, old, new)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&report);
            }
            println!(
                "renaming {} to {} would affect {} import(s), {} dependent(s), {} cycle(s)",
                report.old_path,
                report.new_path,
                report.broken_if_unchanged,
                report.dependents.len(),
                report.cycles_affected
            );
            for reference in &report.references {
                match &reference.proposed_specifier {
                    Some(proposed) => println!(
                        "  {}:{} {} -> {}",
                        reference.importer, reference.line, reference.specifier, proposed
                    ),
                    None => println!(
                        "  {}:{} {} ({})",
                        reference.importer,
                        reference.line,
                        reference.specifier,
                        reference.reason.as_deref().unwrap_or("manual update")
                    ),
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "commit-diff" => {
            let id = repository_id(&service, &args)?;
            let base = args
                .positional
                .get(1)
                .ok_or("commit-diff needs a base revision")?;
            let head = args
                .positional
                .get(2)
                .ok_or("commit-diff needs a head revision")?;
            let diff = service
                .commit_diff(id, base, head, args.graph)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&diff);
            }
            println!(
                "{}..{}: {} file(s) changed",
                &diff.base[..diff.base.len().min(8)],
                &diff.head[..diff.head.len().min(8)],
                diff.files.len()
            );
            for file in &diff.files {
                println!("  {:<10} {}", file.change_type, file.path);
            }
            if let Some(graph) = &diff.graph {
                println!(
                    "  imports +{} -{} | edges +{} -{} | files {} -> {}, edges {} -> {}",
                    graph.imports_added.len(),
                    graph.imports_removed.len(),
                    graph.edges_added.len(),
                    graph.edges_removed.len(),
                    graph.nodes_base,
                    graph.nodes_head,
                    graph.edges_base,
                    graph.edges_head
                );
                for import in &graph.imports_added {
                    println!(
                        "  + import {} {}:{}",
                        import.path, import.specifier, import.line
                    );
                }
                for import in &graph.imports_removed {
                    println!(
                        "  - import {} {}:{}",
                        import.path, import.specifier, import.line
                    );
                }
                for edge in &graph.edges_added {
                    println!("  + edge {} -> {}", edge.source, edge.target);
                }
                for edge in &graph.edges_removed {
                    println!("  - edge {} -> {}", edge.source, edge.target);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "ownership" => {
            let id = repository_id(&service, &args)?;
            let view = service
                .ownership(id, args.limit)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&view);
            }
            println!(
                "{}: bus factor {} across {} contributor(s), {} risky file(s)",
                view.repository.name,
                view.bus_factor,
                view.contributors,
                view.risky_files.len()
            );
            for file in &view.files {
                println!(
                    "  {:<50} commits={} owners={} bus={} top={} {:.0}% dependents={}{}",
                    file.path,
                    file.commits,
                    file.authors.len(),
                    file.bus_factor,
                    file.top_author.as_deref().unwrap_or("-"),
                    file.top_share * 100.0,
                    file.dependents,
                    if file.risk { " RISK" } else { "" }
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "check" => {
            let id = repository_id(&service, &args)?;
            if let Some(path) = &args.write_baseline {
                let baseline = service
                    .create_check_baseline(id)
                    .map_err(|error| error.to_string())?;
                codecursor_app::check::write_baseline(path, &baseline)
                    .map_err(|error| error.to_string())?;
                println!("baseline written to {} and stored", path.display());
            }
            let baseline = match &args.baseline {
                Some(path) => Some(
                    codecursor_app::check::read_baseline(path)
                        .map_err(|error| error.to_string())?,
                ),
                None => service
                    .stored_check_baseline(id)
                    .map_err(|error| error.to_string())?,
            };
            let policy = codecursor_app::check::CheckPolicy {
                fail_on: args.fail_on.clone().unwrap_or_else(|| "drift".to_string()),
                min_score: args.min_score,
                max_findings: args.max_findings,
            };
            if codecursor_app::check::FailOn::from_str(&policy.fail_on).is_none() {
                return Err(format!(
                    "unknown --fail-on {} (use drift, new, score or any)",
                    policy.fail_on
                ));
            }
            let report = service
                .check(id, baseline.as_ref(), &policy)
                .map_err(|error| error.to_string())?;
            if args.json {
                let _ = print_json(&report)?;
            } else {
                println!(
                    "score {} (grade {}) | {} weighted | baseline {}",
                    report.health.score,
                    report.health.grade,
                    report.health.weighted,
                    report
                        .baseline
                        .as_ref()
                        .map(|baseline| baseline.score.to_string())
                        .unwrap_or_else(|| "none".to_string())
                );
                if report.baseline.is_some() {
                    println!(
                        "  new={} resolved={} score delta={}",
                        report.new_findings.len(),
                        report.resolved_findings,
                        report.score_delta
                    );
                }
                for reason in &report.reasons {
                    println!("  FAIL: {}", reason);
                }
                if report.passed {
                    println!("  check passed");
                }
            }
            Ok(if report.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        "sql" => {
            let _id = repository_id(&service, &args)?;
            let query = args.positional[1..].join(" ");
            if query.trim().is_empty() {
                return Err("sql needs a query".to_string());
            }
            let result = service
                .run_readonly_sql(&query, args.limit)
                .map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&result);
            }
            println!("{}", result.columns.join(" | "));
            for row in &result.rows {
                let cells: Vec<String> = row.iter().map(display_json).collect();
                println!("{}", cells.join(" | "));
            }
            if result.truncated {
                println!("(truncated at {} rows)", args.limit);
            }
            Ok(ExitCode::SUCCESS)
        }
        "export" => {
            let id = repository_id(&service, &args)?;
            let kind = codecursor_app::export::ExportKind::from_str(
                args.what.as_deref().unwrap_or("snapshot"),
            )
            .ok_or_else(|| "--what must be snapshot, findings or time-lapse".to_string())?;
            let format = codecursor_app::export::ExportFormat::from_str(
                args.format.as_deref().unwrap_or("json"),
            )
            .ok_or_else(|| "--format must be json, csv or markdown".to_string())?;
            let content = service
                .export_report(id, kind, format)
                .map_err(|error| error.to_string())?;
            match &args.out {
                Some(path) => {
                    std::fs::write(path, &content)
                        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
                    println!("wrote {}", path.display());
                }
                None => print!("{}", content),
            }
            Ok(ExitCode::SUCCESS)
        }
        "workspaces" => {
            let list = service.workspaces().map_err(|error| error.to_string())?;
            if args.json {
                return print_json(&list);
            }
            if list.is_empty() {
                println!("no workspaces; create one in the desktop settings");
                return Ok(ExitCode::SUCCESS);
            }
            for workspace in list {
                println!(
                    "[{}] {} ({} repositories) {}",
                    workspace.id,
                    workspace.name,
                    workspace.repository_ids.len(),
                    workspace.description
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!("unknown command: {} (try --help)", other)),
    }
}

/// Prints how long an operation took. The harness never asserts a threshold:
/// it reports what was measured on this machine and repository.
fn report_timing(name: &str, start: std::time::Instant) {
    println!("  {:<22} {} ms", name, start.elapsed().as_millis());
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

fn print_json<T: serde::Serialize>(value: &T) -> Result<ExitCode, String> {
    let encoded = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    println!("{}", encoded);
    Ok(ExitCode::SUCCESS)
}

fn display_json(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
