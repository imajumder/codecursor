//! Repository quality rules.
//!
//! Every rule is a deterministic function of indexed data: parsed symbols,
//! resolved imports, the dependency graph and git history. Findings always carry
//! a file path and the line that triggered them, so the UI can jump straight to
//! the code instead of showing an unexplained score.

use std::collections::BTreeMap;

use codecursor_core::{Language, ParseStatus};
use codecursor_graph::DependencyGraph;
use codecursor_language::{ParsedExport, ParsedImport, ParsedSymbol};
use codecursor_resolver::ResolvedImport;
use serde::{Deserialize, Serialize};

/// Severity of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }

    pub fn weight(self) -> i64 {
        match self {
            Severity::Error => 4,
            Severity::Warning => 2,
            Severity::Info => 1,
        }
    }
}

/// A rule exposed to the UI and the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub severity: Severity,
}

/// Every rule CodeCursor evaluates.
pub const RULES: &[RuleDefinition] = &[
    RuleDefinition {
        id: "dependency-cycle",
        name: "Dependency cycles",
        description: "Files that depend on each other transitively; cycles make changes hard to reason about.",
        severity: Severity::Error,
    },
    RuleDefinition {
        id: "unresolved-import",
        name: "Unresolved imports",
        description: "Imports that could not be mapped to a file in the repository.",
        severity: Severity::Warning,
    },
    RuleDefinition {
        id: "parse-error",
        name: "Parse diagnostics",
        description: "Files where the structural analyzer reported syntax errors or unsupported constructs.",
        severity: Severity::Warning,
    },
    RuleDefinition {
        id: "large-file",
        name: "Large files",
        description: "Files above the configured line threshold.",
        severity: Severity::Warning,
    },
    RuleDefinition {
        id: "long-function",
        name: "Long functions",
        description: "Functions and methods above the configured line threshold.",
        severity: Severity::Warning,
    },
    RuleDefinition {
        id: "high-fan-in",
        name: "High fan-in",
        description: "Files imported by many other files; they are expensive to change safely.",
        severity: Severity::Warning,
    },
    RuleDefinition {
        id: "high-fan-out",
        name: "High fan-out",
        description: "Files that import many other files and may be doing too much.",
        severity: Severity::Info,
    },
    RuleDefinition {
        id: "god-object",
        name: "God objects",
        description: "Classes or structs with more members than the configured threshold.",
        severity: Severity::Warning,
    },
    RuleDefinition {
        id: "unused-export",
        name: "Modules without exports",
        description: "Analyzed modules that define symbols but expose nothing.",
        severity: Severity::Info,
    },
    RuleDefinition {
        id: "orphan-file",
        name: "Orphan files",
        description: "Files that neither import nor are imported by other files.",
        severity: Severity::Info,
    },
    RuleDefinition {
        id: "hotspot",
        name: "Change hotspots",
        description: "Files with the most commits; they concentrate risk.",
        severity: Severity::Info,
    },
    RuleDefinition {
        id: "secret-exposure",
        name: "Exposed secrets",
        description: "Credential-like values found in source files; the value itself is never stored.",
        severity: Severity::Warning,
    },
];

/// Thresholds used by the rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualitySettings {
    pub large_file_lines: u32,
    pub long_function_lines: u32,
    pub high_fan_in: u32,
    pub high_fan_out: u32,
    pub god_object_members: u32,
    pub hotspot_commits: u32,
}

impl Default for QualitySettings {
    fn default() -> Self {
        Self {
            large_file_lines: 500,
            long_function_lines: 80,
            high_fan_in: 12,
            high_fan_out: 20,
            god_object_members: 20,
            hotspot_commits: 5,
        }
    }
}

/// Everything the rules may inspect about one file.
pub struct FileFact<'a> {
    pub path: &'a str,
    pub language: Language,
    pub line_count: u32,
    pub parse_status: ParseStatus,
    pub symbols: &'a [ParsedSymbol],
    pub imports: &'a [ParsedImport],
    pub exports: &'a [ParsedExport],
    pub is_test: bool,
    /// Credential-like lines found by the scanner, without their values.
    pub secret_hits: &'a [codecursor_scanner::SecretMatch],
}

/// Input for a quality evaluation.
pub struct QualityInput<'a> {
    pub files: Vec<FileFact<'a>>,
    pub graph: &'a DependencyGraph,
    pub imports: &'a [ResolvedImport],
    pub hot_files: &'a [(String, u32)],
    pub settings: &'a QualitySettings,
}

