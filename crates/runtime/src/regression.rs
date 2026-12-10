//! Behavioural comparison between two runtime datasets.
//!
//! Classifications are evidence-based and thresholded explicitly:
//! * operations present only in the candidate are `NEWLY_OBSERVED`;
//! * operations present only in the baseline are `NO_LONGER_OBSERVED`;
//! * a shared operation with fewer than the minimum samples on either side is
//!   `INSUFFICIENT_EVIDENCE`;
//! * otherwise an error-rate increase of at least 1 percentage point is
//!   `ERROR_RATE_INCREASED`, a median change of at least 5% is
//!   `LATENCY_INCREASED` / `LATENCY_DECREASED`, and the rest is `UNCHANGED`.
//!
//! A difference between two datasets is an observation, not proof that a code
//! change caused it, and a sampled collection says nothing about throughput.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::model::{RuntimeDataset, RuntimeSpan};
use crate::performance::percentile;

/// Relative median change that counts as a latency change.
pub const LATENCY_THRESHOLD: f64 = 0.05;
/// Absolute error-rate change that counts as an error-rate increase.
pub const ERROR_THRESHOLD: f64 = 0.01;

/// Whether the two datasets can be compared, with the reasons.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct DatasetCompatibility {
    pub comparable: bool,
    pub warnings: Vec<String>,
    pub baseline_revision: Option<String>,
    pub candidate_revision: Option<String>,
    pub baseline_services: Vec<String>,
    pub candidate_services: Vec<String>,
    pub shared_services: Vec<String>,
    pub baseline_window: Option<(u64, u64)>,
    pub candidate_window: Option<(u64, u64)>,
}

/// One operation compared before and after.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OperationRegression {
    pub service: Option<String>,
    pub operation: String,
    pub baseline_samples: u32,
    pub candidate_samples: u32,
    pub baseline_median_ns: u64,
    pub candidate_median_ns: u64,
    /// `None` when the sample count is below the minimum.
    pub baseline_p95_ns: Option<u64>,
    pub candidate_p95_ns: Option<u64>,
    pub median_delta_ns: i64,
    pub baseline_error_rate: f64,
    pub candidate_error_rate: f64,
    /// Up to three trace ids on each side, for navigation.
    pub baseline_trace_ids: Vec<String>,
    pub candidate_trace_ids: Vec<String>,
    /// `NEWLY_OBSERVED`, `NO_LONGER_OBSERVED`, `LATENCY_INCREASED`,
    /// `LATENCY_DECREASED`, `ERROR_RATE_INCREASED`, `INSUFFICIENT_EVIDENCE` or
    /// `UNCHANGED`.
    pub classification: String,
}

/// Counts per classification.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct BehaviourSummary {
    pub latency_increased: usize,
    pub latency_decreased: usize,
    pub error_rate_increased: usize,
    pub newly_observed: usize,
    pub no_longer_observed: usize,
    pub insufficient: usize,
}

/// The full comparison.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct BehaviourComparison {
    pub compatibility: DatasetCompatibility,
    pub baseline_dataset_id: i64,
    pub candidate_dataset_id: i64,
    pub baseline_traces: u32,
    pub candidate_traces: u32,
    pub baseline_spans: u32,
    pub candidate_spans: u32,
    pub baseline_median_ns: u64,
    pub candidate_median_ns: u64,
    pub baseline_error_rate: f64,
    pub candidate_error_rate: f64,
    /// Service interactions seen only in the candidate.
    pub newly_observed: Vec<String>,
    /// Service interactions seen only in the baseline.
    pub no_longer_observed: Vec<String>,
    pub operations: Vec<OperationRegression>,
    pub summary: BehaviourSummary,
    pub min_samples: u32,
    pub limitations: Vec<String>,
}

#[derive(Default, Clone)]
struct Group {
    durations: Vec<u64>,
    errors: u32,
    traces: BTreeSet<String>,
}

fn group(spans: &[RuntimeSpan]) -> BTreeMap<(Option<String>, String), Group> {
    let mut groups: BTreeMap<(Option<String>, String), Group> = BTreeMap::new();
    for span in spans {
        let entry = groups
            .entry((
                span.service.clone(),
                span.operation.clone().unwrap_or_else(|| span.name.clone()),
            ))
            .or_default();
        entry.durations.push(span.duration);
        if span.status_code == "error" {
            entry.errors += 1;
        }
        if entry.traces.len() < 3 {
            entry.traces.insert(span.trace_id.clone());
        }
    }
    groups
}

