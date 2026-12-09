# CodeCursor v0.7.0 - UI Specification

## Direction

Keep the v0.5/v0.6 design system: flat 9 px panels, 7 px controls, layered surface tokens, one hue per
meaning, sentence-case labels, monospace values, dark and light themes from the same 15 tokens.

## Target navigation (from the masterplan)

```
WORKSPACE    Intelligence Overview
UNDERSTAND   Architecture, Data Flow, Explorer, Search
INVESTIGATE  Change Radar, Incident Mode, Test Intelligence, Investigations
GOVERN         Architecture Rules
EVOLUTION      Architecture Drift, Code Archaeology, Git History, Ownership, Time-lapse
ANALYZE        Quality
GLOBAL         AI Assistant, Documentation, Settings
```

No entry is added before its screen is functional. Current sidebar: the 0.6.0 screens plus Architecture rules.

## Screens delivered in the 0.6.0/0.7.0 work

| Screen | State |
| --- | --- |
| Architecture rules | Implemented: TOML editor, validation diagnostics, evaluation, layers/rules inspector |
| Change Radar | Deferred |
| Incident Mode | Deferred |
| Data Flow | Deferred |
| Architecture Drift | Deferred |
| Code Archaeology | Deferred |
| Test Intelligence | Deferred |
| Investigations (saved) | Deferred (backend exists) |

## Shared components required for the deferred screens

Investigation header, investigation list, source reference, evidence badge, confidence label, finding row,
evidence inspector, revision label, progress, empty/error states, export menu and save control. The existing
`Metric`, `Section`, `Tabs`, `Badge`, `Meter`, `KeyValue` and `Empty` primitives are the base.

## Interaction and accessibility

Keyboard reachability, visible focus, non-colour-only severity, sticky headers, reduced motion and both themes
are requirements for every new screen. i18n: every new string in `en.json` and `hi.json`.
