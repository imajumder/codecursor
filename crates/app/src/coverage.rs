//! Coverage report import: LCOV and Cobertura XML.
//!
//! Reports are untrusted input. Parsing is bounded, validates structure and
//! never executes anything. Paths are kept as the report wrote them until
//! [`CoverageReport::remap`] matches them onto indexed repository paths.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use codecursor_storage::types::{NewCoverageFile, NewCoverageImport};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{AppError, AppService, CoverageFileRecord, CoverageImport, Result};

/// Entries accepted from one report before it is rejected as unbounded.
pub const MAX_COVERAGE_ENTRIES: usize = 2_000_000;
/// Largest report file the service will read.
pub const MAX_COVERAGE_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CoverageError {
    #[error("unsupported coverage format; expected LCOV or Cobertura XML")]
    Unsupported,
    #[error("invalid LCOV record at line {line}: {message}")]
    Lcov { line: usize, message: String },
    #[error("invalid Cobertura XML: {0}")]
    Xml(String),
    #[error("coverage report is too large")]
    TooLarge,
}

/// Which report syntax was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageFormat {
    Lcov,
    Cobertura,
}

impl CoverageFormat {
    /// Detects the format from the extension first, then from the content.
    pub fn detect(path: &str, text: &str) -> Option<Self> {
        let lower = path.to_lowercase();
        if lower.ends_with(".xml") {
            return Some(CoverageFormat::Cobertura);
        }
        if lower.ends_with(".lcov") || lower.ends_with(".info") {
            return Some(CoverageFormat::Lcov);
        }
        let head = text.trim_start();
        if head.starts_with('<') {
            Some(CoverageFormat::Cobertura)
        } else if head.starts_with("TN:") || head.starts_with("SF:") {
            Some(CoverageFormat::Lcov)
        } else {
            None
        }
    }
}

/// Line coverage of one file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FileCoverage {
    /// Indexed (or original) identity.
    pub path: String,
    /// Paths as written in the report(s) merged into this record.
    pub report_paths: Vec<String>,
    pub lines_total: u32,
    pub lines_hit: u32,
    pub hit_lines: Vec<u32>,
    pub missed_lines: Vec<u32>,
}

/// Aggregated coverage of a report.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CoverageReport {
    pub format: String,
    pub files: Vec<FileCoverage>,
    pub lines_total: u32,
    pub lines_hit: u32,
    /// Files whose report path was mapped onto an indexed path.
    pub remapped: usize,
    /// Report paths with no indexed match; kept unchanged.
    pub unmatched: Vec<String>,
    /// Report paths matching several indexed files; kept unchanged, never
    /// assigned to an arbitrary candidate.
    pub ambiguous: Vec<String>,
}

impl CoverageReport {
    /// Hit lines over total lines, in `[0, 1]`; 0 when nothing was recorded.
    pub fn rate(&self) -> f64 {
        if self.lines_total == 0 {
            0.0
        } else {
            f64::from(self.lines_hit) / f64::from(self.lines_total)
        }
    }

    pub fn file(&self, path: &str) -> Option<&FileCoverage> {
        self.files.iter().find(|file| file.path == path)
    }

    /// Rewrites report paths onto indexed repository paths by suffix match
    /// (absolute CI paths become repository-relative), merging records that
    /// end up on the same file. An exact path always wins; when several
    /// indexed files match a path equally well it is reported as ambiguous and
    /// left unchanged instead of being assigned to an arbitrary candidate.
    pub fn remap(&mut self, known: &[String]) {
        let mut merged: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
        let mut origins: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut remapped = 0usize;
        let mut unmatched = Vec::new();
        let mut ambiguous = Vec::new();
        for file in &self.files {
            let normalized = file.path.replace('\\', "/");
            let resolved = if known.contains(&normalized) {
                remapped += 1;
                normalized
            } else {
                let mut matches: Vec<&String> = known
                    .iter()
                    .filter(|candidate| normalized.ends_with(&format!("/{candidate}")))
                    .collect();
                matches.sort();
                matches.dedup();
                match matches.len() {
                    0 => {
                        unmatched.push(normalized.clone());
                        normalized
                    }
                    1 => {
                        remapped += 1;
                        matches[0].clone()
                    }
                    _ => {
                        ambiguous.push(normalized.clone());
                        normalized
                    }
                }
            };
            let origins = origins.entry(resolved.clone()).or_default();
            origins.insert(file.path.clone());
            for path in &file.report_paths {
                origins.insert(path.clone());
            }
            let entry = merged.entry(resolved).or_default();
            for line in &file.hit_lines {
                entry.insert(*line, 1);
            }
            for line in &file.missed_lines {
                entry.entry(*line).or_insert(0);
            }
        }
        let mut report = build_report(&self.format, merged);
        for file in &mut report.files {
            if let Some(paths) = origins.get(&file.path) {
                file.report_paths = paths.iter().cloned().collect();
            }
        }
        report.remapped = remapped;
        report.unmatched = unmatched;
        report.ambiguous = ambiguous;
        *self = report;
    }
}

