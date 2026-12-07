//! Write paths: index runs, the index snapshot, git history and findings.

use std::collections::BTreeMap;

use codecursor_sqlite::Value;

use crate::types::{
    HistoryFrame, HistorySkip, IndexPayload, IndexRun, IndexRunCounters, IndexedCommit,
    IndexedFinding,
};
use crate::{now, Database, Result, StorageError};

/// Counts describing what a stored index contains.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoredIndexSummary {
    pub files: usize,
    pub symbols: usize,
    pub imports: usize,
    pub edges: usize,
    pub findings: usize,
}

impl Database {
    /// Record the start of an indexing run.
    pub fn begin_run(&self, repository_id: i64, settings_json: &str) -> Result<i64> {
        self.connection.execute(
            "INSERT INTO index_runs (repository_id, started_at, status, settings_json)
             VALUES (?1, ?2, 'running', ?3)",
            &[
                Value::Integer(repository_id),
                Value::Text(now()),
                Value::Text(settings_json.to_string()),
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Record the outcome of an indexing run.
    pub fn finish_run(
        &self,
        run_id: i64,
        status: &str,
        counters: &IndexRunCounters,
        health_score: Option<u32>,
        error: Option<&str>,
    ) -> Result<()> {
        self.connection.execute(
            "UPDATE index_runs SET finished_at = ?1, status = ?2, duration_ms = ?3,
                files_indexed = ?4, symbols_indexed = ?5, imports_indexed = ?6,
                edges_indexed = ?7, unresolved_imports = ?8, external_imports = ?9,
                health_score = ?10, reused_files = ?11, error = ?12
             WHERE id = ?13",
            &[
                Value::Text(now()),
                Value::Text(status.to_string()),
                Value::Integer(counters.duration_ms as i64),
                Value::Integer(counters.files_indexed as i64),
                Value::Integer(counters.symbols_indexed as i64),
                Value::Integer(counters.imports_indexed as i64),
                Value::Integer(counters.edges_indexed as i64),
                Value::Integer(counters.unresolved_imports as i64),
                Value::Integer(counters.external_imports as i64),
                match health_score {
                    Some(score) => Value::Integer(score as i64),
                    None => Value::Null,
                },
                Value::Integer(counters.reused_files as i64),
                match error {
                    Some(message) => Value::Text(message.to_string()),
                    None => Value::Null,
                },
                Value::Integer(run_id),
            ],
        )?;
        Ok(())
    }

    /// Replace the stored snapshot for one repository with a freshly indexed one.
    pub fn store_index(
        &self,
        repository_id: i64,
        payload: &IndexPayload,
    ) -> Result<StoredIndexSummary> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();

        for statement in [
            "DELETE FROM edges WHERE repository_id = ?1",
            "DELETE FROM imports WHERE repository_id = ?1",
            "DELETE FROM symbols WHERE repository_id = ?1",
            "DELETE FROM quality_findings WHERE repository_id = ?1",
            "DELETE FROM search_index WHERE repository_id = ?1",
            "DELETE FROM files WHERE repository_id = ?1",
        ] {
            connection.execute(statement, &[Value::Integer(repository_id)])?;
        }

        let mut file_ids: BTreeMap<&str, i64> = BTreeMap::new();
        for file in &payload.files {
            connection.execute(
                "INSERT INTO files (repository_id, path, language, size_bytes, line_count,
                    content_hash, parse_status, symbol_count, imported_count, dependent_count, cycle_member)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                &[
                    Value::Integer(repository_id),
                    Value::Text(file.path.clone()),
                    Value::Text(file.language.clone()),
                    Value::Integer(file.size_bytes as i64),
                    Value::Integer(file.line_count as i64),
                    Value::Text(file.content_hash.clone()),
                    Value::Text(file.parse_status.clone()),
                    Value::Integer(file.symbol_count as i64),
                    Value::Integer(file.imported_count as i64),
                    Value::Integer(file.dependent_count as i64),
                    Value::Integer(if file.cycle_member { 1 } else { 0 }),
                ],
            )?;
            file_ids.insert(file.path.as_str(), connection.last_insert_rowid());
        }

        let mut symbol_ids: Vec<i64> = Vec::with_capacity(payload.symbols.len());
        for symbol in &payload.symbols {
            let Some(file_id) = file_ids.get(symbol.path.as_str()).copied() else {
                return Err(StorageError::Invalid(format!(
                    "symbol {} refers to unknown file {}",
                    symbol.qualified_name, symbol.path
                )));
            };
            let parent_id = match symbol.parent {
                Some(position) => symbol_ids.get(position).copied(),
                None => None,
            };
            connection.execute(
                "INSERT INTO symbols (repository_id, file_id, name, qualified_name, kind,
                    line_start, line_end, exported, signature, parent_symbol_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                &[
                    Value::Integer(repository_id),
                    Value::Integer(file_id),
                    Value::Text(symbol.name.clone()),
                    Value::Text(symbol.qualified_name.clone()),
                    Value::Text(symbol.kind.clone()),
                    Value::Integer(symbol.line_start as i64),
                    Value::Integer(symbol.line_end as i64),
                    Value::Integer(if symbol.exported { 1 } else { 0 }),
                    match &symbol.signature {
                        Some(signature) => Value::Text(signature.clone()),
                        None => Value::Null,
                    },
                    match parent_id {
                        Some(id) => Value::Integer(id),
                        None => Value::Null,
                    },
                ],
            )?;
            symbol_ids.push(connection.last_insert_rowid());
        }

        let mut import_count = 0usize;
        for import in &payload.imports {
            let Some(file_id) = file_ids.get(import.path.as_str()).copied() else {
                return Err(StorageError::Invalid(format!(
                    "import in unknown file {}",
                    import.path
                )));
            };
            let target_id = import
                .target
                .as_deref()
                .and_then(|target| file_ids.get(target).copied());
            connection.execute(
                "INSERT INTO imports (repository_id, file_id, line, specifier, kind, status,
                    package, target_file_id, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                &[
                    Value::Integer(repository_id),
                    Value::Integer(file_id),
                    Value::Integer(import.line as i64),
                    Value::Text(import.specifier.clone()),
                    Value::Text(import.kind.clone()),
                    Value::Text(import.status.clone()),
                    match &import.package {
                        Some(package) => Value::Text(package.clone()),
                        None => Value::Null,
                    },
                    match target_id {
                        Some(id) => Value::Integer(id),
                        None => Value::Null,
                    },
                    Value::Text(import.detail.clone()),
                ],
            )?;
            import_count += 1;
        }

        let mut edge_count = 0usize;
        for edge in &payload.edges {
            let (Some(source_id), Some(target_id)) = (
                file_ids.get(edge.source.as_str()).copied(),
                file_ids.get(edge.target.as_str()).copied(),
            ) else {
                continue;
            };
            connection.execute(
                "INSERT OR IGNORE INTO edges (repository_id, source_file_id, target_file_id, kind, line, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                &[
                    Value::Integer(repository_id),
                    Value::Integer(source_id),
                    Value::Integer(target_id),
                    Value::Text(edge.kind.clone()),
                    Value::Integer(edge.line as i64),
                    Value::Text(edge.status.clone()),
                ],
            )?;
            edge_count += 1;
        }

        let finding_count = self.store_findings_in(connection, repository_id, &payload.findings)?;

        for row in &payload.search_rows {
            connection.execute(
                "INSERT INTO search_index (entry_kind, repository_id, path, name, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                &[
                    Value::Text(row.kind.clone()),
                    Value::Integer(repository_id),
                    Value::Text(row.path.clone()),
                    Value::Text(row.name.clone()),
                    Value::Text(row.detail.clone()),
                ],
            )?;
        }

