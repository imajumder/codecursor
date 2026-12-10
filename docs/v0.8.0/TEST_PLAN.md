# CodeCursor v0.8.0 - Test Plan

## Baseline to protect

The v0.7.0 suite: **234 Rust tests passed** (1 ignored network test), clippy clean, rustfmt clean, contract
75/75/75, i18n 1041/1041, theme 15/15. No existing test may be deleted or weakened.

## Fixtures (OTLP JSON)

| Fixture | Expected assertion |
| --- | --- |
| Single-span trace | 1 trace, 1 span, root derived, dataset counts |
| Parent/child trace | Hierarchy, inclusive/exclusive durations |
| Multiple services + resources | Service grouping, resource attributes separated |
| Multiple instrumentation scopes | Scope metadata preserved per span |
| Error span | Status error + description, error analytics |
| Span events and links | Bounded storage, inspector groups |
| Missing source location | UNMAPPED with diagnostic, no fake action |
| Exact source location | EXACT_SOURCE mapping to the indexed file/line |
| Ambiguous source location | UNMAPPED, candidates listed, never an arbitrary pick |
| Invalid trace / span ID | Span rejected with diagnostic |
| Invalid timestamp | Span rejected (`start > end`) |
| Invalid parent reference | Recorded as external parent, not a false child |
| Oversized payload | Rejected at the limit |
| Malformed JSON | Import fails with a line/shape diagnostic, nothing stored |
| Sensitive attributes | Redacted before storage |
| Partial dataset | Status `partial`, rejected count recorded, valid spans stored |
| Duplicate import | Fingerprint detected, policy applied |

## Unit tests (`codecursor-runtime`)

- Hex ID validation (length, charset, all-zero).
- Decimal-string 64-bit parsing without precision loss.
- AnyValue decoding for every type, including nested arrays/kvlists and depth limits.
- Attribute limits: count, size, depth, redaction.
- Timestamp and duration arithmetic.
- Hierarchy: root detection, orphan parents, cycles in parent references.
- Inclusive/exclusive duration, overlapping children union, inconsistent timings.
- Percentiles: median, p90, p95 with known samples; small-sample marking; nearest-rank edge cases.
- Error rate and service/operation grouping.
- Fingerprint stability across formatting and ordering.
- Path normalization (Windows, Linux container, absolute, relative, prefix mapping, traversal rejection).
- Attribute alias normalization (canonical + deprecated).
- Matching precedence and ambiguity.
- Comparison classifications and compatibility checks.

## Storage tests

- Fresh runtime database creation and schema version.
- Reopen after close.
- Migration from an older runtime schema.
- Failed migration leaves the database usable.
- Dataset insert transaction and rollback.
- Duplicate fingerprint.
- Dataset, trace and span retrieval.
- Mapping persistence.
- Dataset deletion cascade.
- Repository isolation.
- Retention preview and pruning.
- Recovery after an interrupted write.

## Service integration tests (`crates/app/tests`)

Import fixture -> list datasets -> query traces -> get trace -> correlate -> performance -> compare -> delete, all
through `AppService` with an in-memory runtime database.

## Receiver tests

Loopback binding only, token required (401 without/with a wrong token), valid JSON accepted, invalid content type
415, malformed payload 400, oversized 413, rate limit 429, repeated submission, cancellation, shutdown releases the
socket, accepted spans flushed.

## CLI tests

`runtime import`, `runtime datasets`, `runtime trace`, `runtime graph`, `runtime performance`, `runtime compare` with
`--json` on the fixture repository.

## Frontend

A repeatable interaction runner (Vitest + Testing Library or Playwright) is **not available offline** in this
environment - the npm cache contains metadata only. Until it is installed:
- typecheck, production bundle, command contract, i18n and theme parity are enforced;
- runtime screen interactions (waterfall selection, graph mode switching, filters, dataset deletion, receiver panel)
  are listed here as **unverified** and must not be claimed as tested;
- dark/light and responsive review is done in the in-app browser against the dev server.

## Regression and release

- Full workspace suite after each phase.
- Contract check after every command addition.
- i18n parity after every UI string.
- Performance harness numbers recorded, not estimated.
- Installer built and installed before any release claim.