fn build_report(format: &str, records: BTreeMap<String, BTreeMap<u32, u64>>) -> CoverageReport {
    let mut files = Vec::with_capacity(records.len());
    let mut lines_total = 0u32;
    let mut lines_hit = 0u32;
    for (path, lines) in records {
        if lines.is_empty() {
            continue;
        }
        let hit_lines: Vec<u32> = lines
            .iter()
            .filter(|(_, hits)| **hits > 0)
            .map(|(line, _)| *line)
            .collect();
        let missed_lines: Vec<u32> = lines
            .iter()
            .filter(|(_, hits)| **hits == 0)
            .map(|(line, _)| *line)
            .collect();
        lines_total += lines.len() as u32;
        lines_hit += hit_lines.len() as u32;
        files.push(FileCoverage {
            path: path.clone(),
            report_paths: vec![path],
            lines_total: lines.len() as u32,
            lines_hit: hit_lines.len() as u32,
            hit_lines,
            missed_lines,
        });
    }
    CoverageReport {
        format: format.to_string(),
        files,
        lines_total,
        lines_hit,
        remapped: 0,
        unmatched: Vec::new(),
        ambiguous: Vec::new(),
    }
}

fn normalize_report_path(path: &str) -> String {
    let trimmed = path.trim().replace('\\', "/");
    trimmed.strip_prefix("./").unwrap_or(&trimmed).to_string()
}

fn add_line(
    records: &mut BTreeMap<String, BTreeMap<u32, u64>>,
    path: &str,
    line: u32,
    hits: u64,
    entries: &mut usize,
) -> Result<(), CoverageError> {
    if line == 0 {
        return Err(CoverageError::Xml("line numbers start at 1".to_string()));
    }
    *entries += 1;
    if *entries > MAX_COVERAGE_ENTRIES {
        return Err(CoverageError::TooLarge);
    }
    let entry = records
        .entry(path.to_string())
        .or_default()
        .entry(line)
        .or_insert(0);
    *entry = (*entry).max(hits);
    Ok(())
}

/// Parses an LCOV tracefile. Only `SF:` and `DA:` records are read; every other
/// LCOV record is ignored, but a `DA:` outside a source file is an error.
pub fn parse_lcov(text: &str) -> Result<CoverageReport, CoverageError> {
    let mut records: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut entries = 0usize;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if let Some(path) = line.strip_prefix("SF:") {
            let path = normalize_report_path(path);
            if path.is_empty() {
                return Err(CoverageError::Lcov {
                    line: index + 1,
                    message: "empty source file path".to_string(),
                });
            }
            current = Some(path);
        } else if let Some(data) = line.strip_prefix("DA:") {
            let path = current.clone().ok_or_else(|| CoverageError::Lcov {
                line: index + 1,
                message: "DA record before any SF record".to_string(),
            })?;
            let mut parts = data.split(',');
            let number = parts.next().ok_or_else(|| CoverageError::Lcov {
                line: index + 1,
                message: "missing line number".to_string(),
            })?;
            let hits = parts.next().ok_or_else(|| CoverageError::Lcov {
                line: index + 1,
                message: "missing hit count".to_string(),
            })?;
            let number: u32 = number.trim().parse().map_err(|_| CoverageError::Lcov {
                line: index + 1,
                message: format!("invalid line number `{number}`"),
            })?;
            let hits: u64 = hits.trim().parse().map_err(|_| CoverageError::Lcov {
                line: index + 1,
                message: format!("invalid hit count `{hits}`"),
            })?;
            entries += 1;
            if entries > MAX_COVERAGE_ENTRIES {
                return Err(CoverageError::TooLarge);
            }
            let entry = records.entry(path).or_default().entry(number).or_insert(0);
            *entry = (*entry).max(hits);
        } else if line == "end_of_record" {
            current = None;
        }
    }
    Ok(build_report("lcov", records))
}