        transaction.commit()?;
        Ok(StoredIndexSummary {
            files: payload.files.len(),
            symbols: payload.symbols.len(),
            imports: import_count,
            edges: edge_count,
            findings: finding_count,
        })
    }

    fn store_findings_in(
        &self,
        connection: &codecursor_sqlite::Connection,
        repository_id: i64,
        findings: &[IndexedFinding],
    ) -> Result<usize> {
        for finding in findings {
            connection.execute(
                "INSERT INTO quality_findings (repository_id, rule_id, severity, path, line, message, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                &[
                    Value::Integer(repository_id),
                    Value::Text(finding.rule_id.clone()),
                    Value::Text(finding.severity.clone()),
                    Value::Text(finding.path.clone()),
                    Value::Integer(finding.line as i64),
                    Value::Text(finding.message.clone()),
                    Value::Text(finding.detail.clone()),
                ],
            )?;
        }
        Ok(findings.len())
    }

    /// Replace stored git history for a repository.
    pub fn store_commits(&self, repository_id: i64, commits: &[IndexedCommit]) -> Result<usize> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "DELETE FROM commit_files WHERE commit_id IN (SELECT id FROM commits WHERE repository_id = ?1)",
            &[Value::Integer(repository_id)],
        )?;
        connection.execute(
            "DELETE FROM commits WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        for commit in commits {
            connection.execute(
                "INSERT INTO commits (repository_id, sha, author, email, committed_at, summary,
                    files_changed, insertions, deletions)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                &[
                    Value::Integer(repository_id),
                    Value::Text(commit.sha.clone()),
                    Value::Text(commit.author.clone()),
                    Value::Text(commit.email.clone()),
                    Value::Text(commit.committed_at.clone()),
                    Value::Text(commit.summary.clone()),
                    Value::Integer(commit.files_changed as i64),
                    Value::Integer(commit.insertions as i64),
                    Value::Integer(commit.deletions as i64),
                ],
            )?;
            let commit_id = connection.last_insert_rowid();
            for file in &commit.files {
                connection.execute(
                    "INSERT INTO commit_files (commit_id, path, change_type, insertions, deletions)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    &[
                        Value::Integer(commit_id),
                        Value::Text(file.path.clone()),
                        Value::Text(file.change_type.clone()),
                        Value::Integer(file.insertions as i64),
                        Value::Integer(file.deletions as i64),
                    ],
                )?;
            }
        }
        transaction.commit()?;
        Ok(commits.len())
    }

    /// Latest run for a repository.
    pub fn latest_run(&self, repository_id: i64) -> Result<Option<IndexRun>> {
        Ok(self.connection.query_optional(
            "SELECT id, repository_id, started_at, finished_at, status, duration_ms, files_indexed,
                symbols_indexed, imports_indexed, edges_indexed, unresolved_imports, external_imports,
                health_score, reused_files, error, settings_json
             FROM index_runs WHERE repository_id = ?1 ORDER BY id DESC LIMIT 1",
            &[Value::Integer(repository_id)],
            map_run,
        )?)
    }

    /// Recent runs for a repository, newest first.
    pub fn recent_runs(&self, repository_id: i64, limit: usize) -> Result<Vec<IndexRun>> {
        Ok(self.connection.query_all(
            "SELECT id, repository_id, started_at, finished_at, status, duration_ms, files_indexed,
                symbols_indexed, imports_indexed, edges_indexed, unresolved_imports, external_imports,
                health_score, reused_files, error, settings_json
             FROM index_runs WHERE repository_id = ?1 ORDER BY id DESC LIMIT ?2",
            &[Value::Integer(repository_id), Value::Integer(limit as i64)],
            map_run,
        )?)
    }
}

