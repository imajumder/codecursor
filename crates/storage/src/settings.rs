//! Workspace, per repository settings, incremental cache, baseline and watchlist
//! persistence.
//!
//! The storage layer keeps these documents opaque (JSON strings): the typed
//! shapes live in `codecursor-app`, so a settings change never needs a schema
//! change here.

use codecursor_sqlite::Value;

use crate::types::{WatchlistEntry, WorkspaceRecord};
use crate::{now, Database, Result, StorageError};

impl Database {
    /// Every workspace with the repositories assigned to it.
    pub fn workspaces(&self) -> Result<Vec<WorkspaceRecord>> {
        let rows = self.connection.query_all(
            "SELECT id, name, description, created_at FROM workspaces ORDER BY name COLLATE NOCASE",
            &[],
            |row| {
                Ok(WorkspaceRecord {
                    id: row.int(0)?,
                    name: row.text(1)?,
                    description: row.text(2)?,
                    created_at: row.text(3)?,
                    repository_ids: Vec::new(),
                })
            },
        )?;
        let mut workspaces = rows;
        for workspace in workspaces.iter_mut() {
            workspace.repository_ids = self.connection.query_all(
                "SELECT repository_id FROM workspace_repositories WHERE workspace_id = ?1
                 ORDER BY repository_id",
                &[Value::Integer(workspace.id)],
                |row| row.int(0),
            )?;
        }
        Ok(workspaces)
    }

