//! Behavioural comparison of two traces.
//!
//! Two traces are only directly comparable when they share at least one
//! operation identity; otherwise the result says so instead of producing
//! meaningless deltas. A duration difference is an observation, never proof
//! that a code change caused it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::model::{RuntimeSpan, RuntimeTrace};

/// Longest duration of one operation in a trace, before and after.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OperationDelta {
    pub operation: String,
    pub left_ns: u64,
    pub right_ns: u64,
    pub delta_ns: i64,
}

/// The evidence-based difference between two traces.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TraceComparison {
    /// False when no operation identity is shared.
    pub comparable: bool,
    pub reason: Option<String>,
    pub left_trace_id: String,
    pub right_trace_id: String,
    pub left_duration: u64,
    pub right_duration: u64,
    pub duration_delta: i64,
    pub shared_operations: usize,
    pub left_only: Vec<String>,
    pub right_only: Vec<String>,
    pub slower: Vec<OperationDelta>,
    pub faster: Vec<OperationDelta>,
    /// Operations that errored on the right but not on the left.
    pub new_error_spans: Vec<String>,
    /// Operations that errored on the left but not on the right.
    pub missing_error_spans: Vec<String>,
    pub left_services: Vec<String>,
    pub right_services: Vec<String>,
}

fn operations(spans: &[RuntimeSpan]) -> BTreeMap<String, u64> {
    let mut map: BTreeMap<String, u64> = BTreeMap::new();
    for span in spans {
        let key = span.operation.clone().unwrap_or_else(|| span.name.clone());
        let entry = map.entry(key).or_insert(0);
        *entry = (*entry).max(span.duration);
    }
    map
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

fn error_operations(spans: &[RuntimeSpan]) -> BTreeSet<String> {
    spans
        .iter()
        .filter(|span| span.status_code == "error")
        .map(|span| span.operation.clone().unwrap_or_else(|| span.name.clone()))
        .collect()
}

/// Compares two traces span by span on operation identity.
pub fn compare_traces(
    left: &RuntimeTrace,
    left_spans: &[RuntimeSpan],
    right: &RuntimeTrace,
    right_spans: &[RuntimeSpan],
) -> TraceComparison {
    let left_ops = operations(left_spans);
    let right_ops = operations(right_spans);
    let shared: Vec<&String> = left_ops
        .keys()
        .filter(|key| right_ops.contains_key(*key))
        .collect();
    let left_only: Vec<String> = left_ops
        .keys()
        .filter(|key| !right_ops.contains_key(*key))
        .cloned()
        .collect();
    let right_only: Vec<String> = right_ops
        .keys()
        .filter(|key| !left_ops.contains_key(*key))
        .cloned()
        .collect();

    let mut slower = Vec::new();
    let mut faster = Vec::new();
    for operation in &shared {
        let left_ns = left_ops[*operation];
        let right_ns = right_ops[*operation];
        let delta_ns = right_ns as i64 - left_ns as i64;
        let entry = OperationDelta {
            operation: (*operation).clone(),
            left_ns,
            right_ns,
            delta_ns,
        };
        if delta_ns > 0 {
            slower.push(entry);
        } else if delta_ns < 0 {
            faster.push(entry);
        }
    }
    slower.sort_by_key(|entry| std::cmp::Reverse(entry.delta_ns));
    faster.sort_by_key(|entry| entry.delta_ns);

    let left_errors = error_operations(left_spans);
    let right_errors = error_operations(right_spans);
    let new_error_spans: Vec<String> = right_errors.difference(&left_errors).cloned().collect();
    let missing_error_spans: Vec<String> = left_errors.difference(&right_errors).cloned().collect();

    let comparable = !shared.is_empty();
    TraceComparison {
        comparable,
        reason: if comparable {
            None
        } else {
            Some(
                "the two traces share no operation, so they are not directly comparable"
                    .to_string(),
            )
        },
        left_trace_id: left.trace_id.clone(),
        right_trace_id: right.trace_id.clone(),
        left_duration: left.duration,
        right_duration: right.duration,
        duration_delta: right.duration as i64 - left.duration as i64,
        shared_operations: shared.len(),
        left_only,
        right_only,
        slower,
        faster,
        new_error_spans,
        missing_error_spans,
        left_services: services(left_spans),
        right_services: services(right_spans),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(operation: &str, duration: u64, status: &str) -> RuntimeSpan {
        RuntimeSpan {
            trace_id: "5b8efff798038103d269b633813fc60c".to_string(),
            span_id: format!("{:016x}", duration),
            operation: Some(operation.to_string()),
            name: operation.to_string(),
            duration,
            status_code: status.to_string(),
            service: Some("checkout".to_string()),
            ..RuntimeSpan::default()
        }
    }

    fn trace(id: &str, duration: u64) -> RuntimeTrace {
        RuntimeTrace {
            trace_id: id.to_string(),
            duration,
            ..RuntimeTrace::default()
        }
    }

    #[test]
    fn reports_slower_faster_and_error_changes() {
        let left = trace("aaaa", 100);
        let right = trace("bbbb", 120);
        let left_spans = [span("GET /checkout", 50, "ok"), span("SELECT", 20, "ok")];
        let right_spans = [span("GET /checkout", 80, "ok"), span("SELECT", 10, "error")];
        let comparison = compare_traces(&left, &left_spans, &right, &right_spans);
        assert!(comparison.comparable);
        assert_eq!(comparison.shared_operations, 2);
        assert_eq!(comparison.duration_delta, 20);
        assert_eq!(comparison.slower[0].operation, "GET /checkout");
        assert_eq!(comparison.slower[0].delta_ns, 30);
        assert_eq!(comparison.faster[0].operation, "SELECT");
        assert_eq!(comparison.new_error_spans, vec!["SELECT".to_string()]);
        assert!(comparison.missing_error_spans.is_empty());
        assert!(comparison.left_only.is_empty());
    }

    #[test]
    fn unrelated_traces_are_not_comparable() {
        let left = trace("aaaa", 100);
        let right = trace("bbbb", 120);
        let comparison = compare_traces(
            &left,
            &[span("GET /checkout", 50, "ok")],
            &right,
            &[span("INSERT order", 80, "ok")],
        );
        assert!(!comparison.comparable);
        assert!(comparison.reason.is_some());
        assert_eq!(comparison.left_only, vec!["GET /checkout".to_string()]);
        assert_eq!(comparison.right_only, vec!["INSERT order".to_string()]);
    }
}
