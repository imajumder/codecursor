# CodeCursor v0.7.0 - Security Review

## Untrusted inputs and their handling

| Input | Handling |
| --- | --- |
| Repository source | Indexed as data, never executed; secret values are redacted and never stored |
| Coverage reports | Size cap (20 MiB), entry cap (2M), validating XML subset parser, explicit errors |
| Stack traces | Size cap (1 MiB), line cap, frame cap; parsed, never executed |
| Architecture TOML | Parsed into a typed model; unknown rule types and layer references rejected with line numbers |
| Saved investigation payload | Stored as opaque JSON text; never evaluated. A future UI must render it as data (React escapes by default) |
| Revision strings | Resolved by `git rev-parse --verify` with fixed arguments; strings starting with `-` are rejected |
| Coverage file path | Explicit user-supplied path read with normal file permissions; it is not derived from repository content |

## Controls preserved

- Parameterised SQLite queries only; the read-only SQL console restrictions are untouched.
- Git subprocesses use fixed argument arrays; no shell string is built from user input.
- No repository code is executed during indexing or investigation.
- No repository content is sent to a model provider without explicit configuration; the new investigation service
  performs no AI calls.
- Secrets are detected by kind and line only; values are never stored or logged.
- Graph and report traversal is bounded (frames, files, entries, depth).
- Database writes are transactional; migrations are additive.

## Open items

- HTTPS model transport: implemented with rustls and the Mozilla root store. Certificates are always validated and
  there is no insecure mode; local HTTP runtimes still work. API keys are DPAPI-protected at rest.
- API keys are stored in the existing settings mechanism; secure OS credential storage is deferred.
- Prompt-injection hardening for the AI investigation layer is specified but not implemented.
