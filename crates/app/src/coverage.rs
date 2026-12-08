//! Coverage report import: LCOV and Cobertura XML.
//!
//! Reports are untrusted input. Parsing is bounded, validates structure and
//! never executes anything. Paths are kept as the report wrote them until
//! [`CoverageReport::remap`] matches them onto indexed repository paths.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::{AppError, AppService, Result};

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
    pub path: String,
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

    /// Rewrites report paths onto indexed repository paths by longest suffix
    /// match (absolute CI paths become repository-relative), merging records
    /// that end up on the same file. Unmatched paths are kept as they came.
    pub fn remap(&mut self, known: &[String]) {
        let mut merged: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
        for file in &self.files {
            let normalized = file.path.replace('\\', "/");
            let resolved = known
                .iter()
                .filter(|candidate| {
                    normalized == **candidate || normalized.ends_with(&format!("/{candidate}"))
                })
                .max_by_key(|candidate| candidate.len())
                .cloned()
                .unwrap_or_else(|| normalized.clone());
            let entry = merged.entry(resolved).or_default();
            for line in &file.hit_lines {
                entry.insert(*line, 1);
            }
            for line in &file.missed_lines {
                entry.entry(*line).or_insert(0);
            }
        }
        *self = build_report(&self.format, merged);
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
            path,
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

impl AppService {
    /// Reads, validates and remaps a coverage report onto the indexed paths.
    ///
    /// The file is capped at [`MAX_COVERAGE_BYTES`]; a report that cannot be
    /// parsed is rejected with the line or XML reason, never partially used.
    pub fn import_coverage(&self, repository_id: i64, path: &Path) -> Result<CoverageReport> {
        let metadata = std::fs::metadata(path)?;
        if metadata.len() > MAX_COVERAGE_BYTES {
            return Err(AppError::Invalid(CoverageError::TooLarge.to_string()));
        }
        let text = std::fs::read_to_string(path)?;
        let label = path.to_string_lossy().to_string();
        let format = CoverageFormat::detect(&label, &text)
            .ok_or_else(|| AppError::Invalid(CoverageError::Unsupported.to_string()))?;
        let mut report = match format {
            CoverageFormat::Lcov => parse_lcov(&text),
            CoverageFormat::Cobertura => parse_cobertura(&text),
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
