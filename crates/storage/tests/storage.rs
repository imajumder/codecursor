use codecursor_sqlite::connection::set_user_version;
use codecursor_storage::types::{
    CoChange, FileFilter, FileSort, HistoryFrame, HistorySkip, IndexPayload, IndexedCommit,
    IndexedCommitFile, IndexedEdge, IndexedFile, IndexedFinding, IndexedImport, IndexedSymbol,
    SearchRow,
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
                names: vec!["add".into()],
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
                names: vec!["useState".into()],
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
        reused_files: 2,
        duration_ms: 42,
    };
    database
        .finish_run(run_id, "success", &counters, None, None)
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

#[test]
fn upgrades_a_version_one_database_in_place() {
    let database = Database::open_in_memory().expect("database");
    // Pretend the file was written by 0.2.0: none of the later tables or columns.
    database
        .connection()
        .execute_batch(
            "ALTER TABLE imports DROP COLUMN names_json;
                 DROP TABLE architecture_evaluations;
                 DROP TABLE coverage_line_records;
                 DROP TABLE coverage_file_records;
                 DROP TABLE coverage_imports;
                 DROP TABLE investigation_evidence;
                 DROP TABLE saved_investigations;
                 DROP TABLE semantic_relationships;
                 DROP TABLE watchlist_state;
             DROP TABLE watchlist;
             DROP TABLE check_baselines;
             DROP TABLE parse_cache;
             DROP TABLE repository_settings;
             DROP TABLE workspace_repositories;
             DROP TABLE workspaces;
             DROP TABLE history_meta;
             DROP TABLE history_frames;
             ALTER TABLE index_runs DROP COLUMN health_score;
             ALTER TABLE index_runs DROP COLUMN reused_files;",
        )
        .expect("later schema dropped");
    set_user_version(database.connection(), 1).expect("downgraded to version 1");
    assert_eq!(
        database.migrate().expect("upgraded"),
        schema::SCHEMA_VERSION,
        "opening an older file must migrate it"
    );
    let repository = database
        .upsert_repository("C:/projects/demo", "demo")
        .expect("repository");
    assert!(database
        .history(repository.id)
        .expect("history readable")
        .is_empty());
    assert!(database
        .workspaces()
        .expect("workspaces readable")
        .is_empty());
    assert!(database
        .watchlist(repository.id)
        .expect("watchlist readable")
        .is_empty());
    assert!(database
        .repository_settings_json(repository.id)
        .expect("settings readable")
        .is_none());
}

