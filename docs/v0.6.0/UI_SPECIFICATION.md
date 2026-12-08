# CodeCursor v0.6.0 - UI Specification

## Direction

Continue the 0.5.0 design system: flat surfaces, 9 px panels, 7 px controls, one hue per meaning,
sentence-case labels, monospace numerals, dark and light themes built from the same 15 tokens.
No gradients, glows or decorative cards.

## Proposed navigation

```
WORKSPACE      Intelligence Overview            (Overview, refined)
UNDERSTAND     Architecture, Data Flow, Explorer, Search
INVESTIGATE    Change Radar, Incident Mode, Architecture Rules
EVOLUTION      Architecture Drift, Code Archaeology
EXISTING       Quality, Ownership, Git History, Time-lapse
GLOBAL         AI Assistant, Settings, Documentation
```

Existing screens stay reachable; no navigation entry is added before its screen exists. In this
increment no new entries are added, because the new screens are deferred.

## New screens (specified, deferred)

| Screen | Layout | Status |
| --- | --- | --- |
| Architecture Rules | TOML editor with validation diagnostics; compliance evaluation with violations and evidence paths; layers/rules inspector | Implemented (visual rule builder and layer graph deferred) |
| Change Radar | Header base/target revision; left modified files; centre impact graph; right risk breakdown, architecture findings, candidate tests, coverage, evidence inspector; tabs Overview/Dependencies/Architecture/Tests/History | Deferred |
| Incident Mode | Left trace input, history, parsed frames; centre investigation results; right evidence inspector | Deferred |
| Data Flow | Full-width interactive graph with search, language/framework/flow filters, inferred/unresolved toggles, lazy expansion, inspector | Deferred |
| Architecture Drift | Snapshot timeline, revision selector, trend charts, before/after comparison | Deferred |
| Code Archaeology | File/symbol selector, commit timeline, churn, related commits, diff panel, ownership | Deferred |

## Universal inspector

The existing shared inspector frame (Architecture, Quality, Impact, Explorer) is the base. Later
phases extend it to endpoints, rules, findings, commits and evidence. Not extended in this increment.

## i18n

Every new string goes through `ui/src/i18n/en.json` and `hi.json`; parity is enforced by
`ui/scripts/check-i18n.mjs`. Documentation content stays English, chrome is translated. No new UI
strings were added in this increment, so parity is unchanged at 560 keys per language.

## Accessibility

Keyboard reachability, visible focus rings, non-colour-only status (badge text plus dot), sticky
table headers, and `prefers-reduced-motion` support are already in the 0.5.0 interface and are
requirements for every new screen.
