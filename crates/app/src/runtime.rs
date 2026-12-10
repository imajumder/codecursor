//! Runtime Intelligence services.
//!
//! Imports are bounded and transactional into the separate runtime database;
//! queries return typed, bounded read models. Static repository analysis and
//! observed runtime evidence stay in separate stores and separate result
//! shapes.

use std::collections::BTreeMap;
use std::path::Path;

use codecursor_runtime::{
    BehaviourComparison, CorrelationContext, ImportDiagnostic, IndexedFile, IndexedSymbol,
    NormalizedImport, PerformanceFilter, PerformanceView, RetentionCandidate, RetentionDataset,
    RetentionPolicy, RuntimeDataset, RuntimeGraph, RuntimeGraphFilter, RuntimeMapping, RuntimeSpan,
    RuntimeTrace, TraceComparison, TraceFilter, MAX_PAYLOAD_BYTES,
};
use serde::Serialize;

use crate::{AppError, AppService, Result};

/// What to do when the same content was already imported.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DuplicatePolicy {
    /// Keep the stored dataset and report it instead of importing again.
    #[default]
    Skip,
    /// Store the same content under an explicit new name.
    ImportNamed(String),
    /// Refuse the import with an error.
    Fail,
}

/// The outcome of one runtime import.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RuntimeImportView {
    pub dataset: RuntimeDataset,
    /// True when a duplicate was detected and nothing was written.
    pub skipped: bool,
    pub duplicate_of: Option<i64>,
    pub rejected: u32,
    pub diagnostics: Vec<ImportDiagnostic>,
}

/// A trace with its spans, ordered by start time, and their stored mappings.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RuntimeTraceView {
    pub trace: RuntimeTrace,
    pub spans: Vec<RuntimeSpan>,
    /// Source mappings of this trace's spans (bounded by the store query).
    pub mappings: Vec<RuntimeMapping>,
}

/// What the import dialog shows before committing.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RuntimeImportPreview {
    pub path: String,
    pub name: String,
    pub format: String,
    pub fingerprint: String,
    /// `(id, name)` of an identical stored dataset, if any.
    pub reuse: Option<(i64, String)>,
    pub traces: u32,
    pub spans: u32,
    pub services: Vec<String>,
    pub observed_start: Option<u64>,
    pub observed_end: Option<u64>,
    pub rejected: u32,
    pub status: String,
    pub source_revision: Option<String>,
    pub indexed_revision: Option<String>,
    pub diagnostics: Vec<ImportDiagnostic>,
}

/// Cross-dataset runtime summary for the Runtime Overview screen.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RuntimeOverviewView {
    pub datasets: u32,
    pub traces: u32,
    pub spans: u32,
    pub services: Vec<String>,
    pub error_spans: u32,
    pub mapped_spans: u32,
    pub unmapped_spans: u32,
    pub storage_bytes: u64,
    pub latest: Option<RuntimeDataset>,
}

/// A retention policy with the preview of what applying it would remove.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RetentionView {
    pub policy: RetentionPolicy,
    pub keep: Vec<i64>,
    pub remove: Vec<RetentionCandidate>,
    pub spans_removed: u64,
    pub estimated_reclaim_bytes: u64,
    pub storage_bytes: u64,
    pub datasets: u32,
    pub spans: u32,
}

/// What an applied retention removed.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RetentionApplied {
    pub removed: Vec<i64>,
    pub spans: u64,
}

/// One page of traces.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PagedRuntimeTraces {
    pub traces: Vec<RuntimeTrace>,
    pub total: u32,
    pub limit: usize,
    pub offset: usize,
}

impl AppService {
    /// Imports an OTLP JSON traces file for a repository.
    ///
    /// The file is size-capped, decoded and validated by the runtime crate,
    /// fingerprinted against duplicates, then persisted atomically.
    pub fn import_runtime_traces(
        &self,
        repository_id: i64,
        path: &Path,
        name: Option<&str>,
        duplicate: DuplicatePolicy,
    ) -> Result<RuntimeImportView> {
        let import = self.normalize_trace_file(repository_id, path)?;
        self.store_runtime_import(repository_id, import, name, "file", duplicate)
    }

