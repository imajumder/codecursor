//! Exports of the indexed data as JSON, CSV or Markdown.
//!
//! Every export is rendered from the same service reads the UI uses, so an
//! exported report and a screen can never disagree. Large tables are complete
//! in JSON and CSV; Markdown tables are capped and say how many rows were left
//! out instead of silently dropping them.

use codecursor_storage::types::{EdgeRecord, ImportRecord};
use serde::Serialize;

use crate::{AppError, AppService, Result};

/// What to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    Snapshot,
    Findings,
    TimeLapse,
}

impl ExportKind {
    pub const ALL: [ExportKind; 3] = [
        ExportKind::Snapshot,
        ExportKind::Findings,
        ExportKind::TimeLapse,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ExportKind::Snapshot => "snapshot",
            ExportKind::Findings => "findings",
            ExportKind::TimeLapse => "time-lapse",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "snapshot" => Some(ExportKind::Snapshot),
            "findings" => Some(ExportKind::Findings),
            "time-lapse" | "timelapse" | "history" => Some(ExportKind::TimeLapse),
            _ => None,
        }
    }

    /// File name stem used by the UI when it saves an export.
    pub fn file_stem(self) -> &'static str {
        match self {
            ExportKind::Snapshot => "snapshot",
            ExportKind::Findings => "findings",
            ExportKind::TimeLapse => "time-lapse",
        }
    }
}

/// Output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Json,
    Csv,
    Markdown,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 3] = [
        ExportFormat::Json,
        ExportFormat::Csv,
        ExportFormat::Markdown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ExportFormat::Json => "json",
            ExportFormat::Csv => "csv",
            ExportFormat::Markdown => "markdown",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "json" => Some(ExportFormat::Json),
            "csv" => Some(ExportFormat::Csv),
            "markdown" | "md" => Some(ExportFormat::Markdown),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Json => "json",
            ExportFormat::Csv => "csv",
            ExportFormat::Markdown => "md",
        }
    }
}

impl AppService {
    /// Render one report. The returned text is complete for the chosen format.
    pub fn export_report(
        &self,
        repository_id: i64,
        kind: ExportKind,
        format: ExportFormat,
    ) -> Result<String> {
        match kind {
            ExportKind::Snapshot => self.export_snapshot(repository_id, format),
            ExportKind::Findings => self.export_findings(repository_id, format),
            ExportKind::TimeLapse => self.export_time_lapse(repository_id, format),
        }
    }

    fn export_snapshot(&self, repository_id: i64, format: ExportFormat) -> Result<String> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let counts = self.database().counts(repository_id)?;
        let languages = self.database().language_stats(repository_id)?;
        let files = self.database().all_files(repository_id)?;
        let imports = self.database().all_imports(repository_id)?;
        let edges = self.database().all_edges(repository_id)?;