fn rate(errors: u32, samples: u32) -> f64 {
    if samples == 0 {
        return 0.0;
    }
    ((errors as f64 / samples as f64) * 1000.0).round() / 1000.0
}

fn median(group: &Group) -> u64 {
    let mut sorted = group.durations.clone();
    sorted.sort_unstable();
    percentile(&sorted, 50.0)
}

fn p95(group: &Group, min_samples: u32) -> Option<u64> {
    if group.durations.len() as u32 >= min_samples {
        let mut sorted = group.durations.clone();
        sorted.sort_unstable();
        Some(percentile(&sorted, 95.0))
    } else {
        None
    }
}

/// Service-level interactions: parent service -> child service.
fn interactions(spans: &[RuntimeSpan]) -> BTreeSet<String> {
    let by_id: BTreeMap<&str, &RuntimeSpan> = spans
        .iter()
        .map(|span| (span.span_id.as_str(), span))
        .collect();
    let mut set = BTreeSet::new();
    for span in spans {
        let Some(parent_id) = &span.parent_span_id else {
            continue;
        };
        let Some(parent) = by_id.get(parent_id.as_str()) else {
            continue;
        };
        let from = parent
            .service
            .clone()
            .unwrap_or_else(|| "unknown_service".to_string());
        let to = span
            .service
            .clone()
            .unwrap_or_else(|| "unknown_service".to_string());
        if from != to {
            set.insert(format!("{from} -> {to}"));
        }
    }
    set
}

fn services(spans: &[RuntimeSpan]) -> Vec<String> {
    let mut set: BTreeSet<String> = BTreeSet::new();
    for span in spans {
        if let Some(service) = &span.service {
            set.insert(service.clone());
        }
    }
    set.into_iter().collect()
}

fn window(spans: &[RuntimeSpan]) -> Option<(u64, u64)> {
    Some((
        spans.iter().map(|span| span.start).min()?,
        spans.iter().map(|span| span.end).max()?,
    ))
}

