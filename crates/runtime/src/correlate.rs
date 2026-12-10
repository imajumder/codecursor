//! Deterministic correlation of observed spans with the repository index.
//!
//! Telemetry paths are only candidates matched against already indexed files;
//! nothing from telemetry is ever used to read a file from disk. Ambiguity is
//! reported, never resolved arbitrarily, and a revision mismatch downgrades a
//! location instead of presenting it as verified.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{AttributeValue, Confidence, RuntimeMapping, RuntimeSpan};
use crate::{Result, RuntimeError};

fn current_repository() -> String {
    "current".to_string()
}

/// Attribute names read for source locations. Lists are tried in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourceAttributes {
    pub file_path: Vec<String>,
    pub function_name: Vec<String>,
    pub line_number: Vec<String>,
    pub column_number: Vec<String>,
    pub stack_trace: Vec<String>,
}

impl Default for SourceAttributes {
    fn default() -> Self {
        Self {
            file_path: vec!["code.file.path".into(), "code.filepath".into()],
            function_name: vec!["code.function.name".into(), "code.function".into()],
            line_number: vec!["code.line.number".into(), "code.lineno".into()],
            column_number: vec!["code.column.number".into(), "code.column".into()],
            stack_trace: vec!["code.stacktrace".into()],
        }
    }
}

/// Maps an exporter path prefix onto a repository-relative prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathMapping {
    pub from: String,
    pub to: String,
}

/// Associates an OpenTelemetry `service.name` with the repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceMapping {
    pub name: String,
    #[serde(default = "current_repository")]
    pub repository: String,
    #[serde(default)]
    pub module: Option<String>,
}

/// The `[runtime]` section of `.codecursor/runtime.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuntimeSection {
    pub source_attributes: SourceAttributes,
    pub path_mappings: Vec<PathMapping>,
    pub services: Vec<ServiceMapping>,
    /// Attribute keys (case-insensitive substring) dropped on import.
    pub exclude_attributes: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuntimeConfigDocument {
    #[serde(default)]
    runtime: RuntimeSection,
}

/// Parses and validates `.codecursor/runtime.toml`. Unknown keys are rejected.
pub fn parse_config(text: &str) -> Result<RuntimeSection> {
    if text.trim().is_empty() {
        return Ok(RuntimeSection::default());
    }
    let document: RuntimeConfigDocument = toml::from_str(text)
        .map_err(|error| RuntimeError::Invalid(format!("runtime configuration: {error}")))?;
    let section = document.runtime;

    for mapping in &section.path_mappings {
        if mapping.from.trim().is_empty() {
            return Err(RuntimeError::Invalid(
                "a path mapping needs a from prefix".to_string(),
            ));
        }
        if mapping.from.chars().any(char::is_control) || mapping.to.chars().any(char::is_control) {
            return Err(RuntimeError::Invalid(
                "path mappings must not contain control characters".to_string(),
            ));
        }
        let to = mapping.to.replace('\\', "/");
        if to.starts_with('/') || to.contains(':') || to.split('/').any(|segment| segment == "..") {
            return Err(RuntimeError::Invalid(format!(
                "path mapping `{}` must target a relative repository path",
                mapping.from
            )));
        }
    }
    for service in &section.services {
        if service.name.trim().is_empty() {
            return Err(RuntimeError::Invalid(
                "a service mapping needs a name".to_string(),
            ));
        }
        if service.repository != "current" {
            return Err(RuntimeError::Invalid(format!(
                "service `{}`: only the current repository is supported in v0.8",
                service.name
            )));
        }
    }
    for pattern in &section.exclude_attributes {
        if pattern.trim().is_empty() || pattern.chars().any(char::is_control) {
            return Err(RuntimeError::Invalid(
                "excluded attribute patterns must be non-empty and free of control characters"
                    .to_string(),
            ));
        }
    }
    for (field, list) in [
        ("file_path", &section.source_attributes.file_path),
        ("function_name", &section.source_attributes.function_name),
        ("line_number", &section.source_attributes.line_number),
        ("column_number", &section.source_attributes.column_number),
        ("stack_trace", &section.source_attributes.stack_trace),
    ] {
        if list.iter().any(|key| key.trim().is_empty()) {
            return Err(RuntimeError::Invalid(format!(
                "source attribute alias `{field}` has an empty entry"
            )));
        }
    }
    Ok(section)
}

/// One candidate repository-relative path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPath {
    pub path: String,
    /// `prefix_mapping` or `exact_path`.
    pub method: String,
}

