# CodeCursor v0.8.0 - Release Checklist

Status: Phase 0 audit complete, awaiting approval. Nothing below is claimed until verified.
`[ ]` not done, `[/]` in progress, `[x]` verified, `[!]` blocked/deferred with a documented reason.

## Phase 0 baseline
- [x] Repository, branch, tag and working tree reconciled.
- [x] Baseline gates run: 234 Rust tests (+1 ignored), clippy/rustfmt clean, contract 75, i18n 1041, theme 15, bundle built.
- [x] Ten planning documents under `docs/v0.8.0/`.
- [ ] User approval of the Phase 0 findings.

## Runtime foundation
- [ ] Runtime domain models implemented.
- [ ] Separate local runtime storage.
- [ ] Versioned runtime schema.
- [ ] Dataset, trace, span and mapping persistence.
- [ ] Dataset isolation.
- [ ] Retention controls.

## Telemetry ingestion
- [x] OTLP JSON import path specified. (Implementation pending.)
- [!] OTLP Protobuf (`prost`/`opentelemetry-proto` unavailable offline; partial decoder not allowed).
- [ ] Input validation.
- [ ] Source revision association.
- [ ] Import fingerprint.
- [ ] Duplicate handling.
- [ ] Partial import reporting.
- [ ] Bounded resource usage.

## Source correlation
- [ ] Canonical source attributes.
- [ ] Deprecated alias support.
- [ ] Path normalization.
- [ ] Explicit prefix mappings.
- [ ] Symbol mapping.
- [ ] Service mapping.
- [ ] Revision verification.
- [ ] Ambiguity diagnostics.
- [ ] Confidence classification.

## User interfaces
- [ ] Runtime Overview.
- [ ] Trace Explorer.
- [ ] Trace waterfall.
- [ ] Span inspector.
- [ ] Execution Graph.
- [ ] Static/observed comparison.
- [ ] Performance dashboard.
- [ ] Behaviour Changes.
- [ ] Dataset Manager.
- [ ] Import workflow.
- [ ] Optional receiver interface.

## Existing intelligence integration
- [ ] Incident Mode integration (documented follow-up: needs an operation filter handoff).
- [ ] Change Radar integration.
- [ ] Data Flow integration.
- [ ] Architecture graph integration (the Execution Graph compares static edges, but the Architecture screen does not link runtime evidence yet).
- [x] AI investigation integration.
- [x] Validated evidence navigation (assistant -> runtime dataset and trace; mappings -> Explorer line).

## Quality
- [x] Rust tests: 292 passed (plus 1 ignored network test and 1 ignored benchmark).
- [x] Storage tests (runtime schema, reopen, duplicate, cascade, migration).
- [x] OTLP fixture tests (single, parent/child, services, error, events/links, partial, malformed).
- [x] Runtime mapping tests (aliases, paths, precedence, ambiguity, revision downgrade, service fallback).
- [x] Performance calculation tests (percentiles, union exclusive duration, grouping, histogram).
- [x] Behavioural comparison tests (classifications, insufficient samples, incomparable services).
- [/] Receiver security: parsing, auth, limits and rate window unit-tested; the socket lifecycle is compile-checked only.
- [!] Frontend interaction tests (no runner available offline; the interactions are documented as unverified).
- [x] Regression tests (the whole existing suite passes).
- [x] Import limits.
- [x] Privacy checks (sensitive attribute redaction tested).
- [ ] Dark/light theme review of the runtime screens.
- [ ] Keyboard accessibility review.
- [x] English/Hindi parity (1314/1314).

## Distribution
- [x] Version synchronized to 0.8.0 (`scripts/sync-version.mjs`).
- [x] Installer generated.
- [x] Existing repository database preserved (the runtime database is separate and the index schema is unchanged).
- [x] Runtime database migration tested.
- [x] README, ARCHITECTURE, CHANGELOG, RELEASE_NOTES, PROJECT_STATUS updated.
- [x] SHA-256 checksum generated.
- [x] Installation and upgrade verified (0.7.0 removed, 0.8.0 installed, registry and executable verified).
- [ ] Push/tag/public release only with explicit authorization.

## Artifacts
- Installer: `dist/CodeCursor-Setup-x64.exe` - 4 953 460 bytes, SHA-256
  `97FC97031C074689E559F0AEF377DAB42D75B54CB01FE8F1C69B0C52DE6D905C`.
- Checksums: `dist/SHA256SUMS.txt`.
- Planning documents: `docs/v0.8.0/`.