/// One quality finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub rule_id: String,
    pub severity: String,
    pub path: String,
    pub line: u32,
    pub message: String,
    pub detail: String,
}

/// Counts per rule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualitySummary {
    pub total: u32,
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
    pub by_rule: BTreeMap<String, u32>,
}

/// Result of evaluating every rule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityReport {
    pub findings: Vec<Finding>,
    pub summary: QualitySummary,
    pub score: u32,
    pub rules_evaluated: u32,
}

impl Finding {
    fn new(rule: &RuleDefinition, path: &str, line: u32, message: String, detail: String) -> Self {
        Self {
            rule_id: rule.id.to_string(),
            severity: rule.severity.as_str().to_string(),
            path: path.to_string(),
            line,
            message,
            detail,
        }
    }
}

fn rule(id: &str) -> &'static RuleDefinition {
    RULES
        .iter()
        .find(|rule| rule.id == id)
        .expect("rule id is registered")
}

/// Evaluate every rule once.
pub fn analyze(input: &QualityInput<'_>) -> QualityReport {
    let mut findings: Vec<Finding> = Vec::new();
    let settings = input.settings;

    // Dependency cycles: reported once per cycle with every participating file.
    for cycle in input.graph.cycles() {
        let first = cycle.files.first().cloned().unwrap_or_default();
        let detail = cycle.files.join(" -> ");
        findings.push(Finding::new(
            rule("dependency-cycle"),
            &first,
            1,
            format!("{} files form an import cycle", cycle.size),
            detail,
        ));
    }

    for file in &input.files {
        // Parse diagnostics.
        if file.parse_status != ParseStatus::Ok {
            findings.push(Finding::new(
                rule("parse-error"),
                file.path,
                1,
                format!("file analyzed with status {}", file.parse_status.as_str()),
                "structured analysis may be incomplete for this file".to_string(),
            ));
        }

        // Exposed credentials: only the kind and line are ever recorded.
        for hit in file.secret_hits {
            let mut finding = Finding::new(
                rule("secret-exposure"),
                file.path,
                hit.line,
                format!("possible {} detected", hit.kind),
                "the value was redacted; rotate it and remove it from the file".to_string(),
            );
            if hit.kind == "private key" {
                finding.severity = "error".to_string();
            }
            findings.push(finding);
        }

        // Large files.
        if file.line_count > settings.large_file_lines {
            findings.push(Finding::new(
                rule("large-file"),
                file.path,
                1,
                format!(
                    "{} lines (threshold {})",
                    file.line_count, settings.large_file_lines
                ),
                "consider splitting this file into smaller modules".to_string(),
            ));
        }

        // Long functions and god objects.
        for symbol in file.symbols {
            let length = symbol.line_end.saturating_sub(symbol.line_start) + 1;
            if is_callable(symbol) && length > settings.long_function_lines {
                findings.push(Finding::new(
                    rule("long-function"),
                    file.path,
                    symbol.line_start,
                    format!("{} spans {} lines", symbol.name, length),
                    format!("threshold is {} lines", settings.long_function_lines),
                ));
            }
            if is_container(symbol) {
                let members = file
                    .symbols
                    .iter()
                    .filter(|candidate| candidate.parent.is_some())
                    .filter(|candidate| {
                        candidate.line_start >= symbol.line_start
                            && candidate.line_end <= symbol.line_end
                    })
                    .count() as u32;
                if members > settings.god_object_members {
                    findings.push(Finding::new(
                        rule("god-object"),
                        file.path,
                        symbol.line_start,
                        format!("{} has {} members", symbol.name, members),
                        format!("threshold is {} members", settings.god_object_members),
                    ));
                }
            }
        }

        // Modules without exports.
        let analyzed = !file.symbols.is_empty();
        if analyzed && file.exports.is_empty() && !file.is_test {
            findings.push(Finding::new(
                rule("unused-export"),
                file.path,
                1,
                format!(
                    "{} symbols defined but nothing exported",
                    file.symbols.len()
                ),
                "the module may be unreachable from other modules".to_string(),
            ));
        }

        // Fan-in / fan-out from the resolved graph.
        let fan_in = input.graph.dependents(file.path).len() as u32;
        let fan_out = input.graph.dependencies(file.path).len() as u32;
        if fan_in > settings.high_fan_in {
            findings.push(Finding::new(
                rule("high-fan-in"),
                file.path,
                1,
                format!("{} dependents", fan_in),
                format!("threshold is {} dependents", settings.high_fan_in),
            ));
        }
        if fan_out > settings.high_fan_out {
            findings.push(Finding::new(
                rule("high-fan-out"),
                file.path,
                1,
                format!("{} imports", fan_out),
                format!("threshold is {} imports", settings.high_fan_out),
            ));
        }
        if file.imports.is_empty() && fan_in == 0 && !file.is_test {
            findings.push(Finding::new(
                rule("orphan-file"),
                file.path,
                1,
                "file has no resolved imports and no dependents".to_string(),
                "the file may be unused or reachable only through dynamic loading".to_string(),
            ));
        }
    }

    // Unresolved imports, reported at the import line.
    for import in input.imports {
        if import.status == codecursor_core::ResolutionStatus::Unresolved {
            findings.push(Finding::new(
                rule("unresolved-import"),
                &import.importer,
                import.line,
                format!("cannot resolve {}", import.specifier),
                import.detail.clone(),
            ));
        }
    }

    // Change hotspots.
    for (path, commits) in input.hot_files {
        if *commits >= settings.hotspot_commits {
            findings.push(Finding::new(
                rule("hotspot"),
                path,
                1,
                format!("changed in {} commits", commits),
                format!("threshold is {} commits", settings.hotspot_commits),
            ));
        }
    }

    findings.sort_by(|left, right| {
        left.rule_id
            .cmp(&right.rule_id)
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.line.cmp(&right.line))
    });

    let mut summary = QualitySummary::default();
    for finding in &findings {
        summary.total += 1;
        match finding.severity.as_str() {
            "error" => summary.errors += 1,
            "warning" => summary.warnings += 1,
            _ => summary.infos += 1,
        }
        *summary.by_rule.entry(finding.rule_id.clone()).or_insert(0) += 1;
    }

    let scale = HealthScale::new(
        input.files.len() as u32,
        input
            .files
            .iter()
            .map(|file| u64::from(file.line_count))
            .sum(),
    );

    QualityReport {
        score: health_score(&summary, scale),
        findings,
        summary,
        rules_evaluated: RULES.len() as u32,
    }
}

