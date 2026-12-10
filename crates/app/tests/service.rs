use std::path::Path;
use std::process::Command;

use codecursor_ai::AiConfig;
use codecursor_app::AppService;
use codecursor_indexer::IndexOptions;
use codecursor_scanner::CancellationToken;
use codecursor_storage::types::FileFilter;
use tempfile::TempDir;

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("directory");
    }
    std::fs::write(path, contents).expect("file written");
}

fn git(root: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .env("GIT_TERMINAL_PROMPT", "0")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {:?} failed", arguments);
}

fn fixture() -> TempDir {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    write(
        root,
        "src/a.ts",
        "import { b } from \"./b\";\nexport function a() {\n  return b();\n}\n",
    );
    write(
        root,
        "src/b.ts",
        "import { a } from \"./a\";\nexport function b() {\n  return a;\n}\n",
    );
    write(
        root,
        "src/orphan.ts",
        "export function lonely() {\n  return 0;\n}\n",
    );
    write(root, "README.md", "# Service demo\n");
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.com",
            "commit",
            "-q",
            "-m",
            "Initial commit",
        ],
    );
    temp
}

fn indexed() -> (TempDir, AppService, i64) {
    let temp = fixture();
    let service = AppService::in_memory().expect("service");
    let record = service.add_repository(temp.path()).expect("register");
    let options = IndexOptions {
        git_max_commits: 10,
        ..IndexOptions::default()
    };
    service
        .index(temp.path(), &options, &CancellationToken::new(), |_| {})
        .expect("indexed");
    (temp, service, record.id)
}

#[test]
fn exposes_overview_architecture_and_files() {
    let (_temp, service, repository_id) = indexed();
    let overview = service.overview(repository_id).expect("overview");
    assert_eq!(overview.repository.counts.files, 4);
    assert_eq!(overview.repository.cycles, 1);
    assert_eq!(overview.graph.cycles, 1);
    assert!(overview.health.score <= 100);
    assert!("ABCDF".contains(overview.health.grade.chars().next().unwrap()));
    assert!(!overview.recent_runs.is_empty());

    let architecture = service
        .architecture(repository_id, 100)
        .expect("architecture");
    assert_eq!(architecture.snapshot.nodes.len(), 4);
    assert_eq!(architecture.cycles.len(), 1);
    assert!(architecture.nodes.iter().any(|node| node.cycle_member));

    let detail = service
        .file_detail(repository_id, "src/a.ts", 3)
        .expect("detail");
    assert_eq!(detail.file.path, "src/a.ts");
    assert!(detail.symbols.iter().any(|symbol| symbol.name == "a"));
    assert!(detail.dependents.contains(&"src/b.ts".to_string()));
    assert!(detail.dependencies.contains(&"src/b.ts".to_string()));
    assert!(detail.impact.total_affected >= 1);

    let impact = service
        .impact(repository_id, "src/a.ts", 6)
        .expect("impact");
    assert!(impact
        .transitive_dependents
        .contains(&"src/b.ts".to_string()));
    assert!(service.impact(repository_id, "src/missing.ts", 3).is_err());

    let python = service
        .files(
            repository_id,
            &FileFilter::new().with_language("typescript"),
        )
        .expect("files");
    assert_eq!(python.len(), 3);
}

#[test]
fn exposes_search_quality_and_git() {
    let (_temp, service, repository_id) = indexed();

    let outcome = service
        .search(repository_id, "kind:symbol lonely", 10)
        .expect("search");
    assert_eq!(outcome.total, 1);
    assert_eq!(outcome.hits[0].name, "lonely");

    let suggestions = service.suggest(repository_id, "lon", 5).expect("suggest");
    assert_eq!(suggestions, vec!["lonely".to_string()]);

    let quality = service.quality(repository_id).expect("quality");
    assert_eq!(quality.rules.len(), 12);
    assert!(quality
        .findings
        .iter()
        .any(|finding| finding.rule_id == "dependency-cycle"));

    let git = service.git(repository_id, 10).expect("git");
    assert!(git.total_commits >= 1);
    assert!(git.repository.is_repository);
    assert!(!git.hot_files.is_empty());
    assert_eq!(git.commits.len() as u32, git.total_commits.min(10));
}

#[test]
fn answers_questions_offline_and_persists_settings() {
    let (_temp, service, repository_id) = indexed();

    let config = service.ai_config().expect("config");
    assert!(!config.enabled);

    let answer = service
        .ask(repository_id, "are there dependency cycles?", 20)
        .expect("answer");
    assert!(answer.fallback);
    assert!(answer.provider.is_none());
    assert!(answer.text.contains("src/a.ts"));
    assert!(answer.sources.iter().any(|source| source == "src/a.ts"));

    let overview_answer = service
        .ask(repository_id, "what is in this repository?", 20)
        .expect("answer");
    assert!(overview_answer.text.contains("4 indexed files"));

    let mut updated = AiConfig::ollama();
    updated.model = "llama3.2".to_string();
    service.save_ai_config(&updated).expect("saved");
    let stored = service.ai_config().expect("stored");
    assert!(stored.enabled);
    assert_eq!(stored.model, "llama3.2");

    let mut invalid = AiConfig::ollama();
    invalid.base_url = String::new();
    assert!(service.save_ai_config(&invalid).is_err());
}

