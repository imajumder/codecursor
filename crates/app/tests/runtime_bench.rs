//! Bounded performance harness for Runtime Intelligence.
//!
//! Ignored by default so the normal suite stays fast. Run it explicitly:
//!
//! ```text
//! cargo test -p codecursor-app --test runtime_bench -- --ignored --nocapture
//! ```
//!
//! Numbers are measured on the machine that runs it; the recorded table lives
//! in `docs/v0.8.0/PERFORMANCE_PLAN.md`. Memory is not measured - the database
//! size is reported and the interface never loads a dataset.

use std::collections::BTreeMap;
use std::time::Instant;

use codecursor_app::AppService;
use codecursor_runtime::{
    aggregate_performance, build_graph, compare_behaviour, PerformanceFilter, RuntimeDataset,
    RuntimeGraphFilter, RuntimeSpan, RuntimeTrace, TraceFilter,
};

/// 100 spans per trace, 5 services, 20 operations, a chain per trace.
fn spanned(count: usize) -> Vec<RuntimeSpan> {
    let services = ["gateway", "checkout", "billing", "database", "queue"];
    let mut spans = Vec::with_capacity(count);
    for index in 0..count {
        let trace_id = format!("{:032x}", index / 100 + 1);
        let span_id = format!("{:016x}", index + 1);
        let parent_span_id = if index % 100 == 0 {
            None
        } else {
            Some(format!("{:016x}", index))
        };
        let start = 1_000_000_000u64 + index as u64 * 1_000;
        let duration = 100 + (index % 500) as u64;
        spans.push(RuntimeSpan {
            trace_id,
            span_id,
            parent_span_id,
            name: format!("operation-{}", index % 20),
            kind: "server".to_string(),
            start,
            end: start + duration,
            duration,
            service: Some(services[index % services.len()].to_string()),
            operation: Some(format!("op-{}", index % 20)),
            status_code: if index % 50 == 0 { "error" } else { "ok" }.to_string(),
            resource_attributes_json: "{}".to_string(),
            scope_json: "{}".to_string(),
            attributes_json: "{}".to_string(),
            events_json: "[]".to_string(),
            links_json: "[]".to_string(),
            ..RuntimeSpan::default()
        });
    }
    spans
}

fn traces_of(spans: &[RuntimeSpan]) -> Vec<RuntimeTrace> {
    let mut by_trace: BTreeMap<&str, Vec<&RuntimeSpan>> = BTreeMap::new();
    for span in spans {
        by_trace
            .entry(span.trace_id.as_str())
            .or_default()
            .push(span);
    }
    by_trace
        .into_iter()
        .map(|(trace_id, members)| {
            let start = members.iter().map(|span| span.start).min().unwrap_or(0);
            let end = members.iter().map(|span| span.end).max().unwrap_or(0);
            RuntimeTrace {
                trace_id: trace_id.to_string(),
                start,
                end,
                duration: end.saturating_sub(start),
                span_count: members.len() as u32,
                status: "ok".to_string(),
                ..RuntimeTrace::default()
            }
        })
        .collect()
}

fn measure<T>(operation: impl FnOnce() -> T) -> (u128, T) {
    let start = Instant::now();
    let value = operation();
    (start.elapsed().as_millis(), value)
}

fn bench(count: usize) {
    let service = AppService::in_memory().expect("service");
    let spans = spanned(count);
    let traces = traces_of(&spans);
    let dataset = RuntimeDataset {
        repository_id: 1,
        name: format!("bench-{count}"),
        import_source: "file".to_string(),
        format: "otlp-json".to_string(),
        fingerprint: format!("bench-{count}"),
        status: "complete".to_string(),
        ..RuntimeDataset::default()
    };

    let (insert_ms, id) = measure(|| {
        service
            .runtime()
            .insert_dataset(&dataset, &traces, &spans, &[])
            .expect("inserted")
    });
    let size = service.runtime().storage_bytes().expect("size");
    let first_trace = traces[0].trace_id.clone();
    let (trace_ms, _) = measure(|| {
        service
            .runtime()
            .trace(id, &first_trace)
            .expect("trace lookup")
    });
    let (page_ms, _) = measure(|| {
        service
            .runtime()
            .query_traces(id, &TraceFilter::default(), 50, 0)
            .expect("trace page")
    });
    let (waterfall_ms, _) = measure(|| {
        service
            .runtime()
            .spans_of_trace(id, &first_trace)
            .expect("waterfall")
    });
    let (performance_ms, _) = measure(|| {
        aggregate_performance(
            id,
            &spans,
            traces.len() as u32,
            &PerformanceFilter::default(),
        )
    });
    let (graph_ms, _) =
        measure(|| build_graph(id, &spans, &[], &[], &RuntimeGraphFilter::default()));
    let comparison_ms = if count <= 10_000 {
        let mut other = dataset.clone();
        other.id = 2;
        Some(
            measure(|| {
                compare_behaviour(
                    &dataset,
                    traces.len() as u32,
                    &spans,
                    &other,
                    traces.len() as u32,
                    &spans,
                    20,
                )
            })
            .0,
        )
    } else {
        None
    };

    println!(
        "{count:>7} | {insert_ms:>6} | {size:>10} | {trace_ms:>5} | {page_ms:>4} | {waterfall_ms:>9} | {performance_ms:>4} | {graph_ms:>5} | {}",
        comparison_ms.map(|value| value.to_string()).unwrap_or_else(|| "-".to_string())
    );
}

#[test]
#[ignore = "performance harness; run explicitly with --ignored"]
fn runtime_benchmarks() {
    println!(
        "\n  spans | insert | db size B | trace | page | waterfall | perf | graph | compare (ms)"
    );
    for count in [1_000, 10_000, 100_000] {
        bench(count);
    }
}