#[test]
fn an_upgraded_database_accepts_new_writes() {
    let directory = std::env::temp_dir().join(format!("codecursor-upgrade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("directory");
    let path = directory.join("upgraded.db");

    {
        let database = Database::open(&path).expect("database");
        database
            .connection()
            .execute_batch(
                "ALTER TABLE imports DROP COLUMN names_json;
                 DROP TABLE architecture_evaluations;
                 DROP TABLE coverage_line_records;
                 DROP TABLE coverage_file_records;
                 DROP TABLE coverage_imports;
                 DROP TABLE investigation_evidence;
                 DROP TABLE saved_investigations;
                 DROP TABLE semantic_relationships;
                 DROP TABLE watchlist_state;
                 DROP TABLE watchlist;
                 DROP TABLE check_baselines;
                 DROP TABLE parse_cache;
                 DROP TABLE repository_settings;
                 DROP TABLE workspace_repositories;
                 DROP TABLE workspaces;
                 DROP TABLE history_meta;
                 DROP TABLE history_frames;
                 ALTER TABLE index_runs DROP COLUMN health_score;
                 ALTER TABLE index_runs DROP COLUMN reused_files;",
            )
            .expect("later schema dropped");
        set_user_version(database.connection(), 1).expect("downgraded");
    }

    {
        let database = Database::open(&path).expect("reopened and migrated");
        assert_eq!(
            database.schema_version().expect("version"),
            schema::SCHEMA_VERSION
        );
        let repository = database
            .upsert_repository("C:/projects/upgraded", "upgraded")
            .expect("repository");
        let run = database.begin_run(repository.id, "{}").expect("run");
        database
            .finish_run(run, "success", &Default::default(), Some(80), None)
            .expect("run finished");
        database
            .store_index(repository.id, &payload())
            .expect("write after upgrade");
        assert_eq!(database.counts(repository.id).expect("counts").files, 3);
        let latest = database
            .latest_run(repository.id)
            .expect("latest")
            .expect("present");
        assert_eq!(latest.health_score, Some(80));
    }

    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn stores_and_replaces_history_frames() {
    let (database, repository_id) = database();
    let frame = |ordinal: u32| HistoryFrame {
        ordinal,
        commit_sha: format!("sha{ordinal}"),
        committed_at: format!("2024-01-0{}T00:00:00Z", ordinal + 1),
        summary: format!("commit {ordinal}"),
        node_count: 2,
        edge_count: 1,
        cycle_count: 0,
        cycle_members: 0,
        health: 91,
        nodes: vec!["a.rs".into(), "b.rs".into()],
        edges: vec![("a.rs".into(), "b.rs".into())],
        truncated: false,
    };
    database
        .replace_history(
            repository_id,
            &[frame(0), frame(1)],
            120,
            &[HistorySkip {
                commit_sha: "deadbeef".into(),
                reason: "worktree failed".into(),
            }],
        )
        .expect("stored");

    let frames = database.history(repository_id).expect("read");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].ordinal, 1);
    assert_eq!(
        frames[1].edges,
        vec![("a.rs".to_string(), "b.rs".to_string())]
    );
    assert_eq!(frames[0].health, 91);

    let meta = database
        .history_meta(repository_id)
        .expect("meta")
        .expect("present");
    assert_eq!(meta.commits, 120);
    assert_eq!(meta.skipped.len(), 1);
    assert!(
        meta.built_at.contains('T'),
        "built_at is a timestamp: {}",
        meta.built_at
    );

    database
        .replace_history(repository_id, &[frame(2)], 10, &[])
        .expect("replaced");
    assert_eq!(database.history(repository_id).expect("read").len(), 1);

    database.clear_history(repository_id).expect("cleared");
    assert!(database.history(repository_id).expect("read").is_empty());
    assert!(database
        .history_meta(repository_id)
        .expect("meta")
        .is_none());
}

#[test]
fn upgrades_a_version_three_database_to_the_relationship_layer() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("stored");
    database
        .connection()
        .execute_batch(
            "ALTER TABLE imports DROP COLUMN names_json;
                 DROP TABLE architecture_evaluations;
                 DROP TABLE coverage_line_records;
                 DROP TABLE coverage_file_records;
                 DROP TABLE coverage_imports;
                 DROP TABLE investigation_evidence;
                 DROP TABLE saved_investigations;
                 DROP TABLE semantic_relationships;",
        )
        .expect("v4 table dropped");
    set_user_version(database.connection(), 3).expect("downgraded to version 3");

    assert_eq!(
        database.migrate().expect("upgraded"),
        schema::SCHEMA_VERSION
    );
    assert_eq!(
        database.counts(repository_id).expect("counts").files,
        3,
        "existing rows survive the migration"
    );
    assert!(database
        .relationships(repository_id, None, None, None, 10)
        .expect("relationships readable")
        .is_empty());
}

#[test]
fn derives_semantic_relationships_from_stored_facts() {
    let (database, repository_id) = database();
    let run = database.begin_run(repository_id, "{}").expect("run");
    database
        .store_index_with_run(repository_id, Some(run), &payload())
        .expect("stored");

    let imports = database
        .relationships(
            repository_id,
            Some("file"),
            Some("src/index.ts"),
            Some("imports"),
            50,
        )
        .expect("imports");
    assert_eq!(imports.len(), 1);
    let resolved = &imports[0];
    assert_eq!(resolved.target_kind, "file");
    assert_eq!(resolved.target_ref, "src/math.ts");
    assert_eq!(resolved.detection, "resolved-import");
    assert_eq!(resolved.confidence, "PARSED");
    assert_eq!(resolved.resolution, "resolved");
    assert_eq!(resolved.start_line, Some(1));
    assert_eq!(resolved.run_id, Some(run));

    let external = database
        .relationships(
            repository_id,
            Some("file"),
            Some("src/index.ts"),
            Some("consumes"),
            50,
        )
        .expect("external");
    assert_eq!(external.len(), 1);
    assert_eq!(external[0].target_kind, "external");
    assert_eq!(external[0].target_ref, "react");

    let contains = database
        .relationships(
            repository_id,
            Some("file"),
            Some("src/math.ts"),
            Some("contains"),
            50,
        )
        .expect("symbols");
    assert_eq!(contains.len(), 1);
    assert_eq!(contains[0].target_kind, "symbol");
    assert_eq!(contains[0].target_ref, "add");
}

