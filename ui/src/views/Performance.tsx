import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { api, errorMessage, type OperationStats, type PerformanceFilter } from "../api";
import { AskAssistant, Badge, ErrorBox, Metric, Section, Spinner } from "../components";
import { Inspector } from "../Inspector";
import { useI18n } from "../i18n";
import { chartTheme } from "../theme";

function formatDuration(ns: number): string {
  if (ns >= 1_000_000_000) return (ns / 1_000_000_000).toFixed(2) + " s";
  if (ns >= 1_000_000) return (ns / 1_000_000).toFixed(1) + " ms";
  if (ns >= 1_000) return (ns / 1_000).toFixed(1) + " µs";
  return ns + " ns";
}

function milliseconds(ns: number): number {
  return Number((ns / 1_000_000).toFixed(2));
}

function nanos(value: string): number | null {
  const parsed = Date.parse(value);
  return Number.isNaN(parsed) ? null : parsed * 1_000_000;
}

function key(entry: OperationStats): string {
  return (entry.service ?? "") + "|" + entry.operation + "|" + entry.kind;
}

/** Source-aware performance of one runtime dataset, aggregated in Rust. */
export default function Performance({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const palette = chartTheme();
  const [datasetId, setDatasetId] = useState<number | null>(null);
  const [service, setService] = useState("");
  const [operation, setOperation] = useState("");
  const [minSamples, setMinSamples] = useState(20);
  const [selected, setSelected] = useState<string | null>(null);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");

  const datasets = useQuery({
    queryKey: ["runtime-datasets", repositoryId],
    queryFn: () => api.runtimeDatasets(repositoryId),
  });
  const activeDataset = datasetId ?? datasets.data?.[0]?.id ?? null;
  const dataset = datasets.data?.find((entry) => entry.id === activeDataset);
  const services = useQuery({
    queryKey: ["runtime-services", activeDataset],
    queryFn: () => api.runtimeTraceServices(activeDataset!),
    enabled: activeDataset !== null,
  });

  const filter: PerformanceFilter = {
    service: service || null,
    operation: operation.trim() || null,
    min_samples: minSamples,
    start_after: nanos(from),
    start_before: nanos(to),
  };
  const report = useQuery({
    queryKey: ["runtime-performance", activeDataset, filter],
    queryFn: () => api.queryRuntimePerformance(activeDataset!, filter),
    enabled: activeDataset !== null,
  });

  const data = report.data;
  const current = data?.operations.find((entry) => key(entry) === selected) ?? null;
  const timeline = data?.timeline ?? [];
  const ranking = (data?.operations ?? []).slice(0, 10);

  const timelineOption = {
    grid: { left: 52, right: 44, top: 26, bottom: 24 },
    tooltip: { trigger: "axis" },
    legend: {
      top: 0,
      right: 0,
      icon: "roundRect",
      itemWidth: 8,
      itemHeight: 8,
      textStyle: { color: palette.text, fontSize: 10 },
    },
    xAxis: {
      type: "category",
      data: timeline.map((point) =>
        new Date(point.start / 1_000_000).toLocaleTimeString(),
      ),
      axisLabel: { color: palette.axis, fontSize: 10 },
      axisLine: { lineStyle: { color: palette.grid } },
      axisTick: { show: false },
    },
    yAxis: [
      {
        type: "value",
        name: "ms",
        nameTextStyle: { color: palette.axis, fontSize: 10 },
        axisLabel: { color: palette.axis, fontSize: 10 },
        splitLine: { lineStyle: { color: palette.grid } },
      },
      {
        type: "value",
        name: "err",
        nameTextStyle: { color: palette.axis, fontSize: 10 },
        axisLabel: { color: palette.axis, fontSize: 10 },
        splitLine: { show: false },
      },
    ],
    series: [
      {
        name: t("performance.median"),
        type: "line",
        smooth: true,
        symbol: "none",
        lineStyle: { width: 1.5, color: palette.primary },
        data: timeline.map((point) => milliseconds(point.median_ns)),
      },
      {
        name: t("performance.errors"),
        type: "bar",
        yAxisIndex: 1,
        itemStyle: { color: palette.danger },
        data: timeline.map((point) => point.errors),
      },
    ],
  };

  const distributionOption = {
    grid: { left: 48, right: 24, top: 16, bottom: 28 },
    tooltip: {},
    xAxis: {
      type: "category",
      data: (data?.latency_buckets ?? []).map((bucket) => milliseconds(bucket.start_ns)),
      axisLabel: { color: palette.axis, fontSize: 10, formatter: (value: number) => value + " ms" },
      axisLine: { lineStyle: { color: palette.grid } },
      axisTick: { show: false },
    },
    yAxis: {
      type: "value",
      axisLabel: { color: palette.axis, fontSize: 10 },
      splitLine: { lineStyle: { color: palette.grid } },
    },
    series: [
      {
        name: t("performance.samples"),
        type: "bar",
        itemStyle: { color: palette.primary },
        data: (data?.latency_buckets ?? []).map((bucket) => bucket.count),
      },
    ],
  };

  const rankingOption = {
    grid: { left: 170, right: 30, top: 10, bottom: 20 },
    tooltip: { trigger: "axis" },
    xAxis: {
      type: "value",
      axisLabel: { color: palette.axis, fontSize: 10 },
      splitLine: { lineStyle: { color: palette.grid } },
    },
    yAxis: {
      type: "category",
      inverse: true,
      data: ranking.map((entry) => entry.operation),
      axisLabel: { color: palette.axis, fontSize: 10, width: 160, overflow: "truncate" },
      axisLine: { lineStyle: { color: palette.grid } },
    },
    series: [
      {
        name: t("performance.p95"),
        type: "bar",
        barWidth: 9,
        itemStyle: { color: palette.warning, borderRadius: [0, 4, 4, 0] },
        data: ranking.map((entry) => milliseconds(entry.p95_ns)),
      },
    ],
  };

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-end gap-2 p-4">
          <label>
            <span className="label">{t("runtime.dataset")}</span>
            <select
              className="input w-52"
              value={activeDataset ?? ""}
              onChange={(event) => setDatasetId(Number(event.target.value))}
            >
              {(datasets.data ?? []).map((entry) => (
                <option key={entry.id} value={entry.id}>
                  #{entry.id} {entry.name}
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-[140px] flex-1">
            <span className="label">{t("runtime.service")}</span>
            <select className="input" value={service} onChange={(event) => setService(event.target.value)}>
              <option value="">{t("runtime.allServices")}</option>
              {(services.data ?? []).map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-[140px] flex-1">
            <span className="label">{t("runtime.operation")}</span>
            <input
              className="input font-mono text-[11px]"
              value={operation}
              onChange={(event) => setOperation(event.target.value)}
            />
          </label>
          <label>
            <span className="label">{t("performance.minSamples")}</span>
            <input
              className="input w-24"
              type="number"
              min={1}
              value={minSamples}
              onChange={(event) => setMinSamples(Math.max(1, Number(event.target.value) || 1))}
            />
          </label>
          <label>
            <span className="label">{t("graph.from")}</span>
            <input
              className="input w-44 text-[10.5px]"
              type="datetime-local"
              value={from}
              onChange={(event) => setFrom(event.target.value)}
            />
          </label>
          <label>
            <span className="label">{t("graph.to")}</span>
            <input
              className="input w-44 text-[10.5px]"
              type="datetime-local"
              value={to}
              onChange={(event) => setTo(event.target.value)}
            />
          </label>
          {dataset ? (
            <span className="chip mb-2" title={dataset.source_revision ?? ""}>
              {dataset.source_revision?.slice(0, 7) ?? t("behaviour.unknownRevision")}
            </span>
          ) : null}
        </div>
      </section>

      {report.isLoading ? <Spinner label={t("performance.loading")} /> : null}
      {report.isError ? <ErrorBox message={errorMessage(report.error)} /> : null}

      {data ? (
        <>
          <section className="panel">
            <div className="flex flex-wrap items-center gap-x-8 gap-y-2 p-4">
              <Metric label={t("performance.spans")} value={data.spans} tone="primary" />
              <Metric label={t("performance.traces")} value={data.traces} />
              <Metric label={t("performance.services")} value={data.services} tone="secondary" />
              <Metric
                label={t("performance.errorSpans")}
                value={data.error_spans}
                tone={data.error_spans > 0 ? "danger" : "success"}
              />
              <Metric label={t("performance.median")} value={formatDuration(data.median_ns)} />
              {data.inconsistent_spans > 0 ? (
                <span className="text-[10px] text-warning">
                  {t("performance.inconsistent", { count: data.inconsistent_spans })}
                </span>
              ) : null}
            </div>
          </section>

          <div className="grid gap-4 xl:grid-cols-2">
            <Section title={t("performance.timeline")} subtitle={t("performance.timelineHint")}>
              {timeline.length === 0 ? (
                <p className="text-[11px] text-muted">{t("performance.noData")}</p>
              ) : (
                <ReactECharts option={timelineOption} style={{ height: 240 }} notMerge />
              )}
            </Section>
            <Section title={t("performance.ranking")} subtitle={t("performance.rankingHint")}>
              {ranking.length === 0 ? (
                <p className="text-[11px] text-muted">{t("performance.noData")}</p>
              ) : (
                <ReactECharts option={rankingOption} style={{ height: 240 }} notMerge />
              )}
            </Section>
            <Section
              title={t("performance.distribution")}
              subtitle={t("performance.distributionHint")}
            >
              {(data.latency_buckets ?? []).length === 0 ? (
                <p className="text-[11px] text-muted">{t("performance.noData")}</p>
              ) : (
                <ReactECharts option={distributionOption} style={{ height: 240 }} notMerge />
              )}
            </Section>
          </div>

          <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
            <Section title={t("performance.operations")} subtitle={t("performance.operationsHint")} dense>
              <div className="max-h-[420px] overflow-auto">
                <table className="w-full min-w-[720px] text-left">
                  <thead className="sticky top-0 z-10 bg-card">
                    <tr className="border-b border-line text-[10px] uppercase tracking-[0.09em] text-muted">
                      <th className="px-3 py-1.5 font-medium">{t("performance.operation")}</th>
                      <th className="px-2 py-1.5 font-medium">{t("runtime.service")}</th>
                      <th className="px-2 py-1.5 text-right font-medium">{t("performance.samples")}</th>
                      <th className="px-2 py-1.5 text-right font-medium">{t("performance.median")}</th>
                      <th className="px-2 py-1.5 text-right font-medium">{t("performance.p90")}</th>
                      <th className="px-2 py-1.5 text-right font-medium">{t("performance.p95")}</th>
                      <th className="px-2 py-1.5 text-right font-medium">{t("performance.errorRate")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.operations.map((entry) => (
                      <tr
                        key={key(entry)}
                        className={
                          "table-row cursor-pointer " +
                          (key(entry) === selected ? "bg-elevated" : "")
                        }
                        onClick={() => setSelected(key(entry))}
                      >
                        <td className="max-w-[260px] truncate px-3 py-1 font-mono text-[11px]" title={entry.operation}>
                          {entry.operation}
                          {entry.insufficient ? (
                            <span className="ml-1.5">
                              <Badge tone="warning">{t("performance.insufficient")}</Badge>
                            </span>
                          ) : null}
                        </td>
                        <td className="max-w-[140px] truncate px-2 py-1 text-[10.5px] text-muted">
                          {entry.service ?? "–"}
                        </td>
                        <td className="px-2 py-1 text-right font-mono text-[10.5px]">{entry.samples}</td>
                        <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                          {formatDuration(entry.median_ns)}
                        </td>
                        <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                          {formatDuration(entry.p90_ns)}
                        </td>
                        <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                          {formatDuration(entry.p95_ns)}
                        </td>
                        <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                          {(entry.error_rate * 100).toFixed(1)}%
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Section>

            <div className="flex min-w-0 flex-col gap-4">
              <Inspector
                title={t("performance.inspector")}
                empty={t("performance.selectOperation")}
                actions={
                  current && activeDataset !== null ? (
                    <AskAssistant
                      kind="runtime_performance"
                      subject={String(activeDataset) + ":" + current.operation}
                      question={t("assistant.askPerformance", { operation: current.operation })}
                    />
                  ) : undefined
                }
                kind={current ? current.kind : undefined}
                classification={current ? (current.insufficient ? "INFERRED" : "OBSERVED") : undefined}
                fields={
                  current
                    ? [
                        { label: t("performance.operation"), value: current.operation },
                        { label: t("runtime.service"), value: current.service ?? "–" },
                        { label: t("performance.samples"), value: current.samples },
                        { label: t("performance.min"), value: formatDuration(current.min_ns) },
                        { label: t("performance.median"), value: formatDuration(current.median_ns) },
                        { label: t("performance.mean"), value: formatDuration(current.mean_ns) },
                        { label: t("performance.p90"), value: formatDuration(current.p90_ns) },
                        { label: t("performance.p95"), value: formatDuration(current.p95_ns) },
                        { label: t("performance.max"), value: formatDuration(current.max_ns) },
                        { label: t("performance.errorRate"), value: (current.error_rate * 100).toFixed(1) + "%" },
                        { label: t("performance.inclusive"), value: formatDuration(current.inclusive_ns) },
                        { label: t("performance.exclusive"), value: formatDuration(current.exclusive_ns) },
                      ]
                    : []
                }
                groups={
                  current
                    ? [
                        {
                          label: t("performance.traceIds"),
                          entries: current.trace_ids.map((id) => ({ label: id })),
                        },
                      ]
                    : []
                }
              />

              <Section title={t("performance.serviceComparison")} dense>
                <ul className="flex max-h-64 flex-col divide-y divide-line/60 overflow-y-auto">
                  {data.service_stats.map((entry) => (
                    <li key={entry.service} className="flex items-center gap-2 px-3 py-1.5 text-[10.5px] text-muted">
                      <span className="min-w-0 flex-1 truncate">{entry.service}</span>
                      {entry.insufficient ? <Badge tone="warning">{t("performance.insufficient")}</Badge> : null}
                      <span className="shrink-0 font-mono">{entry.samples}</span>
                      <span className="shrink-0 font-mono">{formatDuration(entry.p95_ns)}</span>
                      <span className="shrink-0 font-mono">{(entry.error_rate * 100).toFixed(1)}%</span>
                    </li>
                  ))}
                </ul>
              </Section>
            </div>
          </div>

          <Section title={t("performance.limitations")}>
            <ul className="list-disc space-y-1 pl-4 text-[10.5px] leading-snug text-muted">
              {data.limitations.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </Section>
        </>
      ) : null}
    </div>
  );
}