fn map_run(row: &codecursor_sqlite::Row) -> codecursor_sqlite::Result<IndexRun> {
    Ok(IndexRun {
        id: row.int(0)?,
        repository_id: row.int(1)?,
        started_at: row.text(2)?,
        finished_at: row.opt_text(3)?,
        status: row.text(4)?,
        duration_ms: row.int(5)? as u64,
        files_indexed: row.int(6)? as u32,
        symbols_indexed: row.int(7)? as u32,
        imports_indexed: row.int(8)? as u32,
        edges_indexed: row.int(9)? as u32,
        unresolved_imports: row.int(10)? as u32,
        external_imports: row.int(11)? as u32,
        health_score: row.get_opt::<i64>(12)?.map(|value| value as u32),
        reused_files: row.int(13)? as u32,
        error: row.opt_text(14)?,
        settings_json: row.text(15)?,
    })
}

impl Database {
    /// Replace the sampled history of one repository.
    pub fn replace_history(
        &self,
        repository_id: i64,
        frames: &[HistoryFrame],
        commits: usize,
        skipped: &[HistorySkip],
    ) -> Result<()> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "DELETE FROM history_frames WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        for frame in frames {
            connection.execute(
                "INSERT INTO history_frames (repository_id, ordinal, commit_sha, committed_at,
                    summary, node_count, edge_count, cycle_count, cycle_members, health,
                    nodes_json, edges_json, truncated)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                &[
                    Value::Integer(repository_id),
                    Value::Integer(frame.ordinal as i64),
                    Value::Text(frame.commit_sha.clone()),
                    Value::Text(frame.committed_at.clone()),
                    Value::Text(frame.summary.clone()),
                    Value::Integer(frame.node_count as i64),
                    Value::Integer(frame.edge_count as i64),
                    Value::Integer(frame.cycle_count as i64),
                    Value::Integer(frame.cycle_members as i64),
                    Value::Integer(frame.health as i64),
                    Value::Text(serde_json::to_string(&frame.nodes)?),
                    Value::Text(serde_json::to_string(&frame.edges)?),
                    Value::Integer(if frame.truncated { 1 } else { 0 }),
                ],
            )?;
        }
        connection.execute(
            "INSERT INTO history_meta (repository_id, built_at, commits, frames, skipped_json)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(repository_id) DO UPDATE SET
                built_at = excluded.built_at,
                commits = excluded.commits,
                frames = excluded.frames,
                skipped_json = excluded.skipped_json",
            &[
                Value::Integer(repository_id),
                Value::Text(now()),
                Value::Integer(commits as i64),
                Value::Integer(frames.len() as i64),
                Value::Text(serde_json::to_string(skipped)?),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Drop every sampled history frame for one repository.
    pub fn clear_history(&self, repository_id: i64) -> Result<()> {
        self.connection.execute(
            "DELETE FROM history_frames WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        self.connection.execute(
            "DELETE FROM history_meta WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        Ok(())
    }
}
