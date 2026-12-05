# Changelog

All notable changes to CodeCursor are documented here. The format follows Keep a Changelog and the project uses
semantic versioning.

## [Unreleased]

Nothing yet.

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
