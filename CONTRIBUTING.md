# Contributing

Thanks for helping improve CodeCursor. The project is a Rust workspace plus a React frontend, and every screen is backed
by real indexed data, so contributions are expected to keep that property.

## Getting started

1. Read [DEVELOPMENT.md](DEVELOPMENT.md) for the build and test commands.
2. Read [ARCHITECTURE.md](ARCHITECTURE.md) for the crate map and the indexing pipeline.
3. Run `cargo test --workspace --offline` and `cd ui; npm run typecheck` before changing anything, so you have a clean
   baseline.

## Ground rules

- **No fabricated data.** An analyser that cannot determine a fact must report `unresolved`, `partial`, `unsupported`
  or a diagnostic. Never guess a target, a symbol, a metric or a git record.
- **No placeholder UI.** A screen either shows data from `codecursor-app` or an explicit empty/loading/error state.
- **Small, verifiable increments.** Each change should compile, pass the tests and update `PROJECT_STATUS.md` when it
  changes what the product can do.
- **Document substitutions.** If a documented dependency cannot be used, record the reason and the replacement in
  ARCHITECTURE.md.

## Style

- Rust: `cargo fmt --all`; `cargo clippy --offline --workspace --all-targets`. Public items carry doc comments.
- TypeScript: strict mode is on, `noUnusedLocals` and `noUnusedParameters` are errors. Components stay typed; no `any`.
- Tests: names describe behaviour. Integration tests use temporary directories and a real git repository instead of
  mocks. New behaviour needs a test that fails without the change.

## Adding a language

1. Add the extension mapping in `crates/core/src/language.rs`.
2. Add a structural analyser in `crates/language/src` and register it in `analyze`.
3. Add import resolution in `crates/resolver/src` when the language has its own module rules.
4. Add parsing tests with real snippets, including a file that must produce a diagnostic instead of invented symbols.
5. Document the supported constructs and the known gaps in README.md.

## Adding a quality rule

1. Append a `RuleDefinition` to `RULES` in `crates/quality/src/lib.rs` with an id, name, description and severity.
2. Implement the check in `analyze`, using only indexed facts from `QualityInput`.
3. Add a test with a fixture that triggers the rule and one that must stay clean.
4. Update the rule count assertions in the storage, app and CLI tests.

## Pull requests

- Describe what the change makes possible and how you verified it.
- Include the exact commands you ran and their results.
- Keep the diff focused; unrelated formatting changes make review harder.
- Update the changelog entry under `[Unreleased]`.
