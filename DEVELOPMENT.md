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
cargo build --offline --release -p codecursor-cli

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
cargo test --offline -p codecursor-graph

# frontend type check
cd ui; npm run typecheck
# frontend command contract and interface resources
cd ui; node scripts/check-contract.mjs; node scripts/check-i18n.mjs
```

If tests fail while creating a temporary directory (`Access is denied` on a `.tmp…` path), the sandbox blocks the
system temp directory. Point `TEMP` and `TMP` at a writable folder inside the workspace before running cargo or vite:

```powershell
$env:TEMP = "$PWD\.tmp-test"; $env:TMP = $env:TEMP
```

The tests use real temporary directories and a real temporary git repository; nothing is mocked out. Integration tests
create a fixture repository, index it and assert on the produced counters, findings and graph facts.

## Run

Every path below starts at the repository root. `ui/` and `src-tauri/` are siblings, so a `cd` does not carry over
from one block to the next.

```powershell
# launcher scripts (run from the repository root)
.\run.ps1            # builds if needed, then starts the desktop app
.\run.ps1 -Rebuild   # force a release build first
.\dev.ps1            # Vite dev server + debug desktop shell, hot reload
```

The same thing by hand. The release build embeds the frontend, so it needs no dev server:

```powershell
cd src-tauri
cargo build --release --offline --features custom-protocol
.\target\release\codecursor-desktop.exe
```

`--features custom-protocol` is mandatory. Tauri compiles its `dev` flag when the feature is absent, and every
`WebviewUrl::App` path then resolves against `build.devUrl`, so the packaged window requests
`http://localhost:1420` and shows a connection error instead of the bundled interface. The startup log line
`frontend: dev=false embedded=true` confirms a correct build.

A debug build (`cargo run`) uses `devUrl` from `tauri.conf.json` and therefore needs Vite running on port 1420, in a
second terminal:

```powershell
# terminal 1
cd ui
npm run dev

# terminal 2
cd src-tauri
cargo run --offline
```

If the window stays blank the dev server is not reachable; either start it or use the release build. After changing
frontend sources, run `npm run build` in `ui` before rebuilding `src-tauri`, because the assets are embedded at compile
time (`cargo clean -p codecursor-desktop --release` forces the re-embed).

When the frontend runs in a plain browser tab the Tauri bridge is absent; the UI then shows a backend notice instead of
fake data. Use the CLI to explore the same index without a UI.


## Package

```powershell
cd ui; npm run build
cd ../src-tauri; cargo build --offline --release --features custom-protocol
```

The release build produces `src-tauri/target/release/codecursor-desktop.exe`. The installer is built by the hand written
NSIS script (the Tauri bundler does not need to be installed):

```powershell
.\scripts\build-release.ps1     # contract check, typecheck, bundle, release build, makensis, SHA-256
# or just the installer step, with the exe already built
& "C:\Program Files (x86)\NSIS\makensis.exe" scripts\installer.nsi
```

`build-release.ps1` writes `dist/CodeCursor-Setup-x64.exe` and `dist/SHA256SUMS.txt`.

## Layout

```
crates/core        domain types
crates/sqlite      winsqlite3 FFI wrapper
crates/scanner     walk, gitignore, hashing, secret detection
crates/language    structural parsers + tests
crates/resolver    import resolution
crates/graph       dependency graph, cycles, impact
crates/storage     schema, writes, reads, FTS5, settings, workspaces
crates/search      query parsing and ranking
crates/gitintel    git CLI history and filters
crates/quality     rules and health score
crates/indexer     pipeline orchestration, incremental cache
crates/ai          HTTP transport, grounding, offline answers
crates/app         service layer used by UI and CLI
crates/cli         codecursor binary
src-tauri          desktop shell (own workspace)
ui                 React frontend
scripts            icon generation, version sync
```

## Conventions

- No fabricated data: an analyser that cannot determine a fact reports `unresolved`, `partial`, `unsupported` or a
  diagnostic.
- Every new screen reads its data through `codecursor-app`, never directly from SQL.
- `cargo fmt` and `cargo clippy --offline --workspace --all-targets` must stay clean before a change is proposed.
- New behaviour needs a test that would fail without it. Test names describe the behaviour, not the function.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `schannel SEC_E_NO_CREDENTIALS` during a build | Cargo tried to reach crates.io | Add `--offline` |
| `error: no matching package named ...` | The crate is not in the local registry cache | Use a cached alternative and document the substitution |
| `spawn EPERM` while running `vite build` | The sandbox blocks the esbuild child process | Run the build outside the sandbox or with full access, and point `TEMP` inside the workspace |
| Assistant answers "Provider unavailable" | No runtime listening on the configured base URL | Start Ollama or LM Studio, or leave the assistant disabled |
| TLS error from the assistant | The server certificate was rejected (expired, untrusted root, intercepting proxy) | Check the endpoint; there is no insecure mode |
| The app exits immediately with no window | The release build is a GUI binary, so startup errors are invisible without redirection | Run `.\run.ps1` (it prints the reason), or run the exe with `2> err.txt`; details also go to `%TEMP%\codecursor-crash.log` |
| `Failed to setup app: Access is denied (os error 5)` | WebView2 could not create its browser data directory | Start the app outside a sandboxed or restricted terminal; override the location with `CODECURSOR_WEBVIEW_DATA_DIR` |
| `WebView2 error: WindowsError(HRESULT(0x8000FFFF))` | WebView2 needs child processes and named pipes, which a file sandbox blocks | Launch from Explorer, the Start Menu shortcut or a normal PowerShell window |
| Blank window, process running | A debug build (`cargo run`) without Vite on port 1420 | Use the release build or `.\dev.ps1` |
| Installer stops with `Error opening file for writing: …\Programs\CodeCursor\codecursor-desktop.exe`, or says it cannot write to the install directory | The setup was started from inside the project folder, and a process started there may only write inside it; a running CodeCursor locks the same file | Copy `dist\CodeCursor-Setup-x64.exe` to Downloads or the desktop (or double click it in File Explorer) and run it there. Each attempt is logged to `%TEMP%\codecursor-install.log`; `scripts\install.ps1` installs the same files without NSIS |
| Window shows `localhost refused to connect` on port 1420 | The release build was made without `--features custom-protocol`, so `tauri` still resolves `WebviewUrl::App` against `devUrl` | Rebuild with `cargo build --release --offline --features custom-protocol`; the log must say `frontend: dev=false` |
