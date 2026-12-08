# CodeCursor v0.6.0 - Data Model

## Existing entities (reused, not duplicated)

| Entity | Existing identity | Location |
| --- | --- | --- |
| Repository | `repositories.id`, `root`, `name` | schema v1 |
| File | `files.id`, unique `(repository_id, path)` | schema v1 |
| Symbol | `symbols.id`, `qualified_name`, `parent_symbol_id` | schema v1 |
| Import | `imports.id`, source `file_id`, `target_file_id`, `specifier`, `status` | schema v1 |
| Dependency edge | `edges` (source/target file, kind, line, status) | schema v1 |
| Git commit | `commits.id`, unique `(repository_id, sha)` | schema v1 |
| Quality finding | `quality_findings` | schema v1 |
| History frame | `history_frames` | schema v2 |
| Workspace / settings / cache | `workspaces`, `repository_settings`, `parse_cache`, `check_baselines`, `watchlist` | schema v3 |

## Schema v4 (implemented)

```sql
CREATE TABLE semantic_relationships (
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    run_id INTEGER,
    source_kind TEXT NOT NULL,
    source_ref TEXT NOT NULL,
    target_kind TEXT NOT NULL,
    target_ref TEXT NOT NULL,
    relation TEXT NOT NULL,
    detection TEXT NOT NULL,
    source_path TEXT,
    start_line INTEGER,
    end_line INTEGER,
    analyzer TEXT NOT NULL,
    analyzer_version TEXT NOT NULL,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    resolution TEXT NOT NULL,
    confidence TEXT NOT NULL,
    UNIQUE(repository_id, source_kind, source_ref, target_kind, target_ref,
           relation, source_path, start_line)
);
CREATE INDEX semantic_relationships_source
    ON semantic_relationships(repository_id, source_kind, source_ref);
CREATE INDEX semantic_relationships_target
    ON semantic_relationships(repository_id, target_kind, target_ref);
CREATE INDEX semantic_relationships_relation
    ON semantic_relationships(repository_id, relation);
```

### Field semantics

| Field | Meaning |
| --- | --- |
| `source_kind` / `target_kind` | `file`, `symbol`, `external`, `unresolved`, later `endpoint`, `service`, `test`, `rule` |
| `source_ref` / `target_ref` | Existing identity: file path, symbol qualified name, package name or import specifier |
| `relation` | `imports`, `contains`, `consumes`, later `calls`, `tests`, `handles`, `violates` |
| `detection` | How it was established, e.g. `resolved-import`, `parser-symbol` |
| `source_path`, `start_line`, `end_line` | Where the evidence is in the source |
| `analyzer`, `analyzer_version` | Which component produced it and which generation of its logic |
| `run_id` | Index run, nullable until the run id is threaded through the write call |
| `first_seen` / `last_seen` | RFC 3339 UTC timestamps; `first_seen` survives reindexing |
| `resolution` | Import resolution status (`resolved`, `partially_resolved`, `external`, ...) |
| `confidence` | `DIRECT`, `PARSED`, `INFERRED`, `OBSERVED` or `UNKNOWN` |

## Relationships written from real index facts

Inside the snapshot transaction, after files, symbols and imports are stored:

1. `file -> file` `imports` for every import with a `target_file_id`; line range from the import;
   confidence `PARSED`; resolution copied from the import.
2. `file -> external` `consumes` for imports resolved as external packages; target is the package
   or specifier; confidence `PARSED`.
3. `file -> symbol` `contains` for every stored symbol; confidence `PARSED`.

Unresolved imports are not turned into edges; the `imports` table already records the unresolved
status with provenance, and no target entity is claimed.

## Migration policy

- `PRAGMA user_version` is the version marker; `MIGRATIONS` is an ordered list applied once.
- The v4 migration only creates a table and indexes; no existing row is rewritten or deleted.
- Existing databases upgrade on open; a failed migration rolls back its transaction.
- Later v0.6.0 features add their own migrations when they land (policy snapshots, coverage
  records, saved investigations); no speculative tables are created now.

## Indexing and retention

- Relationship rows are upserted by their natural key during each snapshot, then rows not touched
  by the current snapshot are removed, so the table never accumulates stale edges.
- `imports`, `edges` and `quality_findings` are replaced per snapshot as before.
- Large queries take a `LIMIT`; the service caps it.