#[test]
fn resolves_repositories_and_reports_empty_indexes() {
    let temp = fixture();
    let service = AppService::in_memory().expect("service");
    let record = service.add_repository(temp.path()).expect("register");
    assert_eq!(
        record.name,
        temp.path().file_name().unwrap().to_string_lossy()
    );

    let by_path = service
        .resolve_repository(&temp.path().display().to_string())
        .expect("by path");
    assert_eq!(by_path.id, record.id);
    let by_name = service.resolve_repository(&record.name).expect("by name");
    assert_eq!(by_name.id, record.id);
    assert!(service.resolve_repository("no-such-repo").is_err());

    let overview = service.overview(record.id).expect("overview");
    assert_eq!(overview.repository.counts.files, 0);
    assert_eq!(overview.health.score, 100);
    assert_eq!(overview.health.grade, "A");
    assert_eq!(overview.health.weighted, 0);
    assert!(service.latest_run(record.id).expect("run").is_none());

    service.remove_repository(record.id).expect("removed");
    assert!(service.repositories().expect("list").is_empty());
}
fn commit(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.com",
            "commit",
            "-q",
            "-m",
            message,
        ],
    );
}

fn history_fixture() -> TempDir {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    write(
        root,
        "src/a.ts",
        "import { b } from \"./b\";\nexport function a() {\n  return b();\n}\n",
    );
    write(root, "src/b.ts", "export function b() {\n  return 1;\n}\n");
    write(root, "src/c.ts", "export function c() {\n  return 2;\n}\n");
    git(root, &["init", "-q", "-b", "main"]);
    commit(root, "Initial commit");
    write(
        root,
        "src/a.ts",
        "import { b } from \"./b\";\nimport { c } from \"./c\";\nexport function a() {\n  return b() + c();\n}\n",
    );
    commit(root, "Use c");
    std::fs::remove_file(root.join("src/b.ts")).expect("removed");
    commit(root, "Drop b");
    temp
}

#[test]
fn simulates_removal_of_a_depended_on_file() {
    let (_temp, service, repository_id) = indexed();
    let simulation = service
        .simulate_removal(repository_id, "src/b.ts")
        .expect("simulated");
    assert_eq!(simulation.direct_dependents, vec!["src/a.ts".to_string()]);
    assert_eq!(simulation.broken_edges, 1);
    assert_eq!(simulation.cycles_affected, 1);
    assert_eq!(simulation.orphaned, vec!["src/a.ts".to_string()]);
    assert!(simulation.remaining_nodes >= 2);
}

#[test]
fn refuses_to_simulate_an_unknown_file() {
    let (_temp, service, repository_id) = indexed();
    assert!(service
        .simulate_removal(repository_id, "src/missing.ts")
        .is_err());
}

#[test]
fn builds_a_time_lapse_from_real_commits() {
    let temp = history_fixture();
    let service = AppService::in_memory().expect("service");
    let record = service.add_repository(temp.path()).expect("register");
    let view = service
        .build_history(record.id, &CancellationToken::new(), |_| {})
        .expect("history built");

    assert_eq!(view.frames.len(), 3, "one frame per commit");
    assert!(view.availability.available);
    assert_eq!(view.availability.commits, 3);
    assert_eq!(view.frames[0].ordinal, 0);
    assert_eq!(view.frames[2].ordinal, 2);
    assert!(
        view.frames[0].nodes.iter().any(|path| path == "src/b.ts"),
        "the oldest frame still has b.ts"
    );
    assert!(
        !view.frames[2].nodes.iter().any(|path| path == "src/b.ts"),
        "the newest frame dropped b.ts"
    );
    assert_eq!(view.frames[1].edge_count, 2, "a imports b and c");
    assert_eq!(view.frames[2].edge_count, 1, "a imports c only");

    let stored = service.history(record.id).expect("stored history");
    assert_eq!(stored.frames.len(), 3);
    assert!(stored.skipped.is_empty());
}

#[test]
fn history_without_commits_explains_itself() {
    let temp = TempDir::new().expect("temp dir");
    std::fs::create_dir_all(temp.path().join("src")).expect("directory");
    write(temp.path(), "src/main.ts", "export const answer = 42;\n");
    let service = AppService::in_memory().expect("service");
    let record = service.add_repository(temp.path()).expect("register");
    let view = service
        .build_history(record.id, &CancellationToken::new(), |_| {})
        .expect("history built");
    assert!(view.frames.is_empty());
    assert!(!view.availability.available);
    assert!(view.availability.reason.is_some());
}

#[test]
fn simulates_bulk_removal_and_rename() {
    let (_temp, service, repository_id) = indexed();

    let bulk = service
        .simulate_removal_many(
            repository_id,
            &["src/b.ts".to_string(), "src/orphan.ts".to_string()],
        )
        .expect("bulk simulation");
    assert_eq!(bulk.removed.len(), 2);
    assert!(bulk
        .broken_edges
        .iter()
        .any(|edge| edge.from == "src/a.ts" && edge.to == "src/b.ts"));
    assert!(
        bulk.orphaned.contains(&"src/a.ts".to_string()),
        "a.ts would lose its only provider: {:?}",
        bulk.orphaned
    );
    assert!(service
        .simulate_removal_many(repository_id, &["src/missing.ts".to_string()])
        .is_err());

    let rename = service
        .simulate_rename(repository_id, "src/b.ts", "src/lib/c.ts")
        .expect("rename simulation");
    assert_eq!(rename.broken_if_unchanged, 1);
    let reference = rename
        .references
        .iter()
        .find(|reference| reference.importer == "src/a.ts")
        .expect("a.ts imports b.ts");
    assert_eq!(reference.specifier, "./b");
    assert_eq!(reference.proposed_specifier.as_deref(), Some("./lib/c"));
    assert!(service
        .simulate_rename(repository_id, "src/missing.ts", "src/x.ts")
        .is_err());
    assert!(
        service
            .simulate_rename(repository_id, "src/b.ts", "src/a.ts")
            .is_err(),
        "the target already exists"
    );
}

