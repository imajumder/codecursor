//! Runtime domain types.
//!
//! Timestamps are Unix nanoseconds as `u64` and durations are nanoseconds as
//! `u64`; 64-bit OTLP values are never routed through floating point.

use serde::{Deserialize, Serialize};

/// Bound on spans stored per dataset.
pub const MAX_SPANS_PER_DATASET: u32 = 500_000;
/// Bound on attributes per span or resource.
pub const MAX_ATTRIBUTES: usize = 128;
/// Bound on one attribute value in bytes.
pub const MAX_ATTRIBUTE_BYTES: usize = 8 * 1024;
/// Bound on attribute nesting depth.
pub const MAX_ATTRIBUTE_DEPTH: usize = 4;
/// Bound on events per span.
pub const MAX_EVENTS_PER_SPAN: usize = 64;
/// Bound on links per span.
pub const MAX_LINKS_PER_SPAN: usize = 64;
/// Bound on parent-chain depth.
pub const MAX_TRACE_DEPTH: usize = 128;
/// Bound on one OTLP request or import file.
pub const MAX_PAYLOAD_BYTES: u64 = 50 * 1024 * 1024;

/// A W3C trace id: 32 hex characters, not all zero.
pub fn valid_trace_id(value: &str) -> bool {
    value.len() == 32
        && value.chars().all(|character| character.is_ascii_hexdigit())
        && !value.chars().all(|character| character == '0')
}

/// A W3C span id: 16 hex characters, not all zero.
pub fn valid_span_id(value: &str) -> bool {
    value.len() == 16
        && value.chars().all(|character| character.is_ascii_hexdigit())
        && !value.chars().all(|character| character == '0')
}

/// How a span was connected to a repository entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Confidence {
    /// A source location maps to a unique indexed location.
    ExactSource,
    /// A unique symbol matched, but source-line evidence is incomplete.
    UniqueSymbol,
    /// A manually configured or verified service mapping.
    ServiceMapped,
    /// A documented heuristic was used.
    Inferred,
    /// Not enough evidence.
    Unmapped,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::ExactSource => "EXACT_SOURCE",
            Confidence::UniqueSymbol => "UNIQUE_SYMBOL",
            Confidence::ServiceMapped => "SERVICE_MAPPED",
            Confidence::Inferred => "INFERRED",
            Confidence::Unmapped => "UNMAPPED",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "EXACT_SOURCE" => Confidence::ExactSource,
            "UNIQUE_SYMBOL" => Confidence::UniqueSymbol,
            "SERVICE_MAPPED" => Confidence::ServiceMapped,
            "INFERRED" => Confidence::Inferred,
            "UNMAPPED" => Confidence::Unmapped,
            _ => return None,
        })
    }
}

/// Completeness of an imported dataset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatasetStatus {
    Complete,
    Partial,
    Failed,
}

impl DatasetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DatasetStatus::Complete => "complete",
            DatasetStatus::Partial => "partial",
            DatasetStatus::Failed => "failed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "complete" => DatasetStatus::Complete,
            "partial" => DatasetStatus::Partial,
            "failed" => DatasetStatus::Failed,
            _ => return None,
        })
    }
}

/// OpenTelemetry span kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanKind {
    Unspecified,
    Internal,
    Server,
    Client,
    Producer,
    Consumer,
}

impl SpanKind {
    pub fn from_otlp(value: i64) -> Self {
        match value {
            1 => SpanKind::Internal,
            2 => SpanKind::Server,
            3 => SpanKind::Client,
            4 => SpanKind::Producer,
            5 => SpanKind::Consumer,
            _ => SpanKind::Unspecified,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SpanKind::Unspecified => "unspecified",
            SpanKind::Internal => "internal",
            SpanKind::Server => "server",
            SpanKind::Client => "client",
            SpanKind::Producer => "producer",
            SpanKind::Consumer => "consumer",
        }
    }
}

/// OpenTelemetry span status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanStatus {
    Unset,
    Ok,
    Error,
}

impl SpanStatus {
    pub fn from_otlp(value: i64) -> Self {
        match value {
            1 => SpanStatus::Ok,
            2 => SpanStatus::Error,
            _ => SpanStatus::Unset,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SpanStatus::Unset => "unset",
            SpanStatus::Ok => "ok",
            SpanStatus::Error => "error",
        }
    }
}

