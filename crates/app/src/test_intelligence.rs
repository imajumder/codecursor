//! Test Intelligence: discover tests in indexed files and map them to source.
//!
//! Supported, explicit subsets:
//! * JavaScript/TypeScript - `describe`, `test` and `it` declarations, with
//!   the framework read from the file's own imports (vitest, jest, mocha);
//! * Python - `class Test*` and `def test_*`, labelled pytest or unittest from
//!   the file's imports;
//! * Rust - `#[test]` and the common async test attributes.
//!
//! A test file maps to source files through stored import edges (`PARSED`) or
//! a unique file-name stem (`INFERRED`). Aggregate coverage never identifies
//! which test covered a line, so no such claim is made. Tests are never run.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::change::{is_test_path, source_stem, test_stem};
use crate::{AppService, CoverageImport, Result};

/// Test files examined per request.
pub const MAX_TEST_FILES: usize = 500;
/// Source lines read per test file.
pub const MAX_LINES: usize = 50_000;
/// Source mappings listed per test file.
pub const MAX_MAPPINGS: usize = 20;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TestCase {
    pub name: String,
    pub line: u32,
    /// `suite` for describe/class blocks, `case` for a test.
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MappedSource {
    pub path: String,
    /// `PARSED` (import edge) or `INFERRED` (naming heuristic).
    pub confidence: String,
    pub reason: String,
}

/// A source symbol a test imports by name.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MappedSymbol {
    pub path: String,
    pub symbol: String,
    pub line: u32,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DiscoveredTest {
    pub path: String,
    pub framework: String,
    pub cases: Vec<TestCase>,
    pub mapped_sources: Vec<MappedSource>,
    pub mapped_symbols: Vec<MappedSymbol>,
    /// Commits touching the test file, and when it last changed.
    pub commits: u32,
    pub last_committed_at: Option<String>,
}

/// Named imports that match a declared symbol of the target file.
fn matching_symbols(names: &[String], symbols: &[(String, u32)]) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    for name in names {
        if let Some((symbol, line)) = symbols.iter().find(|(symbol, _)| symbol == name) {
            found.push((symbol.clone(), *line));
        }
    }
    found
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TestIntelligenceView {
    pub repository: String,
    pub files_examined: usize,
    pub test_files: Vec<DiscoveredTest>,
    pub mapped: usize,
    pub unmapped: usize,
    pub cases: usize,
    pub frameworks: Vec<(String, usize)>,
    /// Newest stored coverage import, if one exists.
    pub coverage: Option<CoverageImport>,
    pub limitations: Vec<String>,
}

/// One test recommended for a set of changed paths.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RankedTest {
    pub path: String,
    /// Deterministic score: 3 per directly imported changed file, 1 for a
    /// unique name match. No percentage is claimed.
    pub score: u32,
    /// `PARSED` or `INFERRED`.
    pub confidence: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TestImpactView {
    pub paths: Vec<String>,
    pub ranked: Vec<RankedTest>,
    /// Coverage context, never a per-test attribution.
    pub coverage_note: Option<String>,
    pub limitations: Vec<String>,
}

fn quoted(text: &str) -> Option<String> {
    let start = text.find(['"', '\'', '`'])?;
    let mark = text[start..].chars().next()?;
    let rest = &text[start + mark.len_utf8()..];
    let end = rest.find(mark)?;
    Some(rest[..end].to_string())
}

/// Jest/Vitest/Mocha-style declarations.
pub fn detect_javascript(lines: &[&str]) -> (String, Vec<TestCase>) {
    let text = lines.join("\n").to_lowercase();
    let framework = if text.contains("vitest") {
        "vitest"
    } else if text.contains("@jest") || text.contains("from \"jest") || text.contains("from 'jest")
    {
        "jest"
    } else if text.contains("mocha") {
        "mocha"
    } else {
        "javascript"
    };
    let mut cases = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        for (marker, kind) in [("describe(", "suite"), ("test(", "case"), ("it(", "case")] {
            if let Some(rest) = trimmed.strip_prefix(marker) {
                if let Some(name) = quoted(rest) {
                    cases.push(TestCase {
                        name,
                        line: index as u32 + 1,
                        kind: kind.to_string(),
                    });
                }
                break;
            }
        }
    }
    (framework.to_string(), cases)
}

