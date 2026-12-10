# Changelog

All notable changes to CodeCursor are documented here. The format follows Keep a Changelog and the project uses
semantic versioning.

## [Unreleased]

## [0.8.0] - 2026-12-11

### Added

- Runtime Intelligence: a separate runtime telemetry database with its own schema version, OTLP/HTTP JSON
  trace import from a file or the optional loopback receiver, typed spans with 64-bit nanosecond timestamps, and
  bounded attributes with sensitive-key redaction.
- Source correlation from OpenTelemetry code attributes (canonical and deprecated aliases, configurable per
  repository), path-prefix mappings, deterministic matching with confidence classes, revision-mismatch downgrades
  and service mappings.
- Six Runtime screens: Runtime Overview, Trace Explorer (waterfall and span inspector), Execution Graph
  (static/observed/combined with distinct edge semantics), Performance Intelligence, Behaviour Changes and Runtime
  Datasets, plus the `RUNTIME` navigation group.
- Runtime investigation context for the assistant, with evidence navigation back to the dataset and trace.
- Runtime CLI subcommands (`runtime import`, `datasets`, `trace`, `graph`, `performance`, `compare`) and dataset
  export as JSON.
- Retention policy with an explicit preview and apply, and a large-dataset benchmark harness (1k/10k/100k spans).

- Persisted coverage imports (schema v6): each report keeps its format, fingerprint, Git revision, file records with
  remapping status and line records. Two stored reports can be compared explicitly (lines gained and lost, per-file
  deltas); imports from different runs are never merged.
- Test Intelligence workspace: relationship graph, coverage comparison and ranked test impact next to the explorer.
  The impact score is deterministic and documented (3 per directly imported changed file, 1 for a unique name match),
  and aggregate coverage is shown as context, never as per-test attribution.
- `test_impact`, `store_coverage`, `coverage_imports` and `compare_coverage` Tauri commands.
- HTTPS model transport: the assistant client wraps its HTTP/1.1 connection in rustls with the Mozilla root store, so
  hosted OpenAI-compatible endpoints work; local plain-HTTP runtimes are unchanged and certificates are always
  validated.
- API keys are encrypted at rest with Windows DPAPI before storage and decrypted only in memory.

## [0.7.0] - 2026-12-09

### Added

- Desktop workspaces for the v0.6 intelligence services: Change Radar (overview, dependency graph, tests and
  coverage, architecture, history), Incident Mode, Data Flow Explorer, Architecture Drift and Code Archaeology.
- Test Intelligence: framework discovery adapters (Jest/Vitest/Mocha, pytest/unittest, Rust attributes), test case
  extraction, file-level source mapping with `PARSED`/`INFERRED` confidence, a CLI command and a desktop screen.
- Code Archaeology service and CLI: per-file commit history, introduction, churn, contributors, co-changes and graph
  relationships.
- Saved investigations (schema v5): repository-scoped result snapshots with stable evidence references, staleness
  against the latest index run, rename, delete and a save/reopen interface in Incident Mode.
- Architecture rules visual editor: layers and rules edited as a structured model, serialized and re-validated by
  Rust before replacing the TOML; layer ordering; Cytoscape layer graph with aggregated and violating edges; a
  three-panel layout with a selection inspector.
- AI investigation context assembled in Rust from each intelligence module, validated navigable citations, a
  structured hardened prompt, and "Ask AI" entry points from seven screens.
- Native save dialog (Win32 `GetSaveFileNameW`) for exporting the Change Radar report.
- Navigation regrouped into Workspace / Understand / Investigate / Govern / Evolution / Analyze / Knowledge / System,
  and an Intelligence Overview pulse on the home screen.
- CLI commands `archaeology` and `tests`.

### Changed

- The window is undecorated with custom minimize / maximize-restore / close controls merged into the top bar, and it
  always opens maximized (never fullscreen).
- Monaco now loads only the language grammars the scanner can classify; the monaco chunk dropped from
  2,760.11 kB to 2,355.33 kB (gzip 700.49 -> 607.67 kB).
- Coverage path remapping reports ambiguous and unmatched paths instead of assigning an arbitrary file.

### Fixed

- The application no longer overscrolls or rubber-bands: scroll chaining is disabled in every pane and tab.
- The frontend/backend contract checker normalised `boolean` into `booleanan`, hiding the `bool` mapping.

## [0.6.0] - 2026-12-09

### Added

- Semantic relationship layer (schema v4): typed relationships between existing files, symbols and external
  packages, each with detection method, source path and line range, analyzer version, resolution status and a
  categorical confidence (`DIRECT`, `PARSED`, `INFERRED`, `OBSERVED`, `UNKNOWN`). Relationships are derived from the
  stored imports and symbols inside the snapshot transaction, attributed to the index run, keep their `first_seen`
  across reindexing and are removed when their source evidence disappears. No entity is duplicated and no
  relationship is fabricated.