#[test]
fn ownership_reports_shares_and_bus_factor() {
    let (_temp, service, repository_id) = indexed();
    let view = service.ownership(repository_id, 100).expect("ownership");
    assert_eq!(view.contributors, 1);
    assert_eq!(view.bus_factor, 1);
    let file = view
        .files
        .iter()
        .find(|file| file.path == "src/a.ts")
        .expect("a.ts owned");
    assert_eq!(file.bus_factor, 1);
    assert_eq!(file.top_share, 1.0);
    assert_eq!(file.top_author.as_deref(), Some("Ada Lovelace"));
}

#[test]
fn check_compares_against_a_baseline() {
    use codecursor_app::check::CheckPolicy;

    let (_temp, service, repository_id) = indexed();
    let baseline = service
        .create_check_baseline(repository_id)
        .expect("baseline");
    assert!(service
        .stored_check_baseline(repository_id)
        .expect("stored")
        .is_some());

    let report = service
        .check(repository_id, Some(&baseline), &CheckPolicy::default())
        .expect("check");
    assert!(report.passed);
    assert_eq!(report.new_findings.len(), 0);
    assert_eq!(report.score_delta, 0);

    // A baseline without the current findings sees all of them as new.
    let mut thin = baseline.clone();
    thin.fingerprints.clear();
    let report = service
        .check(repository_id, Some(&thin), &CheckPolicy::default())
        .expect("check");
    assert!(!report.passed);
    assert!(!report.new_findings.is_empty());
    assert!(!report.reasons.is_empty());

    // An extra baseline finding is resolved, which is good news.
    let mut stale = baseline.clone();
    stale.fingerprints.push("0000".to_string());
    let report = service
        .check(repository_id, Some(&stale), &CheckPolicy::default())
        .expect("check");
    assert!(report.passed);
    assert_eq!(report.resolved_findings, 1);

    // The minimum score is a hard policy even without a baseline.
    let strict = CheckPolicy {
        min_score: Some(101),
        ..CheckPolicy::default()
    };
    assert!(
        !service
            .check(repository_id, None, &strict)
            .expect("check")
            .passed
    );
}

#[test]
fn exports_reports_in_three_formats() {
    use codecursor_app::export::{ExportFormat, ExportKind};

    let (_temp, service, repository_id) = indexed();
    let json = service
        .export_report(repository_id, ExportKind::Snapshot, ExportFormat::Json)
        .expect("snapshot json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert!(value["files"].as_array().expect("files").len() >= 4);
    assert!(value["counts"]["edges"].is_number());

    let csv = service
        .export_report(repository_id, ExportKind::Snapshot, ExportFormat::Csv)
        .expect("snapshot csv");
    assert!(csv.starts_with("path,language,"));
    assert!(csv.contains("src/a.ts"));

    let findings = service
        .export_report(repository_id, ExportKind::Findings, ExportFormat::Markdown)
        .expect("findings markdown");
    assert!(findings.contains("# Quality findings"));
    assert!(findings.contains("| Severity | Rule | Path | Line | Message |"));
}

#[test]
fn diffs_two_commits_including_the_graph() {
    let temp = history_fixture();
    let service = AppService::in_memory().expect("service");
    let record = service.add_repository(temp.path()).expect("register");
    let options = IndexOptions {
        git_max_commits: 10,
        ..IndexOptions::default()
    };
    service
        .index(temp.path(), &options, &CancellationToken::new(), |_| {})
        .expect("indexed");

    let diff = service
        .commit_diff(record.id, "HEAD~2", "HEAD", true)
        .expect("commit diff");
    assert!(diff
        .files
        .iter()
        .any(|file| file.path == "src/b.ts" && file.change_type == "deleted"));
    let graph = diff.graph.expect("graph delta");
    assert!(
        graph
            .imports_removed
            .iter()
            .any(|import| import.specifier == "./b"),
        "the resolved import of b.ts is gone: {:?}",
        graph.imports_removed
    );
    assert!(
        graph
            .edges_removed
            .iter()
            .any(|edge| edge.target == "src/b.ts"),
        "the edge to b.ts is gone: {:?}",
        graph.edges_removed
    );
    assert!(service
        .commit_diff(record.id, "not-a-revision", "HEAD", false)
        .is_err());
}

#[test]
fn stores_workspace_groups_and_repository_settings() {
    let (_temp, service, repository_id) = indexed();

    let workspace = service
        .create_workspace("core", "the core crates")
        .expect("workspace");
    service
        .assign_repository(workspace.id, repository_id)
        .expect("assigned");
    let list = service.workspaces().expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].repository_ids, vec![repository_id]);
    service
        .unassign_repository(workspace.id, repository_id)
        .expect("unassigned");
    assert!(service.workspaces().expect("list")[0]
        .repository_ids
        .is_empty());
    service.remove_workspace(workspace.id).expect("removed");
    assert!(service.workspaces().expect("list").is_empty());

    let defaults = service
        .repository_settings(repository_id)
        .expect("settings");
    assert!(defaults.included_languages.is_empty());
    let mut changed = defaults.clone();
    changed.included_languages = vec!["typescript".to_string()];
    changed.quality.large_file_lines = 3;
    changed.health_threshold = Some(70);
    service
        .save_repository_settings(repository_id, &changed)
        .expect("saved");
    let stored = service.repository_settings(repository_id).expect("read");
    assert_eq!(stored.quality.large_file_lines, 3);
    assert_eq!(stored.health_threshold, Some(70));
    assert_eq!(stored.included_languages, vec!["typescript".to_string()]);
}

