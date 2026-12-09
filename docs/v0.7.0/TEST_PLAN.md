# CodeCursor v0.7.0 - Test Plan

## Baseline

At the 0.6.0 tag: 209 Rust tests, 38 commands, 601/601 i18n keys, 15 theme tokens. In this working tree after the
v0.7.0 increments: **231 Rust tests**, 75 commands, 1041/1041 i18n keys, 15 theme tokens. Lighthouse on the running
shell: accessibility 100, best practices 100 (SEO checks do not apply to a desktop app).

## Tests for the visual policy editor

`crates/architecture` unit test `every_rule_type_round_trips_through_toml`: a policy with layers and all nine rule
categories is serialized, re-parsed and compared equal, and absent optional fields are omitted from the text. It
also proved the validator rejects a `layer_direction` rule with fewer than two layers (fixture corrected).

## Tests added in this increment

| Area | Test | Assertion |
| --- | --- | --- |
| Migration | `upgrades_a_version_four_database_to_saved_investigations` | Dropping the v5 tables and setting user_version 4 migrates back to v5; existing files survive; the investigation list is empty and readable |
| Migration | v1 upgrade fixtures | They now also drop the v5 tables, so a v1 database still upgrades all the way to v5 |
| Persistence | `investigations_are_saved_listed_reopened_and_deleted` | Save with evidence against the latest run (not stale), list with the evidence count, rename and replace notes, delete, evidence cascades, empty input rejected |

## Existing regression suite

`cargo test --workspace --offline` covers all v0.6 services (architecture, change, coverage, incident, flow, drift,
relationships) and the storage migrations. It was run before and after the change; nothing was deleted or weakened.

## Frontend

`npx tsc --noEmit`, `node scripts/check-contract.mjs`, `check-i18n.mjs`, `check-theme.mjs` and `vite build` pass.
The Monaco selective-language change was verified by the production bundle: the monaco chunk is 2,355.33 kB
(gzip 607.67 kB), down from 2,760.11 kB (gzip 700.49 kB).

## Deferred

- Frontend interaction tests: no test runner is installable offline.
- Tests for the deferred screens and for Test Intelligence, Archaeology and the AI investigation layer.
- End-to-end fixture runs through the desktop.
