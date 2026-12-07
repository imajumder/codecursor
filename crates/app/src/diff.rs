//! Commit to commit differences.
//!
//! The file list comes from the git CLI (validated revisions, read-only). When
//! the graph delta is requested, both commits are checked out into temporary
//! worktrees, indexed into throwaway in-memory databases and compared, so an
//! added or removed import is a real relationship of that commit and not a
//! guess from the present snapshot.

use std::collections::BTreeMap;
use std::path::Path;

use codecursor_indexer::{changed_files, resolve_revision, IndexOptions};
use codecursor_scanner::CancellationToken;
use codecursor_storage::types::{EdgeRecord, ImportRecord};

use crate::history::Worktree;
use crate::views::{CommitDiff, CommitGraphDiff, EdgeDelta, ImportDelta, PathChange};
use crate::{AppError, AppService, Result};

/// Worktree ordinals reserved for a commit diff (history uses 0..40).
const BASE_ORDINAL: u32 = 90;
const HEAD_ORDINAL: u32 = 91;

impl AppService {
    /// Difference between two commits: files always, graph relationships on request.
    pub fn commit_diff(
        &self,
        repository_id: i64,
        base: &str,
        head: &str,
        include_graph: bool,
    ) -> Result<CommitDiff> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let root = std::path::PathBuf::from(&repository.root);
        if !root.is_dir() {
            return Err(AppError::Invalid(format!(
                "{} is not a folder that exists",
                repository.root
            )));
        }
        let base_sha =
            resolve_revision(&root, base).map_err(|error| AppError::Invalid(error.to_string()))?;
        let head_sha =
            resolve_revision(&root, head).map_err(|error| AppError::Invalid(error.to_string()))?;

        let files: Vec<PathChange> = changed_files(&root, &base_sha, &head_sha)
            .map_err(|error| AppError::Invalid(error.to_string()))?
            .into_iter()
            .map(|change| PathChange {
                path: change.path,
                change_type: change.change_type,
            })
            .collect();

        let graph = if include_graph {
            let base_side = self.reconstruct(&root, repository_id, BASE_ORDINAL, &base_sha)?;
            let head_side = self.reconstruct(&root, repository_id, HEAD_ORDINAL, &head_sha)?;
            Some(compare(base_side, head_side))
        } else {
            None
        };

        Ok(CommitDiff {
            base: base_sha,
            head: head_sha,
            files,
            graph,
        })
    }

    /// Index one commit in a temporary worktree and return its relationships.
    fn reconstruct(
        &self,
        root: &Path,
        repository_id: i64,
        ordinal: u32,
        sha: &str,
    ) -> Result<(Vec<ImportRecord>, Vec<EdgeRecord>, u32, u32)> {
        let worktree = Worktree::add(root, repository_id, ordinal, sha)?;
        let service = AppService::in_memory()?;
        let options = IndexOptions {
            include_git: false,
            git_max_commits: 0,
            ..IndexOptions::default()
        };
        let report = service.index(&worktree.path, &options, &CancellationToken::new(), |_| {})?;
        let imports = service.database().all_imports(report.repository_id)?;
        let edges = service.database().all_edges(report.repository_id)?;
        let counts = service.counts(report.repository_id)?;
        Ok((imports, edges, counts.files, counts.edges))
    }
}

type Side = (Vec<ImportRecord>, Vec<EdgeRecord>, u32, u32);

fn compare(base: Side, head: Side) -> CommitGraphDiff {
    let (base_imports, base_edges, nodes_base, edges_base) = base;
    let (head_imports, head_edges, nodes_head, edges_head) = head;

    let base_imports: BTreeMap<String, ImportDelta> = base_imports
        .iter()
        .map(|import| (import_key(import), import_delta(import)))
        .collect();
    let head_imports: BTreeMap<String, ImportDelta> = head_imports
        .iter()
        .map(|import| (import_key(import), import_delta(import)))
        .collect();
    let base_edges: BTreeMap<String, EdgeDelta> = base_edges
        .iter()
        .map(|edge| (edge_key(edge), edge_delta(edge)))
        .collect();
    let head_edges: BTreeMap<String, EdgeDelta> = head_edges
        .iter()
        .map(|edge| (edge_key(edge), edge_delta(edge)))
        .collect();

    CommitGraphDiff {
        imports_added: difference(&head_imports, &base_imports),
        imports_removed: difference(&base_imports, &head_imports),
        edges_added: difference(&head_edges, &base_edges),
        edges_removed: difference(&base_edges, &head_edges),
        nodes_base,
        nodes_head,
        edges_base,
        edges_head,
    }
}

/// Values of `right` whose key is not in `left`.
fn difference<T: Clone>(right: &BTreeMap<String, T>, left: &BTreeMap<String, T>) -> Vec<T> {
    right
        .iter()
        .filter(|(key, _)| !left.contains_key(*key))
        .map(|(_, value)| value.clone())
        .collect()
}

fn import_key(import: &ImportRecord) -> String {
    format!(
        "{}#{}#{}#{}#{}",
        import.path,
        import.line,
        import.specifier,
        import.status,
        import.target.as_deref().unwrap_or("")
    )
}

fn import_delta(import: &ImportRecord) -> ImportDelta {
    ImportDelta {
        path: import.path.clone(),
        line: import.line,
        specifier: import.specifier.clone(),
        status: import.status.clone(),
        target: import.target.clone(),
    }
}

fn edge_key(edge: &EdgeRecord) -> String {
    format!(
        "{}#{}#{}#{}",
        edge.source, edge.line, edge.target, edge.kind
    )
}

fn edge_delta(edge: &EdgeRecord) -> EdgeDelta {
    EdgeDelta {
        source: edge.source.clone(),
        target: edge.target.clone(),
        kind: edge.kind.clone(),
        line: edge.line,
    }
}
