# CodeCursor v0.7.0 - Known Limitations

## Deferred features (specified, not implemented)

| Masterplan phase | Remaining work |
| --- | --- |
| 1 - Shared UI infrastructure | Coverage persistence tables, shared investigation components, universal inspector extension |
| 2 - Visual rule builder | Structured rule editor, layer graph, visual/TOML mode synchronisation |
| 3 - Change Radar workspace | Five-tab desktop screen, coverage import dialog |
| 4 - Incident Mode | Desktop workspace and saved-investigation UI |
| 5 - Data Flow Explorer | Cytoscape canvas, filters, inspector, lazy expansion |
| 6 - Drift monitor | Trend charts, timeline and comparison screen |
| 7 - Code Archaeology | Per-file commit history service and workspace |
| 8 - Test Intelligence | Discovery adapters, source mapping, coverage intelligence, test impact |
| 9 - AI investigation layer | Cross-module context, validated citations, contextual entry points |
| 10 - UI integration | Navigation regroup, Intelligence Overview |
| 11 - Hardening | Remaining performance and transport items |
| 12 - Release validation | Frontend interaction tests, v0.7.0 installer |

## Technical limitations inherited from the baseline

- Parsing is structural, not a compiler front end.
- No native filesystem watcher: polling only.
- AI transport is plain HTTP only; HTTPS is rejected explicitly.
- Documentation content is English; the chrome is English and Hindi.
- Aggregate coverage reports cannot identify which individual test covered a line.
- Data Flow recognises only literal Express/Fastify/FastAPI/Flask routes and fetch/axios references.

## Environment limitations

- No Playwright/Vitest offline, so UI interaction tests are not run.
- No interactive desktop review from this shell; theme and resize checks are unverified.
- NSIS installers abort when executed from the workspace path in this sandbox; they run from `%TEMP%`.