    /// Create a workspace, or return the existing one with the same name.
    pub fn create_workspace(&self, name: &str, description: &str) -> Result<WorkspaceRecord> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Invalid(
                "a workspace needs a name".to_string(),
            ));
        }
        self.connection.execute(
            "INSERT INTO workspaces (name, description, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(name) DO UPDATE SET description = excluded.description",
            &[
                Value::Text(trimmed.to_string()),
                Value::Text(description.to_string()),
                Value::Text(now()),
            ],
        )?;
        let mut matches = self
            .workspaces()?
            .into_iter()
            .filter(|workspace| workspace.name.eq_ignore_ascii_case(trimmed));
        matches
            .next()
            .ok_or_else(|| StorageError::Invalid("workspace vanished after insert".to_string()))
    }

    pub fn remove_workspace(&self, workspace_id: i64) -> Result<()> {
        self.connection.execute(
            "DELETE FROM workspaces WHERE id = ?1",
            &[Value::Integer(workspace_id)],
        )?;
        Ok(())
    }

    pub fn assign_repository(&self, workspace_id: i64, repository_id: i64) -> Result<()> {
        self.connection.execute(
            "INSERT OR IGNORE INTO workspace_repositories (workspace_id, repository_id)
             VALUES (?1, ?2)",
            &[Value::Integer(workspace_id), Value::Integer(repository_id)],
        )?;
        Ok(())
    }

    pub fn unassign_repository(&self, workspace_id: i64, repository_id: i64) -> Result<()> {
        self.connection.execute(
            "DELETE FROM workspace_repositories WHERE workspace_id = ?1 AND repository_id = ?2",
            &[Value::Integer(workspace_id), Value::Integer(repository_id)],
        )?;
        Ok(())
    }

    /// Stored settings document of one repository, if it was ever saved.
    pub fn repository_settings_json(&self, repository_id: i64) -> Result<Option<String>> {
        Ok(self.connection.query_optional(
            "SELECT settings_json FROM repository_settings WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
            |row| row.text(0),
        )?)
    }

    pub fn set_repository_settings_json(&self, repository_id: i64, json: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO repository_settings (repository_id, settings_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(repository_id) DO UPDATE SET
                settings_json = excluded.settings_json,
                updated_at = excluded.updated_at",
            &[
                Value::Integer(repository_id),
                Value::Text(json.to_string()),
                Value::Text(now()),
            ],
        )?;
        Ok(())
    }

    /// Cached analyses of one repository: (path, content hash, parsed JSON).
    pub fn parse_cache(&self, repository_id: i64) -> Result<Vec<(String, String, String)>> {
        Ok(self.connection.query_all(
            "SELECT path, content_hash, parsed_json FROM parse_cache WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
            |row| Ok((row.text(0)?, row.text(1)?, row.text(2)?)),
        )?)
    }

    /// Replace the cached analyses of one repository with the current set.
    pub fn replace_parse_cache(
        &self,
        repository_id: i64,
        entries: &[(String, String, String)],
    ) -> Result<()> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "DELETE FROM parse_cache WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        for (path, hash, json) in entries {
            connection.execute(
                "INSERT INTO parse_cache (repository_id, path, content_hash, parsed_json)
                 VALUES (?1, ?2, ?3, ?4)",
                &[
                    Value::Integer(repository_id),
                    Value::Text(path.clone()),
                    Value::Text(hash.clone()),
                    Value::Text(json.clone()),
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn check_baseline(&self, repository_id: i64) -> Result<Option<String>> {
        Ok(self.connection.query_optional(
            "SELECT baseline_json FROM check_baselines WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
            |row| row.text(0),
        )?)
    }

    pub fn save_check_baseline(&self, repository_id: i64, baseline_json: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO check_baselines (repository_id, baseline_json, created_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(repository_id) DO UPDATE SET
                baseline_json = excluded.baseline_json,
                created_at = excluded.created_at",
            &[
                Value::Integer(repository_id),
                Value::Text(baseline_json.to_string()),
                Value::Text(now()),
            ],
        )?;
        Ok(())
    }

    /// Watched paths of one repository.
    pub fn watchlist(&self, repository_id: i64) -> Result<Vec<WatchlistEntry>> {
        Ok(self.connection.query_all(
            "SELECT id, path, metric, threshold, created_at FROM watchlist
             WHERE repository_id = ?1 ORDER BY path, metric",
            &[Value::Integer(repository_id)],
            |row| {
                Ok(WatchlistEntry {
                    id: row.int(0)?,
                    path: row.text(1)?,
                    metric: row.text(2)?,
                    threshold: row.int(3)?,
                    created_at: row.text(4)?,
                })
            },
        )?)
    }

    /// Replace every watched path of one repository.
    ///
    /// Entries that keep the same path and metric keep their state, so editing
    /// a threshold does not silently swallow the next crossing.
    pub fn replace_watchlist(
        &self,
        repository_id: i64,
        entries: &[(String, String, i64)],
    ) -> Result<()> {
        let existing = self.watchlist(repository_id)?;
        let wanted: std::collections::BTreeSet<(String, String)> = entries
            .iter()
            .map(|(path, metric, _)| (path.clone(), metric.clone()))
            .collect();
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        for entry in &existing {
            if !wanted.contains(&(entry.path.clone(), entry.metric.clone())) {
                connection.execute(
                    "DELETE FROM watchlist WHERE id = ?1",
                    &[Value::Integer(entry.id)],
                )?;
            }
        }
        for (path, metric, threshold) in entries {
            let kept = existing
                .iter()
                .find(|entry| &entry.path == path && &entry.metric == metric);
            match kept {
                Some(entry) => {
                    connection.execute(
                        "UPDATE watchlist SET threshold = ?1 WHERE id = ?2",
                        &[Value::Integer(*threshold), Value::Integer(entry.id)],
                    )?;
                }
                None => {
                    connection.execute(
                        "INSERT INTO watchlist (repository_id, path, metric, threshold, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        &[
                            Value::Integer(repository_id),
                            Value::Text(path.clone()),
                            Value::Text(metric.clone()),
                            Value::Integer(*threshold),
                            Value::Text(now()),
                        ],
                    )?;
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Last observed value of one watched path.
    pub fn watchlist_state(&self, watchlist_id: i64) -> Result<Option<i64>> {
        Ok(self.connection.query_optional(
            "SELECT last_value FROM watchlist_state WHERE watchlist_id = ?1",
            &[Value::Integer(watchlist_id)],
            |row| row.int(0),
        )?)
    }

    /// Record the current value, remembering when an alert was last produced.
    pub fn save_watchlist_state(
        &self,
        watchlist_id: i64,
        last_value: i64,
        alert: bool,
    ) -> Result<()> {
        self.connection.execute(
            "INSERT INTO watchlist_state (watchlist_id, last_value, last_alert_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(watchlist_id) DO UPDATE SET
                last_value = excluded.last_value,
                last_alert_at = COALESCE(excluded.last_alert_at, watchlist_state.last_alert_at)",
            &[
                Value::Integer(watchlist_id),
                Value::Integer(last_value),
                if alert {
                    Value::Text(now())
                } else {
                    Value::Null
                },
            ],
        )?;
        Ok(())
    }

    /// Run one read-only statement and convert its values for JSON transport.
    pub fn query_readonly(&self, sql: &str, limit: usize) -> Result<crate::types::SqlRows> {
        let result = self.connection.query_readonly(sql, limit)?;
        Ok(crate::types::SqlRows {
            columns: result.columns,
            rows: result
                .rows
                .into_iter()
                .map(|row| row.into_iter().map(value_to_json).collect())
                .collect(),
            truncated: result.truncated,
        })
    }
}

/// Convert one SQLite value into a JSON value (blobs become a size note).
fn value_to_json(value: codecursor_sqlite::Value) -> serde_json::Value {
    use codecursor_sqlite::Value;
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Integer(number) => serde_json::json!(number),
        Value::Real(number) => serde_json::json!(number),
        Value::Text(text) => serde_json::Value::String(text),
        Value::Blob(bytes) => serde_json::Value::String(format!("<blob {} bytes>", bytes.len())),
    }
}
