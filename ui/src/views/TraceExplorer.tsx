import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Search } from "lucide-react";
import {
  api,
  errorMessage,
  type ReceiverStatus,
  type RuntimeImportPreview,
  type RuntimeSpan,
  type TraceFilter,
} from "../api";
import { AskAssistant, Badge, Empty, ErrorBox, Metric, Section, SourceLink, Spinner, Tabs } from "../components";
import { Inspector } from "../Inspector";
import { useI18n } from "../i18n";
import { useApp } from "../store";

const PAGE = 50;

function formatDuration(ns: number): string {
  if (ns >= 1_000_000_000) return (ns / 1_000_000_000).toFixed(2) + " s";
  if (ns >= 1_000_000) return (ns / 1_000_000).toFixed(1) + " ms";
  if (ns >= 1_000) return (ns / 1_000).toFixed(1) + " µs";
  return ns + " ns";
}

function formatTime(ns: number): string {
  const date = new Date(ns / 1_000_000);
  return Number.isNaN(date.getTime()) ? String(ns) : date.toLocaleString();
}

function nanos(value: string): number | null {
  const parsed = Date.parse(value);
  return Number.isNaN(parsed) ? null : parsed * 1_000_000;
}

function shortId(id: string): string {
  return id.length > 14 ? id.slice(0, 14) + "…" : id;
}

/** Parent-chain depth per span, bounded and cycle-safe. */
function depths(spans: RuntimeSpan[]): Map<string, number> {
  const parents = new Map(spans.map((span) => [span.span_id, span.parent_span_id]));
  const result = new Map<string, number>();
  for (const span of spans) {
    let depth = 0;
    let cursor = parents.get(span.span_id) ?? null;
    const seen = new Set<string>();
    while (cursor && !seen.has(cursor) && depth < 64) {
      seen.add(cursor);
      depth += 1;
      cursor = parents.get(cursor) ?? null;
    }
    result.set(span.span_id, depth);
  }
  return result;
}

function attributeRows(json: string): [string, string][] {
  try {
    const parsed = JSON.parse(json) as Record<string, unknown>;
    return Object.entries(parsed)
      .slice(0, 30)
      .map(([key, value]) => [key, JSON.stringify(value)]);
  } catch {
    return [];
  }
}

