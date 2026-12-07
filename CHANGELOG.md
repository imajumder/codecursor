# Changelog

All notable changes to CodeCursor are documented here. The format follows Keep a Changelog and the project uses
semantic versioning.

## [Unreleased]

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
