//! Saved investigations: local, repository-scoped result snapshots that keep
//! stable pointers to the evidence they came from.
//!
//! A saved report is never silently refreshed. `stale` is true when the index
//! run it was saved against is no longer the latest one (or when it has no run
//! reference), so the interface can label it as historical and offer an
//! explicit rerun.

use codecursor_storage::types::NewInvestigation;
use serde::Serialize;

use crate::{AppError, AppService, InvestigationEvidence, Result, SavedInvestigation};

/// One row of the investigations list.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InvestigationSummary {
    pub investigation: SavedInvestigation,
    pub evidence: u32,
    /// The index run moved on (or is unknown) since this was saved.
    pub stale: bool,
}

/// A reopened investigation with its evidence references.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InvestigationDetail {
    pub investigation: SavedInvestigation,
    pub evidence: Vec<InvestigationEvidence>,
    pub stale: bool,
}

impl AppService {
    fn investigation_stale(&self, investigation: &SavedInvestigation) -> Result<bool> {
        let latest = self
            .database()
            .latest_run(investigation.repository_id)?
            .map(|run| run.id);
        Ok(match (investigation.run_id, latest) {
            (Some(saved), Some(latest)) => saved != latest,
            _ => true,
        })
    }

    /// Persists an investigation and its evidence references.
    pub fn save_investigation(
        &self,
        repository_id: i64,
        input: &NewInvestigation,
    ) -> Result<InvestigationDetail> {
        if input.kind.trim().is_empty() {
            return Err(AppError::Invalid(
                "an investigation needs a kind".to_string(),
            ));
        }
        if input.title.trim().is_empty() {
            return Err(AppError::Invalid(
                "an investigation needs a title".to_string(),
            ));
        }
        if input.payload_version < 1 {
            return Err(AppError::Invalid(
                "an investigation needs a payload version of at least 1".to_string(),
            ));
        }
        // Without an explicit run, attribute the snapshot to the current index
        // so the interface does not label a fresh report as historical.
        let mut input = input.clone();
        if input.run_id.is_none() {
            input.run_id = self.database().latest_run(repository_id)?.map(|run| run.id);
        }
        let id = self.database().save_investigation(repository_id, &input)?;
        self.investigation(id)?
            .ok_or_else(|| AppError::Invalid("the saved investigation disappeared".to_string()))
    }

    /// Investigations of a repository, newest first.
    pub fn investigations(
        &self,
        repository_id: i64,
        kind: Option<&str>,
    ) -> Result<Vec<InvestigationSummary>> {
        let rows = self.database().investigations(repository_id, kind, 200)?;
        let mut summaries = Vec::with_capacity(rows.len());
        for investigation in rows {
            let evidence = self
                .database()
                .investigation_evidence_count(investigation.id)?;
            let stale = self.investigation_stale(&investigation)?;
            summaries.push(InvestigationSummary {
                investigation,
                evidence,
                stale,
            });
        }
        Ok(summaries)
    }

    /// Reopens one investigation, or `None` when it does not exist.
    pub fn investigation(&self, id: i64) -> Result<Option<InvestigationDetail>> {
        let Some(investigation) = self.database().investigation(id)? else {
            return Ok(None);
        };
        let evidence = self.database().investigation_evidence(id)?;
        let stale = self.investigation_stale(&investigation)?;
        Ok(Some(InvestigationDetail {
            investigation,
            evidence,
            stale,
        }))
    }

    /// Renames an investigation and/or replaces its notes.
    pub fn update_investigation(
        &self,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
    ) -> Result<bool> {
        Ok(self
            .database()
            .update_investigation(id, title, description)?)
    }

    /// Deletes an investigation and its evidence references.
    pub fn delete_investigation(&self, id: i64) -> Result<bool> {
        Ok(self.database().delete_investigation(id)?)
    }
}
