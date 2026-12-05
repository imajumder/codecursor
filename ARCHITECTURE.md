# Architecture

CodeCursor is a Rust workspace with one React frontend and three entry points (desktop, CLI, tests) that all share the
same service layer.

## Workspace layout

| Crate | Responsibility |
| --- | --- |
| `codecursor-core` | Domain types: languages, scan settings, parse status, resolution status, symbol and edge kinds, error type |
| `codecursor-sqlite` | Minimal safe wrapper over the Windows `winsqlite3` library: connection, statements, rows, transactions |
| `codecursor-scanner` | Directory walk, exclude rules, gitignore matching, binary detection, hashing, line counting, cancellation |
| `codecursor-language` | Structural analysers producing symbols, imports, exports, calls and inheritance references per language |
| `codecursor-resolver` | Turns import specifiers into file targets with a resolution status and provenance detail |
| `codecursor-graph` | Dependency graph, cycles, impact, neighbourhoods, hub and entry point detection, snapshots |
| `codecursor-storage` | Schema, migrations, writes of whole snapshots, reads for every screen, FTS5 search |
| `codecursor-search` | Query parsing (kind:, lang:, path:) and ranking on top of the storage search |
| `codecursor-gitintel` | Git history extraction through the git CLI, with parsing of numstat and name status output |
| `codecursor-quality` | Rule definitions and evaluation, health score |
| `codecursor-indexer` | Orchestrates a full run: scan, parse, resolve, graph, git, quality, persist, report |
| `codecursor-ai` | HTTP transport, provider configuration, grounded context bundle and offline answers |
| `codecursor-app` | Service layer: every query the UI and the CLI need, as plain Rust functions |
| `codecursor-cli` | `codecursor` binary |
| `src-tauri` | Tauri commands, window and bundling configuration |
| `ui` | React 18 + TypeScript + Vite frontend |

The desktop shell is a separate cargo workspace root (`src-tauri/Cargo.toml` contains an empty `[workspace]` table) so
that the library workspace keeps building and testing without a WebView toolchain.

## Indexing pipeline

```
validate_repository -> scan -> parse -> resolve -> graph -> git -> quality -> store -> report
```

1. **Scan.** `walk::scan_repository` walks the tree, applies exclude rules and gitignore patterns, detects binary files,
   computes SHA-256 content hashes and line counts, and reports progress plus non-fatal warnings.
2. **Parse.** Only supported languages are parsed. Each file yields a `ParsedFile` with status, symbols, imports,
   exports, calls, inheritance and diagnostics. Unsupported languages are stored with status `unsupported`.
3. **Resolve.** `resolve_repository` maps every import specifier to a target file, a package, or nothing, and assigns a
   `ResolutionStatus`. Imports that differ only in case or that match several files become `ambiguous`.
4. **Graph.** `DependencyGraph::build` keeps edges whose status is `resolved` or `partially_resolved`, then computes
   strongly connected components, roots, leaves and degrees.
5. **Git.** `gitintel::inspect` runs the git CLI for log records and for name status records and merges them by commit
   sha. Failures are recorded in the run report instead of aborting the index.
6. **Quality.** `quality::analyze` evaluates the eleven rules against the file facts, resolved graph and hot files.
7. **Store.** `storage::write::store_index` writes files, symbols, imports, edges, findings, commits and the FTS rows for
   one repository inside a transaction, and records the run counters as `index_runs`.

The pipeline is cancellable through `CancellationToken`, and a failed run is recorded with its error message.

## Data model

SQLite schema version 1:

- `repositories` - one row per folder, keyed by a normalised root path
- `index_runs` - one row per run with stage counters, duration, status and error
- `files`, `symbols`, `imports`, `edges` - the indexed snapshot, all keyed by `repository_id`
- `commits`, `commit_files` - git history with per file churn
- `quality_findings` - rule id, severity, path, line, message, detail
- `ai_conversations`, `ai_messages` - schema for stored assistant conversations
- `app_settings` - key/value settings, including the assistant configuration as JSON
- `search_index` - FTS5 virtual table over files, symbols and imports

Every read the UI performs is expressed as a query in `codecursor-storage/src/read.rs`; there is no second source of
truth and no mock data path.

## Provenance

Nothing is inferred silently:

- Every import stores specifier, kind, status, package, target and a human readable detail line.
- Every edge carries the same resolution status, so the graph can be rendered with confidence levels.
- Every parse result carries a status (ok, partial, syntax errors, unsupported, too large, skipped) plus diagnostics,
  which are surfaced in the run report and the file detail view.