        match format {
            ExportFormat::Json => to_json(&serde_json::json!({
                "repository": repository,
                "counts": counts,
                "languages": languages,
                "files": files,
                "imports": imports,
                "edges": edges,
            })),
            ExportFormat::Csv => Ok(files_csv(&files)),
            ExportFormat::Markdown => {
                let mut out = String::new();
                out.push_str(&format!("# Snapshot: {}\n\n", repository.name));
                out.push_str(&format!("Root: `{}`\n\n", repository.root));
                out.push_str(&format!(
                    "{} files, {} symbols, {} imports, {} edges, {} lines.\n\n",
                    counts.files, counts.symbols, counts.imports, counts.edges, counts.total_lines
                ));
                out.push_str("## Languages\n\n");
                out.push_str(&table(
                    &["Language", "Files", "Lines"],
                    languages
                        .iter()
                        .map(|entry| {
                            vec![
                                entry.language.clone(),
                                entry.files.to_string(),
                                entry.lines.to_string(),
                            ]
                        })
                        .collect(),
                ));
                out.push_str("\n## Files\n\n");
                let rows: Vec<Vec<String>> = files
                    .iter()
                    .take(MARKDOWN_ROWS)
                    .map(|file| {
                        vec![
                            escape_markdown(&file.path),
                            file.language.clone(),
                            file.line_count.to_string(),
                            file.symbol_count.to_string(),
                            file.dependent_count.to_string(),
                            file.parse_status.clone(),
                        ]
                    })
                    .collect();
                out.push_str(&table(
                    &[
                        "Path",
                        "Language",
                        "Lines",
                        "Symbols",
                        "Dependents",
                        "Parse",
                    ],
                    rows,
                ));
                omitted_note(&mut out, files.len(), MARKDOWN_ROWS);
                Ok(out)
            }
        }
    }

    fn export_findings(&self, repository_id: i64, format: ExportFormat) -> Result<String> {
        let view = self.quality(repository_id)?;
        match format {
            ExportFormat::Json => to_json(&serde_json::json!({
                "health": view.health,
                "summary": view.summary,
                "findings": view.findings,
            })),
            ExportFormat::Csv => {
                let mut out =
                    csv_header(&["rule_id", "severity", "path", "line", "message", "detail"]);
                for finding in &view.findings {
                    out.push_str(&csv_row(&[
                        finding.rule_id.clone(),
                        finding.severity.clone(),
                        finding.path.clone(),
                        finding.line.to_string(),
                        finding.message.clone(),
                        finding.detail.clone(),
                    ]));
                }
                Ok(out)
            }
            ExportFormat::Markdown => {
                let mut out = String::new();
                out.push_str("# Quality findings\n\n");
                out.push_str(&format!(
                    "Health score **{}** (grade {}), {} weighted findings, {:.1} per 1k lines.\n\n",
                    view.health.score,
                    view.health.grade,
                    view.health.weighted,
                    view.health.per_kloc
                ));
                out.push_str(&table(
                    &["Severity", "Count"],
                    vec![
                        vec!["error".to_string(), view.summary.errors.to_string()],
                        vec!["warning".to_string(), view.summary.warnings.to_string()],
                        vec!["info".to_string(), view.summary.infos.to_string()],
                    ],
                ));
                out.push_str("\n## Findings\n\n");
                let rows: Vec<Vec<String>> = view
                    .findings
                    .iter()
                    .take(MARKDOWN_ROWS)
                    .map(|finding| {
                        vec![
                            finding.severity.clone(),
                            finding.rule_id.clone(),
                            escape_markdown(&finding.path),
                            finding.line.to_string(),
                            escape_markdown(&finding.message),
                        ]
                    })
                    .collect();
                out.push_str(&table(
                    &["Severity", "Rule", "Path", "Line", "Message"],
                    rows,
                ));
                omitted_note(&mut out, view.findings.len(), MARKDOWN_ROWS);
                Ok(out)
            }
        }
    }

    fn export_time_lapse(&self, repository_id: i64, format: ExportFormat) -> Result<String> {
        let view = self.history(repository_id)?;
        match format {
            ExportFormat::Json => to_json(&view),
            ExportFormat::Csv => {
                let mut out = csv_header(&[
                    "ordinal",
                    "commit",
                    "committed_at",
                    "summary",
                    "files",
                    "edges",
                    "cycles",
                    "cycle_members",
                    "health",
                    "truncated",
                ]);
                for frame in &view.frames {
                    out.push_str(&csv_row(&[
                        frame.ordinal.to_string(),
                        frame.commit_sha.clone(),
                        frame.committed_at.clone(),
                        frame.summary.clone(),
                        frame.node_count.to_string(),
                        frame.edge_count.to_string(),
                        frame.cycle_count.to_string(),
                        frame.cycle_members.to_string(),
                        frame.health.to_string(),
                        frame.truncated.to_string(),
                    ]));
                }
                Ok(out)
            }
            ExportFormat::Markdown => {
                let mut out = String::new();
                out.push_str(&format!(
                    "# Dependency time-lapse: {}\n\n",
                    view.repository.name
                ));
                out.push_str(&format!(
                    "{} frames sampled from {} commits, built {}.\n\n",
                    view.frames.len(),
                    view.availability.commits,
                    view.availability.built_at.as_deref().unwrap_or("never")
                ));
                out.push_str(&table(
                    &[
                        "#", "Commit", "Date", "Summary", "Files", "Edges", "Cycles", "Health",
                    ],
                    view.frames
                        .iter()
                        .map(|frame| {
                            vec![
                                frame.ordinal.to_string(),
                                frame.commit_sha.chars().take(7).collect(),
                                frame.committed_at.clone(),
                                escape_markdown(&frame.summary),
                                frame.node_count.to_string(),
                                frame.edge_count.to_string(),
                                frame.cycle_count.to_string(),
                                frame.health.to_string(),
                            ]
                        })
                        .collect(),
                ));
                if !view.skipped.is_empty() {
                    out.push_str("\n## Skipped commits\n\n");
                    for skip in &view.skipped {
                        out.push_str(&format!(
                            "- `{}`: {}\n",
                            skip.commit_sha.chars().take(7).collect::<String>(),
                            skip.reason
                        ));
                    }
                }
                Ok(out)
            }
        }
    }
}

