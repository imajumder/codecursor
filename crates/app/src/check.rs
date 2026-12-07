//! Quality gates for CI: compare the current index against a stored baseline
//! and decide whether the change is acceptable.
//!
//! A baseline records the health score, the per-rule counts and a fingerprint
//! per finding. Fingerprints are hashes, so a baseline file is compact and does
//! not reproduce messages verbatim; a new fingerprint is a new finding.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use codecursor_storage::types::{FindingRecord, RepositoryRecord};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::views::HealthScore;
use crate::{AppError, AppService, Result};

/// Format version of the baseline document.
pub const BASELINE_VERSION: u32 = 1;

/// A stored quality baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckBaseline {
    pub version: u32,
    pub created_at: String,
    pub repository: String,
    pub score: u32,
    pub weighted: u32,
    pub per_kloc: f64,
    pub total_findings: u32,
    pub by_rule: BTreeMap<String, u32>,
    /// Sorted sha-256 fingerprints of every finding.
    pub fingerprints: Vec<String>,
}

/// What a failing check should be caused by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FailOn {
    /// New findings or a lower score than the baseline.
    #[default]
    Drift,
    /// Only new findings.
    New,
    /// Only a score below the baseline or below the minimum.
    Score,
    /// Any drift at all, including a changed score.
    Any,
}

impl FailOn {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "drift" => Some(FailOn::Drift),
            "new" => Some(FailOn::New),
            "score" => Some(FailOn::Score),
            "any" => Some(FailOn::Any),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FailOn::Drift => "drift",
            FailOn::New => "new",
            FailOn::Score => "score",
            FailOn::Any => "any",
        }
    }
}

/// Thresholds applied on top of the baseline comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckPolicy {
    pub fail_on: String,
    pub min_score: Option<u32>,
    pub max_findings: Option<u32>,
}

impl Default for CheckPolicy {
    fn default() -> Self {
        Self {
            fail_on: FailOn::Drift.as_str().to_string(),
            min_score: None,
            max_findings: None,
        }
    }
}

/// Outcome of one check run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckReport {
    pub repository: RepositoryRecord,
    pub health: HealthScore,
    pub baseline: Option<CheckBaseline>,
    pub policy: CheckPolicy,
    pub new_findings: Vec<FindingRecord>,
    pub resolved_findings: u32,
    pub new_by_rule: BTreeMap<String, u32>,
    pub score_delta: i64,
    pub passed: bool,
    pub reasons: Vec<String>,
}

/// Stable hash of one finding: rule, path, line and message.
pub fn fingerprint(finding: &FindingRecord) -> String {
    let mut hasher = Sha256::new();
    hasher.update(finding.rule_id.as_bytes());
    hasher.update(b"|");
    hasher.update(finding.path.as_bytes());
    hasher.update(b"|");
    hasher.update(finding.line.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(finding.message.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Read a baseline document from disk.
pub fn read_baseline(path: &Path) -> Result<CheckBaseline> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| AppError::Invalid(format!("cannot read baseline: {error}")))?;
    let baseline: CheckBaseline = serde_json::from_str(&text)
        .map_err(|error| AppError::Invalid(format!("invalid baseline JSON: {error}")))?;
    if baseline.version != BASELINE_VERSION {
        return Err(AppError::Invalid(format!(
            "baseline version {} is not supported (expected {})",
            baseline.version, BASELINE_VERSION
        )));
    }
    Ok(baseline)
}

/// Write a baseline document as indented JSON.
pub fn write_baseline(path: &Path, baseline: &CheckBaseline) -> Result<()> {
    let encoded = serde_json::to_string_pretty(baseline)
        .map_err(|error| AppError::Invalid(error.to_string()))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| AppError::Invalid(format!("cannot create folder: {error}")))?;
        }
    }
    std::fs::write(path, encoded)
        .map_err(|error| AppError::Invalid(format!("cannot write baseline: {error}")))
}

