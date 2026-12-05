# CodeAtlas 0.1.0

**See the architecture behind the code.**

This is the first packaged build of CodeAtlas for Windows x64.

## Install

1. Download `CodeAtlas-Setup-x64.exe`.
2. Verify the checksum published with this release (SHA-256).
3. Run the installer. It installs per user into `%LOCALAPPDATA%\Programs\CodeAtlas`, adds a Start Menu entry and
   optionally a desktop shortcut.

The installer requires the Microsoft Edge WebView2 runtime. It is present by default on current Windows 10 and 11
installations; if it is missing the installer stops and links to the Evergreen runtime.

## If the window does not appear

Startup is logged to `codeatlas-startup.log` next to the executable, in `%LOCALAPPDATA%\CodeAtlas\` and in `%TEMP%`.
A fatal problem also raises a message box naming the error and the log location. The line
`frontend: dev=false embedded=true` confirms that the interface is served from inside the executable.

## What you can do

- Add a repository folder, index it, and browse the Overview with real counters, languages and parse status.
- Explore the dependency graph in the Architecture view (ELK layered layout, cycles and hubs highlighted).
- Read any indexed file in the Explorer with Monaco, including its symbols, imports and dependents.
- Search files, symbols and imports with FTS5 ranking and `kind:`, `lang:` and `path:` filters.
- Ask impact questions about a file: direct and transitive dependents, depth by depth, plus cycle warnings.
- Inspect git history: commits, churn, hotspots and author counts (requires the git executable).
- Review quality findings and the repository health score.
- Ask the AI assistant questions. Without a configured provider it answers from the index and says so.

## Requirements

- Windows 10 or newer, x64
- WebView2 runtime
- Git on `PATH` for the Git Intelligence screen (optional)

## Known limitations

- Parsing is structural: files that use syntax the analysers cannot follow are reported with a partial or syntax-error
  parse status and diagnostics instead of guessed symbols.
- The index is refreshed by running an index; there is no file system watcher.
- Model transport is plain HTTP only. Local runtimes (Ollama, LM Studio, llama.cpp, vLLM) work; `https://` base URLs are
  rejected with an explicit error.
- The installer is not code signed, so Windows SmartScreen may warn on first run. Verify the SHA-256 checksum.

## Checksums

`dist/SHA256SUMS.txt` in the build output contains the checksum of the installer.
