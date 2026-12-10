# CodeCursor 0.8.0

Runtime Intelligence: connecting what the code says should happen with evidence of what actually happened. The
repository index is unchanged; execution evidence lives in its own local database and is joined to the index only
through mappings that carry their confidence and provenance.

## Runtime evidence

- OTLP/HTTP **JSON** traces are imported from a file or sent to an optional local receiver (loopback only, bearer
  token, size/rate limits, orderly shutdown). Protobuf is documented as deferred because no decoder crate is
  available offline and a partial binary decoder is not acceptable.
- Spans keep 64-bit nanosecond timestamps as integers, resource and scope attributes, events and links. Attributes
  are bounded (count, size, depth) and sensitive keys are redacted; exclusions are configurable.
- Datasets record format, fingerprint, source revision, indexed revision and an observation window. Duplicate content
  is detected before import.

## Source correlation

OpenTelemetry `code.*` attributes (canonical and deprecated) are normalized, with configurable aliases, path-prefix
mappings, service mappings and excluded attributes in `.codecursor/runtime.toml`. Matching is deterministic
(explicit mapping, exact path, line-in-symbol, unique symbol, service mapping, heuristic) and ambiguity is reported
rather than resolved arbitrarily. A revision mismatch downgrades a location instead of presenting it as verified.

## Investigation

- **Trace Explorer**: filtered, paginated traces, a waterfall, a span inspector with resource/scope attributes and
  source navigation, and trace comparison.
- **Execution Graph**: static, observed and combined modes with distinct edge styles, time window, branch focus and
  a static-vs-observed summary.
- **Performance**: nearest-rank percentiles with sample-count thresholds, latency distribution, timeline, service
  comparison and inclusive/exclusive durations.
- **Behaviour Changes**: compatibility warnings and evidence-based classifications (never causal claims).
- **Runtime Overview** and **Runtime Datasets**: totals, receiver controls, import preview, rename, compare, export,
  repository reassignment and retention with a preview.

## Integration

The assistant receives runtime investigation context assembled in Rust and can open the runtime evidence it cites.
Static, observed and inferred evidence stay separate throughout.

## Verification

292 Rust tests pass, clippy is clean, formatting is clean; the frontend type check, bundle, command contract
(98/98/98), i18n parity (1314 keys per language) and theme parity (15 tokens) pass; the Windows x64 installer is
built with a SHA-256 checksum.

## Deferred (documented in `docs/v0.8.0/`)

OTLP Protobuf ingestion, frontend interaction tests (no runner offline), Incident Mode to runtime trace links, and
behaviour source references.

# CodeCursor 0.7.0

Investigation Intelligence. The engines introduced in 0.6.0 now have their desktop workspaces, a shared investigation
store and a grounded AI layer that connects them. The architecture is unchanged: one Rust service layer, one SQLite
knowledge base, React only presenting what Rust computed.

## New workspaces

- **Change Radar** - analyze the working tree, the staged index or a revision range, optionally with an LCOV or
  Cobertura report. Overview (deterministic impact classification and contributing factors), Dependencies (Cytoscape
  graph plus the depth tree), Tests (candidate tests by confidence, coverage and remapping diagnostics), Architecture
  (violations touching the change) and History (churn, contributors, recent commits, co-changes). The JSON report is
  written through the native Windows save dialog.
- **Incident Mode** - paste or import a stack trace from six dialects, resolve frames against the index, inspect
  source context, dependencies, dependents, ownership, churn and candidate tests, and read evidence classified as
  FACT, CORRELATION or HYPOTHESIS.
- **Data Flow Explorer** - literal Express/Fastify routes, FastAPI/Flask decorators and fetch/axios client references,
  with client-to-endpoint edges only on literal path matches, filters and a provenance inspector.
- Coverage import dialog with explicit ambiguous and unmatched path reporting.
- **Architecture drift** - trend chart and frame comparison over the stored time-lapse.
- **Code archaeology** - per-file Git history, contributors, co-changes and graph relationships.
- **Test Intelligence** - discover supported tests, their cases, and their source mappings with honest confidence
  labels.

