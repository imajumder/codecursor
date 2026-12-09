//! Read paths used by the application.

use codecursor_sqlite::{Row, Value};

use crate::types::{
    ArchitectureEvaluation, CoChange, CommitFileRecord, CommitRecord, ConversationRecord,
    CoverageFileRecord, CoverageImport, CoverageLineRecord, EdgeRecord, FileFilter, FileRecord,
    FileSort, FindingRecord, HistoryFrame, HistoryMeta, HistorySkip, HotFile, ImportRecord,
    InvestigationEvidence, LanguageStat, MessageRecord, PathCommitStats, RelationshipRecord,
    RepositoryCounts, SavedInvestigation, SymbolRecord,
};
use crate::{Database, Result};

impl Database {
    /// Aggregate counters for the overview screen.
    pub fn counts(&self, repository_id: i64) -> Result<RepositoryCounts> {
        let files = self.files_scalar(
            "SELECT COUNT(*) FROM files WHERE repository_id = ?1",
            repository_id,
        )?;
        let symbols = self.files_scalar(
            "SELECT COUNT(*) FROM symbols WHERE repository_id = ?1",
            repository_id,
        )?;
        let imports = self.files_scalar(
            "SELECT COUNT(*) FROM imports WHERE repository_id = ?1",
            repository_id,
        )?;
        let edges = self.files_scalar(
            "SELECT COUNT(*) FROM edges WHERE repository_id = ?1",
            repository_id,
        )?;
        let total_lines = self.files_scalar(
            "SELECT COALESCE(SUM(line_count), 0) FROM files WHERE repository_id = ?1",
            repository_id,
        )?;
        let unresolved_imports = self.files_scalar(
            "SELECT COUNT(*) FROM imports WHERE repository_id = ?1 AND status = 'unresolved'",
            repository_id,
        )?;
        let external_imports = self.files_scalar(
            "SELECT COUNT(*) FROM imports WHERE repository_id = ?1 AND status = 'external'",
            repository_id,
        )?;
        let cycle_members = self.files_scalar(
            "SELECT COUNT(*) FROM files WHERE repository_id = ?1 AND cycle_member = 1",
            repository_id,
        )?;
        Ok(RepositoryCounts {
            files: files as u32,
            symbols: symbols as u32,
            imports: imports as u32,
            edges: edges as u32,
            total_lines: total_lines as u64,
            unresolved_imports: unresolved_imports as u32,
            external_imports: external_imports as u32,
            cycle_members: cycle_members as u32,
        })
    }

    fn files_scalar(&self, sql: &str, repository_id: i64) -> Result<i64> {
        Ok(self
            .connection
            .query_scalar_i64(sql, &[Value::Integer(repository_id)])?)
    }

    /// Files and lines per language.
    pub fn language_stats(&self, repository_id: i64) -> Result<Vec<LanguageStat>> {
        Ok(self.connection.query_all(
            "SELECT language, COUNT(*) AS files, COALESCE(SUM(line_count), 0) AS lines
             FROM files WHERE repository_id = ?1
             GROUP BY language ORDER BY lines DESC, language",
            &[Value::Integer(repository_id)],
            |row| {
                Ok(LanguageStat {
                    language: row.text(0)?,
                    files: row.int(1)? as u32,
                    lines: row.int(2)? as u64,
                })
            },
        )?)
    }

    /// Parse status distribution, used to surface analysis gaps honestly.
    pub fn parse_status_breakdown(&self, repository_id: i64) -> Result<Vec<(String, u32)>> {
        Ok(self.connection.query_all(
            "SELECT parse_status, COUNT(*) FROM files WHERE repository_id = ?1
             GROUP BY parse_status ORDER BY 2 DESC",
            &[Value::Integer(repository_id)],
            |row| Ok((row.text(0)?, row.int(1)? as u32)),
        )?)
    }