#[test]
fn repository_settings_shape_the_next_index_run() {
    let temp = fixture();
    let service = AppService::in_memory().expect("service");
    let record = service.add_repository(temp.path()).expect("register");
    let mut settings = service.repository_settings(record.id).expect("settings");
    settings.included_languages = vec!["markdown".to_string()];
    service
        .save_repository_settings(record.id, &settings)
        .expect("saved");

    let mut options = IndexOptions {
        git_max_commits: 5,
        ..IndexOptions::default()
    };
    service
        .apply_repository_settings(record.id, &mut options)
        .expect("applied");
    let report = service
        .index(temp.path(), &options, &CancellationToken::new(), |_| {})
        .expect("indexed");
    assert_eq!(
        report.counters.files_indexed, 1,
        "only the Markdown file survives the language filter"
    );
}

#[test]
fn watchlist_alerts_fire_once_on_a_crossing() {
    use codecursor_app::alerts::WatchlistInput;

    let (_temp, service, repository_id) = indexed();
    service
        .save_watchlist(
            repository_id,
            &[WatchlistInput {
                path: "src/a.ts".to_string(),
                metric: "lines".to_string(),
                threshold: 100,
            }],
        )
        .expect("saved");
    let first = service.alerts(repository_id).expect("alerts");
    assert!(first.alerts.is_empty());
    assert_eq!(first.watchlist.len(), 1);

    // Pretend the metric was below the threshold last time; the current value
    // (4 lines) is above it now, so the crossing fires exactly once.
    let entry = &service
        .database()
        .watchlist(repository_id)
        .expect("watchlist")[0];
    service
        .database()
        .save_watchlist_state(entry.id, 1, false)
        .expect("state");
    service
        .save_watchlist(
            repository_id,
            &[WatchlistInput {
                path: "src/a.ts".to_string(),
                metric: "lines".to_string(),
                threshold: 2,
            }],
        )
        .expect("saved");
    let second = service.alerts(repository_id).expect("alerts");
    assert_eq!(second.alerts.len(), 1);
    assert!(second.alerts[0].message.contains("lines"));
    let third = service.alerts(repository_id).expect("alerts");
    assert!(
        third.alerts.is_empty(),
        "the crossing is only reported once"
    );
}

#[test]
fn runs_read_only_sql_and_rejects_writes() {
    let (_temp, service, repository_id) = indexed();
    let result = service
        .run_readonly_sql("SELECT path FROM files ORDER BY path LIMIT 2", 10)
        .expect("query");
    assert_eq!(result.columns, vec!["path".to_string()]);
    assert_eq!(result.rows.len(), 2);
    assert!(!result.truncated);

    assert!(service.run_readonly_sql("DELETE FROM files", 10).is_err());
    assert!(service
        .run_readonly_sql("SELECT 1; DROP TABLE files", 10)
        .is_err());
    assert_eq!(
        service.counts(repository_id).expect("counts").files,
        4,
        "nothing was deleted"
    );
}

#[test]
fn architecture_policy_is_validated_saved_and_evaluated() {
    let (_temp, service, repository_id) = indexed();

    let missing = service.architecture_policy(repository_id).expect("policy");
    assert!(!missing.exists);
    assert!(!missing.valid);

    let invalid = service
        .save_architecture_policy(
            repository_id,
            "[architecture]\nversion = 1\n[[rules]]\nid = \"x\"\nname = \"X\"\ntype = \"nope\"\n",
        )
        .expect("save attempt");
    assert!(!invalid.valid);
    assert!(!invalid.exists, "an invalid document is never written");
    assert!(!invalid.diagnostics.is_empty());

    let text = r#"
[architecture]
version = 1
enforce_layers = true
forbid_cycles = false

[[layers]]
id = "src"
patterns = ["src/**"]

[[rules]]
id = "no-cycles"
name = "No cycles"
type = "forbid_cycles"
severity = "error"
"#;
    let saved = service
        .save_architecture_policy(repository_id, text)
        .expect("saved");
    assert!(saved.exists);
    assert!(saved.valid, "{:?}", saved.diagnostics);
    assert_eq!(saved.policy.as_ref().expect("model").rules.len(), 1);

    let check = service.architecture_check(repository_id).expect("checked");
    assert!(check.edges > 0);
    assert!(!check.report.passing(), "the fixture has an a <-> b cycle");
    assert!(check
        .report
        .violations
        .iter()
        .any(|entry| entry.rule_id == "no-cycles"));
}

#[test]
fn change_radar_reports_impact_of_uncommitted_changes() {
    let (temp, service, repository_id) = indexed();
    write(
        temp.path(),
        "src/a.ts",
        "import { b } from \"./b\";\nexport function a() {\n  return b() + 1;\n}\n",
    );
    let coverage_path = temp.path().join("coverage.lcov");
    std::fs::write(
        &coverage_path,
        "SF:src/a.ts\nDA:1,1\nDA:2,0\nDA:3,0\nend_of_record\n",
    )
    .expect("coverage report");

    let coverage = service
        .import_coverage(repository_id, &coverage_path)
        .expect("coverage imported");
    assert_eq!(
        coverage.file("src/a.ts").expect("mapped").hit_lines,
        vec![1],
        "report paths are remapped onto indexed paths"
    );

    let radar = service
        .change_radar(repository_id, None, None, false, 3, Some(&coverage))
        .expect("radar");
    assert_eq!(radar.scope, "working_tree");
    assert!(radar
        .changed
        .iter()
        .any(|entry| entry.path == "src/a.ts" && entry.change_type == "modified"));
    assert_eq!(radar.direct, 1, "b.ts imports a.ts");
    assert!(radar
        .affected
        .iter()
        .any(|entry| entry.path == "src/b.ts" && entry.depth == 1));
    assert_eq!(
        radar.classification, "critical",
        "the a <-> b cycle lies on the path"
    );
    assert_eq!(
        radar
            .coverage
            .as_ref()
            .expect("coverage summary")
            .changed_missed,
        2
    );
    assert!(radar
        .limitations
        .iter()
        .any(|line| line.contains("architecture policy")));
}

