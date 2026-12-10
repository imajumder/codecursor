# CodeCursor v0.8.0 - Performance Plan

## Principle

Runtime telemetry grows faster than source indexes. Every query is bounded, paginated or aggregated in Rust/SQLite;
React never receives a whole dataset.

## Dataset sizes

Generate deterministic synthetic OTLP JSON fixtures at:

| Size | Purpose |
| --- | --- |
| 1 000 spans | Functional tests and quick benchmarks |
| 10 000 spans | Everyday repository scale |
| 100 000 spans | Stress target for v0.8 |

Above 100 000 spans the documented span cap (500 000) applies; the application reports its limits rather than
claiming unlimited support.

## Measurements (record actual results, never estimates)

| Operation | Method |
| --- | --- |
| Import time | `Instant` around `import_runtime_traces` on each fixture |
| Database size | `runtime.db` file size after import |
| Trace list page | `query_runtime_traces` with 50 rows |
| Waterfall preparation | `get_runtime_trace` for the largest fixture trace |
| Graph generation | `query_runtime_graph` at the 500-node cap |
| Performance aggregation | `query_runtime_performance` over the dataset |
| Comparison | `compare_runtime_datasets` between two datasets |
| Memory | Working-set delta of the CLI process around each operation |

The harness is a `codecursor runtime bench <repo> <fixture>` CLI command printing a table (and `--json`). Results are
recorded in PROJECT_STATUS only after they are measured on this machine.

## Engineering targets (proposed budgets, not measured claims)

| Operation at 100k spans | Target |
| --- | --- |
| Import | <= 60 s |
| Trace page query | <= 200 ms |
| Waterfall of one trace | <= 300 ms |
| Graph query (500 nodes) | <= 500 ms |
| Performance aggregation | <= 1 s |
| Comparison | <= 1 s |

## Measured results (2026-12-11, this machine, debug test profile)

From `cargo test -p codecursor-app --test runtime_bench -- --ignored --nocapture`:

| Spans | Insert | DB size | Trace lookup | Trace page | Waterfall | Performance | Graph | Compare |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 000 | 18 ms | 389 KB | < 1 ms | < 1 ms | 1 ms | 5 ms | 1 ms | 6 ms |
| 10 000 | 199 ms | 3.0 MB | < 1 ms | < 1 ms | < 1 ms | 55 ms | 17 ms | 78 ms |
| 100 000 | 2 691 ms | 30.7 MB | < 1 ms | < 1 ms | < 1 ms | 614 ms | 207 ms | not run (harness caps it at 10k) |

These are measurements of the debug test build with synthetic spans, not the optimized release
build; they are recorded as observed, not as guarantees. Memory was not measured: the database size
is reported and the interface never loads a dataset into memory.

## Techniques

- One transaction per dataset; prepared statements reused for span inserts.
- Composite indexes for repository+dataset, dataset+trace, trace+span, service+operation and start time.
- Pagination (50 rows, max 500) and `LIMIT` on every list.
- Aggregation in SQL (`GROUP BY`) and Rust, not in React.
- Lazy graph neighbourhood expansion with node and edge caps.
- Time-window filtering pushed into SQL.
- Cancellable import through the existing `CancellationToken`.
- Bounded caches only; no unbounded attribute retention.

## Duration semantics

- Inclusive duration = `end - start` from the span.
- Exclusive duration = inclusive minus the **union** of direct children intervals (overlaps merged, clamped at zero).
  If children are inconsistent with the parent (outside its interval or producing a negative remainder), the result is
  reported as a limitation for that span instead of a negative number.
- Trace duration is derived from the root span or the min start / max end of the trace; nested spans are never summed.

## Percentile methodology

Nearest-rank: for sorted samples of size `n`, `p`-percentile = value at index `ceil(p/100 * n) - 1` (clamped). The
sample count is always displayed. Below the configurable minimum (default 20 samples) p90/p95 are marked insufficient
rather than shown as if reliable.

## Limits to verify

| Limit | Where |
| --- | --- |
| 50 MiB payload | import and receiver |
| 500 000 spans | import |
| 128 attributes, 8 KiB, depth 4 | attribute storage |
| 500 graph nodes | graph query |
| 50-row pages | trace list |
