//! Runtime execution graph: observed span relationships compared against the
//! static repository graph.
//!
//! Edges carry their evidence class explicitly:
//! `both` (static and observed), `observed` (only in traces), `static` (only
//! in the repository graph) and `service` (observed between services without a
//! verified file mapping - an inferred linkage, not a source relationship).
//!
//! A static-only edge does not mean the code is unused, and a missing observed
//! edge does not mean the code is unreachable: the dataset may be sampled,
//! partial or limited to one workload.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{Confidence, RuntimeMapping, RuntimeSpan};

/// Hard bound on graph nodes.
pub const MAX_GRAPH_NODES: usize = 500;
/// Default bound on graph edges.
pub const DEFAULT_EDGE_LIMIT: usize = 300;
/// Hard bound on graph edges.
pub const MAX_EDGE_LIMIT: usize = 1500;

/// Filters applied while aggregating the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuntimeGraphFilter {
    pub service: Option<String>,
    pub operation: Option<String>,
    pub min_observations: u32,
    pub start_after: Option<u64>,
    pub start_before: Option<u64>,
    pub include_static: bool,
    pub include_observed: bool,
    pub include_service: bool,
    /// Keeps only edges whose endpoints have a verified mapping.
    pub resolved_only: bool,
    /// Collapses the graph to the edges incident to this node id.
    pub focus: Option<String>,
    pub edge_limit: usize,
}

impl Default for RuntimeGraphFilter {
    fn default() -> Self {
        Self {
            service: None,
            operation: None,
            min_observations: 0,
            start_after: None,
            start_before: None,
            include_static: true,
            include_observed: true,
            include_service: true,
            resolved_only: false,
            focus: None,
            edge_limit: DEFAULT_EDGE_LIMIT,
        }
    }
}

impl RuntimeGraphFilter {
    fn matches(&self, span: &RuntimeSpan) -> bool {
        if let Some(service) = &self.service {
            if span.service.as_deref() != Some(service.as_str()) {
                return false;
            }
        }
        if let Some(operation) = &self.operation {
            if !span
                .operation
                .as_deref()
                .unwrap_or(&span.name)
                .contains(operation.as_str())
            {
                return false;
            }
        }
        if let Some(after) = self.start_after {
            if span.start < after {
                return false;
            }
        }
        if let Some(before) = self.start_before {
            if span.start > before {
                return false;
            }
        }
        true
    }
}

/// A node of the execution graph.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RuntimeGraphNode {
    pub id: String,
    pub label: String,
    /// `file`, `service` or `unmapped_service`.
    pub kind: String,
    pub service: Option<String>,
    pub observed: u32,
    pub mapped: bool,
}

/// An edge of the execution graph.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RuntimeGraphEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    /// `both`, `observed`, `static` or `service`.
    pub kind: String,
    pub observations: u32,
    pub first_seen: Option<u64>,
    pub last_seen: Option<u64>,
    pub dataset_id: i64,
}

/// Evidence-class counts for the comparison summary.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct RuntimeGraphSummary {
    pub both: usize,
    pub observed_only: usize,
    pub static_only: usize,
    pub unresolved: usize,
}

/// The bounded execution graph with its context.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct RuntimeGraph {
    pub nodes: Vec<RuntimeGraphNode>,
    pub edges: Vec<RuntimeGraphEdge>,
    pub summary: RuntimeGraphSummary,
    pub window_start: Option<u64>,
    pub window_end: Option<u64>,
    pub services: Vec<String>,
    pub truncated: bool,
    pub limitations: Vec<String>,
}

/// Accumulated observation of one directed pair.
#[derive(Default, Clone, Copy)]
struct Observation {
    count: u32,
    first: u64,
    last: u64,
}

impl Observation {
    fn add(&mut self, start: u64, end: u64) {
        if self.count == 0 {
            self.first = start;
            self.last = end;
        } else {
            self.first = self.first.min(start);
            self.last = self.last.max(end);
        }
        self.count += 1;
    }
}

fn mapping_file(mapping: &RuntimeMapping) -> Option<String> {
    if Confidence::parse(&mapping.confidence) == Some(Confidence::Unmapped) {
        return None;
    }
    mapping
        .source_path
        .clone()
        .or_else(|| (mapping.target_type == "file").then(|| mapping.target_id.clone()))
}