/** Runtime trace investigation: list, waterfall and span inspector. */
export default function TraceExplorer({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const [datasetId, setDatasetId] = useState<number | null>(null);
  const [service, setService] = useState("");
  const [operation, setOperation] = useState("");
  const [traceSearch, setTraceSearch] = useState("");
  const [errorsOnly, setErrorsOnly] = useState(false);
  const [minDuration, setMinDuration] = useState("");
  const [maxDuration, setMaxDuration] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [offset, setOffset] = useState(0);
  const [selectedTrace, setSelectedTrace] = useState<string | null>(null);
  const [selectedSpan, setSelectedSpan] = useState<string | null>(null);
  const [leftTrace, setLeftTrace] = useState("");
  const [rightTrace, setRightTrace] = useState("");
  const [importPath, setImportPath] = useState("");
  const [tab, setTab] = useState<"waterfall" | "compare">("waterfall");
  const [port, setPort] = useState("");
  const [receiver, setReceiver] = useState<ReceiverStatus | null>(null);
  const [copied, setCopied] = useState(false);
  const [preview, setPreview] = useState<RuntimeImportPreview | null>(null);
  const [importName, setImportName] = useState("");
  const runtimeRequest = useApp((state) => state.runtimeRequest);
  const clearRuntimeRequest = useApp((state) => state.clearRuntimeRequest);

  // Evidence opened from the assistant selects its dataset and trace once.
  useEffect(() => {
    if (!runtimeRequest) return;
    setDatasetId(runtimeRequest.datasetId);
    setSelectedTrace(runtimeRequest.traceId);
    setSelectedSpan(null);
    clearRuntimeRequest();
  }, [runtimeRequest, clearRuntimeRequest]);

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

  const filter: TraceFilter = {
    trace_id: traceSearch.trim() || null,
    service: service || null,
    operation: operation.trim() || null,
    errors_only: errorsOnly,
    min_duration: minDuration.trim() ? Number(minDuration) * 1_000_000 : null,
    max_duration: maxDuration.trim() ? Number(maxDuration) * 1_000_000 : null,
    start_after: nanos(from),
    start_before: nanos(to),
  };
  const traces = useQuery({
    queryKey: ["runtime-traces", activeDataset, filter, offset],
    queryFn: () => api.queryRuntimeTraces(activeDataset!, filter, PAGE, offset),
    enabled: activeDataset !== null,
  });

  const detail = useQuery({
    queryKey: ["runtime-trace", activeDataset, selectedTrace],
    queryFn: () => api.runtimeTrace(activeDataset!, selectedTrace!),
    enabled: activeDataset !== null && selectedTrace !== null,
  });

  const comparison = useMutation({
    mutationFn: () => api.compareRuntimeTraces(activeDataset!, leftTrace, rightTrace),
  });
  const startReceiver = useMutation({
    mutationFn: () =>
      api.startRuntimeReceiver(repositoryId, port.trim() ? Number(port) : null),
    onSuccess: (status) => setReceiver(status),
  });
  const stopReceiver = useMutation({
    mutationFn: () => api.stopRuntimeReceiver(),
    onSuccess: (status) => setReceiver(status),
  });
  const receiverStatus = useQuery({
    queryKey: ["runtime-receiver"],
    queryFn: () => api.runtimeReceiverStatus(),
    enabled: receiver?.running === true,
    refetchInterval: 2000,
  });
  const activeReceiver = receiverStatus.data ?? receiver;

  async function copyExporter() {
    if (!activeReceiver) return;
    const text = activeReceiver.exporter.map(([key, value]) => key + "=" + value).join("\n");
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Clipboard access can be denied; the lines stay selectable.
    }
  }
  const previewImport = useMutation({
    mutationFn: () => api.previewRuntimeImport(repositoryId, importPath.trim()),
    onSuccess: (result) => setPreview(result),
  });
  const importTraces = useMutation({
    mutationFn: (mode: "skip" | "named") =>
      api.importRuntimeTraces(
        repositoryId,
        importPath.trim(),
        mode === "named" ? importName.trim() || null : null,
        mode,
      ),
    onSuccess: () => {
      setImportPath("");
      setPreview(null);
      setImportName("");
      void queryClient.invalidateQueries({ queryKey: ["runtime-datasets", repositoryId] });
      void queryClient.invalidateQueries({ queryKey: ["runtime-traces"] });
      void queryClient.invalidateQueries({ queryKey: ["runtime-overview", repositoryId] });
    },
  });

  const spans = detail.data?.spans ?? [];
  const ordered = useMemo(() => {
    const depth = depths(spans);
    return [...spans]
      .sort((left, right) => left.start - right.start || right.duration - left.duration)
      .map((span) => ({ span, depth: depth.get(span.span_id) ?? 0 }));
  }, [spans]);

  const traceStart = detail.data?.trace.start ?? 0;
  const traceDuration = Math.max(1, (detail.data?.trace.end ?? 0) - traceStart);
  const selected = spans.find((entry) => entry.span_id === selectedSpan);
  const mapping = detail.data?.mappings.find(
    (entry) => entry.span_id === selectedSpan && entry.confidence !== "UNMAPPED",
  );
  const page = traces.data;
  const pages = page ? Math.max(1, Math.ceil(page.total / PAGE)) : 1;

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-end gap-2 p-4">
          <label>
            <span className="label">{t("runtime.dataset")}</span>
            <select
              className="input w-52"
              value={activeDataset ?? ""}
              onChange={(event) => {
                setDatasetId(Number(event.target.value));
                setOffset(0);
                setSelectedTrace(null);
              }}
            >
              {(datasets.data ?? []).map((entry) => (
                <option key={entry.id} value={entry.id}>
                  #{entry.id} {entry.name} ({entry.span_count})
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-[170px] flex-1">
            <span className="label">{t("runtime.importPath")}</span>
            <input
              className="input font-mono text-[11px]"
              placeholder="traces.json"
              value={importPath}
              onChange={(event) => setImportPath(event.target.value)}
            />
          </label>
          <button
            type="button"
            className="btn"
            disabled={!importPath.trim() || previewImport.isPending}
            onClick={() => previewImport.mutate()}
          >
            {previewImport.isPending ? t("runtimePreview.previewing") : t("runtimePreview.preview")}
          </button>
          <label className="min-w-[150px] flex-1">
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
          <label className="min-w-[150px] flex-1">
            <span className="label">{t("runtime.operation")}</span>
            <input
              className="input font-mono text-[11px]"
              value={operation}
              onChange={(event) => setOperation(event.target.value)}
            />
          </label>
          <label className="flex items-center gap-1.5 pb-2 text-[11px] text-muted">
            <input
              type="checkbox"
              checked={errorsOnly}
              onChange={(event) => setErrorsOnly(event.target.checked)}
            />
            {t("runtime.errorsOnly")}
          </label>
          <label>
            <span className="label">{t("runtime.minDurationMs")}</span>
            <input
              className="input w-20"
              type="number"
              min={0}
              value={minDuration}
              onChange={(event) => setMinDuration(event.target.value)}
            />
          </label>
          <label>
            <span className="label">{t("runtime.maxDurationMs")}</span>
            <input
              className="input w-20"
              type="number"
              min={0}
              value={maxDuration}
              onChange={(event) => setMaxDuration(event.target.value)}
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
        </div>
        {importTraces.isError ? (
          <div className="px-4 pb-3">
            <ErrorBox message={errorMessage(importTraces.error)} />
          </div>
        ) : null}
        {importTraces.data ? (
          <p className="border-t border-line px-4 py-1.5 text-[10.5px] text-muted">
            {importTraces.data.skipped
              ? t("runtime.importSkipped", { id: importTraces.data.duplicate_of ?? 0 })
              : t("runtime.imported", {
                  traces: importTraces.data.dataset.trace_count,
                  spans: importTraces.data.dataset.span_count,
                  rejected: importTraces.data.rejected,
                })}
          </p>
        ) : null}
        {previewImport.isError ? (
          <div className="px-4 pb-3">
            <ErrorBox message={errorMessage(previewImport.error)} />
          </div>
        ) : null}
        {preview ? (
          <div className="flex flex-col gap-2 border-t border-line px-4 py-2 text-[10.5px] text-muted">
            <div className="flex flex-wrap items-center gap-x-6 gap-y-1">
              <span className="font-mono text-ink">{preview.format}</span>
              <span>
                {preview.traces} {t("runtimeOverview.traceShort")} · {preview.spans}{" "}
                {t("runtimeOverview.spanShort")}
              </span>
              {preview.rejected > 0 ? (
                <span className="text-warning">
                  {t("runtimePreview.rejected", { count: preview.rejected })}
                </span>
              ) : null}
              <span>{t("runtimePreview.services", { count: preview.services.length })}</span>
              {preview.observed_start !== null && preview.observed_end !== null ? (
                <span className="font-mono">
                  {formatTime(preview.observed_start)} → {formatTime(preview.observed_end)}
                </span>
              ) : null}
              <span className="font-mono">
                {preview.source_revision?.slice(0, 7) ?? t("behaviour.unknownRevision")}
              </span>
            </div>
            {preview.services.length > 0 ? (
              <div className="flex flex-wrap gap-1">
                {preview.services.slice(0, 12).map((entry) => (
                  <span key={entry} className="chip">
                    {entry}
                  </span>
                ))}
              </div>
            ) : null}
            {preview.diagnostics.length > 0 ? (
              <ul className="flex max-h-24 flex-col overflow-y-auto font-mono text-[9.5px]">
                {preview.diagnostics.slice(0, 20).map((entry, index) => (
                  <li key={index} className="truncate" title={entry.message}>
                    {entry.severity}: {entry.message}
                  </li>
                ))}
              </ul>
            ) : null}
            {preview.reuse ? (
              <p className="text-warning">
                {t("runtimePreview.duplicate", { id: preview.reuse[0], name: preview.reuse[1] })}
              </p>
            ) : null}
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className="btn-primary h-7 px-2 text-[10.5px]"
                disabled={importTraces.isPending}
                onClick={() => importTraces.mutate("skip")}
              >
                {t("runtimePreview.import")}
              </button>
              {preview.reuse ? (
                <>
                  <input
                    className="input h-7 min-w-[160px] flex-1 text-[11px]"
                    placeholder={t("runtimePreview.newName")}
                    value={importName}
                    onChange={(event) => setImportName(event.target.value)}
                  />
                  <button
                    type="button"
                    className="btn h-7 px-2 text-[10.5px]"
                    disabled={!importName.trim() || importTraces.isPending}
                    onClick={() => importTraces.mutate("named")}
                  >
                    {t("runtimePreview.importNamed")}
                  </button>
                </>
              ) : null}
              <button
                type="button"
                className="btn h-7 px-2 text-[10.5px]"
                onClick={() => setPreview(null)}
              >
                {t("investigations.cancel")}
              </button>
            </div>
          </div>
        ) : null}
      </section>

      {datasets.isLoading ? <Spinner label={t("runtime.loading")} /> : null}
      {datasets.isError ? <ErrorBox message={errorMessage(datasets.error)} /> : null}
      {datasets.data && datasets.data.length === 0 ? (
        <Empty title={t("runtime.emptyTitle")} message={t("runtime.emptyHint")} />
      ) : null}

      <Section title={t("receiver.title")} subtitle={t("receiver.hint")} dense>
        <div className="flex flex-col gap-2 p-3">
          {activeReceiver?.running ? (
            <>
              <div className="flex flex-wrap items-center gap-x-8 gap-y-2">
                <Metric label={t("receiver.address")} value={activeReceiver.address ?? "–"} tone="success" />
                <Metric label={t("receiver.accepted")} value={activeReceiver.accepted} tone="success" />
                <Metric
                  label={t("receiver.rejected")}
                  value={activeReceiver.rejected}
                  tone={activeReceiver.rejected > 0 ? "danger" : undefined}
                />
                <Metric label={t("receiver.spans")} value={activeReceiver.spans} />
                <button
                  type="button"
                  className="btn h-7 px-2 text-[10.5px]"
                  disabled={stopReceiver.isPending}
                  onClick={() => stopReceiver.mutate()}
                >
                  {t("receiver.stop")}
                </button>
              </div>
              <div className="flex min-w-0 items-center gap-2">
                <span className="shrink-0 font-mono text-[10px] text-muted">{t("receiver.token")}</span>
                <span className="min-w-0 flex-1 truncate font-mono text-[10px] text-ink" title={activeReceiver.token ?? ""}>
                  {activeReceiver.token}
                </span>
              </div>
              <div>
                <div className="mb-1 flex items-center gap-2">
                  <p className="overline">Exporter</p>
                  <button
                    type="button"
                    className="btn h-5 px-1.5 text-[9.5px]"
                    onClick={() => void copyExporter()}
                  >
                    {copied ? t("receiver.copied") : t("receiver.copy")}
                  </button>
                </div>
                <pre className="max-h-32 overflow-auto rounded-[6px] border border-line bg-canvas px-2 py-1.5 font-mono text-[9.5px] leading-relaxed text-muted">
                  {activeReceiver.exporter.map(([key, value]) => key + "=" + value).join("\n")}
                </pre>
              </div>
              {activeReceiver.last_status ? (
                <p className="text-[10px] text-muted">{activeReceiver.last_status}</p>
              ) : null}
            </>
          ) : (
            <div className="flex flex-wrap items-center gap-2">
              <label className="flex items-center gap-1.5 text-[11px] text-muted">
                {t("receiver.port")}
                <input
                  className="input h-7 w-20 font-mono text-[11px]"
                  placeholder="4318"
                  value={port}
                  onChange={(event) => setPort(event.target.value)}
                />
              </label>
              <button
                type="button"
                className="btn-primary h-7 px-2 text-[11px]"
                disabled={startReceiver.isPending}
                onClick={() => startReceiver.mutate()}
              >
                {startReceiver.isPending ? t("receiver.starting") : t("receiver.start")}
              </button>
              <span className="text-[10px] text-muted">{t("receiver.loopback")}</span>
            </div>
          )}
          {startReceiver.isError ? <ErrorBox message={errorMessage(startReceiver.error)} /> : null}
          {stopReceiver.isError ? <ErrorBox message={errorMessage(stopReceiver.error)} /> : null}
        </div>
      </Section>

      {activeDataset !== null ? (
        <div className="grid gap-4 xl:grid-cols-[320px_minmax(0,1fr)]">
          <Section
            title={t("runtime.traces")}
            subtitle={
              dataset
                ? t("runtime.tracesHint") +
                  " · " +
                  dataset.name +
                  " · " +
                  (dataset.source_revision?.slice(0, 7) ?? t("behaviour.unknownRevision"))
                : t("runtime.tracesHint")
            }
            dense
          >
            <div className="flex items-center gap-1.5 border-b border-line px-2.5 py-1.5">
              <Search className="h-3.5 w-3.5 shrink-0 text-muted" />
              <input
                className="w-full bg-transparent font-mono text-[11px] text-ink outline-none placeholder:text-muted"
                placeholder={t("runtime.searchTrace")}
                value={traceSearch}
                onChange={(event) => {
                  setTraceSearch(event.target.value);
                  setOffset(0);
                }}
              />
            </div>
            {traces.isLoading ? (
              <div className="p-3">
                <Spinner label={t("runtime.loadingTraces")} />
              </div>
            ) : traces.isError ? (
              <div className="p-3">
                <ErrorBox message={errorMessage(traces.error)} />
              </div>
            ) : page && page.traces.length > 0 ? (
              <ul className="flex max-h-[540px] flex-col overflow-y-auto">
                {page.traces.map((trace) => (
                  <li key={trace.trace_id}>
                    <button
                      type="button"
                      onClick={() => {
                        setSelectedTrace(trace.trace_id);
                        setSelectedSpan(null);
                      }}
                      className={
                        "flex w-full flex-col gap-0.5 border-b border-line/60 px-2.5 py-1.5 text-left transition-colors " +
                        (trace.trace_id === selectedTrace ? "bg-elevated" : "hover:bg-elevated/40")
                      }
                    >
                      <span className="flex items-center gap-1.5">
                        <span className="min-w-0 flex-1 truncate font-mono text-[10.5px] text-ink" title={trace.trace_id}>
                          {shortId(trace.trace_id)}
                        </span>
                        {trace.status === "error" ? <Badge tone="error">error</Badge> : null}
                      </span>
                      <span className="flex items-center gap-2 text-[9.5px] text-muted">
                        <span className="truncate">{trace.root_service ?? "–"}</span>
                        <span className="shrink-0 font-mono">{formatTime(trace.start)}</span>
                        <span className="ml-auto shrink-0 font-mono">{formatDuration(trace.duration)}</span>
                        <span className="shrink-0 font-mono">{trace.span_count}</span>
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="px-3 py-3 text-[11px] text-muted">{t("runtime.noTraces")}</p>
            )}
            <div className="flex items-center justify-between gap-2 border-t border-line px-2.5 py-1.5 text-[10px] text-muted">
              <span>{t("runtime.pageOf", { page: Math.floor(offset / PAGE) + 1, pages })}</span>
              <span className="flex items-center gap-1">
                <button
                  type="button"
                  className="btn h-6 px-2 text-[10px]"
                  disabled={offset === 0}
                  onClick={() => setOffset(Math.max(0, offset - PAGE))}
                >
                  {t("runtime.previous")}
                </button>
                <button
                  type="button"
                  className="btn h-6 px-2 text-[10px]"
                  disabled={!page || offset + PAGE >= page.total}
                  onClick={() => setOffset(offset + PAGE)}
                >
                  {t("runtime.next")}
                </button>
              </span>
            </div>
          </Section>

          <div className="flex min-w-0 flex-col gap-4">
            <Section
              title={t("runtime.investigation")}
              subtitle={
                detail.data
                  ? `${detail.data.trace.trace_id} · ${formatDuration(detail.data.trace.duration)}`
                  : t("runtime.selectTrace")
              }
              dense
              action={
                <Tabs
                  value={tab}
                  onChange={setTab}
                  tabs={[
                    { id: "waterfall", label: t("runtime.waterfall") },
                    { id: "compare", label: t("runtime.compare") },
                  ]}
                />
              }
            >
              {tab === "waterfall" ? (
                !selectedTrace ? (
                  <p className="p-4 text-[11.5px] text-muted">{t("runtime.selectTrace")}</p>
                ) : detail.isLoading ? (
                  <div className="p-3">
                    <Spinner label={t("runtime.loadingTrace")} />
                  </div>
                ) : detail.isError ? (
                  <div className="p-3">
                    <ErrorBox message={errorMessage(detail.error)} />
                  </div>
                ) : ordered.length === 0 ? (
                  <p className="p-4 text-[11.5px] text-muted">{t("runtime.noTraces")}</p>
                ) : (
                  <div className="flex flex-col p-2">
                    <div className="mb-1 flex items-center gap-2 px-1 text-[9.5px] text-muted">
                      <span className="w-4" />
                      <span className="flex-1">{t("runtime.timeline")}</span>
                      <span className="font-mono">{formatTime(traceStart)}</span>
                    </div>
                    {ordered.map(({ span, depth }) => {
                      const left = Math.min(100, Math.max(0, ((span.start - traceStart) / traceDuration) * 100));
                      const width = Math.min(100 - left, Math.max(0.6, (span.duration / traceDuration) * 100));
                      return (
                        <button
                          key={span.span_id}
                          type="button"
                          onClick={() => setSelectedSpan(span.span_id)}
                          className={
                            "flex items-center gap-1.5 rounded-[5px] px-1 py-[3px] text-left transition-colors " +
                            (span.span_id === selectedSpan ? "bg-elevated" : "hover:bg-elevated/40")
                          }
                        >
                          <span
                            className="shrink-0 truncate font-mono text-[10px] text-muted"
                            style={{ width: 170 + depth * 10, paddingLeft: depth * 10 }}
                            title={span.name}
                          >
                            {span.name}
                          </span>
                          <span className="relative h-2.5 min-w-0 flex-1 overflow-hidden rounded-[2px] bg-line/40">
                            <span
                              className={
                                "absolute inset-y-0 rounded-[2px] " +
                                (span.status_code === "error" ? "bg-danger/70" : "bg-primary/60")
                              }
                              style={{ left: left + "%", width: width + "%" }}
                            />
                          </span>
                          <span className="w-16 shrink-0 text-right font-mono text-[9.5px] text-muted">
                            {formatDuration(span.duration)}
                          </span>
                          <span className="w-20 shrink-0 truncate text-[9px] text-muted">
                            {span.service ?? ""}
                          </span>
                          <span
                            className={
                              "h-1.5 w-1.5 shrink-0 rounded-full " +
                              (detail.data?.mappings.some(
                                (entry) => entry.span_id === span.span_id && entry.confidence !== "UNMAPPED",
                              )
                                ? "bg-success"
                                : "bg-muted/40")
                            }
                            title={t("runtime.mappingIndicator")}
                          />
                        </button>
                      );
                    })}
                  </div>
                )
              ) : (
                <div className="flex flex-col gap-3 p-3">
                  <div className="flex flex-wrap items-end gap-2">
                    <label className="min-w-[140px] flex-1">
                      <span className="label">{t("runtime.baseline")}</span>
                      <select className="input h-8 text-[11px]" value={leftTrace} onChange={(event) => setLeftTrace(event.target.value)}>
                        <option value="">–</option>
                        {(page?.traces ?? []).map((trace) => (
                          <option key={trace.trace_id} value={trace.trace_id}>
                            {shortId(trace.trace_id)}
                          </option>
                        ))}
                      </select>
                    </label>
                    <label className="min-w-[140px] flex-1">
                      <span className="label">{t("runtime.candidate")}</span>
                      <select className="input h-8 text-[11px]" value={rightTrace} onChange={(event) => setRightTrace(event.target.value)}>
                        <option value="">–</option>
                        {(page?.traces ?? []).map((trace) => (
                          <option key={trace.trace_id} value={trace.trace_id}>
                            {shortId(trace.trace_id)}
                          </option>
                        ))}
                      </select>
                    </label>
                    <button
                      type="button"
                      className="btn"
                      disabled={!leftTrace || !rightTrace || leftTrace === rightTrace || comparison.isPending}
                      onClick={() => comparison.mutate()}
                    >
                      {t("runtime.compareAction")}
                    </button>
                  </div>
                  {comparison.isError ? <ErrorBox message={errorMessage(comparison.error)} /> : null}
                  {comparison.data ? (
                    <div className="flex flex-col gap-2">
                      {!comparison.data.comparable ? (
                        <p className="text-[11px] text-warning">{comparison.data.reason}</p>
                      ) : null}
                      <div className="flex flex-wrap gap-x-8 gap-y-2">
                        <Metric label={t("runtime.sharedOperations")} value={comparison.data.shared_operations} />
                        <Metric label={t("runtime.durationDelta")} value={formatDuration(Math.abs(comparison.data.duration_delta)) + (comparison.data.duration_delta >= 0 ? " +" : " −")} />
                        <Metric label={t("runtime.slower")} value={comparison.data.slower.length} tone="danger" />
                        <Metric label={t("runtime.faster")} value={comparison.data.faster.length} tone="success" />
                        <Metric label={t("runtime.newErrors")} value={comparison.data.new_error_spans.length} tone={comparison.data.new_error_spans.length > 0 ? "danger" : undefined} />
                      </div>
                      {comparison.data.slower.length > 0 ? (
                        <div>
                          <p className="overline mb-1">{t("runtime.slower")}</p>
                          <ul className="flex flex-col gap-0.5 font-mono text-[10px] text-muted">
                            {comparison.data.slower.slice(0, 10).map((entry) => (
                              <li key={entry.operation} className="flex items-center gap-2">
                                <span className="min-w-0 flex-1 truncate">{entry.operation}</span>
                                <span>{formatDuration(entry.left_ns)} → {formatDuration(entry.right_ns)}</span>
                              </li>
                            ))}
                          </ul>
                        </div>
                      ) : null}
                      {comparison.data.right_only.length > 0 ? (
                        <div>
                          <p className="overline mb-1">{t("runtime.newlyObserved")}</p>
                          <ul className="flex flex-col gap-0.5 font-mono text-[10px] text-muted">
                            {comparison.data.right_only.slice(0, 10).map((operation) => (
                              <li key={operation} className="truncate">{operation}</li>
                            ))}
                          </ul>
                        </div>
                      ) : null}
                      {comparison.data.left_only.length > 0 ? (
                        <div>
                          <p className="overline mb-1">{t("runtime.noLongerObserved")}</p>
                          <ul className="flex flex-col gap-0.5 font-mono text-[10px] text-muted">
                            {comparison.data.left_only.slice(0, 10).map((operation) => (
                              <li key={operation} className="truncate">{operation}</li>
                            ))}
                          </ul>
                        </div>
                      ) : null}
                      <p className="text-[10px] text-muted">{t("runtime.compareCaveat")}</p>
                    </div>
                  ) : null}
                </div>
              )}
            </Section>

            <Inspector
              title={t("runtime.spanInspector")}
              empty={t("runtime.selectSpan")}
              actions={
                activeDataset === null ? undefined : selected ? (
                  <AskAssistant
                    kind="runtime_span"
                    subject={activeDataset + ":" + (selectedTrace ?? "") + ":" + selected.span_id}
                    question={t("assistant.askSpan", {
                      name: selected.name,
                      duration: formatDuration(selected.duration),
                    })}
                  />
                ) : detail.data ? (
                  <AskAssistant
                    kind="runtime_trace"
                    subject={activeDataset + ":" + detail.data.trace.trace_id}
                    question={t("assistant.askTrace", {
                      trace: shortId(detail.data.trace.trace_id),
                    })}
                  />
                ) : undefined
              }
              kind={selected ? selected.kind : undefined}
              classification={mapping ? mapping.confidence : undefined}
              fields={
                selected
                  ? [
                      { label: t("runtime.spanName"), value: selected.name },
                      { label: t("runtime.service"), value: selected.service ?? "–" },
                      { label: t("runtime.operation"), value: selected.operation ?? "–" },
                      { label: t("runtime.start"), value: formatTime(selected.start) },
                      { label: t("runtime.duration"), value: formatDuration(selected.duration) },
                      { label: t("runtime.status"), value: selected.status_description ?? selected.status_code },
                      {
                        label: t("runtime.source"),
                        value: mapping?.source_path ? (
                          <SourceLink path={mapping.source_path} line={mapping.source_line} />
                        ) : (
                          t("runtime.unmapped")
                        ),
                      },
                      ...attributeRows(selected.attributes_json).map(([key, value]) => ({ label: key, value })),
                    ]
                  : []
              }
              groups={
                selected
                  ? [
                      {
                        label: t("runtime.relationships"),
                        entries: [
                          ...(selected.parent_span_id ? [{ label: selected.parent_span_id, line: null, classification: "parent" }] : []),
                          ...spans
                            .filter((entry) => entry.parent_span_id === selected.span_id)
                            .map((entry) => ({ label: entry.name, classification: "child" })),
                        ],
                      },
                      ...(selected.parent_span_id
                        ? [
                            {
                              label: t("runtime.siblings"),
                              entries: spans
                                .filter(
                                  (entry) =>
                                    entry.parent_span_id === selected.parent_span_id &&
                                    entry.span_id !== selected.span_id,
                                )
                                .map((entry) => ({
                                  label: entry.name,
                                  classification: entry.status_code,
                                })),
                            },
                          ]
                        : []),
                    ]
                  : []
              }
            >
              {selected && mapping ? (
                <div className="flex flex-col gap-1 text-[10px] text-muted">
                  <p className="font-mono">
                    {mapping.method} · {mapping.target_type} {mapping.target_id}
                  </p>
                  {mapping.diagnostics ? <p className="truncate" title={mapping.diagnostics}>{mapping.diagnostics}</p> : null}
                </div>
              ) : null}
              {selected && attributeRows(selected.resource_attributes_json).length > 0 ? (
                <div>
                  <p className="overline mb-1">{t("runtime.resourceAttributes")}</p>
                  <ul className="flex flex-col gap-0.5 font-mono text-[9.5px] text-muted">
                    {attributeRows(selected.resource_attributes_json).map(([key, value]) => (
                      <li key={key} className="truncate" title={key + "=" + value}>
                        {key} = {value}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              {selected && attributeRows(selected.scope_json).length > 0 ? (
                <div>
                  <p className="overline mb-1">{t("runtime.scopeAttributes")}</p>
                  <ul className="flex flex-col gap-0.5 font-mono text-[9.5px] text-muted">
                    {attributeRows(selected.scope_json).map(([key, value]) => (
                      <li key={key} className="truncate" title={key + "=" + value}>
                        {key} = {value}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
            </Inspector>
          </div>
        </div>
      ) : null}
    </div>
  );
}