/// Compares two datasets of one repository.
pub fn compare_behaviour(
    baseline: &RuntimeDataset,
    baseline_traces: u32,
    baseline_spans: &[RuntimeSpan],
    candidate: &RuntimeDataset,
    candidate_traces: u32,
    candidate_spans: &[RuntimeSpan],
    min_samples: u32,
) -> BehaviourComparison {
    let baseline_services = services(baseline_spans);
    let candidate_services = services(candidate_spans);
    let shared_services: Vec<String> = baseline_services
        .iter()
        .filter(|service| candidate_services.contains(service))
        .cloned()
        .collect();
    let mut warnings = Vec::new();
    if baseline.repository_id != candidate.repository_id {
        warnings.push("The datasets belong to different repositories.".to_string());
    }
    if baseline.source_revision.is_some()
        && candidate.source_revision.is_some()
        && baseline.source_revision != candidate.source_revision
    {
        warnings.push(
            "The datasets come from different revisions; source mappings may not match."
                .to_string(),
        );
    }
    if baseline.source_revision.is_none() || candidate.source_revision.is_none() {
        warnings.push("At least one dataset has no recorded source revision.".to_string());
    }
    if shared_services.is_empty() {
        warnings.push("The datasets share no service, so they are not comparable.".to_string());
    }
    if baseline.status != "complete" || candidate.status != "complete" {
        warnings.push("At least one dataset was imported partially.".to_string());
    }
    warnings.push(
        "Sampling and instrumentation metadata are not available, so the coverage of each dataset is unknown."
            .to_string(),
    );
    let comparable =
        !shared_services.is_empty() && baseline.repository_id == candidate.repository_id;

    let baseline_groups = group(baseline_spans);
    let candidate_groups = group(candidate_spans);
    let mut keys: BTreeSet<&(Option<String>, String)> = BTreeSet::new();
    keys.extend(baseline_groups.keys());
    keys.extend(candidate_groups.keys());

    let mut operations = Vec::new();
    let mut summary = BehaviourSummary::default();
    for key in keys {
        let before = baseline_groups.get(key);
        let after = candidate_groups.get(key);
        let baseline_samples = before
            .map(|entry| entry.durations.len() as u32)
            .unwrap_or(0);
        let candidate_samples = after.map(|entry| entry.durations.len() as u32).unwrap_or(0);
        let baseline_median = before.map(median).unwrap_or(0);
        let candidate_median = after.map(median).unwrap_or(0);
        let baseline_error_rate = before
            .map(|entry| rate(entry.errors, baseline_samples))
            .unwrap_or(0.0);
        let candidate_error_rate = after
            .map(|entry| rate(entry.errors, candidate_samples))
            .unwrap_or(0.0);
        let classification = match (before, after) {
            (None, Some(_)) => {
                summary.newly_observed += 1;
                "NEWLY_OBSERVED"
            }
            (Some(_), None) => {
                summary.no_longer_observed += 1;
                "NO_LONGER_OBSERVED"
            }
            (Some(_), Some(_)) => {
                if baseline_samples < min_samples || candidate_samples < min_samples {
                    summary.insufficient += 1;
                    "INSUFFICIENT_EVIDENCE"
                } else if candidate_error_rate - baseline_error_rate >= ERROR_THRESHOLD {
                    summary.error_rate_increased += 1;
                    "ERROR_RATE_INCREASED"
                } else if baseline_median > 0
                    && (candidate_median as f64 - baseline_median as f64) / baseline_median as f64
                        >= LATENCY_THRESHOLD
                {
                    summary.latency_increased += 1;
                    "LATENCY_INCREASED"
                } else if baseline_median > 0
                    && (baseline_median as f64 - candidate_median as f64) / baseline_median as f64
                        >= LATENCY_THRESHOLD
                {
                    summary.latency_decreased += 1;
                    "LATENCY_DECREASED"
                } else {
                    "UNCHANGED"
                }
            }
            (None, None) => "INSUFFICIENT_EVIDENCE",
        };
        operations.push(OperationRegression {
            service: key.0.clone(),
            operation: key.1.clone(),
            baseline_samples,
            candidate_samples,
            baseline_median_ns: baseline_median,
            candidate_median_ns: candidate_median,
            baseline_p95_ns: before.and_then(|entry| p95(entry, min_samples)),
            candidate_p95_ns: after.and_then(|entry| p95(entry, min_samples)),
            median_delta_ns: candidate_median as i64 - baseline_median as i64,
            baseline_error_rate,
            candidate_error_rate,
            baseline_trace_ids: before
                .map(|entry| entry.traces.iter().cloned().collect())
                .unwrap_or_default(),
            candidate_trace_ids: after
                .map(|entry| entry.traces.iter().cloned().collect())
                .unwrap_or_default(),
            classification: classification.to_string(),
        });
    }
    operations.sort_by(|left, right| {
        right
            .median_delta_ns
            .abs()
            .cmp(&left.median_delta_ns.abs())
            .then_with(|| left.operation.cmp(&right.operation))
    });

    let baseline_interactions = interactions(baseline_spans);
    let candidate_interactions = interactions(candidate_spans);
    let newly_observed: Vec<String> = candidate_interactions
        .difference(&baseline_interactions)
        .cloned()
        .collect();
    let no_longer_observed: Vec<String> = baseline_interactions
        .difference(&candidate_interactions)
        .cloned()
        .collect();

    let combined_median = |spans: &[RuntimeSpan]| {
        let mut durations: Vec<u64> = spans.iter().map(|span| span.duration).collect();
        durations.sort_unstable();
        percentile(&durations, 50.0)
    };
    let baseline_errors = baseline_spans
        .iter()
        .filter(|span| span.status_code == "error")
        .count() as u32;
    let candidate_errors = candidate_spans
        .iter()
        .filter(|span| span.status_code == "error")
        .count() as u32;

    BehaviourComparison {
        compatibility: DatasetCompatibility {
            comparable,
            warnings,
            baseline_revision: baseline.source_revision.clone(),
            candidate_revision: candidate.source_revision.clone(),
            baseline_services,
            candidate_services,
            shared_services,
            baseline_window: window(baseline_spans),
            candidate_window: window(candidate_spans),
        },
        baseline_dataset_id: baseline.id,
        candidate_dataset_id: candidate.id,
        baseline_traces,
        candidate_traces,
        baseline_spans: baseline_spans.len() as u32,
        candidate_spans: candidate_spans.len() as u32,
        baseline_median_ns: combined_median(baseline_spans),
        candidate_median_ns: combined_median(candidate_spans),
        baseline_error_rate: rate(baseline_errors, baseline_spans.len() as u32),
        candidate_error_rate: rate(candidate_errors, candidate_spans.len() as u32),
        newly_observed,
        no_longer_observed,
        operations,
        summary,
        min_samples,
        limitations: vec![
            "A difference between two datasets is an observation, not proof that a code change caused it."
                .to_string(),
            "A sampled trace collection does not establish throughput or complete transaction counts."
                .to_string(),
            "Sampling and instrumentation metadata are not imported, so comparability is limited to what is recorded."
                .to_string(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dataset(id: i64, revision: &str) -> RuntimeDataset {
        RuntimeDataset {
            id,
            repository_id: 1,
            source_revision: Some(revision.to_string()),
            status: "complete".to_string(),
            ..RuntimeDataset::default()
        }
    }

    fn span(
        id: &str,
        parent: Option<&str>,
        service: &str,
        operation: &str,
        duration: u64,
        error: bool,
    ) -> RuntimeSpan {
        RuntimeSpan {
            dataset_id: 1,
            trace_id: "5b8efff798038103d269b633813fc60c".to_string(),
            span_id: id.to_string(),
            parent_span_id: parent.map(str::to_string),
            name: operation.to_string(),
            operation: Some(operation.to_string()),
            service: Some(service.to_string()),
            start: 10,
            end: 10 + duration,
            duration,
            status_code: if error {
                "error".to_string()
            } else {
                "ok".to_string()
            },
            ..RuntimeSpan::default()
        }
    }

    #[test]
    fn classifies_new_removed_and_changed_operations() {
        let baseline = vec![
            span("b1", None, "checkout", "GET /checkout", 100, false),
            span("b2", Some("b1"), "database", "SELECT users", 40, false),
            span("b3", None, "checkout", "GET /legacy", 10, false),
            span("b4", Some("b1"), "legacy", "legacy op", 10, false),
        ];
        let candidate = vec![
            span("c1", None, "checkout", "GET /checkout", 200, false),
            span("c2", Some("c1"), "database", "SELECT users", 40, true),
            span("c4", None, "checkout", "GET /new", 10, false),
            span("c5", Some("c1"), "queue", "queue op", 10, false),
        ];
        let comparison = compare_behaviour(
            &dataset(1, "rev-a"),
            2,
            &baseline,
            &dataset(2, "rev-b"),
            2,
            &candidate,
            1,
        );
        let by_operation = |name: &str| {
            comparison
                .operations
                .iter()
                .find(|entry| entry.operation == name)
                .expect("operation")
        };
        assert_eq!(
            by_operation("GET /checkout").classification,
            "LATENCY_INCREASED"
        );
        assert_eq!(by_operation("GET /checkout").baseline_trace_ids.len(), 1);
        assert_eq!(by_operation("GET /checkout").candidate_trace_ids.len(), 1);
        assert_eq!(
            by_operation("SELECT users").classification,
            "ERROR_RATE_INCREASED"
        );
        assert_eq!(
            by_operation("GET /legacy").classification,
            "NO_LONGER_OBSERVED"
        );
        assert_eq!(by_operation("GET /new").classification, "NEWLY_OBSERVED");
        assert_eq!(comparison.summary.latency_increased, 1);
        assert_eq!(comparison.summary.error_rate_increased, 1);
        assert_eq!(
            comparison.newly_observed,
            vec!["checkout -> queue".to_string()]
        );
        assert_eq!(
            comparison.no_longer_observed,
            vec!["checkout -> legacy".to_string()]
        );
        assert!(comparison.compatibility.comparable);
        assert!(comparison
            .compatibility
            .warnings
            .iter()
            .any(|warning| warning.contains("different revisions")));
    }

    #[test]
    fn small_samples_are_insufficient() {
        let baseline = vec![span("b1", None, "checkout", "op", 100, false)];
        let candidate = vec![span("c1", None, "checkout", "op", 500, false)];
        let comparison = compare_behaviour(
            &dataset(1, "rev"),
            1,
            &baseline,
            &dataset(2, "rev"),
            1,
            &candidate,
            5,
        );
        assert_eq!(
            comparison.operations[0].classification,
            "INSUFFICIENT_EVIDENCE"
        );
        assert_eq!(comparison.operations[0].baseline_p95_ns, None);
        assert_eq!(comparison.summary.insufficient, 1);
    }

    #[test]
    fn unrelated_services_are_not_comparable() {
        let baseline = vec![span("b1", None, "checkout", "op", 100, false)];
        let candidate = vec![span("c1", None, "billing", "other", 100, false)];
        let comparison = compare_behaviour(
            &dataset(1, "rev"),
            1,
            &baseline,
            &dataset(2, "rev"),
            1,
            &candidate,
            2,
        );
        assert!(!comparison.compatibility.comparable);
        assert!(comparison
            .compatibility
            .warnings
            .iter()
            .any(|warning| warning.contains("share no service")));
    }
}
