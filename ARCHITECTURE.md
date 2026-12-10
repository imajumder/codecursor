# Architecture

CodeCursor is a Rust workspace with one React frontend and three entry points (desktop, CLI, tests) that all share the
same service layer.

## Workspace layout

| Crate | Responsibility |
| --- | --- |
| `codecursor-core` | Domain types: languages, scan settings, parse status, resolution status, symbol and edge kinds, error type |
| `codecursor-sqlite` | Minimal safe wrapper over the Windows `winsqlite3` library: connection, statements, rows, transactions |
| `codecursor-scanner` | Directory walk, exclude rules, gitignore matching, binary detection, hashing, line counting, secret detection, cancellation |
| `codecursor-language` | Structural analysers producing symbols, imports, exports, calls and inheritance references per language |
| `codecursor-resolver` | Turns import specifiers into file targets with a resolution status and provenance detail |
| `codecursor-graph` | Dependency graph, cycles, impact, neighbourhoods, hub and entry point detection, snapshots |
| `codecursor-storage` | Schema, migrations, writes of whole snapshots, reads for every screen, FTS5 search, settings, workspaces, baselines, watchlist |
| `codecursor-search` | Query parsing (kind:, lang:, path:) and ranking on top of the storage search |
| `codecursor-gitintel` | Git history extraction through the git CLI, with filtering by revision, author and date, and commit-to-commit file diffs |
| `codecursor-quality` | Rule definitions and evaluation, health score |
| `codecursor-architecture` | Architecture Constitution: policy model, TOML validation with line diagnostics and deterministic rule evaluation |
| `codecursor-runtime` | Runtime Intelligence domain: OTLP JSON decoding, span validation, trace hierarchy, performance aggregation, behavioural comparison and source correlation |
| `codecursor-indexer` | Orchestrates a full run: scan, parse (with a content-hash cache), resolve, graph, git, quality, persist, report |
| `codecursor-ai` | HTTP transport, provider configuration, grounded context bundle and offline answers |
| `codecursor-app` | Service layer: every query the UI and the CLI need, plus ownership, commit diffs, check baselines, exports, alerts and workspace settings |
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
   computes SHA-256 content hashes and line counts, runs the secret detector over text files, and reports progress
   plus non-fatal warnings.
2. **Parse.** Only supported languages are parsed. Each file yields a `ParsedFile` with status, symbols, imports,
   exports, calls, inheritance and diagnostics. A file whose content hash matches the stored parse cache is served
   from it instead of being parsed again. Unsupported languages are stored with status `unsupported`.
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

SQLite schema version 4:

- `repositories` - one row per folder, keyed by a normalised root path
- `index_runs` - one row per run with stage counters, duration, health score, reused file count, status and error
- `files`, `symbols`, `imports`, `edges` - the indexed snapshot, all keyed by `repository_id`
- `commits`, `commit_files` - git history with per file churn
- `quality_findings` - rule id, severity, path, line, message, detail
- `ai_conversations`, `ai_messages` - schema for stored assistant conversations
- `app_settings` - key/value settings, including the assistant configuration as JSON
- `search_index` - FTS5 virtual table over files, symbols and imports
- `history_frames` - one sampled commit of the dependency time-lapse: counters plus the file paths and edges of that
  reconstruction, stored as JSON so forty frames cost megabytes rather than a second index
- `history_meta` - when the time-lapse was built, how many commits were inspected and which commits were skipped, with
  the reason for each skip
- `workspaces`, `workspace_repositories` - named groups of repositories
- `repository_settings` - per repository JSON (scan settings, languages, quality thresholds, health threshold)
- `parse_cache` - the analysis of each file keyed by content hash, so unchanged files are never parsed twice
- `check_baselines` - a stored quality baseline per repository for `codecursor check`
- `watchlist`, `watchlist_state` - watched paths and thresholds, plus the last value so an alert fires on a crossing
- `semantic_relationships` - typed edges between existing entities (files, symbols, packages) with the evidence that
  established each one: detection method, path and line range, analyzer version, resolution status, categorical
  confidence and first/last observation timestamps

Migration 2 adds the history tables, migration 3 adds the workspace, settings, cache, baseline and watchlist tables
plus the run health columns, and migration 4 adds the semantic relationship layer; a database written by an earlier
version is upgraded in place on open.

Runtime telemetry uses a **separate** SQLite database (`runtime/runtime.db` beside the index) with its own schema
version, defined in `crates/storage/src/runtime_schema.rs`. It is joined to the repository index only through
source mappings, so high-volume spans never bloat the repository database and static, observed and inferred
evidence stay in distinct stores.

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
- **Incremental parsing**: the cache maps a path to `(content hash, serialized ParsedFile)`. A hit requires the hash
  to match exactly, entries carry a format version, and paths that no longer exist are evicted after every run.