/// Builds the bounded graph for one dataset.
pub fn build_graph(
    dataset_id: i64,
    spans: &[RuntimeSpan],
    mappings: &[RuntimeMapping],
    static_edges: &[(String, String)],
    filter: &RuntimeGraphFilter,
) -> RuntimeGraph {
    let span_by_id: BTreeMap<&str, &RuntimeSpan> = spans
        .iter()
        .map(|span| (span.span_id.as_str(), span))
        .collect();
    let file_by_span: BTreeMap<&str, String> = mappings
        .iter()
        .filter_map(|mapping| mapping_file(mapping).map(|file| (mapping.span_id.as_str(), file)))
        .collect();

    let mut file_observations: BTreeMap<(String, String), Observation> = BTreeMap::new();
    let mut service_observations: BTreeMap<(String, String), Observation> = BTreeMap::new();
    let mut services: BTreeSet<String> = BTreeSet::new();
    for span in spans {
        if let Some(service) = &span.service {
            services.insert(service.clone());
        }
        let Some(parent_id) = &span.parent_span_id else {
            continue;
        };
        let Some(parent) = span_by_id.get(parent_id.as_str()) else {
            continue;
        };
        if !filter.matches(span) {
            continue;
        }
        match (
            file_by_span.get(parent.span_id.as_str()),
            file_by_span.get(span.span_id.as_str()),
        ) {
            (Some(source), Some(target)) if source != target => {
                file_observations
                    .entry((source.clone(), target.clone()))
                    .or_default()
                    .add(span.start, span.end);
            }
            _ => {
                let source = parent
                    .service
                    .clone()
                    .unwrap_or_else(|| "unknown_service".to_string());
                let target = span
                    .service
                    .clone()
                    .unwrap_or_else(|| "unknown_service".to_string());
                if source != target {
                    service_observations
                        .entry((source, target))
                        .or_default()
                        .add(span.start, span.end);
                }
            }
        }
    }

    let involved: BTreeSet<String> = file_observations
        .keys()
        .flat_map(|(source, target)| [source.clone(), target.clone()])
        .collect();
    // Static evidence is always classified, even when static edges are hidden:
    // an observed edge that also exists statically stays `both`.
    let mut static_map: BTreeMap<(String, String), Observation> = BTreeMap::new();
    for (source, target) in static_edges {
        if involved.contains(source) && involved.contains(target) {
            static_map
                .entry((source.clone(), target.clone()))
                .or_default()
                .add(0, 0);
        }
    }

    let mut edges: Vec<RuntimeGraphEdge> = Vec::new();
    let mut summary = RuntimeGraphSummary::default();
    if filter.include_observed {
        for ((source, target), observation) in &file_observations {
            let kind = if static_map.contains_key(&(source.clone(), target.clone())) {
                summary.both += 1;
                "both"
            } else {
                summary.observed_only += 1;
                "observed"
            };
            edges.push(RuntimeGraphEdge {
                id: format!("{kind}:{source}>{target}"),
                source: source.clone(),
                target: target.clone(),
                kind: kind.to_string(),
                observations: observation.count,
                first_seen: Some(observation.first),
                last_seen: Some(observation.last),
                dataset_id,
            });
        }
    }
    if filter.include_static {
        for ((source, target), observation) in &static_map {
            let observed = file_observations.contains_key(&(source.clone(), target.clone()));
            if observed {
                continue; // already emitted as `both`
            }
            summary.static_only += 1;
            edges.push(RuntimeGraphEdge {
                id: format!("static:{source}>{target}"),
                source: source.clone(),
                target: target.clone(),
                kind: "static".to_string(),
                observations: observation.count.max(1),
                first_seen: None,
                last_seen: None,
                dataset_id,
            });
        }
    }
    if filter.include_service && !filter.resolved_only {
        for ((source, target), observation) in &service_observations {
            summary.unresolved += 1;
            edges.push(RuntimeGraphEdge {
                id: format!("service:{source}>{target}"),
                source: "service:".to_string() + source,
                target: "service:".to_string() + target,
                kind: "service".to_string(),
                observations: observation.count,
                first_seen: Some(observation.first),
                last_seen: Some(observation.last),
                dataset_id,
            });
        }
    }

    // The minimum observation count applies to observed evidence; static edges
    // have no observation count to compare.
    edges.retain(|edge| edge.kind == "static" || edge.observations >= filter.min_observations);
    if let Some(focus) = &filter.focus {
        edges.retain(|edge| &edge.source == focus || &edge.target == focus);
    }
    edges.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.source.cmp(&right.source))
            .then_with(|| left.target.cmp(&right.target))
    });
    let limit = filter.edge_limit.clamp(1, MAX_EDGE_LIMIT);
    let truncated = edges.len() > limit;
    edges.truncate(limit);

    // A service is "mapped" when at least one of its spans resolved to a file.
    let mapped_services: BTreeSet<String> = spans
        .iter()
        .filter(|span| file_by_span.contains_key(span.span_id.as_str()))
        .filter_map(|span| span.service.clone())
        .collect();

    let mut nodes: BTreeMap<String, RuntimeGraphNode> = BTreeMap::new();
    for edge in &edges {
        for (id, observed) in [
            (&edge.source, edge.kind != "static"),
            (&edge.target, edge.kind != "static"),
        ] {
            let entry = nodes.entry(id.clone()).or_insert_with(|| {
                if let Some(service) = id.strip_prefix("service:") {
                    RuntimeGraphNode {
                        id: id.clone(),
                        label: service.to_string(),
                        kind: "service".to_string(),
                        service: Some(service.to_string()),
                        observed: 0,
                        mapped: mapped_services.contains(service),
                    }
                } else {
                    RuntimeGraphNode {
                        id: id.clone(),
                        label: id.rsplit('/').next().unwrap_or(id).to_string(),
                        kind: "file".to_string(),
                        service: None,
                        observed: 0,
                        mapped: true,
                    }
                }
            });
            if observed {
                entry.observed += 1;
            }
        }
    }
    let mut nodes: Vec<RuntimeGraphNode> = nodes.into_values().collect();
    nodes.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut truncated = truncated;
    if nodes.len() > MAX_GRAPH_NODES {
        nodes.truncate(MAX_GRAPH_NODES);
        truncated = true;
    }

    let window_start = spans.iter().map(|span| span.start).min();
    let window_end = spans.iter().map(|span| span.end).max();

    RuntimeGraph {
        nodes,
        edges,
        summary,
        window_start,
        window_end,
        services: services.into_iter().collect(),
        truncated,
        limitations: vec![
            "Observed relationships come only from the imported traces of this dataset, which may be sampled, partial or limited to one workload.".to_string(),
            "A static-only relationship does not mean the code is unused; a missing observed edge does not mean it is unreachable.".to_string(),
            "Service-level edges are inferred from parent/child spans without a verified file mapping.".to_string(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(id: &str, parent: Option<&str>, service: &str, start: u64) -> RuntimeSpan {
        RuntimeSpan {
            dataset_id: 1,
            trace_id: "5b8efff798038103d269b633813fc60c".to_string(),
            span_id: id.to_string(),
            parent_span_id: parent.map(str::to_string),
            name: "op".to_string(),
            operation: Some("op".to_string()),
            service: Some(service.to_string()),
            start,
            end: start + 10,
            duration: 10,
            ..RuntimeSpan::default()
        }
    }

    fn mapping(span: &str, file: &str) -> RuntimeMapping {
        RuntimeMapping {
            dataset_id: 1,
            repository_id: 1,
            span_id: span.to_string(),
            target_type: "file".to_string(),
            target_id: file.to_string(),
            method: "exact_path".to_string(),
            confidence: "EXACT_SOURCE".to_string(),
            source_path: Some(file.to_string()),
            ..RuntimeMapping::default()
        }
    }

    #[test]
    fn classifies_both_observed_and_static_edges() {
        let spans = vec![
            span("a1", None, "checkout", 10),
            span("a2", Some("a1"), "checkout", 20),
            span("a3", Some("a2"), "checkout", 30),
        ];
        let mappings = vec![
            mapping("a1", "src/a.ts"),
            mapping("a2", "src/b.ts"),
            mapping("a3", "src/c.ts"),
        ];
        let static_edges = vec![
            ("src/a.ts".to_string(), "src/b.ts".to_string()),
            ("src/c.ts".to_string(), "src/a.ts".to_string()),
        ];
        let graph = build_graph(
            1,
            &spans,
            &mappings,
            &static_edges,
            &RuntimeGraphFilter::default(),
        );
        let kind = |source: &str, target: &str| {
            graph
                .edges
                .iter()
                .find(|edge| edge.source == source && edge.target == target)
                .map(|edge| edge.kind.clone())
        };
        assert_eq!(kind("src/a.ts", "src/b.ts").as_deref(), Some("both"));
        assert_eq!(kind("src/b.ts", "src/c.ts").as_deref(), Some("observed"));
        assert_eq!(kind("src/c.ts", "src/a.ts").as_deref(), Some("static"));
        assert_eq!(graph.summary.both, 1);
        assert_eq!(graph.summary.observed_only, 1);
        assert_eq!(graph.summary.static_only, 1);
        assert_eq!(graph.window_start, Some(10));
        assert_eq!(graph.window_end, Some(40));
    }

    #[test]
    fn unmapped_relationships_become_service_edges() {
        let spans = vec![
            span("a1", None, "gateway", 10),
            span("a2", Some("a1"), "checkout", 20),
            span("a3", Some("a2"), "database", 30),
        ];
        let mappings = vec![mapping("a2", "src/b.ts")];
        let graph = build_graph(1, &spans, &mappings, &[], &RuntimeGraphFilter::default());
        let service_edges: Vec<&RuntimeGraphEdge> = graph
            .edges
            .iter()
            .filter(|edge| edge.kind == "service")
            .collect();
        assert_eq!(
            service_edges.len(),
            2,
            "gateway->checkout and checkout->database"
        );
        assert_eq!(graph.summary.unresolved, 2);
        assert!(graph
            .nodes
            .iter()
            .any(|node| node.kind == "service" && node.label == "gateway"));
        let checkout = graph
            .nodes
            .iter()
            .find(|node| node.label == "checkout")
            .expect("checkout");
        assert!(checkout.mapped, "checkout has one mapped span");
        let gateway = graph
            .nodes
            .iter()
            .find(|node| node.label == "gateway")
            .expect("gateway");
        assert!(!gateway.mapped, "no gateway span resolved to a file");

        let resolved = build_graph(
            1,
            &spans,
            &mappings,
            &[],
            &RuntimeGraphFilter {
                resolved_only: true,
                ..Default::default()
            },
        );
        assert!(resolved.edges.iter().all(|edge| edge.kind != "service"));
    }

    #[test]
    fn focus_keeps_only_incident_edges() {
        let spans = vec![
            span("a1", None, "checkout", 10),
            span("a2", Some("a1"), "checkout", 20),
            span("a3", Some("a2"), "billing", 30),
            span("a4", Some("a3"), "billing", 40),
        ];
        let mappings = vec![
            mapping("a1", "src/a.ts"),
            mapping("a2", "src/b.ts"),
            mapping("a3", "src/c.ts"),
            mapping("a4", "src/d.ts"),
        ];
        let full = build_graph(1, &spans, &mappings, &[], &RuntimeGraphFilter::default());
        let focused = build_graph(
            1,
            &spans,
            &mappings,
            &[],
            &RuntimeGraphFilter {
                focus: Some("src/b.ts".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(focused.edges.len(), 2, "both edges touch src/b.ts");
        assert!(focused
            .edges
            .iter()
            .all(|edge| edge.source == "src/b.ts" || edge.target == "src/b.ts"));
        assert!(focused.edges.len() < full.edges.len());
    }

    #[test]
    fn filters_and_limits_are_applied() {
        let spans = vec![
            span("a1", None, "checkout", 10),
            span("a2", Some("a1"), "checkout", 20),
            span("a3", Some("a2"), "billing", 30),
        ];
        let mappings = vec![
            mapping("a1", "src/a.ts"),
            mapping("a2", "src/b.ts"),
            mapping("a3", "src/c.ts"),
        ];
        let by_service = build_graph(
            1,
            &spans,
            &mappings,
            &[],
            &RuntimeGraphFilter {
                service: Some("billing".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(
            by_service.edges.len(),
            1,
            "only the span in billing is aggregated"
        );
        assert_eq!(by_service.edges[0].target, "src/c.ts");

        let limited = build_graph(
            1,
            &spans,
            &mappings,
            &[],
            &RuntimeGraphFilter {
                edge_limit: 1,
                ..Default::default()
            },
        );
        assert_eq!(limited.edges.len(), 1);
        assert!(limited.truncated);
    }

    #[test]
    fn static_and_observed_modes_toggle_edge_classes() {
        let spans = vec![
            span("a1", None, "checkout", 10),
            span("a2", Some("a1"), "checkout", 20),
        ];
        let mappings = vec![mapping("a1", "src/a.ts"), mapping("a2", "src/b.ts")];
        let statics = vec![("src/b.ts".to_string(), "src/a.ts".to_string())];
        let observed = build_graph(
            1,
            &spans,
            &mappings,
            &statics,
            &RuntimeGraphFilter {
                include_static: false,
                ..Default::default()
            },
        );
        assert!(observed.edges.iter().all(|edge| edge.kind != "static"));
        let only_static = build_graph(
            1,
            &spans,
            &mappings,
            &statics,
            &RuntimeGraphFilter {
                include_observed: false,
                include_service: false,
                ..Default::default()
            },
        );
        assert_eq!(only_static.edges.len(), 1);
        assert_eq!(only_static.edges[0].kind, "static");
    }
}