/// Size of the repository a quality evaluation looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthScale {
    pub files: u32,
    pub lines: u64,
}

impl HealthScale {
    pub fn new(files: u32, lines: u64) -> Self {
        Self { files, lines }
    }
}

/// Weighted defect load: an error weighs four times an information finding.
pub fn weighted_findings(summary: &QualitySummary) -> u32 {
    summary.errors * 4 + summary.warnings * 2 + summary.infos
}

/// Thousands of lines, floored so a handful of files is not divided by nearly zero.
///
/// When the line count is missing, assume two hundred lines per file: the ratio
/// only needs to be stable, not exact.
pub fn kloc(scale: HealthScale) -> f64 {
    let thousands = if scale.lines == 0 {
        scale.files as f64 / 5.0
    } else {
        scale.lines as f64 / 1000.0
    };
    thousands.max(0.2)
}

/// Weighted findings per thousand lines, rounded to one decimal.
pub fn weighted_per_kloc(summary: &QualitySummary, scale: HealthScale) -> f64 {
    (weighted_findings(summary) as f64 / kloc(scale) * 10.0).round() / 10.0
}

/// Deterministic health score between 0 and 100.
///
/// The penalty is a density, not a raw count: weighted findings are divided by the
/// size of the repository and mapped through an exponential decay. Subtracting a
/// fixed penalty per finding scored every repository above a few thousand lines as
/// zero, which told the reader nothing about the code.
pub fn health_score(summary: &QualitySummary, scale: HealthScale) -> u32 {
    // The two thousand line prior keeps small repositories from being judged as
    // strictly as large ones, where a single rule can produce many findings.
    let density = weighted_findings(summary) as f64 / (kloc(scale) + 2.0);
    let score = 100.0 * (-density / 55.0).exp();
    score.round().clamp(0.0, 100.0) as u32
}

/// Letter grade for a health score.
pub fn grade(score: u32) -> &'static str {
    match score {
        90..=100 => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        40..=59 => "E",
        _ => "F",
    }
}

fn is_callable(symbol: &ParsedSymbol) -> bool {
    matches!(
        symbol.kind,
        codecursor_core::SymbolKind::Function | codecursor_core::SymbolKind::Method
    )
}

fn is_container(symbol: &ParsedSymbol) -> bool {
    matches!(
        symbol.kind,
        codecursor_core::SymbolKind::Class
            | codecursor_core::SymbolKind::Struct
            | codecursor_core::SymbolKind::Interface
            | codecursor_core::SymbolKind::Trait
    )
}
