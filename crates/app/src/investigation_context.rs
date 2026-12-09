//! Assembles the assistant's investigation context from the module that
//! produced it. Every note is a summary of a real service result; when a
//! module cannot run, that is reported as a note instead of an invented one.

use codecursor_ai::ContextInvestigation;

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
            _ => return Ok(None),
        };
        Ok(Some(context))
    }
}