- `AppService::relationships` exposes bounded, filtered relationship queries to the desktop, CLI and tests.
- Architecture Constitution: a versioned `.codecursor/architecture.toml` policy with layers and rules
  (`forbidden_dependency`, `allowed_dependency`, `layer_direction`, `forbid_cycles`, `restricted_external`,
  `max_fan_in`, `max_fan_out`, `protected_module`, `path_exclusion`), semantic validation with TOML line numbers and a
  deterministic evaluator that reports every violation with its evidence path and a documented compliance formula.
- `codecursor architecture-check <repo> [--json]`: evaluates the policy through the shared service layer and exits 1
  when an error-severity violation exists. Invalid policies are never written by the save path.
- Architecture Rules screen: edit the policy TOML with dirty tracking, see Rust-side validation diagnostics with line
  numbers, evaluate the saved policy against the index (compliance, severity counts, violations with their evidence
  path and a link to the source file) and inspect the declared layers and rules. Three new Tauri commands (38 total).
- Change Radar (backend): `change_radar` analyses uncommitted, staged or revision-range changes against the stored
  graph and reports direct and indirect dependents with depth and origin, cycles, architecture violations touching
  the change, historical churn and candidate tests, with a documented deterministic impact classification.
- Coverage import: LCOV and Cobertura reports are parsed by a validating, bounded XML subset parser (no new
  dependency), remapped onto indexed paths by longest suffix and exposed through `import_coverage`; uncovered lines
  of changed files are reported with the radar.
- `codecursor change-impact <repo> [base] [target]` (or `staged`) and `codecursor coverage-import <repo> <report>`,
  both supporting `--json`.
- Incident Mode (backend): stack-trace parsing for Rust, Python, JavaScript/TypeScript, Java, Go and .NET, and an
  investigation service that resolves frames by exact or unique suffix path, finds the containing symbol, adds bounded
  source context, direct dependencies/dependents, impact, ownership, churn and candidate tests, and classifies every
  statement as FACT, CORRELATION or HYPOTHESIS. Ambiguous and unresolved frames are reported explicitly.
- `codecursor investigate <repo> <trace-file>` with `--json`.
- Data Flow foundation: explicit framework adapters detect Express/Fastify route calls, FastAPI/Flask
  decorators and fetch/axios client references in indexed source files, with a handler association where
  the syntax is literal. `AppService::flow` is bounded by file, line and entry caps, labels a framework as
  `INFERRED` when the file's imports do not identify it, and links client references to endpoints only on a
  literal path match. Exposed as `codecursor flow <repo> [path]`.

- Architecture Drift (backend): compares stored time-lapse frames, reporting a metric timeline (files, edges,
  cycles, cycle members, health, density, fan extremes and policy compliance) and a detailed comparison (edge
  deltas with samples, newly introduced and removed cycles, new and resolved architecture violations). Reuses the
  existing frames instead of storing a second snapshot graph, and documents what frames do not contain.
- `codecursor drift <repo> [from] [to]` with `--json`.

### Fixed

- The shell no longer overscrolls or rubber-bands: the window and every nested pane use
  `overscroll-behavior: none`, and the document itself does not scroll.
- The main window opens maximized (never fullscreen), with 1100x700 as the minimum layout.

## [0.5.0] - 2026-12-08

### Changed

- Interface overhaul across every screen on a new design foundation: a layered surface palette for the light and dark
  themes, a Geist-first type stack with system fallbacks, denser controls and consistent spacing, radii and pressed
  states.
- The shell uses a 256 px resizable sidebar (persisted width), a 64 px top bar and a 34 px status bar. The selected
  repository, current screen, sidebar width, theme and auto-refresh preference survive a restart.
- The command palette (`Ctrl+K`) launches screens, switches repositories, searches files and runs actions.
  `Ctrl+1..9` jumps between screens, `Ctrl+Shift+F` opens search and `F` fits the architecture graph.
- Overview rows drill into Explorer with a language or parse-status filter pre-applied. Architecture summarises
  components, isolated files, cycle members, edge counts and the most connected files when nothing is selected.
- Quality is a report: a score band with the severity distribution, fix-first recommendations derived from the rules
  with the most findings, a grouped rule catalogue and a severity-sorted findings table.
- Impact centres the analysed file, separates direct from indirect dependents, renders the blast radius as a depth
  tree that can be walked file by file, and folds deletion, bulk deletion and rename simulations into tabbed panels.
- Time-lapse has a commit timeline with a rail, date filters, an ECharts activity chart (files, edges, health) and a
  per-frame inspector with a searchable file list.
- Ownership adds a contributor distribution chart, table filters, a bus-factor risk list, a limited-coverage list and
  stacked shared-ownership bars.
