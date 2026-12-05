//! Full text search over the indexed repository.
//!
//! The index stores file paths, symbol names and signatures. Query terms are
//! reduced to alphanumeric tokens and turned into FTS5 prefix terms, so user
//! input can never inject FTS5 syntax.

use codecursor_sqlite::Value;

use crate::{Database, Result, SearchHit};

impl Database {
    /// Search paths, symbols and signatures for the given query.
    pub fn search(&self, repository_id: i64, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let Some(expression) = fts_expression(query) else {
            return Ok(Vec::new());
        };
        let limit = limit.clamp(1, 500);
        Ok(self.connection.query_all(
            "SELECT entry_kind, path, name, detail, bm25(search_index) AS score
             FROM search_index
             WHERE search_index MATCH ?1 AND repository_id = ?2
             ORDER BY score
             LIMIT ?3",
            &[
                Value::Text(expression),
                Value::Integer(repository_id),
                Value::Integer(limit as i64),
            ],
            |row| {
                Ok(SearchHit {
                    kind: row.text(0)?,
                    path: row.text(1)?,
                    name: row.text(2)?,
                    detail: row.text(3)?,
                    score: row.get::<f64>(4).unwrap_or(0.0),
                })
            },
        )?)
    }

    /// Number of rows in the search index for a repository.
    pub fn search_row_count(&self, repository_id: i64) -> Result<i64> {
        Ok(self.connection.query_scalar_i64(
            "SELECT COUNT(*) FROM search_index WHERE repository_id = ?1",
            &[Value::Integer(repository_id)],
        )?)
    }
}

/// Convert a raw user query into a safe FTS5 prefix expression.
pub fn fts_expression(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split(|character: char| !(character.is_alphanumeric() || character == '_'))
        .filter(|term| !term.is_empty())
        .map(|term| format!("{}*", term.to_lowercase()))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" AND "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_prefix_expressions() {
        assert_eq!(
            fts_expression("graph node").as_deref(),
            Some("graph* AND node*")
        );
        assert_eq!(
            fts_expression("ResolutionStatus").as_deref(),
            Some("resolutionstatus*")
        );
    }

    #[test]
    fn strips_fts_operators() {
        assert_eq!(
            fts_expression("a\" OR b").as_deref(),
            Some("a* AND or* AND b*")
        );
        assert_eq!(fts_expression("***"), None);
        assert_eq!(fts_expression("   "), None);
    }

    #[test]
    fn searches_indexed_rows() {
        let database = Database::open_in_memory().expect("database");
        let repository = database
            .upsert_repository("C:/repo", "repo")
            .expect("repository");
        let payload = crate::IndexPayload {
            files: vec![crate::IndexedFile {
                path: "src/graph.ts".into(),
                language: "typescript".into(),
                size_bytes: 100,
                line_count: 10,
                content_hash: "hash".into(),
                parse_status: "ok".into(),
                symbol_count: 1,
                imported_count: 0,
                dependent_count: 0,
                cycle_member: false,
            }],
            search_rows: vec![
                crate::SearchRow {
                    kind: "file".into(),
                    path: "src/graph.ts".into(),
                    name: "graph.ts".into(),
                    detail: "typescript".into(),
                },
                crate::SearchRow {
                    kind: "symbol".into(),
                    path: "src/status.ts".into(),
                    name: "ResolutionStatus".into(),
                    detail: "enum".into(),
                },
            ],
            ..crate::IndexPayload::default()
        };
        database
            .store_index(repository.id, &payload)
            .expect("stored");
        let hits = database
            .search(repository.id, "resolution", 10)
            .expect("search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "ResolutionStatus");
        assert_eq!(hits[0].kind, "symbol");

        let path_hits = database.search(repository.id, "graph", 10).expect("search");
        assert_eq!(path_hits.len(), 1);
        assert!(database
            .search(repository.id, "unrelated", 10)
            .expect("search")
            .is_empty());
    }
}
