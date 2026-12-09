# CodeCursor v0.7.0 - API Contracts

All analysis goes through the shared `AppService`. The Tauri contract is **41 commands** after this increment:
`serialize_architecture_policy` for the visual rule editor, and `change_radar` / `import_coverage` for the Change
Radar screen. Saved investigations are still not exposed to the desktop.

## Tauri - change intelligence

```rust
#[tauri::command(rename_all = "camelCase")]
fn change_radar(state, repository_id: i64, base: Option<String>, target: Option<String>,
    staged: bool, depth: usize, coverage_path: Option<String>) -> CommandResult<ChangeRadarView>;
#[tauri::command(rename_all = "camelCase")]
fn import_coverage(state, repository_id: i64, path: String) -> CommandResult<CoverageReport>;
```

`change_radar` imports the coverage report first when a path is given, then calls
`AppService::change_radar`; no analysis happens in the Tauri layer. TypeScript:
`api.changeRadar(...)` and `api.importCoverage(...)`.

## Tauri - architecture

```rust
#[tauri::command(rename_all = "camelCase")]
fn serialize_architecture_policy(policy: Policy) -> CommandResult<PolicyText>;
```

`Policy` is the typed model (layers and rules) and `PolicyText` is `{ text, valid, diagnostics, policy }`.
The handler delegates to `codecursor_app::architecture::policy_text`, which calls the architecture crate's
`serialize_policy` and re-parses the result. TypeScript: `api.serializeArchitecturePolicy(policy)` returning
`PolicyText`.

## AppService - saved investigations (`crates/app/src/investigations.rs`)

```rust
pub fn save_investigation(&self, repository_id: i64, input: &NewInvestigation)
    -> Result<InvestigationDetail>;
pub fn investigations(&self, repository_id: i64, kind: Option<&str>)
    -> Result<Vec<InvestigationSummary>>;
pub fn investigation(&self, id: i64) -> Result<Option<InvestigationDetail>>;
pub fn update_investigation(&self, id: i64, title: Option<&str>, description: Option<&str>)
    -> Result<bool>;
pub fn delete_investigation(&self, id: i64) -> Result<bool>;
```

| Type | Shape |
| --- | --- |
| `NewInvestigation` | kind, title, description, revision?, run_id?, payload_version, payload_json, evidence[] |
| `NewEvidence` | evidence_type, path?, start_line?, end_line?, symbol?, commit_sha?, relationship?, classification, label |
| `SavedInvestigation` | id, repository_id, kind, title, description, created_at, updated_at, revision?, run_id?, payload_version, payload_json |
| `InvestigationEvidence` | id, investigation_id, evidence_type, path?, start_line?, end_line?, symbol?, commit_sha?, relationship?, classification, label |
| `InvestigationSummary` | investigation, evidence count, stale |
| `InvestigationDetail` | investigation, evidence[], stale |

Validation: kind and title must be non-empty, `payload_version >= 1`. `stale` is true unless the saved `run_id`
equals the repository's latest index run.

## Database (`crates/storage`)

`save_investigation(repository_id, input) -> i64`, `investigations(repository_id, kind, limit)`,
`investigation(id)`, `investigation_evidence(id)`, `investigation_evidence_count(id)`,
`update_investigation(id, title, description) -> bool`, `delete_investigation(id) -> bool`.
All queries are parameterised; the list is `LIMIT`-bounded (1..500).

## CLI

Unchanged in this increment: `architecture-check`, `change-impact`, `coverage-import`, `investigate`, `flow`, `drift`
and the existing commands. An `investigations` CLI command is deferred with its UI.