- The Assistant is a workspace: a conversation rail, message cards with provider status and latency, clickable source
  references and fenced code highlighted through Monaco's tokenizer.
- Documentation is a reader: grouped navigation, search, breadcrumbs, related-file links into Explorer and
  previous/next navigation.
- Search groups hits by kind and supports arrow-key selection. The Git view leads with a commit table (author
  initials, monospace dates) and a clearer commit comparison inspector.
- Explorer has a denser file list with parse-status dots, a sticky file header, inspector tabs (symbols, imports,
  dependents, dependencies) and a framed Monaco source view with copy.
- Settings keeps live dirty tracking, a Save button disabled until something changes, Reset and an inline
  saved/unsaved status, and documents every global shortcut.

### Added

- `ui/scripts/check-theme.mjs`: verifies that every custom design token exists in both themes.

### Known limitations

- Geist could not be vendored offline, so the interface falls back to Inter / Segoe UI Variable and
  JetBrains Mono / Cascadia Mono.
- Documentation content stays English; the surrounding chrome is translated.

## [0.4.0] - 2026-12-07

### Added

- Incremental indexing: analyses are cached per file by content hash in the new `parse_cache` table, so an
  unchanged file is never parsed twice. The `--watch` loop reuses the cache between polls, and the desktop has an
  Auto-refresh toggle that polls the incremental index on an interval.
- Git ref filtering: branch or revision, author and date range for the git walk (`--branch`, `--author`, `--since`,
  `--until`), with a filter bar in the Git view and a branch filter for the time-lapse.
- Bulk removal simulation (`remove-sim` with several paths, and the Impact screen) and rename simulation
  (`rename-sim`, reporting every import that would need rewriting).
- `codecursor check`: a quality gate that compares the index with a stored or file-based JSON baseline, reports new
  and resolved findings and score drift, and exits with code 1 when the policy fails.
- Secrets scanning: a scanner pass for private keys, provider tokens, JWTs and credential assignments, surfaced by
  the new `secret-exposure` quality rule. Only the kind and line are stored, never the value.
- Commit-to-commit diff: files changed between two revisions from git, plus import and edge deltas from both commits
  reconstructed in temporary worktrees. Available as `commit-diff` and in the Git view.
- Ownership and bus factor: per file contributor shares, a bus factor and knowledge-risk flags, in a new Ownership
  screen and the `ownership` command.
- Workspace groups and per-repository settings (excludes, included languages, quality thresholds, health threshold),
  edited in Settings and applied to the next index run.
- Read-only SQL console: one SELECT or CTE per query, guarded by a leading-keyword check, `sqlite3_stmt_readonly` and
  `PRAGMA query_only`, available as `sql` and in Settings.
- Report exports as JSON, CSV or Markdown for the snapshot, the findings and the time-lapse (`export` and buttons on
  the Overview, Quality and Time-lapse screens).
- Watchlist thresholds and in-app alerts for health score crossings and watched file metrics.
- Hindi interface resources alongside English; every migrated UI string is looked up in `ui/src/i18n`.

### Changed

- SQLite schema version 3 adds workspaces, repository settings, the parse cache, check baselines, the watchlist and
  the health score and reused-file counters of each run; version 2 databases are migrated in place.
- Quality rules are now twelve (the new `secret-exposure` rule).
- Version strings are synchronised from the workspace `Cargo.toml` by `scripts/sync-version.mjs`; the installer and
  the PowerShell installer no longer carry their own stale version.
- The read-only SQL surface and the export/workspace/watchlist commands are shared by the CLI and the desktop shell
  through the service layer.

### Fixed

- Search results now show the query text; the UI previously typed the parsed query as a string and rendered the
  object directly.

### Known limitations

- Parsing remains structural, the index is refreshed by a run (polling, no native watcher), and model transport is
  plain HTTP only.
- The i18n resources cover the interface chrome and screens that were migrated; documentation content stays English.

## [0.3.0] - 2026-12-06

### Added

- Dependency time-lapse: sampled commits are reconstructed one at a time in temporary git worktrees and indexed in an
  in-memory database, and the file paths, edges, cycle counts and health score of each commit are stored as frames.
  Commits that cannot be rebuilt are reported with the reason instead of being skipped silently.
- Removal simulation: the Impact screen and `codecursor remove-sim` report the edges a deletion would break, the files
  that would be left without a provider, the cycles that pass through the file, and the totals that would remain.
- `codecursor history` and `codecursor history-build` commands, and the Time-lapse screen in the desktop application.

### Changed

- SQLite schema version 2 adds the `history_frames` and `history_meta` tables. An existing database is migrated in
  place the first time it is opened by this version.

## [0.2.0] - 2026-12-06

### Changed

- Renamed the product, the crates, the binaries, the bundle identifier and the data directory from CodeAtlas to
  CodeCursor.