    /// Imports an OTLP JSON payload already in memory (used by the local
    /// receiver); the same validation and duplicate handling as a file import.
    pub fn import_runtime_text(
        &self,
        repository_id: i64,
        text: &str,
        name: Option<&str>,
        import_source: &str,
        duplicate: DuplicatePolicy,
    ) -> Result<RuntimeImportView> {
        let import = self.normalize_runtime_text(repository_id, text, name)?;
        self.store_runtime_import(repository_id, import, name, import_source, duplicate)
    }

    /// Reads and validates a trace file without storing it: what the import
    /// dialog shows before the user commits.
    pub fn preview_runtime_import(
        &self,
        repository_id: i64,
        path: &Path,
    ) -> Result<RuntimeImportPreview> {
        let import = self.normalize_trace_file(repository_id, path)?;
        let reuse = self
            .runtime()
            .dataset_by_fingerprint(repository_id, &import.dataset.fingerprint)?
            .map(|entry| (entry.id, entry.name));
        let services: std::collections::BTreeSet<String> = import
            .spans
            .iter()
            .filter_map(|span| span.service.clone())
            .collect();
        Ok(RuntimeImportPreview {
            path: path.to_string_lossy().to_string(),
            name: import.dataset.name.clone(),
            format: import.dataset.format.clone(),
            fingerprint: import.dataset.fingerprint.clone(),
            reuse,
            traces: import.traces.len() as u32,
            spans: import.spans.len() as u32,
            services: services.into_iter().collect(),
            observed_start: import.dataset.observed_start,
            observed_end: import.dataset.observed_end,
            rejected: import.rejected,
            status: import.dataset.status.clone(),
            source_revision: import.dataset.source_revision.clone(),
            indexed_revision: import.dataset.indexed_revision.clone(),
            diagnostics: import.diagnostics,
        })
    }

