# CodeCursor v0.8.0 - Source Correlation

## Goal

Turn observed spans into verified pointers to the existing repository index, or leave them explicitly unmapped.
A trace never causes a file to be read from disk: telemetry paths are only candidates matched against already
indexed paths.

## Code attributes

| Canonical field | Standard attributes | Deprecated aliases |
| --- | --- | --- |
| file path | `code.file.path` | `code.filepath` |
| function | `code.function.name` | `code.function` |
| line | `code.line.number` | `code.lineno` |
| column | `code.column.number` | `code.column` |
| stack trace | `code.stacktrace` | - |

Deprecated names are normalized into the canonical fields; nothing is discarded. The attribute keys are also
readable from the span attributes, the span events' exception attributes and (for the file path) resource attributes.

## Configuration: `.codecursor/runtime.toml`

Validated by Rust (`codecursor-runtime::correlate`) and saved per repository. Unknown keys are rejected with a
message; every key is optional.

```toml
[runtime.source_attributes]
file_path = ["code.file.path", "code.filepath", "source.file"]
function_name = ["code.function.name", "code.function"]
line_number = ["code.line.number", "code.lineno"]
column_number = ["code.column.number", "code.column"]

[[runtime.path_mappings]]
from = "/app/src"
to = "src"

[[runtime.path_mappings]]
from = "/workspace/project/src"
to = "src"

[[runtime.services]]
name = "user-api"
repository = "current"

[[runtime.services]]
name = "payment-worker"
repository = "current"
module = "crates/payments"
```

## Path normalization

1. Replace `\` with `/`; collapse repeated separators; strip `./`.
2. Strip a Windows drive prefix (`C:`) into a separate candidate form.
3. Apply the longest matching `path_mappings.from` prefix (explicit user configuration wins).
4. Produce candidate forms: mapped path, original path, and path without drive.
5. Resolve `..` segments; **reject any candidate that escapes the repository root**.
6. Match candidates only against indexed file paths (exact, then unique suffix).

Telemetry paths are never joined to the repository root to read a file. No path traversal is possible because no
filesystem access happens at all.

## Matching precedence (deterministic)

| Priority | Method | Confidence |
| --- | --- | --- |
| 1 | Explicit path mapping, exact indexed path | EXACT_SOURCE |
| 2 | Exact normalized repository-relative path | EXACT_SOURCE |
| 3 | Line inside a unique indexed symbol's range | EXACT_SOURCE |
| 4 | Unique function/symbol name within the candidate file set | UNIQUE_SYMBOL |
| 5 | Manually mapped `service.name` | SERVICE_MAPPED |
| 6 | Documented heuristic (unique basename suffix) | INFERRED |
| 7 | Nothing matched, or several candidates tied | UNMAPPED |

Rules:

- A tie between candidates is **never** broken arbitrarily: the result is UNMAPPED with a diagnostic listing the
  candidates.
- A line is mapped to a symbol only if it lies within that symbol's `[line_start, line_end]`; otherwise the mapping is
  file-level with a diagnostic.
- Function-name matching uses the qualified name when the instrumentation provides one; a bare name that appears in
  more than one file is ambiguous and left unmapped.

## Revision handling

- The dataset records `source_revision` (when the exporter provides it) and `indexed_revision` (repository HEAD at
  import).
- When `source_revision` is known and differs from the current indexed revision, line-level mappings are not
  presented as verified: file-level mappings are classified as INFERRED with a revision-mismatch diagnostic, and
  the UI explains that source locations may have moved.
- Without historical index evidence, CodeCursor never pretends a historical line maps to the current source.
- A dataset whose revision is unknown is labelled "unknown revision", not assumed current.

## Service mapping

`service.name` values are shown as service nodes. A configured `[[runtime.services]]` entry associates a service with
the repository and optionally a module path; those mappings are classified SERVICE_MAPPED and shown distinctly from
discovered services. Unmapped services remain visible as runtime-only nodes - never silently dropped.

## Provenance

Every mapping stores the method, confidence, diagnostics, source path/line/function and timestamp. The inspector
shows them, and the AI context receives only mappings that exist in the database.
