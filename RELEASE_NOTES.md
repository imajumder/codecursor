# CodeCursor 0.2.0

**See the architecture behind the code.**

This release turns CodeAtlas into CodeCursor and rebuilds the interface around it: a calmer layout, a real dependency
graph, a light theme and a health score that reflects the code base instead of a fixed penalty.

## Install

1. Download `CodeCursor-Setup-x64.exe`.
2. Verify the checksum published with this release (SHA-256).
3. Run the installer. It installs per user into `%LOCALAPPDATA%\Programs\CodeCursor`, adds a Start Menu entry and
   optionally a desktop shortcut.

The installer requires the Microsoft Edge WebView2 runtime. It is present by default on current Windows 10 and 11
installations; if it is missing the installer stops and links to the Evergreen runtime.

### Upgrading from CodeAtlas 0.1.0

Your index is not lost. The application ships with a new identity (`dev.codecursor.desktop`), so on first start it
copies an existing `%APPDATA%\dev.codeatlas.desktop\codeatlas.db` to `codecursor.db` next to it and logs the migration.
The old file is left untouched, so 0.1.0 still works if you keep it installed.

## What is new

- **Renamed end to end.** Window, installer, shortcut, Start Menu entry, executable, crates, database file, environment
  variables (`CODECURSOR_DB`, `CODECURSOR_WEBVIEW_DATA_DIR`) and the settings folder all read CodeCursor.
- **New Architecture view.** Every indexed file is a node, every resolved import an edge. Three layouts: *Nerve* (force
  directed, the default), *Rings* (concentric, the most depended-on files in the core) and *Flow* (layered, roots at the
  top). Node size follows the number of dependents, opacity follows in-degree, cycle members carry a dashed red ring,
  unresolved imports a dashed edge. Clicking a node dims everything outside its neighbourhood and opens an inspector
  with parse status, line and symbol counts, dependents and dependencies; double-clicking opens the file in the
  Explorer. Search, language filter, zoom, fit and a focus toggle sit above the canvas.
- **Light and dark themes** driven by the same design tokens, with a collapsible sidebar (`Ctrl+B`) and a command
  palette (`Ctrl+K`) for jumping between views.
- **A simpler interface.** Flat surfaces, 1 px borders, no gradients, monospace numerals and a single accent colour;
  layouts mix tabs, tables, metres and horizontal bands instead of one long column.
- **Health score fix.** The score used to be `100 - weighted findings`, which clips to 0 on any real repository. It is
  now a density measure: weighted findings per thousand lines through an exponential decay, with a grade. The same
  index that scored 0 scores 74 (grade C), and an empty repository still scores 100.
- **Human labels.** Rule names, parse statuses and single-line hints are written the way a person reads them instead of
  raw identifiers.

## What you can do

- Add a repository folder, index it, and browse the Overview with real counters, languages and parse status.
- Explore the dependency graph, inspect any file in place, and open it in the Explorer with one double-click.
- Read any indexed file in the Explorer with Monaco, including its symbols, imports and dependents.
- Search files, symbols and imports with FTS5 ranking and `kind:`, `lang:` and `path:` filters.
- Ask impact questions about a file: direct and transitive dependents, depth by depth, plus cycle warnings.
- Inspect git history: commits, churn, hotspots and author counts (requires the git executable).
- Review quality findings with readable rule names and the repository health score.
- Ask the AI assistant questions. Without a configured provider it answers from the index and says so.

## Requirements

- Windows 10 or newer, x64
- WebView2 runtime
- Git on `PATH` for the Git History screen (optional)

## Known limitations

- Parsing is structural: files that use syntax the analysers cannot follow are reported with a partial or syntax-error
  parse status and diagnostics instead of guessed symbols.
- The index is refreshed by running an index; there is no file system watcher.
- Model transport is plain HTTP only. Local runtimes (Ollama, LM Studio, llama.cpp, vLLM) work; `https://` base URLs are
  rejected with an explicit error.
- The installer is not code signed, so Windows SmartScreen may warn on first run. Verify the SHA-256 checksum.

## Checksums

The `SHA256SUMS.txt` asset of this release contains the SHA-256 of the installer.