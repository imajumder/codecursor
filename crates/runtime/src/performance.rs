//! Performance intelligence over imported spans.
//!
//! Methodology, fixed so the numbers are comparable:
//! * Percentiles use nearest-rank on sorted samples: the p-th percentile is
//!   the value at index `ceil(p / 100 * n) - 1` (clamped). The sample count is
//!   always reported, and percentiles are marked insufficient below the
//!   configured minimum.
//! * Inclusive duration is the span's own `end - start`.
//! * Exclusive duration is inclusive minus the **union** of its direct
//!   children's intervals (overlaps merged, clamped to the parent). Inconsistent
//!   timing is reported instead of producing a negative value.
//! * Error rate is `errors / samples`, rounded to three decimals.
//!
//! A duration difference is an observation, never proof of a cause.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::RuntimeSpan;

/// Operations listed at most.
pub const MAX_OPERATIONS: usize = 200;
/// Timeline buckets at most.
pub const MAX_BUCKETS: usize = 60;

/// Filters for one performance query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PerformanceFilter {
    pub service: Option<String>,
    pub operation: Option<String>,
    pub start_after: Option<u64>,
    pub start_before: Option<u64>,
    /// Below this sample count, percentiles are marked insufficient.
    pub min_samples: u32,
}

impl Default for PerformanceFilter {
    fn default() -> Self {
        Self {
            service: None,
            operation: None,
            start_after: None,
            start_before: None,
            min_samples: 20,
        }
    }
}

impl PerformanceFilter {
    fn matches(&self, span: &RuntimeSpan) -> bool {
        if let Some(service) = &self.service {
            if span.service.as_deref() != Some(service.as_str()) {
                return false;
            }
        }
        if let Some(operation) = &self.operation {
            let name = span.operation.as_deref().unwrap_or(&span.name);
            if !name.contains(operation.as_str()) {
                return false;
            }
        }
        if let Some(after) = self.start_after {
            if span.start < after {
                return false;
            }
        }
        if let Some(before) = self.start_before {
            if span.start > before {
                return false;
            }
        }
        true
    }
}

/// Statistics of one operation identity.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OperationStats {
    pub service: Option<String>,
    pub operation: String,
    pub kind: String,
    pub samples: u32,
    pub min_ns: u64,
    pub max_ns: u64,
    pub mean_ns: u64,
    pub median_ns: u64,
    pub p90_ns: u64,
    pub p95_ns: u64,
    pub errors: u32,
    pub error_rate: f64,
    /// Samples are below the minimum: percentiles are not reliable.
    pub insufficient: bool,
    pub inclusive_ns: u64,
    pub exclusive_ns: u64,
    /// Up to five trace ids containing this operation, for navigation.
    pub trace_ids: Vec<String>,
}

/// Per-service comparison.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ServiceStats {
    pub service: String,
    pub samples: u32,
    pub median_ns: u64,
    pub p95_ns: u64,
    pub errors: u32,
    pub error_rate: f64,
    pub insufficient: bool,
}

/// One time bucket of the performance timeline.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TimelinePoint {
    pub start: u64,
    pub samples: u32,
    pub median_ns: u64,
    pub errors: u32,
}

/// One bucket of the latency distribution.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LatencyBucket {
    pub start_ns: u64,
    pub count: u32,
}

/// Buckets used by the latency distribution.
pub const LATENCY_BUCKETS: usize = 20;

/// Duration histogram with at most [`LATENCY_BUCKETS`] buckets.
pub fn histogram(durations: &[u64]) -> Vec<LatencyBucket> {
    if durations.is_empty() {
        return Vec::new();
    }
    let min = durations.iter().copied().min().unwrap_or(0);
    let max = durations.iter().copied().max().unwrap_or(0);
    if min == max {
        return vec![LatencyBucket {
            start_ns: min,
            count: durations.len() as u32,
        }];
    }
    let width = (((max - min) as f64) / LATENCY_BUCKETS as f64).ceil() as u64;
    let width = width.max(1);
    let mut buckets: std::collections::BTreeMap<u64, u32> = std::collections::BTreeMap::new();
    for duration in durations {
        let index = duration.saturating_sub(min) / width;
        let start = min + index * width;
        *buckets.entry(start).or_insert(0) += 1;
    }
    buckets
        .into_iter()
        .map(|(start_ns, count)| LatencyBucket { start_ns, count })
        .collect()
}