#[test]
fn incident_mode_resolves_frames_and_classifies_evidence() {
    let (_temp, service, repository_id) = indexed();
    let trace = "Traceback (most recent call last):\n  File \"src/a.ts\", line 2, in a\n    return b()\n  File \"missing/file.ts\", line 9, in gone\nRuntimeError: boom\n";
    let view = service
        .investigate(repository_id, trace)
        .expect("investigated");

    assert_eq!(view.frames.len(), 2);
    let first = &view.frames[0];
    assert_eq!(first.status, "resolved");
    assert_eq!(first.file.as_deref(), Some("src/a.ts"));
    assert_eq!(first.symbol.as_deref(), Some("a"));
    assert!(first.dependents.contains(&"src/b.ts".to_string()));
    assert!(!first.source.is_empty(), "source context is included");
    assert!(first.source.iter().any(|line| line.is_frame));
    assert!(first.evidence.iter().any(|entry| entry.category == "FACT"));
    assert!(first
        .evidence
        .iter()
        .any(|entry| entry.category == "CORRELATION"));

    assert_eq!(view.frames[1].status, "unresolved");
    assert_eq!(view.resolved, 1);
    assert_eq!(view.unresolved, 1);
    assert!(view.error.unwrap_or_default().contains("RuntimeError"));
}

#[test]
fn investigations_are_saved_listed_reopened_and_deleted() {
    use codecursor_app::{NewEvidence, NewInvestigation};

    let (_temp, service, repository_id) = indexed();
    let run_id = service
        .database()
        .latest_run(repository_id)
        .expect("run")
        .map(|run| run.id);
    let input = NewInvestigation {
        kind: "incident".to_string(),
        title: "Crash in a()".to_string(),
        description: "first notes".to_string(),
        revision: Some("abc123".to_string()),
        run_id,
        payload_version: 1,
        payload_json: "{\"error\":\"boom\"}".to_string(),
        evidence: vec![NewEvidence {
            evidence_type: "file".to_string(),
            path: Some("src/a.ts".to_string()),
            start_line: Some(2),
            end_line: Some(4),
            classification: "FACT".to_string(),
            label: "frame".to_string(),
            ..Default::default()
        }],
    };
    let saved = service
        .save_investigation(repository_id, &input)
        .expect("saved");
    assert_eq!(saved.evidence.len(), 1);
    assert!(!saved.stale, "saved against the latest run");
    assert_eq!(saved.evidence[0].path.as_deref(), Some("src/a.ts"));
    assert_eq!(saved.evidence[0].start_line, Some(2));

    let listed = service.investigations(repository_id, None).expect("listed");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].evidence, 1);
    assert!(!listed[0].stale);

    assert!(service
        .update_investigation(saved.investigation.id, Some("Renamed"), Some("new notes"))
        .expect("updated"));
    let reopened = service
        .investigation(saved.investigation.id)
        .expect("reopen")
        .expect("present");
    assert_eq!(reopened.investigation.title, "Renamed");
    assert_eq!(reopened.investigation.description, "new notes");

    assert!(service
        .delete_investigation(saved.investigation.id)
        .expect("deleted"));
    assert!(service
        .investigation(saved.investigation.id)
        .expect("gone")
        .is_none());
    assert!(
        service
            .database()
            .investigation_evidence(saved.investigation.id)
            .expect("evidence")
            .is_empty(),
        "evidence cascades with its investigation"
    );

    let rejected = service.save_investigation(repository_id, &NewInvestigation::default());
    assert!(rejected.is_err(), "an empty investigation is rejected");
}

#[test]
fn architecture_evaluations_track_new_and_resolved_violations() {
    let (_temp, service, repository_id) = indexed();
    let text = r#"
[architecture]
version = 1
enforce_layers = true
forbid_cycles = false

[[layers]]
id = "src"
patterns = ["src/**"]

[[rules]]
id = "no-cycles"
name = "No cycles"
type = "forbid_cycles"
severity = "error"
"#;
    service
        .save_architecture_policy(repository_id, text)
        .expect("saved");
    let first = service.architecture_evaluate(repository_id).expect("first");
    assert!(first.previous.is_none());
    assert_eq!(
        first.new_violations.len(),
        first.check.report.violations.len()
    );
    assert!(first.resolved_violations.is_empty());

    let second = service
        .architecture_evaluate(repository_id)
        .expect("second");
    assert!(second.previous.is_some());
    assert!(second.new_violations.is_empty());
    assert!(second.resolved_violations.is_empty());

    // Removing the cycle rule resolves the stored violations.
    let relaxed = text.replace(
        "type = \"forbid_cycles\"",
        "type = \"path_exclusion\"\npaths = [\"none/**\"]",
    );
    service
        .save_architecture_policy(repository_id, &relaxed)
        .expect("saved");
    let third = service.architecture_evaluate(repository_id).expect("third");
    assert!(third.new_violations.is_empty());
    assert!(!third.resolved_violations.is_empty());
}

