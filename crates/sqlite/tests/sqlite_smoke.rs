use codecursor_sqlite::{Connection, Value};

#[test]
fn opens_memory_database_and_reports_version() {
    let conn = Connection::open_in_memory().expect("open");
    assert!(!Connection::version().is_empty());
    assert_eq!(conn.path(), ":memory:");
}

#[test]
fn binds_parameters_without_string_concatenation() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT)")
        .unwrap();
    conn.execute(
        "INSERT INTO notes(body) VALUES (?1)",
        &[Value::from("hello")],
    )
    .unwrap();
    let injected = "x'); DROP TABLE notes; --";
    conn.execute(
        "INSERT INTO notes(body) VALUES (?1)",
        &[Value::from(injected)],
    )
    .unwrap();

    let count = conn
        .query_scalar_i64("SELECT count(*) FROM notes", &[])
        .unwrap();
    assert_eq!(count, 2);
    let stored: String = conn
        .query_optional("SELECT body FROM notes WHERE id = 2", &[], |row| {
            row.text(0)
        })
        .unwrap()
        .unwrap();
    assert_eq!(stored, injected);
}

#[test]
fn supports_fts5_full_text_search() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE VIRTUAL TABLE docs USING fts5(path UNINDEXED, body);
         INSERT INTO docs(path, body) VALUES ('src/auth.ts', 'export function authenticate(user)');",
    )
    .unwrap();
    let hits: Vec<String> = conn
        .query_all(
            "SELECT path FROM docs WHERE docs MATCH ?1 ORDER BY rank",
            &[Value::from("authenticate")],
            |row| row.text(0),
        )
        .unwrap();
    assert_eq!(hits, vec!["src/auth.ts".to_string()]);
}

#[test]
fn transactions_roll_back_on_drop() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE t(v INTEGER)").unwrap();
    {
        let tx = conn.transaction().unwrap();
        tx.execute("INSERT INTO t(v) VALUES (?1)", &[Value::from(1)])
            .unwrap();
    }
    let count = conn
        .query_scalar_i64("SELECT count(*) FROM t", &[])
        .unwrap();
    assert_eq!(count, 0);

    let tx = conn.transaction().unwrap();
    tx.execute("INSERT INTO t(v) VALUES (?1)", &[Value::from(2)])
        .unwrap();
    tx.commit().unwrap();
    let count = conn
        .query_scalar_i64("SELECT count(*) FROM t", &[])
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn reports_sql_errors_instead_of_panicking() {
    let conn = Connection::open_in_memory().unwrap();
    let err = conn
        .execute_batch("SELECT * FROM missing_table")
        .unwrap_err();
    assert!(
        format!("{err}").contains("missing_table"),
        "unexpected error: {err}"
    );
}

#[test]
fn readonly_queries_are_single_and_cannot_write() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE t(v INTEGER); INSERT INTO t(v) VALUES (1),(2),(3);")
        .unwrap();

    let result = conn
        .query_readonly("SELECT v FROM t ORDER BY v", 10)
        .expect("select");
    assert_eq!(result.columns, vec!["v".to_string()]);
    assert_eq!(result.rows.len(), 3);
    assert!(!result.truncated);

    let limited = conn
        .query_readonly("SELECT v FROM t ORDER BY v", 2)
        .expect("limited");
    assert_eq!(limited.rows.len(), 2);
    assert!(limited.truncated);

    assert!(conn
        .query_readonly("WITH x AS (SELECT 1 AS n) SELECT n FROM x", 10)
        .is_ok());

    for sql in [
        "INSERT INTO t(v) VALUES (9)",
        "UPDATE t SET v = 0",
        "DELETE FROM t",
        "DROP TABLE t",
        "PRAGMA user_version = 1",
        "ATTACH DATABASE ':memory:' AS other",
    ] {
        assert!(
            conn.query_readonly(sql, 10).is_err(),
            "{sql} must be rejected"
        );
    }
    assert!(conn.query_readonly("SELECT 1; DROP TABLE t", 10).is_err());

    let count = conn
        .query_scalar_i64("SELECT count(*) FROM t", &[])
        .unwrap();
    assert_eq!(count, 3, "nothing was written");
}
