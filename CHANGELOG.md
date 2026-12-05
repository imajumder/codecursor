# Changelog

All notable changes to CodeAtlas are documented here. The format follows Keep a Changelog and the project uses
semantic versioning.

## [Unreleased]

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
- `codeatlas` CLI with index, overview, architecture, search, file, impact, quality, git, ask, repos, rules and version.
- NSIS bundling configuration and application icons.

### Known limitations

- Structural parsing instead of full compiler front ends.
- No native file system watcher; the index is refreshed by running an index.
- Model transport is plain HTTP only; HTTPS endpoints are rejected explicitly.
