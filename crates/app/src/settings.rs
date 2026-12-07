//! Per repository configuration and workspace groups.
//!
//! Settings are typed here and stored as one JSON document per repository, so
//! the storage layer never needs to know their shape. The same document is the
//! default [`IndexOptions`] source for that repository: explicit command line
//! flags still win because they are applied after these settings.

use codecursor_core::ScanSettings;
use codecursor_indexer::IndexOptions;
use codecursor_quality::QualitySettings;
use codecursor_storage::types::WorkspaceRecord;
use serde::{Deserialize, Serialize};

use crate::{AppService, Result};

/// Everything a user can configure for one repository.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepositorySettings {
    /// Scanner exclusions and limits.
    pub scan: ScanSettings,
    /// Quality rule thresholds.
    pub quality: QualitySettings,
    /// Languages to index; empty means every language.
    pub included_languages: Vec<String>,
    /// Health score below which the desktop raises an alert.
    pub health_threshold: Option<u32>,
}

impl RepositorySettings {
    /// Apply these settings to an index run.
    pub fn apply(&self, options: &mut IndexOptions) {
        options.scan = self.scan.clone();
        options.quality = self.quality.clone();
        options.included_languages = self.included_languages.clone();
    }
}

impl AppService {
    /// Stored settings of one repository, or the defaults.
    pub fn repository_settings(&self, repository_id: i64) -> Result<RepositorySettings> {
        match self.database().repository_settings_json(repository_id)? {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(RepositorySettings::default()),
        }
    }

    pub fn save_repository_settings(
        &self,
        repository_id: i64,
        settings: &RepositorySettings,
    ) -> Result<()> {
        let encoded = serde_json::to_string(settings)
            .map_err(|error| crate::AppError::Invalid(error.to_string()))?;
        self.database()
            .set_repository_settings_json(repository_id, &encoded)?;
        Ok(())
    }

    /// Merge the stored settings of a repository into an index run.
    pub fn apply_repository_settings(
        &self,
        repository_id: i64,
        options: &mut IndexOptions,
    ) -> Result<()> {
        self.repository_settings(repository_id)?.apply(options);
        Ok(())
    }

    /// Every workspace with its assigned repositories.
    pub fn workspaces(&self) -> Result<Vec<WorkspaceRecord>> {
        Ok(self.database().workspaces()?)
    }

    pub fn create_workspace(&self, name: &str, description: &str) -> Result<WorkspaceRecord> {
        Ok(self.database().create_workspace(name, description)?)
    }

    pub fn remove_workspace(&self, workspace_id: i64) -> Result<()> {
        self.database().remove_workspace(workspace_id)?;
        Ok(())
    }

    pub fn assign_repository(&self, workspace_id: i64, repository_id: i64) -> Result<()> {
        self.database()
            .assign_repository(workspace_id, repository_id)?;
        Ok(())
    }

    pub fn unassign_repository(&self, workspace_id: i64, repository_id: i64) -> Result<()> {
        self.database()
            .unassign_repository(workspace_id, repository_id)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_apply_over_index_defaults() {
        let settings = RepositorySettings {
            included_languages: vec!["rust".to_string()],
            quality: QualitySettings {
                large_file_lines: 42,
                ..QualitySettings::default()
            },
            scan: ScanSettings {
                max_files: 7,
                ..ScanSettings::default()
            },
            ..RepositorySettings::default()
        };
        let mut options = IndexOptions::default();
        settings.apply(&mut options);
        assert_eq!(options.included_languages, vec!["rust".to_string()]);
        assert_eq!(options.quality.large_file_lines, 42);
        assert_eq!(options.scan.max_files, 7);
    }
}
