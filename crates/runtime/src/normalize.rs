//! Normalizes an OTLP traces request into the runtime domain.
//!
//! Every rejected span is counted and explained; a dataset with valid and
//! invalid spans is stored as `partial`, never as complete. Trace hierarchy is
//! assembled here, but a nested span is never presented as a verified
//! source-level function call.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::model::{
    valid_span_id, valid_trace_id, DatasetStatus, RuntimeDataset, RuntimeSpan, RuntimeTrace,
    SpanKind, SpanStatus, MAX_EVENTS_PER_SPAN, MAX_LINKS_PER_SPAN, MAX_SPANS_PER_DATASET,
    MAX_TRACE_DEPTH,
};
use crate::otlp::{
    attributes_json, attributes_with_policy, string_attribute, Event, ExportTraceServiceRequest,
    Link, OtlpSpan,
};
use crate::{Result, RuntimeError};

/// One import diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ImportDiagnostic {
    pub severity: String,
    pub message: String,
    pub context: Option<String>,
}

/// A decoded, validated dataset ready to persist.
#[derive(Debug, Clone, Default)]
pub struct NormalizedImport {
    pub dataset: RuntimeDataset,
    pub traces: Vec<RuntimeTrace>,
    pub spans: Vec<RuntimeSpan>,
    pub diagnostics: Vec<ImportDiagnostic>,
    pub rejected: u32,
}

fn diagnostic(
    severity: &str,
    message: impl Into<String>,
    context: Option<String>,
) -> ImportDiagnostic {
    ImportDiagnostic {
        severity: severity.to_string(),
        message: message.into(),
        context,
    }
}

fn events_json(events: &[Event], exclude: &[String]) -> Result<String> {
    if events.len() > MAX_EVENTS_PER_SPAN {
        return Err(RuntimeError::Limit {
            limit: "events per span",
            value: MAX_EVENTS_PER_SPAN.to_string(),
        });
    }
    let mut bounded = Vec::with_capacity(events.len());
    for event in events {
        bounded.push(serde_json::json!({
            "time_unix_nano": event.time_unix_nano.0.to_string(),
            "name": event.name,
            "attributes": attributes_with_policy(&event.attributes, exclude)?,
        }));
    }
    Ok(serde_json::to_string(&bounded).unwrap_or_else(|_| "[]".to_string()))
}

fn links_json(links: &[Link], exclude: &[String]) -> Result<String> {
    if links.len() > MAX_LINKS_PER_SPAN {
        return Err(RuntimeError::Limit {
            limit: "links per span",
            value: MAX_LINKS_PER_SPAN.to_string(),
        });
    }
    let mut bounded = Vec::with_capacity(links.len());
    for link in links {
        bounded.push(serde_json::json!({
            "trace_id": link.trace_id,
            "span_id": link.span_id,
            "attributes": attributes_with_policy(&link.attributes, exclude)?,
        }));
    }
    Ok(serde_json::to_string(&bounded).unwrap_or_else(|_| "[]".to_string()))
}

fn convert_span(
    span: &OtlpSpan,
    service: Option<String>,
    resource_json: &str,
    scope_json: &str,
    exclude: &[String],
) -> Result<RuntimeSpan> {
    if !valid_trace_id(&span.trace_id) {
        return Err(RuntimeError::Invalid(format!(
            "invalid trace id `{}`",
            span.trace_id
        )));
    }
    if !valid_span_id(&span.span_id) {
        return Err(RuntimeError::Invalid(format!(
            "invalid span id `{}`",
            span.span_id
        )));
    }
    if !span.parent_span_id.is_empty() && !valid_span_id(&span.parent_span_id) {
        return Err(RuntimeError::Invalid(format!(
            "invalid parent span id `{}`",
            span.parent_span_id
        )));
    }
    let start = span.start_time_unix_nano.0;
    let end = span.end_time_unix_nano.0;
    if start == 0 || end == 0 {
        return Err(RuntimeError::Invalid(
            "the span has no start or end timestamp".to_string(),
        ));
    }
    if start > end {
        return Err(RuntimeError::Invalid(format!(
            "span {} ends before it starts",
            span.span_id
        )));
    }
    let attribute_map = attributes_with_policy(&span.attributes, exclude)?;
    let status = span
        .status
        .as_ref()
        .map(|status| SpanStatus::from_otlp(status.code))
        .unwrap_or(SpanStatus::Unset);
    let description = span
        .status
        .as_ref()
        .and_then(|status| status.message.clone())
        .filter(|message| !message.is_empty());

    Ok(RuntimeSpan {
        trace_id: span.trace_id.to_ascii_lowercase(),
        span_id: span.span_id.to_ascii_lowercase(),
        parent_span_id: if span.parent_span_id.is_empty() {
            None
        } else {
            Some(span.parent_span_id.to_ascii_lowercase())
        },
        name: span.name.clone(),
        kind: SpanKind::from_otlp(span.kind).as_str().to_string(),
        start,
        end,
        duration: end - start,
        service,
        operation: Some(span.name.clone()),
        status_code: status.as_str().to_string(),
        status_description: description,
        resource_attributes_json: resource_json.to_string(),
        scope_json: scope_json.to_string(),
        attributes_json: attributes_json(&attribute_map),
        events_json: events_json(&span.events, exclude)?,
        links_json: links_json(&span.links, exclude)?,
        ..RuntimeSpan::default()
    })
}