/// The whole performance report of a dataset.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PerformanceView {
    pub dataset_id: i64,
    pub spans: u32,
    pub traces: u32,
    pub services: u32,
    pub error_spans: u32,
    pub median_ns: u64,
    pub window_start: Option<u64>,
    pub window_end: Option<u64>,
    pub operations: Vec<OperationStats>,
    pub service_stats: Vec<ServiceStats>,
    pub timeline: Vec<TimelinePoint>,
    /// Duration distribution of the filtered spans.
    pub latency_buckets: Vec<LatencyBucket>,
    pub min_samples: u32,
    /// Spans whose children did not fit inside them.
    pub inconsistent_spans: u32,
    pub limitations: Vec<String>,
}

/// Nearest-rank percentile of sorted samples.
pub fn percentile(sorted: &[u64], percent: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (percent / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// Inclusive duration minus the union of direct children, clamped at zero.
/// Returns `(exclusive, inconsistent)`.
pub fn exclusive_duration(span: &RuntimeSpan, children: &[&RuntimeSpan]) -> (u64, bool) {
    if children.is_empty() {
        return (span.duration, false);
    }
    let mut intervals: Vec<(u64, u64)> = children
        .iter()
        .map(|child| (child.start.max(span.start), child.end.min(span.end)))
        .filter(|(start, end)| end > start)
        .collect();
    let inconsistent = children
        .iter()
        .any(|child| child.start < span.start || child.end > span.end);
    intervals.sort();
    let mut covered = 0u64;
    let mut current: Option<(u64, u64)> = None;
    for (start, end) in intervals {
        match current {
            Some((current_start, current_end)) if start <= current_end => {
                current = Some((current_start, current_end.max(end)));
            }
            Some((current_start, current_end)) => {
                covered += current_end - current_start;
                current = Some((start, end));
            }
            None => current = Some((start, end)),
        }
    }
    if let Some((start, end)) = current {
        covered += end - start;
    }
    (span.duration.saturating_sub(covered), inconsistent)
}

fn rate(errors: u32, samples: u32) -> f64 {
    if samples == 0 {
        return 0.0;
    }
    ((errors as f64 / samples as f64) * 1000.0).round() / 1000.0
}

/// Aggregates the spans of one dataset into the performance report.
pub fn aggregate(
    dataset_id: i64,
    spans: &[RuntimeSpan],
    trace_count: u32,
    filter: &PerformanceFilter,
) -> PerformanceView {
    let selected: Vec<&RuntimeSpan> = spans.iter().filter(|span| filter.matches(span)).collect();
    if selected.is_empty() {
        return PerformanceView {
            dataset_id,
            traces: trace_count,
            min_samples: filter.min_samples,
            limitations: vec!["No span matches the current filters.".to_string()],
            ..PerformanceView::default()
        };
    }

    let children: BTreeMap<&str, Vec<&RuntimeSpan>> = {
        let mut map: BTreeMap<&str, Vec<&RuntimeSpan>> = BTreeMap::new();
        for span in spans {
            if let Some(parent) = &span.parent_span_id {
                map.entry(parent.as_str()).or_default().push(span);
            }
        }
        map
    };
    let empty: Vec<&RuntimeSpan> = Vec::new();
    let mut inconsistent_spans = 0u32;

    struct Group {
        durations: Vec<u64>,
        inclusive: u64,
        exclusive: u64,
        errors: u32,
        traces: BTreeSet<String>,
    }
    let mut groups: BTreeMap<(String, String, String), Group> = BTreeMap::new();
    for span in &selected {
        let (exclusive, inconsistent) =
            exclusive_duration(span, children.get(span.span_id.as_str()).unwrap_or(&empty));
        if inconsistent {
            inconsistent_spans += 1;
        }
        let key = (
            span.service
                .clone()
                .unwrap_or_else(|| "unknown_service".to_string()),
            span.operation.clone().unwrap_or_else(|| span.name.clone()),
            span.kind.clone(),
        );
        let group = groups.entry(key).or_insert_with(|| Group {
            durations: Vec::new(),
            inclusive: 0,
            exclusive: 0,
            errors: 0,
            traces: BTreeSet::new(),
        });
        group.durations.push(span.duration);
        group.inclusive += span.duration;
        group.exclusive += exclusive;
        if span.status_code == "error" {
            group.errors += 1;
        }
        if group.traces.len() < 5 {
            group.traces.insert(span.trace_id.clone());
        }
    }

    let mut operations: Vec<OperationStats> = groups
        .into_iter()
        .map(|((service, operation, kind), mut group)| {
            group.durations.sort_unstable();
            let samples = group.durations.len() as u32;
            let sum: u64 = group.durations.iter().sum();
            OperationStats {
                service: Some(service),
                operation,
                kind,
                samples,
                min_ns: group.durations[0],
                max_ns: group.durations[group.durations.len() - 1],
                mean_ns: sum / u64::from(samples),
                median_ns: percentile(&group.durations, 50.0),
                p90_ns: percentile(&group.durations, 90.0),
                p95_ns: percentile(&group.durations, 95.0),
                errors: group.errors,
                error_rate: rate(group.errors, samples),
                insufficient: samples < filter.min_samples,
                inclusive_ns: group.inclusive,
                exclusive_ns: group.exclusive,
                trace_ids: group.traces.into_iter().collect(),
            }
        })
        .collect();
    operations.sort_by(|left, right| {
        right
            .samples
            .cmp(&left.samples)
            .then_with(|| right.p95_ns.cmp(&left.p95_ns))
            .then_with(|| left.operation.cmp(&right.operation))
    });
    operations.truncate(MAX_OPERATIONS);

    let mut by_service: BTreeMap<String, Vec<&RuntimeSpan>> = BTreeMap::new();
    for span in &selected {
        by_service
            .entry(
                span.service
                    .clone()
                    .unwrap_or_else(|| "unknown_service".to_string()),
            )
            .or_default()
            .push(span);
    }
    let service_stats: Vec<ServiceStats> = by_service
        .into_iter()
        .map(|(service, members)| {
            let mut durations: Vec<u64> = members.iter().map(|span| span.duration).collect();
            durations.sort_unstable();
            let errors = members
                .iter()
                .filter(|span| span.status_code == "error")
                .count() as u32;
            let samples = members.len() as u32;
            ServiceStats {
                service,
                samples,
                median_ns: percentile(&durations, 50.0),
                p95_ns: percentile(&durations, 95.0),
                errors,
                error_rate: rate(errors, samples),
                insufficient: samples < filter.min_samples,
            }
        })
        .collect();

    let window_start = selected.iter().map(|span| span.start).min();
    let window_end = selected.iter().map(|span| span.end).max();
    let mut all_durations: Vec<u64> = selected.iter().map(|span| span.duration).collect();
    all_durations.sort_unstable();
    let timeline = {
        let (Some(start), Some(end)) = (window_start, window_end) else {
            return PerformanceView {
                dataset_id,
                spans: selected.len() as u32,
                traces: trace_count,
                services: service_stats.len() as u32,
                error_spans: selected
                    .iter()
                    .filter(|span| span.status_code == "error")
                    .count() as u32,
                median_ns: {
                    let mut durations: Vec<u64> =
                        selected.iter().map(|span| span.duration).collect();
                    durations.sort_unstable();
                    percentile(&durations, 50.0)
                },
                operations,
                service_stats,
                timeline: Vec::new(),
                latency_buckets: histogram(&all_durations),
                window_start,
                window_end,
                min_samples: filter.min_samples,
                inconsistent_spans,
                limitations: vec!["The spans have no usable time window.".to_string()],
            };
        };
        let width = ((end - start) / MAX_BUCKETS as u64).max(1);
        let mut buckets: BTreeMap<u64, (Vec<u64>, u32)> = BTreeMap::new();
        for span in &selected {
            let bucket = start + ((span.start - start) / width) * width;
            let entry = buckets.entry(bucket).or_insert((Vec::new(), 0));
            entry.0.push(span.duration);
            if span.status_code == "error" {
                entry.1 += 1;
            }
        }
        buckets
            .into_iter()
            .map(|(bucket_start, (mut durations, errors))| {
                durations.sort_unstable();
                TimelinePoint {
                    start: bucket_start,
                    samples: durations.len() as u32,
                    median_ns: percentile(&durations, 50.0),
                    errors,
                }
            })
            .collect()
    };

    PerformanceView {
        dataset_id,
        spans: selected.len() as u32,
        traces: trace_count,
        services: service_stats.len() as u32,
        error_spans: selected.iter().filter(|span| span.status_code == "error").count() as u32,
        median_ns: percentile(&all_durations, 50.0),
        window_start,
        window_end,
        operations,
        service_stats,
        timeline,
        latency_buckets: histogram(&all_durations),
        min_samples: filter.min_samples,
        inconsistent_spans,
        limitations: vec![
            "Percentiles use nearest-rank on the observed samples; they describe this dataset, not the application."
                .to_string(),
            "A sampled trace collection does not establish request throughput.".to_string(),
            if inconsistent_spans > 0 {
                "Some spans have children outside their own interval; their exclusive duration is clamped."
                    .to_string()
            } else {
                "Exclusive duration subtracts the union of direct children, so overlaps are not double counted."
                    .to_string()
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(id: &str, parent: Option<&str>, start: u64, end: u64, status: &str) -> RuntimeSpan {
        RuntimeSpan {
            dataset_id: 1,
            trace_id: "5b8efff798038103d269b633813fc60c".to_string(),
            span_id: id.to_string(),
            parent_span_id: parent.map(str::to_string),
            name: "op".to_string(),
            operation: Some("op".to_string()),
            kind: "server".to_string(),
            service: Some("checkout".to_string()),
            start,
            end,
            duration: end - start,
            status_code: status.to_string(),
            ..RuntimeSpan::default()
        }
    }

    #[test]
    fn nearest_rank_percentiles_are_exact() {
        let samples = [10u64, 20, 30, 40, 50, 60, 70, 80, 90, 100];
        assert_eq!(percentile(&samples, 50.0), 50);
        assert_eq!(percentile(&samples, 90.0), 90);
        assert_eq!(percentile(&samples, 95.0), 100);
        assert_eq!(percentile(&samples, 100.0), 100);
        assert_eq!(percentile(&[], 50.0), 0);
        assert_eq!(percentile(&[7], 95.0), 7);
    }

    #[test]
    fn histogram_covers_every_sample() {
        let buckets = histogram(&[10, 20, 30, 40, 50]);
        assert_eq!(buckets.iter().map(|bucket| bucket.count).sum::<u32>(), 5);
        assert_eq!(buckets.first().map(|bucket| bucket.start_ns), Some(10));
        assert_eq!(
            histogram(&[7]),
            vec![LatencyBucket {
                start_ns: 7,
                count: 1
            }]
        );
        assert!(histogram(&[]).is_empty());
    }

    #[test]
    fn exclusive_duration_subtracts_the_union_of_children() {
        let parent = span("p", None, 0, 100, "ok");
        let first = span("a", Some("p"), 10, 40, "ok");
        let second = span("b", Some("p"), 30, 60, "ok");
        let (exclusive, inconsistent) = exclusive_duration(&parent, &[&first, &second]);
        // Union is 10..60 = 50, so 100 - 50 = 50 (not 100 - 30 - 30).
        assert_eq!(exclusive, 50);
        assert!(!inconsistent);
    }

    #[test]
    fn exclusive_duration_clamps_inconsistent_children() {
        let parent = span("p", None, 10, 20, "ok");
        let child = span("a", Some("p"), 0, 50, "ok");
        let (exclusive, inconsistent) = exclusive_duration(&parent, &[&child]);
        assert_eq!(exclusive, 0);
        assert!(inconsistent);
    }

    #[test]
    fn aggregates_groups_and_marks_small_samples() {
        let spans = vec![
            span("a", None, 0, 100, "ok"),
            span("b", None, 10, 40, "error"),
            span("c", None, 20, 70, "ok"),
        ];
        let filter = PerformanceFilter {
            min_samples: 2,
            ..Default::default()
        };
        let view = aggregate(1, &spans, 1, &filter);
        assert_eq!(view.spans, 3);
        assert_eq!(view.error_spans, 1);
        assert_eq!(view.operations.len(), 1);
        let operation = &view.operations[0];
        assert_eq!(operation.samples, 3);
        assert_eq!(operation.min_ns, 30);
        assert_eq!(operation.max_ns, 100);
        assert_eq!(operation.median_ns, 50);
        assert_eq!(operation.errors, 1);
        assert_eq!(operation.error_rate, 0.333);
        assert!(!operation.insufficient, "3 samples meet the minimum of 2");
        assert_eq!(operation.trace_ids.len(), 1);

        let strict = PerformanceFilter {
            min_samples: 10,
            ..Default::default()
        };
        assert!(aggregate(1, &spans, 1, &strict).operations[0].insufficient);
    }

    #[test]
    fn filters_and_timeline_are_applied() {
        let spans = vec![
            span("a", None, 0, 100, "ok"),
            span("b", None, 1_000, 1_100, "error"),
        ];
        let filter = PerformanceFilter {
            start_after: Some(500),
            ..Default::default()
        };
        let view = aggregate(1, &spans, 0, &filter);
        assert_eq!(view.spans, 1, "only the late span is included");
        assert_eq!(view.error_spans, 1);
        assert_eq!(view.window_start, Some(1_000));
        assert!(!view.timeline.is_empty());
    }
}
