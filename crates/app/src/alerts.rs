//! Watchlist thresholds and the alerts the desktop shows after an index run.
//!
//! Alerts are computed on demand from the stored runs and the watchlist, and a
//! watched metric only alerts when it crosses its threshold: the previous value
//! is remembered in `watchlist_state`, so a file that stays above a limit does
//! not produce a notification on every poll.

use codecursor_storage::types::WatchlistEntry;
use serde::{Deserialize, Serialize};

use crate::{AppError, AppService, Result};

/// One notification-ready alert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    /// Stable identity so the UI can dismiss it once.
    pub key: String,
    /// `health` or `watchlist`.
    pub kind: String,
    /// `info`, `warning` or `danger`.
    pub severity: String,
    pub title: String,
    pub message: String,
    pub path: Option<String>,
    pub value: i64,
    pub threshold: i64,
}

/// A watchlist row as the UI sends it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchlistInput {
    pub path: String,
    pub metric: String,
    pub threshold: i64,
}

/// Alerts plus the configuration they were computed from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertView {
    pub alerts: Vec<Alert>,
    pub health_threshold: Option<u32>,
    pub watchlist: Vec<WatchlistEntry>,
}

/// Metrics a watched path can expose.
pub const METRICS: [&str; 3] = ["lines", "findings", "dependents"];

/// Direction of a health score crossing, if there was one.
pub fn health_crossing(previous: u32, current: u32, threshold: u32) -> Option<&'static str> {
    if previous >= threshold && current < threshold {
        Some("down")
    } else if previous < threshold && current >= threshold {
        Some("up")
    } else {
        None
    }
}

/// Whether a watched value crossed its threshold upwards.
pub fn crossed(previous: i64, current: i64, threshold: i64) -> bool {
    previous < threshold && current >= threshold
}

impl AppService {
    /// Alerts for one repository, updating the remembered watchlist values.
    pub fn alerts(&self, repository_id: i64) -> Result<AlertView> {
        let settings = self.repository_settings(repository_id)?;
        let mut alerts: Vec<Alert> = Vec::new();

        // Health crossing between the two most recent runs.
        if let Some(threshold) = settings.health_threshold {
            let runs = self.database().recent_runs(repository_id, 2)?;
            if let (Some(latest), Some(previous)) = (runs.first(), runs.get(1)) {
                if let (Some(current), Some(before)) = (latest.health_score, previous.health_score)
                {
                    if let Some(direction) = health_crossing(before, current, threshold) {
                        let down = direction == "down";
                        alerts.push(Alert {
                            key: format!("health:{}:{}", latest.id, threshold),
                            kind: "health".to_string(),
                            severity: if down { "danger" } else { "info" }.to_string(),
                            title: if down {
                                "Health score dropped below the threshold".to_string()
                            } else {
                                "Health score recovered above the threshold".to_string()
                            },
                            message: format!(
                                "The score moved from {} to {}; the threshold is {}.",
                                before, current, threshold
                            ),
                            path: None,
                            value: i64::from(current),
                            threshold: i64::from(threshold),
                        });
                    }
                }
            }
        }

        // Watchlist metrics.
        let watchlist = self.database().watchlist(repository_id)?;
        for entry in &watchlist {
            let current = match self.watched_value(repository_id, &entry.path, &entry.metric)? {
                Some(value) => value,
                None => continue,
            };
            let previous = self.database().watchlist_state(entry.id)?;
            let fired = previous
                .map(|value| crossed(value, current, entry.threshold))
                .unwrap_or(false);
            self.database()
                .save_watchlist_state(entry.id, current, fired)?;
            if fired {
                alerts.push(Alert {
                    key: format!("watch:{}:{}", entry.id, current),
                    kind: "watchlist".to_string(),
                    severity: "warning".to_string(),
                    title: format!("{} crossed its threshold", entry.path),
                    message: format!(
                        "{} is now {} (threshold {}).",
                        entry.metric, current, entry.threshold
                    ),
                    path: Some(entry.path.clone()),
                    value: current,
                    threshold: entry.threshold,
                });
            }
        }

        Ok(AlertView {
            alerts,
            health_threshold: settings.health_threshold,
            watchlist,
        })
    }

    fn watched_value(&self, repository_id: i64, path: &str, metric: &str) -> Result<Option<i64>> {
        let file = self.database().file_by_path(repository_id, path)?;
        let Some(file) = file else {
            return Ok(None);
        };
        Ok(match metric {
            "lines" => Some(i64::from(file.line_count)),
            "dependents" => Some(i64::from(file.dependent_count)),
            "findings" => Some(
                self.database()
                    .findings(repository_id, None)?
                    .iter()
                    .filter(|finding| finding.path == path)
                    .count() as i64,
            ),
            _ => None,
        })
    }

    /// Replace the watchlist of one repository.
    pub fn save_watchlist(&self, repository_id: i64, entries: &[WatchlistInput]) -> Result<()> {
        for entry in entries {
            if entry.path.trim().is_empty() {
                return Err(AppError::Invalid(
                    "a watched path must not be empty".to_string(),
                ));
            }
            if !METRICS.contains(&entry.metric.as_str()) {
                return Err(AppError::Invalid(format!(
                    "unknown metric {} (use one of {})",
                    entry.metric,
                    METRICS.join(", ")
                )));
            }
            if entry.threshold < 0 {
                return Err(AppError::Invalid(
                    "a threshold must not be negative".to_string(),
                ));
            }
        }
        let rows: Vec<(String, String, i64)> = entries
            .iter()
            .map(|entry| (entry.path.clone(), entry.metric.clone(), entry.threshold))
            .collect();
        self.database().replace_watchlist(repository_id, &rows)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_crossings_have_a_direction() {
        assert_eq!(health_crossing(80, 69, 70), Some("down"));
        assert_eq!(health_crossing(69, 71, 70), Some("up"));
        assert_eq!(health_crossing(75, 72, 70), None);
        assert_eq!(health_crossing(70, 70, 70), None);
    }

    #[test]
    fn watchlist_values_only_alert_on_the_crossing() {
        assert!(crossed(3, 5, 5));
        assert!(!crossed(5, 6, 5), "already above the threshold");
        assert!(!crossed(4, 4, 5));
        assert!(!crossed(6, 4, 5));
    }
}