struct XmlTag {
    name: String,
    attributes: Vec<(String, String)>,
    closing: bool,
}

fn attribute<'a>(tag: &'a XmlTag, name: &str) -> Option<&'a str> {
    tag.attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn xml_error(message: impl Into<String>) -> CoverageError {
    CoverageError::Xml(message.into())
}

/// Minimal, validating XML scanner: balanced tags, quoted attributes, comments,
/// declarations and CDATA. It accepts the subset Cobertura reports use and
/// rejects malformed input instead of guessing.
fn scan_xml(text: &str) -> Result<Vec<XmlTag>, CoverageError> {
    let bytes = text.as_bytes();
    let mut tags = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some(open) = text[index..].find('<') else {
            break;
        };
        index += open;
        if text[index..].starts_with("<!--") {
            let end = text[index + 4..]
                .find("-->")
                .ok_or_else(|| xml_error("unterminated comment"))?;
            index += 4 + end + 3;
            continue;
        }
        if text[index..].starts_with("<![CDATA[") {
            let end = text[index + 9..]
                .find("]]>")
                .ok_or_else(|| xml_error("unterminated CDATA section"))?;
            index += 9 + end + 3;
            continue;
        }
        if text[index..].starts_with("<?") {
            let end = text[index..]
                .find("?>")
                .ok_or_else(|| xml_error("unterminated XML declaration"))?;
            index += end + 2;
            continue;
        }
        if text[index..].starts_with("<!") {
            let end = text[index..]
                .find('>')
                .ok_or_else(|| xml_error("unterminated declaration"))?;
            index += end + 1;
            continue;
        }

        let mut end = index + 1;
        let mut quote: Option<u8> = None;
        while end < bytes.len() {
            let byte = bytes[end];
            match quote {
                Some(mark) => {
                    if byte == mark {
                        quote = None;
                    }
                }
                None => {
                    if byte == b'"' || byte == b'\'' {
                        quote = Some(byte);
                    } else if byte == b'>' {
                        break;
                    }
                }
            }
            end += 1;
        }
        if end >= bytes.len() {
            return Err(xml_error("unterminated tag"));
        }
        let raw = text[index + 1..end].trim();
        index = end + 1;

        if let Some(rest) = raw.strip_prefix('/') {
            let name = rest.trim().to_string();
            match stack.pop() {
                Some(expected) if expected == name => {}
                Some(expected) => {
                    return Err(xml_error(format!(
                        "unexpected closing tag </{name}>, expected </{expected}>"
                    )))
                }
                None => return Err(xml_error(format!("unexpected closing tag </{name}>"))),
            }
            tags.push(XmlTag {
                name,
                attributes: Vec::new(),
                closing: true,
            });
            continue;
        }

        let self_closing = raw.ends_with('/');
        let body = if self_closing {
            raw[..raw.len() - 1].trim()
        } else {
            raw
        };
        let name_end = body
            .char_indices()
            .find(|(_, character)| character.is_whitespace())
            .map(|(offset, _)| offset)
            .unwrap_or(body.len());
        if name_end == 0 {
            return Err(xml_error("empty tag name"));
        }
        let name = body[..name_end].to_string();
        let attributes = parse_attributes(&body[name_end..])?;
        if !self_closing {
            stack.push(name.clone());
        }
        tags.push(XmlTag {
            name,
            attributes,
            closing: false,
        });
    }
    if let Some(unclosed) = stack.pop() {
        return Err(xml_error(format!("unclosed <{unclosed}>")));
    }
    Ok(tags)
}