    fn normalize_runtime_text(
        &self,
        repository_id: i64,
        text: &str,
        name: Option<&str>,
    ) -> Result<NormalizedImport> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        if text.len() as u64 > MAX_PAYLOAD_BYTES {
            return Err(AppError::Invalid(format!(
                "the trace payload exceeds the {MAX_PAYLOAD_BYTES} byte import limit"
            )));
        }
        let indexed_revision =
            codecursor_gitintel::resolve_revision(std::path::Path::new(&repository.root), "HEAD")
                .ok();
        let config = codecursor_runtime::parse_config(&self.runtime_config(repository_id)?.text)
            .map_err(|error| AppError::Invalid(error.to_string()))?;
        codecursor_runtime::import_json_with_exclusions(
            text,
            repository_id,
            name.unwrap_or("runtime import"),
            indexed_revision,
            &config.exclude_attributes,
        )
        .map_err(|error| AppError::Invalid(error.to_string()))
    }

    fn normalize_trace_file(&self, repository_id: i64, path: &Path) -> Result<NormalizedImport> {
        let metadata = std::fs::metadata(path)?;
        if metadata.len() > MAX_PAYLOAD_BYTES {
            return Err(AppError::Invalid(format!(
                "the trace file exceeds the {MAX_PAYLOAD_BYTES} byte import limit"
            )));
        }
        let text = std::fs::read_to_string(path)?;
        let fallback = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("runtime import");
        self.normalize_runtime_text(repository_id, &text, Some(fallback))
    }

    fn store_runtime_import(
        &self,
        repository_id: i64,
        import: NormalizedImport,
        name: Option<&str>,
        import_source: &str,
        duplicate: DuplicatePolicy,
    ) -> Result<RuntimeImportView> {
        let mut dataset = import.dataset;
        if let Some(name) = name {
            dataset.name = name.to_string();
        }
        dataset.import_source = import_source.to_string();
        if let Some(existing) = self
            .runtime()
            .dataset_by_fingerprint(repository_id, &dataset.fingerprint)?
        {
            match &duplicate {
                DuplicatePolicy::Skip => {
                    return Ok(RuntimeImportView {
                        duplicate_of: Some(existing.id),
                        dataset: existing,
                        skipped: true,
                        rejected: import.rejected,
                        diagnostics: import.diagnostics,
                    });
                }
                DuplicatePolicy::Fail => {
                    return Err(AppError::Invalid(format!(
                        "this trace payload was already imported as dataset #{}",
                        existing.id
                    )));
                }
                DuplicatePolicy::ImportNamed(name) => dataset.name = name.clone(),
            }
        }

        let id = self
            .runtime()
            .insert_dataset(&dataset, &import.traces, &import.spans, &[])?;
        let stored = self
            .runtime()
            .dataset(id)?
            .ok_or_else(|| AppError::Invalid("the imported dataset disappeared".to_string()))?;
        Ok(RuntimeImportView {
            dataset: stored,
            skipped: false,
            duplicate_of: None,
            rejected: import.rejected,
            diagnostics: import.diagnostics,
        })
    }

    /// Runtime datasets of a repository, newest first.
    pub fn runtime_datasets(&self, repository_id: i64) -> Result<Vec<RuntimeDataset>> {
        Ok(self.runtime().datasets(repository_id, 100)?)
    }

    /// One runtime dataset.
    pub fn runtime_dataset(&self, id: i64) -> Result<Option<RuntimeDataset>> {
        Ok(self.runtime().dataset(id)?)
    }

    /// Deletes a runtime dataset and everything derived from it.
    pub fn delete_runtime_dataset(&self, id: i64) -> Result<bool> {
        Ok(self.runtime().delete_dataset(id)?)
    }

    /// A page of traces of a dataset, newest first.
    pub fn runtime_traces(
        &self,
        dataset_id: i64,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<RuntimeTrace>> {
        Ok(self.runtime().traces(dataset_id, limit, offset)?)
    }

    /// One trace of a dataset with its spans.
    pub fn runtime_trace(
        &self,
        dataset_id: i64,
        trace_id: &str,
    ) -> Result<Option<RuntimeTraceView>> {
        let Some(trace) = self.runtime().trace(dataset_id, trace_id)? else {
            return Ok(None);
        };
        let spans = self.runtime().spans_of_trace(dataset_id, trace_id)?;
        let span_ids: std::collections::BTreeSet<&str> =
            spans.iter().map(|span| span.span_id.as_str()).collect();
        let mappings = self
            .runtime()
            .mappings(dataset_id, 5000)?
            .into_iter()
            .filter(|mapping| span_ids.contains(mapping.span_id.as_str()))
            .collect();
        Ok(Some(RuntimeTraceView {
            trace,
            spans,
            mappings,
        }))
    }

    /// One page of traces matching a filter, with the total for pagination.
    pub fn query_runtime_traces(
        &self,
        dataset_id: i64,
        filter: &TraceFilter,
        limit: usize,
        offset: usize,
    ) -> Result<PagedRuntimeTraces> {
        let limit = limit.clamp(1, 500);
        let traces = self
            .runtime()
            .query_traces(dataset_id, filter, limit, offset)?;
        let total = self.runtime().count_traces(dataset_id, filter)?;
        Ok(PagedRuntimeTraces {
            traces,
            total,
            limit,
            offset,
        })
    }

    /// Service names observed in a dataset, for the filter.
    pub fn runtime_trace_services(&self, dataset_id: i64) -> Result<Vec<String>> {
        Ok(self.runtime().trace_services(dataset_id)?)
    }

    /// Compares two traces of one dataset.
    pub fn compare_runtime_traces(
        &self,
        dataset_id: i64,
        left: &str,
        right: &str,
    ) -> Result<TraceComparison> {
        let left_view = self
            .runtime_trace(dataset_id, left)?
            .ok_or_else(|| AppError::Invalid(format!("no trace {left}")))?;
        let right_view = self
            .runtime_trace(dataset_id, right)?
            .ok_or_else(|| AppError::Invalid(format!("no trace {right}")))?;
        Ok(codecursor_runtime::compare_traces(
            &left_view.trace,
            &left_view.spans,
            &right_view.trace,
            &right_view.spans,
        ))
    }
}