    /// List files with optional filters.
    pub fn list_files(&self, repository_id: i64, filter: &FileFilter) -> Result<Vec<FileRecord>> {
        let mut sql = String::from(
            "SELECT id, path, language, size_bytes, line_count, content_hash, parse_status,
                symbol_count, imported_count, dependent_count, cycle_member
             FROM files WHERE repository_id = ?1",
        );
        let mut params: Vec<Value> = vec![Value::Integer(repository_id)];
        if let Some(language) = &filter.language {
            sql.push_str(" AND language = ?");
            params.push(Value::Text(language.clone()));
        }
        if let Some(directory) = &filter.directory {
            if !directory.is_empty() {
                sql.push_str(" AND path LIKE ? ESCAPE '\\'");
                params.push(Value::Text(format!("{}/%", escape_like(directory))));
            }
        }
        sql.push_str(match filter.sort {
            FileSort::Path => " ORDER BY path",
            FileSort::Lines => " ORDER BY line_count DESC, path",
            FileSort::Size => " ORDER BY size_bytes DESC, path",
            FileSort::Dependents => " ORDER BY dependent_count DESC, path",
            FileSort::Dependencies => " ORDER BY imported_count DESC, path",
        });
        if let Some(limit) = filter.limit {
            sql.push_str(" LIMIT ?");
            params.push(Value::Integer(limit as i64));
        }
        Ok(self.connection.query_all(&sql, &params, map_file)?)
    }

    /// Every file of a repository, ordered by path.
    pub fn all_files(&self, repository_id: i64) -> Result<Vec<FileRecord>> {
        self.list_files(repository_id, &FileFilter::new())
    }

    /// Every symbol of a repository, ordered by file and line.
    pub fn all_symbols(&self, repository_id: i64) -> Result<Vec<SymbolRecord>> {
        Ok(self.connection.query_all(
            "SELECT s.id, s.file_id, f.path, s.name, s.qualified_name, s.kind, s.line_start,
                s.line_end, s.exported, s.signature
             FROM symbols s JOIN files f ON f.id = s.file_id
             WHERE s.repository_id = ?1 ORDER BY f.path, s.line_start",
            &[Value::Integer(repository_id)],
            map_symbol,
        )?)
    }

    pub fn file_by_path(&self, repository_id: i64, path: &str) -> Result<Option<FileRecord>> {
        Ok(self.connection.query_optional(
            "SELECT id, path, language, size_bytes, line_count, content_hash, parse_status,
                symbol_count, imported_count, dependent_count, cycle_member
             FROM files WHERE repository_id = ?1 AND path = ?2",
            &[Value::Integer(repository_id), Value::Text(path.to_string())],
            map_file,
        )?)
    }

    pub fn file_by_id(&self, file_id: i64) -> Result<Option<FileRecord>> {
        Ok(self.connection.query_optional(
            "SELECT id, path, language, size_bytes, line_count, content_hash, parse_status,
                symbol_count, imported_count, dependent_count, cycle_member
             FROM files WHERE id = ?1",
            &[Value::Integer(file_id)],
            map_file,
        )?)
    }

    pub fn symbols_for_file(&self, file_id: i64) -> Result<Vec<SymbolRecord>> {
        Ok(self.connection.query_all(
            "SELECT s.id, s.file_id, f.path, s.name, s.qualified_name, s.kind, s.line_start,
                s.line_end, s.exported, s.signature
             FROM symbols s JOIN files f ON f.id = s.file_id
             WHERE s.file_id = ?1 ORDER BY s.line_start, s.id",
            &[Value::Integer(file_id)],
            map_symbol,
        )?)
    }

    pub fn imports_for_file(&self, file_id: i64) -> Result<Vec<ImportRecord>> {
        Ok(self.connection.query_all(
            "SELECT i.id, f.path, i.line, i.specifier, i.kind, i.status, i.package,
                t.path AS target_path, i.detail, i.names_json
             FROM imports i
             JOIN files f ON f.id = i.file_id
             LEFT JOIN files t ON t.id = i.target_file_id
             WHERE i.file_id = ?1 ORDER BY i.line, i.id",
            &[Value::Integer(file_id)],
            map_import,
        )?)
    }

    /// Imports with a given resolution status, ordered by file and line.
    pub fn imports_by_status(&self, repository_id: i64, status: &str) -> Result<Vec<ImportRecord>> {
        Ok(self.connection.query_all(
            "SELECT i.id, f.path, i.line, i.specifier, i.kind, i.status, i.package,
                t.path AS target_path, i.detail, i.names_json
             FROM imports i
             JOIN files f ON f.id = i.file_id
             LEFT JOIN files t ON t.id = i.target_file_id
             WHERE i.repository_id = ?1 AND i.status = ?2 ORDER BY f.path, i.line",
            &[
                Value::Integer(repository_id),
                Value::Text(status.to_string()),
            ],
            map_import,
        )?)
    }