/// One typed OpenTelemetry attribute value, bounded by the model limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeValue {
    Str(String),
    Bool(bool),
    Int(i64),
    Double(f64),
    Bytes(String),
    Array(Vec<AttributeValue>),
    KvList(Vec<(String, AttributeValue)>),
}

/// An imported or collected collection of runtime evidence.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RuntimeDataset {
    pub id: i64,
    pub repository_id: i64,
    pub name: String,
    /// `file` or `receiver`.
    pub import_source: String,
    /// `otlp-json` for v0.8.0.
    pub format: String,
    pub fingerprint: String,
    pub source_revision: Option<String>,
    pub indexed_revision: Option<String>,
    pub observed_start: Option<u64>,
    pub observed_end: Option<u64>,
    pub imported_at: String,
    pub service_count: u32,
    pub trace_count: u32,
    pub span_count: u32,
    pub status: String,
    pub diagnostics_json: String,
}

/// Filters for the runtime trace list. Every field is optional and applied in
/// SQL, never by loading a whole dataset into the interface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TraceFilter {
    /// Substring of the trace id.
    pub trace_id: Option<String>,
    pub service: Option<String>,
    pub operation: Option<String>,
    pub errors_only: bool,
    pub min_duration: Option<u64>,
    pub max_duration: Option<u64>,
    pub start_after: Option<u64>,
    pub start_before: Option<u64>,
}

/// One distributed execution trace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeTrace {
    pub dataset_id: i64,
    pub trace_id: String,
    pub root_span_id: Option<String>,
    pub start: u64,
    pub end: u64,
    pub duration: u64,
    pub root_service: Option<String>,
    pub status: String,
    pub span_count: u32,
}

/// One observed operation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RuntimeSpan {
    pub dataset_id: i64,
    pub trace_id: String,
    pub span_id: String,
    pub parent_span_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub start: u64,
    pub end: u64,
    pub duration: u64,
    pub service: Option<String>,
    pub operation: Option<String>,
    pub status_code: String,
    pub status_description: Option<String>,
    pub resource_attributes_json: String,
    pub scope_json: String,
    pub attributes_json: String,
    pub events_json: String,
    pub links_json: String,
}

/// A span-to-repository-entity connection with its provenance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeMapping {
    pub id: i64,
    pub dataset_id: i64,
    pub repository_id: i64,
    pub span_id: String,
    /// `file`, `symbol` or `service`.
    pub target_type: String,
    /// Indexed path or qualified symbol.
    pub target_id: String,
    /// `exact_path`, `prefix_mapping`, `unique_symbol`, `service_mapping` or `heuristic`.
    pub method: String,
    pub confidence: String,
    pub diagnostics: String,
    pub source_path: Option<String>,
    pub source_line: Option<u32>,
    pub source_function: Option<String>,
    pub mapped_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_trace_and_span_ids() {
        assert!(valid_trace_id("5b8efff798038103d269b633813fc60c"));
        assert!(!valid_trace_id("5b8efff798038103d269b633813fc60"));
        assert!(!valid_trace_id("00000000000000000000000000000000"));
        assert!(!valid_trace_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"));
        assert!(valid_span_id("00f067aa0ba902b7"));
        assert!(!valid_span_id("0000000000000000"));
        assert!(!valid_span_id("00f067aa0ba902b"));
    }

    #[test]
    fn maps_otlp_kinds_and_statuses() {
        assert_eq!(SpanKind::from_otlp(2), SpanKind::Server);
        assert_eq!(SpanKind::from_otlp(9), SpanKind::Unspecified);
        assert_eq!(SpanStatus::from_otlp(2), SpanStatus::Error);
        assert_eq!(SpanStatus::from_otlp(0), SpanStatus::Unset);
    }

    #[test]
    fn confidence_and_status_round_trip() {
        for confidence in [
            Confidence::ExactSource,
            Confidence::UniqueSymbol,
            Confidence::ServiceMapped,
            Confidence::Inferred,
            Confidence::Unmapped,
        ] {
            assert_eq!(Confidence::parse(confidence.as_str()), Some(confidence));
        }
        for status in [
            DatasetStatus::Complete,
            DatasetStatus::Partial,
            DatasetStatus::Failed,
        ] {
            assert_eq!(DatasetStatus::parse(status.as_str()), Some(status));
        }
    }
}
