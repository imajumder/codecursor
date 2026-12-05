use std::path::Path;
use std::process::Command;

use codecursor_gitintel::{inspect, GitError};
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

    let history = inspect(root, 10).expect("history");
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

#[test]
fn reports_missing_history_for_plain_folders() {
    isolate_from_enclosing_repository();
    let temp = TempDir::new().expect("temp dir");
    write(temp.path(), "notes.txt", "hello");
    let error = inspect(temp.path(), 5).expect_err("not a repository");
    match error {
        GitError::NotRepository(_) | GitError::Command { .. } => {}
        other => panic!("unexpected error: {:?}", other),
    }
}
