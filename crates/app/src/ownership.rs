//! Code ownership and bus factor.
//!
//! Ownership is read from the stored git history (commit authors and the files
//! each commit touched) joined with the current snapshot. Nothing is inferred:
//! a file without commits has no owner.
//!
//! Definitions, fixed so the numbers are comparable between runs:
//! * a file's bus factor is the smallest number of its authors that together
//!   made at least 80% of its commits;
//! * the repository bus factor is the smallest number of authors that together
//!   touched at least half of the committed files;
//! * a file is a knowledge risk when one author owns it and at least
//!   [`RISK_DEPENDENTS`] files depend on it.

use std::collections::{BTreeMap, BTreeSet};

use codecursor_storage::types::RepositoryRecord;

use crate::views::{AuthorShare, FileOwnership, OwnershipView};
use crate::{AppService, Result};

/// Fan-in above which single-author ownership becomes a risk.
pub const RISK_DEPENDENTS: u32 = 3;
/// Share of commits that defines a file's bus factor.
pub const FILE_COVERAGE: f64 = 0.8;
/// Share of files that defines the repository bus factor.
pub const REPO_COVERAGE: f64 = 0.5;

/// Smallest number of counts (sorted descending) that reaches the coverage.
pub fn covering_count(counts: &[u32], coverage: f64) -> u32 {
    let total: u32 = counts.iter().sum();
    if total == 0 {
        return 0;
    }
    let mut sorted: Vec<u32> = counts.to_vec();
    sorted.sort_unstable_by(|left, right| right.cmp(left));
    let mut covered = 0u32;
    for (index, count) in sorted.iter().enumerate() {
        covered += count;
        if f64::from(covered) / f64::from(total) >= coverage {
            return index as u32 + 1;
        }
    }
    sorted.len() as u32
}

impl AppService {
    /// Per file contributor counts, ownership shares and the repository bus factor.
    pub fn ownership(&self, repository_id: i64, limit: usize) -> Result<OwnershipView> {
        let repository: RepositoryRecord = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| crate::AppError::RepositoryNotFound(repository_id.to_string()))?;
        let files = self.database().all_files(repository_id)?;
        let dependents: BTreeMap<&str, u32> = files
            .iter()
            .map(|file| (file.path.as_str(), file.dependent_count))
            .collect();

        // path -> author -> commits
        let mut touched: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        let commit_count = self.database().commit_count(repository_id)? as usize;
        if commit_count > 0 {
            for commit in self.database().commits(repository_id, commit_count)? {
                for file in self.database().commit_files(commit.id)? {
                    if !dependents.contains_key(file.path.as_str()) {
                        continue; // deleted files have no owner in the snapshot
                    }
                    *touched
                        .entry(file.path)
                        .or_default()
                        .entry(commit.author.clone())
                        .or_insert(0) += 1;
                }
            }
        }

        let mut all_authors: BTreeSet<String> = BTreeSet::new();
        let mut author_files: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut rows: Vec<FileOwnership> = Vec::new();
        for file in &files {
            let authors = touched.get(&file.path).cloned().unwrap_or_default();
            let mut shares: Vec<AuthorShare> = authors
                .iter()
                .map(|(author, commits)| {
                    all_authors.insert(author.clone());
                    author_files
                        .entry(author.clone())
                        .or_default()
                        .insert(file.path.clone());
                    AuthorShare {
                        author: author.clone(),
                        commits: *commits,
                        share: 0.0,
                    }
                })
                .collect();
            let total: u32 = shares.iter().map(|share| share.commits).sum();
            for share in shares.iter_mut() {
                share.share = if total == 0 {
                    0.0
                } else {
                    f64::from(share.commits) / f64::from(total)
                };
            }
            shares.sort_by(|left, right| {
                right
                    .commits
                    .cmp(&left.commits)
                    .then_with(|| left.author.cmp(&right.author))
            });
            let counts: Vec<u32> = shares.iter().map(|share| share.commits).collect();
            let bus_factor = covering_count(&counts, FILE_COVERAGE);
            let top_author = shares.first().map(|share| share.author.clone());
            let top_share = shares.first().map(|share| share.share).unwrap_or(0.0);
            let fan_in = dependents.get(file.path.as_str()).copied().unwrap_or(0);
            rows.push(FileOwnership {
                path: file.path.clone(),
                commits: total,
                authors: shares,
                bus_factor,
                top_author,
                top_share,
                dependents: fan_in,
                risk: bus_factor == 1 && counts.len() == 1 && fan_in >= RISK_DEPENDENTS,
            });
        }

        rows.sort_by(|left, right| {
            right
                .dependents
                .cmp(&left.dependents)
                .then_with(|| right.commits.cmp(&left.commits))
                .then_with(|| left.path.cmp(&right.path))
        });
        let risky_files: Vec<String> = rows
            .iter()
            .filter(|row| row.risk)
            .map(|row| row.path.clone())
            .collect();

        // Greedy coverage of the committed files by author.
        let committed_files: BTreeSet<&String> = touched.keys().collect();
        let mut ordered: Vec<(&String, &BTreeSet<String>)> = author_files.iter().collect();
        ordered.sort_by(|left, right| {
            right
                .1
                .len()
                .cmp(&left.1.len())
                .then_with(|| left.0.cmp(right.0))
        });
        let mut covered: BTreeSet<&String> = BTreeSet::new();
        let mut bus_factor = 0u32;
        for (_, files) in &ordered {
            bus_factor += 1;
            covered.extend(files.iter());
            if !committed_files.is_empty()
                && covered.len() as f64 >= committed_files.len() as f64 * REPO_COVERAGE
            {
                break;
            }
        }
        if committed_files.is_empty() {
            bus_factor = 0;
        }

        let kept: Vec<FileOwnership> = rows.into_iter().take(limit.clamp(1, 5000)).collect();
        Ok(OwnershipView {
            repository,
            bus_factor,
            contributors: all_authors.len() as u32,
            risky_files,
            files: kept,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covering_count_finds_the_smallest_team() {
        assert_eq!(covering_count(&[10], 0.8), 1);
        assert_eq!(covering_count(&[6, 4], 0.8), 2);
        assert_eq!(covering_count(&[9, 1], 0.8), 1);
        assert_eq!(covering_count(&[5, 3, 2], 0.5), 1);
        assert_eq!(covering_count(&[], 0.8), 0);
    }
}
