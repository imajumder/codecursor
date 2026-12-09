//! Change Radar: evidence-backed impact of a pending change.
//!
//! Every value comes from git (the changed paths), the stored dependency graph
//! (dependents), the architecture policy engine, the coverage import or the
//! stored commit history. The classification is deterministic and documented:
//!
//! * `critical` - an error-severity architecture violation touches the change,
//!   a cycle lies on the path, or there are 10 or more direct dependents;
//! * `high` - 5 or more direct dependents, or 50 or more affected files;
//! * `moderate` - 10 or more affected files;
//! * `low` - otherwise.
//!
//! This is the *potential* change impact of the static graph. It is not a
//! defect prediction and it does not simulate runtime behaviour.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use codecursor_architecture::Violation;
use codecursor_storage::types::CoChange;
use serde::{Deserialize, Serialize};

use crate::coverage::CoverageReport;
use crate::{AppError, AppService, Result};

/// Changed files analysed per request; git can return a whole branch diff.
pub const MAX_CHANGED_FILES: usize = 50;
/// Candidate tests listed per request.
pub const MAX_TESTS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChangedFile {
    pub path: String,
    pub change_type: String,
    pub indexed: bool,
    pub direct: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AffectedFile {
    pub path: String,
    pub depth: u32,
    /// The changed file whose blast radius reached this file first.
    pub via: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RiskFactor {
    pub id: String,
    pub label: String,
    pub value: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CandidateTest {
    pub path: String,
    /// `PARSED` or `INFERRED`; never a claim that the test will fail.
    pub confidence: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverageSummary {
    pub format: String,
    pub files: usize,
    pub lines_total: u32,
    pub lines_hit: u32,
    pub rate: f64,
    /// Missed lines inside the changed files.
    pub changed_missed: u32,
    /// Files mapped onto an indexed path.
    pub remapped: usize,
    /// Report paths with no indexed match.
    pub unmatched: Vec<String>,
    /// Report paths matching several indexed files; never assigned.
    pub ambiguous: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChangeRadarView {
    pub repository: String,
    /// `working_tree`, `staged` or `range`.
    pub scope: String,
    pub base: Option<String>,
    pub target: Option<String>,
    pub changed: Vec<ChangedFile>,
    pub affected: Vec<AffectedFile>,
    pub direct: usize,
    pub indirect: usize,
    pub affected_total: usize,
    pub max_depth: u32,
    pub cycles: usize,
    pub classification: String,
    pub factors: Vec<RiskFactor>,
    pub violations: Vec<Violation>,
    pub tests: Vec<CandidateTest>,
    pub coverage: Option<CoverageSummary>,
    pub limitations: Vec<String>,
}

fn git_error(error: codecursor_gitintel::GitError) -> AppError {
    AppError::Invalid(error.to_string())
}

/// Lower-confidence name-based test detection; the reason is always reported.
pub(crate) fn is_test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    lower.contains("/tests/")
        || lower.starts_with("tests/")
        || lower.contains("/test/")
        || lower.starts_with("test/")
        || lower.contains("/__tests__/")
        || name.starts_with("test_")
        || name.ends_with("_test.rs")
        || name.ends_with("_test.go")
        || name.ends_with("_test.py")
        || name.ends_with(".test.ts")
        || name.ends_with(".test.tsx")
        || name.ends_with(".test.js")
        || name.ends_with(".spec.ts")
        || name.ends_with(".spec.tsx")
        || name.ends_with(".spec.js")
}

pub(crate) fn source_stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name).to_lowercase()
}

pub(crate) fn test_stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.split('.').next().unwrap_or(name);
    name.trim_start_matches("test_")
        .trim_end_matches("_test")
        .to_lowercase()
}

impl AppService {
    /// Potential impact of a pending change.
    ///
    /// `base`/`target` select a revision range; otherwise the working tree (or
    /// the index when `staged`) is diffed. `coverage` is an already imported
    /// report remapped to repository paths.
    pub fn change_radar(
        &self,
        repository_id: i64,
        base: Option<&str>,
        target: Option<&str>,
        staged: bool,
        depth: usize,
        coverage: Option<&CoverageReport>,
    ) -> Result<ChangeRadarView> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let root = Path::new(&repository.root);
        let depth = depth.clamp(1, 8);

        let (scope, base_sha, target_sha, changes) = match (base, target) {
            (Some(base), Some(target)) => {
                let base_sha =
                    codecursor_gitintel::resolve_revision(root, base).map_err(git_error)?;
                let target_sha =
                    codecursor_gitintel::resolve_revision(root, target).map_err(git_error)?;
                let changes = codecursor_gitintel::changed_files(root, &base_sha, &target_sha)
                    .map_err(git_error)?;
                ("range", Some(base_sha), Some(target_sha), changes)
            }
            _ => {
                let changes =
                    codecursor_gitintel::working_tree_changes(root, staged).map_err(git_error)?;
                (
                    if staged { "staged" } else { "working_tree" },
                    None,
                    None,
                    changes,
                )
            }
        };

        let graph = self.load_graph(repository_id)?;
        let files = self.database().all_files(repository_id)?;
        let edges = self.database().all_edges(repository_id)?;
        let hot = self.database().hot_files(repository_id, 1000)?;
        let churn: BTreeMap<&str, u32> = hot
            .iter()
            .map(|entry| (entry.path.as_str(), entry.commits))
            .collect();
        let indexed: BTreeSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
        let changed_paths: BTreeSet<String> =
            changes.iter().map(|change| change.path.clone()).collect();

        let mut affected: BTreeMap<String, (u32, String)> = BTreeMap::new();
        let mut direct: BTreeSet<String> = BTreeSet::new();
        let mut cycles: BTreeSet<String> = BTreeSet::new();
        let mut changed_views = Vec::new();
        let mut max_depth = 0u32;

        for change in changes.iter().take(MAX_CHANGED_FILES) {
            let is_indexed = indexed.contains(change.path.as_str());
            let mut direct_here = 0;
            let mut total_here = 0;
            if is_indexed {
                let report = graph.impact(&change.path, depth);
                direct_here = report.direct_dependents.len();
                total_here = report.total_affected;
                for dependent in &report.direct_dependents {
                    direct.insert(dependent.clone());
                }
                for (level, entries) in &report.by_depth {
                    let level = *level as u32;
                    max_depth = max_depth.max(level);
                    for path in entries {
                        if changed_paths.contains(path) {
                            continue;
                        }
                        let slot = affected
                            .entry(path.clone())
                            .or_insert((level, change.path.clone()));
                        if level < slot.0 {
                            *slot = (level, change.path.clone());
                        }
                    }
                }
                for cycle in &report.cycles {
                    cycles.insert(cycle.files.join(" -> "));
                }
            }
            changed_views.push(ChangedFile {
                path: change.path.clone(),
                change_type: change.change_type.clone(),
                indexed: is_indexed,
                direct: direct_here,
                total: total_here,
            });
        }
        direct.retain(|path| !changed_paths.contains(path));
        let affected_total = affected.len();
        let indirect = affected
            .keys()
            .filter(|path| !direct.contains(*path))
            .count();
        let affected_list: Vec<AffectedFile> = affected
            .iter()
            .map(|(path, (depth, via))| AffectedFile {
                path: path.clone(),
                depth: *depth,
                via: via.clone(),
            })
            .collect();

        let mut limitations = vec![
            "Impact is computed from the stored graph of the last index, not from a live re-index."
                .to_string(),
            "Untracked files are not part of uncommitted changes.".to_string(),
            "API entry points are not identified yet, so they are not part of the impact."
                .to_string(),
        ];
        if changes.len() > MAX_CHANGED_FILES {
            limitations.push(format!(
                "Only the first {MAX_CHANGED_FILES} changed files were analysed."
            ));
        }
        if max_depth >= depth as u32 {
            limitations.push(format!(
                "The depth limit ({depth}) was reached; deeper dependents may exist."
            ));
        }

        let relevant: BTreeSet<&str> = changed_paths
            .iter()
            .map(String::as_str)
            .chain(affected.keys().map(String::as_str))
            .collect();
        let mut violations: Vec<Violation> = Vec::new();
        match self.architecture_check(repository_id) {
            Ok(check) => {
                for violation in check.report.violations {
                    let touches = relevant.contains(violation.source.as_str())
                        || relevant.contains(violation.target.as_str())
                        || violation
                            .path
                            .iter()
                            .any(|item| relevant.contains(item.as_str()));
                    if touches {
                        violations.push(violation);
                    }
                }
            }
            Err(_) => limitations.push(
                "No valid architecture policy, so architecture impact was not evaluated."
                    .to_string(),
            ),
        }

        let mut imports_of: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &edges {
            imports_of
                .entry(edge.source.as_str())
                .or_default()
                .insert(edge.target.as_str());
        }
        let affected_names: BTreeSet<&str> = affected.keys().map(String::as_str).collect();
        let mut candidates: BTreeMap<String, (String, String)> = BTreeMap::new();
        for test in files.iter().filter(|file| is_test_path(&file.path)) {
            let targets = imports_of.get(test.path.as_str());
            let mut best: Option<(&str, String)> = None;
            if let Some(targets) = targets {
                for changed in &changed_paths {
                    if targets.contains(changed.as_str()) {
                        best = Some(("PARSED", format!("imports changed file `{changed}`")));
                        break;
                    }
                }
                if best.is_none() {
                    for target in targets {
                        if affected_names.contains(target) {
                            best = Some(("INFERRED", format!("imports affected file `{target}`")));
                            break;
                        }
                    }
                }
            }
            if best.is_none() {
                let stem = test_stem(&test.path);
                if !stem.is_empty() {
                    if let Some(changed) =
                        changed_paths.iter().find(|path| source_stem(path) == stem)
                    {
                        best = Some(("INFERRED", format!("name matches `{changed}` (heuristic)")));
                    }
                }
            }
            if let Some((confidence, reason)) = best {
                candidates.insert(test.path.clone(), (confidence.to_string(), reason));
            }
        }
        let mut tests: Vec<CandidateTest> = candidates
            .into_iter()
            .map(|(path, (confidence, reason))| CandidateTest {
                path,
                confidence,
                reason,
            })
            .collect();
        tests.sort_by(|left, right| {
            left.confidence
                .cmp(&right.confidence)
                .then_with(|| left.path.cmp(&right.path))
        });
        tests.truncate(MAX_TESTS);

        let churn_total: u32 = changed_views
            .iter()
            .map(|change| churn.get(change.path.as_str()).copied().unwrap_or(0))
            .sum();

        let coverage_summary = coverage.map(|report| {
            let changed_missed: u32 = changed_views
                .iter()
                .map(|change| {
                    report
                        .file(&change.path)
                        .map(|file| file.missed_lines.len() as u32)
                        .unwrap_or(0)
                })
                .sum();
            CoverageSummary {
                format: report.format.clone(),
                files: report.files.len(),
                lines_total: report.lines_total,
                lines_hit: report.lines_hit,
                rate: report.rate(),
                changed_missed,
                remapped: report.remapped,
                unmatched: report.unmatched.clone(),
                ambiguous: report.ambiguous.clone(),
            }
        });
        if coverage.is_none() {
            limitations.push(
                "No coverage report was supplied, so test coverage gaps are unknown.".to_string(),
            );
        }

        let error_violations = violations
            .iter()
            .filter(|violation| violation.severity == "error")
            .count();
        let classification = if error_violations > 0 || !cycles.is_empty() || direct.len() >= 10 {
            "critical"
        } else if direct.len() >= 5 || affected_total >= 50 {
            "high"
        } else if affected_total >= 10 {
            "moderate"
        } else {
            "low"
        };

        let mut factors = vec![
            RiskFactor {
                id: "changed".to_string(),
                label: "Changed files".to_string(),
                value: changed_views.len().to_string(),
                detail: "paths reported by git".to_string(),
            },
            RiskFactor {
                id: "direct".to_string(),
                label: "Direct dependents".to_string(),
                value: direct.len().to_string(),
                detail: "files importing a changed file".to_string(),
            },
            RiskFactor {
                id: "indirect".to_string(),
                label: "Indirect dependents".to_string(),
                value: indirect.to_string(),
                detail: "further files reached through the graph".to_string(),
            },
            RiskFactor {
                id: "depth".to_string(),
                label: "Deepest path".to_string(),
                value: max_depth.to_string(),
                detail: format!("hops from a changed file (limit {depth})"),
            },
            RiskFactor {
                id: "cycles".to_string(),
                label: "Cycles on path".to_string(),
                value: cycles.len().to_string(),
                detail: "distinct cycles reached from the changes".to_string(),
            },
            RiskFactor {
                id: "violations".to_string(),
                label: "Architecture violations".to_string(),
                value: violations.len().to_string(),
                detail: format!("{error_violations} error severity"),
            },
            RiskFactor {
                id: "churn".to_string(),
                label: "Historical changes".to_string(),
                value: churn_total.to_string(),
                detail: "stored commits touching the changed files".to_string(),
            },
            RiskFactor {
                id: "tests".to_string(),
                label: "Candidate tests".to_string(),
                value: tests.len().to_string(),
                detail: "statically related, not a guarantee they fail".to_string(),
            },
        ];
        if let Some(summary) = &coverage_summary {
            factors.push(RiskFactor {
                id: "coverage".to_string(),
                label: "Uncovered changed lines".to_string(),
                value: summary.changed_missed.to_string(),
                detail: "changed lines with no recorded coverage hit".to_string(),
            });
        }

        Ok(ChangeRadarView {
            repository: repository.name,
            scope: scope.to_string(),
            base: base_sha,
            target: target_sha,
            changed: changed_views,
            affected: affected_list,
            direct: direct.len(),
            indirect,
            affected_total,
            max_depth,
            cycles: cycles.len(),
            classification: classification.to_string(),
            factors,
            violations,
            tests,
            coverage: coverage_summary,
            limitations,
        })
    }
}