## Architecture governance

The Architecture rules screen now has a visual layer and rule editor that edits the typed model and lets Rust
serialize and re-validate it before it replaces the TOML, plus layer ordering, a Cytoscape layer graph with aggregated
and violating edges, and a three-panel layout with a selection inspector.

## Saved investigations (schema v5)

`saved_investigations` and `investigation_evidence` store a result snapshot plus stable pointers to the repository
evidence. Reports are never silently refreshed: they are marked historical when the index run moved on, and can be
renamed, reopened or deleted. Incident Mode saves and reopens them today.

## AI investigation layer

The assistant receives an investigation context assembled in Rust from the module that produced it (change,
incident, data flow, drift, archaeology, tests or architecture rules). Answers carry citations built only from the
grounded bundle - never paths invented by a model - and the system prompt treats repository content as untrusted
evidence and asks for separated findings, interpretation, recommendations and unknowns.

## Desktop shell

- Undecorated window with custom minimize, maximize/restore and close controls merged into the top bar; it always
  opens maximized, never fullscreen.
- No overscroll or scroll chaining in any pane or tab.
- Navigation regrouped into Workspace, Understand, Investigate, Govern, Evolution, Analyze, Knowledge and System, with
  an Intelligence Overview pulse and quick actions on the home screen.

## Performance

Selective Monaco language loading: the monaco chunk went from 2,760.11 kB to 2,355.33 kB (gzip 700.49 -> 607.67 kB).

## Verification

220 Rust tests pass, clippy is clean, formatting is clean; the frontend type check, production bundle, command
contract (56/56/56), i18n parity (918 keys per language) and theme parity (15 tokens) pass; the Windows x64 installer
is built with a SHA-256 checksum.

## Deferred (documented in `docs/v0.7.0/`)

Deeper Data Flow chains and symbol-level archaeology are documented in `docs/v0.7.0/`. Model endpoints now also work
over HTTPS through rustls with the Mozilla root store (certificates always validated, no insecure mode).

# CodeCursor 0.6.0

The Software Intelligence foundation: one repository knowledge model, with architecture governance, change
intelligence, incident investigation, data-flow detection and architectural drift built on top of it. This is a
verified increment of the full 0.6.0 program - the engines, the service layer and the CLI are implemented and tested,
while some screens and the AI investigation layer remain specified and documented for a follow-up.

## Unified intelligence model (schema v4)

A new `semantic_relationships` table records typed relationships between the entities that already exist - files,
symbols and external packages - with detection method, source path and line range, analyzer version, resolution
status and a categorical confidence (`DIRECT`, `PARSED`, `INFERRED`, `OBSERVED`, `UNKNOWN`). Rows are derived from
stored imports and symbols inside the snapshot transaction, keep their `first_seen` across reindexing and disappear
when their evidence does. The migration is additive; existing repositories, workspaces, settings, conversations and
history are preserved.

## Architecture Constitution

`.codecursor/architecture.toml` defines layers (glob patterns) and rules: forbidden and allowed dependencies, layer
direction, cycle prohibition, restricted external packages, fan-in/fan-out limits, protected modules and path
exclusions, each with its own severity. The Rust engine validates the document (unknown rule types and layer
references are errors with TOML line numbers) and evaluates it deterministically, reporting every violation with its
concrete evidence path and a documented compliance formula. The new **Architecture rules** screen edits and evaluates
the policy; `codecursor architecture-check` runs the same engine for CI and exits 1 on error-severity violations.

## Change Radar and coverage import

`codecursor change-impact` analyses uncommitted, staged or revision-range changes: direct and indirect dependents by
depth, affected files with their origin, cycles, architecture violations touching the change, historical churn and
candidate tests, all from real evidence. The impact classification is deterministic and documented, and the result is
called potential change impact - not a defect prediction. `codecursor coverage-import` reads LCOV and Cobertura
reports (the XML subset parser validates structure and is bounded; no new dependency) and remaps paths onto the index.