## Algorithms

- **Cycles**: iterative Kosaraju over the outgoing adjacency lists, so deep graphs cannot overflow the stack.
- **Impact**: breadth first traversal over incoming edges with a depth limit, grouping files by depth.
- **Neighbourhood and hubs**: degree driven selections computed from the adjacency lists.
- **Search ranking**: exact name, then prefix, then contains, then path contains, with a small bonus for symbols.
- **Health score**: findings are weighted (error x4, warning x2, info x1) and divided by the size of the repository in
  thousands of lines, so the same count of findings costs more in a small code base than in a large one. Density is
  mapped through an exponential decay, `score = 100 * exp(-(weighted / (kloc + 2)) / 55)`, clamped to 0..100, with
  grades A-D at 90/80/70/60 and E above 40. The score therefore stays meaningful at both ends of the scale: a clean
  repository scores 100 and a flood of findings asymptotically approaches 0 instead of clipping to it.

## Quality rules

dependency-cycle, unresolved-import, parse-error, large-file, long-function, high-fan-in, high-fan-out, god-object,
unused-export, orphan-file and hotspot. Thresholds live in `QualitySettings`, so every finding states the number that
was compared against.

## Assistant grounding

Answers are built from a context bundle assembled from the index: counts, languages, files with the most dependents,
symbols matching the question, unresolved imports, quality findings, hotspots and cycles, all capped by a character
budget. With no provider enabled, `fallback_answer` answers from the bundle and states that no model was called. If a
provider is enabled but fails, the same offline answer is returned with the provider error appended, so the UI never
shows an unexplained failure or a fabricated answer.

## Documented substitutions

The target stack names several libraries that are not available in this build environment (the crate registry is
unreachable from the build machine, so only crates already present in the local cache can be used). Each substitution
keeps the documented behaviour:

| Planned | Used | Reason |
| --- | --- | --- |
| `rusqlite` with bundled SQLite | FFI to `winsqlite3.dll` | The bundled build needs crates that are not cached; the Windows SQLite library ships with the OS and includes FTS5 |
| Tree-sitter grammars | Hand written structural analysers | Tree-sitter crates are unavailable; the analysers report parse status and diagnostics instead of guessing |
| `notify` watcher | Metadata polling | `notify` is unavailable |
| `ignore` crate | Own gitignore matcher | `ignore` and `globset` are unavailable |
| `git2` | Git CLI with fixed arguments | `git2` and its TLS stack are unavailable |
| `reqwest` | Small HTTP/1.1 client over `TcpStream` | `reqwest` and TLS crates are unavailable, hence explicit rejection of HTTPS endpoints |

## Frontend

The React application is a single page with ten views behind a collapsible sidebar. TanStack Query owns server state,
Zustand owns the theme, the sidebar state, the selected repository, view and file. The architecture view renders with
Cytoscape in three layouts (force directed *Nerve*, concentric *Rings*, layered *Flow*), charts use ECharts and the
source viewer uses Monaco, bundled from the local `monaco-editor` package with its worker so file viewing works
offline (the default `@monaco-editor/react` behaviour would fetch it from a CDN). Vendor libraries are split into
separate chunks (monaco, graph, charts, react), leaving the application entry at roughly 55 kB. Every command the UI
calls is declared in `ui/src/api.ts` with the exact shape the Rust side serialises; when the Tauri bridge is missing
(for example a plain browser tab) the UI shows a backend notice instead of substituting sample data.

## Design system

Colour, radius and motion are expressed once, as CSS custom properties holding bare HSL triples
(`--canvas: 220 22% 7%`). Tailwind maps them to semantic utilities (`bg-canvas`, `text-muted`, `border-line`), and
`ui/src/theme.ts` converts the same triples to `rgb()`/`rgba()` for canvas renderers, because ECharts and Cytoscape
cannot resolve `var()` inside a colour string. A light palette is selected by `[data-theme="light"]` on the root
element, which is why both themes keep identical layout, contrast ratios and chart series colours.

Surfaces are flat: 1 px borders, no gradients, no shadows larger than one pixel of separation. Motion is limited to a
short fade-and-rise when a view changes, 150-200 ms colour transitions on hover, and an animated camera move in the
graph. Density is deliberate (11 px uppercase eyebrows, monospace numerals, tabular figures) so that counters, paths
and line numbers line up across panels.