/// Content fingerprint: SHA-256 over sorted canonical span lines, so JSON
/// formatting and span order do not change it.
pub fn fingerprint(spans: &[RuntimeSpan]) -> String {
    let mut lines: Vec<String> = spans
        .iter()
        .map(|span| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                span.trace_id,
                span.span_id,
                span.start,
                span.end,
                span.name,
                span.service.clone().unwrap_or_default()
            )
        })
        .collect();
    lines.sort();
    let mut hasher = Sha256::new();
    for line in lines {
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

/// Decodes and validates a request into persistable traces and spans.
pub fn normalize(
    request: &ExportTraceServiceRequest,
    repository_id: i64,
    name: &str,
    indexed_revision: Option<String>,
) -> Result<NormalizedImport> {
    normalize_with_exclusions(request, repository_id, name, indexed_revision, &[])
}

/// Same as [`normalize`], dropping the configured attribute keys.
pub fn normalize_with_exclusions(
    request: &ExportTraceServiceRequest,
    repository_id: i64,
    name: &str,
    indexed_revision: Option<String>,
    exclude: &[String],
) -> Result<NormalizedImport> {
    let mut spans: Vec<RuntimeSpan> = Vec::new();
    let mut diagnostics: Vec<ImportDiagnostic> = Vec::new();
    let mut rejected = 0u32;
    let mut source_revision: Option<String> = None;
    let mut capped = false;

    'resources: for resource_spans in &request.resource_spans {
        let resource_attributes = match resource_spans
            .resource
            .as_ref()
            .map(|resource| attributes_with_policy(&resource.attributes, exclude))
            .transpose()
        {
            Ok(values) => values.unwrap_or_default(),
            Err(error) => {
                rejected += 1;
                diagnostics.push(diagnostic(
                    "error",
                    format!("resource attributes rejected: {error}"),
                    None,
                ));
                BTreeMap::new()
            }
        };
        let service = string_attribute(&resource_attributes, "service.name").map(str::to_string);
        if source_revision.is_none() {
            for key in ["deployment.revision", "service.version"] {
                if let Some(value) = string_attribute(&resource_attributes, key) {
                    source_revision = Some(value.to_string());
                    break;
                }
            }
        }
        let resource_json = attributes_json(&resource_attributes);

        for scope_spans in &resource_spans.scope_spans {
            let scope_json = scope_spans
                .scope
                .as_ref()
                .map(|scope| {
                    serde_json::json!({ "name": scope.name, "version": scope.version }).to_string()
                })
                .unwrap_or_else(|| "{}".to_string());
            for span in &scope_spans.spans {
                if spans.len() >= MAX_SPANS_PER_DATASET as usize {
                    capped = true;
                    break 'resources;
                }
                match convert_span(span, service.clone(), &resource_json, &scope_json, exclude) {
                    Ok(converted) => spans.push(converted),
                    Err(error) => {
                        rejected += 1;
                        if diagnostics.len() < 200 {
                            diagnostics.push(diagnostic(
                                "error",
                                error.to_string(),
                                Some(format!("span {}", span.span_id)),
                            ));
                        }
                    }
                }
            }
        }
    }

    if capped {
        diagnostics.push(diagnostic(
            "warning",
            format!("only the first {MAX_SPANS_PER_DATASET} spans were imported"),
            None,
        ));
    }
    if spans.is_empty() {
        return Err(RuntimeError::Invalid(
            "the payload contains no valid spans".to_string(),
        ));
    }

    // Parent-chain depth is bounded; a cycle stops at the limit.
    let parents: BTreeMap<&str, Option<&str>> = spans
        .iter()
        .map(|span| (span.span_id.as_str(), span.parent_span_id.as_deref()))
        .collect();
    let mut deep: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for span in &spans {
        let mut depth = 0usize;
        let mut cursor = span.parent_span_id.as_deref();
        while let Some(parent) = cursor {
            depth += 1;
            if depth > MAX_TRACE_DEPTH {
                deep.insert(span.trace_id.as_str());
                break;
            }
            cursor = parents.get(parent).copied().flatten();
        }
    }
    for trace in deep {
        diagnostics.push(diagnostic(
            "warning",
            format!("trace {trace} exceeds {MAX_TRACE_DEPTH} parent levels"),
            None,
        ));
    }

    let mut by_trace: BTreeMap<&str, Vec<&RuntimeSpan>> = BTreeMap::new();
    for span in &spans {
        by_trace
            .entry(span.trace_id.as_str())
            .or_default()
            .push(span);
    }
    let mut traces = Vec::with_capacity(by_trace.len());
    for (trace_id, members) in by_trace {
        let start = members.iter().map(|span| span.start).min().unwrap_or(0);
        let end = members.iter().map(|span| span.end).max().unwrap_or(0);
        let root = members.iter().find(|span| span.parent_span_id.is_none());
        let status = if members.iter().any(|span| span.status_code == "error") {
            "error"
        } else if members.iter().all(|span| span.status_code == "ok") {
            "ok"
        } else {
            "unset"
        };
        traces.push(RuntimeTrace {
            trace_id: trace_id.to_string(),
            root_span_id: root.map(|span| span.span_id.clone()),
            start,
            end,
            duration: end.saturating_sub(start),
            root_service: root.and_then(|span| span.service.clone()),
            status: status.to_string(),
            span_count: members.len() as u32,
            ..RuntimeTrace::default()
        });
    }

    let status = if rejected == 0 {
        DatasetStatus::Complete
    } else {
        DatasetStatus::Partial
    };
    let dataset = RuntimeDataset {
        repository_id,
        name: name.to_string(),
        import_source: "file".to_string(),
        format: "otlp-json".to_string(),
        fingerprint: fingerprint(&spans),
        source_revision,
        indexed_revision,
        observed_start: spans.iter().map(|span| span.start).min(),
        observed_end: spans.iter().map(|span| span.end).max(),
        status: status.as_str().to_string(),
        diagnostics_json: serde_json::to_string(&diagnostics).unwrap_or_else(|_| "[]".to_string()),
        ..RuntimeDataset::default()
    };

    Ok(NormalizedImport {
        dataset,
        traces,
        spans,
        diagnostics,
        rejected,
    })
}