/// Normalizes an exporter path into candidate repository paths, mapped
/// candidates first. `..` is resolved and any candidate escaping the root is
/// discarded.
pub fn normalize_path(raw: &str, mappings: &[PathMapping]) -> Vec<NormalizedPath> {
    let mut value = raw.trim().replace('\\', "/");
    if let Some(rest) = value.strip_prefix("file://") {
        value = rest.to_string();
    }
    while value.contains("//") {
        value = value.replace("//", "/");
    }
    while value.starts_with("./") {
        value = value[3..].to_string();
    }
    if value.is_empty() {
        return Vec::new();
    }

    let mut bases = vec![value.clone()];
    if let Some((head, tail)) = value.split_once(':') {
        if head.len() == 1
            && head
                .chars()
                .all(|character| character.is_ascii_alphabetic())
            && tail.starts_with('/')
        {
            bases.push(tail.trim_start_matches('/').to_string());
        }
    }

    let mut candidates: Vec<NormalizedPath> = Vec::new();
    for base in &bases {
        let mut best: Option<(usize, NormalizedPath)> = None;
        for mapping in mappings {
            let from = mapping
                .from
                .replace('\\', "/")
                .trim_end_matches('/')
                .to_string();
            if from.is_empty() || base != &from && !base.starts_with(&(from.clone() + "/")) {
                continue;
            }
            let rest = base[from.len()..].trim_start_matches('/');
            let path = if rest.is_empty() {
                mapping.to.trim_end_matches('/').to_string()
            } else {
                format!("{}/{}", mapping.to.trim_end_matches('/'), rest)
            };
            if best
                .as_ref()
                .map(|(length, _)| from.len() > *length)
                .unwrap_or(true)
            {
                best = Some((
                    from.len(),
                    NormalizedPath {
                        path,
                        method: "prefix_mapping".to_string(),
                    },
                ));
            }
        }
        if let Some((_, mapping)) = best {
            candidates.push(mapping);
        }
        candidates.push(NormalizedPath {
            path: base.clone(),
            method: "exact_path".to_string(),
        });
    }

    let mut seen: Vec<NormalizedPath> = Vec::new();
    for candidate in candidates {
        let mut segments: Vec<&str> = Vec::new();
        let mut escaped = false;
        for segment in candidate.path.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    if segments.pop().is_none() {
                        escaped = true;
                        break;
                    }
                }
                other => segments.push(other),
            }
        }
        if escaped || segments.is_empty() {
            continue;
        }
        let path = segments.join("/");
        if seen.iter().any(|entry| entry.path == path) {
            continue;
        }
        seen.push(NormalizedPath {
            path,
            method: candidate.method,
        });
    }
    seen
}

/// Source fields extracted from a span's attributes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceLocation {
    pub file: Option<String>,
    pub function: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// A symbol of an indexed file, as the correlation needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedSymbol {
    pub name: String,
    pub qualified_name: String,
    pub line_start: u32,
    pub line_end: u32,
}

/// An indexed file with its symbols.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedFile {
    pub path: String,
    pub symbols: Vec<IndexedSymbol>,
}

/// Everything correlation may look at, all from real stored facts.
pub struct CorrelationContext<'a> {
    pub repository_id: i64,
    pub files: &'a [IndexedFile],
    pub config: &'a RuntimeSection,
    pub source_revision: Option<&'a str>,
    pub indexed_revision: Option<&'a str>,
}

/// The mapping plus the reasons behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct CorrelationOutcome {
    pub mapping: RuntimeMapping,
    pub diagnostics: Vec<String>,
}

fn attribute<'a>(
    attributes: &'a BTreeMap<String, AttributeValue>,
    keys: &[String],
) -> Option<&'a AttributeValue> {
    keys.iter().find_map(|key| attributes.get(key))
}

fn as_text(value: &AttributeValue) -> Option<String> {
    match value {
        AttributeValue::Str(text) => Some(text.clone()),
        AttributeValue::Int(number) => Some(number.to_string()),
        _ => None,
    }
}

