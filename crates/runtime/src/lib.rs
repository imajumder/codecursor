//! Runtime Intelligence domain.
//!
//! This crate owns the runtime telemetry model and its pure logic: OTLP
//! normalization, validation, trace hierarchy, performance aggregation,
//! behavioural comparison and source correlation. It never opens a database
//! and never talks to the desktop; `codecursor-storage` persists its types and
//! `codecursor-app` exposes them through the shared service layer.
//!
//! Evidence classes stay separate: static repository analysis, observed
//! runtime telemetry and inferred correlation are never merged into one
//! indistinguishable value.

pub mod compare;
pub mod correlate;
pub mod graph;
pub mod model;
pub mod normalize;
pub mod otlp;
pub mod performance;
pub mod receiver;
pub mod regression;
pub mod retention;

pub use compare::{compare_traces, OperationDelta, TraceComparison};
pub use correlate::{
    correlate_span, extract_source, normalize_path, parse_config, CorrelationContext,
    CorrelationOutcome, IndexedFile, IndexedSymbol, PathMapping, RuntimeSection, ServiceMapping,
    SourceAttributes, SourceLocation,
};
pub use graph::{
    build_graph, RuntimeGraph, RuntimeGraphEdge, RuntimeGraphFilter, RuntimeGraphNode,
    RuntimeGraphSummary,
};
pub use model::*;
pub use normalize::{
    fingerprint, import_json, import_json_with_exclusions, normalize, normalize_with_exclusions,
    ImportDiagnostic, NormalizedImport,
};
pub use performance::{
    aggregate as aggregate_performance, exclusive_duration, percentile, OperationStats,
    PerformanceFilter, PerformanceView, ServiceStats, TimelinePoint,
};
pub use regression::{
    compare_behaviour, BehaviourComparison, BehaviourSummary, DatasetCompatibility,
    OperationRegression,
};
pub use retention::{
    select_retention, RetentionCandidate, RetentionDataset, RetentionPolicy, RetentionSelection,
};

/// Errors raised by runtime domain logic.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("invalid telemetry: {0}")]
    Invalid(String),

    #[error("telemetry exceeds the {limit} limit of {value}")]
    Limit { limit: &'static str, value: String },

    #[error("malformed JSON: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T, E = RuntimeError> = std::result::Result<T, E>;
