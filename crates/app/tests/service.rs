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
    assert_eq!(quality.rules.len(), 11);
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
