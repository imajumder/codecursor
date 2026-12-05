//! Search over the stored index.
//!
//! The storage layer exposes SQLite FTS5 prefix matching. This crate adds the
//! query language the UI uses (kind:file, lang:typescript, path:src filters),
//! deterministic re-ranking and paging. Search works entirely offline: it never
//! calls a model.

use std::collections::BTreeSet;

use codecursor_storage::types::{FileFilter, FileRecord, SearchHit};
use codecursor_storage::{Database, StorageError};
use serde::{Deserialize, Serialize};

/// Result type for search operations.
pub type Result<T, E = SearchError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Filters extracted from a search query.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedQuery {
    pub text: String,
    pub kind: Option<String>,
    pub language: Option<String>,
    pub path_prefix: Option<String>,
}

/// Search results with the parsed query that produced them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchOutcome {
    pub query: ParsedQuery,
    pub hits: Vec<SearchHit>,
    pub total: usize,
}

/// Parse the filter syntax understood by the search box.
///
/// Supported tokens are kind:file, kind:symbol, kind:import, lang:typescript and
/// path:src/components. Everything else is free text.
pub fn parse_query(raw: &str) -> ParsedQuery {
    let mut query = ParsedQuery::default();
    let mut terms: Vec<String> = Vec::new();
    for token in raw.split_whitespace() {
        if let Some(value) = token.strip_prefix("kind:") {
            if !value.is_empty() {
                query.kind = Some(value.to_ascii_lowercase());
                continue;
            }
        }
        if let Some(value) = token.strip_prefix("lang:") {
            if !value.is_empty() {
                query.language = Some(value.to_ascii_lowercase());
                continue;
            }
        }
        if let Some(value) = token.strip_prefix("path:") {
            if !value.is_empty() {
                query.path_prefix = Some(value.replace('\\', "/"));
                continue;
            }
        }
        terms.push(token.to_string());
    }
    query.text = terms.join(" ");
    query
}

/// Execute a search with filters, ranking and a hard result cap.
pub fn search(
    database: &Database,
    repository_id: i64,
    raw: &str,
    limit: usize,
) -> Result<SearchOutcome> {
    const CANDIDATES: usize = 400;
    let query = parse_query(raw);
    if query.text.is_empty() {
        return Ok(SearchOutcome {
            query,
            hits: Vec::new(),
            total: 0,
        });
    }

    let language_paths: Option<BTreeSet<String>> = match &query.language {
        Some(language) => {
            let filter = FileFilter::new().with_language(language);
            let files: Vec<FileRecord> = database.list_files(repository_id, &filter)?;
            Some(files.into_iter().map(|file| file.path).collect())
        }
        None => None,
    };

    let raw_hits = database.search(repository_id, &query.text, CANDIDATES)?;
    let terms: Vec<String> = query
        .text
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .filter(|term| !term.is_empty())
        .map(|term| term.to_string())
        .collect();

    let mut hits: Vec<SearchHit> = Vec::new();
    for hit in raw_hits {
        if let Some(kind) = &query.kind {
            if &hit.kind != kind {
                continue;
            }
        }
        if let Some(prefix) = &query.path_prefix {
            if !hit.path.starts_with(prefix.as_str()) {
                continue;
            }
        }
        if let Some(allowed) = &language_paths {
            if !allowed.contains(&hit.path) {
                continue;
            }
        }
        hits.push(hit);
    }

    for hit in hits.iter_mut() {
        hit.score = rank(hit, &terms);
    }
    hits.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.kind.cmp(&right.kind))
    });
    hits.truncate(limit.clamp(1, 200));
    let total = hits.len();
    Ok(SearchOutcome { query, hits, total })
}

/// Deterministic ranking: exact names first, then prefixes, then kind priority.
fn rank(hit: &SearchHit, terms: &[String]) -> f64 {
    let name = hit.name.to_lowercase();
    let path = hit.path.to_lowercase();
    let mut score = 0.0f64;
    for term in terms {
        if name == *term {
            score += 6.0;
        } else if name.starts_with(term.as_str()) {
            score += 4.0;
        } else if name.contains(term.as_str()) {
            score += 2.0;
        }
        if path.contains(&format!("/{}", term)) {
            score += 1.0;
        }
    }
    score += match hit.kind.as_str() {
        "symbol" => 1.5,
        "file" => 1.0,
        _ => 0.25,
    };
    score
}

/// Suggest completions for a prefix, derived from indexed names.
pub fn suggest(
    database: &Database,
    repository_id: i64,
    prefix: &str,
    limit: usize,
) -> Result<Vec<String>> {
    let trimmed = prefix.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let hits = database.search(repository_id, trimmed, 200)?;
    let lower = trimmed.to_lowercase();
    let mut names: Vec<String> = Vec::new();
    for hit in hits {
        if hit.name.to_lowercase().starts_with(&lower) && !names.contains(&hit.name) {
            names.push(hit.name);
        }
    }
    names.sort();
    names.truncate(limit.clamp(1, 50));
    Ok(names)
}