    /// Every resolved edge of a repository.
    pub fn all_edges(&self, repository_id: i64) -> Result<Vec<EdgeRecord>> {
        Ok(self.connection.query_all(
            "SELECT s.path, t.path, e.kind, e.line, e.status
             FROM edges e
             JOIN files s ON s.id = e.source_file_id
             JOIN files t ON t.id = e.target_file_id
             WHERE e.repository_id = ?1 ORDER BY s.path, e.line, t.path",
            &[Value::Integer(repository_id)],
            |row| {
                Ok(EdgeRecord {
                    source: row.text(0)?,
                    target: row.text(1)?,
                    kind: row.text(2)?,
                    line: row.int(3)? as u32,
                    status: row.text(4)?,
                })
            },
        )?)
    }

    /// Most recent commits.
    pub fn commits(&self, repository_id: i64, limit: usize) -> Result<Vec<CommitRecord>> {
        Ok(self.connection.query_all(
            "SELECT id, sha, author, email, committed_at, summary, files_changed, insertions, deletions
             FROM commits WHERE repository_id = ?1
             ORDER BY committed_at DESC, id DESC LIMIT ?2",
            &[Value::Integer(repository_id), Value::Integer(limit as i64)],
            map_commit,
        )?)
    }

    /// Commits that touched any of the given paths, newest first.
    pub fn commits_for_paths(
        &self,
        repository_id: i64,
        paths: &[String],
        limit: usize,
    ) -> Result<Vec<CommitRecord>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut sql = String::from(
            "SELECT DISTINCT c.id, c.sha, c.author, c.email, c.committed_at, c.summary,
                    c.files_changed, c.insertions, c.deletions
             FROM commits c JOIN commit_files f ON f.commit_id = c.id
             WHERE c.repository_id = ?1 AND f.path IN (",
        );
        let mut params = vec![Value::Integer(repository_id)];
        for (index, path) in paths.iter().enumerate() {
            if index > 0 {
                sql.push_str(", ");
            }
            sql.push('?');
            params.push(Value::Text(path.clone()));
        }
        sql.push_str(") ORDER BY c.committed_at DESC, c.id DESC LIMIT ?");
        params.push(Value::Integer(limit.clamp(1, 500) as i64));
        Ok(self.connection.query_all(&sql, &params, map_commit)?)
    }

    /// Churn per path over the stored history.
    pub fn path_commit_stats(
        &self,
        repository_id: i64,
        paths: &[String],
    ) -> Result<Vec<PathCommitStats>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut sql = String::from(
            "SELECT f.path, COUNT(*), COALESCE(SUM(f.insertions), 0),
                    COALESCE(SUM(f.deletions), 0), MAX(c.committed_at)
             FROM commit_files f JOIN commits c ON c.id = f.commit_id
             WHERE c.repository_id = ?1 AND f.path IN (",
        );
        let mut params = vec![Value::Integer(repository_id)];
        for (index, path) in paths.iter().enumerate() {
            if index > 0 {
                sql.push_str(", ");
            }
            sql.push('?');
            params.push(Value::Text(path.clone()));
        }
        sql.push_str(") GROUP BY f.path ORDER BY COUNT(*) DESC, f.path");
        Ok(self.connection.query_all(&sql, &params, |row| {
            Ok(PathCommitStats {
                path: row.text(0)?,
                commits: row.int(1)? as u32,
                insertions: row.int(2)? as u32,
                deletions: row.int(3)? as u32,
                last_committed_at: row.opt_text(4)?,
            })
        })?)
    }

    pub fn commit_files(&self, commit_id: i64) -> Result<Vec<CommitFileRecord>> {
        Ok(self.connection.query_all(
            "SELECT path, change_type, insertions, deletions FROM commit_files
             WHERE commit_id = ?1 ORDER BY path",
            &[Value::Integer(commit_id)],
            |row| {
                Ok(CommitFileRecord {
                    path: row.text(0)?,
                    change_type: row.text(1)?,
                    insertions: row.int(2)? as u32,
                    deletions: row.int(3)? as u32,
                })
            },
        )?)
    }

