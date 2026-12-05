use codecursor_storage::types::{
    CoChange, FileFilter, FileSort, IndexPayload, IndexedCommit, IndexedCommitFile, IndexedEdge,
    IndexedFile, IndexedFinding, IndexedImport, IndexedSymbol, SearchRow,
};
use codecursor_storage::{schema, Database};

fn file(path: &str, language: &str, lines: u32) -> IndexedFile {
    IndexedFile {
        path: path.to_string(),
        language: language.to_string(),
        size_bytes: (lines as u64) * 20,
        line_count: lines,
        content_hash: format!("hash-{}", path),
        parse_status: "ok".to_string(),
        symbol_count: 1,
        imported_count: 1,
        dependent_count: 0,
        cycle_member: false,
    }
}

fn symbol(path: &str, name: &str) -> IndexedSymbol {
    IndexedSymbol {
        path: path.to_string(),
        name: name.to_string(),
        qualified_name: name.to_string(),
        kind: "function".to_string(),
        line_start: 1,
        line_end: 5,
        exported: true,
        signature: Some(format!("function {}()", name)),
        parent: None,
    }
}

fn payload() -> IndexPayload {
    IndexPayload {
        files: vec![
            file("src/index.ts", "typescript", 40),
            file("src/math.ts", "typescript", 20),
            file("app/main.py", "python", 10),
        ],
        symbols: vec![
            symbol("src/index.ts", "main"),
            symbol("src/math.ts", "add"),
            symbol("app/main.py", "main"),
        ],
        imports: vec![
            IndexedImport {
                path: "src/index.ts".into(),
                line: 1,
                specifier: "./math".into(),
                kind: "static".into(),
                status: "resolved".into(),
                package: None,
                target: Some("src/math.ts".into()),
                detail: "extension probe .ts".into(),
            },
            IndexedImport {
                path: "src/index.ts".into(),
                line: 2,
                specifier: "react".into(),
                kind: "static".into(),
                status: "external".into(),
                package: Some("react".into()),
                target: None,
                detail: "bare specifier".into(),
            },
        ],
        edges: vec![IndexedEdge {
            source: "src/index.ts".into(),
            target: "src/math.ts".into(),
            kind: "static".into(),
            line: 1,
            status: "resolved".into(),
        }],
        findings: vec![IndexedFinding {
            rule_id: "cycle-detection".into(),
            severity: "warning".into(),
            path: "src/index.ts".into(),
            line: 1,
            message: "import cycle detected".into(),
            detail: "src/index.ts -> src/math.ts".into(),
        }],
        search_rows: vec![
            SearchRow {
                kind: "file".into(),
                path: "src/index.ts".into(),
                name: "index.ts".into(),
                detail: "typescript".into(),
            },
            SearchRow {
                kind: "symbol".into(),
                path: "src/math.ts".into(),
                name: "add".into(),
                detail: "function".into(),
            },
        ],
    }
}

fn database() -> (Database, i64) {
    let database = Database::open_in_memory().expect("in-memory database");
    let repository = database
        .upsert_repository("C:/projects/demo", "demo")
        .expect("repository registered");
    (database, repository.id)
}

#[test]
fn migrates_to_current_schema_version() {
    let database = Database::open_in_memory().expect("database");
    assert_eq!(
        database.schema_version().expect("version"),
        schema::SCHEMA_VERSION
    );
    assert_eq!(
        database.migrate().expect("idempotent migration"),
        schema::SCHEMA_VERSION
    );
}

#[test]
fn registers_repositories_once() {
    let database = Database::open_in_memory().expect("database");
    let first = database
        .upsert_repository("C:/projects/demo", "demo")
        .expect("insert");
    let second = database
        .upsert_repository("C:/projects/demo", "demo-renamed")
        .expect("upsert");
    assert_eq!(first.id, second.id);
    assert_eq!(second.name, "demo-renamed");
    assert_eq!(database.list_repositories().expect("list").len(), 1);

    database
        .mark_repository_indexed(first.id, "success")
        .expect("mark");
    let refreshed = database
        .repository(first.id)
        .expect("read")
        .expect("present");
    assert_eq!(refreshed.last_index_status.as_deref(), Some("success"));
    assert!(refreshed.last_indexed_at.is_some());
}

#[test]
fn stores_and_replaces_index_snapshots() {
    let (database, repository_id) = database();
    let summary = database
        .store_index(repository_id, &payload())
        .expect("stored");
    assert_eq!(summary.files, 3);
    assert_eq!(summary.edges, 1);

    let counts = database.counts(repository_id).expect("counts");
    assert_eq!(counts.files, 3);
    assert_eq!(counts.symbols, 3);
    assert_eq!(counts.imports, 2);
    assert_eq!(counts.edges, 1);
    assert_eq!(counts.total_lines, 70);
    assert_eq!(counts.external_imports, 1);

    // Re-indexing replaces the previous snapshot instead of appending.
    database
        .store_index(repository_id, &payload())
        .expect("re-stored");
    let counts = database.counts(repository_id).expect("counts");
    assert_eq!(counts.files, 3);
    assert_eq!(counts.symbols, 3);
    assert_eq!(counts.edges, 1);
    assert_eq!(database.search_row_count(repository_id).expect("rows"), 2);
}

