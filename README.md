<img src="src-tauri/icons/icon.svg" width="72" height="72" alt="">

# CodeCursor

**See the architecture behind the code.**

[![CI](https://github.com/imajumder/codecursor/actions/workflows/ci.yml/badge.svg)](https://github.com/imajumder/codecursor/actions/workflows/ci.yml)
[Latest release](https://github.com/imajumder/codecursor/releases/latest)

CodeCursor is a local-first developer intelligence platform for Windows. Point it at a repository and it builds a
Repository Intelligence Graph: every file, symbol, import and dependency edge, resolved with explicit provenance.
The desktop application, the command line interface and the test suite all read the same index database, so the
numbers you see in the UI are the numbers the analysers computed.

- Runs entirely on your machine. No account, no telemetry, no network calls unless you explicitly enable a model provider.
- Works offline, including with no AI provider configured at all.
- Never invents edges, symbols or metrics: unresolved imports stay unresolved and are reported as such.

---

## Features

| Area | What it does |
| --- | --- |
| Repository scanning | Walks the working tree, honours exclude rules and a hand written `.gitignore` matcher, hashes files and classifies languages |
| Incremental indexing | Analyses are cached per file by content hash, so unchanged files are never parsed again; the watch loop and the desktop auto-refresh reuse the cache |
| Parsing | Structural token based analysers for TypeScript, TSX, JavaScript, JSX, Python, Rust, JSON, CSS, SCSS, HTML, Markdown, Shell, TOML, YAML and SQL |
| Import resolution | Resolves relative files, index files, aliases, Rust modules, Python packages and workspace crates; classifies each import as resolved, partially resolved, unresolved, external or ambiguous |
| Repository Intelligence Graph | Path based dependency graph with cycles (strongly connected components), hubs, entry points, isolated files and neighbourhood queries |
| Architecture view | Interactive dependency graph rendered with Cytoscape: three layouts (force, concentric, layered), nodes sized by degree, neighbours highlighted on selection, inline inspector with dependents and dependencies, double-click opens the file |
| Impact analysis | Direct and transitive dependents of a file, grouped by depth, with the cycles a change could travel through; the same screen simulates deleting the file and reports the edges that would break |
| Bulk and rename simulation | Several files can be removed at once, and a rename reports every import it would require, with exact new specifiers for relative JS/TS imports |
| Dependency time-lapse | Sampled commits reconstructed one by one in temporary git worktrees: file and edge counts, cycles and health for each frame, with every commit that could not be rebuilt reported together with its reason |
| Ownership | Per file contributor shares, bus factor and knowledge-risk flags, read from the stored commit history |
| Search | SQLite FTS5 index over files, symbols and imports with `kind:`, `lang:` and `path:` filters and prefix matching |
| Git intelligence | Commits, per file churn, hotspots, co-change pairs and author counts read from the git CLI, optionally filtered by branch, author and date range |
| Commit diff | Files changed between two revisions from git, plus import and edge deltas from both commits reconstructed in temporary worktrees |
| Quality | Twelve rules evaluated against indexed facts, including secrets detected without ever storing their value, aggregated into a density based health score with a letter grade and the evidence behind it |
| Quality gate | `codecursor check` compares the index against a JSON baseline and exits non-zero on drift, for CI |
| Workspaces | Repository groups plus per repository excludes, included languages, quality thresholds and health threshold |
| Read-only SQL | One SELECT or CTE per query, enforced by keyword, `sqlite3_stmt_readonly` and `PRAGMA query_only` |
| Exports | Snapshot, findings and time-lapse as JSON, CSV or Markdown |
| Alerts | Watchlist thresholds and health score crossings surfaced as in-app notifications |
| Interface | Thirteen-screen desktop workspace with a command palette, keyboard navigation, a resizable sidebar, persisted selections, dark and light themes |
| Architecture rules | Versioned `.codecursor/architecture.toml` policy with layers and nine rule categories, validated in Rust and evaluated against the dependency graph, in the desktop and `codecursor architecture-check` |
| Change Radar | Potential impact of uncommitted, staged or revision-range changes: dependents by depth, cycles, architecture violations, churn and candidate tests, with LCOV/Cobertura coverage import |
| Incident investigation | Stack-trace parsing for six dialects, frame resolution against the index, and FACT / CORRELATION / HYPOTHESIS evidence |
| Data Flow | Static detection of Express/Fastify routes, FastAPI/Flask decorators and fetch/axios client references, with literal client-to-endpoint matching |
| Architecture drift | Metric timeline and frame comparison over the stored time-lapse: edge deltas, new and removed cycles, new and resolved policy violations |
| Interface languages | English and Hindi resources behind one key lookup, switchable in Settings |
| AI assistant | Answers grounded in a context bundle built from the index; uses a configured model provider or answers from the index alone and says which |

## Screens

Overview, Architecture, Architecture rules, Quality, Impact, Time-lapse, Ownership, Explorer, Search, Git history,
Assistant, Documentation and Settings.

The interface is built from one set of design tokens with a dark and a light theme; every chart, the graph and the
code view read the same tokens, so switching the theme never leaves a panel unreadable. The sidebar is resizable and
collapses to icons, the repository and screen are remembered across restarts, screens cross-fade in, and long reports
are laid out as tabbed panels, timelines and tables instead of one long column. There are no gradient textures
anywhere. `ui/scripts/check-theme.mjs` keeps the two themes in token parity.

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Command palette: screens, repositories, files and actions |
| `Ctrl+1..9` | Jump to a screen |
| `Ctrl+Shift+F` | Open search |
| `Ctrl+B` | Collapse or expand the sidebar |
| `F` | Fit the architecture graph |
| `Esc` | Close an overlay, the palette or a filter |
| `Enter` | Open the highlighted result or finding |

## Requirements

- Windows 10 or newer (x64)
- WebView2 runtime (installed by default on current Windows 10/11)
- For building: Rust 1.80 or newer with the MSVC toolchain, Node.js 20 or newer
- For git intelligence: a `git` executable on `PATH` (optional; without it the rest of the application still works)

## Quick start

The source lives at <https://github.com/imajumder/codecursor> (GitHub keeps the old `repothink` URL redirecting).

```powershell
git clone https://github.com/imajumder/codecursor.git
cd codecursor

# 1. install the UI dependencies and build the frontend
cd ui
npm install
npm run build
cd ..

# 2. build and start the desktop application (the frontend is embedded, no dev server)
.\run.ps1 -Rebuild
```

To install the application for the current user without the setup (program files, Start Menu entry and an entry in
Add or remove programs), run `scripts\install.ps1`; `scripts\install.ps1 -Uninstall` reverses it. Run the NSIS setup
`dist\CodeCursor-Setup-x64.exe` from outside this project folder, for example after copying it to the desktop.

`run.ps1` builds when the executable is missing and then starts it. For a hot reload session use `.\dev.ps1`, which
starts Vite on port 1420 in the background and runs the debug shell against it; a debug build on its own loads
`http://localhost:1420` and shows a blank window if Vite is not running. The prebuilt installer is
`dist\CodeCursor-Setup-x64.exe`.

The compiled application starts with an empty index. Add a repository folder in the header or in Settings, then
index it. A database written by the previous release name (CodeAtlas) is copied into the new location on first start,
so an upgrade keeps the repositories that were already indexed. Storage locations are chosen at startup, first match wins:

- database: `CODECURSOR_DB`, `%APPDATA%\dev.codecursor.desktop\codecursor.db`, `%LOCALAPPDATA%\CodeCursor\codecursor.db`,
  the folder that holds the executable, then a folder under the temp directory;
- WebView2 browser data: `CODECURSOR_WEBVIEW_DATA_DIR`, `%LOCALAPPDATA%\dev.codecursor.desktop\webview2`,
  `%LOCALAPPDATA%\CodeCursor\webview2`, the folder that holds the executable, then the temp directory.

If none of them is writable the window still opens and the reason is shown instead of data. Every startup step is
appended to `codecursor-startup.log` next to the executable, in `%LOCALAPPDATA%\CodeCursor\` and in `%TEMP%`; a fatal
failure also raises a message box naming the error and the log location.

## Command line

The `codecursor` binary exposes the same service layer without a UI:

```powershell
cargo run --release -p codecursor-cli -- index . 
cargo run --release -p codecursor-cli -- index . --branch main --author ada --since 2024-01-01
cargo run --release -p codecursor-cli -- overview .
cargo run --release -p codecursor-cli -- search . "kind:symbol DependencyGraph"
cargo run --release -p codecursor-cli -- impact . crates/graph/src/lib.rs --depth 4
cargo run --release -p codecursor-cli -- remove-sim . crates/graph/src/lib.rs crates/core/src/model.rs
cargo run --release -p codecursor-cli -- rename-sim . crates/graph/src/lib.rs crates/graph/src/graph.rs
cargo run --release -p codecursor-cli -- commit-diff . HEAD~3 HEAD --graph
cargo run --release -p codecursor-cli -- ownership . --limit 20
cargo run --release -p codecursor-cli -- history-build .
cargo run --release -p codecursor-cli -- history . --limit 40
cargo run --release -p codecursor-cli -- quality . --limit 20
cargo run --release -p codecursor-cli -- check . --min-score 70
cargo run --release -p codecursor-cli -- sql . "SELECT path, line_count FROM files ORDER BY line_count DESC LIMIT 10"
cargo run --release -p codecursor-cli -- export . --what findings --format markdown --out findings.md
cargo run --release -p codecursor-cli -- git . --limit 20
cargo run --release -p codecursor-cli -- ask . "which files form dependency cycles?"
```

`check` exits with code 1 when its policy fails, so it can gate a pipeline. Add `--json` to any command for
machine readable output, and `--db <path>` to use a specific database file.

## Configuration

Index settings are stored per repository in the database (`repository_settings`) and edited in Settings or
through the CLI defaults:

- `excluded_directories` and `excluded_patterns` (defaults cover `.git`, `node_modules`, `target`, `dist`, `build`, `.venv`, `__pycache__`)
- `max_file_size_bytes` (2 MiB default), `max_files` (200 000 default)
- `respect_gitignore`, `include_hidden`, `follow_symlinks`
- `included_languages` (empty means every language), and the quality thresholds used by the twelve rules
- `health_threshold`, the score below which an alert is raised

Assistant settings are stored in the same database:

- provider: `ollama` (default `http://127.0.0.1:11434`), `open_ai_compatible` (default `http://127.0.0.1:1234/v1`) or `groq`
- model name, temperature, maximum tokens and request timeout
The assistant is disabled by default.

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) - crates, pipeline, schema, algorithms and every documented substitution
- [DEVELOPMENT.md](DEVELOPMENT.md) - build, test, release and troubleshooting
- [PROJECT_STATUS.md](PROJECT_STATUS.md) - current implementation status and verified test results
- [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md), [CHANGELOG.md](CHANGELOG.md)

## Verified limitations

These are properties of the current build, documented instead of hidden:

1. **Structural parsing.** Parsing recognises imports, exports, declarations, call shapes and inheritance refs with
   language specific tokenisers rather than a full compiler front end. Files that use syntax the tokeniser cannot
   follow are reported with `partial` or `syntax errors` parse status and a diagnostic, never with invented symbols.
2. **No native file system watcher.** Change detection on disk polls file metadata; the index is refreshed when a run
   is started.
3. **Plain HTTP model transport.** The HTTP client speaks HTTP/1.1 without a TLS stack, so `https://` base URLs are
   rejected with an explicit `TlsUnsupported` error. Local runtimes (Ollama, LM Studio, llama.cpp, vLLM) work over
   HTTP; hosted endpoints need a local HTTP proxy.
4. **Storage engine.** Persistence talks to the SQLite library shipped with Windows (`winsqlite3.dll`), including FTS5,
   through a small FFI layer.
5. **Git history needs the git executable.** CodeCursor runs `git` with a fixed argument list and never modifies the
   repository.

## License

MIT OR Apache-2.0. See [LICENSE](LICENSE).
