use codecursor_runtime::{RuntimeDataset, RuntimeMapping, RuntimeSpan, RuntimeTrace};
use codecursor_storage::runtime::RuntimeStore;
use codecursor_storage::runtime_schema::RUNTIME_SCHEMA_VERSION;

const TRACE: &str = "5b8efff798038103d269b633813fc60c";

fn dataset(repository_id: i64, fingerprint: &str) -> RuntimeDataset {
    RuntimeDataset {
        repository_id,
        name: "fixture".to_string(),
        import_source: "file".to_string(),
        format: "otlp-json".to_string(),
        fingerprint: fingerprint.to_string(),
        status: "complete".to_string(),
        diagnostics_json: "[]".to_string(),
        ..RuntimeDataset::default()
    }
}

fn span(id: &str, parent: Option<&str>, start: u64, end: u64) -> RuntimeSpan {
    RuntimeSpan {
        trace_id: TRACE.to_string(),
        span_id: id.to_string(),
        parent_span_id: parent.map(str::to_string),
        name: "op".to_string(),
        kind: "server".to_string(),
        start,
        end,
        duration: end.saturating_sub(start),
        service: Some("checkout".to_string()),
        operation: Some("GET /checkout".to_string()),
        status_code: "ok".to_string(),
        resource_attributes_json: "{}".to_string(),
        scope_json: "{}".to_string(),
        attributes_json: "{}".to_string(),
        events_json: "[]".to_string(),
        links_json: "[]".to_string(),
        ..RuntimeSpan::default()
    }
}

fn spans() -> Vec<RuntimeSpan> {
    vec![
        span("00f067aa0ba902b7", None, 1_000, 5_000),
        span("00f067aa0ba902b8", Some("00f067aa0ba902b7"), 1_500, 3_000),
    ]
}

fn traces() -> Vec<RuntimeTrace> {
    vec![RuntimeTrace {
        trace_id: TRACE.to_string(),
        root_span_id: Some("00f067aa0ba902b7".to_string()),
        start: 1_000,
        end: 5_000,
        duration: 4_000,
        root_service: Some("checkout".to_string()),
        status: "ok".to_string(),
        span_count: 2,
        ..RuntimeTrace::default()
    }]
}

fn mapping() -> RuntimeMapping {
    RuntimeMapping {
        span_id: "00f067aa0ba902b7".to_string(),
        target_type: "file".to_string(),
        target_id: "src/a.ts".to_string(),
        method: "exact_path".to_string(),
        confidence: "EXACT_SOURCE".to_string(),
        source_path: Some("src/a.ts".to_string()),
        source_line: Some(2),
        ..RuntimeMapping::default()
    }
}

#[test]
fn fresh_database_has_the_runtime_schema() {
    let store = RuntimeStore::open_in_memory().expect("store");
    assert_eq!(
        store.schema_version().expect("version"),
        RUNTIME_SCHEMA_VERSION
    );
    assert_eq!(store.migrate().expect("idempotent"), RUNTIME_SCHEMA_VERSION);
    assert_eq!(store.expected_schema_version(), RUNTIME_SCHEMA_VERSION);
}

#[test]
fn stores_queries_and_deletes_a_dataset() {
    let store = RuntimeStore::open_in_memory().expect("store");
    let id = store
        .insert_dataset(&dataset(1, "fp"), &traces(), &spans(), &[mapping()])
        .expect("inserted");

    let stored = store.dataset(id).expect("read").expect("present");
    assert_eq!(stored.trace_count, 1);
    assert_eq!(stored.span_count, 2);
    assert_eq!(stored.service_count, 1, "counts are computed from the rows");
    assert_eq!(store.datasets(1, 10).expect("list").len(), 1);
    assert!(
        store.datasets(2, 10).expect("isolation").is_empty(),
        "another repository sees nothing"
    );
    assert_eq!(store.traces(id, 10, 0).expect("traces").len(), 1);
    assert_eq!(store.spans_of_trace(id, TRACE).expect("spans").len(), 2);
    assert_eq!(store.span_count(id).expect("count"), 2);
    assert_eq!(store.mappings(id, 10).expect("mappings").len(), 1);
    assert!(store.storage_bytes().expect("bytes") > 0);

    assert!(store.delete_dataset(id).expect("deleted"));
    assert!(store.dataset(id).expect("gone").is_none());
    assert!(!store.delete_dataset(id).expect("second delete"));
    assert!(store.spans_of_trace(id, TRACE).expect("spans").is_empty());
}

#[test]
fn duplicate_fingerprints_are_rejected_per_repository() {
    let store = RuntimeStore::open_in_memory().expect("store");
    store
        .insert_dataset(&dataset(1, "same"), &[], &[], &[])
        .expect("first");
    assert!(
        store
            .insert_dataset(&dataset(1, "same"), &[], &[], &[])
            .is_err(),
        "a repeated import is detected, not multiplied"
    );
    assert!(store
        .dataset_by_fingerprint(1, "same")
        .expect("lookup")
        .is_some());
    assert!(
        store
            .insert_dataset(&dataset(2, "same"), &[], &[], &[])
            .is_ok(),
        "another repository may have the same content"
    );
}

#[test]
fn rejects_invalid_identity_and_reversed_times() {
    let store = RuntimeStore::open_in_memory().expect("store");
    let mut invalid = spans();
    invalid[0].span_id = "not-a-span".to_string();
    assert!(store
        .insert_dataset(&dataset(1, "fp1"), &[], &invalid, &[])
        .is_err());

    let mut reversed = spans();
    reversed[0].start = 10;
    reversed[0].end = 5;
    assert!(store
        .insert_dataset(&dataset(1, "fp2"), &[], &reversed, &[])
        .is_err());
    assert_eq!(
        store.datasets(1, 10).expect("list").len(),
        0,
        "a rejected import stores nothing"
    );
}

#[test]
fn reopens_a_file_database() {
    let directory = std::env::temp_dir().join(format!(
        "codecursor-runtime-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("directory");
    let path = directory.join("runtime.db");
    {
        let store = RuntimeStore::open(&path).expect("open");
        store
            .insert_dataset(&dataset(1, "fp"), &traces(), &spans(), &[])
            .expect("insert");
    }
    {
        let store = RuntimeStore::open(&path).expect("reopen");
        assert_eq!(store.datasets(1, 10).expect("list").len(), 1);
        assert_eq!(store.traces(1, 10, 0).expect("traces").len(), 1);
        assert_eq!(store.span_count(1).expect("count"), 2);
    }
    let _ = std::fs::remove_dir_all(&directory);
}
