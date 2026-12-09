//! Intelligence Overview: one snapshot that ties the separate intelligence
//! systems together for the home screen.
//!
//! Every pulse is the output of its own service; a module that cannot run is
//! reported as a limitation instead of a zero or a guessed value.

use serde::Serialize;

use crate::{AppService, Result};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchitecturePulse {
    pub compliance: f64,
    pub violations: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChangePulse {
    pub classification: String,
    pub changed: usize,
    pub affected: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HistoryPulse {
    pub ordinal: u32,
    pub committed_at: String,
    pub health: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct IntelligenceOverview {
    pub repository: String,
    pub health: u32,
    pub grade: String,
    pub findings: u32,
    pub error_findings: u32,
    pub warning_findings: u32,
    pub architecture: Option<ArchitecturePulse>,
    pub change: Option<ChangePulse>,
    pub investigations: u32,
    pub stale_investigations: u32,
    pub history_frames: u32,
    pub latest_frame: Option<HistoryPulse>,
    pub coverage_imported: bool,
    pub limitations: Vec<String>,
}

impl AppService {
    /// Builds the cross-module pulse shown on the Overview screen.
    pub fn intelligence_overview(&self, repository_id: i64) -> Result<IntelligenceOverview> {
        let overview = self.overview(repository_id)?;
        let mut limitations = Vec::new();

        let architecture = match self.architecture_check(repository_id) {
            Ok(check) => Some(ArchitecturePulse {
                compliance: check.report.compliance,
                violations: check.report.violations.len(),
                errors: check.report.counts.errors,
            }),
            Err(_) => {
                limitations
                    .push("No valid architecture policy, so compliance is not shown.".to_string());
                None
            }
        };

        let change = match self.change_radar(repository_id, None, None, false, 2, None) {
            Ok(view) => Some(ChangePulse {
                classification: view.classification,
                changed: view.changed.len(),
                affected: view.affected_total,
            }),
            Err(error) => {
                limitations.push(format!("Change Radar unavailable: {error}"));
                None
            }
        };

        let (investigations, stale_investigations) = match self.investigations(repository_id, None)
        {
            Ok(list) => (
                list.len() as u32,
                list.iter().filter(|entry| entry.stale).count() as u32,
            ),
            Err(error) => {
                limitations.push(format!("Saved investigations unavailable: {error}"));
                (0, 0)
            }
        };

        let frames = self.database().history(repository_id)?;
        let latest_frame = frames.last().map(|frame| HistoryPulse {
            ordinal: frame.ordinal,
            committed_at: frame.committed_at.clone(),
            health: frame.health,
        });

        limitations
            .push("Coverage is not persisted yet, so no coverage summary is shown.".to_string());

        Ok(IntelligenceOverview {
            repository: overview.repository.repository.name,
            health: overview.health.score,
            grade: overview.health.grade,
            findings: overview.quality.total,
            error_findings: overview.quality.errors,
            warning_findings: overview.quality.warnings,
            architecture,
            change,
            investigations,
            stale_investigations,
            history_frames: frames.len() as u32,
            latest_frame,
            coverage_imported: false,
            limitations,
        })
    }
}