/// pytest/unittest declarations.
pub fn detect_python(lines: &[&str]) -> (String, Vec<TestCase>) {
    let text = lines.join("\n");
    let framework = if text.contains("unittest") {
        "unittest"
    } else if text.contains("pytest") {
        "pytest"
    } else {
        "python"
    };
    let mut cases = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("class Test") {
            let name: String = rest
                .chars()
                .take_while(|character| character.is_alphanumeric() || *character == '_')
                .collect();
            cases.push(TestCase {
                name: format!("Test{name}"),
                line: index as u32 + 1,
                kind: "suite".to_string(),
            });
        } else {
            let rest = trimmed
                .strip_prefix("async def test_")
                .or_else(|| trimmed.strip_prefix("def test_"));
            if let Some(rest) = rest {
                let name: String = rest
                    .chars()
                    .take_while(|character| character.is_alphanumeric() || *character == '_')
                    .collect();
                cases.push(TestCase {
                    name: format!("test_{name}"),
                    line: index as u32 + 1,
                    kind: "case".to_string(),
                });
            }
        }
    }
    (framework.to_string(), cases)
}

/// `#[test]` and the common async test attributes.
pub fn detect_rust(lines: &[&str]) -> (String, Vec<TestCase>) {
    let mut cases = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let attribute = trimmed.starts_with("#[test]")
            || trimmed.starts_with("#[tokio::test")
            || trimmed.starts_with("#[async_std::test");
        if !attribute {
            continue;
        }
        for following in lines.iter().skip(index + 1).take(3) {
            let following = following.trim_start();
            let rest = following
                .strip_prefix("async fn ")
                .or_else(|| following.strip_prefix("fn "));
            if let Some(rest) = rest {
                let name: String = rest
                    .chars()
                    .take_while(|character| character.is_alphanumeric() || *character == '_')
                    .collect();
                if !name.is_empty() {
                    cases.push(TestCase {
                        name,
                        line: index as u32 + 1,
                        kind: "case".to_string(),
                    });
                }
                break;
            }
        }
    }
    ("rust-test".to_string(), cases)
}

