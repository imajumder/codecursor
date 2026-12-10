# CodeCursor v0.8.0 - UI Specification

## Design language

Continue the existing system: flat 9 px panels, 7 px controls, four surface levels, sentence-case labels, monospace
for IDs, timestamps, paths and metrics, dark and light themes from the same 15 tokens. Runtime Intelligence must read
as part of CodeCursor, not as a generic observability dashboard. No gradients, glows or decorative cards.

## Navigation

A new `RUNTIME` group between INVESTIGATE and EVOLUTION:

```
RUNTIME
  Runtime Overview
  Trace Explorer
  Execution Graph
  Performance
  Behaviour Changes
  Datasets
```

No entry is shown until its screen is functional. `Ctrl+1..9` follows the visible order; the command palette lists
the runtime screens with the others.

## Runtime Overview

- Summary band: datasets, traces, spans, observed services, source-mapped spans, unmapped spans, error spans.
- Latest dataset card (name, revision, window, imported at) and receiver status (stopped / listening address,
  spans accepted and rejected).
- Recent activity list (last imports and receiver sessions).
- Quick actions: Import traces, Start receiver, Trace Explorer, Execution Graph, Compare datasets.
- Empty state: onboarding panel with import and optional receiver setup.
- All numbers come from `RuntimeOverviewView`; nothing is computed in React.

## Trace Explorer

Three columns:

| Column | Content |
| --- | --- |
| Left | Filter toolbar (trace ID search, service, operation, duration min/max, errors only, dataset, time range), paginated trace table (50 per page, pagination mandatory) |
| Centre | Waterfall for the selected trace: hierarchical rows, duration bars positioned by start time, service, operation, status, mapping indicator; span selection |
| Right | Inspector: identity, timing (start, end, duration, parent-relative), status and events, attributes (resource / span / scope, grouped), source mapping with classification and diagnostics, relationships (parent, children, siblings) |

Source action is offered only for a verified mapping; it opens Explorer at the mapped line. A trace with no mapping
shows "not mapped" with the reason, never a fake button.

## Execution Graph

- Large Cytoscape canvas with mode selector: Static, Observed, Combined.
- Legend explaining every edge style (solid static, dashed observed with count, dotted inferred, faint unresolved).
- Filters: dataset, service, operation, time window, edge types, resolved/unmapped, minimum observation count, search.
- Interactions: select node/edge, expand neighbours, collapse, focus, reset, fit, open source, open trace, open inspector.
- Bounded queries with lazy neighbourhood expansion.
- Comparison mode section listing STATIC ONLY / OBSERVED ONLY / BOTH / UNRESOLVED with the dataset window always
  visible and the explicit caveat that "static only" does not mean unused.

## Performance

- Top: dataset, time range, service, revision.
- Overview metrics: spans, traces, services, error spans, median duration.
- ECharts: latency distribution, percentile trends, service comparison, performance timeline.
- Operation table: samples, min, median, p90, p95, max, error rate - with the sample count always visible.
- Inspector: selected operation, statistics, related traces, source symbols, evidence.
- Percentiles are hidden or marked insufficient below the configured minimum sample count.

## Behaviour Changes

- Baseline and candidate dataset selectors, revision labels, service/operation filters.
- Compatibility warnings (repository, revision, services, environments, sampling metadata).
- Summary: newly observed, no longer observed, latency increased/decreased, error-rate changes, insufficient evidence.
- Detail: before/after metrics per operation, execution relationships, trace links, source references, dataset metadata.
- Wording never implies causation.

## Datasets

- Table: name, format, revision, status, traces, spans, services, size, imported at.
- Actions: rename, reassign repository (with explicit warning), delete (confirm), compare, view storage usage.
- Retention settings with a **preview before applying** (oldest datasets and spans that would be pruned).
- Export metadata and aggregates (sensitive attributes excluded by default, explicit opt-in).

## Import flow

1. Choose a file through the native dialog.
2. Rust parses and validates; a preview shows format, time range, services, traces, spans, warnings, missing revision.
3. Repository association is required (the active repository is shown; the user confirms).
4. Duplicate fingerprint: skip / import as named dataset / cancel.
5. Commit; the result shows status (`complete` / `partial`) and diagnostics.

## Universal inspector

Extend the existing frame with runtime kinds: dataset, trace, span, service node, observed edge, mapping, performance
aggregate. Same layout as static entities: kind chip, classification, fields, relationship groups, source links,
actions.

## States, themes and accessibility

Every screen implements loading, empty, partial-import, unmapped and error states with actionable messages. All text
goes through `en.json`/`hi.json`. Keyboard reachability, visible focus, non-colour-only status, sticky headers and
reduced motion are required. Layouts are checked at 1100x700, 1280x800, 1440x900 and larger.
