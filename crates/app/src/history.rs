//! Sampled dependency history: the data behind the architecture time-lapse
//!
//! Every frame is a real reconstruction of one commit. The builder adds a git
//! worktree per sampled commit, indexes that worktree in memory, records the
//! graph shape and removes the worktree again, so a frame never touches the live
//! index and never borrows data from the present.

use std::path::{Path, PathBuf};
use std::process::Command;

use codecursor_indexer::{IndexOptions, IndexProgress};
use codecursor_scanner::CancellationToken;
use codecursor_storage::types::{HistoryFrame, HistorySkip};

use crate::views::{HistoryAvailability, HistoryView};
use crate::{AppError, AppService, Result};

/// Hard cap on frames: forty frames already shows a year of architectural drift.
pub const MAX_FRAMES: usize = 40;
/// Commits inspected on the first-parent path before sampling.
pub const COMMIT_WINDOW: usize = 400;
/// Largest graph stored per frame; beyond this the frame keeps counters only.
pub const MAX_NODES: usize = 4_000;
/// Largest edge list stored per frame.
pub const MAX_EDGES: usize = 20_000;

/// One commit on the first-parent path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitPoint {
    pub sha: String,
    pub committed_at: String,
    pub summary: String,
}

/// Reads the first-parent history, newest first.
///
/// `branch` restricts the walk to one branch or revision; it is verified with
/// `git rev-parse` before it is handed to `git log`.
pub fn read_commits(root: &Path, limit: usize, branch: Option<&str>) -> Result<Vec<CommitPoint>> {
    if !root.join(".git").exists() {
        return Ok(Vec::new());
    }
    let window = format!("-n{}", limit.clamp(1, COMMIT_WINDOW));
    let revision = match branch.filter(|value| !value.trim().is_empty()) {
        Some(branch) => {
            let spec = format!("{}^{{commit}}", branch.trim());
            let output = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["rev-parse", "--verify", "--quiet", &spec])
                .output()
                .map_err(|error| AppError::Invalid(format!("git could not be started: {error}")))?;
            if !output.status.success() {
                return Err(AppError::Invalid(format!(
                    "unknown branch or revision: {}",
                    branch
                )));
            }
            Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
        }
        None => None,
    };
    let mut command = Command::new("git");
    command.arg("-C").arg(root).args([
        "log",
        "--first-parent",
        "--no-color",
        "--format=%H\u{1f}%cI\u{1f}%s",
    ]);
    command.arg(&window);
    if let Some(revision) = revision {
        command.arg(revision);
    }
    let output = command
        .output()
        .map_err(|error| AppError::Invalid(format!("git could not be started: {error}")))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Invalid(format!(
            "git log failed: {}",
            detail.trim()
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut commits = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\u{1f}');
        let (Some(sha), Some(committed_at)) = (parts.next(), parts.next()) else {
            continue;
        };
        if sha.is_empty() {
            continue;
        }
        commits.push(CommitPoint {
            sha: sha.to_string(),
            committed_at: committed_at.to_string(),
            summary: parts.next().unwrap_or_default().to_string(),
        });
    }
    Ok(commits)
}

/// Evenly spaced positions into a newest-first commit list, returned oldest first.
pub fn sample_positions(available: usize, want: usize) -> Vec<usize> {
    if available == 0 || want == 0 {
        return Vec::new();
    }
    if want >= available {
        return (0..available).rev().collect();
    }
    if want == 1 {
        return vec![0];
    }
    let mut picks: Vec<usize> = (0..want)
        .map(|step| {
            // Round half up so equally spaced samples land on whole positions.
            (step * (available - 1) * 2 + (want - 1)) / (2 * (want - 1))
        })
        .collect();
    picks.reverse();
    picks
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

/// A detached worktree that always cleans itself up, even on panic.
pub(crate) struct Worktree<'a> {
    root: &'a Path,
    pub(crate) path: PathBuf,
}

impl<'a> Worktree<'a> {
    pub(crate) fn add(root: &'a Path, repository_id: i64, ordinal: u32, sha: &str) -> Result<Self> {
        let path =
            std::env::temp_dir().join(format!("codecursor-history-{repository_id}-{ordinal:02}"));
        // A crashed run can leave a stale registration behind.
        let _ = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["worktree", "remove", "--force"])
            .arg(&path)
            .output();
        let _ = std::fs::remove_dir_all(&path);
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["worktree", "add", "--detach", "--force"])
            .arg(&path)
            .arg(sha)
            .output()
            .map_err(|error| AppError::Invalid(format!("git worktree failed: {error}")))?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::Invalid(format!(
                "cannot check out {}: {}",
                short(sha),
                detail.trim()
            )));
        }
        Ok(Self { root, path })
    }
}

impl Drop for Worktree<'_> {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .arg("-C")
            .arg(self.root)
            .args(["worktree", "remove", "--force"])
            .arg(&self.path)
            .output();
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

impl AppService {
    /// Stored time-lapse for one repository.
    pub fn history(&self, repository_id: i64) -> Result<HistoryView> {
        let repository = self
            .database
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let frames = self.database.history(repository_id)?;
        let meta = self.database.history_meta(repository_id)?;
        let availability = availability(&frames, meta.as_ref());
        Ok(HistoryView {
            repository,
            availability,
            skipped: meta.map(|entry| entry.skipped).unwrap_or_default(),
            frames,
        })
    }

