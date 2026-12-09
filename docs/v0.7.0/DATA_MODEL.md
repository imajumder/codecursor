# CodeCursor v0.7.0 - Data Model

## Schema v5 (implemented, additive)

```sql
CREATE TABLE saved_investigations (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,                -- change | incident | data_flow | architecture_drift | archaeology | test_analysis | ai_investigation
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    revision TEXT,                    -- git revision the snapshot describes, when known
    run_id INTEGER,                   -- index run the snapshot was computed from
    payload_version INTEGER NOT NULL,  -- version of the JSON snapshot shape
    payload_json TEXT NOT NULL         -- the saved result, not a copy of the repository graph
);
CREATE INDEX saved_investigations_repository ON saved_investigations(repository_id, updated_at);

CREATE TABLE investigation_evidence (
    id INTEGER PRIMARY KEY,
    investigation_id INTEGER NOT NULL REFERENCES saved_investigations(id) ON DELETE CASCADE,
    evidence_type TEXT NOT NULL,       -- file | symbol | relationship | commit | finding | endpoint | test
    path TEXT,
    start_line INTEGER,
    end_line INTEGER,
    symbol TEXT,
    commit_sha TEXT,
    relationship TEXT,
    classification TEXT NOT NULL,      -- DIRECT | PARSED | INFERRED | OBSERVED | UNKNOWN
    label TEXT NOT NULL
);
CREATE INDEX investigation_evidence_investigation ON investigation_evidence(investigation_id);
```

## Rules

- The graph is never copied into an investigation: evidence rows are pointers to repository identities.
- A saved investigation keeps its `run_id` and `revision`; the service marks it `stale` when the latest index
  run differs, and never refreshes it silently.
- Deleting an investigation cascades to its evidence; deleting a repository cascades to both.
- Existing v4 data (repositories, files, history, settings, conversations) is untouched by migration 5.

## Schema v6 (implemented)

```sql
CREATE TABLE coverage_imports (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    format TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    revision TEXT,
    imported_at TEXT NOT NULL,
    source_path TEXT NOT NULL,
    file_count INTEGER NOT NULL,
    lines_total INTEGER NOT NULL,
    lines_hit INTEGER NOT NULL,
    diagnostics_json TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE coverage_file_records (
    id INTEGER PRIMARY KEY,
    import_id INTEGER NOT NULL REFERENCES coverage_imports(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    report_path TEXT NOT NULL,
    remap_status TEXT NOT NULL,
    lines_total INTEGER NOT NULL,
    lines_hit INTEGER NOT NULL
);
CREATE TABLE coverage_line_records (
    id INTEGER PRIMARY KEY,
    import_id INTEGER NOT NULL REFERENCES coverage_imports(id) ON DELETE CASCADE,
    file_path TEXT NOT NULL,
    line INTEGER NOT NULL,
    hits INTEGER NOT NULL
);
```

- A path is the stable file identity: file rows are replaced by every snapshot, so a foreign key to `files` would not
  survive a reindex. `report_path` preserves what the report wrote and `remap_status` is `mapped`, `unmatched` or
  `ambiguous`.
- Imports are never merged: each keeps its revision, fingerprint and timestamp, and comparison is explicit.

## Deferred

Test entities, archaeology caches and AI investigation context are specified but not created until their features are
implemented.
