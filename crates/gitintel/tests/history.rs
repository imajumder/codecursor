use std::path::Path;
use std::process::Command;

use codecursor_gitintel::{inspect, GitError, GitFilter};
use tempfile::TempDir;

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

/// Fixtures live in the system temp directory, which on some machines sits
/// inside a repository of its own. Ceiling the upward search there keeps the
/// "plain folder" case honest no matter where the temp directory is.
fn isolate_from_enclosing_repository() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let ceiling = std::env::temp_dir();
        std::env::set_var("GIT_CEILING_DIRECTORIES", &ceiling);
    });
}

fn commit(root: &Path, message: &str) {
    git(
        root,
        &[
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.com",
            "commit",
            "-m",
            message,
        ],
    );
}

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("directory");
    }
    std::fs::write(path, contents).expect("file written");
}

#[test]
fn collects_history_from_a_real_repository() {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    git(root, &["init", "-q", "-b", "main"]);
    write(root, "src/app.ts", "export const value = 1;\n");
    git(root, &["add", "."]);
    commit(root, "Initial commit");

    write(
        root,
        "src/app.ts",
        "export const value = 2;\nexport const other = 3;\n",
    );
    git(root, &["add", "."]);
    commit(root, "Update value");

    let history = inspect(root, 10, &GitFilter::default()).expect("history");
    assert!(history.is_repository);
    assert_eq!(history.branch.as_deref(), Some("main"));
    assert!(history.head.is_some());
    assert_eq!(history.commits.len(), 2);
    assert_eq!(history.commits[0].summary, "Update value");
    assert_eq!(history.commits[0].files.len(), 1);
    assert_eq!(history.commits[0].files[0].path, "src/app.ts");
    assert_eq!(history.commits[1].files[0].change_type, "added");
    assert_eq!(history.commits[0].files[0].change_type, "modified");
    assert!(history.commits[0].insertions >= 1);
    assert!(!history.truncated);
}

fn commit_at(root: &Path, name: &str, email: &str, date: &str, message: &str) {
    let name_arg = format!("user.name={name}");
    let email_arg = format!("user.email={email}");
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c", &name_arg, "-c", &email_arg, "commit", "-q", "-m", message,
        ])
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .status()
        .expect("git runs");
    assert!(status.success(), "git commit failed");
}

#[test]
fn filters_history_by_branch_author_and_date() {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    git(root, &["init", "-q", "-b", "main"]);
    write(root, "src/a.ts", "export const a = 1;\n");
    git(root, &["add", "."]);
    commit_at(
        root,
        "Ada Lovelace",
        "ada@example.com",
        "2024-01-01T10:00:00",
        "initial",
    );

    git(root, &["checkout", "-q", "-b", "feature"]);
    write(root, "src/b.ts", "export const b = 2;\n");
    git(root, &["add", "."]);
    commit_at(
        root,
        "Grace Hopper",
        "grace@example.com",
        "2024-02-01T10:00:00",
        "feature work",
    );

    git(root, &["checkout", "-q", "main"]);
    write(root, "src/c.ts", "export const c = 3;\n");
    git(root, &["add", "."]);
    commit_at(
        root,
        "Ada Lovelace",
        "ada@example.com",
        "2024-03-01T10:00:00",
        "main work",
    );

    let all = inspect(root, 10, &GitFilter::default()).expect("all");
    assert_eq!(
        all.commits.len(),
        2,
        "HEAD is main, which does not contain the feature commit"
    );

    let feature = inspect(
        root,
        10,
        &GitFilter {
            branch: Some("feature".to_string()),
            ..GitFilter::default()
        },
    )
    .expect("branch");
    let summaries: Vec<&str> = feature
        .commits
        .iter()
        .map(|commit| commit.summary.as_str())
        .collect();
    assert!(summaries.contains(&"feature work"));
    assert!(!summaries.contains(&"main work"));
    assert_eq!(feature.commits.len(), 2);

    let grace = inspect(
        root,
        10,
        &GitFilter {
            branch: Some("feature".to_string()),
            author: Some("Grace".to_string()),
            ..GitFilter::default()
        },
    )
    .expect("author");
    assert_eq!(grace.commits.len(), 1);
    assert_eq!(grace.commits[0].summary, "feature work");

    let recent = inspect(
        root,
        10,
        &GitFilter {
            since: Some("2024-02-15".to_string()),
            ..GitFilter::default()
        },
    )
    .expect("since");
    assert_eq!(recent.commits.len(), 1);
    assert_eq!(recent.commits[0].summary, "main work");

    let early = inspect(
        root,
        10,
        &GitFilter {
            until: Some("2024-02-15".to_string()),
            ..GitFilter::default()
        },
    )
    .expect("until");
    assert_eq!(early.commits.len(), 1);
    assert_eq!(early.commits[0].summary, "initial");

    assert!(inspect(
        root,
        10,
        &GitFilter {
            branch: Some("no-such-branch".to_string()),
            ..GitFilter::default()
        },
    )
    .is_err());
}

#[test]
fn reports_missing_history_for_plain_folders() {
    isolate_from_enclosing_repository();
    let temp = TempDir::new().expect("temp dir");
    write(temp.path(), "notes.txt", "hello");
    let error = inspect(temp.path(), 5, &GitFilter::default()).expect_err("not a repository");
    match error {
        GitError::NotRepository(_) | GitError::Command { .. } => {}
        other => panic!("unexpected error: {:?}", other),
    }
}