- **Ownership**: a file's bus factor is the smallest set of its authors that together made at least 80% of its
  commits; the repository bus factor is the smallest set of authors covering at least half of the committed files.
  A file is a knowledge risk when a single author owns it and at least three files depend on it.
- **Quality gate**: a finding fingerprint is `sha256(rule|path|line|message)`. Drift is the set difference against
  the baseline: new fingerprints, resolved fingerprints and the change in health score.
- **Secrets**: the scanner stores only the kind and the line of a match. The value is never copied out of the file.
- **Read-only SQL**: one statement (the prepare tail must be empty), the leading keyword must be SELECT or WITH,
  SQLite must classify the prepared statement as read-only, and the connection runs under `PRAGMA query_only`.

## Dependency time-lapse

`AppService::build_history` samples up to forty positions from the first four hundred commits on the first-parent path,
then reconstructs each one: a detached `git worktree` is added under the system temp folder, indexed into a throwaway
in-memory database, reduced to counters plus the file paths and resolved edges of that commit, and the worktree is
removed again by a guard that also runs on panic. Because the frame is indexed from the checked-out tree rather than
from the present snapshot, a frame can show files that no longer exist and edges that have since been removed.

A commit that cannot be checked out or indexed becomes a `HistorySkip` carrying the reason, so a build over a
repository with a broken commit still produces frames for the commits around it and states what was left out. The live
index is never modified, and nothing is inferred for a commit that was skipped.

## Removal simulation

`AppService::simulate_removal` answers "what if this file were deleted" from the stored graph without touching the
index. It reports the incoming edges that would break, the direct and transitive dependents, the dependents that would
be left with no other provider (orphaned), the cycles that pass through the file, and the node and edge totals that
would remain.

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
| `reqwest` | Small HTTP/1.1 client over `TcpStream`, with rustls for `https://` | `reqwest` is unavailable; rustls and webpki-roots are cached locally |

## Frontend

The React application is a single page with thirteen views behind a resizable sidebar (220-320 px, collapsible to 64 px).
TanStack Query owns server state; Zustand owns the theme, the sidebar state and width, the auto-refresh interval, the
selected repository, view and file, and the Explorer filters, persisting the workspace selections to local storage.
A command palette (`Ctrl+K`) launches screens, repositories, files and actions, and `Ctrl+1..9`, `Ctrl+Shift+F`,
`Ctrl+B`, `F` and `Esc` cover the rest of the keyboard flow.
Architecture renders with Cytoscape in three layouts (force directed *Nerve*, concentric *Rings*, layered *Flow*),
charts use ECharts and the source viewer uses Monaco, bundled from the local `monaco-editor` package with its worker
so file viewing works offline (the default `@monaco-editor/react` behaviour would fetch it from a CDN). Vendor
libraries are split into separate chunks (monaco, graph, charts, react), leaving the application entry at roughly
227 kB. Every command the UI calls is declared in `ui/src/api.ts` with the exact shape the Rust side serialises; when
the Tauri bridge is missing (for example a plain browser tab) the UI shows a backend notice instead of substituting
sample data.

User interface strings live in `ui/src/i18n/en.json` and `ui/src/i18n/hi.json` and are looked up through
`useI18n().t(key)`. `ui/scripts/check-i18n.mjs` fails when code uses a key that English lacks or when the Hindi
resource drifts from the English key set. Rust messages are deliberately not translated.

## Design system

Colour, radius and motion are expressed once, as CSS custom properties holding bare HSL triples
(`--canvas: 230 3% 7%`). Tailwind maps them to semantic utilities (`bg-canvas`, `text-muted`, `border-line`), and
`ui/src/theme.ts` converts the same triples to `rgb()`/`rgba()` for canvas renderers, because ECharts and Cytoscape
cannot resolve `var()` inside a colour string. A light palette is selected by `[data-theme="light"]` on the root
element, which is why both themes keep identical layout, contrast ratios and chart series colours;
`ui/scripts/check-theme.mjs` fails when a token exists in only one theme.

There are four surface levels (canvas, surface, raised, elevated) plus line, ink, muted and the semantic accents.
Surfaces are flat: 1 px borders, no gradients, no shadows larger than a few pixels of separation. Motion is limited to
a short fade-and-rise when a view changes, 150-200 ms colour transitions on hover, and an animated camera move in the
graph, all disabled by `prefers-reduced-motion`. Density is deliberate (11 px sentence-case eyebrows, a 10 px
uppercase overline reserved for navigation groups, monospace numerals, tabular figures) so that counters, paths and
line numbers line up across panels.

