# CodeCursor v0.8.0 - Security and Privacy

Runtime telemetry is untrusted input, may contain personal data and secrets, and may be large. The repository
code is never executed while handling it.

## Threat model

| Threat | Mitigation |
| --- | --- |
| Malformed or hostile OTLP JSON | Typed decoding, structural validation, per-field limits, rejection with diagnostics |
| Oversized payload or span flood | Request/file size, span count, attribute and event limits; import rejects or records partial status |
| Path traversal through telemetry paths | Telemetry paths are only matched against indexed paths; no filesystem access from telemetry; candidates escaping the root are rejected |
| Ambiguous source mapping presented as fact | Deterministic precedence; ties are UNMAPPED with the candidates listed |
| Prompt injection in attributes/exception text | Telemetry is framed as untrusted evidence in the AI prompt; never treated as instructions |
| Secrets or personal data in attributes | Sensitive-key redaction, configurable exclusions, bounded storage, no default export of attributes |
| Receiver exposed to the network | Disabled by default, loopback only, bearer token, explicit start/stop, socket released on exit |
| Duplicate imports inflating samples | Content fingerprint and explicit duplicate handling |
| Database corruption on crash | Transactional imports, WAL-style SQLite journaling, recoverable runtime DB with its own version |
| Cross-repository data leakage | Every runtime row is scoped by repository or dataset; comparisons validate both datasets |
| AI exfiltration of telemetry | No automatic transmission; explicit consent; bounded Rust-built context |

## Import limits (defaults, configurable constants)

| Limit | Value |
| --- | --- |
| Request / file size | 50 MiB |
| Spans per dataset | 500 000 |
| Attributes per span/resource | 128 |
| Attribute value size | 8 KiB |
| Attribute nesting depth | 4 |
| Events per span | 64 |
| Links per span | 64 |
| Trace depth | 128 |
| Graph nodes per query | 500 |
| Page size | 50 (max 500) |

Exceeding a limit rejects the record with a diagnostic; the dataset is marked `partial`, never silently complete.

## Attribute handling

- Only OpenTelemetry value types are stored (`str`, `bool`, `int`, `double`, `bytes`, `array`, `kvlist`) as bounded JSON.
- Keys matching sensitive patterns (`authorization`, `cookie`, `set-cookie`, `token`, `secret`, `password`, `api-key`,
  `apikey`, `session`, `credential`, `private-key`) are stored as `[redacted]`.
- Users may add exclusion keys or regexes in `.codecursor/runtime.toml`; excluded keys are dropped, not stored.
- Request/response bodies are not retained by default.
- Raw telemetry is never written to logs; diagnostics name counts, IDs and limits only.

## AI privacy

- Runtime context is constructed in Rust and bounded (selected trace, span hierarchy, mappings, aggregates).
- No telemetry is sent to a remote provider without an explicit user action that names the destination.
- Local providers remain fully supported; the deterministic runtime screens work with no AI configured.
- The model can never start a receiver, edit source, or execute commands.

## Receiver security

Disabled by default; binds `127.0.0.1` only; ephemeral port; per-session bearer token; size, span and rate limits;
accepted/rejected counters; orderly shutdown that flushes writes and releases the socket; no LAN exposure without a
separate future design.

## Storage and deletion

- The runtime database is separate from the repository index, versioned independently, and deletable per dataset.
- Retention (age, disk size, spans per dataset) is user-configured with a preview before pruning.
- Deleting a dataset cascades to traces, spans, mappings and diagnostics.

## What is not claimed

- No formal security audit has been performed.
- TLS for the local receiver is out of scope because it is loopback-only.
- Telemetry is only as trustworthy as its exporter; CodeCursor records what was observed, not what is true.