    /// Rebuild the time-lapse from git, one worktree per sampled commit.
    pub fn build_history(
        &self,
        repository_id: i64,
        cancel: &CancellationToken,
        progress: impl FnMut(IndexProgress),
    ) -> Result<HistoryView> {
        self.build_history_on(repository_id, None, cancel, progress)
    }

    /// Rebuild the time-lapse for one branch or revision.
    pub fn build_history_on(
        &self,
        repository_id: i64,
        branch: Option<&str>,
        cancel: &CancellationToken,
        mut progress: impl FnMut(IndexProgress),
    ) -> Result<HistoryView> {
        let repository = self
            .database
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let root = PathBuf::from(&repository.root);
        if !root.is_dir() {
            return Err(AppError::Invalid(format!(
                "{} is not a folder that exists",
                repository.root
            )));
        }

        progress(tick(0, 0, "reading git history"));
        let commits = read_commits(&root, COMMIT_WINDOW, branch)?;
        if commits.is_empty() {
            self.database.clear_history(repository_id)?;
            return self.history(repository_id);
        }

        let positions = sample_positions(commits.len(), MAX_FRAMES);
        let mut frames: Vec<HistoryFrame> = Vec::with_capacity(positions.len());
        let mut skipped: Vec<HistorySkip> = Vec::new();
        for (ordinal, position) in positions.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(codecursor_core::Error::Cancelled.into());
            }
            let commit = &commits[*position];
            progress(tick(
                ordinal,
                positions.len(),
                &format!("{} {}", short(&commit.sha), commit.summary),
            ));
            match self.frame_for(&root, repository_id, ordinal as u32, commit) {
                Ok(frame) => frames.push(frame),
                Err(error) => skipped.push(HistorySkip {
                    commit_sha: commit.sha.clone(),
                    reason: error.to_string(),
                }),
            }
        }

        if frames.is_empty() {
            return Err(AppError::Invalid(
                "no sampled commit could be reconstructed".to_string(),
            ));
        }
        self.database
            .replace_history(repository_id, &frames, commits.len(), &skipped)?;
        progress(tick(positions.len(), positions.len(), "history ready"));
        self.history(repository_id)
    }

    fn frame_for(
        &self,
        root: &Path,
        repository_id: i64,
        ordinal: u32,
        commit: &CommitPoint,
    ) -> Result<HistoryFrame> {
        let worktree = Worktree::add(root, repository_id, ordinal, &commit.sha)?;
        let service = AppService::in_memory()?;
        let options = IndexOptions {
            include_git: false,
            git_max_commits: 0,
            ..IndexOptions::default()
        };
        let report = service.index(&worktree.path, &options, &CancellationToken::new(), |_| {})?;
        let graph = service.load_graph(report.repository_id)?;
        let snapshot = graph.to_snapshot(MAX_NODES);
        let mut edges: Vec<(String, String)> = snapshot
            .edges
            .iter()
            .map(|edge| (edge.source.clone(), edge.target.clone()))
            .collect();
        let truncated = snapshot.truncated || edges.len() > MAX_EDGES;
        edges.truncate(MAX_EDGES);
        let cycles = graph.cycles();
        let counts = service.counts(report.repository_id)?;
        let health = crate::health_score_view(&report.quality.summary, &counts).score;
        Ok(HistoryFrame {
            ordinal,
            commit_sha: commit.sha.clone(),
            committed_at: commit.committed_at.clone(),
            summary: commit.summary.clone(),
            node_count: snapshot.nodes.len() as u32,
            edge_count: edges.len() as u32,
            cycle_count: cycles.len() as u32,
            cycle_members: cycles.iter().map(|cycle| cycle.size as u32).sum(),
            health,
            nodes: snapshot.nodes.iter().map(|node| node.id.clone()).collect(),
            edges,
            truncated,
        })
    }
}

fn tick(processed: usize, total: usize, message: &str) -> IndexProgress {
    IndexProgress {
        stage: "history".to_string(),
        processed,
        total,
        message: message.to_string(),
    }
}

fn availability(
    frames: &[HistoryFrame],
    meta: Option<&codecursor_storage::types::HistoryMeta>,
) -> HistoryAvailability {
    let built_at = meta.map(|entry| entry.built_at.clone());
    let commits = meta.map(|entry| entry.commits).unwrap_or(0);
    let reason = if frames.len() >= 2 {
        None
    } else if commits == 0 {
        Some("this repository has no commits on its first-parent path".to_string())
    } else if frames.is_empty() {
        Some("the time-lapse has not been built yet".to_string())
    } else {
        Some("a single commit is not a time-lapse yet".to_string())
    };
    HistoryAvailability {
        available: reason.is_none(),
        reason,
        built_at,
        commits,
        sampled: frames.len() as u32,
        oldest: frames.first().map(|frame| frame.committed_at.clone()),
        newest: frames.last().map(|frame| frame.committed_at.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_covers_both_ends() {
        assert_eq!(sample_positions(10, 4), vec![9, 6, 3, 0]);
        assert_eq!(
            sample_positions(10, 10),
            (0..10).rev().collect::<Vec<usize>>()
        );
        assert_eq!(sample_positions(10, 3), vec![9, 5, 0]);
        assert_eq!(sample_positions(0, 5), Vec::<usize>::new());
        assert_eq!(sample_positions(5, 0), Vec::<usize>::new());
        assert_eq!(sample_positions(7, 1), vec![0]);
    }

    #[test]
    fn availability_explains_an_empty_history() {
        let availability = availability(&[], None);
        assert!(!availability.available);
        assert_eq!(availability.sampled, 0);
        assert!(availability.reason.is_some());
    }
}
