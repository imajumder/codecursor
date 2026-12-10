import { useEffect, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { api, errorMessage } from "../api";
import { AskAssistant, Badge, Empty, ErrorBox, Metric, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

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

const CLASSIFICATION: Record<string, string> = {
  NEWLY_OBSERVED: "behaviour.newly",
  NO_LONGER_OBSERVED: "behaviour.gone",
  LATENCY_INCREASED: "behaviour.latencyIncreased",
  LATENCY_DECREASED: "behaviour.latencyDecreased",
  ERROR_RATE_INCREASED: "behaviour.errorIncreased",
  INSUFFICIENT_EVIDENCE: "behaviour.insufficientLabel",
  UNCHANGED: "behaviour.unchanged",
};

function tone(classification: string): string {
  switch (classification) {
    case "LATENCY_INCREASED":
      return "warning";
    case "ERROR_RATE_INCREASED":
      return "error";
    case "LATENCY_DECREASED":
      return "resolved";
    case "NEWLY_OBSERVED":
      return "ambiguous";
    case "INSUFFICIENT_EVIDENCE":
      return "warning";
    default:
      return "external";
  }
}

/** Before/after runtime comparison; never causal. */
export default function BehaviourChanges({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const openRuntime = useApp((state) => state.openRuntime);
  const baselinePrefill = useApp((state) => state.behaviourBaseline);
  const clearBaselinePrefill = useApp((state) => state.setBehaviourBaseline);
  const [baselineId, setBaselineId] = useState(
    baselinePrefill === null ? "" : String(baselinePrefill),
  );

  // A dataset chosen elsewhere is used once, then the prefill is cleared.
  useEffect(() => {
    if (baselinePrefill === null) return;
    setBaselineId(String(baselinePrefill));
    clearBaselinePrefill(null);
  }, [baselinePrefill, clearBaselinePrefill]);
  const [candidateId, setCandidateId] = useState("");
  const [minSamples, setMinSamples] = useState(20);
  const [classification, setClassification] = useState("all");
  const [serviceFilter, setServiceFilter] = useState("all");
  const [search, setSearch] = useState("");

  const datasets = useQuery({
    queryKey: ["runtime-datasets", repositoryId],
    queryFn: () => api.runtimeDatasets(repositoryId),
  });
  const comparison = useMutation({
    mutationFn: () =>
      api.compareRuntimeBehaviour(
        repositoryId,
        Number(baselineId),
        Number(candidateId),
        minSamples,
      ),
  });

  const data = comparison.data;
  const needle = search.trim().toLowerCase();
  const operations = (data?.operations ?? []).filter(
    (entry) =>
      (classification === "all" || entry.classification === classification) &&
      (serviceFilter === "all" || entry.service === serviceFilter) &&
      (needle === "" ||
        entry.operation.toLowerCase().includes(needle) ||
        (entry.service ?? "").toLowerCase().includes(needle)),
  );
  const classifications = [...new Set((data?.operations ?? []).map((entry) => entry.classification))].sort();
  const services = [
    ...new Set(
      (data?.operations ?? [])
        .map((entry) => entry.service)
        .filter((value): value is string => Boolean(value)),
    ),
  ].sort();

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-end gap-2 p-4">
          <label className="min-w-[180px] flex-1">
            <span className="label">{t("behaviour.baseline")}</span>
            <select className="input" value={baselineId} onChange={(event) => setBaselineId(event.target.value)}>
              <option value="">–</option>
              {(datasets.data ?? []).map((entry) => (
                <option key={entry.id} value={entry.id}>
                  #{entry.id} {entry.name}
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-[180px] flex-1">
            <span className="label">{t("behaviour.candidate")}</span>
            <select className="input" value={candidateId} onChange={(event) => setCandidateId(event.target.value)}>
              <option value="">–</option>
              {(datasets.data ?? []).map((entry) => (
                <option key={entry.id} value={entry.id}>
                  #{entry.id} {entry.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="label">{t("behaviour.minSamples")}</span>
            <input
              className="input w-24"
              type="number"
              min={1}
              value={minSamples}
              onChange={(event) => setMinSamples(Math.max(1, Number(event.target.value) || 1))}
            />
          </label>
          <button
            type="button"
            className="btn-primary"
            disabled={!baselineId || !candidateId || baselineId === candidateId || comparison.isPending}
            onClick={() => comparison.mutate()}
          >
            {comparison.isPending ? t("behaviour.comparing") : t("behaviour.compare")}
          </button>
        </div>
      </section>

      {comparison.isPending ? <Spinner label={t("behaviour.comparing")} /> : null}
      {comparison.isError ? <ErrorBox message={errorMessage(comparison.error)} /> : null}
      {!data && !comparison.isPending && !comparison.isError ? (
        <Empty title={t("behaviour.selectTitle")} message={t("behaviour.selectHint")} />
      ) : null}

      {data ? (
        <>
          <section className="panel">
            <div className="flex flex-wrap items-center gap-3 px-4 py-2.5">
              <Badge tone={data.compatibility.comparable ? "resolved" : "error"}>
                {data.compatibility.comparable ? t("behaviour.comparable") : t("behaviour.notComparable")}
              </Badge>
              <span className="font-mono text-[10px] text-muted">
                {data.compatibility.baseline_revision ?? t("behaviour.unknownRevision")} →{" "}
                {data.compatibility.candidate_revision ?? t("behaviour.unknownRevision")}
              </span>
            </div>
            <ul className="list-disc space-y-0.5 border-t border-line px-4 py-2 pl-8 text-[10.5px] leading-snug text-muted">
              {data.compatibility.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          </section>

          <section className="panel">
            <div className="flex flex-wrap items-center gap-x-8 gap-y-2 p-4">
              <Metric label={t("behaviour.latencyUp")} value={data.summary.latency_increased} tone="warning" />
              <Metric label={t("behaviour.latencyDown")} value={data.summary.latency_decreased} tone="success" />
              <Metric
                label={t("behaviour.errorsUp")}
                value={data.summary.error_rate_increased}
                tone={data.summary.error_rate_increased > 0 ? "danger" : undefined}
              />
              <Metric label={t("behaviour.newOps")} value={data.summary.newly_observed} />
              <Metric label={t("behaviour.goneOps")} value={data.summary.no_longer_observed} />
              <Metric label={t("behaviour.insufficient")} value={data.summary.insufficient} tone="warning" />
              <span className="ml-auto">
                <AskAssistant
                  kind="runtime_behaviour"
                  subject={data.baseline_dataset_id + ":" + data.candidate_dataset_id}
                  question={t("assistant.askBehaviour", {
                    up: data.summary.latency_increased,
                    down: data.summary.latency_decreased,
                  })}
                />
              </span>
            </div>
          </section>

          <div className="grid gap-4 xl:grid-cols-2">
            {(
              [
                [t("behaviour.baseline"), data.baseline_traces, data.baseline_spans, data.baseline_median_ns, data.baseline_error_rate, data.compatibility.baseline_window],
                [t("behaviour.candidate"), data.candidate_traces, data.candidate_spans, data.candidate_median_ns, data.candidate_error_rate, data.compatibility.candidate_window],
              ] as const
            ).map(([label, traces, spans, median, errorRate, window]) => (
              <Section key={label} title={label} dense>
                <div className="grid grid-cols-2 gap-3 p-3 text-[11px]">
                  <div>
                    <p className="text-muted">{t("behaviour.traces")}</p>
                    <p className="font-mono text-ink">{traces}</p>
                  </div>
                  <div>
                    <p className="text-muted">{t("behaviour.spans")}</p>
                    <p className="font-mono text-ink">{spans}</p>
                  </div>
                  <div>
                    <p className="text-muted">{t("behaviour.median")}</p>
                    <p className="font-mono text-ink">{formatDuration(median)}</p>
                  </div>
                  <div>
                    <p className="text-muted">{t("behaviour.errorRate")}</p>
                    <p className="font-mono text-ink">{(errorRate * 100).toFixed(1)}%</p>
                  </div>
                  <div className="col-span-2">
                    <p className="text-muted">{t("behaviour.window")}</p>
                    <p className="truncate font-mono text-[10px] text-ink">
                      {window ? formatTime(window[0]) + " → " + formatTime(window[1]) : "–"}
                    </p>
                  </div>
                </div>
              </Section>
            ))}
          </div>

          <Section title={t("behaviour.operations")} subtitle={t("behaviour.operationsHint")} dense>
            <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
              <select
                className="input h-[30px] w-auto py-0 text-[11px]"
                value={classification}
                onChange={(event) => setClassification(event.target.value)}
              >
                <option value="all">{t("behaviour.all")}</option>
                {classifications.map((entry) => (
                  <option key={entry} value={entry}>
                    {t(CLASSIFICATION[entry] ?? entry)}
                  </option>
                ))}
              </select>
              <select
                className="input h-[30px] w-auto py-0 text-[11px]"
                value={serviceFilter}
                onChange={(event) => setServiceFilter(event.target.value)}
                aria-label={t("behaviour.service")}
              >
                <option value="all">{t("behaviour.allServices")}</option>
                {services.map((entry) => (
                  <option key={entry} value={entry}>
                    {entry}
                  </option>
                ))}
              </select>
              <input
                className="input h-[30px] min-w-[160px] flex-1 py-0 text-[11px]"
                placeholder={t("behaviour.search")}
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            </div>
            <div className="max-h-[440px] overflow-auto">
              <table className="w-full min-w-[820px] text-left">
                <thead className="sticky top-0 z-10 bg-card">
                  <tr className="border-b border-line text-[10px] uppercase tracking-[0.09em] text-muted">
                    <th className="px-3 py-1.5 font-medium">{t("behaviour.operation")}</th>
                    <th className="px-2 py-1.5 font-medium">{t("behaviour.service")}</th>
                    <th className="px-2 py-1.5 font-medium">{t("behaviour.classification")}</th>
                    <th className="px-2 py-1.5 text-right font-medium">{t("behaviour.samples")}</th>
                    <th className="px-2 py-1.5 text-right font-medium">{t("behaviour.median")}</th>
                    <th className="px-2 py-1.5 text-right font-medium">p95</th>
                    <th className="px-2 py-1.5 text-right font-medium">{t("behaviour.errorRate")}</th>
                  </tr>
                </thead>
                <tbody>
                  {operations.map((entry) => (
                    <tr key={(entry.service ?? "") + entry.operation} className="table-row">
                      <td className="max-w-[240px] px-3 py-1">
                        <span className="block truncate font-mono text-[11px]" title={entry.operation}>
                          {entry.operation}
                        </span>
                        <span className="mt-0.5 flex flex-wrap gap-1">
                          {entry.baseline_trace_ids.map((id) => (
                            <button
                              key={"b" + id}
                              type="button"
                              className="chip text-[8.5px] hover:border-primary hover:text-ink"
                              title={t("behaviour.openBaselineTrace")}
                              onClick={() =>
                                openRuntime({ datasetId: data.baseline_dataset_id, traceId: id })
                              }
                            >
                              B · {id.slice(0, 8)}
                            </button>
                          ))}
                          {entry.candidate_trace_ids.map((id) => (
                            <button
                              key={"c" + id}
                              type="button"
                              className="chip text-[8.5px] hover:border-primary hover:text-ink"
                              title={t("behaviour.openCandidateTrace")}
                              onClick={() =>
                                openRuntime({ datasetId: data.candidate_dataset_id, traceId: id })
                              }
                            >
                              C · {id.slice(0, 8)}
                            </button>
                          ))}
                        </span>
                      </td>
                      <td className="max-w-[130px] truncate px-2 py-1 text-[10.5px] text-muted">
                        {entry.service ?? "–"}
                      </td>
                      <td className="px-2 py-1">
                        <Badge tone={tone(entry.classification)}>
                          {t(CLASSIFICATION[entry.classification] ?? entry.classification)}
                        </Badge>
                      </td>
                      <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                        {entry.baseline_samples} → {entry.candidate_samples}
                      </td>
                      <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                        {formatDuration(entry.baseline_median_ns)} → {formatDuration(entry.candidate_median_ns)}
                      </td>
                      <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                        {entry.baseline_p95_ns === null ? "–" : formatDuration(entry.baseline_p95_ns)} →{" "}
                        {entry.candidate_p95_ns === null ? "–" : formatDuration(entry.candidate_p95_ns)}
                      </td>
                      <td className="px-2 py-1 text-right font-mono text-[10.5px]">
                        {(entry.baseline_error_rate * 100).toFixed(1)}% →{" "}
                        {(entry.candidate_error_rate * 100).toFixed(1)}%
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Section>

          <div className="grid gap-4 xl:grid-cols-2">
            <Section title={t("behaviour.newInteractions")} dense>
              {data.newly_observed.length === 0 ? (
                <p className="px-3 py-3 text-[11px] text-muted">–</p>
              ) : (
                <ul className="flex flex-col gap-0.5 p-3 font-mono text-[10px] text-muted">
                  {data.newly_observed.map((entry) => (
                    <li key={entry}>{entry}</li>
                  ))}
                </ul>
              )}
            </Section>
            <Section title={t("behaviour.goneInteractions")} dense>
              {data.no_longer_observed.length === 0 ? (
                <p className="px-3 py-3 text-[11px] text-muted">–</p>
              ) : (
                <ul className="flex flex-col gap-0.5 p-3 font-mono text-[10px] text-muted">
                  {data.no_longer_observed.map((entry) => (
                    <li key={entry}>{entry}</li>
                  ))}
                </ul>
              )}
            </Section>
          </div>

          <Section title={t("behaviour.limitations")}>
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