/// Rows a Markdown table includes before it reports the remainder.
const MARKDOWN_ROWS: usize = 100;

fn to_json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string_pretty(value).map_err(|error| AppError::Invalid(error.to_string()))
}

fn files_csv(files: &[codecursor_storage::types::FileRecord]) -> String {
    let mut out = csv_header(&[
        "path",
        "language",
        "size_bytes",
        "line_count",
        "parse_status",
        "symbol_count",
        "imported_count",
        "dependent_count",
        "cycle_member",
    ]);
    for file in files {
        out.push_str(&csv_row(&[
            file.path.clone(),
            file.language.clone(),
            file.size_bytes.to_string(),
            file.line_count.to_string(),
            file.parse_status.clone(),
            file.symbol_count.to_string(),
            file.imported_count.to_string(),
            file.dependent_count.to_string(),
            file.cycle_member.to_string(),
        ]));
    }
    out
}

fn csv_header(columns: &[&str]) -> String {
    let mut line = columns.join(",");
    line.push_str("\r\n");
    line
}

fn csv_row(fields: &[String]) -> String {
    let mut line = fields
        .iter()
        .map(|field| csv_escape(field))
        .collect::<Vec<String>>()
        .join(",");
    line.push_str("\r\n");
    line
}

/// Quote a CSV field when it contains a separator, a quote or a newline.
pub fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn escape_markdown(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

fn table(headers: &[&str], rows: Vec<Vec<String>>) -> String {
    let mut out = String::new();
    out.push_str("| ");
    out.push_str(&headers.join(" | "));
    out.push_str(" |\n|");
    for _ in headers {
        out.push_str(" --- |");
    }
    out.push('\n');
    for row in rows {
        out.push_str("| ");
        out.push_str(&row.join(" | "));
        out.push_str(" |\n");
    }
    out
}

fn omitted_note(out: &mut String, total: usize, shown: usize) {
    if total > shown {
        out.push_str(&format!(
            "\n_{} more row(s) omitted from this Markdown table; use JSON or CSV for the complete report._\n",
            total - shown
        ));
    }
}

/// Import rows are kept for callers that want to build their own report.
pub fn import_rows_to_csv(imports: &[ImportRecord], edges: &[EdgeRecord]) -> String {
    let mut out = csv_header(&["path", "line", "specifier", "status", "target"]);
    for import in imports {
        out.push_str(&csv_row(&[
            import.path.clone(),
            import.line.to_string(),
            import.specifier.clone(),
            import.status.clone(),
            import.target.clone().unwrap_or_default(),
        ]));
    }
    out.push_str(&csv_header(&["source", "target", "kind", "line", "status"]));
    for edge in edges {
        out.push_str(&csv_row(&[
            edge.source.clone(),
            edge.target.clone(),
            edge.kind.clone(),
            edge.line.to_string(),
            edge.status.clone(),
        ]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_escapes_separators_quotes_and_newlines() {
        assert_eq!(csv_escape("plain"), "plain");
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_escape("two\nlines"), "\"two\nlines\"");
    }

    #[test]
    fn markdown_tables_escape_pipes() {
        assert_eq!(escape_markdown("a|b"), "a\\|b");
        let rendered = table(&["A"], vec![vec!["x".to_string()]]);
        assert!(rendered.contains("| A |"));
        assert!(rendered.contains("| x |"));
    }

    #[test]
    fn kinds_and_formats_parse() {
        assert_eq!(
            ExportKind::from_str("time-lapse"),
            Some(ExportKind::TimeLapse)
        );
        assert_eq!(ExportKind::from_str("nope"), None);
        assert_eq!(ExportFormat::from_str("md"), Some(ExportFormat::Markdown));
        assert_eq!(ExportFormat::Json.extension(), "json");
    }
}
