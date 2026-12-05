//! Git history intelligence.
//!
//! History is collected by invoking the installed git executable with fixed
//! argument arrays (never a shell), which keeps Windows quoting out of the
//! picture and means CodeCursor works with any git version the user already has.
//! When git is missing or the folder is not a repository the result is an empty
//! history plus a clear diagnostic, never fabricated data.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Result type for git operations.
pub type Result<T, E = GitError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("git executable was not found on PATH")]
    NotAvailable,

    #[error("git command failed: {command} ({message})")]
    Command { command: String, message: String },

    #[error("git is not available for this repository: {0}")]
    NotRepository(String),
}

/// One file touched by a commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitFileChange {
    pub path: String,
    pub change_type: String,
    pub insertions: u32,
    pub deletions: u32,
}

/// One parsed commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommit {
    pub sha: String,
    pub author: String,
    pub email: String,
    pub committed_at: String,
    pub summary: String,
    pub insertions: u32,
    pub deletions: u32,
    pub files: Vec<GitFileChange>,
}

impl GitCommit {
    pub fn files_changed(&self) -> u32 {
        self.files.len() as u32
    }
}

/// History collected for one repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitIntelligence {
    pub is_repository: bool,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub commits: Vec<GitCommit>,
    pub truncated: bool,
}

impl GitIntelligence {
    pub fn commit_count(&self) -> usize {
        self.commits.len()
    }
}

const RECORD_MARKER: &str = "@@CA@@";

