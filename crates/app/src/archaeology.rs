//! Code Archaeology: the stored Git history of one file, with its
//! contributors, co-changes and graph relationships.
//!
//! History is file-level: symbol-level tracking would need parsing every
//! historical revision and is not claimed. Renames are not followed because the
//! Git walk runs with `--no-renames`. Co-change is a historical correlation,
//! never a dependency.

use std::collections::BTreeSet;

use codecursor_gitintel::RenameEvent;
use codecursor_storage::types::CoChange;
use serde::Serialize;

use crate::{AppError, AppService, Result};

/// Largest diff returned for one commit.
pub const MAX_DIFF_CHARS: usize = 512 * 1024;

/// Commits listed with per-commit churn detail.
pub const MAX_DETAILED_COMMITS: usize = 50;
/// Commits read for the path before the introduction is searched.
pub const MAX_HISTORY_COMMITS: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchaeologyCommit {
    pub sha: String,
    pub author: String,
    pub committed_at: String,
    pub summary: String,
    pub change_type: String,
    pub insertions: u32,
    pub deletions: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchaeologyContributor {
    pub author: String,
    pub commits: u32,
    pub share: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchaeologyView {
    pub repository: String,
    pub path: String,
    pub indexed: bool,
    pub commits: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub last_committed_at: Option<String>,
    /// Oldest stored commit touching the path, when there is one.
    pub introduction: Option<ArchaeologyCommit>,
    pub history: Vec<ArchaeologyCommit>,
    pub contributors: Vec<ArchaeologyContributor>,
    pub co_changes: Vec<CoChange>,
    /// Renames git followed for this path, newest first.
    pub renames: Vec<RenameEvent>,
    pub dependents: Vec<String>,
    pub dependencies: Vec<String>,
    pub limitations: Vec<String>,
}

/// One commit's diff for the selected path.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchaeologyDiffView {
    pub path: String,
    pub commit: String,
    pub diff: String,
    pub truncated: bool,
    pub limitations: Vec<String>,
}

impl AppService {
    /// Historical investigation of one indexed path.
    pub fn archaeology(&self, repository_id: i64, path: &str) -> Result<ArchaeologyView> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let files = self.database().all_files(repository_id)?;
        let indexed = files.iter().any(|file| file.path == path);
        let paths = vec![path.to_string()];
        let stats = self
            .database()
            .path_commit_stats(repository_id, &paths)?
            .into_iter()
            .next();
        let commits =
            self.database()
                .commits_for_paths(repository_id, &paths, MAX_HISTORY_COMMITS)?;

        let mut history = Vec::new();
        for commit in commits.iter().take(MAX_DETAILED_COMMITS) {
            let detail = self
                .database()
                .commit_files(commit.id)?
                .into_iter()
                .find(|file| file.path == path);
            history.push(ArchaeologyCommit {
                sha: commit.sha.clone(),
                author: commit.author.clone(),
                committed_at: commit.committed_at.clone(),
                summary: commit.summary.clone(),
                change_type: detail
                    .as_ref()
                    .map(|file| file.change_type.clone())
                    .unwrap_or_else(|| "modified".to_string()),
                insertions: detail.as_ref().map(|file| file.insertions).unwrap_or(0),
                deletions: detail.as_ref().map(|file| file.deletions).unwrap_or(0),
            });
        }

        let introduction = match commits.last() {
            Some(commit) => {
                let detail = self
                    .database()
                    .commit_files(commit.id)?
                    .into_iter()
                    .find(|file| file.path == path);
                Some(ArchaeologyCommit {
                    sha: commit.sha.clone(),
                    author: commit.author.clone(),
                    committed_at: commit.committed_at.clone(),
                    summary: commit.summary.clone(),
                    change_type: detail
                        .as_ref()
                        .map(|file| file.change_type.clone())
                        .unwrap_or_else(|| "modified".to_string()),
                    insertions: detail.as_ref().map(|file| file.insertions).unwrap_or(0),
                    deletions: detail.as_ref().map(|file| file.deletions).unwrap_or(0),
                })
            }
            None => None,
        };

        let contributors = self
            .ownership(repository_id, 500)
            .ok()
            .and_then(|view| view.files.into_iter().find(|file| file.path == path))
            .map(|file| {
                file.authors
                    .into_iter()
                    .map(|share| ArchaeologyContributor {
                        author: share.author,
                        commits: share.commits,
                        share: share.share,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let wanted: BTreeSet<&str> = [path].into_iter().collect();
        let co_changes = self
            .database()
            .co_changes(repository_id, 500)?
            .into_iter()
            .filter(|pair| {
                wanted.contains(pair.left.as_str()) || wanted.contains(pair.right.as_str())
            })
            .collect();

        let (dependents, dependencies) = match self.file_detail(repository_id, path, 1) {
            Ok(detail) => (detail.dependents, detail.dependencies),
            Err(_) => (Vec::new(), Vec::new()),
        };
        let renames =
            codecursor_gitintel::renames(std::path::Path::new(&repository.root), path, 50)
                .unwrap_or_default();

        Ok(ArchaeologyView {
            repository: repository.name,
            path: path.to_string(),
            indexed,
            commits: stats.as_ref().map(|entry| entry.commits).unwrap_or(0),
            insertions: stats.as_ref().map(|entry| entry.insertions).unwrap_or(0),
            deletions: stats.as_ref().map(|entry| entry.deletions).unwrap_or(0),
            last_committed_at: stats.and_then(|entry| entry.last_committed_at),
            introduction,
            history,
            contributors,
            co_changes,
            renames,
            dependencies,
            dependents,
            limitations: vec![
                "History is file-level: symbol tracking across revisions is not implemented.".to_string(),
                "Renames git can follow are listed, but history before a rename is not merged into this view."
                    .to_string(),
                "Only churn numbers are shown per commit; a code diff panel is not implemented yet.".to_string(),
                "Co-change is a historical correlation, not a dependency.".to_string(),
                format!("At most {MAX_HISTORY_COMMITS} commits are read and {MAX_DETAILED_COMMITS} listed with detail."),
            ],
        })
    }

    /// The unified diff of one stored commit for one path, capped and
    /// read-only (the repository is never modified).
    pub fn archaeology_diff(
        &self,
        repository_id: i64,
        path: &str,
        commit: &str,
    ) -> Result<ArchaeologyDiffView> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let diff = codecursor_gitintel::file_diff(
            std::path::Path::new(&repository.root),
            commit,
            path,
            MAX_DIFF_CHARS,
        )
        .map_err(|error| AppError::Invalid(error.to_string()))?;
        let truncated = diff.chars().count() >= MAX_DIFF_CHARS;
        Ok(ArchaeologyDiffView {
            path: path.to_string(),
            commit: commit.to_string(),
            diff,
            truncated,
            limitations: vec![
                "The diff comes from the Git CLI for this commit and path, capped at 512k characters."
                    .to_string(),
            ],
        })
    }
}