fn parse_attributes(input: &str) -> Result<Vec<(String, String)>, CoverageError> {
    let bytes = input.as_bytes();
    let mut attributes = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let name_start = index;
        while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'=' {
            index += 1;
        }
        let name = &input[name_start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            return Err(xml_error(format!("attribute `{name}` has no value")));
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            return Err(xml_error(format!("attribute `{name}` has no value")));
        }
        let mark = bytes[index];
        if mark != b'"' && mark != b'\'' {
            return Err(xml_error(format!("attribute `{name}` is not quoted")));
        }
        index += 1;
        let value_start = index;
        while index < bytes.len() && bytes[index] != mark {
            index += 1;
        }
        if index >= bytes.len() {
            return Err(xml_error(format!("unterminated value of `{name}`")));
        }
        let value = decode_entities(&input[value_start..index])?;
        attributes.push((name.to_string(), value));
        index += 1;
    }
    Ok(attributes)
}

fn decode_entities(value: &str) -> Result<String, CoverageError> {
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        let end = rest[start..]
            .find(';')
            .ok_or_else(|| xml_error("unterminated entity"))?;
        let entity = &rest[start + 1..start + end];
        let decoded = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| xml_error(format!("invalid entity &{entity};")))?
            }
            _ if entity.starts_with('#') => entity[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| xml_error(format!("invalid entity &{entity};")))?,
            _ => return Err(xml_error(format!("unknown entity &{entity};"))),
        };
        output.push(decoded);
        rest = &rest[start + end + 1..];
    }
    output.push_str(rest);
    Ok(output)
}

/// Parses a Cobertura XML report. Only `<class filename>` and its `<line>`
/// elements contribute coverage; everything else is validated and ignored.
pub fn parse_cobertura(text: &str) -> Result<CoverageReport, CoverageError> {
    let tags = scan_xml(text)?;
    if !tags
        .iter()
        .any(|tag| tag.name == "coverage" && !tag.closing)
    {
        return Err(xml_error("no <coverage> root element"));
    }
    let mut records: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut entries = 0usize;
    for tag in &tags {
        if tag.closing {
            if tag.name == "class" {
                current = None;
            }
            continue;
        }
        if tag.name == "class" {
            let filename = attribute(tag, "filename")
                .ok_or_else(|| xml_error("<class> without a filename"))?;
            if filename.trim().is_empty() {
                return Err(xml_error("<class> with an empty filename"));
            }
            current = Some(normalize_report_path(filename));
        } else if tag.name == "line" {
            if let Some(path) = &current {
                let number =
                    attribute(tag, "number").ok_or_else(|| xml_error("<line> without a number"))?;
                let number: u32 = number
                    .parse()
                    .map_err(|_| xml_error(format!("invalid line number `{number}`")))?;
                let raw_hits = attribute(tag, "hits").unwrap_or("0");
                let hits: f64 = raw_hits
                    .parse()
                    .map_err(|_| xml_error(format!("invalid hit count `{raw_hits}`")))?;
                let hits = if hits > 0.0 { hits.max(1.0) as u64 } else { 0 };
                add_line(&mut records, path, number, hits, &mut entries)?;
            }
        }
    }
    Ok(build_report("cobertura", records))
}

/// A stored coverage import with its file records and remapping diagnostics.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CoverageImportView {
    pub import: CoverageImport,
    pub files: Vec<CoverageFileRecord>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FileCoverageDelta {
    pub path: String,
    pub base_hit: u32,
    pub head_hit: u32,
    pub base_total: u32,
    pub head_total: u32,
    pub gained: u32,
    pub lost: u32,
}

/// Two stored imports compared line by line.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CoverageComparison {
    pub base: CoverageImport,
    pub head: CoverageImport,
    pub lines_gained: u32,
    pub lines_lost: u32,
    pub unchanged: u32,
    pub files: Vec<FileCoverageDelta>,
    pub new_files: Vec<String>,
    pub removed_files: Vec<String>,
}

