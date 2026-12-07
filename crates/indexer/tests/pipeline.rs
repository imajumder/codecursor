use std::path::Path;
use std::process::Command;

use codecursor_indexer::{index_repository, IndexOptions};
use codecursor_scanner::CancellationToken;
use codecursor_storage::types::FileFilter;
use codecursor_storage::Database;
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
        "import { add } from \"./b\";\nexport function run(x: number) {\n  return add(x, 1);\n}\n",
    );
    write(
        root,
        "src/b.ts",
        "export function add(a: number, b: number) {\n  return a + b;\n}\n",
    );
    write(
        root,
        "src/orphan.ts",
        "function helper() {\n  return 1;\n}\n",
    );
    write(root, "README.md", "# Demo repository\n");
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

fn options() -> IndexOptions {
    IndexOptions {
        git_max_commits: 10,
        ..IndexOptions::default()
    }
}

#[test]
fn indexes_a_repository_end_to_end() {
    let temp = fixture();
    let database = Database::open_in_memory().expect("database");
    let cancel = CancellationToken::new();
    let mut stages: Vec<String> = Vec::new();
    let report = index_repository(temp.path(), &database, &options(), &cancel, |tick| {
        if stages
            .last()
            .map(|value| value != &tick.stage)
            .unwrap_or(true)
        {
            stages.push(tick.stage.clone());
        }
    })
    .expect("indexed");

    assert_eq!(report.counters.files_indexed, 4);
    assert_eq!(report.counters.edges_indexed, 1);
    assert_eq!(report.resolution.resolved, 1);
    assert_eq!(report.counters.unresolved_imports, 0);
    assert!(report.counters.symbols_indexed >= 3);
    assert_eq!(report.scan.files, 4);
    assert!(stages.contains(&"scanning".to_string()));
    assert_eq!(stages.last().map(String::as_str), Some("done"));
    assert!(report.git.is_repository);
    assert!(report.git.commits >= 1);

    let counts = database.counts(report.repository_id).expect("counts");
    assert_eq!(counts.files, 4);
    assert_eq!(counts.symbols, report.counters.symbols_indexed);
    assert_eq!(counts.edges, 1);

    let typescript = database
        .list_files(
            report.repository_id,
            &FileFilter::new().with_language("typescript"),
        )
        .expect("filtered");
    assert_eq!(typescript.len(), 3);

    let findings = database
        .findings(report.repository_id, Some("orphan-file"))
        .expect("findings");
    assert!(findings
        .iter()
        .any(|finding| finding.path == "src/orphan.ts"));
    assert!(report.quality.summary.total >= 1);

    let hits = database
        .search(report.repository_id, "add", 10)
        .expect("search");
    assert!(hits.iter().any(|hit| hit.name == "add"));

    let run = database
        .latest_run(report.repository_id)
        .expect("run")
        .expect("present");
    assert_eq!(run.status, "success");
    assert_eq!(run.files_indexed, 4);
    let repository = database
        .repository(report.repository_id)
        .expect("repository")
        .expect("present");
    assert_eq!(repository.last_index_status.as_deref(), Some("success"));
}

#[test]
fn report_crosses_the_boundary_unwrapped() {
    // The interface reads counters.files_indexed, resolution.resolved and quality.score
    // straight from the command result, so the report must not be wrapped in an envelope
    // when it is serialised for the frontend.
    let temp = fixture();
    let database = Database::open_in_memory().expect("database");
    let cancel = CancellationToken::new();
    let report =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("indexed");

    let json = serde_json::to_value(&report).expect("serialised");
    assert_eq!(json["counters"]["files_indexed"], serde_json::json!(4));
    assert_eq!(
        json["counters"]["symbols_indexed"],
        serde_json::json!(report.counters.symbols_indexed)
    );
    assert!(json["resolution"]["resolved"].is_number());
    assert!(json["quality"]["score"].is_number());
    assert!(json["git"]["is_repository"].is_boolean());
    assert!(json["warnings"].is_array());
    assert!(json.get("report").is_none());
}

#[test]
fn reindexing_replaces_the_snapshot() {
    let temp = fixture();
    let database = Database::open_in_memory().expect("database");
    let cancel = CancellationToken::new();
    let first =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("first");
    let second =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("second");

    assert_eq!(first.repository_id, second.repository_id);
    let counts = database.counts(second.repository_id).expect("counts");
    assert_eq!(counts.files, 4);
    assert_eq!(counts.edges, 1);
    assert_eq!(
        database
            .recent_runs(second.repository_id, 10)
            .expect("runs")
            .len(),
        2
    );
    let commits = database.commits(second.repository_id, 10).expect("commits");
    assert_eq!(
        commits.len(),
        1,
        "git history is not duplicated on re-index"
    );

    // A deleted file disappears from the snapshot.
    std::fs::remove_file(temp.path().join("src/orphan.ts")).expect("removed");
    let third =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("third");
    assert_eq!(third.counters.files_indexed, 3);
    assert_eq!(
        database.counts(third.repository_id).expect("counts").files,
        3
    );
}

#[test]
fn reuses_unchanged_analyses_and_reparses_changed_files() {
    let temp = fixture();
    let database = Database::open_in_memory().expect("database");
    let cancel = CancellationToken::new();

    let first =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("first");
    assert_eq!(first.counters.reused_files, 0, "nothing to reuse yet");

    let second =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("second");
    // Three TypeScript files are analyzed; the Markdown file is not parsed.
    assert_eq!(second.counters.reused_files, 3);

    write(
        temp.path(),
        "src/b.ts",
        "export function add(a: number, b: number) {\n  return a + b + 1;\n}\n",
    );
    let third =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("third");
    assert_eq!(third.counters.reused_files, 2, "only b.ts changed");

    std::fs::remove_file(temp.path().join("src/orphan.ts")).expect("removed");
    let fourth =
        index_repository(temp.path(), &database, &options(), &cancel, |_| {}).expect("fourth");
    let cached = database.parse_cache(fourth.repository_id).expect("cache");
    assert!(
        !cached.iter().any(|(path, _, _)| path == "src/orphan.ts"),
        "a deleted file is evicted from the cache"
    );
}

#[test]
fn rejects_missing_repository_roots() {
    let temp = TempDir::new().expect("temp dir");
    let database = Database::open_in_memory().expect("database");
    let cancel = CancellationToken::new();
    let missing = temp.path().join("does-not-exist");
    let error = index_repository(&missing, &database, &options(), &cancel, |_| {})
        .expect_err("missing root");
    assert!(!error.to_string().is_empty());
}
