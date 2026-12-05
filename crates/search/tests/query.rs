use codecursor_search::{parse_query, search, suggest};
use codecursor_storage::types::{IndexPayload, IndexedFile, IndexedSymbol, SearchRow};
use codecursor_storage::Database;

fn file(path: &str, language: &str) -> IndexedFile {
    IndexedFile {
        path: path.to_string(),
        language: language.to_string(),
        size_bytes: 100,
        line_count: 10,
        content_hash: format!("hash-{}", path),
        parse_status: "ok".to_string(),
        symbol_count: 1,
        imported_count: 0,
        dependent_count: 0,
        cycle_member: false,
    }
}

fn symbol(path: &str, name: &str, kind: &str) -> IndexedSymbol {
    IndexedSymbol {
        path: path.to_string(),
        name: name.to_string(),
        qualified_name: name.to_string(),
        kind: kind.to_string(),
        line_start: 1,
        line_end: 4,
        exported: true,
        signature: None,
        parent: None,
    }
}

fn row(kind: &str, path: &str, name: &str, detail: &str) -> SearchRow {
    SearchRow {
        kind: kind.to_string(),
        path: path.to_string(),
        name: name.to_string(),
        detail: detail.to_string(),
    }
}

fn database() -> (Database, i64) {
    let database = Database::open_in_memory().expect("database");
    let repository = database
        .upsert_repository("C:/projects/search-demo", "search-demo")
        .expect("repository");
    let payload = IndexPayload {
        files: vec![
            file("src/math.ts", "typescript"),
            file("app/main.py", "python"),
        ],
        symbols: vec![
            symbol("src/math.ts", "add", "function"),
            symbol("src/math.ts", "addAll", "function"),
            symbol("app/main.py", "main", "function"),
        ],
        imports: Vec::new(),
        edges: Vec::new(),
        findings: Vec::new(),
        search_rows: vec![
            row("file", "src/math.ts", "math.ts", "typescript"),
            row("file", "app/main.py", "main.py", "python"),
            row("symbol", "src/math.ts", "add", "function"),
            row("symbol", "src/math.ts", "addAll", "function"),
            row("symbol", "app/main.py", "main", "function"),
        ],
    };
    database
        .store_index(repository.id, &payload)
        .expect("stored");
    (database, repository.id)
}

#[test]
fn parses_filters_from_the_query() {
    let query = parse_query("kind:symbol lang:typescript add");
    assert_eq!(query.kind.as_deref(), Some("symbol"));
    assert_eq!(query.language.as_deref(), Some("typescript"));
    assert_eq!(query.text, "add");

    let query = parse_query("path:src\\math.ts addAll");
    assert_eq!(query.path_prefix.as_deref(), Some("src/math.ts"));
    assert_eq!(query.text, "addAll");

    let query = parse_query("   ");
    assert!(query.text.is_empty());
    assert!(query.kind.is_none());
}

#[test]
fn filters_by_kind_path_and_language() {
    let (database, repository_id) = database();

    let symbols = search(&database, repository_id, "kind:symbol add", 10).expect("search");
    assert_eq!(symbols.total, 2);
    assert!(symbols.hits.iter().all(|hit| hit.kind == "symbol"));

    let files = search(&database, repository_id, "kind:file add", 10).expect("search");
    assert!(files.hits.is_empty(), "no file is named add");

    let python = search(&database, repository_id, "lang:python main", 10).expect("search");
    assert!(python.hits.iter().all(|hit| hit.path == "app/main.py"));

    let prefixed = search(&database, repository_id, "path:app/ main", 10).expect("search");
    assert!(prefixed.hits.iter().all(|hit| hit.path.starts_with("app/")));

    let empty = search(&database, repository_id, "kind:symbol", 10).expect("search");
    assert_eq!(empty.total, 0);
}

#[test]
fn ranks_exact_names_ahead_of_prefixes() {
    let (database, repository_id) = database();
    let outcome = search(&database, repository_id, "add", 10).expect("search");
    assert!(outcome.total >= 2);
    assert_eq!(outcome.hits[0].name, "add");
    let add = outcome.hits.iter().find(|hit| hit.name == "add").unwrap();
    let add_all = outcome
        .hits
        .iter()
        .find(|hit| hit.name == "addAll")
        .unwrap();
    assert!(add.score > add_all.score);
}

#[test]
fn suggests_names_by_prefix() {
    let (database, repository_id) = database();
    let suggestions = suggest(&database, repository_id, "add", 10).expect("suggest");
    assert_eq!(suggestions, vec!["add".to_string(), "addAll".to_string()]);
    assert!(suggest(&database, repository_id, "a", 10)
        .expect("short")
        .is_empty());
}