#[test]
fn reads_files_symbols_and_imports() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("stored");

    let all = database.all_files(repository_id).expect("files");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].path, "app/main.py");

    let languages = database.language_stats(repository_id).expect("languages");
    assert_eq!(languages.len(), 2);
    assert_eq!(languages[0].language, "typescript");
    assert_eq!(languages[0].files, 2);

    let filtered = database
        .list_files(repository_id, &FileFilter::new().with_language("python"))
        .expect("filtered");
    assert_eq!(filtered.len(), 1);

    let sorted = database
        .list_files(
            repository_id,
            &FileFilter::new().with_sort(FileSort::Lines).with_limit(1),
        )
        .expect("sorted");
    assert_eq!(sorted[0].path, "src/index.ts");

    let by_dir = database
        .list_files(repository_id, &FileFilter::new().with_directory("src"))
        .expect("directory filter");
    assert_eq!(by_dir.len(), 2);

    let index_file = database
        .file_by_path(repository_id, "src/index.ts")
        .expect("lookup")
        .expect("present");
    let imports = database.imports_for_file(index_file.id).expect("imports");
    assert_eq!(imports.len(), 2);
    let resolved = imports
        .iter()
        .find(|import| import.status == "resolved")
        .unwrap();
    assert_eq!(resolved.target.as_deref(), Some("src/math.ts"));
    assert_eq!(resolved.detail, "extension probe .ts");

    let symbols = database.symbols_for_file(index_file.id).expect("symbols");
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].name, "main");

    let edges = database.all_edges(repository_id).expect("edges");
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].source, "src/index.ts");
    assert_eq!(edges[0].target, "src/math.ts");

    let findings = database.findings(repository_id, None).expect("findings");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule_id, "cycle-detection");
    let summary = database.finding_summary(repository_id).expect("summary");
    assert_eq!(
        summary,
        vec![("cycle-detection".to_string(), "warning".to_string(), 1)]
    );

    let unresolved = database
        .imports_by_status(repository_id, "unresolved")
        .expect("unresolved");
    assert!(unresolved.is_empty());
    assert_eq!(
        database
            .parse_status_breakdown(repository_id)
            .expect("status")
            .len(),
        1
    );
}

#[test]
fn stores_commits_and_git_intelligence() {
    let (database, repository_id) = database();
    let commits = vec![
        IndexedCommit {
            sha: "a1".into(),
            author: "Ada".into(),
            email: "ada@example.com".into(),
            committed_at: "2024-01-02T00:00:00Z".into(),
            summary: "first".into(),
            files_changed: 2,
            insertions: 10,
            deletions: 1,
            files: vec![
                IndexedCommitFile {
                    path: "src/index.ts".into(),
                    change_type: "M".into(),
                    insertions: 8,
                    deletions: 1,
                },
                IndexedCommitFile {
                    path: "src/math.ts".into(),
                    change_type: "M".into(),
                    insertions: 2,
                    deletions: 0,
                },
            ],
        },
        IndexedCommit {
            sha: "b2".into(),
            author: "Grace".into(),
            email: "grace@example.com".into(),
            committed_at: "2024-01-03T00:00:00Z".into(),
            summary: "second".into(),
            files_changed: 2,
            insertions: 5,
            deletions: 5,
            files: vec![
                IndexedCommitFile {
                    path: "src/index.ts".into(),
                    change_type: "M".into(),
                    insertions: 3,
                    deletions: 3,
                },
                IndexedCommitFile {
                    path: "src/math.ts".into(),
                    change_type: "M".into(),
                    insertions: 2,
                    deletions: 2,
                },
            ],
        },
    ];
    assert_eq!(
        database
            .store_commits(repository_id, &commits)
            .expect("stored"),
        2
    );

    let stored = database.commits(repository_id, 10).expect("commits");
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].sha, "b2");
    let files = database.commit_files(stored[0].id).expect("commit files");
    assert_eq!(files.len(), 2);

    let hot = database.hot_files(repository_id, 5).expect("hot files");
    assert_eq!(hot.len(), 2);
    assert_eq!(hot[0].path, "src/index.ts");
    assert_eq!(hot[0].commits, 2);

    let co_changes: Vec<CoChange> = database.co_changes(repository_id, 5).expect("co changes");
    assert_eq!(co_changes.len(), 1);
    assert_eq!(co_changes[0].left, "src/index.ts");
    assert_eq!(co_changes[0].right, "src/math.ts");

    let authors = database.author_stats(repository_id).expect("authors");
    assert_eq!(authors.len(), 2);

    // Replacing history clears stale commit rows.
    database
        .store_commits(repository_id, &commits[..1])
        .expect("replaced");
    assert_eq!(
        database.commits(repository_id, 10).expect("commits").len(),
        1
    );
}

#[test]
fn persists_settings_and_runs() {
    let (database, repository_id) = database();
    assert!(database.setting("ai.provider").expect("read").is_none());
    database
        .set_setting("ai.provider", "ollama")
        .expect("write");
    assert_eq!(
        database.setting("ai.provider").expect("read").as_deref(),
        Some("ollama")
    );

    let run_id = database
        .begin_run(repository_id, "{}")
        .expect("run started");
    let counters = codecursor_storage::types::IndexRunCounters {
        files_indexed: 3,
        symbols_indexed: 3,
        imports_indexed: 2,
        edges_indexed: 1,
        unresolved_imports: 0,
        external_imports: 1,
        duration_ms: 42,
    };
    database
        .finish_run(run_id, "success", &counters, None)
        .expect("run finished");
    let latest = database
        .latest_run(repository_id)
        .expect("latest")
        .expect("present");
    assert_eq!(latest.status, "success");
    assert_eq!(latest.files_indexed, 3);
    assert_eq!(latest.duration_ms, 42);
    assert!(latest.finished_at.is_some());
    assert_eq!(
        database.recent_runs(repository_id, 5).expect("runs").len(),
        1
    );
}

#[test]
fn cascade_deletes_indexed_data() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("stored");
    database.remove_repository(repository_id).expect("removed");
    assert_eq!(database.counts(repository_id).expect("counts").files, 0);
}