/// Convenience: parse and normalize in one step.
pub fn import_json(
    text: &str,
    repository_id: i64,
    name: &str,
    indexed_revision: Option<String>,
) -> Result<NormalizedImport> {
    import_json_with_exclusions(text, repository_id, name, indexed_revision, &[])
}

/// Same as [`import_json`], dropping the configured attribute keys.
pub fn import_json_with_exclusions(
    text: &str,
    repository_id: i64,
    name: &str,
    indexed_revision: Option<String>,
    exclude: &[String],
) -> Result<NormalizedImport> {
    let request = crate::otlp::parse_request(text)?;
    normalize_with_exclusions(&request, repository_id, name, indexed_revision, exclude)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACE: &str = "5b8efff798038103d269b633813fc60c";

    fn fixture() -> String {
        format!(
            r#"{{
  "resourceSpans": [
    {{
      "resource": {{ "attributes": [
        {{ "key": "service.name", "value": {{ "stringValue": "checkout" }} }},
        {{ "key": "deployment.revision", "value": {{ "stringValue": "abc123" }} }}
      ] }},
      "scopeSpans": [
        {{
          "scope": {{ "name": "checkout.http", "version": "1.0.0" }},
          "spans": [
            {{
              "traceId": "{TRACE}",
              "spanId": "00f067aa0ba902b7",
              "name": "GET /checkout",
              "kind": 2,
              "startTimeUnixNano": "1544712660000000000",
              "endTimeUnixNano": "1544712665000000000",
              "status": {{ "code": 1 }},
              "attributes": [
                {{ "key": "http.route", "value": {{ "stringValue": "/checkout" }} }},
                {{ "key": "authorization", "value": {{ "stringValue": "Bearer secret" }} }}
              ],
              "events": [ {{ "timeUnixNano": "1544712661000000000", "name": "exception" }} ],
              "links": [ {{ "traceId": "{TRACE}", "spanId": "00f067aa0ba902b7" }} ]
            }},
            {{
              "traceId": "{TRACE}",
              "spanId": "00f067aa0ba902b8",
              "parentSpanId": "00f067aa0ba902b7",
              "name": "SELECT users",
              "kind": 3,
              "startTimeUnixNano": "1544712661000000000",
              "endTimeUnixNano": "1544712662000000000",
              "status": {{ "code": 2, "message": "database timeout" }}
            }}
          ]
        }}
      ]
    }}
  ]
}}"#
        )
    }

    #[test]
    fn normalizes_a_parent_child_trace() {
        let request = crate::otlp::parse_request(&fixture()).expect("request");
        let import =
            normalize(&request, 1, "fixture", Some("abc123".to_string())).expect("normalized");
        assert_eq!(import.spans.len(), 2);
        assert_eq!(import.traces.len(), 1);
        assert_eq!(import.rejected, 0);
        let trace = &import.traces[0];
        assert_eq!(trace.trace_id, TRACE);
        assert_eq!(trace.root_span_id.as_deref(), Some("00f067aa0ba902b7"));
        assert_eq!(trace.root_service.as_deref(), Some("checkout"));
        assert_eq!(trace.duration, 5_000_000_000);
        assert_eq!(trace.status, "error");
        assert_eq!(trace.span_count, 2);
        assert_eq!(import.dataset.source_revision.as_deref(), Some("abc123"));
        assert_eq!(import.dataset.status, "complete");
        let child = import
            .spans
            .iter()
            .find(|span| span.span_id.ends_with("b8"))
            .expect("child");
        assert_eq!(child.parent_span_id.as_deref(), Some("00f067aa0ba902b7"));
        assert_eq!(child.duration, 1_000_000_000);
        assert_eq!(
            child.status_description.as_deref(),
            Some("database timeout")
        );
        let root = import
            .spans
            .iter()
            .find(|span| span.span_id.ends_with("b7"))
            .expect("root");
        assert!(root.attributes_json.contains("[redacted]"));
        assert!(root.events_json.contains("exception"));
        assert!(root.links_json.contains("00f067aa0ba902b7"));
        assert_eq!(
            import.dataset.observed_start,
            Some(1_544_712_660_000_000_000)
        );
    }

    #[test]
    fn exclusions_remove_attributes_before_storage() {
        let request = crate::otlp::parse_request(&fixture()).expect("request");
        let import =
            normalize_with_exclusions(&request, 1, "fixture", None, &["authorization".to_string()])
                .expect("normalized");
        let root = import
            .spans
            .iter()
            .find(|span| span.span_id.ends_with("b7"))
            .expect("root");
        assert!(!root.attributes_json.contains("authorization"));
        assert!(root.attributes_json.contains("http.route"));
    }

    #[test]
    fn rejects_invalid_spans_and_reports_a_partial_dataset() {
        let mut request = crate::otlp::parse_request(&fixture()).expect("request");
        request.resource_spans[0].scope_spans[0].spans[1].span_id = "not-a-span".to_string();
        let import = normalize(&request, 1, "fixture", None).expect("normalized");
        assert_eq!(import.spans.len(), 1);
        assert_eq!(import.rejected, 1);
        assert_eq!(import.dataset.status, "partial");
        assert!(import
            .diagnostics
            .iter()
            .any(|entry| entry.message.contains("invalid span id")));
    }

    #[test]
    fn rejects_reversed_timestamps() {
        let mut request = crate::otlp::parse_request(&fixture()).expect("request");
        request.resource_spans[0].scope_spans[0].spans[0]
            .start_time_unix_nano
            .0 = 10;
        request.resource_spans[0].scope_spans[0].spans[0]
            .end_time_unix_nano
            .0 = 5;
        let import = normalize(&request, 1, "fixture", None).expect("normalized");
        assert_eq!(import.rejected, 1);
        assert_eq!(import.dataset.status, "partial");
    }

    #[test]
    fn an_empty_payload_is_rejected() {
        let request = crate::otlp::parse_request("{\"resourceSpans\":[]}").expect("request");
        assert!(matches!(
            normalize(&request, 1, "empty", None),
            Err(RuntimeError::Invalid(_))
        ));
    }

    #[test]
    fn fingerprint_is_stable_across_order_and_formatting() {
        let request = crate::otlp::parse_request(&fixture()).expect("request");
        let first = normalize(&request, 1, "fixture", None).expect("first");
        let mut reordered = request.clone();
        reordered.resource_spans[0].scope_spans[0].spans.reverse();
        let second = normalize(&reordered, 1, "fixture", None).expect("second");
        assert_eq!(first.dataset.fingerprint, second.dataset.fingerprint);
        // Re-encoding removes whitespace without touching string contents.
        let compact = serde_json::to_string(&request).expect("compact");
        let third = import_json(&compact, 1, "fixture", None).expect("compact");
        assert_eq!(first.dataset.fingerprint, third.dataset.fingerprint);
    }

    #[test]
    fn rejects_malformed_json() {
        let result = import_json("{ not json", 1, "broken", None);
        assert!(matches!(result, Err(RuntimeError::Json(_))));
    }
}
