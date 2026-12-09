# CodeCursor v0.7.0 - Release Checklist

Nothing is published without explicit authorization. The release scope is not complete.

## Code and data
- [x] Schema v5 migration is additive and transactional.
- [x] Migration v4 -> v5 covered by a test; v1 upgrade fixture still reaches the current schema.
- [x] Existing repositories, history, settings and conversations preserved.
- [x] No duplicate source of truth (evidence references existing entities).
- [x] Shared service layer used (no React analysis).
- [ ] All phases of the v0.7.0 plan complete.

## Verification
- [x] `cargo test --workspace --offline` - 212 passed
- [x] `cargo fmt --all --check`
- [x] `cargo clippy --offline --workspace --all-targets` - no warnings
- [x] `cd ui; npx tsc --noEmit`
- [x] `cd ui; node scripts/check-contract.mjs` - 45/45/45
- [x] `cd ui; node scripts/check-i18n.mjs` - 684/684
- [x] `cd ui; node scripts/check-theme.mjs` - 15 tokens
- [x] `cd ui; npx vite build`
- [ ] Manual dark/light and resize review (no interactive window in this environment).

## Version and documentation
- [x] Version 0.7.0 synchronised (Cargo, Tauri, UI, NSIS, install.ps1).
- [x] CHANGELOG.md 0.7.0 entry.
- [x] RELEASE_NOTES.md 0.7.0 section.
- [x] PROJECT_STATUS.md 0.7.0 section.
- [x] README.md investigation workspace row.
- [x] In-app Documentation updated for the six new screens.
- [x] docs/v0.7.0 documents created.

## Distribution
- [x] Desktop release build for 0.7.0.
- [x] NSIS installer and SHA-256 checksum for 0.7.0 (`dist/CodeCursor-Setup-x64.exe`, 4 002 518 bytes,
  `EA8532C8E8E9036D6AE55431F35620E93213FE3138815C5D19D313830C746FFF`).
- [x] Install and upgrade procedure executed (0.6.0 removed, 0.7.0 installed, registry and executable verified).
- [ ] Push/tag/public release - only with explicit authorization.
