//! Assembles the assistant's investigation context from the module that
//! produced it. Every note is a summary of a real service result; when a
//! module cannot run, that is reported as a note instead of an invented one.

use codecursor_ai::ContextInvestigation;
use codecursor_runtime::{PerformanceFilter, RuntimeGraphFilter};

use crate::{AppService, Result};

/// Notes kept per context, and their maximum length.
const MAX_NOTES: usize = 15;
const MAX_NOTE_CHARS: usize = 300;

fn bounded(notes: Vec<String>) -> Vec<String> {
    notes
        .into_iter()
        .take(MAX_NOTES)
        .map(|note| note.chars().take(MAX_NOTE_CHARS).collect())
        .collect()
}

/// `dataset_id:rest`.
fn parse_pair(subject: Option<&str>) -> Option<(i64, String)> {
    let (id, rest) = subject?.split_once(':')?;
    Some((id.parse().ok()?, rest.to_string()))
}

fn millis(ns: u64) -> String {
    format!("{:.1} ms", ns as f64 / 1_000_000.0)
}

fn unavailable(
    kind: &str,
    subject: Option<&str>,
    error: impl std::fmt::Display,
) -> ContextInvestigation {
    ContextInvestigation {
        kind: kind.to_string(),
        subject: subject.map(str::to_string),
        summary: format!("The {kind} analysis could not be produced: {error}"),
        notes: Vec::new(),
    }
}

