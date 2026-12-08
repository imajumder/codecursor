//! Architecture Drift: structural change between stored time-lapse frames.
//!
//! A frame is a reconstruction of one real commit, so comparing frames compares
//! real revisions. Definitions are fixed and documented:
//!
//! * density = resolved edges / files (0 when there are no files);
//! * max fan-in / fan-out = the largest number of distinct importers /
//!   imported files of one file, self edges excluded;
//! * compliance = the Architecture Constitution's formula, evaluated against
//!   the frame's file and edge list (external dependencies are not stored in
//!   frames, so restricted-external rules are not part of a historical score).
//!
//! Only stored data is reported. Symbol counts and quality findings are not
//! stored per frame and are therefore absent, not estimated.

use std::collections::{BTreeMap, BTreeSet};

use codecursor_architecture::{cycle_groups, evaluate, GraphInput, Policy, Violation};
use serde::Serialize;

use crate::{AppError, AppService, Result};

/// Edge and cycle samples kept in one comparison.
const SAMPLE: usize = 40;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DriftFrame {
    pub ordinal: u32,
    pub commit_sha: String,
    pub committed_at: String,
    pub summary: String,
    pub files: u32,
    pub edges: u32,
    pub cycles: u32,
    pub cycle_members: u32,
    pub health: u32,
    pub density: f64,
    pub max_fan_in: u32,
    pub max_fan_out: u32,
    pub compliance: Option<f64>,
    pub violations: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ViolationSummary {
    pub rule_id: String,
    pub severity: String,
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DriftComparison {
    pub from: u32,
    pub to: u32,
    pub files_delta: i64,
    pub edges_delta: i64,
    pub cycles_delta: i64,
    pub cycle_members_delta: i64,
    pub health_delta: i64,
    pub density_from: f64,
    pub density_to: f64,
    pub compliance_from: Option<f64>,
    pub compliance_to: Option<f64>,
    pub violations_from: Option<usize>,
    pub violations_to: Option<usize>,
    pub edges_added: usize,
    pub edges_removed: usize,
    pub added_sample: Vec<(String, String)>,
    pub removed_sample: Vec<(String, String)>,
    pub new_cycles: Vec<Vec<String>>,
    pub removed_cycles: Vec<Vec<String>>,
    pub new_cycle_total: usize,
    pub removed_cycle_total: usize,
    pub new_violations: Vec<ViolationSummary>,
    pub resolved_violations: Vec<ViolationSummary>,
    pub new_violation_total: usize,
    pub resolved_violation_total: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DriftView {
    pub repository: String,
    pub policy_evaluated: bool,
    pub frames: Vec<DriftFrame>,
    pub comparison: Option<DriftComparison>,
    pub limitations: Vec<String>,
}

fn density(files: u32, edges: u32) -> f64 {
    if files == 0 {
        return 0.0;
    }
    ((f64::from(edges) / f64::from(files)) * 100.0).round() / 100.0
}

/// Largest distinct in-degree and out-degree, self edges excluded.
fn fan_extremes(edges: &[(String, String)]) -> (u32, u32) {
    let mut incoming: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut outgoing: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (source, target) in edges {
        if source == target {
            continue;
        }
        incoming
            .entry(target.as_str())
            .or_default()
            .insert(source.as_str());
        outgoing
            .entry(source.as_str())
            .or_default()
            .insert(target.as_str());
    }
    (
        incoming.values().map(BTreeSet::len).max().unwrap_or(0) as u32,
        outgoing.values().map(BTreeSet::len).max().unwrap_or(0) as u32,
    )
}

fn violation_key(violation: &Violation) -> String {
    format!(
        "{}|{}|{}|{}",
        violation.rule_id,
        violation.source,
        violation.target,
        violation.path.join(">")
    )
}

fn violation_summary(violation: &Violation) -> ViolationSummary {
    ViolationSummary {
        rule_id: violation.rule_id.clone(),
        severity: violation.severity.clone(),
        source: violation.source.clone(),
        target: violation.target.clone(),
    }
}

fn compare(
    from: &crate::HistoryFrame,
    to: &crate::HistoryFrame,
    from_violations: &[Violation],
    to_violations: &[Violation],
    from_summary: &DriftFrame,
    to_summary: &DriftFrame,
) -> DriftComparison {
    let from_edges: BTreeSet<(&str, &str)> = from
        .edges
        .iter()
        .map(|(source, target)| (source.as_str(), target.as_str()))
        .collect();
    let to_edges: BTreeSet<(&str, &str)> = to
        .edges
        .iter()
        .map(|(source, target)| (source.as_str(), target.as_str()))
        .collect();
    let added: Vec<(String, String)> = to_edges
        .difference(&from_edges)
        .take(SAMPLE)
        .map(|(source, target)| (source.to_string(), target.to_string()))
        .collect();
    let removed: Vec<(String, String)> = from_edges
        .difference(&to_edges)
        .take(SAMPLE)
        .map(|(source, target)| (source.to_string(), target.to_string()))
        .collect();
    let edges_added = to_edges.difference(&from_edges).count();
    let edges_removed = from_edges.difference(&to_edges).count();

    let from_cycles = cycle_groups(&from.edges);
    let to_cycles = cycle_groups(&to.edges);
    let from_keys: BTreeSet<String> = from_cycles
        .iter()
        .map(|members| members.join(">"))
        .collect();
    let to_keys: BTreeSet<String> = to_cycles.iter().map(|members| members.join(">")).collect();
    let new_cycles: Vec<Vec<String>> = to_cycles
        .iter()
        .filter(|members| !from_keys.contains(&members.join(">")))
        .take(SAMPLE)
        .cloned()
        .collect();
    let removed_cycles: Vec<Vec<String>> = from_cycles
        .iter()
        .filter(|members| !to_keys.contains(&members.join(">")))
        .take(SAMPLE)
        .cloned()
        .collect();

    let from_violation_keys: BTreeSet<String> = from_violations.iter().map(violation_key).collect();
    let to_violation_keys: BTreeSet<String> = to_violations.iter().map(violation_key).collect();
    let new_violations: Vec<ViolationSummary> = to_violations
        .iter()
        .filter(|violation| !from_violation_keys.contains(&violation_key(violation)))
        .take(SAMPLE)
        .map(violation_summary)
        .collect();
    let resolved_violations: Vec<ViolationSummary> = from_violations
        .iter()
        .filter(|violation| !to_violation_keys.contains(&violation_key(violation)))
        .take(SAMPLE)
        .map(violation_summary)
        .collect();

    DriftComparison {
        from: from.ordinal,
        to: to.ordinal,
        files_delta: i64::from(to.node_count) - i64::from(from.node_count),
        edges_delta: i64::from(to.edge_count) - i64::from(from.edge_count),
        cycles_delta: i64::from(to.cycle_count) - i64::from(from.cycle_count),
        cycle_members_delta: i64::from(to.cycle_members) - i64::from(from.cycle_members),
        health_delta: i64::from(to.health) - i64::from(from.health),
        density_from: from_summary.density,
        density_to: to_summary.density,
        compliance_from: from_summary.compliance,
        compliance_to: to_summary.compliance,
        violations_from: from_summary.violations,
        violations_to: to_summary.violations,
        edges_added,
        edges_removed,
        added_sample: added,
        removed_sample: removed,
        new_cycle_total: to_keys.difference(&from_keys).count(),
        removed_cycle_total: from_keys.difference(&to_keys).count(),
        new_cycles,
        removed_cycles,
        new_violation_total: to_violation_keys.difference(&from_violation_keys).count(),
        resolved_violation_total: from_violation_keys.difference(&to_violation_keys).count(),
        new_violations,
        resolved_violations,
    }
}

impl AppService {
    /// Metric timeline of the stored frames plus a comparison of two of them
    /// (the oldest and newest when no ordinals are given).
    pub fn drift(
        &self,
        repository_id: i64,
        from: Option<u32>,
        to: Option<u32>,
    ) -> Result<DriftView> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let history = self.database().history(repository_id)?;
        let policy: Option<Policy> = self
            .architecture_policy(repository_id)
            .ok()
            .filter(|view| view.valid)
            .and_then(|view| view.policy);

        let mut frames = Vec::with_capacity(history.len());
        let mut violations: BTreeMap<u32, Vec<Violation>> = BTreeMap::new();
        for frame in &history {
            let (max_fan_in, max_fan_out) = fan_extremes(&frame.edges);
            let (compliance, violation_count) = match &policy {
                Some(policy) => {
                    let graph = GraphInput {
                        files: frame.nodes.clone(),
                        edges: frame.edges.clone(),
                        external: Vec::new(),
                    };
                    let report = evaluate(policy, &graph);
                    violations.insert(frame.ordinal, report.violations.clone());
                    (Some(report.compliance), Some(report.violations.len()))
                }
                None => (None, None),
            };
            frames.push(DriftFrame {
                ordinal: frame.ordinal,
                commit_sha: frame.commit_sha.clone(),
                committed_at: frame.committed_at.clone(),
                summary: frame.summary.clone(),
                files: frame.node_count,
                edges: frame.edge_count,
                cycles: frame.cycle_count,
                cycle_members: frame.cycle_members,
                health: frame.health,
                density: density(frame.node_count, frame.edge_count),
                max_fan_in,
                max_fan_out,
                compliance,
                violations: violation_count,
            });
        }

        let comparison = if history.is_empty() {
            None
        } else {
            let from_ordinal = from.unwrap_or(history[0].ordinal);
            let to_ordinal = to.unwrap_or(history[history.len() - 1].ordinal);
            let from_frame = history
                .iter()
                .find(|frame| frame.ordinal == from_ordinal)
                .ok_or_else(|| AppError::Invalid(format!("no history frame {from_ordinal}")))?;
            let to_frame = history
                .iter()
                .find(|frame| frame.ordinal == to_ordinal)
                .ok_or_else(|| AppError::Invalid(format!("no history frame {to_ordinal}")))?;
            let from_summary = frames
                .iter()
                .find(|frame| frame.ordinal == from_ordinal)
                .expect("summary exists for a stored frame");
            let to_summary = frames
                .iter()
                .find(|frame| frame.ordinal == to_ordinal)
                .expect("summary exists for a stored frame");
            Some(compare(
                from_frame,
                to_frame,
                violations
                    .get(&from_ordinal)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                violations
                    .get(&to_ordinal)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                from_summary,
                to_summary,
            ))
        };

        let mut limitations = vec![
            "Drift compares stored time-lapse frames; each frame is one reconstructed commit at the depth settings of its build."
                .to_string(),
            "Symbol counts and quality findings are not stored per frame, so they are not part of the comparison."
                .to_string(),
        ];
        if policy.is_none() {
            limitations.push(
                "No valid architecture policy, so compliance is not part of the drift.".to_string(),
            );
        } else {
            limitations.push(
                "External dependencies are not stored in frames, so restricted-external rules are not part of a historical score."
                    .to_string(),
            );
        }

        Ok(DriftView {
            repository: repository.name,
            policy_evaluated: policy.is_some(),
            frames,
            comparison,
            limitations,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fan_extremes_count_distinct_neighbours() {
        let edges = vec![
            ("a".to_string(), "b".to_string()),
            ("c".to_string(), "b".to_string()),
            ("a".to_string(), "b".to_string()),
            ("a".to_string(), "a".to_string()),
        ];
        assert_eq!(
            fan_extremes(&edges),
            (2, 1),
            "duplicates and self edges do not inflate"
        );
    }

    #[test]
    fn density_is_edges_over_files() {
        assert_eq!(density(0, 10), 0.0);
        assert_eq!(density(4, 6), 1.5);
        assert_eq!(density(3, 1), 0.33);
    }
}