/// One contributor's share of a file's commits.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContributorShare {
    pub author: String,
    pub commits: u32,
    pub share: f64,
}

/// Churn and contributors of one changed path.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PathHistory {
    pub path: String,
    pub commits: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub last_committed_at: Option<String>,
    pub contributors: Vec<ContributorShare>,
}

/// Historical evidence for a change, read from the stored Git snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChangeHistoryView {
    pub paths: Vec<PathHistory>,
    pub commits: Vec<crate::CommitRecord>,
    pub co_changes: Vec<CoChange>,
    pub limitations: Vec<String>,
}

impl AppService {
    /// Git history evidence for the paths of a change: churn per path,
    /// contributors from the ownership analysis, recent commits and co-change
    /// pairs. All of it is historical correlation, not proof of dependency.
    pub fn change_history(
        &self,
        repository_id: i64,
        paths: &[String],
        limit: usize,
    ) -> Result<ChangeHistoryView> {
        self.database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let stats = self.database().path_commit_stats(repository_id, paths)?;
        let commits =
            self.database()
                .commits_for_paths(repository_id, paths, limit.clamp(1, 100))?;
        let ownership = self.ownership(repository_id, 500).ok();
        let paths_view: Vec<PathHistory> = stats
            .into_iter()
            .map(|stat| {
                let contributors = ownership
                    .as_ref()
                    .and_then(|view| view.files.iter().find(|file| file.path == stat.path))
                    .map(|file| {
                        file.authors
                            .iter()
                            .map(|share| ContributorShare {
                                author: share.author.clone(),
                                commits: share.commits,
                                share: share.share,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                PathHistory {
                    path: stat.path,
                    commits: stat.commits,
                    insertions: stat.insertions,
                    deletions: stat.deletions,
                    last_committed_at: stat.last_committed_at,
                    contributors,
                }
            })
            .collect();
        let wanted: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
        let co_changes = self
            .database()
            .co_changes(repository_id, 500)?
            .into_iter()
            .filter(|pair| {
                wanted.contains(pair.left.as_str()) || wanted.contains(pair.right.as_str())
            })
            .collect();
        Ok(ChangeHistoryView {
            paths: paths_view,
            commits,
            co_changes,
            limitations: vec![
                "History is read from the stored Git snapshot; commits after the last index are not included."
                    .to_string(),
                "Contributors are the commit authors of the indexed history."
                    .to_string(),
                "Co-change is a historical correlation, not a dependency.".to_string(),
            ],
        })
    }
}

/// Renders a change report as Markdown. Formatting only: every value comes
/// from the analysed view, nothing is recomputed.
pub fn change_report_markdown(view: &ChangeRadarView) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Change Radar - {} impact\n\n",
        view.classification
    ));
    out.push_str(&format!("Repository: `{}`\n\n", view.repository));
    out.push_str(&format!("- Scope: `{}`\n", view.scope));
    if let Some(base) = &view.base {
        out.push_str(&format!("- Base: `{base}`\n"));
    }
    if let Some(target) = &view.target {
        out.push_str(&format!("- Target: `{target}`\n"));
    }
    out.push_str(&format!(
        "- Changed files: {}\n- Direct dependents: {}\n- Indirect dependents: {}\n- Affected files: {}\n- Cycles on path: {}\n- Max depth: {}\n\n",
        view.changed.len(),
        view.direct,
        view.indirect,
        view.affected_total,
        view.cycles,
        view.max_depth
    ));

    out.push_str("## Contributing factors\n\n| Factor | Value | Detail |\n| --- | --- | --- |\n");
    for factor in &view.factors {
        out.push_str(&format!(
            "| {} | {} | {} |\n",
            factor.label, factor.value, factor.detail
        ));
    }

    out.push_str(
        "\n## Changed files\n\n| Change | Path | Indexed | Direct | Total |\n| --- | --- | --- | --- | --- |\n",
    );
    for entry in &view.changed {
        out.push_str(&format!(
            "| {} | `{}` | {} | {} | {} |\n",
            entry.change_type,
            entry.path,
            if entry.indexed { "yes" } else { "no" },
            entry.direct,
            entry.total
        ));
    }

    out.push_str("\n## Affected files\n\n");
    if view.affected.is_empty() {
        out.push_str("None.\n");
    } else {
        for entry in view.affected.iter().take(100) {
            out.push_str(&format!(
                "- depth {}: `{}` (via `{}`)\n",
                entry.depth, entry.path, entry.via
            ));
        }
    }

    out.push_str("\n## Architecture violations\n\n");
    if view.violations.is_empty() {
        out.push_str("None.\n");
    } else {
        for violation in view.violations.iter().take(50) {
            out.push_str(&format!(
                "- [{}] {}: {}\n  - path: `{}`\n",
                violation.severity,
                violation.rule_id,
                violation.message,
                violation.path.join(" -> ")
            ));
        }
    }

    out.push_str("\n## Candidate tests\n\n");
    if view.tests.is_empty() {
        out.push_str("None.\n");
    } else {
        for test in view.tests.iter().take(50) {
            out.push_str(&format!(
                "- [{}] `{}` - {}\n",
                test.confidence, test.path, test.reason
            ));
        }
    }

    if let Some(coverage) = &view.coverage {
        out.push_str(&format!(
            "\n## Coverage\n\n- Format: {}\n- Lines: {}/{}\n- Remapped files: {}\n- Uncovered changed lines: {}\n- Ambiguous paths: {}\n- Unmatched paths: {}\n",
            coverage.format,
            coverage.lines_hit,
            coverage.lines_total,
            coverage.remapped,
            coverage.changed_missed,
            coverage.ambiguous.len(),
            coverage.unmatched.len()
        ));
    }

    out.push_str("\n## Limitations\n\n");
    for item in &view.limitations {
        out.push_str(&format!("- {item}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paths_are_recognised_without_matching_ordinary_names() {
        assert!(is_test_path("src/engine.test.ts"));
        assert!(is_test_path("crates/app/tests/service.rs"));
        assert!(is_test_path("tests/test_engine.py"));
        assert!(!is_test_path("src/testing_helpers.ts"));
        assert!(!is_test_path("src/engine.ts"));
    }

    #[test]
    fn stems_connect_test_and_source_names() {
        assert_eq!(source_stem("src/engine.ts"), "engine");
        assert_eq!(test_stem("src/engine.test.ts"), "engine");
        assert_eq!(test_stem("tests/test_engine.py"), "engine");
        assert_eq!(test_stem("src/engine_test.rs"), "engine");
    }
}