- An index database written under the previous release name is copied into the new location on first start, so an
  upgrade keeps the repositories that were already indexed.
- Rebuilt the interface on one set of design tokens with a dark and a light theme, and removed every gradient and
  every decorative block that carried no information.
- Restructured the screens away from a single vertical column: horizontal metric ribbons, tabbed panels, tables and
  horizontally scrolled run cards.
- The layered graph layout uses the `breadthfirst` layout from Cytoscape core instead of `cytoscape-elk`; the graph
  chunk drops from 1.8 MB to 379 kB and the layout is guaranteed to fit the canvas.

### Added

- Collapsible sidebar that keeps icons only, with the collapsed state remembered, plus a command palette on `Ctrl+K`.
- Theme toggle in the sidebar and in Settings, remembered per machine.
- Screen transitions, hover states and a reduced motion fallback.
- Architecture view: force, concentric and layered layouts, nodes sized by degree, hover labels, neighbour dimming,
  path search, language filter, zoom controls, an inspector listing dependents and dependencies, and a cycle list.
- Quality view: score band with a letter grade, weighted finding mix, findings per thousand lines, a filterable
  findings table that opens the file in the explorer, and a rule catalogue.

### Fixed

- The quality health score is a density now, not a fixed subtraction per finding. A real repository (183 files,
  32 877 lines, 344 findings) reported 0 before; it reports a score between 50 and 85 with a grade now, and a small
  tree with three information findings is no longer judged as severely as a large one.

## [0.1.0] - 2026-12-05

### Added

- Repository scanning with exclude rules, gitignore matching, binary detection, SHA-256 content hashes and line counts.
- Structural analysers for TypeScript, TSX, JavaScript, JSX, Python, Rust, JSON, CSS, SCSS, HTML, Markdown, Shell,
  TOML, YAML and SQL with parse status and diagnostics.
- Import resolution with five resolution states and per import provenance.
- Repository Intelligence Graph: dependency graph, strongly connected components, hubs, entry points, isolated files.
- Impact analysis across the graph with depth grouping and cycle reporting.
- SQLite persistence (Windows winsqlite3) with an FTS5 search index, index runs, findings, commits and settings.
- Full text search with kind:, lang: and path: filters and relevance ranking.
- Git intelligence: commits with churn, hotspots, co-change pairs and author counts.
- Eleven quality rules and a repository health score.
- AI assistant grounded in the index, with local provider support and offline answers when no provider is available.
- Shared service layer used by the desktop application, the CLI and the tests.
- Tauri 2 desktop shell with seventeen commands covering every screen.
- React frontend with Overview, Architecture, Explorer, Search, Impact Analysis, Git Intelligence, Quality,
  AI Assistant, Documentation and Settings screens.
- `codecursor` CLI with index, overview, architecture, search, file, impact, quality, git, ask, repos, rules and version.
- NSIS bundling configuration and application icons.
- `scripts/install.ps1`, which installs, uninstalls and registers the application for the current user without
  NSIS, for machines and shells where the setup cannot write to `%LOCALAPPDATA%`.

### Fixed

- Release builds now compile `tauri`'s `custom-protocol` feature, so a packaged window serves the embedded
  frontend instead of requesting `http://localhost:1420` and showing a connection error.
- The main window is created explicitly with a writable WebView2 data directory, falling back through
  `%LOCALAPPDATA%`, the executable folder and the temp directory instead of failing the setup hook.
- Startup problems are written to `codecursor-startup.log` in three locations, mirrored to stderr and, when fatal,
  raised in a message box, so a GUI build can no longer fail silently.
- Monaco is loaded on demand, which keeps a failure inside the editor from blanking the whole window, and the
  unresolvable Node-only `web-worker` reference from elkjs is aliased instead of left in the bundle.
- A boot-time error in the frontend is rendered into the window with its stack trace instead of leaving a dark page.

- The contract check compares the type each `invoke<...>` expects with the return type the command declares, so a
  shape mismatch between the shell and the interface fails before a build ships.

### Fixed

- The index report reaches the interface unwrapped: the Tauri shell returned it inside an envelope, so the report
  panel of Settings read `counters` from an undefined value and the window was replaced by the boot error panel.
  A screen that throws now shows the message inside the content area and keeps the navigation usable.

### Changed

- `.gitattributes` keeps text in the repository at LF while Windows scripts stay CRLF, so a checkout on the
  Windows runner and this working tree format identically.
- The installer checks the install directory and any existing executable before copying, replaces NSIS' bare
  "Error opening file for writing" with a message that names the folder, the likely running instance and the way
  forward, and appends every attempt to `%TEMP%\codecursor-install.log`.

### Known limitations

- Structural parsing instead of full compiler front ends.
- No native file system watcher; the index is refreshed by running an index.
- Model transport is plain HTTP only; HTTPS endpoints are rejected explicitly.