    /// Files ordered by commit activity.
    pub fn hot_files(&self, repository_id: i64, limit: usize) -> Result<Vec<HotFile>> {
        Ok(self.connection.query_all(
            "SELECT cf.path, COUNT(*) AS commits, COALESCE(SUM(cf.insertions + cf.deletions), 0) AS churn
             FROM commit_files cf JOIN commits c ON c.id = cf.commit_id
             WHERE c.repository_id = ?1
             GROUP BY cf.path ORDER BY commits DESC, churn DESC, cf.path LIMIT ?2",
            &[Value::Integer(repository_id), Value::Integer(limit as i64)],
            |row| {
                Ok(HotFile {
                    path: row.text(0)?,
                    commits: row.int(1)? as u32,
                    churn: row.int(2)?,
                })
            },
        )?)
    }

    /// Pairs of files that change in the same commits.
    pub fn co_changes(&self, repository_id: i64, limit: usize) -> Result<Vec<CoChange>> {
        Ok(self.connection.query_all(
            "SELECT a.path, b.path, COUNT(*) AS shared
             FROM commit_files a
             JOIN commit_files b ON b.commit_id = a.commit_id AND a.path < b.path
             JOIN commits c ON c.id = a.commit_id
             WHERE c.repository_id = ?1
             GROUP BY a.path, b.path HAVING COUNT(*) > 1
             ORDER BY shared DESC, a.path, b.path LIMIT ?2",
            &[Value::Integer(repository_id), Value::Integer(limit as i64)],
            |row| {
                Ok(CoChange {
                    left: row.text(0)?,
                    right: row.text(1)?,
                    commits: row.int(2)? as u32,
                })
            },
        )?)
    }

    /// Commit counts per author.
    pub fn author_stats(&self, repository_id: i64) -> Result<Vec<(String, u32)>> {
        Ok(self.connection.query_all(
            "SELECT author, COUNT(*) FROM commits WHERE repository_id = ?1
             GROUP BY author ORDER BY 2 DESC, author",
            &[Value::Integer(repository_id)],
            |row| Ok((row.text(0)?, row.int(1)? as u32)),
        )?)
    }

    /// Stored quality findings, optionally filtered by rule.
    pub fn findings(
        &self,
        repository_id: i64,
        rule_id: Option<&str>,
    ) -> Result<Vec<FindingRecord>> {
        let mut sql = String::from(
            "SELECT rule_id, severity, path, line, message, detail FROM quality_findings
             WHERE repository_id = ?1",
        );
        let mut params = vec![Value::Integer(repository_id)];
        if let Some(rule_id) = rule_id {
            sql.push_str(" AND rule_id = ?");
            params.push(Value::Text(rule_id.to_string()));
        }
        sql.push_str(" ORDER BY rule_id, path, line");
        Ok(self.connection.query_all(&sql, &params, |row| {
            Ok(FindingRecord {
                rule_id: row.text(0)?,
                severity: row.text(1)?,
                path: row.text(2)?,
                line: row.int(3)? as u32,
                message: row.text(4)?,
                detail: row.text(5)?,
            })
        })?)
    }