/// Detect whether git can be executed at all.
pub fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn run_git(root: &Path, arguments: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => GitError::NotAvailable,
            _ => GitError::NotRepository(error.to_string()),
        })?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(GitError::Command {
            command: format!("git {}", arguments.join(" ")),
            message,
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
/// Collect git intelligence for a repository root.
///
/// `max_commits` bounds the walk so that indexing stays fast on huge histories.
pub fn inspect(root: &Path, max_commits: usize) -> Result<GitIntelligence> {
    if !git_available() {
        return Err(GitError::NotAvailable);
    }
    let inside = run_git(root, &["rev-parse", "--is-inside-work-tree"])?;
    if inside.trim() != "true" {
        return Err(GitError::NotRepository(root.display().to_string()));
    }

    let head = run_git(root, &["rev-parse", "HEAD"])
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let branch = run_git(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && value != "HEAD");

    if head.is_none() {
        // Git is present but the repository has no commits yet.
        return Ok(GitIntelligence {
            is_repository: true,
            head: None,
            branch,
            commits: Vec::new(),
            truncated: false,
        });
    }

    let limit = max_commits.clamp(1, 5000);
    let limit_flag = format!("-n{}", limit);
    let pretty = format!("--pretty=format:{}%H|%an|%ae|%aI|%s", RECORD_MARKER);
    let numstat = run_git(
        root,
        &[
            "log",
            &limit_flag,
            "--no-merges",
            "--no-renames",
            "--numstat",
            &pretty,
        ],
    )?;
    let name_status = run_git(
        root,
        &[
            "log",
            &limit_flag,
            "--no-merges",
            "--no-renames",
            "--name-status",
            &pretty,
        ],
    )?;

    let statuses = parse_name_status(&name_status);
    let mut commits = parse_numstat(&numstat);
    for commit in commits.iter_mut() {
        if let Some(entries) = statuses.get(&commit.sha) {
            for file in commit.files.iter_mut() {
                if let Some(change_type) = entries.get(&file.path) {
                    file.change_type = change_type.clone();
                }
            }
        }
    }

    let truncated = commits.len() >= limit;
    Ok(GitIntelligence {
        is_repository: true,
        head,
        branch,
        commits,
        truncated,
    })
}

fn parse_numstat(output: &str) -> Vec<GitCommit> {
    let mut commits: Vec<GitCommit> = Vec::new();
    for line in output.lines() {
        if let Some(fields) = line.strip_prefix(RECORD_MARKER) {
            let parts: Vec<&str> = fields.split('|').collect();
            if parts.len() >= 5 {
                commits.push(GitCommit {
                    sha: parts[0].trim().to_string(),
                    author: parts[1].trim().to_string(),
                    email: parts[2].trim().to_string(),
                    committed_at: parts[3].trim().to_string(),
                    summary: parts[4].trim().to_string(),
                    insertions: 0,
                    deletions: 0,
                    files: Vec::new(),
                });
                continue;
            }
        }
        let Some(commit) = commits.last_mut() else {
            continue;
        };
        let mut parts = line.splitn(3, '\t');
        let Some(added) = parts.next() else { continue };
        let Some(removed) = parts.next() else {
            continue;
        };
        let Some(path) = parts.next() else { continue };
        if path.trim().is_empty() {
            continue;
        }
        let insertions = added.trim().parse::<u32>().unwrap_or(0);
        let deletions = removed.trim().parse::<u32>().unwrap_or(0);
        commit.insertions += insertions;
        commit.deletions += deletions;
        commit.files.push(GitFileChange {
            path: normalize_path(path),
            change_type: "modified".to_string(),
            insertions,
            deletions,
        });
    }
    commits
}

type StatusMap = std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>;

fn parse_name_status(output: &str) -> StatusMap {
    let mut result: StatusMap = StatusMap::new();
    let mut current: Option<String> = None;
    for line in output.lines() {
        if let Some(fields) = line.strip_prefix(RECORD_MARKER) {
            let sha = fields.split('|').next().unwrap_or("").trim().to_string();
            if !sha.is_empty() {
                result.entry(sha.clone()).or_default();
                current = Some(sha);
            }
            continue;
        }
        let Some(sha) = current.clone() else {
            continue;
        };
        let mut parts = line.splitn(2, '\t');
        let Some(status) = parts.next() else { continue };
        let Some(path) = parts.next() else { continue };
        let status = status.trim();
        if status.is_empty() || path.trim().is_empty() {
            continue;
        }
        let label = match status.chars().next().unwrap_or('M') {
            'A' => "added",
            'D' => "deleted",
            'R' => "renamed",
            'C' => "copied",
            'T' => "typechange",
            _ => "modified",
        };
        result
            .entry(sha)
            .or_default()
            .insert(normalize_path(path), label.to_string());
    }
    result
}

/// Convert git paths to repository relative forward slash paths.
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"');
    let normalized = trimmed.replace('\\', "/");
    match normalized.strip_prefix("./") {
        Some(stripped) => stripped.to_string(),
        None => normalized,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numstat_records() {
        let output = [
            format!(
                "{}abc|Ada|ada@example.com|2024-01-02T10:00:00+00:00|Add graph",
                RECORD_MARKER
            ),
            "12\t3\tsrc/graph.ts".to_string(),
            "-\t-\tassets/logo.png".to_string(),
            format!(
                "{}def|Grace|grace@example.com|2024-01-03T10:00:00+00:00|Fix bug",
                RECORD_MARKER
            ),
            "1\t0\tsrc/index.ts".to_string(),
        ]
        .join("\n");
        let commits = parse_numstat(&output);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].sha, "abc");
        assert_eq!(commits[0].author, "Ada");
        assert_eq!(commits[0].insertions, 12);
        assert_eq!(commits[0].deletions, 3);
        assert_eq!(commits[0].files.len(), 2);
        assert_eq!(commits[1].summary, "Fix bug");
    }

    #[test]
    fn parses_name_status_records() {
        let output = [
            format!(
                "{}abc|Ada|a@example.com|2024-01-02T10:00:00+00:00|Add",
                RECORD_MARKER
            ),
            "A\tsrc/new.ts".to_string(),
            "M\tsrc/graph.ts".to_string(),
        ]
        .join("\n");
        let statuses = parse_name_status(&output);
        let entries = statuses.get("abc").expect("commit");
        assert_eq!(entries.get("src/new.ts").map(String::as_str), Some("added"));
        assert_eq!(
            entries.get("src/graph.ts").map(String::as_str),
            Some("modified")
        );
    }

    #[test]
    fn normalizes_git_paths() {
        assert_eq!(normalize_path(".\\src\\main.rs"), "src/main.rs");
        assert_eq!(normalize_path("src/main.rs"), "src/main.rs");
        assert_eq!(normalize_path("./src/main.rs"), "src/main.rs");
    }
}
