//! Dataset retention.
//!
//! A policy is only a *preference*: the preview lists exactly what would be
//! removed, and nothing is deleted until the user applies it (v0.8 never
//! prunes silently). Whole datasets are removed - never individual spans - so
//! a trace can never be left inconsistent. The newest dataset is always kept.
//!
//! The reclaim estimate assumes the average bytes per span of the current
//! database; SQLite only returns the pages after a VACUUM, which the estimate
//! states.

use serde::{Deserialize, Serialize};

/// Stored retention preference for one repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RetentionPolicy {
    pub max_age_days: Option<u32>,
    pub max_spans_per_dataset: Option<u32>,
    pub max_storage_bytes: Option<u64>,
    /// Remembered preference; deleting still requires an explicit apply.
    pub auto_prune: bool,
}

/// The facts one dataset contributes to the decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionDataset {
    pub id: i64,
    pub name: String,
    pub spans: u32,
    /// Whole days since the import, computed by the caller from stored data.
    pub age_days: u64,
}

/// One dataset the policy would remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RetentionCandidate {
    pub id: i64,
    pub name: String,
    pub spans: u32,
    pub age_days: u64,
    /// `age`, `spans` or `storage`.
    pub reason: String,
}

/// What applying the policy would do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RetentionSelection {
    pub keep: Vec<i64>,
    pub remove: Vec<RetentionCandidate>,
    pub spans_removed: u64,
    /// Estimated from the average bytes per span; a VACUUM is needed to reclaim.
    pub estimated_reclaim_bytes: u64,
}

/// Selects the datasets a policy would remove.
pub fn select_retention(
    policy: &RetentionPolicy,
    datasets: &[RetentionDataset],
    storage_bytes: u64,
) -> RetentionSelection {
    let mut ordered: Vec<&RetentionDataset> = datasets.iter().collect();
    // Oldest first, so the choice is deterministic.
    ordered.sort_by(|left, right| {
        right
            .age_days
            .cmp(&left.age_days)
            .then_with(|| left.id.cmp(&right.id))
    });
    let newest = ordered.iter().map(|entry| entry.id).max();
    let mut marked: Vec<RetentionCandidate> = Vec::new();
    let mut marked_ids: Vec<i64> = Vec::new();

    for dataset in &ordered {
        if Some(dataset.id) == newest {
            continue;
        }
        let reason = if policy
            .max_age_days
            .map(|days| dataset.age_days > u64::from(days))
            .unwrap_or(false)
        {
            Some("age")
        } else if policy
            .max_spans_per_dataset
            .map(|spans| dataset.spans > spans)
            .unwrap_or(false)
        {
            Some("spans")
        } else {
            None
        };
        if let Some(reason) = reason {
            marked_ids.push(dataset.id);
            marked.push(RetentionCandidate {
                id: dataset.id,
                name: dataset.name.clone(),
                spans: dataset.spans,
                age_days: dataset.age_days,
                reason: reason.to_string(),
            });
        }
    }

    let total_spans: u64 = datasets.iter().map(|entry| u64::from(entry.spans)).sum();
    let bytes_per_span = storage_bytes.checked_div(total_spans).unwrap_or(0);

    if let Some(maximum) = policy.max_storage_bytes {
        let mut marked_spans: u64 = marked.iter().map(|entry| u64::from(entry.spans)).sum();
        let mut projected = storage_bytes.saturating_sub(marked_spans * bytes_per_span);
        for dataset in &ordered {
            if projected <= maximum {
                break;
            }
            if Some(dataset.id) == newest || marked_ids.contains(&dataset.id) {
                continue;
            }
            marked_ids.push(dataset.id);
            marked.push(RetentionCandidate {
                id: dataset.id,
                name: dataset.name.clone(),
                spans: dataset.spans,
                age_days: dataset.age_days,
                reason: "storage".to_string(),
            });
            marked_spans += u64::from(dataset.spans);
            projected = storage_bytes.saturating_sub(marked_spans * bytes_per_span);
        }
    }

    let keep: Vec<i64> = datasets
        .iter()
        .filter(|entry| !marked_ids.contains(&entry.id))
        .map(|entry| entry.id)
        .collect();
    let spans_removed: u64 = marked.iter().map(|entry| u64::from(entry.spans)).sum();
    RetentionSelection {
        keep,
        remove: marked,
        spans_removed,
        estimated_reclaim_bytes: spans_removed * bytes_per_span,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dataset(id: i64, spans: u32, age_days: u64) -> RetentionDataset {
        RetentionDataset {
            id,
            name: format!("dataset {id}"),
            spans,
            age_days,
        }
    }

    #[test]
    fn an_empty_policy_keeps_everything() {
        let selection = select_retention(
            &RetentionPolicy::default(),
            &[dataset(1, 10, 1000), dataset(2, 20, 5)],
            1_000,
        );
        assert!(selection.remove.is_empty());
        assert_eq!(selection.keep.len(), 2);
    }

    #[test]
    fn age_and_span_limits_select_whole_datasets() {
        let policy = RetentionPolicy {
            max_age_days: Some(30),
            max_spans_per_dataset: Some(50),
            ..RetentionPolicy::default()
        };
        let selection = select_retention(
            &policy,
            &[dataset(1, 10, 60), dataset(2, 100, 5), dataset(3, 10, 1)],
            3_000,
        );
        let by_id = |id: i64| selection.remove.iter().find(|entry| entry.id == id);
        assert_eq!(
            by_id(1).map(|entry| entry.reason.clone()),
            Some("age".to_string())
        );
        assert_eq!(
            by_id(2).map(|entry| entry.reason.clone()),
            Some("spans".to_string())
        );
        assert_eq!(by_id(3), None, "the newest dataset is always kept");
        assert_eq!(selection.spans_removed, 110);
        assert_eq!(selection.estimated_reclaim_bytes, 110 * (3_000 / 120));
    }

    #[test]
    fn storage_pressure_removes_the_oldest_first() {
        let policy = RetentionPolicy {
            max_storage_bytes: Some(1_000),
            ..RetentionPolicy::default()
        };
        // 300 spans, 30_000 bytes -> 100 bytes per span. One 100-span dataset frees 10_000.
        let selection = select_retention(
            &policy,
            &[dataset(1, 100, 9), dataset(2, 100, 5), dataset(3, 100, 1)],
            30_000,
        );
        let removed: Vec<i64> = selection.remove.iter().map(|entry| entry.id).collect();
        assert_eq!(removed, vec![1, 2], "the two oldest go, the newest stays");
        assert!(selection
            .remove
            .iter()
            .all(|entry| entry.reason == "storage"));
        assert_eq!(selection.keep, vec![3]);
    }

    #[test]
    fn the_newest_dataset_is_never_removed() {
        let policy = RetentionPolicy {
            max_age_days: Some(0),
            ..RetentionPolicy::default()
        };
        let selection = select_retention(&policy, &[dataset(1, 10, 500)], 1_000);
        assert!(selection.remove.is_empty());
        assert_eq!(selection.keep, vec![1]);
    }
}