#[test]
fn change_history_reads_real_git_evidence() {
    let (_temp, service, repository_id) = indexed();
    let view = service
        .change_history(repository_id, &["src/a.ts".to_string()], 10)
        .expect("history");
    assert_eq!(view.paths.len(), 1);
    assert_eq!(view.paths[0].path, "src/a.ts");
    assert_eq!(view.paths[0].commits, 1);
    assert!(view.paths[0]
        .contributors
        .iter()
        .any(|share| share.author == "Ada Lovelace"));
    assert_eq!(view.commits.len(), 1);
    assert_eq!(view.commits[0].author, "Ada Lovelace");
    // The fixture has one commit, and co-change pairs need more than one, so
    // the list is empty - but nothing unrelated may ever appear in it.
    assert!(view
        .co_changes
        .iter()
        .all(|pair| pair.left == "src/a.ts" || pair.right == "src/a.ts"));
    assert!(view
        .limitations
        .iter()
        .any(|line| line.contains("correlation")));
}

#[test]
fn archaeology_reads_file_history() {
    let (_temp, service, repository_id) = indexed();
    let view = service
        .archaeology(repository_id, "src/a.ts")
        .expect("archaeology");
    assert!(view.indexed);
    assert_eq!(view.commits, 1);
    assert_eq!(view.history.len(), 1);
    assert_eq!(view.history[0].author, "Ada Lovelace");
    assert!(view.introduction.is_some());
    assert!(view
        .contributors
        .iter()
        .any(|entry| entry.author == "Ada Lovelace"));
    assert!(view.dependents.contains(&"src/b.ts".to_string()));
    assert!(view.renames.is_empty(), "the fixture never renamed a file");

    let sha = view.history[0].sha.clone();
    let diff = service
        .archaeology_diff(repository_id, "src/a.ts", &sha)
        .expect("diff");
    assert!(diff.diff.contains("src/a.ts"));
    assert!(!diff.truncated);
}

#[test]
fn conversations_are_saved_reopened_and_deleted() {
    use codecursor_app::NewMessage;

    let (_temp, service, repository_id) = indexed();
    let messages = vec![
        NewMessage {
            role: "user".to_string(),
            content: "What forms cycles?".to_string(),
            context_json: "{}".to_string(),
        },
        NewMessage {
            role: "assistant".to_string(),
            content: "src/a.ts and src/b.ts.".to_string(),
            context_json: "{}".to_string(),
        },
    ];
    let view = service
        .save_conversation(repository_id, "Cycle question", &messages)
        .expect("saved");
    assert_eq!(view.messages.len(), 2);
    let listed = service.conversations(repository_id).expect("listed");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].messages, 2);
    let reopened = service
        .conversation(view.conversation.id)
        .expect("reopen")
        .expect("present");
    assert_eq!(reopened.messages[1].role, "assistant");
    assert!(service
        .delete_conversation(view.conversation.id)
        .expect("deleted"));
    assert!(service
        .conversation(view.conversation.id)
        .expect("gone")
        .is_none());
    assert!(service
        .save_conversation(repository_id, "", &messages)
        .is_err());
}

#[test]
fn api_keys_are_protected_at_rest_and_readable_in_memory() {
    use codecursor_ai::AiConfig;

    let (_temp, service, _repository_id) = indexed();
    let config = AiConfig {
        api_key: Some("sk-test-value".to_string()),
        ..AiConfig::default()
    };
    service.save_ai_config(&config).expect("saved");

    let stored = service
        .database()
        .setting("ai.config")
        .expect("read")
        .expect("present");
    #[cfg(windows)]
    {
        assert!(
            !stored.contains("sk-test-value"),
            "the key is not stored in plaintext"
        );
        assert!(stored.contains("dpapi:"));
    }
    let loaded = service.ai_config().expect("loaded");
    assert_eq!(loaded.api_key.as_deref(), Some("sk-test-value"));
}

#[test]
fn architecture_rulesets_can_be_saved_activated_and_deleted() {
    let (_temp, service, repository_id) = indexed();
    let text = r#"
[architecture]
version = 1
enforce_layers = true
forbid_cycles = false

[[layers]]
id = "src"
patterns = ["src/**"]

[[rules]]
id = "no-cycles"
name = "No cycles"
type = "forbid_cycles"
severity = "error"
"#;
    service
        .save_architecture_policy(repository_id, text)
        .expect("active saved");
    let saved = service
        .save_architecture_ruleset(repository_id, "strict", text)
        .expect("ruleset saved");
    assert_eq!(saved.name, "strict");
    assert!(saved.valid);
    let list = service.architecture_rulesets(repository_id).expect("list");
    assert_eq!(list.len(), 1);
    assert!(list[0].active, "identical to the active policy");
    assert!(
        service
            .save_architecture_ruleset(repository_id, "../escape", text)
            .is_err(),
        "unsafe names are rejected"
    );
    service
        .activate_architecture_ruleset(repository_id, "strict")
        .expect("activated");
    assert!(service
        .delete_architecture_ruleset(repository_id, "strict")
        .expect("deleted"));
    assert!(service
        .architecture_rulesets(repository_id)
        .expect("list")
        .is_empty());
}