#[test]
fn relationship_refresh_preserves_first_seen_and_drops_stale_rows() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("first");
    let before = database
        .relationships(
            repository_id,
            Some("file"),
            Some("src/index.ts"),
            Some("imports"),
            10,
        )
        .expect("imports");
    assert_eq!(before.len(), 1);
    let first_seen = before[0].first_seen.clone();

    database
        .store_index(repository_id, &payload())
        .expect("second");
    let after = database
        .relationships(
            repository_id,
            Some("file"),
            Some("src/index.ts"),
            Some("imports"),
            10,
        )
        .expect("imports");
    assert_eq!(after.len(), 1, "the same relationship is not duplicated");
    assert_eq!(
        after[0].first_seen, first_seen,
        "first_seen survives a refresh"
    );

    let mut without_imports = payload();
    without_imports.imports.clear();
    database
        .store_index(repository_id, &without_imports)
        .expect("third");
    assert!(
        database
            .relationships(
                repository_id,
                Some("file"),
                Some("src/index.ts"),
                Some("imports"),
                10
            )
            .expect("imports")
            .is_empty(),
        "stale relationships are removed"
    );
    assert!(
        !database
            .relationships(
                repository_id,
                Some("file"),
                Some("src/index.ts"),
                Some("contains"),
                10
            )
            .expect("symbols")
            .is_empty(),
        "unrelated relationships survive"
    );
}

#[test]
fn upgrades_a_version_four_database_to_saved_investigations() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("stored");
    database
        .connection()
        .execute_batch(
            "ALTER TABLE imports DROP COLUMN names_json;
                 DROP TABLE architecture_evaluations;
                 DROP TABLE coverage_line_records;
                 DROP TABLE coverage_file_records;
                 DROP TABLE coverage_imports;
                 DROP TABLE investigation_evidence; DROP TABLE saved_investigations;",
        )
        .expect("v5 tables dropped");
    set_user_version(database.connection(), 4).expect("downgraded to version 4");

    assert_eq!(
        database.migrate().expect("upgraded"),
        schema::SCHEMA_VERSION
    );
    assert_eq!(
        database.counts(repository_id).expect("counts").files,
        3,
        "existing rows survive the migration"
    );
    assert!(database
        .investigations(repository_id, None, 10)
        .expect("investigations readable")
        .is_empty());
}

#[test]
fn relationship_queries_are_bounded() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("stored");
    let rows = database
        .relationships(repository_id, None, None, Some("contains"), 1)
        .expect("relationships");
    assert_eq!(rows.len(), 1, "the limit is honoured");
}

#[test]
fn upgrades_a_version_five_database_to_coverage_imports() {
    let (database, repository_id) = database();
    database
        .store_index(repository_id, &payload())
        .expect("stored");
    database
        .connection()
        .execute_batch(
            "ALTER TABLE imports DROP COLUMN names_json;
                 DROP TABLE architecture_evaluations;
                 DROP TABLE coverage_line_records;
             DROP TABLE coverage_file_records;
             DROP TABLE coverage_imports;",
        )
        .expect("v6 tables dropped");
    set_user_version(database.connection(), 5).expect("downgraded to version 5");

    assert_eq!(
        database.migrate().expect("upgraded"),
        schema::SCHEMA_VERSION
    );
    assert_eq!(
        database.counts(repository_id).expect("counts").files,
        3,
        "existing rows survive the migration"
    );
    assert!(database
        .coverage_imports(repository_id, 10)
        .expect("coverage readable")
        .is_empty());
}

#[test]
fn stores_coverage_imports_with_file_and_line_records() {
    use codecursor_storage::types::{NewCoverageFile, NewCoverageImport};

    let (database, repository_id) = database();
    let input = NewCoverageImport {
        format: "lcov".to_string(),
        fingerprint: "abc123".to_string(),
        revision: Some("sha".to_string()),
        source_path: "coverage.lcov".to_string(),
        file_count: 1,
        lines_total: 2,
        lines_hit: 1,
        diagnostics_json: "[]".to_string(),
        files: vec![NewCoverageFile {
            path: "src/a.ts".to_string(),
            report_path: "C:/ci/src/a.ts".to_string(),
            remap_status: "mapped".to_string(),
            lines_total: 2,
            lines_hit: 1,
            lines: vec![(1, 1), (2, 0)],
        }],
    };
    let id = database
        .store_coverage_import(repository_id, &input)
        .expect("stored");
    let stored = database
        .coverage_import(id)
        .expect("read")
        .expect("present");
    assert_eq!(stored.lines_total, 2);
    assert_eq!(stored.revision.as_deref(), Some("sha"));
    let files = database.coverage_files(id).expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].remap_status, "mapped");
    assert_eq!(files[0].report_path, "C:/ci/src/a.ts");
    let lines = database.coverage_lines(id, 100).expect("lines");
    assert_eq!(lines.len(), 2);
    assert_eq!(
        database
            .coverage_imports(repository_id, 10)
            .expect("list")
            .len(),
        1
    );
    database.remove_repository(repository_id).expect("removed");
    assert!(database
        .coverage_imports(repository_id, 10)
        .expect("list")
        .is_empty());
}