/// The runtime correlation configuration of a repository.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RuntimeConfigView {
    pub path: String,
    pub exists: bool,
    pub text: String,
    pub valid: bool,
    pub error: Option<String>,
    pub mappings: usize,
    pub services: usize,
}

/// What one correlation run did.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RuntimeCorrelationView {
    pub dataset_id: i64,
    pub spans: usize,
    pub correlated: usize,
    /// Confidence class -> span count, sorted.
    pub by_confidence: Vec<(String, usize)>,
    pub diagnostics: Vec<String>,
    pub truncated: bool,
}

/// Spans correlated per run.
const MAX_CORRELATED_SPANS: usize = 5000;

impl AppService {
    fn runtime_config_file(&self, repository_id: i64) -> Result<std::path::PathBuf> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        Ok(std::path::PathBuf::from(&repository.root)
            .join(".codecursor")
            .join("runtime.toml"))
    }

    /// Reads and validates `.codecursor/runtime.toml`.
    pub fn runtime_config(&self, repository_id: i64) -> Result<RuntimeConfigView> {
        let path = self.runtime_config_file(repository_id)?;
        let exists = path.exists();
        let text = if exists {
            std::fs::read_to_string(&path)?
        } else {
            String::new()
        };
        let (valid, error, mappings, services) = match codecursor_runtime::parse_config(&text) {
            Ok(section) => (
                true,
                None,
                section.path_mappings.len(),
                section.services.len(),
            ),
            Err(failure) => (false, Some(failure.to_string()), 0, 0),
        };
        Ok(RuntimeConfigView {
            path: path.to_string_lossy().to_string(),
            exists,
            text,
            valid,
            error,
            mappings,
            services,
        })
    }

    /// Validates and writes `.codecursor/runtime.toml`.
    pub fn save_runtime_config(&self, repository_id: i64, text: &str) -> Result<RuntimeConfigView> {
        let path = self.runtime_config_file(repository_id)?;
        codecursor_runtime::parse_config(text)
            .map_err(|error| AppError::Invalid(error.to_string()))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
        self.runtime_config(repository_id)
    }

    /// Correlates every span of a dataset with the repository index, using the
    /// configured attribute aliases, path mappings and service mappings, and
    /// replaces the dataset's stored mappings.
    pub fn correlate_runtime_dataset(
        &self,
        repository_id: i64,
        dataset_id: i64,
    ) -> Result<RuntimeCorrelationView> {
        let dataset = self
            .runtime()
            .dataset(dataset_id)?
            .ok_or_else(|| AppError::Invalid(format!("no runtime dataset {dataset_id}")))?;
        if dataset.repository_id != repository_id {
            return Err(AppError::Invalid(
                "the dataset belongs to another repository".to_string(),
            ));
        }
        let config = codecursor_runtime::parse_config(&self.runtime_config(repository_id)?.text)
            .map_err(|error| AppError::Invalid(error.to_string()))?;
        let files = self.database().all_files(repository_id)?;
        let mut indexed = Vec::with_capacity(files.len());
        for file in &files {
            let symbols = self
                .database()
                .symbols_for_file(file.id)?
                .into_iter()
                .map(|symbol| IndexedSymbol {
                    name: symbol.name,
                    qualified_name: symbol.qualified_name,
                    line_start: symbol.line_start,
                    line_end: symbol.line_end,
                })
                .collect();
            indexed.push(IndexedFile {
                path: file.path.clone(),
                symbols,
            });
        }

        let spans = self.runtime().spans(dataset_id, MAX_CORRELATED_SPANS + 1)?;
        let truncated = spans.len() > MAX_CORRELATED_SPANS;
        let spans = &spans[..spans.len().min(MAX_CORRELATED_SPANS)];
        let context = CorrelationContext {
            repository_id,
            files: &indexed,
            config: &config,
            source_revision: dataset.source_revision.as_deref(),
            indexed_revision: dataset.indexed_revision.as_deref(),
        };
        let mut mappings = Vec::with_capacity(spans.len());
        let mut diagnostics = Vec::new();
        let mut by_confidence: BTreeMap<String, usize> = BTreeMap::new();
        for span in spans {
            let outcome = codecursor_runtime::correlate_span(span, &context);
            *by_confidence
                .entry(outcome.mapping.confidence.clone())
                .or_insert(0) += 1;
            for diagnostic in &outcome.diagnostics {
                if diagnostics.len() < 100 {
                    diagnostics.push(format!("{}: {}", span.span_id, diagnostic));
                }
            }
            mappings.push(outcome.mapping);
        }
        self.runtime()
            .replace_mappings(dataset_id, repository_id, &mappings)?;
        let correlated = by_confidence
            .iter()
            .filter(|(confidence, _)| confidence.as_str() != "UNMAPPED")
            .map(|(_, count)| *count)
            .sum();
        Ok(RuntimeCorrelationView {
            dataset_id,
            spans: spans.len(),
            correlated,
            by_confidence: by_confidence.into_iter().collect(),
            diagnostics,
            truncated,
        })
    }

    /// Stored source mappings of a dataset.
    pub fn runtime_mappings(&self, dataset_id: i64, limit: usize) -> Result<Vec<RuntimeMapping>> {
        Ok(self.runtime().mappings(dataset_id, limit)?)
    }

    /// Exports a dataset as JSON: metadata, performance aggregate, a bounded
    /// set of traces with their spans and the stored mappings. Attributes are
    /// excluded unless explicitly requested.
    pub fn export_runtime_dataset(
        &self,
        dataset_id: i64,
        include_attributes: bool,
        trace_limit: usize,
    ) -> Result<String> {
        let dataset = self
            .runtime()
            .dataset(dataset_id)?
            .ok_or_else(|| AppError::Invalid(format!("no runtime dataset {dataset_id}")))?;
        let spans = self.runtime().spans(dataset_id, 100_000)?;
        let performance = codecursor_runtime::aggregate_performance(
            dataset_id,
            &spans,
            dataset.trace_count,
            &PerformanceFilter::default(),
        );
        let traces = self
            .runtime()
            .traces(dataset_id, trace_limit.clamp(1, 200), 0)?;
        let mut exported = Vec::with_capacity(traces.len());
        for trace in &traces {
            let members = self.runtime().spans_of_trace(dataset_id, &trace.trace_id)?;
            let span_values: Vec<serde_json::Value> = members
                .iter()
                .map(|span| {
                    let mut value = serde_json::json!({
                        "span_id": span.span_id,
                        "parent_span_id": span.parent_span_id,
                        "name": span.name,
                        "kind": span.kind,
                        "start": span.start,
                        "end": span.end,
                        "duration": span.duration,
                        "service": span.service,
                        "operation": span.operation,
                        "status": span.status_code,
                    });
                    if include_attributes {
                        value["resource_attributes"] =
                            serde_json::from_str(&span.resource_attributes_json)
                                .unwrap_or(serde_json::Value::Null);
                        value["attributes"] = serde_json::from_str(&span.attributes_json)
                            .unwrap_or(serde_json::Value::Null);
                    }
                    value
                })
                .collect();
            exported.push(serde_json::json!({ "trace": trace, "spans": span_values }));
        }
        let mappings = self.runtime().mappings(dataset_id, 5000)?;
        let document = serde_json::json!({
            "export_version": 1,
            "dataset": dataset,
            "performance": performance,
            "traces": exported,
            "traces_exported": traces.len(),
            "traces_total": dataset.trace_count,
            "attributes_included": include_attributes,
            "mappings": mappings,
        });
        serde_json::to_string_pretty(&document)
            .map_err(|error| AppError::Invalid(error.to_string()))
    }

    /// Compares two datasets of one repository for behavioural changes.
    /// The result is evidence-based; it never claims that a code change
    /// caused an observed difference.
    pub fn compare_runtime_behaviour(
        &self,
        repository_id: i64,
        baseline_id: i64,
        candidate_id: i64,
        min_samples: u32,
    ) -> Result<BehaviourComparison> {
        if baseline_id == candidate_id {
            return Err(AppError::Invalid(
                "choose two different datasets".to_string(),
            ));
        }
        let baseline = self
            .runtime()
            .dataset(baseline_id)?
            .ok_or_else(|| AppError::Invalid(format!("no runtime dataset {baseline_id}")))?;
        let candidate = self
            .runtime()
            .dataset(candidate_id)?
            .ok_or_else(|| AppError::Invalid(format!("no runtime dataset {candidate_id}")))?;
        if baseline.repository_id != repository_id || candidate.repository_id != repository_id {
            return Err(AppError::Invalid(
                "both datasets must belong to this repository".to_string(),
            ));
        }
        let baseline_spans = self.runtime().spans(baseline_id, 100_000)?;
        let candidate_spans = self.runtime().spans(candidate_id, 100_000)?;
        Ok(codecursor_runtime::compare_behaviour(
            &baseline,
            baseline.trace_count,
            &baseline_spans,
            &candidate,
            candidate.trace_count,
            &candidate_spans,
            min_samples.max(1),
        ))
    }

    /// Aggregated performance of a dataset: percentiles, error rates and
    /// inclusive/exclusive durations, all computed in Rust.
    pub fn query_runtime_performance(
        &self,
        dataset_id: i64,
        filter: &PerformanceFilter,
    ) -> Result<PerformanceView> {
        let dataset = self
            .runtime()
            .dataset(dataset_id)?
            .ok_or_else(|| AppError::Invalid(format!("no runtime dataset {dataset_id}")))?;
        let spans = self.runtime().spans(dataset_id, 100_000)?;
        Ok(codecursor_runtime::aggregate_performance(
            dataset_id,
            &spans,
            dataset.trace_count,
            filter,
        ))
    }

    /// Builds the bounded execution graph of a dataset, comparing observed
    /// span relationships with the static repository graph.
    pub fn query_runtime_graph(
        &self,
        repository_id: i64,
        dataset_id: i64,
        filter: &RuntimeGraphFilter,
    ) -> Result<RuntimeGraph> {
        let dataset = self
            .runtime()
            .dataset(dataset_id)?
            .ok_or_else(|| AppError::Invalid(format!("no runtime dataset {dataset_id}")))?;
        if dataset.repository_id != repository_id {
            return Err(AppError::Invalid(
                "the dataset belongs to another repository".to_string(),
            ));
        }
        let spans = self.runtime().spans(dataset_id, 100_000)?;
        let mappings = self.runtime().mappings(dataset_id, 50_000)?;
        let static_edges: Vec<(String, String)> = self
            .database()
            .all_edges(repository_id)?
            .into_iter()
            .map(|edge| (edge.source, edge.target))
            .collect();
        Ok(codecursor_runtime::build_graph(
            dataset_id,
            &spans,
            &mappings,
            &static_edges,
            filter,
        ))
    }

    /// Cross-dataset summary for the Runtime Overview screen.
    pub fn runtime_overview(&self, repository_id: i64) -> Result<RuntimeOverviewView> {
        let totals = self.runtime().totals(repository_id)?;
        let latest = self
            .runtime()
            .datasets(repository_id, 1)?
            .into_iter()
            .next();
        Ok(RuntimeOverviewView {
            datasets: totals.datasets,
            traces: totals.traces,
            spans: totals.spans,
            services: totals.services,
            error_spans: totals.error_spans,
            mapped_spans: totals.mapped_spans,
            unmapped_spans: totals.spans.saturating_sub(totals.mapped_spans),
            storage_bytes: totals.storage_bytes,
            latest,
        })
    }

    /// Renames a runtime dataset.
    pub fn rename_runtime_dataset(&self, id: i64, name: &str) -> Result<bool> {
        Ok(self.runtime().rename_dataset(id, name)?)
    }

    /// Reassociates a dataset (and its mappings) with another repository.
    /// Only called after an explicit user confirmation.
    pub fn reassign_runtime_dataset(&self, id: i64, repository_id: i64) -> Result<bool> {
        if self.database().repository(repository_id)?.is_none() {
            return Err(AppError::RepositoryNotFound(repository_id.to_string()));
        }
        Ok(self.runtime().reassign_dataset(id, repository_id)?)
    }

    fn retention_key(repository_id: i64) -> String {
        format!("retention:{repository_id}")
    }

    fn retention_policy(&self, repository_id: i64) -> Result<RetentionPolicy> {
        match self.runtime().meta(&Self::retention_key(repository_id))? {
            Some(text) => serde_json::from_str(&text)
                .map_err(|error| AppError::Invalid(format!("stored retention policy: {error}"))),
            None => Ok(RetentionPolicy::default()),
        }
    }

    fn retention_selection(
        &self,
        repository_id: i64,
        policy: &RetentionPolicy,
    ) -> Result<RetentionView> {
        let datasets = self.runtime().datasets(repository_id, 500)?;
        let totals = self.runtime().totals(repository_id)?;
        let now = chrono::Utc::now();
        let entries: Vec<RetentionDataset> = datasets
            .iter()
            .map(|dataset| RetentionDataset {
                id: dataset.id,
                name: dataset.name.clone(),
                spans: dataset.span_count,
                age_days: chrono::DateTime::parse_from_rfc3339(&dataset.imported_at)
                    .map(|when| now.signed_duration_since(when).num_days().max(0) as u64)
                    .unwrap_or(0),
            })
            .collect();
        let selection =
            codecursor_runtime::select_retention(policy, &entries, totals.storage_bytes);
        Ok(RetentionView {
            policy: policy.clone(),
            keep: selection.keep,
            remove: selection.remove,
            spans_removed: selection.spans_removed,
            estimated_reclaim_bytes: selection.estimated_reclaim_bytes,
            storage_bytes: totals.storage_bytes,
            datasets: totals.datasets,
            spans: totals.spans,
        })
    }

    /// The stored retention policy and its preview.
    pub fn runtime_retention(&self, repository_id: i64) -> Result<RetentionView> {
        let policy = self.retention_policy(repository_id)?;
        self.retention_selection(repository_id, &policy)
    }

    /// Stores a policy and returns its preview.
    pub fn save_runtime_retention(
        &self,
        repository_id: i64,
        policy: &RetentionPolicy,
    ) -> Result<RetentionView> {
        let text =
            serde_json::to_string(policy).map_err(|error| AppError::Invalid(error.to_string()))?;
        self.runtime()
            .set_meta(&Self::retention_key(repository_id), &text)?;
        self.retention_selection(repository_id, policy)
    }

    /// Deletes exactly the datasets the preview lists. Nothing is removed
    /// without this explicit call.
    pub fn apply_runtime_retention(&self, repository_id: i64) -> Result<RetentionApplied> {
        let view = self.runtime_retention(repository_id)?;
        let mut removed = Vec::new();
        for candidate in &view.remove {
            if self.runtime().delete_dataset(candidate.id)? {
                removed.push(candidate.id);
            }
        }
        Ok(RetentionApplied {
            removed,
            spans: view.spans_removed,
        })
    }
}
