# CodeCursor v0.6.0 - Release Checklist

Status of this increment is marked. Nothing is published without explicit authorization.

## Code and data
- [x] Schema migration is additive and transactional.
- [x] Migration from an existing database is covered by a test.
- [x] Existing repositories, workspaces, settings, conversations and history are preserved.
- [x] No duplicate source of truth introduced.
- [x] Rust analysis stays in the shared service layer.
- [ ] All phases of the implementation plan complete (deferred phases remain).

## Verification
- [x] `cargo test --workspace --offline`
- [x] `cargo fmt --all --check`
- [x] `cargo clippy --offline --workspace --all-targets`
- [x] `cd ui; npx tsc --noEmit`
- [x] `cd ui; node scripts/check-contract.mjs`
- [x] `cd ui; node scripts/check-i18n.mjs`
- [x] `cd ui; node scripts/check-theme.mjs`
- [x] `cd ui; npx vite build`
- [ ] Manual dark/light review of every screen (no interactive window in this environment).
- [ ] Window resize check at 1100x700 and 1440x900 (no interactive window in this environment).

## Version and documentation
- [ ] Version 0.6.0 synchronised with `scripts/sync-version.mjs` (only when the release scope is final).
- [ ] CHANGELOG.md updated.
- [ ] RELEASE_NOTES.md updated.
- [ ] PROJECT_STATUS.md updated.
- [ ] README.md updated.
- [ ] In-app Documentation updated.
- [ ] docs/v0.6.0 documents updated to final status.

## Distribution
- [ ] `cargo build --offline --release --features custom-protocol` in `src-tauri`.
- [ ] NSIS installer built.
- [ ] SHA-256 checksum generated.
- [ ] Install and upgrade procedure documented and executed.
- [ ] No push, tag or public release without explicit authorization.
