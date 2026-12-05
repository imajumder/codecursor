# Development

## Prerequisites

- Windows 10 or 11 (x64)
- Rust 1.80 or newer, MSVC toolchain (`x86_64-pc-windows-msvc`)
- Node.js 20 or newer
- Git (needed for the git intelligence tests and for the git history feature)
- WebView2 runtime (present by default on current Windows builds)

## Build

```powershell
# library workspace (crates/*)
cargo build --offline

# command line interface
cargo build --offline --release -p codeatlas-cli

# frontend
cd ui
npm install
npm run build

# desktop application
cd ../src-tauri
cargo build --offline
```

The `--offline` flag matters on this machine: the crate registry is not reachable, so only cached crates can be used.
The workspace build does not include `src-tauri`, which is its own workspace root; build it separately.

## Test

```powershell
cargo test --workspace --offline

# a single crate
cargo test --offline -p codeatlas-graph

# frontend type check
cd ui; npm run typecheck
```

The tests use real temporary directories and a real temporary git repository; nothing is mocked out. Integration tests
create a fixture repository, index it and assert on the produced counters, findings and graph facts.

## Run

```powershell
# desktop, with a Vite dev server on http://localhost:1420
cd src-tauri
cargo run

# or serve the built frontend
cd ui
npm run dev
```

When the frontend runs in a plain browser tab the Tauri bridge is absent; the UI then shows a backend notice instead of
fake data. Use the CLI to explore the same index without a UI.

## Package

```powershell
cd ui; npm run build
cd ../src-tauri; cargo build --offline --release
```

The release build produces `src-tauri/target/release/codeatlas-desktop.exe`. The NSIS installer is configured in
`src-tauri/tauri.conf.json` (`bundle.targets = ["nsis"]`); producing it requires the Tauri bundler (see
PROJECT_STATUS.md for what has been verified in this environment).

## Layout

```
crates/core        domain types
crates/sqlite      winsqlite3 FFI wrapper
crates/scanner     walk, gitignore, hashing
crates/language    structural parsers + tests
crates/resolver    import resolution
crates/graph       dependency graph, cycles, impact
crates/storage     schema, writes, reads, FTS5
crates/search      query parsing and ranking
crates/gitintel    git CLI history
crates/quality     rules and health score
crates/indexer     pipeline orchestration
crates/ai          HTTP transport, grounding, offline answers
crates/app         service layer used by UI and CLI
crates/cli         codeatlas binary
src-tauri          desktop shell (own workspace)
ui                 React frontend
scripts            icon generation
```

## Conventions

- No fabricated data: an analyser that cannot determine a fact reports `unresolved`, `partial`, `unsupported` or a
  diagnostic.
- Every new screen reads its data through `codeatlas-app`, never directly from SQL.
- `cargo fmt` and `cargo clippy --offline --workspace --all-targets` must stay clean before a change is proposed.
- New behaviour needs a test that would fail without it. Test names describe the behaviour, not the function.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `schannel SEC_E_NO_CREDENTIALS` during a build | Cargo tried to reach crates.io | Add `--offline` |
| `error: no matching package named ...` | The crate is not in the local registry cache | Use a cached alternative and document the substitution |
| `spawn EPERM` while running `vite build` | The sandbox blocks the esbuild child process | Run the build outside the sandbox or with full access, and point `TEMP` inside the workspace |
| Assistant answers "Provider unavailable" | No runtime listening on the configured base URL | Start Ollama or LM Studio, or leave the assistant disabled |
| `TlsUnsupported` from the assistant | An `https://` base URL was configured | Use a local HTTP runtime or an HTTP proxy |