## Incident Mode

`codecursor investigate <repo> <trace-file>` parses Rust, Python, JavaScript/TypeScript, Java, Go and .NET traces,
resolves frames by exact or unique suffix path, finds the containing symbol, adds bounded source context, direct
dependencies and dependents, ownership, churn and candidate tests. Every statement is labelled FACT, CORRELATION or
HYPOTHESIS; ambiguous and unresolved frames are reported with the reason.

## Data Flow

`codecursor flow <repo> [path]` recognises Express/Fastify route calls, FastAPI/Flask decorators and fetch/axios client
references in indexed source, links clients to endpoints only on a literal path match, and reports its limitations.
It is static syntax recognition, not a runtime claim.

## Architecture Drift

`codecursor drift <repo> [from] [to]` compares stored time-lapse frames - real reconstructed commits - into a metric
timeline (files, edges, cycles, members, health, density, fan extremes, policy compliance) and a detailed comparison
with edge deltas, newly introduced and removed cycles and new/resolved violations. No second snapshot store is added.

## Desktop

The shell now opens maximized (never fullscreen) and disables overscroll and scroll chaining in every pane. The
Architecture rules screen is the thirteenth screen and the command contract is 38 commands.

## Verification

209 Rust tests pass, clippy is clean, formatting is clean; the frontend type check, production bundle, command
contract (38/38/38), i18n parity (601 keys per language) and theme parity (15 tokens) pass; the Windows x64 installer
is built with a SHA-256 checksum.

## Deferred (documented in `docs/v0.6.0/`)

The Data Flow, Incident Mode and Drift screens, saved local investigations, the visual rule builder, Code
Archaeology and the AI investigation layer are specified but not implemented in this build. No placeholder screen or
fabricated data stands in for them.

# CodeCursor 0.5.0

A full interface overhaul. The same twelve screens and the same 35-command contract, rebuilt on one design system so
the product reads like a professional IDE companion instead of a collection of panels. No backend behaviour changed.

## Design foundation

A layered surface palette (canvas, surface, raised, elevated) now drives both themes from one set of HSL tokens, with
Geist-first typography, denser 34 px controls, consistent radii and real pressed states. `ui/scripts/check-theme.mjs`
guards token parity between dark and light.

## The shell

- **Command palette (`Ctrl+K`)**: jump to a screen, switch repository, search files or run an action from one list.
- **Keyboard first**: `Ctrl+1..9` for screens, `Ctrl+Shift+F` for search, `Ctrl+B` for the sidebar, `F` to fit the
  architecture graph, `Esc` to dismiss. Settings lists them all.
- **Workspace persistence**: the repository, screen, sidebar width, theme and auto-refresh setting survive a restart.
- The sidebar is resizable (220-320 px) and collapses to 64 px.

## Every screen, refined

- **Overview** rows drill into Explorer with the matching filter pre-applied.
- **Architecture** fills its inspector with graph facts when nothing is selected.
- **Quality** is a report: score band, severity distribution, fix-first recommendations, a grouped rule catalogue and
  a severity-sorted findings table.
- **Impact** centres the file under analysis and turns the blast radius into a walkable depth tree, with deletion,
  bulk deletion and rename simulations in tabs.
- **Time-lapse** is a commit timeline with date filters, an activity chart (files, edges, health) and a frame
  inspector.
- **Ownership** pairs its per-file table with a contributor chart, risk and coverage lists, and shared-ownership bars.
- **Assistant** is a workspace: conversation rail, message cards, source references and code snippets highlighted
  through Monaco's tokenizer.
- **Documentation** is a reader with grouped navigation, search, breadcrumbs, related files and previous/next.
- **Search** groups results by kind and is fully keyboard navigable; **Git** leads with a commit table and a clearer
  comparison inspector; **Explorer** has a sticky file header, inspector tabs and a framed Monaco source view.

## Verification

Type check, production bundle, command contract (35/35/35), i18n parity (560 keys per language), theme parity and the
167-test Rust workspace suite all pass. The installer is rebuilt and checksummed in `dist/`.

