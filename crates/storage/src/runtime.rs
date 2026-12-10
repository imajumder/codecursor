//! The separate runtime telemetry store.
//!
//! One SQLite file (or an in-memory database for tests) with its own schema
//! version, independent from the repository index database. Every write is
//! scoped by repository or dataset; imports are transactional.

use std::path::Path;

use codecursor_runtime::{
    valid_span_id, valid_trace_id, RuntimeDataset, RuntimeMapping, RuntimeSpan, RuntimeTrace,
    TraceFilter,
};
use codecursor_sqlite::{Connection, Value};

use crate::runtime_schema::{RUNTIME_MIGRATIONS, RUNTIME_SCHEMA_VERSION};
use crate::{Result, StorageError};

/// A runtime telemetry database.
pub struct RuntimeStore {
    connection: Connection,
}

/// Aggregate counters across one repository's datasets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeTotals {
    pub datasets: u32,
    pub traces: u32,
    pub spans: u32,
    pub error_spans: u32,
    /// Spans with a stored non-unmapped mapping.
    pub mapped_spans: u32,
    pub services: Vec<String>,
    pub storage_bytes: u64,
}

fn integer(value: u64, field: &str) -> Result<i64> {
    i64::try_from(value)
        .map_err(|_| StorageError::Invalid(format!("{field} does not fit in a 64-bit integer")))
}

fn optional_text(value: &Option<String>) -> Value {
    match value {
        Some(text) => Value::Text(text.clone()),
        None => Value::Null,
    }
}

fn timestamp(value: Option<u64>, field: &str) -> Result<Value> {
    match value {
        Some(value) => Ok(Value::Integer(integer(value, field)?)),
        None => Ok(Value::Null),
    }
}