#[test]
fn coverage_comparisons_report_gained_and_lost_lines() {
    let (temp, service, repository_id) = indexed();
    let first = temp.path().join("first.lcov");
    std::fs::write(
        &first,
        "SF:src/a.ts\nDA:1,1\nDA:2,0\nDA:3,1\nend_of_record\n",
    )
    .expect("report");
    let second = temp.path().join("second.lcov");
    std::fs::write(
        &second,
        "SF:src/a.ts\nDA:1,1\nDA:2,1\nDA:3,0\nend_of_record\n",
    )
    .expect("report");

    let base = service
        .store_coverage(repository_id, &first)
        .expect("stored base");
    let head = service
        .store_coverage(repository_id, &second)
        .expect("stored head");
    assert!(
        base.import.revision.is_some(),
        "a git revision was recorded"
    );

    let comparison = service
        .compare_coverage(repository_id, base.import.id, head.import.id)
        .expect("compared");
    assert_eq!(comparison.lines_gained, 1, "line 2 became covered");
    assert_eq!(comparison.lines_lost, 1, "line 3 became uncovered");
    assert_eq!(comparison.files.len(), 1);
    assert_eq!(comparison.files[0].path, "src/a.ts");
    assert_eq!(comparison.files[0].gained, 1);
    assert_eq!(comparison.files[0].lost, 1);

    // Imports are repository-scoped.
    std::fs::create_dir_all(temp.path().join("other")).expect("directory");
    let other = service
        .add_repository(temp.path().join("other"))
        .expect("other repository");
    assert!(
        service
            .compare_coverage(other.id, base.import.id, head.import.id)
            .is_err(),
        "imports of another repository are rejected"
    );
}

#[test]
fn the_service_owns_a_runtime_store() {
    let (_temp, service, repository_id) = indexed();
    let dataset = codecursor_runtime::RuntimeDataset {
        repository_id,
        name: "manual".to_string(),
        import_source: "file".to_string(),
        format: "otlp-json".to_string(),
        fingerprint: "fp".to_string(),
        status: "complete".to_string(),
        ..Default::default()
    };
    let id = service
        .runtime()
        .insert_dataset(&dataset, &[], &[], &[])
        .expect("inserted");
    assert!(service.runtime().dataset(id).expect("read").is_some());
    assert_eq!(service.runtime().schema_version().expect("version"), 1);
}

const TRACE_FIXTURE: &str = r#"{
  "resourceSpans": [{
    "resource": { "attributes": [{ "key": "service.name", "value": { "stringValue": "checkout" } }] },
    "scopeSpans": [{
      "scope": { "name": "checkout.http", "version": "1.0.0" },
      "spans": [
        { "traceId": "5b8efff798038103d269b633813fc60c", "spanId": "00f067aa0ba902b7", "name": "GET /checkout", "kind": 2, "startTimeUnixNano": "1544712660000000000", "endTimeUnixNano": "1544712665000000000", "status": { "code": 1 } },
        { "traceId": "5b8efff798038103d269b633813fc60c", "spanId": "00f067aa0ba902b8", "parentSpanId": "00f067aa0ba902b7", "name": "SELECT users", "kind": 3, "startTimeUnixNano": "1544712661000000000", "endTimeUnixNano": "1544712662000000000", "status": { "code": 2, "message": "database timeout" } }
      ]
    }]
  }]
}"#;

#[test]
fn runtime_traces_are_imported_queried_and_deduplicated() {
    use codecursor_app::runtime::DuplicatePolicy;

    let (temp, service, repository_id) = indexed();
    let file = temp.path().join("trace.json");
    std::fs::write(&file, TRACE_FIXTURE).expect("fixture");

    let first = service
        .import_runtime_traces(repository_id, &file, Some("first"), DuplicatePolicy::Skip)
        .expect("imported");
    assert!(!first.skipped);
    assert_eq!(first.dataset.trace_count, 1);
    assert_eq!(first.dataset.span_count, 2);
    assert!(
        first.dataset.indexed_revision.is_some(),
        "the fixture is a git repository"
    );

    let second = service
        .import_runtime_traces(repository_id, &file, None, DuplicatePolicy::Skip)
        .expect("second");
    assert!(second.skipped);
    assert_eq!(second.dataset.id, first.dataset.id);
    assert!(service
        .import_runtime_traces(repository_id, &file, None, DuplicatePolicy::Fail)
        .is_err());

    let datasets = service.runtime_datasets(repository_id).expect("datasets");
    assert_eq!(datasets.len(), 1);
    let traces = service
        .runtime_traces(first.dataset.id, 10, 0)
        .expect("traces");
    assert_eq!(traces.len(), 1);
    let detail = service
        .runtime_trace(first.dataset.id, &traces[0].trace_id)
        .expect("trace")
        .expect("present");
    assert_eq!(detail.spans.len(), 2);
    assert_eq!(detail.mappings.len(), 0, "nothing was correlated yet");

    // Filtered, paginated query and service list.
    let page = service
        .query_runtime_traces(
            first.dataset.id,
            &codecursor_app::TraceFilter::default(),
            10,
            0,
        )
        .expect("page");
    assert_eq!(page.total, 1);
    assert_eq!(page.traces.len(), 1);
    let by_service = codecursor_app::TraceFilter {
        service: Some("checkout".to_string()),
        ..Default::default()
    };
    assert_eq!(
        service
            .query_runtime_traces(first.dataset.id, &by_service, 10, 0)
            .expect("page")
            .total,
        1
    );
    let by_other = codecursor_app::TraceFilter {
        service: Some("nope".to_string()),
        ..Default::default()
    };
    assert_eq!(
        service
            .query_runtime_traces(first.dataset.id, &by_other, 10, 0)
            .expect("page")
            .total,
        0
    );
    assert_eq!(
        service
            .runtime_trace_services(first.dataset.id)
            .expect("services"),
        vec!["checkout".to_string()]
    );

    // A trace compared with itself has no differences.
    let comparison = service
        .compare_runtime_traces(first.dataset.id, &traces[0].trace_id, &traces[0].trace_id)
        .expect("compared");
    assert!(comparison.comparable);
    assert!(comparison.slower.is_empty());
    assert!(comparison.faster.is_empty());

    assert!(service
        .delete_runtime_dataset(first.dataset.id)
        .expect("deleted"));
    assert!(service
        .runtime_datasets(repository_id)
        .expect("datasets")
        .is_empty());

    // Removing the repository also removes its runtime evidence.
    service
        .import_runtime_traces(repository_id, &file, Some("again"), DuplicatePolicy::Skip)
        .expect("again");
    service.remove_repository(repository_id).expect("removed");
    assert!(service
        .runtime_datasets(repository_id)
        .expect("datasets")
        .is_empty());
}

