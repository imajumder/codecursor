//! Incident Mode: investigate a stack trace against the repository index.
//!
//! Frames are resolved by exact path or unique path suffix. Every statement in
//! the report is classified:
//!
//! * `FACT` - read directly from the frame or the index (resolution, symbol,
//!   direct dependencies and dependents);
//! * `CORRELATION` - a relevant historical relationship (churn, ownership),
//!   which never establishes a cause;
//! * `HYPOTHESIS` - something to verify (a candidate test, an ambiguous match).
//!
//! Nothing is sent to a model provider here, and a frame without a match stays
//! unresolved with the reason.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::change::{is_test_path, source_stem, test_stem, CandidateTest};
use crate::trace::{parse_stack_trace, TraceFrame};
use crate::{AppError, AppService, OwnershipView, Result};

/// Largest trace accepted (the CLI reads the file, the service caps the text).
pub const MAX_TRACE_BYTES: usize = 1024 * 1024;
/// Frames investigated in detail; each one loads file intelligence.
pub const MAX_INVESTIGATED_FRAMES: usize = 10;
/// Candidate tests listed per frame.
pub const MAX_FRAME_TESTS: usize = 10;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SourceLine {
    pub number: u32,
    pub text: String,
    pub is_frame: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Evidence {
    /// `FACT`, `CORRELATION` or `HYPOTHESIS`.
    pub category: String,
    pub statement: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FrameInvestigation {
    pub frame: TraceFrame,
    /// `resolved`, `ambiguous` or `unresolved`.
    pub status: String,
    pub file: Option<String>,
    /// Files matching the frame path when there was more than one.
    pub candidates: Vec<String>,
    pub symbol: Option<String>,
    pub source: Vec<SourceLine>,
    pub dependencies: Vec<String>,
    pub dependents: Vec<String>,
    pub impact: u32,
    pub owner: Option<String>,
    pub owner_share: Option<f64>,
    pub churn: u32,
    pub candidate_tests: Vec<CandidateTest>,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct IncidentView {
    pub repository: String,
    pub error: Option<String>,
    pub frames: Vec<FrameInvestigation>,
    pub unparsed: Vec<String>,
    pub resolved: usize,
    pub ambiguous: usize,
    pub unresolved: usize,
    pub languages: Vec<String>,
    pub limitations: Vec<String>,
}

fn evidence(category: &str, statement: String) -> Evidence {
    Evidence {
        category: category.to_string(),
        statement,
    }
}

/// Indexed files that match a frame path: exact first, then a unique suffix.
fn resolve_candidates(raw: &str, known: &[String]) -> Vec<String> {
    let mut normalized = raw.replace('\\', "/");
    for prefix in ["webpack:///", "file:///", "file://"] {
        if let Some(rest) = normalized.strip_prefix(prefix) {
            normalized = rest.to_string();
            break;
        }
    }
    normalized = normalized.trim_start_matches("./").to_string();
    // Either side may be the longer one: a CI report writes an absolute path,
    // while a Java frame only carries the file name.
    let mut matches: Vec<String> = known
        .iter()
        .filter(|path| {
            **path == normalized
                || normalized.ends_with(&format!("/{path}"))
                || path.ends_with(&format!("/{normalized}"))
        })
        .cloned()
        .collect();
    matches.sort();
    matches.dedup();
    matches
}

impl AppService {
    /// Parses a trace and investigates each frame against the stored index.
    pub fn investigate(&self, repository_id: i64, text: &str) -> Result<IncidentView> {
        if text.len() > MAX_TRACE_BYTES {
            return Err(AppError::Invalid(format!(
                "stack trace is larger than {MAX_TRACE_BYTES} bytes"
            )));
        }
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let parsed = parse_stack_trace(text);
        let files = self.database().all_files(repository_id)?;
        let known: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
        let edges = self.database().all_edges(repository_id)?;
        let hot = self.database().hot_files(repository_id, 1000)?;
        let churn: BTreeMap<&str, u32> = hot
            .iter()
            .map(|entry| (entry.path.as_str(), entry.commits))
            .collect();
        let owners: BTreeMap<String, (String, f64)> = self
            .ownership(repository_id, 500)
            .map(|view: OwnershipView| {
                view.files
                    .into_iter()
                    .filter_map(|file| {
                        file.top_author
                            .map(|author| (file.path, (author, file.top_share)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut imports_of: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &edges {
            imports_of
                .entry(edge.source.as_str())
                .or_default()
                .insert(edge.target.as_str());
        }

        let mut languages: BTreeSet<String> = BTreeSet::new();
        let mut frames = Vec::new();
        for frame in parsed.frames.iter().take(MAX_INVESTIGATED_FRAMES) {
            languages.insert(frame.language.clone());
            frames.push(self.investigate_frame(
                repository_id,
                frame,
                &known,
                &files,
                &churn,
                &owners,
                &imports_of,
            ));
        }

        let resolved = frames
            .iter()
            .filter(|entry| entry.status == "resolved")
            .count();
        let ambiguous = frames
            .iter()
            .filter(|entry| entry.status == "ambiguous")
            .count();
        let unresolved = frames
            .iter()
            .filter(|entry| entry.status == "unresolved")
            .count();
        Ok(IncidentView {
            repository: repository.name,
            error: parsed.error,
            frames,
            unparsed: parsed.unparsed,
            resolved,
            ambiguous,
            unresolved,
            languages: languages.into_iter().collect(),
            limitations: vec![
                "Only Rust, Python, JavaScript/TypeScript, Java, Go and .NET frame shapes are recognised."
                    .to_string(),
                "A frame is matched by exact path or unique path suffix; several matches are reported as ambiguous."
                    .to_string(),
                "Churn is the stored commit count per file; recent commit messages are not listed yet."
                    .to_string(),
                "Correlations are not causes; hypotheses need a test or a debugger.".to_string(),
            ],
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn investigate_frame(
        &self,
        repository_id: i64,
        frame: &TraceFrame,
        known: &[String],
        files: &[crate::FileRecord],
        churn: &BTreeMap<&str, u32>,
        owners: &BTreeMap<String, (String, f64)>,
        imports_of: &BTreeMap<&str, BTreeSet<&str>>,
    ) -> FrameInvestigation {
        let mut entry = FrameInvestigation {
            frame: frame.clone(),
            status: "unresolved".to_string(),
            file: None,
            candidates: Vec::new(),
            symbol: None,
            source: Vec::new(),
            dependencies: Vec::new(),
            dependents: Vec::new(),
            impact: 0,
            owner: None,
            owner_share: None,
            churn: 0,
            candidate_tests: Vec::new(),
            evidence: Vec::new(),
        };
        let Some(raw) = &frame.path else {
            entry.evidence.push(evidence(
                "FACT",
                "The frame carries no file path, so it cannot be resolved.".to_string(),
            ));
            return entry;
        };
        let candidates = resolve_candidates(raw, known);
        if candidates.len() > 1 {
            entry.status = "ambiguous".to_string();
            entry.candidates = candidates;
            entry.evidence.push(evidence(
                "HYPOTHESIS",
                "Several indexed files share this suffix; the trace may come from a different build."
                    .to_string(),
            ));
            return entry;
        }
        let Some(file) = candidates.into_iter().next() else {
            entry.evidence.push(evidence(
                "FACT",
                format!("No indexed file matches `{raw}`."),
            ));
            return entry;
        };

        entry.status = "resolved".to_string();
        entry.file = Some(file.clone());
        let detail = self.file_detail(repository_id, &file, 2).ok();
        entry.symbol = detail.as_ref().and_then(|detail| {
            frame.line.and_then(|line| {
                detail
                    .symbols
                    .iter()
                    .find(|symbol| symbol.line_start <= line && line <= symbol.line_end)
                    .map(|symbol| symbol.qualified_name.clone())
            })
        });
        let max_lines = frame
            .line
            .map(|line| line as usize + 5)
            .unwrap_or(200)
            .min(100_000);
        if let (Some(line), Ok(content)) = (
            frame.line,
            self.file_source(repository_id, &file, max_lines),
        ) {
            let line = line as usize;
            let start = line.saturating_sub(3).max(1);
            let end = (line + 2).min(content.lines.len());
            for number in start..=end {
                if let Some(text) = content.lines.get(number - 1) {
                    entry.source.push(SourceLine {
                        number: number as u32,
                        text: text.chars().take(240).collect(),
                        is_frame: number == line,
                    });
                }
            }
        }
        if let Some(detail) = &detail {
            entry.dependencies = detail.dependencies.clone();
            entry.dependents = detail.dependents.clone();
            entry.impact = u32::try_from(detail.impact.total_affected).unwrap_or(u32::MAX);
        }
        if let Some((owner, share)) = owners.get(&file) {
            entry.owner = Some(owner.clone());
            entry.owner_share = Some(*share);
        }
        entry.churn = churn.get(file.as_str()).copied().unwrap_or(0);

        for test in files
            .iter()
            .filter(|candidate| is_test_path(&candidate.path))
        {
            if entry.candidate_tests.len() >= MAX_FRAME_TESTS {
                break;
            }
            let imports = imports_of.get(test.path.as_str());
            if imports
                .map(|targets| targets.contains(file.as_str()))
                .unwrap_or(false)
            {
                entry.candidate_tests.push(CandidateTest {
                    path: test.path.clone(),
                    confidence: "PARSED".to_string(),
                    reason: format!("imports `{file}`"),
                });
            } else if test_stem(&test.path) == source_stem(&file) {
                entry.candidate_tests.push(CandidateTest {
                    path: test.path.clone(),
                    confidence: "INFERRED".to_string(),
                    reason: format!("name matches `{file}` (heuristic)"),
                });
            }
        }

        entry.evidence.push(evidence(
            "FACT",
            format!(
                "The frame resolves to `{file}`{}.",
                frame
                    .line
                    .map(|line| format!(" line {line}"))
                    .unwrap_or_default()
            ),
        ));
        if let Some(symbol) = &entry.symbol {
            entry.evidence.push(evidence(
                "FACT",
                format!("The frame line falls inside symbol `{symbol}`."),
            ));
        }
        if !entry.dependents.is_empty() {
            entry.evidence.push(evidence(
                "FACT",
                format!(
                    "{} indexed files import this file directly.",
                    entry.dependents.len()
                ),
            ));
        }
        if !entry.dependencies.is_empty() {
            entry.evidence.push(evidence(
                "FACT",
                format!(
                    "This file imports {} indexed files.",
                    entry.dependencies.len()
                ),
            ));
        }
        if let (Some(owner), Some(share)) = (&entry.owner, entry.owner_share) {
            entry.evidence.push(evidence(
                "CORRELATION",
                format!(
                    "`{owner}` authored {:.0}% of the commits touching this file.",
                    share * 100.0
                ),
            ));
        }
        if entry.churn > 0 {
            entry.evidence.push(evidence(
                "CORRELATION",
                format!("{} stored commits touched this file.", entry.churn),
            ));
        }
        for test in entry.candidate_tests.iter().take(5) {
            entry.evidence.push(evidence(
                "HYPOTHESIS",
                format!(
                    "Candidate test `{}` {}; run it to verify.",
                    test.path, test.reason
                ),
            ));
        }
        entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_exact_and_unique_suffixes_only() {
        let known = vec![
            "src/a.ts".to_string(),
            "src/deep/b.ts".to_string(),
            "other/b.ts".to_string(),
        ];
        assert_eq!(resolve_candidates("src/a.ts", &known), vec!["src/a.ts"]);
        assert_eq!(
            resolve_candidates("C:/ci/work/src/a.ts", &known),
            vec!["src/a.ts"]
        );
        assert_eq!(
            resolve_candidates("deep/b.ts", &known),
            vec!["src/deep/b.ts"]
        );
        let ambiguous = resolve_candidates("b.ts", &known);
        assert_eq!(ambiguous.len(), 2, "two files share the basename");
    }
}
