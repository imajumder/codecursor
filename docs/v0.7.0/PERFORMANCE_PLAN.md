# CodeCursor v0.7.0 - Performance Plan

## Measured in this increment

| Change | Before | After |
| --- | --- | --- |
| Monaco chunk (selective language contributions) | 2,760.11 kB, gzip 700.49 kB | 2,355.33 kB, gzip 607.67 kB |

Only the twelve grammars the scanner can classify are imported; unlisted languages open as plain text.

## Existing bounds preserved

- Indexing: content-hash parse cache; cancellable runs; transactional snapshot.
- Coverage import: 20 MiB file cap, 2M line-record cap.
- Incident investigation: 1 MiB trace cap, 10 investigated frames, source context capped.
- Change Radar: 50 changed files, depth clamped to 8, candidate tests capped.
- Data Flow: 2,000 files, 50,000 lines per file, 500 endpoints/clients.
- Relationships: caller-bounded `LIMIT` (maximum 5,000).
- Investigations: list limited to 500 rows, newest first; payload is stored, not re-analysed.

## Planned

- Paginate the investigations list in the UI and add keyset paging if it grows.
- Measure and record indexing, Change Radar, coverage import, incident investigation, graph expansion and
  historical lookup on small and large fixture repositories before making any performance claim.

No performance number is reported unless it was measured.