fn fingerprint(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn read_coverage_file(path: &Path) -> Result<String> {
    let metadata = std::fs::metadata(path)?;
    if metadata.len() > MAX_COVERAGE_BYTES {
        return Err(AppError::Invalid(CoverageError::TooLarge.to_string()));
    }
    Ok(std::fs::read_to_string(path)?)
}

impl AppService {
    /// Parses a report and remaps its paths onto the indexed paths.
    fn parse_coverage_text(
        &self,
        repository_id: i64,
        label: &str,
        text: &str,
    ) -> Result<CoverageReport> {
        let format = CoverageFormat::detect(label, text)
            .ok_or_else(|| AppError::Invalid(CoverageError::Unsupported.to_string()))?;
        let mut report = match format {
            CoverageFormat::Lcov => parse_lcov(text),
            CoverageFormat::Cobertura => parse_cobertura(text),
        }
        .map_err(|error| AppError::Invalid(error.to_string()))?;
        let known: Vec<String> = self
            .database()
            .all_files(repository_id)?
            .into_iter()
            .map(|file| file.path)
            .collect();
        report.remap(&known);
        Ok(report)
    }

    /// Reads, validates and remaps a coverage report onto the indexed paths.
    ///
    /// The file is capped at [`MAX_COVERAGE_BYTES`]; a report that cannot be
    /// parsed is rejected with the line or XML reason, never partially used.
    pub fn import_coverage(&self, repository_id: i64, path: &Path) -> Result<CoverageReport> {
        let text = read_coverage_file(path)?;
        self.parse_coverage_text(repository_id, &path.to_string_lossy(), &text)
    }

    /// Imports a report and persists it with its file and line records,
    /// associated with the repository and its current Git revision when one is
    /// available. Reports from different runs are never merged.
    pub fn store_coverage(&self, repository_id: i64, path: &Path) -> Result<CoverageImportView> {
        let text = read_coverage_file(path)?;
        let report = self.parse_coverage_text(repository_id, &path.to_string_lossy(), &text)?;
        let revision = self
            .database()
            .repository(repository_id)?
            .and_then(|repository| {
                codecursor_gitintel::resolve_revision(
                    std::path::Path::new(&repository.root),
                    "HEAD",
                )
                .ok()
            });
        let ambiguous: BTreeSet<&str> = report.ambiguous.iter().map(String::as_str).collect();
        let unmatched: BTreeSet<&str> = report.unmatched.iter().map(String::as_str).collect();
        let files: Vec<NewCoverageFile> = report
            .files
            .iter()
            .map(|file| {
                let status = if ambiguous.contains(file.path.as_str()) {
                    "ambiguous"
                } else if unmatched.contains(file.path.as_str()) {
                    "unmatched"
                } else {
                    "mapped"
                };
                let mut lines: Vec<(u32, u64)> =
                    file.hit_lines.iter().map(|line| (*line, 1)).collect();
                lines.extend(file.missed_lines.iter().map(|line| (*line, 0)));
                lines.sort();
                NewCoverageFile {
                    path: file.path.clone(),
                    report_path: file.report_paths.join(", "),
                    remap_status: status.to_string(),
                    lines_total: file.lines_total,
                    lines_hit: file.lines_hit,
                    lines,
                }
            })
            .collect();
        let diagnostics: Vec<String> = report
            .ambiguous
            .iter()
            .map(|path| format!("ambiguous: {path}"))
            .chain(
                report
                    .unmatched
                    .iter()
                    .map(|path| format!("unmatched: {path}")),
            )
            .collect();
        let input = NewCoverageImport {
            format: report.format.clone(),
            fingerprint: fingerprint(&text),
            revision,
            source_path: path.to_string_lossy().to_string(),
            file_count: report.files.len() as u32,
            lines_total: report.lines_total,
            lines_hit: report.lines_hit,
            diagnostics_json: serde_json::to_string(&diagnostics)
                .unwrap_or_else(|_| "[]".to_string()),
            files,
        };
        let id = self
            .database()
            .store_coverage_import(repository_id, &input)?;
        let import = self.database().coverage_import(id)?.ok_or_else(|| {
            AppError::Invalid("the stored coverage import disappeared".to_string())
        })?;
        let files = self.database().coverage_files(id)?;
        Ok(CoverageImportView {
            import,
            files,
            diagnostics,
        })
    }

    /// Stored coverage imports of a repository, newest first.
    pub fn coverage_imports(&self, repository_id: i64) -> Result<Vec<CoverageImport>> {
        Ok(self.database().coverage_imports(repository_id, 100)?)
    }

    /// The newest stored import, if any.
    pub fn latest_coverage(&self, repository_id: i64) -> Result<Option<CoverageImport>> {
        Ok(self
            .database()
            .coverage_imports(repository_id, 1)?
            .into_iter()
            .next())
    }

    /// Compares two stored imports of the same repository line by line.
    pub fn compare_coverage(
        &self,
        repository_id: i64,
        base_id: i64,
        head_id: i64,
    ) -> Result<CoverageComparison> {
        let base = self
            .database()
            .coverage_import(base_id)?
            .ok_or_else(|| AppError::Invalid(format!("no coverage import {base_id}")))?;
        let head = self
            .database()
            .coverage_import(head_id)?
            .ok_or_else(|| AppError::Invalid(format!("no coverage import {head_id}")))?;
        if base.repository_id != repository_id || head.repository_id != repository_id {
            return Err(AppError::Invalid(
                "both coverage imports must belong to this repository".to_string(),
            ));
        }
        let base_files = self.database().coverage_files(base_id)?;
        let head_files = self.database().coverage_files(head_id)?;
        let mut base_hit: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
        for record in self.database().coverage_lines(base_id, 2_000_000)? {
            if record.hits > 0 {
                base_hit
                    .entry(record.file_path)
                    .or_default()
                    .insert(record.line);
            }
        }
        let mut head_hit: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
        for record in self.database().coverage_lines(head_id, 2_000_000)? {
            if record.hits > 0 {
                head_hit
                    .entry(record.file_path)
                    .or_default()
                    .insert(record.line);
            }
        }
        let base_totals: BTreeMap<&str, u32> = base_files
            .iter()
            .map(|file| (file.path.as_str(), file.lines_total))
            .collect();
        let head_totals: BTreeMap<&str, u32> = head_files
            .iter()
            .map(|file| (file.path.as_str(), file.lines_total))
            .collect();
        let mut paths: BTreeSet<&str> = BTreeSet::new();
        paths.extend(base_totals.keys().copied());
        paths.extend(head_totals.keys().copied());
        paths.extend(base_hit.keys().map(String::as_str));
        paths.extend(head_hit.keys().map(String::as_str));
        let empty: BTreeSet<u32> = BTreeSet::new();
        let mut files = Vec::new();
        let mut lines_gained = 0u32;
        let mut lines_lost = 0u32;
        let mut unchanged = 0u32;
        for path in paths {
            let before = base_hit.get(path).unwrap_or(&empty);
            let after = head_hit.get(path).unwrap_or(&empty);
            let gained = after.difference(before).count() as u32;
            let lost = before.difference(after).count() as u32;
            lines_gained += gained;
            lines_lost += lost;
            if gained == 0 && lost == 0 {
                unchanged += 1;
            }
            if gained > 0 || lost > 0 {
                files.push(FileCoverageDelta {
                    path: path.to_string(),
                    base_hit: before.len() as u32,
                    head_hit: after.len() as u32,
                    base_total: base_totals.get(path).copied().unwrap_or(0),
                    head_total: head_totals.get(path).copied().unwrap_or(0),
                    gained,
                    lost,
                });
            }
        }
        files.sort_by(|left, right| {
            right
                .lost
                .cmp(&left.lost)
                .then_with(|| right.gained.cmp(&left.gained))
                .then_with(|| left.path.cmp(&right.path))
        });
        let new_files: Vec<String> = head_totals
            .keys()
            .filter(|path| !base_totals.contains_key(*path))
            .map(|path| path.to_string())
            .collect();
        let removed_files: Vec<String> = base_totals
            .keys()
            .filter(|path| !head_totals.contains_key(*path))
            .map(|path| path.to_string())
            .collect();
        Ok(CoverageComparison {
            base,
            head,
            lines_gained,
            lines_lost,
            unchanged,
            files,
            new_files,
            removed_files,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LCOV: &str = "TN:\nSF:src/a.ts\nDA:1,1\nDA:2,0\nDA:3,2\nend_of_record\nSF:src/b.ts\nDA:1,0\nend_of_record\n";

    #[test]
    fn parses_lcov_line_coverage() {
        let report = parse_lcov(LCOV).expect("lcov");
        assert_eq!(report.format, "lcov");
        assert_eq!(report.files.len(), 2);
        assert_eq!(report.lines_total, 4);
        assert_eq!(report.lines_hit, 2);
        let a = report.file("src/a.ts").expect("a");
        assert_eq!(a.hit_lines, vec![1, 3]);
        assert_eq!(a.missed_lines, vec![2]);
        assert!((report.rate() - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn rejects_a_line_record_outside_a_source_file() {
        let error = parse_lcov("DA:1,1\n").expect_err("invalid");
        assert!(matches!(error, CoverageError::Lcov { line: 1, .. }));
    }

    const COBERTURA: &str = r#"<?xml version="1.0" ?>
<coverage line-rate="0.5">
  <packages>
    <package name="src">
      <classes>
        <class filename="src/a.ts" line-rate="0.5">
          <lines>
            <line number="1" hits="1"/>
            <line number="2" hits="0"/>
          </lines>
        </class>
        <class filename="src/b.ts">
          <lines><line number="4" hits="2.0"/></lines>
        </class>
      </classes>
    </package>
  </packages>
</coverage>"#;

    #[test]
    fn parses_cobertura_classes_and_lines() {
        let report = parse_cobertura(COBERTURA).expect("cobertura");
        assert_eq!(report.format, "cobertura");
        assert_eq!(report.files.len(), 2);
        assert_eq!(report.file("src/a.ts").expect("a").hit_lines, vec![1]);
        assert_eq!(report.file("src/b.ts").expect("b").hit_lines, vec![4]);
    }

    #[test]
    fn rejects_malformed_xml() {
        let error =
            parse_cobertura("<coverage><class filename=\"a\"></coverage>").expect_err("bad");
        assert!(
            matches!(error, CoverageError::Xml(message) if message.contains("expected </class>"))
        );
        let error = parse_cobertura("<coverage><class filename=a /></coverage>").expect_err("bad");
        assert!(matches!(error, CoverageError::Xml(message) if message.contains("not quoted")));
    }

    #[test]
    fn remaps_absolute_paths_and_merges_duplicates() {
        let mut report = parse_lcov(
            "SF:C:/ci/work/src/a.ts\nDA:1,1\nend_of_record\nSF:src/a.ts\nDA:2,0\nend_of_record\n",
        )
        .expect("lcov");
        report.remap(&["src/a.ts".to_string(), "src/b.ts".to_string()]);
        assert_eq!(report.files.len(), 1, "both records land on the same file");
        let a = report.file("src/a.ts").expect("a");
        assert_eq!(a.hit_lines, vec![1]);
        assert_eq!(a.missed_lines, vec![2]);
        assert_eq!(report.remapped, 2);
        assert!(report.unmatched.is_empty());
        assert!(report.ambiguous.is_empty());
    }

    #[test]
    fn ambiguous_paths_are_reported_not_assigned() {
        let mut report = parse_lcov("SF:C:/ci/app/a.ts\nDA:1,1\nend_of_record\n").expect("lcov");
        report.remap(&["app/a.ts".to_string(), "ci/app/a.ts".to_string()]);
        assert_eq!(report.files.len(), 1);
        assert_eq!(
            report.files[0].path, "C:/ci/app/a.ts",
            "an ambiguous path is kept unchanged, never assigned to an arbitrary file"
        );
        assert_eq!(report.ambiguous, vec!["C:/ci/app/a.ts".to_string()]);
        assert_eq!(report.remapped, 0);
    }

    #[test]
    fn detects_the_format() {
        assert_eq!(
            CoverageFormat::detect("report.lcov", ""),
            Some(CoverageFormat::Lcov)
        );
        assert_eq!(
            CoverageFormat::detect("coverage.xml", ""),
            Some(CoverageFormat::Cobertura)
        );
        assert_eq!(
            CoverageFormat::detect("report", "SF:x"),
            Some(CoverageFormat::Lcov)
        );
        assert_eq!(
            CoverageFormat::detect("report", "<coverage/>"),
            Some(CoverageFormat::Cobertura)
        );
        assert_eq!(CoverageFormat::detect("report", "hello"), None);
    }
}