    /// Typed relationships for a repository, optionally narrowed by source
    /// identity or relation. Always bounded by `limit`.
    pub fn relationships(
        &self,
        repository_id: i64,
        source_kind: Option<&str>,
        source_ref: Option<&str>,
        relation: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RelationshipRecord>> {
        let mut sql = String::from(
            "SELECT id, run_id, source_kind, source_ref, target_kind, target_ref, relation,
                    detection, source_path, start_line, end_line, analyzer, analyzer_version,
                    resolution, confidence, first_seen, last_seen
             FROM semantic_relationships WHERE repository_id = ?1",
        );
        let mut params = vec![Value::Integer(repository_id)];
        if let Some(kind) = source_kind {
            sql.push_str(" AND source_kind = ?");
            params.push(Value::Text(kind.to_string()));
        }
        if let Some(reference) = source_ref {
            sql.push_str(" AND source_ref = ?");
            params.push(Value::Text(reference.to_string()));
        }
        if let Some(relation) = relation {
            sql.push_str(" AND relation = ?");
            params.push(Value::Text(relation.to_string()));
        }
        sql.push_str(" ORDER BY relation, source_ref, start_line, target_ref LIMIT ?");
        params.push(Value::Integer(limit.clamp(1, 5000) as i64));
        Ok(self.connection.query_all(&sql, &params, |row| {
            Ok(RelationshipRecord {
                id: row.int(0)?,
                run_id: row.get_opt(1)?,
                source_kind: row.text(2)?,
                source_ref: row.text(3)?,
                target_kind: row.text(4)?,
                target_ref: row.text(5)?,
                relation: row.text(6)?,
                detection: row.text(7)?,
                source_path: row.opt_text(8)?,
                start_line: row.get_opt::<i64>(9)?.map(|value| value as u32),
                end_line: row.get_opt::<i64>(10)?.map(|value| value as u32),
                analyzer: row.text(11)?,
                analyzer_version: row.text(12)?,
                resolution: row.text(13)?,
                confidence: row.text(14)?,
                first_seen: row.text(15)?,
                last_seen: row.text(16)?,
            })
        })?)
    }

    /// Saved investigations of a repository, newest first, optionally by kind.
    pub fn investigations(
        &self,
        repository_id: i64,
        kind: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SavedInvestigation>> {
        let mut sql = String::from(
            "SELECT id, repository_id, kind, title, description, created_at, updated_at,
                    revision, run_id, payload_version, payload_json
             FROM saved_investigations WHERE repository_id = ?1",
        );
        let mut params = vec![Value::Integer(repository_id)];
        if let Some(kind) = kind {
            sql.push_str(" AND kind = ?");
            params.push(Value::Text(kind.to_string()));
        }
        sql.push_str(" ORDER BY updated_at DESC, id DESC LIMIT ?");
        params.push(Value::Integer(limit.clamp(1, 500) as i64));
        Ok(self
            .connection
            .query_all(&sql, &params, map_investigation)?)
    }

    /// One saved investigation, if it exists.
    pub fn investigation(&self, id: i64) -> Result<Option<SavedInvestigation>> {
        Ok(self
            .connection
            .query_all(
                "SELECT id, repository_id, kind, title, description, created_at, updated_at,
                        revision, run_id, payload_version, payload_json
                 FROM saved_investigations WHERE id = ?1",
                &[Value::Integer(id)],
                map_investigation,
            )?
            .into_iter()
            .next())
    }

    /// Evidence references of a saved investigation.
    pub fn investigation_evidence(
        &self,
        investigation_id: i64,
    ) -> Result<Vec<InvestigationEvidence>> {
        Ok(self.connection.query_all(
            "SELECT id, investigation_id, evidence_type, path, start_line, end_line, symbol,
                    commit_sha, relationship, classification, label
             FROM investigation_evidence WHERE investigation_id = ?1 ORDER BY id",
            &[Value::Integer(investigation_id)],
            map_evidence,
        )?)
    }

    /// Number of evidence references of a saved investigation.
    pub fn investigation_evidence_count(&self, investigation_id: i64) -> Result<u32> {
        Ok(self.connection.query_scalar_i64(
            "SELECT COUNT(*) FROM investigation_evidence WHERE investigation_id = ?1",
            &[Value::Integer(investigation_id)],
        )? as u32)
    }

    /// Stored assistant conversations of a repository, newest first.
    pub fn conversations(
        &self,
        repository_id: i64,
        limit: usize,
    ) -> Result<Vec<ConversationRecord>> {
        Ok(self.connection.query_all(
            "SELECT c.id, c.repository_id, c.title, c.created_at, c.updated_at,
                    (SELECT COUNT(*) FROM ai_messages m WHERE m.conversation_id = c.id)
             FROM ai_conversations c WHERE c.repository_id = ?1
             ORDER BY c.updated_at DESC, c.id DESC LIMIT ?2",
            &[
                Value::Integer(repository_id),
                Value::Integer(limit.clamp(1, 200) as i64),
            ],
            map_conversation,
        )?)
    }

    /// One stored conversation, if it exists.
    pub fn conversation(&self, id: i64) -> Result<Option<ConversationRecord>> {
        Ok(self
            .connection
            .query_all(
                "SELECT c.id, c.repository_id, c.title, c.created_at, c.updated_at,
                        (SELECT COUNT(*) FROM ai_messages m WHERE m.conversation_id = c.id)
                 FROM ai_conversations c WHERE c.id = ?1",
                &[Value::Integer(id)],
                map_conversation,
            )?
            .into_iter()
            .next())
    }

    /// Messages of a conversation, oldest first.
    pub fn conversation_messages(&self, conversation_id: i64) -> Result<Vec<MessageRecord>> {
        Ok(self.connection.query_all(
            "SELECT id, conversation_id, role, content, context_json, created_at
             FROM ai_messages WHERE conversation_id = ?1 ORDER BY id",
            &[Value::Integer(conversation_id)],
            |row| {
                Ok(MessageRecord {
                    id: row.int(0)?,
                    conversation_id: row.int(1)?,
                    role: row.text(2)?,
                    content: row.text(3)?,
                    context_json: row.text(4)?,
                    created_at: row.text(5)?,
                })
            },
        )?)
    }

    /// Stored architecture evaluations, newest first.
    pub fn architecture_evaluations(
        &self,
        repository_id: i64,
        limit: usize,
    ) -> Result<Vec<ArchitectureEvaluation>> {
        Ok(self.connection.query_all(
            "SELECT id, repository_id, evaluated_at, compliance, violations, errors, warnings,
                    infos, violations_json
             FROM architecture_evaluations WHERE repository_id = ?1
             ORDER BY id DESC LIMIT ?2",
            &[
                Value::Integer(repository_id),
                Value::Integer(limit.clamp(1, 100) as i64),
            ],
            |row| {
                Ok(ArchitectureEvaluation {
                    id: row.int(0)?,
                    repository_id: row.int(1)?,
                    evaluated_at: row.text(2)?,
                    compliance: row.value(3)?.as_f64().unwrap_or(0.0),
                    violations: row.int(4)? as u32,
                    errors: row.int(5)? as u32,
                    warnings: row.int(6)? as u32,
                    infos: row.int(7)? as u32,
                    violations_json: row.text(8)?,
                })
            },
        )?)
    }

    /// The newest stored evaluation, if any.
    pub fn latest_architecture_evaluation(
        &self,
        repository_id: i64,
    ) -> Result<Option<ArchitectureEvaluation>> {
        Ok(self
            .architecture_evaluations(repository_id, 1)?
            .into_iter()
            .next())
    }

    /// Stored coverage imports, newest first.
    pub fn coverage_imports(
        &self,
        repository_id: i64,
        limit: usize,
    ) -> Result<Vec<CoverageImport>> {
        Ok(self.connection.query_all(
            "SELECT id, repository_id, format, fingerprint, revision, imported_at, source_path,
                    file_count, lines_total, lines_hit, diagnostics_json
             FROM coverage_imports WHERE repository_id = ?1
             ORDER BY imported_at DESC, id DESC LIMIT ?2",
            &[
                Value::Integer(repository_id),
                Value::Integer(limit.clamp(1, 500) as i64),
            ],
            map_coverage_import,
        )?)
    }

    /// One stored coverage import, if it exists.
    pub fn coverage_import(&self, id: i64) -> Result<Option<CoverageImport>> {
        Ok(self
            .connection
            .query_all(
                "SELECT id, repository_id, format, fingerprint, revision, imported_at, source_path,
                        file_count, lines_total, lines_hit, diagnostics_json
                 FROM coverage_imports WHERE id = ?1",
                &[Value::Integer(id)],
                map_coverage_import,
            )?
            .into_iter()
            .next())
    }

    /// File records of one coverage import.
    pub fn coverage_files(&self, import_id: i64) -> Result<Vec<CoverageFileRecord>> {
        Ok(self.connection.query_all(
            "SELECT id, import_id, path, report_path, remap_status, lines_total, lines_hit
             FROM coverage_file_records WHERE import_id = ?1 ORDER BY path",
            &[Value::Integer(import_id)],
            |row| {
                Ok(CoverageFileRecord {
                    id: row.int(0)?,
                    import_id: row.int(1)?,
                    path: row.text(2)?,
                    report_path: row.text(3)?,
                    remap_status: row.text(4)?,
                    lines_total: row.int(5)? as u32,
                    lines_hit: row.int(6)? as u32,
                })
            },
        )?)
    }

    /// Line records of one coverage import, bounded.
    pub fn coverage_lines(&self, import_id: i64, limit: usize) -> Result<Vec<CoverageLineRecord>> {
        Ok(self.connection.query_all(
            "SELECT id, import_id, file_path, line, hits FROM coverage_line_records
             WHERE import_id = ?1 ORDER BY file_path, line LIMIT ?2",
            &[
                Value::Integer(import_id),
                Value::Integer(limit.clamp(1, 2_000_000) as i64),
            ],
            |row| {
                Ok(CoverageLineRecord {
                    id: row.int(0)?,
                    import_id: row.int(1)?,
                    file_path: row.text(2)?,
                    line: row.int(3)? as u32,
                    hits: row.int(4)? as u32,
                })
            },
        )?)
    }

    /// Finding counts grouped by rule and severity.
    pub fn finding_summary(&self, repository_id: i64) -> Result<Vec<(String, String, u32)>> {
        Ok(self.connection.query_all(
            "SELECT rule_id, severity, COUNT(*) FROM quality_findings
             WHERE repository_id = ?1 GROUP BY rule_id, severity ORDER BY rule_id",
            &[Value::Integer(repository_id)],
            |row| Ok((row.text(0)?, row.text(1)?, row.int(2)? as u32)),
        )?)
    }

    /// Number of stored commits for a repository.
    pub fn commit_count(&self, repository_id: i64) -> Result<u32> {
        let count = self.connection.query_scalar_i64(
            "SELECT COUNT(*) FROM commits WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?;
        Ok(count as u32)
    }

    /// Every import relationship of a repository.
    pub fn all_imports(&self, repository_id: i64) -> Result<Vec<ImportRecord>> {
        Ok(self.connection.query_all(
            "SELECT i.id, f.path, i.line, i.specifier, i.kind, i.status, i.package,
                t.path AS target_path, i.detail, i.names_json
             FROM imports i
             JOIN files f ON f.id = i.file_id
             LEFT JOIN files t ON t.id = i.target_file_id
             WHERE i.repository_id = ?1 ORDER BY f.path, i.line",
            &[Value::Integer(repository_id)],
            map_import,
        )?)
    }

    /// Symbols matching an exact name.
    pub fn symbols_named(
        &self,
        repository_id: i64,
        name: &str,
        limit: usize,
    ) -> Result<Vec<SymbolRecord>> {
        Ok(self.connection.query_all(
            "SELECT s.id, s.file_id, f.path, s.name, s.qualified_name, s.kind, s.line_start,
                s.line_end, s.exported, s.signature
             FROM symbols s JOIN files f ON f.id = s.file_id
             WHERE s.repository_id = ?1 AND s.name = ?2
             ORDER BY f.path LIMIT ?3",
            &[
                Value::Integer(repository_id),
                Value::Text(name.to_string()),
                Value::Integer(limit as i64),
            ],
            map_symbol,
        )?)
    }
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn map_file(row: &Row) -> codecursor_sqlite::Result<FileRecord> {
    Ok(FileRecord {
        id: row.int(0)?,
        path: row.text(1)?,
        language: row.text(2)?,
        size_bytes: row.int(3)? as u64,
        line_count: row.int(4)? as u32,
        content_hash: row.text(5)?,
        parse_status: row.text(6)?,
        symbol_count: row.int(7)? as u32,
        imported_count: row.int(8)? as u32,
        dependent_count: row.int(9)? as u32,
        cycle_member: row.boolean(10)?,
    })
}

fn map_symbol(row: &Row) -> codecursor_sqlite::Result<SymbolRecord> {
    Ok(SymbolRecord {
        id: row.int(0)?,
        file_id: row.int(1)?,
        path: row.text(2)?,
        name: row.text(3)?,
        qualified_name: row.text(4)?,
        kind: row.text(5)?,
        line_start: row.int(6)? as u32,
        line_end: row.int(7)? as u32,
        exported: row.boolean(8)?,
        signature: row.opt_text(9)?,
    })
}

fn map_coverage_import(row: &Row) -> codecursor_sqlite::Result<CoverageImport> {
    Ok(CoverageImport {
        id: row.int(0)?,
        repository_id: row.int(1)?,
        format: row.text(2)?,
        fingerprint: row.text(3)?,
        revision: row.opt_text(4)?,
        imported_at: row.text(5)?,
        source_path: row.text(6)?,
        file_count: row.int(7)? as u32,
        lines_total: row.int(8)? as u32,
        lines_hit: row.int(9)? as u32,
        diagnostics_json: row.text(10)?,
    })
}

fn map_conversation(row: &Row) -> codecursor_sqlite::Result<ConversationRecord> {
    Ok(ConversationRecord {
        id: row.int(0)?,
        repository_id: row.int(1)?,
        title: row.text(2)?,
        created_at: row.text(3)?,
        updated_at: row.text(4)?,
        messages: row.int(5)? as u32,
    })
}

fn map_commit(row: &Row) -> codecursor_sqlite::Result<CommitRecord> {
    Ok(CommitRecord {
        id: row.int(0)?,
        sha: row.text(1)?,
        author: row.text(2)?,
        email: row.text(3)?,
        committed_at: row.text(4)?,
        summary: row.text(5)?,
        files_changed: row.int(6)? as u32,
        insertions: row.int(7)? as u32,
        deletions: row.int(8)? as u32,
    })
}

fn map_investigation(row: &Row) -> codecursor_sqlite::Result<SavedInvestigation> {
    Ok(SavedInvestigation {
        id: row.int(0)?,
        repository_id: row.int(1)?,
        kind: row.text(2)?,
        title: row.text(3)?,
        description: row.text(4)?,
        created_at: row.text(5)?,
        updated_at: row.text(6)?,
        revision: row.opt_text(7)?,
        run_id: row.get_opt(8)?,
        payload_version: row.int(9)?,
        payload_json: row.text(10)?,
    })
}

fn map_evidence(row: &Row) -> codecursor_sqlite::Result<InvestigationEvidence> {
    Ok(InvestigationEvidence {
        id: row.int(0)?,
        investigation_id: row.int(1)?,
        evidence_type: row.text(2)?,
        path: row.opt_text(3)?,
        start_line: row.get_opt::<i64>(4)?.map(|value| value as u32),
        end_line: row.get_opt::<i64>(5)?.map(|value| value as u32),
        symbol: row.opt_text(6)?,
        commit_sha: row.opt_text(7)?,
        relationship: row.opt_text(8)?,
        classification: row.text(9)?,
        label: row.text(10)?,
    })
}

fn map_import(row: &Row) -> codecursor_sqlite::Result<ImportRecord> {
    Ok(ImportRecord {
        id: row.int(0)?,
        path: row.text(1)?,
        line: row.int(2)? as u32,
        specifier: row.text(3)?,
        kind: row.text(4)?,
        status: row.text(5)?,
        package: row.opt_text(6)?,
        target: row.opt_text(7)?,
        detail: row.text(8)?,
        imported_names: serde_json::from_str(&row.text(9)?).unwrap_or_default(),
    })
}

impl Database {
    /// Sampled dependency history for one repository, oldest first.
    pub fn history(&self, repository_id: i64) -> Result<Vec<HistoryFrame>> {
        type RawFrame = (
            u32,
            String,
            String,
            String,
            u32,
            u32,
            u32,
            u32,
            u32,
            String,
            String,
            bool,
        );
        let rows: Vec<RawFrame> = self.connection.query_all(
            "SELECT ordinal, commit_sha, committed_at, summary, node_count, edge_count,
                cycle_count, cycle_members, health, nodes_json, edges_json, truncated
             FROM history_frames WHERE repository_id = ?1 ORDER BY ordinal",
            &[Value::Integer(repository_id)],
            |row| {
                Ok((
                    row.int(0)? as u32,
                    row.text(1)?,
                    row.text(2)?,
                    row.text(3)?,
                    row.int(4)? as u32,
                    row.int(5)? as u32,
                    row.int(6)? as u32,
                    row.int(7)? as u32,
                    row.int(8)? as u32,
                    row.text(9)?,
                    row.text(10)?,
                    row.int(11)? != 0,
                ))
            },
        )?;
        let mut frames = Vec::with_capacity(rows.len());
        for row in rows {
            frames.push(HistoryFrame {
                ordinal: row.0,
                commit_sha: row.1,
                committed_at: row.2,
                summary: row.3,
                node_count: row.4,
                edge_count: row.5,
                cycle_count: row.6,
                cycle_members: row.7,
                health: row.8,
                nodes: serde_json::from_str(&row.9)?,
                edges: serde_json::from_str(&row.10)?,
                truncated: row.11,
            });
        }
        Ok(frames)
    }

    /// Provenance of the stored history, if it was ever built.
    pub fn history_meta(&self, repository_id: i64) -> Result<Option<HistoryMeta>> {
        let row = self.connection.query_optional(
            "SELECT built_at, commits, skipped_json FROM history_meta WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
            |row| Ok((row.text(0)?, row.int(1)?, row.text(2)?)),
        )?;
        let Some((built_at, commits, skipped_json)) = row else {
            return Ok(None);
        };
        let skipped: Vec<HistorySkip> = serde_json::from_str(&skipped_json)?;
        Ok(Some(HistoryMeta {
            built_at,
            commits: commits as u32,
            skipped,
        }))
    }
}