impl RuntimeStore {
    /// Opens (and migrates) the runtime database at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let store = Self {
            connection: Connection::open(path.as_ref())?,
        };
        store.migrate()?;
        Ok(store)
    }

    /// In-memory runtime database, used by the tests.
    pub fn open_in_memory() -> Result<Self> {
        let store = Self {
            connection: Connection::open_in_memory()?,
        };
        store.migrate()?;
        Ok(store)
    }

    /// Applies the ordered runtime migrations and returns the new version.
    pub fn migrate(&self) -> Result<i64> {
        let mut version = self
            .connection
            .query_scalar_i64("PRAGMA user_version", &[])?;
        for (target, sql) in RUNTIME_MIGRATIONS {
            if version >= *target {
                continue;
            }
            let transaction = self.connection.transaction()?;
            transaction.connection().execute_batch(sql)?;
            transaction
                .connection()
                .execute(&format!("PRAGMA user_version = {target}"), &[])?;
            transaction.commit()?;
            version = *target;
        }
        Ok(version)
    }

    /// The runtime schema version currently stored.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .connection
            .query_scalar_i64("PRAGMA user_version", &[])?)
    }

    /// The expected runtime schema version of this build.
    pub fn expected_schema_version(&self) -> i64 {
        RUNTIME_SCHEMA_VERSION
    }

    /// Pages used by the database, in bytes.
    pub fn storage_bytes(&self) -> Result<u64> {
        let pages = self.connection.query_scalar_i64("PRAGMA page_count", &[])?;
        let size = self.connection.query_scalar_i64("PRAGMA page_size", &[])?;
        Ok((pages.max(0) as u64) * (size.max(0) as u64))
    }

    /// Inserts a dataset with its traces, spans and mappings atomically.
    /// The ids of the input rows are ignored; the new dataset id is returned.
    /// Counts are computed from the rows, never trusted from the caller.
    pub fn insert_dataset(
        &self,
        dataset: &RuntimeDataset,
        traces: &[RuntimeTrace],
        spans: &[RuntimeSpan],
        mappings: &[RuntimeMapping],
    ) -> Result<i64> {
        for trace in traces {
            if !valid_trace_id(&trace.trace_id) {
                return Err(StorageError::Invalid(format!(
                    "invalid trace id: {}",
                    trace.trace_id
                )));
            }
            if trace.start > trace.end {
                return Err(StorageError::Invalid(format!(
                    "trace {} ends before it starts",
                    trace.trace_id
                )));
            }
        }
        for span in spans {
            if !valid_trace_id(&span.trace_id) || !valid_span_id(&span.span_id) {
                return Err(StorageError::Invalid(format!(
                    "invalid span identity: {}/{}",
                    span.trace_id, span.span_id
                )));
            }
            if span.start > span.end {
                return Err(StorageError::Invalid(format!(
                    "span {} ends before it starts",
                    span.span_id
                )));
            }
        }
        let services: std::collections::BTreeSet<&str> = spans
            .iter()
            .filter_map(|span| span.service.as_deref())
            .collect();
        let imported_at = if dataset.imported_at.is_empty() {
            crate::now()
        } else {
            dataset.imported_at.clone()
        };

        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "INSERT INTO runtime_datasets (repository_id, name, import_source, format,
                 fingerprint, source_revision, indexed_revision, observed_start, observed_end,
                 imported_at, service_count, trace_count, span_count, status, diagnostics_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            &[
                Value::Integer(dataset.repository_id),
                Value::Text(dataset.name.clone()),
                Value::Text(dataset.import_source.clone()),
                Value::Text(dataset.format.clone()),
                Value::Text(dataset.fingerprint.clone()),
                optional_text(&dataset.source_revision),
                optional_text(&dataset.indexed_revision),
                timestamp(dataset.observed_start, "observed_start")?,
                timestamp(dataset.observed_end, "observed_end")?,
                Value::Text(imported_at),
                Value::Integer(services.len() as i64),
                Value::Integer(traces.len() as i64),
                Value::Integer(spans.len() as i64),
                Value::Text(dataset.status.clone()),
                Value::Text(dataset.diagnostics_json.clone()),
            ],
        )?;
        let id = connection.last_insert_rowid();

        for trace in traces {
            connection.execute(
                "INSERT INTO runtime_traces (dataset_id, trace_id, root_span_id, start, end,
                     duration, root_service, status, span_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                &[
                    Value::Integer(id),
                    Value::Text(trace.trace_id.clone()),
                    optional_text(&trace.root_span_id),
                    Value::Integer(integer(trace.start, "trace start")?),
                    Value::Integer(integer(trace.end, "trace end")?),
                    Value::Integer(integer(trace.duration, "trace duration")?),
                    optional_text(&trace.root_service),
                    Value::Text(trace.status.clone()),
                    Value::Integer(i64::from(trace.span_count)),
                ],
            )?;
        }

        for span in spans {
            connection.execute(
                "INSERT INTO runtime_spans (dataset_id, trace_id, span_id, parent_span_id, name,
                     kind, start, end, duration, service, operation, status_code,
                     status_description, resource_attributes_json, scope_json, attributes_json,
                     events_json, links_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                &[
                    Value::Integer(id),
                    Value::Text(span.trace_id.clone()),
                    Value::Text(span.span_id.clone()),
                    optional_text(&span.parent_span_id),
                    Value::Text(span.name.clone()),
                    Value::Text(span.kind.clone()),
                    Value::Integer(integer(span.start, "span start")?),
                    Value::Integer(integer(span.end, "span end")?),
                    Value::Integer(integer(span.duration, "span duration")?),
                    optional_text(&span.service),
                    optional_text(&span.operation),
                    Value::Text(span.status_code.clone()),
                    optional_text(&span.status_description),
                    Value::Text(span.resource_attributes_json.clone()),
                    Value::Text(span.scope_json.clone()),
                    Value::Text(span.attributes_json.clone()),
                    Value::Text(span.events_json.clone()),
                    Value::Text(span.links_json.clone()),
                ],
            )?;
        }

        for mapping in mappings {
            connection.execute(
                "INSERT INTO runtime_mappings (dataset_id, repository_id, span_id, target_type,
                     target_id, method, confidence, diagnostics, source_path, source_line,
                     source_function, mapped_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                &[
                    Value::Integer(id),
                    Value::Integer(dataset.repository_id),
                    Value::Text(mapping.span_id.clone()),
                    Value::Text(mapping.target_type.clone()),
                    Value::Text(mapping.target_id.clone()),
                    Value::Text(mapping.method.clone()),
                    Value::Text(mapping.confidence.clone()),
                    Value::Text(mapping.diagnostics.clone()),
                    optional_text(&mapping.source_path),
                    mapping
                        .source_line
                        .map(|line| Value::Integer(i64::from(line)))
                        .unwrap_or(Value::Null),
                    optional_text(&mapping.source_function),
                    Value::Text(if mapping.mapped_at.is_empty() {
                        crate::now()
                    } else {
                        mapping.mapped_at.clone()
                    }),
                ],
            )?;
        }

        transaction.commit()?;
        Ok(id)
    }

    /// One value of the runtime metadata table.
    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .connection
            .query_all(
                "SELECT value FROM runtime_meta WHERE key = ?1",
                &[Value::Text(key.to_string())],
                |row| row.text(0),
            )?
            .into_iter()
            .next())
    }

    /// Writes one metadata value.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO runtime_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[Value::Text(key.to_string()), Value::Text(value.to_string())],
        )?;
        Ok(())
    }

    /// Records one finished receiver session.
    pub fn record_receiver_session(
        &self,
        repository_id: i64,
        address: &str,
        accepted: u32,
        rejected: u32,
        spans: u32,
    ) -> Result<i64> {
        self.connection.execute(
            "INSERT INTO runtime_receiver_sessions (repository_id, started_at, stopped_at,
                 address, accepted, rejected, spans)
             VALUES (?1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?2, ?3, ?4, ?5)",
            &[
                Value::Integer(repository_id),
                Value::Text(address.to_string()),
                Value::Integer(i64::from(accepted)),
                Value::Integer(i64::from(rejected)),
                Value::Integer(i64::from(spans)),
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Aggregate counters for the repository overview.
    pub fn totals(&self, repository_id: i64) -> Result<RuntimeTotals> {
        let (datasets, traces, spans) = self
            .connection
            .query_all(
                "SELECT COUNT(*), COALESCE(SUM(trace_count), 0), COALESCE(SUM(span_count), 0)
                 FROM runtime_datasets WHERE repository_id = ?1",
                &[Value::Integer(repository_id)],
                |row| Ok((row.int(0)? as u32, row.int(1)? as u32, row.int(2)? as u32)),
            )?
            .into_iter()
            .next()
            .unwrap_or_default();
        let error_spans = self.connection.query_scalar_i64(
            "SELECT COUNT(*) FROM runtime_spans s
             JOIN runtime_datasets d ON d.id = s.dataset_id
             WHERE d.repository_id = ?1 AND s.status_code = 'error'",
            &[Value::Integer(repository_id)],
        )? as u32;
        let mapped_spans = self.connection.query_scalar_i64(
            "SELECT COUNT(*) FROM runtime_mappings m
             JOIN runtime_datasets d ON d.id = m.dataset_id
             WHERE d.repository_id = ?1 AND m.confidence <> 'UNMAPPED'",
            &[Value::Integer(repository_id)],
        )? as u32;
        let services = self.connection.query_all(
            "SELECT DISTINCT s.service FROM runtime_spans s
             JOIN runtime_datasets d ON d.id = s.dataset_id
             WHERE d.repository_id = ?1 AND s.service IS NOT NULL ORDER BY s.service",
            &[Value::Integer(repository_id)],
            |row| row.text(0),
        )?;
        Ok(RuntimeTotals {
            datasets,
            traces,
            spans,
            error_spans,
            mapped_spans,
            services,
            storage_bytes: self.storage_bytes()?,
        })
    }

    /// Moves a dataset and its mappings to another repository. Returns false
    /// when the dataset does not exist.
    pub fn reassign_dataset(&self, id: i64, repository_id: i64) -> Result<bool> {
        if self.dataset(id)?.is_none() {
            return Ok(false);
        }
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "UPDATE runtime_datasets SET repository_id = ?2 WHERE id = ?1",
            &[Value::Integer(id), Value::Integer(repository_id)],
        )?;
        connection.execute(
            "UPDATE runtime_mappings SET repository_id = ?2 WHERE dataset_id = ?1",
            &[Value::Integer(id), Value::Integer(repository_id)],
        )?;
        transaction.commit()?;
        Ok(true)
    }

    /// Renames a dataset. Returns false when it does not exist.
    pub fn rename_dataset(&self, id: i64, name: &str) -> Result<bool> {
        let name = name.trim();
        if name.is_empty() {
            return Err(StorageError::Invalid("a dataset needs a name".to_string()));
        }
        if self.dataset(id)?.is_none() {
            return Ok(false);
        }
        self.connection.execute(
            "UPDATE runtime_datasets SET name = ?2 WHERE id = ?1",
            &[Value::Integer(id), Value::Text(name.to_string())],
        )?;
        Ok(true)
    }

    /// Datasets of one repository, newest first.
    pub fn datasets(&self, repository_id: i64, limit: usize) -> Result<Vec<RuntimeDataset>> {
        Ok(self.connection.query_all(
            "SELECT id, repository_id, name, import_source, format, fingerprint, source_revision,
                    indexed_revision, observed_start, observed_end, imported_at, service_count,
                    trace_count, span_count, status, diagnostics_json
             FROM runtime_datasets WHERE repository_id = ?1
             ORDER BY imported_at DESC, id DESC LIMIT ?2",
            &[
                Value::Integer(repository_id),
                Value::Integer(limit.clamp(1, 500) as i64),
            ],
            map_dataset,
        )?)
    }

    /// One dataset by id.
    pub fn dataset(&self, id: i64) -> Result<Option<RuntimeDataset>> {
        Ok(self
            .connection
            .query_all(
                "SELECT id, repository_id, name, import_source, format, fingerprint, source_revision,
                        indexed_revision, observed_start, observed_end, imported_at, service_count,
                        trace_count, span_count, status, diagnostics_json
                 FROM runtime_datasets WHERE id = ?1",
                &[Value::Integer(id)],
                map_dataset,
            )?
            .into_iter()
            .next())
    }

    /// One dataset by repository and content fingerprint.
    pub fn dataset_by_fingerprint(
        &self,
        repository_id: i64,
        fingerprint: &str,
    ) -> Result<Option<RuntimeDataset>> {
        Ok(self
            .connection
            .query_all(
                "SELECT id, repository_id, name, import_source, format, fingerprint, source_revision,
                        indexed_revision, observed_start, observed_end, imported_at, service_count,
                        trace_count, span_count, status, diagnostics_json
                 FROM runtime_datasets WHERE repository_id = ?1 AND fingerprint = ?2",
                &[Value::Integer(repository_id), Value::Text(fingerprint.to_string())],
                map_dataset,
            )?
            .into_iter()
            .next())
    }

    /// Deletes a dataset; traces, spans, mappings and diagnostics cascade.
    pub fn delete_dataset(&self, id: i64) -> Result<bool> {
        if self.dataset(id)?.is_none() {
            return Ok(false);
        }
        self.connection.execute(
            "DELETE FROM runtime_datasets WHERE id = ?1",
            &[Value::Integer(id)],
        )?;
        Ok(true)
    }

    /// Traces of a dataset, newest first.
    pub fn traces(
        &self,
        dataset_id: i64,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<RuntimeTrace>> {
        Ok(self.connection.query_all(
            "SELECT dataset_id, trace_id, root_span_id, start, end, duration, root_service,
                    status, span_count
             FROM runtime_traces WHERE dataset_id = ?1
             ORDER BY start DESC, trace_id LIMIT ?2 OFFSET ?3",
            &[
                Value::Integer(dataset_id),
                Value::Integer(limit.clamp(1, 500) as i64),
                Value::Integer(offset as i64),
            ],
            map_trace,
        )?)
    }

    /// Traces of a dataset matching a filter, newest first.
    pub fn query_traces(
        &self,
        dataset_id: i64,
        filter: &TraceFilter,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<RuntimeTrace>> {
        let (where_sql, mut params) = trace_where(dataset_id, filter);
        let sql = format!(
            "SELECT dataset_id, trace_id, root_span_id, start, end, duration, root_service,
                    status, span_count
             FROM runtime_traces WHERE {where_sql}
             ORDER BY start DESC, trace_id LIMIT ? OFFSET ?"
        );
        params.push(Value::Integer(limit.clamp(1, 500) as i64));
        params.push(Value::Integer(offset as i64));
        Ok(self.connection.query_all(&sql, &params, map_trace)?)
    }

    /// Number of traces matching a filter.
    pub fn count_traces(&self, dataset_id: i64, filter: &TraceFilter) -> Result<u32> {
        let (where_sql, params) = trace_where(dataset_id, filter);
        Ok(self.connection.query_scalar_i64(
            &format!("SELECT COUNT(*) FROM runtime_traces WHERE {where_sql}"),
            &params,
        )? as u32)
    }

    /// Distinct service names observed in a dataset.
    pub fn trace_services(&self, dataset_id: i64) -> Result<Vec<String>> {
        Ok(self.connection.query_all(
            "SELECT DISTINCT service FROM runtime_spans
             WHERE dataset_id = ?1 AND service IS NOT NULL ORDER BY service",
            &[Value::Integer(dataset_id)],
            |row| row.text(0),
        )?)
    }

    /// One trace of a dataset.
    pub fn trace(&self, dataset_id: i64, trace_id: &str) -> Result<Option<RuntimeTrace>> {
        Ok(self
            .connection
            .query_all(
                "SELECT dataset_id, trace_id, root_span_id, start, end, duration, root_service,
                        status, span_count
                 FROM runtime_traces WHERE dataset_id = ?1 AND trace_id = ?2",
                &[
                    Value::Integer(dataset_id),
                    Value::Text(trace_id.to_string()),
                ],
                map_trace,
            )?
            .into_iter()
            .next())
    }

    /// Spans of one trace, ordered by start time.
    pub fn spans_of_trace(&self, dataset_id: i64, trace_id: &str) -> Result<Vec<RuntimeSpan>> {
        Ok(self.connection.query_all(
            "SELECT dataset_id, trace_id, span_id, parent_span_id, name, kind, start, end,
                    duration, service, operation, status_code, status_description,
                    resource_attributes_json, scope_json, attributes_json, events_json, links_json
             FROM runtime_spans WHERE dataset_id = ?1 AND trace_id = ?2 ORDER BY start, span_id",
            &[
                Value::Integer(dataset_id),
                Value::Text(trace_id.to_string()),
            ],
            map_span,
        )?)
    }

    /// Spans of a dataset, bounded, ordered by start time.
    pub fn spans(&self, dataset_id: i64, limit: usize) -> Result<Vec<RuntimeSpan>> {
        Ok(self.connection.query_all(
            "SELECT dataset_id, trace_id, span_id, parent_span_id, name, kind, start, end,
                    duration, service, operation, status_code, status_description,
                    resource_attributes_json, scope_json, attributes_json, events_json, links_json
             FROM runtime_spans WHERE dataset_id = ?1 ORDER BY start, span_id LIMIT ?2",
            &[
                Value::Integer(dataset_id),
                Value::Integer(limit.clamp(1, 1_000_000) as i64),
            ],
            map_span,
        )?)
    }

    /// Replaces every mapping of a dataset in one transaction.
    pub fn replace_mappings(
        &self,
        dataset_id: i64,
        repository_id: i64,
        mappings: &[RuntimeMapping],
    ) -> Result<usize> {
        let transaction = self.connection.transaction()?;
        let connection = transaction.connection();
        connection.execute(
            "DELETE FROM runtime_mappings WHERE dataset_id = ?1",
            &[Value::Integer(dataset_id)],
        )?;
        for mapping in mappings {
            connection.execute(
                "INSERT INTO runtime_mappings (dataset_id, repository_id, span_id, target_type,
                     target_id, method, confidence, diagnostics, source_path, source_line,
                     source_function, mapped_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                &[
                    Value::Integer(dataset_id),
                    Value::Integer(repository_id),
                    Value::Text(mapping.span_id.clone()),
                    Value::Text(mapping.target_type.clone()),
                    Value::Text(mapping.target_id.clone()),
                    Value::Text(mapping.method.clone()),
                    Value::Text(mapping.confidence.clone()),
                    Value::Text(mapping.diagnostics.clone()),
                    optional_text(&mapping.source_path),
                    mapping
                        .source_line
                        .map(|line| Value::Integer(i64::from(line)))
                        .unwrap_or(Value::Null),
                    optional_text(&mapping.source_function),
                    Value::Text(if mapping.mapped_at.is_empty() {
                        crate::now()
                    } else {
                        mapping.mapped_at.clone()
                    }),
                ],
            )?;
        }
        transaction.commit()?;
        Ok(mappings.len())
    }

    /// Number of spans stored for a dataset.
    pub fn span_count(&self, dataset_id: i64) -> Result<u32> {
        Ok(self.connection.query_scalar_i64(
            "SELECT COUNT(*) FROM runtime_spans WHERE dataset_id = ?1",
            &[Value::Integer(dataset_id)],
        )? as u32)
    }

    /// Mappings of a dataset, newest first.
    pub fn mappings(&self, dataset_id: i64, limit: usize) -> Result<Vec<RuntimeMapping>> {
        Ok(self.connection.query_all(
            "SELECT id, dataset_id, repository_id, span_id, target_type, target_id, method,
                    confidence, diagnostics, source_path, source_line, source_function, mapped_at
             FROM runtime_mappings WHERE dataset_id = ?1
             ORDER BY id DESC LIMIT ?2",
            &[
                Value::Integer(dataset_id),
                Value::Integer(limit.clamp(1, 5000) as i64),
            ],
            map_mapping,
        )?)
    }
}

/// WHERE clause and parameters shared by the trace list and its count.
fn trace_where(dataset_id: i64, filter: &TraceFilter) -> (String, Vec<Value>) {
    let mut sql = String::from("dataset_id = ?1");
    let mut params = vec![Value::Integer(dataset_id)];
    if let Some(trace_id) = &filter.trace_id {
        sql.push_str(" AND trace_id LIKE ?");
        params.push(Value::Text(format!("%{}%", trace_id.trim())));
    }
    if let Some(service) = &filter.service {
        sql.push_str(" AND root_service = ?");
        params.push(Value::Text(service.clone()));
    }
    if let Some(operation) = &filter.operation {
        sql.push_str(
            " AND EXISTS (SELECT 1 FROM runtime_spans s
                 WHERE s.dataset_id = runtime_traces.dataset_id
                   AND s.trace_id = runtime_traces.trace_id AND s.operation = ?)",
        );
        params.push(Value::Text(operation.clone()));
    }
    if filter.errors_only {
        sql.push_str(" AND status = 'error'");
    }
    if let Some(minimum) = filter.min_duration {
        sql.push_str(" AND duration >= ?");
        params.push(Value::Integer(minimum as i64));
    }
    if let Some(maximum) = filter.max_duration {
        sql.push_str(" AND duration <= ?");
        params.push(Value::Integer(maximum as i64));
    }
    if let Some(after) = filter.start_after {
        sql.push_str(" AND start >= ?");
        params.push(Value::Integer(after as i64));
    }
    if let Some(before) = filter.start_before {
        sql.push_str(" AND start <= ?");
        params.push(Value::Integer(before as i64));
    }
    (sql, params)
}

fn map_dataset(row: &codecursor_sqlite::Row) -> codecursor_sqlite::Result<RuntimeDataset> {
    Ok(RuntimeDataset {
        id: row.int(0)?,
        repository_id: row.int(1)?,
        name: row.text(2)?,
        import_source: row.text(3)?,
        format: row.text(4)?,
        fingerprint: row.text(5)?,
        source_revision: row.opt_text(6)?,
        indexed_revision: row.opt_text(7)?,
        observed_start: row.get_opt::<i64>(8)?.map(|value| value as u64),
        observed_end: row.get_opt::<i64>(9)?.map(|value| value as u64),
        imported_at: row.text(10)?,
        service_count: row.int(11)? as u32,
        trace_count: row.int(12)? as u32,
        span_count: row.int(13)? as u32,
        status: row.text(14)?,
        diagnostics_json: row.text(15)?,
    })
}

fn map_trace(row: &codecursor_sqlite::Row) -> codecursor_sqlite::Result<RuntimeTrace> {
    Ok(RuntimeTrace {
        dataset_id: row.int(0)?,
        trace_id: row.text(1)?,
        root_span_id: row.opt_text(2)?,
        start: row.int(3)? as u64,
        end: row.int(4)? as u64,
        duration: row.int(5)? as u64,
        root_service: row.opt_text(6)?,
        status: row.text(7)?,
        span_count: row.int(8)? as u32,
    })
}

fn map_span(row: &codecursor_sqlite::Row) -> codecursor_sqlite::Result<RuntimeSpan> {
    Ok(RuntimeSpan {
        dataset_id: row.int(0)?,
        trace_id: row.text(1)?,
        span_id: row.text(2)?,
        parent_span_id: row.opt_text(3)?,
        name: row.text(4)?,
        kind: row.text(5)?,
        start: row.int(6)? as u64,
        end: row.int(7)? as u64,
        duration: row.int(8)? as u64,
        service: row.opt_text(9)?,
        operation: row.opt_text(10)?,
        status_code: row.text(11)?,
        status_description: row.opt_text(12)?,
        resource_attributes_json: row.text(13)?,
        scope_json: row.text(14)?,
        attributes_json: row.text(15)?,
        events_json: row.text(16)?,
        links_json: row.text(17)?,
    })
}

fn map_mapping(row: &codecursor_sqlite::Row) -> codecursor_sqlite::Result<RuntimeMapping> {
    Ok(RuntimeMapping {
        id: row.int(0)?,
        dataset_id: row.int(1)?,
        repository_id: row.int(2)?,
        span_id: row.text(3)?,
        target_type: row.text(4)?,
        target_id: row.text(5)?,
        method: row.text(6)?,
        confidence: row.text(7)?,
        diagnostics: row.text(8)?,
        source_path: row.opt_text(9)?,
        source_line: row.get_opt::<i64>(10)?.map(|value| value as u32),
        source_function: row.opt_text(11)?,
        mapped_at: row.text(12)?,
    })
}