impl AppService {
    /// Evaluate the index of one repository against an optional baseline.
    pub fn check(
        &self,
        repository_id: i64,
        baseline: Option<&CheckBaseline>,
        policy: &CheckPolicy,
    ) -> Result<CheckReport> {
        let view = self.quality(repository_id)?;
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;

        let current: BTreeSet<String> = view.findings.iter().map(fingerprint).collect();
        let previous: BTreeSet<String> = baseline
            .map(|baseline| baseline.fingerprints.iter().cloned().collect())
            .unwrap_or_default();

        let new_keys: BTreeSet<&String> = current.difference(&previous).collect();
        let resolved = previous.difference(&current).count() as u32;
        let new_findings: Vec<FindingRecord> = view
            .findings
            .iter()
            .filter(|finding| new_keys.contains(&fingerprint(finding)))
            .cloned()
            .collect();
        let mut new_by_rule: BTreeMap<String, u32> = BTreeMap::new();
        for finding in &new_findings {
            *new_by_rule.entry(finding.rule_id.clone()).or_insert(0) += 1;
        }
        let score_delta = baseline
            .map(|baseline| i64::from(view.health.score) - i64::from(baseline.score))
            .unwrap_or(0);

        let fail_on = FailOn::from_str(&policy.fail_on).unwrap_or(FailOn::Drift);
        let mut reasons: Vec<String> = Vec::new();
        if let Some(minimum) = policy.min_score {
            if view.health.score < minimum {
                reasons.push(format!(
                    "health score {} is below the minimum {}",
                    view.health.score, minimum
                ));
            }
        }
        if let Some(maximum) = policy.max_findings {
            if view.summary.total > maximum {
                reasons.push(format!(
                    "{} findings exceed the maximum {}",
                    view.summary.total, maximum
                ));
            }
        }
        if let Some(baseline) = baseline {
            let new_count = new_findings.len() as u32;
            match fail_on {
                FailOn::New => {
                    if new_count > 0 {
                        reasons.push(format!("{new_count} new finding(s) since the baseline"));
                    }
                }
                FailOn::Drift => {
                    if new_count > 0 {
                        reasons.push(format!("{new_count} new finding(s) since the baseline"));
                    }
                    if score_delta < 0 {
                        reasons.push(format!(
                            "health score dropped by {} ({} -> {})",
                            -score_delta, baseline.score, view.health.score
                        ));
                    }
                }
                FailOn::Score => {
                    if score_delta < 0 {
                        reasons.push(format!(
                            "health score dropped by {} ({} -> {})",
                            -score_delta, baseline.score, view.health.score
                        ));
                    }
                }
                FailOn::Any => {
                    if new_count > 0 || score_delta != 0 {
                        reasons.push(format!(
                            "drift: {} new finding(s), score change {}",
                            new_count, score_delta
                        ));
                    }
                }
            }
        } else if fail_on != FailOn::Drift || policy.min_score.is_none() {
            // No baseline to compare with: only explicit thresholds can fail.
        }

        Ok(CheckReport {
            repository,
            health: view.health.clone(),
            baseline: baseline.cloned(),
            policy: policy.clone(),
            new_findings,
            resolved_findings: resolved,
            new_by_rule,
            score_delta,
            passed: reasons.is_empty(),
            reasons,
        })
    }

    /// Build a baseline from the current index and store it for the repository.
    pub fn create_check_baseline(&self, repository_id: i64) -> Result<CheckBaseline> {
        let view = self.quality(repository_id)?;
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let mut fingerprints: Vec<String> = view.findings.iter().map(fingerprint).collect();
        fingerprints.sort();
        fingerprints.dedup();
        let baseline = CheckBaseline {
            version: BASELINE_VERSION,
            created_at: codecursor_storage::now(),
            repository: repository.root,
            score: view.health.score,
            weighted: view.health.weighted,
            per_kloc: view.health.per_kloc,
            total_findings: view.summary.total,
            by_rule: view.summary.by_rule.clone(),
            fingerprints,
        };
        self.database().save_check_baseline(
            repository_id,
            &serde_json::to_string(&baseline)
                .map_err(|error| AppError::Invalid(error.to_string()))?,
        )?;
        Ok(baseline)
    }

    /// The stored baseline of a repository, if one was created.
    pub fn stored_check_baseline(&self, repository_id: i64) -> Result<Option<CheckBaseline>> {
        match self.database().check_baseline(repository_id)? {
            Some(json) => Ok(serde_json::from_str(&json).ok()),
            None => Ok(None),
        }
    }
}