const CORRELATION_FIXTURE: &str = r#"{
  "resourceSpans": [{
    "resource": { "attributes": [{ "key": "service.name", "value": { "stringValue": "checkout" } }] },
    "scopeSpans": [{
      "scope": { "name": "checkout.http", "version": "1.0.0" },
      "spans": [
        { "traceId": "5b8efff798038103d269b633813fc60c", "spanId": "00f067aa0ba902b7", "name": "GET /checkout", "kind": 2, "startTimeUnixNano": "1544712660000000000", "endTimeUnixNano": "1544712665000000000", "status": { "code": 1 },
          "attributes": [
            { "key": "code.file.path", "value": { "stringValue": "/app/src/a.ts" } },
            { "key": "code.line.number", "value": { "intValue": "2" } },
            { "key": "code.function.name", "value": { "stringValue": "a" } }
          ] }
      ]
    }]
  }]
}"#;

#[test]
fn runtime_correlation_maps_spans_to_indexed_symbols() {
    let (temp, service, repository_id) = indexed();
    let config = "[runtime.source_attributes]\nfile_path = [\"code.file.path\"]\n\n[[runtime.path_mappings]]\nfrom = \"/app/src\"\nto = \"src\"\n";
    let saved = service
        .save_runtime_config(repository_id, config)
        .expect("config saved");
    assert!(saved.valid);
    assert_eq!(saved.mappings, 1);

    let file = temp.path().join("trace.json");
    std::fs::write(&file, CORRELATION_FIXTURE).expect("fixture");
    let imported = service
        .import_runtime_traces(
            repository_id,
            &file,
            Some("correlated"),
            codecursor_app::runtime::DuplicatePolicy::Skip,
        )
        .expect("imported");

    let view = service
        .correlate_runtime_dataset(repository_id, imported.dataset.id)
        .expect("correlated");
    assert_eq!(view.spans, 1);
    assert_eq!(view.correlated, 1);
    assert!(view
        .by_confidence
        .iter()
        .any(|(confidence, count)| confidence == "EXACT_SOURCE" && *count == 1));
    let mappings = service
        .runtime_mappings(imported.dataset.id, 10)
        .expect("mappings");
    assert_eq!(mappings.len(), 1);
    assert_eq!(mappings[0].target_type, "symbol");
    assert_eq!(mappings[0].target_id, "a");
    assert_eq!(mappings[0].source_path.as_deref(), Some("src/a.ts"));
    assert_eq!(mappings[0].source_line, Some(2));

    assert!(service
        .save_runtime_config(
            repository_id,
            "[[runtime.path_mappings]]\nfrom = \"a\"\nto = \"../outside\"\n",
        )
        .is_err());
}

#[test]
fn drift_compares_stored_frames() {
    use codecursor_app::HistoryFrame;

    let (_temp, service, repository_id) = indexed();
    let frame = |ordinal: u32, edges: Vec<(&str, &str)>, cycle: u32| HistoryFrame {
        ordinal,
        commit_sha: format!("sha{ordinal}"),
        committed_at: format!("2024-01-0{}T00:00:00Z", ordinal + 1),
        summary: format!("commit {ordinal}"),
        node_count: 2,
        edge_count: edges.len() as u32,
        cycle_count: cycle,
        cycle_members: cycle * 2,
        health: 90 - ordinal,
        nodes: vec!["src/a.ts".into(), "src/b.ts".into()],
        edges: edges
            .into_iter()
            .map(|(source, target)| (source.to_string(), target.to_string()))
            .collect(),
        truncated: false,
    };
    service
        .database()
        .replace_history(
            repository_id,
            &[
                frame(0, vec![("src/a.ts", "src/b.ts")], 0),
                frame(
                    1,
                    vec![("src/a.ts", "src/b.ts"), ("src/b.ts", "src/a.ts")],
                    1,
                ),
            ],
            2,
            &[],
        )
        .expect("history stored");

    let view = service.drift(repository_id, None, None).expect("drift");
    assert_eq!(view.frames.len(), 2);
    assert!(!view.policy_evaluated, "the fixture has no policy");
    let comparison = view.comparison.expect("comparison");
    assert_eq!(comparison.from, 0);
    assert_eq!(comparison.to, 1);
    assert_eq!(comparison.edges_added, 1);
    assert_eq!(comparison.new_cycle_total, 1);
    assert_eq!(comparison.health_delta, -1);
    assert!(comparison.new_cycles[0].contains(&"src/a.ts".to_string()));
}