impl AppService {
    /// Discovers supported tests in the indexed files and maps them to source.
    pub fn test_intelligence(&self, repository_id: i64) -> Result<TestIntelligenceView> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| crate::AppError::RepositoryNotFound(repository_id.to_string()))?;
        let files = self.database().all_files(repository_id)?;
        let edges = self.database().all_edges(repository_id)?;
        let imports = self.database().all_imports(repository_id)?;
        let mut imports_of: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &edges {
            imports_of
                .entry(edge.source.as_str())
                .or_default()
                .insert(edge.target.as_str());
        }
        // Named imports per importer, to map a test to the exact symbols it names.
        let mut named: BTreeMap<&str, Vec<(&str, &[String])>> = BTreeMap::new();
        for import in &imports {
            if let Some(target) = &import.target {
                if !import.imported_names.is_empty() {
                    named
                        .entry(import.path.as_str())
                        .or_default()
                        .push((target.as_str(), &import.imported_names));
                }
            }
        }
        let mut stems: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for file in files.iter().filter(|file| !is_test_path(&file.path)) {
            stems
                .entry(source_stem(&file.path))
                .or_default()
                .push(file.path.as_str());
        }

        let test_paths: Vec<String> = files
            .iter()
            .filter(|file| is_test_path(&file.path))
            .take(MAX_TEST_FILES)
            .map(|file| file.path.clone())
            .collect();
        let stats: BTreeMap<String, codecursor_storage::types::PathCommitStats> = self
            .database()
            .path_commit_stats(repository_id, &test_paths)?
            .into_iter()
            .map(|entry| (entry.path.clone(), entry))
            .collect();

        let mut test_files = Vec::new();
        let mut frameworks: BTreeMap<String, usize> = BTreeMap::new();
        let mut mapped = 0usize;
        let mut unmapped = 0usize;
        let mut cases = 0usize;
        for file in files
            .iter()
            .filter(|file| is_test_path(&file.path))
            .take(MAX_TEST_FILES)
        {
            let Ok(source) = self.file_source(repository_id, &file.path, MAX_LINES) else {
                continue;
            };
            let lines: Vec<&str> = source.lines.iter().map(String::as_str).collect();
            let (framework, found) = match file.language.as_str() {
                "typescript" | "tsx" | "javascript" | "jsx" => detect_javascript(&lines),
                "python" => detect_python(&lines),
                "rust" => detect_rust(&lines),
                _ => continue,
            };
            *frameworks.entry(framework.clone()).or_insert(0) += 1;
            cases += found.len();

            let mut mapped_sources = Vec::new();
            if let Some(targets) = imports_of.get(file.path.as_str()) {
                for target in targets {
                    if is_test_path(target) {
                        continue;
                    }
                    mapped_sources.push(MappedSource {
                        path: target.to_string(),
                        confidence: "PARSED".to_string(),
                        reason: format!("imports `{target}`"),
                    });
                    if mapped_sources.len() >= MAX_MAPPINGS {
                        break;
                    }
                }
            }
            if mapped_sources.is_empty() {
                if let Some(candidates) = stems.get(&test_stem(&file.path)) {
                    if candidates.len() == 1 {
                        mapped_sources.push(MappedSource {
                            path: candidates[0].to_string(),
                            confidence: "INFERRED".to_string(),
                            reason: format!("name matches `{}` (heuristic)", candidates[0]),
                        });
                    }
                }
            }
            let mut mapped_symbols: Vec<MappedSymbol> = Vec::new();
            let mut seen_symbols: BTreeSet<(String, String)> = BTreeSet::new();
            if let Some(entries) = named.get(file.path.as_str()) {
                for (target, names) in entries {
                    if is_test_path(target) {
                        continue;
                    }
                    let Ok(Some(source_file)) = self.database().file_by_path(repository_id, target)
                    else {
                        continue;
                    };
                    let Ok(symbols) = self.database().symbols_for_file(source_file.id) else {
                        continue;
                    };
                    let lookup: Vec<(String, u32)> = symbols
                        .iter()
                        .map(|symbol| (symbol.name.clone(), symbol.line_start))
                        .collect();
                    for (symbol, line) in matching_symbols(names, &lookup) {
                        if seen_symbols.insert((target.to_string(), symbol.clone())) {
                            mapped_symbols.push(MappedSymbol {
                                path: target.to_string(),
                                symbol,
                                line,
                                confidence: "PARSED".to_string(),
                            });
                        }
                    }
                    if mapped_symbols.len() >= MAX_MAPPINGS {
                        break;
                    }
                }
            }
            if mapped_sources.is_empty() {
                unmapped += 1;
            } else {
                mapped += 1;
            }
            let stat = stats.get(&file.path);
            test_files.push(DiscoveredTest {
                path: file.path.clone(),
                framework,
                cases: found,
                mapped_sources,
                mapped_symbols,
                commits: stat.map(|entry| entry.commits).unwrap_or(0),
                last_committed_at: stat.and_then(|entry| entry.last_committed_at.clone()),
            });
        }

        let coverage = self
            .database()
            .coverage_imports(repository_id, 1)?
            .into_iter()
            .next();
        Ok(TestIntelligenceView {
            repository: repository.name,
            files_examined: files.len(),
            test_files,
            mapped,
            unmapped,
            cases,
            frameworks: frameworks.into_iter().collect(),
            coverage,
            limitations: vec![
                "Only Jest/Vitest/Mocha-style declarations, pytest/unittest and Rust test attributes are recognised."
                    .to_string(),
                "Mappings are file-level: a test importing a module does not prove it exercises every function there."
                    .to_string(),
                "Aggregate LCOV/Cobertura coverage cannot identify which individual test covered a line."
                    .to_string(),
                "Tests are never executed by the indexer or by this analysis.".to_string(),
            ],
        })
    }
}

