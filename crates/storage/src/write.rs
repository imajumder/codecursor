//! Write paths: index runs, the index snapshot, git history and findings.

use std::collections::BTreeMap;

use codecursor_sqlite::Value;

use crate::types::{
    HistoryFrame, HistorySkip, IndexPayload, IndexRun, IndexRunCounters, IndexedCommit,
    IndexedFinding, NewArchitectureEvaluation, NewCoverageImport, NewInvestigation, NewMessage,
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
        self.store_index_with_run(repository_id, None, payload)
    }

    /// Store one snapshot and attribute its semantic relationships to a run.
    pub fn store_index_with_run(
        &self,
        repository_id: i64,
        run_id: Option<i64>,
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
                    package, target_file_id, detail, names_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
                    Value::Text(
                        serde_json::to_string(&import.names).unwrap_or_else(|_| "[]".to_string()),
                    ),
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

        Self::refresh_relationships_in(connection, repository_id, run_id)?;
        transaction.commit()?;
        Ok(StoredIndexSummary {
            files: payload.files.len(),
            symbols: payload.symbols.len(),
            imports: import_count,
            edges: edge_count,
            findings: finding_count,
        })
    }

    /// Rebuild the semantic relationship layer from the snapshot rows that were
    /// just written. Existing relationships keep their `first_seen`; rows that
    /// the new snapshot no longer supports are removed.
    fn refresh_relationships_in(
        connection: &codecursor_sqlite::Connection,
        repository_id: i64,
        run_id: Option<i64>,
    ) -> Result<usize> {
        let now: String = connection
            .query_all("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", &[], |row| {
                row.text(0)
            })?
            .into_iter()
            .next()
            .unwrap_or_default();
        if now.is_empty() {
            return Ok(0);
        }
        let run = match run_id {
            Some(value) => Value::Integer(value),
            None => Value::Null,
        };

        // File-level imports: a resolved import targets another indexed file;
        // an external import consumes a package; anything else stays unresolved
        // and is recorded as an attempt, never as a claimed target.
        connection.execute(
            "INSERT INTO semantic_relationships (
                 repository_id, run_id, source_kind, source_ref, target_kind, target_ref,
                 relation, detection, source_path, start_line, end_line, analyzer,
                 analyzer_version, first_seen, last_seen, resolution, confidence)
             SELECT ?1, ?2, 'file', source.path,
                    CASE WHEN i.target_file_id IS NOT NULL THEN 'file'
                         WHEN i.status = 'external' THEN 'external'
                         ELSE 'unresolved' END,
                    CASE WHEN i.target_file_id IS NOT NULL THEN target.path
                         ELSE COALESCE(i.package, i.specifier) END,
                    CASE WHEN i.target_file_id IS NOT NULL THEN 'imports'
                         WHEN i.status = 'external' THEN 'consumes'
                         ELSE 'imports' END,
                    CASE WHEN i.target_file_id IS NOT NULL THEN 'resolved-import'
                         WHEN i.status = 'external' THEN 'external-import'
                         ELSE 'unresolved-import' END,
                    source.path, i.line, i.line, 'import-analyzer', '1',
                    ?3, ?3, i.status,
                    CASE WHEN i.target_file_id IS NOT NULL OR i.status = 'external'
                         THEN 'PARSED' ELSE 'UNKNOWN' END
             FROM imports i
             JOIN files source ON source.id = i.file_id
             LEFT JOIN files target ON target.id = i.target_file_id
             WHERE i.repository_id = ?1
             ON CONFLICT(repository_id, source_kind, source_ref, target_kind, target_ref,
                         relation, source_path, start_line)
             DO UPDATE SET last_seen = excluded.last_seen, run_id = excluded.run_id,
                           resolution = excluded.resolution, confidence = excluded.confidence",
            &[Value::Integer(repository_id), run, Value::Text(now.clone())],
        )?;

        // A file contains its symbols. The symbol row stays the entity; this is
        // only the typed edge from its file.
        connection.execute(
            "INSERT INTO semantic_relationships (
                 repository_id, run_id, source_kind, source_ref, target_kind, target_ref,
                 relation, detection, source_path, start_line, end_line, analyzer,
                 analyzer_version, first_seen, last_seen, resolution, confidence)
             SELECT ?1, ?2, 'file', f.path, 'symbol', s.qualified_name, 'contains',
                    'parser-symbol', f.path, s.line_start, s.line_end, 'symbol-analyzer', '1',
                    ?3, ?3, 'resolved', 'PARSED'
             FROM symbols s
             JOIN files f ON f.id = s.file_id
             WHERE s.repository_id = ?1
             ON CONFLICT(repository_id, source_kind, source_ref, target_kind, target_ref,
                         relation, source_path, start_line)
             DO UPDATE SET last_seen = excluded.last_seen, run_id = excluded.run_id",
            &[
                Value::Integer(repository_id),
                match run_id {
                    Some(value) => Value::Integer(value),
                    None => Value::Null,
                },
                Value::Text(now.clone()),
            ],
        )?;

        // Retention is decided by the current source rows, not by timestamps:
        // a relationship survives only while the import or symbol behind it
        // still exists with the same target and line.
        connection.execute(
            "DELETE FROM semantic_relationships
             WHERE repository_id = ?1 AND relation IN ('imports', 'consumes')
               AND NOT EXISTS (
                 SELECT 1 FROM imports i
                 JOIN files source ON source.id = i.file_id
                 LEFT JOIN files target ON target.id = i.target_file_id
                 WHERE i.repository_id = ?1
                   AND source.path = semantic_relationships.source_ref
                   AND i.line = semantic_relationships.start_line
                   AND (
                     (semantic_relationships.target_kind = 'file'
                        AND target.path = semantic_relationships.target_ref)
                     OR (semantic_relationships.target_kind = 'external'
                        AND i.status = 'external'
                        AND COALESCE(i.package, i.specifier) = semantic_relationships.target_ref)
                     OR (semantic_relationships.target_kind = 'unresolved'
                        AND i.target_file_id IS NULL
                        AND i.status <> 'external'
                        AND i.specifier = semantic_relationships.target_ref)
                   )
               )",
            &[Value::Integer(repository_id)],
        )?;
        connection.execute(
            "DELETE FROM semantic_relationships
             WHERE repository_id = ?1 AND relation = 'contains'
               AND NOT EXISTS (
                 SELECT 1 FROM symbols s
                 JOIN files f ON f.id = s.file_id
                 WHERE s.repository_id = ?1
                   AND f.path = semantic_relationships.source_ref
                   AND s.qualified_name = semantic_relationships.target_ref
                   AND s.line_start = semantic_relationships.start_line
               )",
            &[Value::Integer(repository_id)],
        )?;

        let total = connection.query_scalar_i64(
            "SELECT COUNT(*) FROM semantic_relationships WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        Ok(total as usize)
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

    /// Saves an investigation and its evidence references atomically.
    /// Returns the new investigation id.
    pub fn save_investigation(&self, repository_id: i64, input: &NewInvestigation) -> Result<i64> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "INSERT INTO saved_investigations (repository_id, kind, title, description,
                 created_at, updated_at, revision, run_id, payload_version, payload_json)
             VALUES (?1, ?2, ?3, ?4,
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 ?5, ?6, ?7, ?8)",
            &[
                Value::Integer(repository_id),
                Value::Text(input.kind.clone()),
                Value::Text(input.title.clone()),
                Value::Text(input.description.clone()),
                nullable_text(&input.revision),
                nullable_integer(input.run_id),
                Value::Integer(input.payload_version),
                Value::Text(input.payload_json.clone()),
            ],
        )?;
        let id = connection.last_insert_rowid();
        for evidence in &input.evidence {
            connection.execute(
                "INSERT INTO investigation_evidence (investigation_id, evidence_type, path,
                     start_line, end_line, symbol, commit_sha, relationship, classification, label)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                &[
                    Value::Integer(id),
                    Value::Text(evidence.evidence_type.clone()),
                    nullable_text(&evidence.path),
                    nullable_integer(evidence.start_line.map(i64::from)),
                    nullable_integer(evidence.end_line.map(i64::from)),
                    nullable_text(&evidence.symbol),
                    nullable_text(&evidence.commit_sha),
                    nullable_text(&evidence.relationship),
                    Value::Text(evidence.classification.clone()),
                    Value::Text(evidence.label.clone()),
                ],
            )?;
        }
        transaction.commit()?;
        Ok(id)
    }

    /// Updates the title and/or notes of a saved investigation. Returns false
    /// when the id does not exist.
    pub fn update_investigation(
        &self,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
    ) -> Result<bool> {
        if self.investigation(id)?.is_none() {
            return Ok(false);
        }
        self.connection.execute(
            "UPDATE saved_investigations SET
                 title = COALESCE(?2, title),
                 description = COALESCE(?3, description),
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
            &[
                Value::Integer(id),
                title
                    .map(|value| Value::Text(value.to_string()))
                    .unwrap_or(Value::Null),
                description
                    .map(|value| Value::Text(value.to_string()))
                    .unwrap_or(Value::Null),
            ],
        )?;
        Ok(true)
    }

    /// Deletes an investigation; its evidence rows cascade. Returns false when
    /// the id does not exist.
    pub fn delete_investigation(&self, id: i64) -> Result<bool> {
        if self.investigation(id)?.is_none() {
            return Ok(false);
        }
        self.connection.execute(
            "DELETE FROM saved_investigations WHERE id = ?1",
            &[Value::Integer(id)],
        )?;
        Ok(true)
    }

    /// Persists a coverage import with its file and line records atomically.
    /// Returns the import id.
    pub fn store_coverage_import(
        &self,
        repository_id: i64,
        input: &NewCoverageImport,
    ) -> Result<i64> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "INSERT INTO coverage_imports (repository_id, format, fingerprint, revision, imported_at,
                 source_path, file_count, lines_total, lines_hit, diagnostics_json)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?5, ?6, ?7, ?8, ?9)",
            &[
                Value::Integer(repository_id),
                Value::Text(input.format.clone()),
                Value::Text(input.fingerprint.clone()),
                nullable_text(&input.revision),
                Value::Text(input.source_path.clone()),
                Value::Integer(i64::from(input.file_count)),
                Value::Integer(i64::from(input.lines_total)),
                Value::Integer(i64::from(input.lines_hit)),
                Value::Text(input.diagnostics_json.clone()),
            ],
        )?;
        let id = connection.last_insert_rowid();
        for file in &input.files {
            connection.execute(
                "INSERT INTO coverage_file_records (import_id, path, report_path, remap_status,
                     lines_total, lines_hit)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                &[
                    Value::Integer(id),
                    Value::Text(file.path.clone()),
                    Value::Text(file.report_path.clone()),
                    Value::Text(file.remap_status.clone()),
                    Value::Integer(i64::from(file.lines_total)),
                    Value::Integer(i64::from(file.lines_hit)),
                ],
            )?;
            for (line, hits) in &file.lines {
                connection.execute(
                    "INSERT INTO coverage_line_records (import_id, file_path, line, hits)
                     VALUES (?1, ?2, ?3, ?4)",
                    &[
                        Value::Integer(id),
                        Value::Text(file.path.clone()),
                        Value::Integer(i64::from(*line)),
                        Value::Integer(*hits as i64),
                    ],
                )?;
            }
        }
        transaction.commit()?;
        Ok(id)
    }

    /// Saves a conversation and its messages atomically. Returns its id.
    pub fn save_conversation(
        &self,
        repository_id: i64,
        title: &str,
        messages: &[NewMessage],
    ) -> Result<i64> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "INSERT INTO ai_conversations (repository_id, title, created_at, updated_at)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            &[Value::Integer(repository_id), Value::Text(title.to_string())],
        )?;
        let id = connection.last_insert_rowid();
        for message in messages {
            connection.execute(
                "INSERT INTO ai_messages (conversation_id, role, content, context_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                &[
                    Value::Integer(id),
                    Value::Text(message.role.clone()),
                    Value::Text(message.content.clone()),
                    Value::Text(message.context_json.clone()),
                ],
            )?;
        }
        transaction.commit()?;
        Ok(id)
    }

    /// Appends one message to an existing conversation. Returns false when the
    /// conversation does not exist.
    pub fn append_conversation_message(
        &self,
        conversation_id: i64,
        message: &NewMessage,
    ) -> Result<bool> {
        if self.conversation(conversation_id)?.is_none() {
            return Ok(false);
        }
        self.connection.execute(
            "INSERT INTO ai_messages (conversation_id, role, content, context_json, created_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            &[
                Value::Integer(conversation_id),
                Value::Text(message.role.clone()),
                Value::Text(message.content.clone()),
                Value::Text(message.context_json.clone()),
            ],
        )?;
        self.connection.execute(
            "UPDATE ai_conversations SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            &[Value::Integer(conversation_id)],
        )?;
        Ok(true)
    }

    /// Deletes a conversation and its messages. Returns false when it does not
    /// exist.
    pub fn delete_conversation(&self, id: i64) -> Result<bool> {
        if self.conversation(id)?.is_none() {
            return Ok(false);
        }
        self.connection.execute(
            "DELETE FROM ai_conversations WHERE id = ?1",
            &[Value::Integer(id)],
        )?;
        Ok(true)
    }

    /// Stores one architecture evaluation and returns its id.
    pub fn store_architecture_evaluation(
        &self,
        repository_id: i64,
        input: &NewArchitectureEvaluation,
    ) -> Result<i64> {
        self.connection.execute(
            "INSERT INTO architecture_evaluations (repository_id, evaluated_at, compliance,
                 violations, errors, warnings, infos, violations_json)
             VALUES (?1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?2, ?3, ?4, ?5, ?6, ?7)",
            &[
                Value::Integer(repository_id),
                Value::Real(input.compliance),
                Value::Integer(i64::from(input.violations)),
                Value::Integer(i64::from(input.errors)),
                Value::Integer(i64::from(input.warnings)),
                Value::Integer(i64::from(input.infos)),
                Value::Text(input.violations_json.clone()),
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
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

fn nullable_text(value: &Option<String>) -> Value {
    match value {
        Some(text) => Value::Text(text.clone()),
        None => Value::Null,
    }
}

fn nullable_integer(value: Option<i64>) -> Value {
    match value {
        Some(number) => Value::Integer(number),
        None => Value::Null,
    }
}