impl AppService {
    /// Builds the investigation context for `kind`, or `None` for an unknown
    /// kind. `subject` is the module's input: a file path, a trace, a revision
    /// pair (`from:to`) or nothing.
    pub fn investigation_context(
        &self,
        repository_id: i64,
        kind: &str,
        subject: Option<&str>,
    ) -> Result<Option<ContextInvestigation>> {
        let subject = subject.map(str::trim).filter(|value| !value.is_empty());
        let context = match kind {
            "change" => match subject {
                Some(path) => match self.impact(repository_id, path, 2) {
                    Ok(report) => ContextInvestigation {
                        kind: kind.to_string(),
                        subject: Some(path.to_string()),
                        summary: format!(
                            "Blast radius of {path}: {} affected file(s) within 2 hops, {} cycle(s) on the path.",
                            report.total_affected,
                            report.cycles.len()
                        ),
                        notes: bounded(
                            report
                                .by_depth
                                .iter()
                                .flat_map(|(depth, files)| {
                                    files
                                        .iter()
                                        .take(4)
                                        .map(move |file| format!("depth {depth}: {file}"))
                                })
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, Some(path), error),
                },
                None => match self.change_radar(repository_id, None, None, false, 2, None) {
                    Ok(view) => ContextInvestigation {
                        kind: kind.to_string(),
                        subject: None,
                        summary: format!(
                            "Working-tree change: {} impact, {} changed file(s), direct {}, indirect {}, {} cycle(s).",
                            view.classification,
                            view.changed.len(),
                            view.direct,
                            view.indirect,
                            view.cycles
                        ),
                        notes: bounded(
                            view.factors
                                .iter()
                                .map(|factor| {
                                    format!("{}: {} ({})", factor.label, factor.value, factor.detail)
                                })
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, None, error),
                },
            },
            "incident" => match subject {
                Some(trace) => match self.investigate(repository_id, trace) {
                    Ok(view) => ContextInvestigation {
                        kind: kind.to_string(),
                        // The trace is already in the question; do not echo it.
                        subject: None,
                        summary: format!(
                            "Incident investigation: {} frame(s), {} resolved, {} ambiguous, {} unresolved{}.",
                            view.frames.len(),
                            view.resolved,
                            view.ambiguous,
                            view.unresolved,
                            view.error
                                .as_deref()
                                .map(|error| format!(", error: {error}"))
                                .unwrap_or_default()
                        ),
                        notes: bounded(
                            view.frames
                                .iter()
                                .flat_map(|frame| {
                                    frame
                                        .evidence
                                        .iter()
                                        .filter(|entry| entry.category == "FACT")
                                        .take(2)
                                        .map(|entry| format!("{}: {}", entry.category, entry.statement))
                                })
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, None, error),
                },
                None => unavailable(kind, None, "no trace was supplied"),
            },
            "data_flow" => match self.flow(repository_id, subject) {
                Ok(view) => ContextInvestigation {
                    kind: kind.to_string(),
                    subject: subject.map(str::to_string),
                    summary: format!(
                        "Data flow scan of {} file(s): {} endpoint(s), {} client reference(s).",
                        view.files_scanned,
                        view.endpoints.len(),
                        view.clients.len()
                    ),
                    notes: bounded(
                        view.endpoints
                            .iter()
                            .take(10)
                            .map(|endpoint| {
                                format!(
                                    "{} {} at {}:{} [{}]",
                                    endpoint.method,
                                    endpoint.route,
                                    endpoint.path,
                                    endpoint.line,
                                    endpoint.framework
                                )
                            })
                            .chain(
                                view.clients
                                    .iter()
                                    .filter(|client| client.matched_endpoint.is_some())
                                    .take(5)
                                    .map(|client| {
                                        format!(
                                            "client {} -> {}",
                                            client.target,
                                            client.matched_endpoint.as_deref().unwrap_or("")
                                        )
                                    }),
                            )
                            .collect(),
                    ),
                },
                Err(error) => unavailable(kind, subject, error),
            },
            "architecture_drift" => {
                let (from, to) = match subject.and_then(|value| value.split_once(':')) {
                    Some((from, to)) => (from.parse::<u32>().ok(), to.parse::<u32>().ok()),
                    None => (None, None),
                };
                match self.drift(repository_id, from, to) {
                    Ok(view) => {
                        let comparison = view.comparison.as_ref();
                        ContextInvestigation {
                            kind: kind.to_string(),
                            subject: subject.map(str::to_string),
                            summary: comparison
                                .map(|entry| {
                                    format!(
                                        "Drift #{} -> #{}: files {:+}, edges {:+}, cycles {:+}, health {:+}.",
                                        entry.from,
                                        entry.to,
                                        entry.files_delta,
                                        entry.edges_delta,
                                        entry.cycles_delta,
                                        entry.health_delta
                                    )
                                })
                                .unwrap_or_else(|| format!("Drift over {} frame(s).", view.frames.len())),
                            notes: bounded(
                                comparison
                                    .map(|entry| {
                                        let mut notes = vec![
                                            format!(
                                                "edges added {}, removed {}",
                                                entry.edges_added, entry.edges_removed
                                            ),
                                            format!(
                                                "new cycles {}, removed cycles {}",
                                                entry.new_cycle_total, entry.removed_cycle_total
                                            ),
                                            format!(
                                                "new violations {}, resolved {}",
                                                entry.new_violation_total,
                                                entry.resolved_violation_total
                                            ),
                                        ];
                                        if let (Some(from), Some(to)) =
                                            (entry.compliance_from, entry.compliance_to)
                                        {
                                            notes.push(format!(
                                                "compliance {from:.1}% -> {to:.1}%"
                                            ));
                                        }
                                        notes
                                    })
                                    .unwrap_or_default(),
                            ),
                        }
                    }
                    Err(error) => unavailable(kind, subject, error),
                }
            }
            "archaeology" => match subject {
                Some(path) => match self.archaeology(repository_id, path) {
                    Ok(view) => ContextInvestigation {
                        kind: kind.to_string(),
                        subject: Some(path.to_string()),
                        summary: format!(
                            "History of {path}: {} commit(s), +{} -{}, last {}.",
                            view.commits,
                            view.insertions,
                            view.deletions,
                            view.last_committed_at.as_deref().unwrap_or("unknown")
                        ),
                        notes: bounded(
                            view.history
                                .iter()
                                .take(10)
                                .map(|commit| {
                                    format!(
                                        "{} {} {}: {}",
                                        commit.committed_at,
                                        commit.change_type,
                                        commit.author,
                                        commit.summary
                                    )
                                })
                                .chain(view.contributors.iter().take(5).map(|entry| {
                                    format!(
                                        "contributor {} {:.0}%",
                                        entry.author,
                                        entry.share * 100.0
                                    )
                                }))
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, Some(path), error),
                },
                None => unavailable(kind, None, "no file path was supplied"),
            },
            "test_analysis" => match self.test_intelligence(repository_id) {
                Ok(view) => ContextInvestigation {
                    kind: kind.to_string(),
                    subject: None,
                    summary: format!(
                        "Test intelligence: {} test file(s), {} case(s), {} mapped, {} unmapped.",
                        view.test_files.len(),
                        view.cases,
                        view.mapped,
                        view.unmapped
                    ),
                    notes: bounded(
                        view.frameworks
                            .iter()
                            .map(|(name, count)| format!("framework {name}: {count} file(s)"))
                            .collect(),
                    ),
                },
                Err(error) => unavailable(kind, None, error),
            },
            "architecture_rules" => match self.architecture_check(repository_id) {
                Ok(view) => ContextInvestigation {
                    kind: kind.to_string(),
                    subject: None,
                    summary: format!(
                        "Architecture compliance {:.1}%: {} rule(s), {} violation(s) ({} error, {} warning, {} info).",
                        view.report.compliance,
                        view.report.total_rules,
                        view.report.violations.len(),
                        view.report.counts.errors,
                        view.report.counts.warnings,
                        view.report.counts.infos
                    ),
                    notes: bounded(
                        view.report
                            .violations
                            .iter()
                            .take(10)
                            .map(|violation| {
                                format!(
                                    "[{}] {}: {}",
                                    violation.severity, violation.rule_id, violation.message
                                )
                            })
                            .collect(),
                    ),
                },
                Err(error) => unavailable(kind, None, error),
            },
            "runtime_trace" | "runtime_span" => {
                let Some((dataset_id, rest)) = parse_pair(subject) else {
                    return Ok(Some(unavailable(kind, subject, "expected `dataset_id:trace_id`")));
                };
                let (trace_id, span_id) = match rest.split_once(':') {
                    Some((trace, span)) => (trace.to_string(), Some(span.to_string())),
                    None => (rest.clone(), None),
                };
                match self.runtime_trace(dataset_id, &trace_id) {
                    Ok(Some(view)) => {
                        let services: std::collections::BTreeSet<&str> = view
                            .spans
                            .iter()
                            .filter_map(|span| span.service.as_deref())
                            .collect();
                        let selected = span_id
                            .as_deref()
                            .and_then(|id| view.spans.iter().find(|span| span.span_id == id));
                        let mut notes: Vec<String> = Vec::new();
                        if let Some(span) = selected {
                            notes.push(format!(
                                "selected span {} `{}` {} kind {} status {}",
                                span.span_id,
                                span.name,
                                millis(span.duration),
                                span.kind,
                                span.status_code
                            ));
                            if let Some(mapping) = view
                                .mappings
                                .iter()
                                .find(|mapping| mapping.span_id == span.span_id)
                            {
                                notes.push(format!(
                                    "mapping {} ({}) {}",
                                    mapping.confidence,
                                    mapping.method,
                                    mapping
                                        .source_path
                                        .as_ref()
                                        .map(|path| format!(
                                            "{path}:{}",
                                            mapping.source_line.unwrap_or(0)
                                        ))
                                        .unwrap_or_else(|| "no source path".to_string())
                                ));
                            }
                        }
                        for span in view.spans.iter().take(10) {
                            notes.push(format!(
                                "{} `{}` {} {}",
                                span.service.as_deref().unwrap_or("unknown_service"),
                                span.name,
                                millis(span.duration),
                                span.status_code
                            ));
                        }
                        for mapping in view.mappings.iter().take(10) {
                            if let Some(path) = &mapping.source_path {
                                notes.push(format!(
                                    "source {}:{} ({})",
                                    path,
                                    mapping.source_line.unwrap_or(0),
                                    mapping.confidence
                                ));
                            }
                        }
                        ContextInvestigation {
                            kind: kind.to_string(),
                            subject: subject.map(str::to_string),
                            summary: format!(
                                "Trace {} in dataset #{}: {} span(s), {}, status {}, services {}.",
                                trace_id,
                                dataset_id,
                                view.spans.len(),
                                millis(view.trace.duration),
                                view.trace.status,
                                services.into_iter().collect::<Vec<_>>().join(", ")
                            ),
                            notes: bounded(notes),
                        }
                    }
                    Ok(None) => unavailable(kind, subject, "no such trace in this dataset"),
                    Err(error) => unavailable(kind, subject, error),
                }
            }
            "runtime_performance" => {
                let Some((dataset_id, _)) = parse_pair(subject) else {
                    return Ok(Some(unavailable(kind, subject, "expected `dataset_id:operation`")));
                };
                match self.query_runtime_performance(dataset_id, &PerformanceFilter::default()) {
                    Ok(view) => ContextInvestigation {
                        kind: kind.to_string(),
                        subject: subject.map(str::to_string),
                        summary: format!(
                            "Performance of dataset #{}: {} span(s), {} trace(s), {} service(s), {} error span(s), median {}.",
                            dataset_id,
                            view.spans,
                            view.traces,
                            view.services,
                            view.error_spans,
                            millis(view.median_ns)
                        ),
                        notes: bounded(
                            view.operations
                                .iter()
                                .take(8)
                                .map(|entry| {
                                    format!(
                                        "{} `{}`: {} samples, median {} p95 {} errors {}",
                                        entry.service.as_deref().unwrap_or("unknown_service"),
                                        entry.operation,
                                        entry.samples,
                                        millis(entry.median_ns),
                                        millis(entry.p95_ns),
                                        entry.error_rate
                                    )
                                })
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, subject, error),
                }
            }
            "runtime_graph" => {
                let Some((dataset_id, _)) = parse_pair(subject) else {
                    return Ok(Some(unavailable(kind, subject, "expected `dataset_id`")));
                };
                match self.query_runtime_graph(
                    repository_id,
                    dataset_id,
                    &RuntimeGraphFilter::default(),
                ) {
                    Ok(view) => ContextInvestigation {
                        kind: kind.to_string(),
                        subject: subject.map(str::to_string),
                        summary: format!(
                            "Execution graph of dataset #{}: {} node(s), {} edge(s); both {}, observed only {}, static only {}, unresolved {}.",
                            dataset_id,
                            view.nodes.len(),
                            view.edges.len(),
                            view.summary.both,
                            view.summary.observed_only,
                            view.summary.static_only,
                            view.summary.unresolved
                        ),
                        notes: bounded(
                            view.edges
                                .iter()
                                .take(10)
                                .map(|edge| {
                                    format!(
                                        "{} {} -> {} ({} observation(s))",
                                        edge.kind, edge.source, edge.target, edge.observations
                                    )
                                })
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, subject, error),
                }
            }
            "runtime_behaviour" => {
                let Some((baseline, candidate)) = parse_pair(subject) else {
                    return Ok(Some(unavailable(
                        kind,
                        subject,
                        "expected `baseline_dataset_id:candidate_dataset_id`",
                    )));
                };
                match self.compare_runtime_behaviour(
                    repository_id,
                    baseline,
                    candidate.parse().unwrap_or(0),
                    20,
                ) {
                    Ok(view) => ContextInvestigation {
                        kind: kind.to_string(),
                        subject: subject.map(str::to_string),
                        summary: format!(
                            "Behaviour comparison: comparable {}, latency increased {}, latency decreased {}, error rate increased {}, newly observed operations {}, no longer observed {}.",
                            view.compatibility.comparable,
                            view.summary.latency_increased,
                            view.summary.latency_decreased,
                            view.summary.error_rate_increased,
                            view.summary.newly_observed,
                            view.summary.no_longer_observed
                        ),
                        notes: bounded(
                            view.operations
                                .iter()
                                .filter(|entry| entry.classification != "UNCHANGED")
                                .take(10)
                                .map(|entry| {
                                    format!(
                                        "{} `{}`: {} (median {} -> {}, errors {} -> {})",
                                        entry.classification,
                                        entry.operation,
                                        entry.service.as_deref().unwrap_or("unknown_service"),
                                        millis(entry.baseline_median_ns),
                                        millis(entry.candidate_median_ns),
                                        entry.baseline_error_rate,
                                        entry.candidate_error_rate
                                    )
                                })
                                .collect(),
                        ),
                    },
                    Err(error) => unavailable(kind, subject, error),
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(context))
    }
}