fn as_line(value: &AttributeValue) -> Option<u32> {
    match value {
        AttributeValue::Int(number) => u32::try_from(*number).ok(),
        AttributeValue::Str(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// Reads the configured (canonical or deprecated) source attributes.
pub fn extract_source(
    attributes: &BTreeMap<String, AttributeValue>,
    config: &SourceAttributes,
) -> SourceLocation {
    SourceLocation {
        file: attribute(attributes, &config.file_path).and_then(as_text),
        function: attribute(attributes, &config.function_name).and_then(as_text),
        line: attribute(attributes, &config.line_number).and_then(as_line),
        column: attribute(attributes, &config.column_number).and_then(as_line),
    }
}

/// Correlates one span, always returning a mapping with its confidence.
pub fn correlate_span(span: &RuntimeSpan, context: &CorrelationContext<'_>) -> CorrelationOutcome {
    let attributes: BTreeMap<String, AttributeValue> =
        serde_json::from_str(&span.attributes_json).unwrap_or_default();
    let source = extract_source(&attributes, &context.config.source_attributes);
    let revision_mismatch = match (context.source_revision, context.indexed_revision) {
        (Some(source), Some(indexed)) => source != indexed,
        _ => false,
    };
    let mut diagnostics: Vec<String> = Vec::new();
    let mut mapping = RuntimeMapping {
        repository_id: context.repository_id,
        span_id: span.span_id.clone(),
        target_type: "unresolved".to_string(),
        target_id: source.file.clone().unwrap_or_default(),
        method: "none".to_string(),
        confidence: Confidence::Unmapped.as_str().to_string(),
        source_path: source.file.clone(),
        source_line: source.line,
        source_function: source.function.clone(),
        ..RuntimeMapping::default()
    };

    if let Some(raw) = &source.file {
        let candidates = normalize_path(raw, &context.config.path_mappings);
        if candidates.is_empty() {
            diagnostics.push(format!("path `{raw}` is empty or escapes the repository"));
        }
        let mut matched: Option<&IndexedFile> = None;
        let mut method = "exact_path";
        for candidate in &candidates {
            if let Some(file) = context
                .files
                .iter()
                .find(|file| file.path == candidate.path)
            {
                matched = Some(file);
                method = if candidate.method == "prefix_mapping" {
                    "prefix_mapping"
                } else {
                    "exact_path"
                };
                break;
            }
        }
        if matched.is_none() {
            let mut suffix: Vec<&IndexedFile> = Vec::new();
            for candidate in &candidates {
                suffix.extend(
                    context
                        .files
                        .iter()
                        .filter(|file| file.path.ends_with(&format!("/{}", candidate.path))),
                );
            }
            suffix.sort_by(|left, right| left.path.cmp(&right.path));
            suffix.dedup_by(|left, right| left.path == right.path);
            match suffix.len() {
                0 => diagnostics.push(format!("no indexed file matches `{raw}`")),
                1 => {
                    matched = Some(suffix[0]);
                    method = "heuristic";
                }
                count => diagnostics.push(format!(
                    "`{raw}` matches {count} indexed files ({})",
                    suffix
                        .iter()
                        .take(5)
                        .map(|file| file.path.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            }
        }
        if let Some(file) = matched {
            mapping.target_type = "file".to_string();
            mapping.target_id = file.path.clone();
            mapping.source_path = Some(file.path.clone());
            mapping.method = method.to_string();
            mapping.confidence = if method == "heuristic" {
                Confidence::Inferred
            } else {
                Confidence::ExactSource
            }
            .as_str()
            .to_string();
            if revision_mismatch {
                diagnostics.push(
                    "the dataset revision differs from the indexed revision; the location is not verified"
                        .to_string(),
                );
                mapping.confidence = Confidence::Inferred.as_str().to_string();
            }
            // A line is only mapped when the revisions agree: a historical line
            // must never be presented as a verified current location.
            if let Some(line) = source.line.filter(|_| !revision_mismatch) {
                let containing: Vec<&IndexedSymbol> = file
                    .symbols
                    .iter()
                    .filter(|symbol| symbol.line_start <= line && line <= symbol.line_end)
                    .collect();
                match containing.len() {
                    0 => diagnostics.push(format!(
                        "line {line} is outside every indexed symbol of {}",
                        file.path
                    )),
                    1 => {
                        let symbol = containing[0];
                        mapping.target_type = "symbol".to_string();
                        mapping.target_id = symbol.qualified_name.clone();
                        mapping.source_function = Some(symbol.name.clone());
                        mapping.method = "exact_line".to_string();
                        mapping.confidence = Confidence::ExactSource.as_str().to_string();
                    }
                    _ => {
                        let symbol = containing
                            .into_iter()
                            .min_by_key(|symbol| symbol.line_end.saturating_sub(symbol.line_start))
                            .expect("non-empty");
                        mapping.target_type = "symbol".to_string();
                        mapping.target_id = symbol.qualified_name.clone();
                        mapping.source_function = Some(symbol.name.clone());
                        diagnostics.push(
                            "several symbols contain the line; the innermost was used".to_string(),
                        );
                    }
                }
            }
        }
    } else if let Some(function) = &source.function {
        let mut hits: Vec<(&IndexedFile, &IndexedSymbol)> = Vec::new();
        for file in context.files {
            for symbol in &file.symbols {
                if &symbol.name == function || &symbol.qualified_name == function {
                    hits.push((file, symbol));
                }
            }
        }
        match hits.len() {
            0 => diagnostics.push(format!("no indexed symbol is named `{function}`")),
            1 => {
                let (file, symbol) = hits[0];
                mapping.target_type = "symbol".to_string();
                mapping.target_id = symbol.qualified_name.clone();
                mapping.source_path = Some(file.path.clone());
                mapping.source_function = Some(symbol.name.clone());
                mapping.method = "unique_symbol".to_string();
                mapping.confidence = Confidence::UniqueSymbol.as_str().to_string();
            }
            count => diagnostics.push(format!("`{function}` is ambiguous: {count} symbols")),
        }
    }

    if mapping.confidence == Confidence::Unmapped.as_str() {
        if let Some(service) = &span.service {
            if let Some(configured) = context
                .config
                .services
                .iter()
                .find(|entry| &entry.name == service)
            {
                mapping.target_type = "service".to_string();
                mapping.target_id = configured.name.clone();
                mapping.method = "service_mapping".to_string();
                mapping.confidence = Confidence::ServiceMapped.as_str().to_string();
            }
        }
    }
    if mapping.confidence == Confidence::Unmapped.as_str() && diagnostics.is_empty() {
        diagnostics.push("no source attribute and no service mapping".to_string());
    }
    mapping.diagnostics = diagnostics.join("; ");
    CorrelationOutcome {
        mapping,
        diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Vec<IndexedFile> {
        vec![
            IndexedFile {
                path: "src/auth.ts".to_string(),
                symbols: vec![IndexedSymbol {
                    name: "login".to_string(),
                    qualified_name: "auth::login".to_string(),
                    line_start: 10,
                    line_end: 20,
                }],
            },
            IndexedFile {
                path: "src/other/auth.ts".to_string(),
                symbols: vec![IndexedSymbol {
                    name: "logout".to_string(),
                    qualified_name: "other::logout".to_string(),
                    line_start: 1,
                    line_end: 5,
                }],
            },
        ]
    }

    fn span(attributes: &str) -> RuntimeSpan {
        RuntimeSpan {
            span_id: "00f067aa0ba902b7".to_string(),
            service: Some("checkout".to_string()),
            attributes_json: attributes.to_string(),
            ..RuntimeSpan::default()
        }
    }

    /// The stored representation: numeric text becomes an int attribute.
    fn attributes_json(pairs: &[(&str, &str)]) -> String {
        let map: BTreeMap<String, AttributeValue> = pairs
            .iter()
            .map(|(key, value)| {
                let parsed = value
                    .parse::<i64>()
                    .map(AttributeValue::Int)
                    .unwrap_or_else(|_| AttributeValue::Str(value.to_string()));
                (key.to_string(), parsed)
            })
            .collect();
        serde_json::to_string(&map).expect("json")
    }

    fn context<'a>(
        config: &'a RuntimeSection,
        indexed: &'a [IndexedFile],
    ) -> CorrelationContext<'a> {
        CorrelationContext {
            repository_id: 1,
            files: indexed,
            config,
            source_revision: Some("rev-a"),
            indexed_revision: Some("rev-a"),
        }
    }

    #[test]
    fn parses_and_validates_configuration() {
        let section = parse_config(
            r#"
[runtime.source_attributes]
file_path = ["code.file.path", "source.file"]

[[runtime.path_mappings]]
from = "/app/src"
to = "src"

[[runtime.services]]
name = "user-api"
"#,
        )
        .expect("valid");
        assert_eq!(section.source_attributes.file_path.len(), 2);
        assert_eq!(section.path_mappings.len(), 1);
        assert_eq!(section.services[0].repository, "current");

        assert!(
            parse_config("[runtime]\nunknown = 1\n").is_err(),
            "unknown keys are rejected"
        );
        assert!(
            parse_config("[[runtime.path_mappings]]\nfrom = \"a\"\nto = \"../outside\"\n").is_err()
        );
        assert!(
            parse_config("[[runtime.services]]\nname = \"x\"\nrepository = \"other\"\n").is_err()
        );
    }

    #[test]
    fn normalizes_windows_and_container_paths() {
        let mappings = vec![PathMapping {
            from: "/app/src".to_string(),
            to: "src".to_string(),
        }];
        let candidates = normalize_path("/app/src/auth.ts", &mappings);
        assert_eq!(candidates[0].path, "src/auth.ts");
        assert_eq!(candidates[0].method, "prefix_mapping");

        let candidates = normalize_path("C:\\work\\src\\auth.ts", &mappings);
        assert!(candidates
            .iter()
            .any(|entry| entry.path == "work/src/auth.ts"));
        assert!(candidates
            .iter()
            .any(|entry| entry.path == "C:/work/src/auth.ts"));

        assert!(
            normalize_path("../../etc/passwd", &mappings).is_empty(),
            "traversal is rejected"
        );
    }

    #[test]
    fn extracts_canonical_and_deprecated_attributes() {
        let map: BTreeMap<String, AttributeValue> = serde_json::from_str(&attributes_json(&[
            ("code.filepath", "/app/src/auth.ts"),
            ("code.function", "login"),
            ("code.lineno", "12"),
        ]))
        .expect("attributes");
        let source = extract_source(&map, &SourceAttributes::default());
        assert_eq!(source.file.as_deref(), Some("/app/src/auth.ts"));
        assert_eq!(source.function.as_deref(), Some("login"));
        assert_eq!(source.line, Some(12));
    }

    #[test]
    fn maps_an_exact_path_and_line_to_a_symbol() {
        let indexed = files();
        let config = RuntimeSection::default();
        let outcome = correlate_span(
            &span(&attributes_json(&[
                ("code.file.path", "src/auth.ts"),
                ("code.line.number", "12"),
            ])),
            &context(&config, &indexed),
        );
        assert_eq!(outcome.mapping.confidence, "EXACT_SOURCE");
        assert_eq!(outcome.mapping.target_type, "symbol");
        assert_eq!(outcome.mapping.target_id, "auth::login");
        assert_eq!(outcome.mapping.method, "exact_line");
    }

    #[test]
    fn a_line_outside_symbols_stays_file_level() {
        let indexed = files();
        let config = RuntimeSection::default();
        let outcome = correlate_span(
            &span(&attributes_json(&[
                ("code.file.path", "src/auth.ts"),
                ("code.line.number", "99"),
            ])),
            &context(&config, &indexed),
        );
        assert_eq!(outcome.mapping.target_type, "file");
        assert_eq!(outcome.mapping.confidence, "EXACT_SOURCE");
        assert!(outcome
            .mapping
            .diagnostics
            .contains("outside every indexed symbol"));
    }

    #[test]
    fn ambiguous_suffixes_are_not_assigned() {
        let indexed = files();
        let config = RuntimeSection::default();
        let outcome = correlate_span(
            &span(&attributes_json(&[("code.file.path", "auth.ts")])),
            &context(&config, &indexed),
        );
        assert_eq!(outcome.mapping.confidence, "UNMAPPED");
        assert!(outcome
            .mapping
            .diagnostics
            .contains("matches 2 indexed files"));
    }

    #[test]
    fn revision_mismatch_downgrades_the_location() {
        let indexed = files();
        let config = RuntimeSection::default();
        let mut ctx = context(&config, &indexed);
        ctx.indexed_revision = Some("rev-b");
        let outcome = correlate_span(
            &span(&attributes_json(&[
                ("code.file.path", "src/auth.ts"),
                ("code.line.number", "12"),
            ])),
            &ctx,
        );
        assert_eq!(outcome.mapping.confidence, "INFERRED");
        assert_eq!(outcome.mapping.target_type, "file");
        assert!(outcome.mapping.diagnostics.contains("revision differs"));
    }

    #[test]
    fn a_unique_function_maps_without_a_path() {
        let indexed = files();
        let config = RuntimeSection::default();
        let outcome = correlate_span(
            &span(&attributes_json(&[("code.function.name", "login")])),
            &context(&config, &indexed),
        );
        assert_eq!(outcome.mapping.confidence, "UNIQUE_SYMBOL");
        assert_eq!(outcome.mapping.target_id, "auth::login");

        let outcome = correlate_span(
            &span(&attributes_json(&[("code.function.name", "nope")])),
            &context(&config, &indexed),
        );
        assert_eq!(outcome.mapping.confidence, "UNMAPPED");
    }

    #[test]
    fn a_service_mapping_is_the_last_resort() {
        let indexed = files();
        let config = parse_config("[[runtime.services]]\nname = \"checkout\"\n").expect("config");
        let outcome = correlate_span(&span("{}"), &context(&config, &indexed));
        assert_eq!(outcome.mapping.confidence, "SERVICE_MAPPED");
        assert_eq!(outcome.mapping.target_id, "checkout");

        let outcome = correlate_span(&span("{}"), &context(&RuntimeSection::default(), &indexed));
        assert_eq!(outcome.mapping.confidence, "UNMAPPED");
    }
}