impl AppService {
    /// Ranks test files for a set of changed paths. Direct imports score
    /// highest, then a unique name match; the reasons are always returned.
    pub fn test_impact(&self, repository_id: i64, paths: &[String]) -> Result<TestImpactView> {
        let files = self.database().all_files(repository_id)?;
        let edges = self.database().all_edges(repository_id)?;
        let mut imports_of: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &edges {
            imports_of
                .entry(edge.source.as_str())
                .or_default()
                .insert(edge.target.as_str());
        }
        let wanted: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
        let mut ranked = Vec::new();
        for test in files.iter().filter(|file| is_test_path(&file.path)) {
            let mut score = 0u32;
            let mut reasons = Vec::new();
            if let Some(targets) = imports_of.get(test.path.as_str()) {
                for target in targets {
                    if wanted.contains(target) {
                        score += 3;
                        reasons.push(format!("imports changed file `{target}`"));
                    }
                }
            }
            if score == 0 {
                let stem = test_stem(&test.path);
                if !stem.is_empty() {
                    if let Some(changed) = paths.iter().find(|path| source_stem(path) == stem) {
                        score += 1;
                        reasons.push(format!("name matches `{changed}` (heuristic)"));
                    }
                }
            }
            if score > 0 {
                let confidence = if reasons.iter().any(|reason| reason.starts_with("imports")) {
                    "PARSED"
                } else {
                    "INFERRED"
                };
                ranked.push(RankedTest {
                    path: test.path.clone(),
                    score,
                    confidence: confidence.to_string(),
                    reasons,
                });
            }
        }
        ranked.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| left.path.cmp(&right.path))
        });
        ranked.truncate(MAX_TEST_FILES);
        let coverage_note = self
            .database()
            .coverage_imports(repository_id, 1)?
            .into_iter()
            .next()
            .map(|entry| {
                format!(
                    "Latest coverage import #{} ({}) from {}: aggregate coverage cannot identify which test covered a line.",
                    entry.id,
                    entry.format,
                    entry.revision.as_deref().unwrap_or("unknown revision")
                )
            });
        Ok(TestImpactView {
            paths: paths.to_vec(),
            ranked,
            coverage_note,
            limitations: vec![
                "Ranking uses direct import edges and a naming heuristic only; no test is guaranteed to fail."
                    .to_string(),
                "Aggregate LCOV/Cobertura reports cannot attribute a covered line to one test.".to_string(),
                "Tests are never executed by this analysis.".to_string(),
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_javascript_tests_and_framework() {
        let lines = [
            "import { describe, it } from \"vitest\";",
            "describe(\"auth\", () => {",
            "  it(\"rejects a bad token\", () => {});",
            "  test('accepts a good token', () => {});",
            "});",
        ];
        let (framework, cases) = detect_javascript(&lines);
        assert_eq!(framework, "vitest");
        assert_eq!(cases.len(), 3);
        assert_eq!(cases[0].name, "auth");
        assert_eq!(cases[0].kind, "suite");
        assert_eq!(cases[1].name, "rejects a bad token");
        assert_eq!(cases[2].line, 4);
    }

    #[test]
    fn detects_python_tests_and_framework() {
        let lines = [
            "import pytest",
            "class TestParser:",
            "    def test_reads(self):",
            "        pass",
            "async def test_writes():",
            "    pass",
        ];
        let (framework, cases) = detect_python(&lines);
        assert_eq!(framework, "pytest");
        assert_eq!(cases.len(), 3);
        assert_eq!(cases[0].name, "TestParser");
        assert_eq!(cases[0].kind, "suite");
        assert_eq!(cases[1].name, "test_reads");
        assert_eq!(cases[2].name, "test_writes");
    }

    #[test]
    fn detects_rust_test_attributes() {
        let lines = [
            "mod tests {",
            "    #[test]",
            "    fn it_works() {",
            "        assert!(true);",
            "    }",
            "    #[tokio::test]",
            "    async fn it_awaits() {}",
            "}",
        ];
        let (framework, cases) = detect_rust(&lines);
        assert_eq!(framework, "rust-test");
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].name, "it_works");
        assert_eq!(cases[1].name, "it_awaits");
    }

    #[test]
    fn imported_names_map_to_symbols() {
        let symbols = vec![("login".to_string(), 10), ("logout".to_string(), 30)];
        let matched = matching_symbols(&["login".to_string(), "missing".to_string()], &symbols);
        assert_eq!(matched, vec![("login".to_string(), 10)]);
    }

    #[test]
    fn ordinary_code_is_not_a_test() {
        let lines = [
            "function it() {}",
            "def testify(): pass",
            "fn testable() {}",
        ];
        assert!(detect_javascript(&lines).1.is_empty());
        assert!(detect_python(&lines).1.is_empty());
        assert!(detect_rust(&lines).1.is_empty());
    }
}