# CodeCursor 0.4.0

Enterprise-grade depth across indexing, git intelligence, analysis and automation, without changing the shape of
the product: the same Rust service layer feeds the desktop app, the CLI and the tests.

## Incremental indexing and auto-refresh

A file is parsed once and then served from a content-hash cache until it changes. The `--watch` loop reuses that
cache between polls, and the desktop gains an Auto-refresh toggle (5-600 seconds) that runs the incremental index
while the window is open. There is still no native file watcher; polling is documented instead of hidden.

## Git intelligence

The git walk accepts a branch or revision, an author and a date range (`--branch`, `--author`, `--since`, `--until`),
and the Git view has a filter bar that reindexes with them. The same screen can now compare two commits: files from
git, and import/edge deltas from both commits rebuilt in temporary worktrees.

## Analysis and simulation

- **Ownership**: per-file contributor shares, a bus factor (authors covering 80% of a file's commits) and knowledge
  risk flags, in a new screen and `codecursor ownership`.
- **Bulk removal and rename simulation**: `remove-sim` accepts several paths, and `rename-sim` lists every import a
  rename would require, proposing exact new specifiers for relative JS/TS imports.
- **Secrets scanning**: private keys, provider tokens, JWTs and credential assignments are detected by the scanner
  and reported by the `secret-exposure` rule. Only the kind and line are stored; the value never leaves the file.
- **Commit diff**: `codecursor commit-diff <repo> <base> <head> [--graph]`.

## Automation for CI

`codecursor check <repo>` compares the index against a baseline (a JSON file or the stored one), reports new and
resolved findings and score drift, and exits 1 when the policy fails. Baseline creation, `--min-score`,
`--max-findings` and `--fail-on drift|new|score|any` are supported.

## Platform integration

- **Workspaces and per-repository settings**: groups of repositories plus excludes, included languages, quality
  thresholds and a health threshold, edited in Settings.
- **Read-only SQL console**: one SELECT/CTE, enforced three ways (leading keyword, `sqlite3_stmt_readonly`,
  `PRAGMA query_only`).
- **Exports**: snapshot, findings and time-lapse as JSON, CSV or Markdown.
- **Watchlist and alerts**: in-app notifications when the health score crosses its threshold or a watched metric
  crosses its limit.
- **i18n**: English and Hindi resources; the language switcher lives in Settings.

## Schema

SQLite schema version 3 adds workspaces, repository settings, the parse cache, check baselines, the watchlist and
the health score / reused file counters of each run. A version 2 database is migrated in place on open.

# CodeCursor 0.3.0

Two capabilities that answer questions the current snapshot cannot: how the dependency graph got here, and what a
deletion would cost.

## Dependency time-lapse

Forty commits, sampled evenly across the first four hundred on the first-parent path, are reconstructed one at a time.
For each sample a detached `git worktree` is added under the temp folder, indexed into a throwaway in-memory database,
reduced to the file paths, resolved edges, cycle counts and health score of that commit, and removed again. The live
index is never touched, and a commit that cannot be checked out is reported with its reason instead of being skipped
silently.

The new **Time-lapse** screen lists the frames oldest first. Selecting one shows its counters, its commit message and
the files it contained, so a file that no longer exists can still be seen in the frame where it did.

## Removal simulation

The **Impact** screen and `codecursor remove-sim` now answer "what if this file were deleted": the incoming edges that
would break, the dependents left without any other provider, the cycles that pass through the file, and the files and
edges that would remain. It is computed from the stored graph, so trying a deletion never modifies the index.

## Command line

`codecursor history-build <repo>` rebuilds the time-lapse and prints progress, `codecursor history <repo>` renders the
stored frames, and `codecursor remove-sim <repo> <path>` reports a simulated deletion. All three accept `--json`.

## Schema

SQLite schema version 2 adds `history_frames` and `history_meta`. A database written by 0.2.0 is migrated in place the
first time it is opened.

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