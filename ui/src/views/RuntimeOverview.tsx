import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, errorMessage } from "../api";
import { Empty, ErrorBox, Metric, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return (bytes / (1024 * 1024 * 1024)).toFixed(2) + " GiB";
  if (bytes >= 1024 * 1024) return (bytes / (1024 * 1024)).toFixed(1) + " MiB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(1) + " KiB";
  return bytes + " B";
}

/** Runtime Overview: datasets, observations, mappings and the receiver. */
export default function RuntimeOverview({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const setView = useApp((state) => state.setView);
  const queryClient = useQueryClient();
  const [importPath, setImportPath] = useState("");

  const overview = useQuery({
    queryKey: ["runtime-overview", repositoryId],
    queryFn: () => api.runtimeOverview(repositoryId),
  });
  const receiver = useQuery({
    queryKey: ["runtime-receiver"],
    queryFn: () => api.runtimeReceiverStatus(),
    refetchInterval: 2000,
  });
  const startReceiver = useMutation({
    mutationFn: () => api.startRuntimeReceiver(repositoryId, null),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ["runtime-receiver"] }),
  });
  const stopReceiver = useMutation({
    mutationFn: () => api.stopRuntimeReceiver(),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ["runtime-receiver"] }),
  });
  const importTraces = useMutation({
    mutationFn: () => api.importRuntimeTraces(repositoryId, importPath.trim(), null, null),
    onSuccess: () => {
      setImportPath("");
      void queryClient.invalidateQueries({ queryKey: ["runtime-overview", repositoryId] });
      void queryClient.invalidateQueries({ queryKey: ["runtime-datasets", repositoryId] });
    },
  });

  if (overview.isLoading) return <Spinner label={t("runtime.loading")} />;
  if (overview.isError) return <ErrorBox message={errorMessage(overview.error)} />;
  const data = overview.data;
  if (!data) return null;

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center gap-x-8 gap-y-3 p-4">
          <Metric label={t("runtimeOverview.datasets")} value={data.datasets} tone="primary" />
          <Metric label={t("runtimeOverview.traces")} value={data.traces} />
          <Metric label={t("runtimeOverview.spans")} value={data.spans} />
          <Metric label={t("runtimeOverview.services")} value={data.services.length} tone="secondary" />
          <Metric label={t("runtimeOverview.mapped")} value={data.mapped_spans} tone="success" />
          <Metric
            label={t("runtimeOverview.unmapped")}
            value={data.unmapped_spans}
            tone={data.unmapped_spans > 0 ? "warning" : "success"}
          />
          <Metric
            label={t("runtimeOverview.errorSpans")}
            value={data.error_spans}
            tone={data.error_spans > 0 ? "danger" : "success"}
          />
          <Metric label={t("runtimeOverview.storage")} value={formatBytes(data.storage_bytes)} />
        </div>
      </section>

      <Section title={t("runtimeOverview.activity")} subtitle={t("runtimeOverview.activityHint")} dense>
        {data.latest ? (
          <div className="flex flex-wrap items-center gap-x-6 gap-y-1 px-3 py-2 text-[11px] text-muted">
            <span className="text-ink">
              #{data.latest.id} {data.latest.name}
            </span>
            <span className="font-mono">{data.latest.imported_at}</span>
            <span className="font-mono">
              {data.latest.trace_count} {t("runtimeOverview.traceShort")}
            </span>
            <span className="font-mono">
              {data.latest.span_count} {t("runtimeOverview.spanShort")}
            </span>
            <span className="font-mono">
              {data.latest.source_revision?.slice(0, 7) ?? t("behaviour.unknownRevision")}
            </span>
          </div>
        ) : (
          <p className="px-3 py-2 text-[11px] text-muted">–</p>
        )}
        {data.services.length > 0 ? (
          <div className="flex flex-wrap gap-1 border-t border-line px-3 py-2">
            {data.services.slice(0, 20).map((entry) => (
              <span key={entry} className="chip">
                {entry}
              </span>
            ))}
          </div>
        ) : null}
      </Section>

      <Section title={t("runtimeOverview.receiver")} subtitle={t("runtimeOverview.receiverHint")} dense>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2 p-3">
          {receiver.data?.running ? (
            <>
              <span className="chip border-success/40 text-success">{receiver.data.address}</span>
              <span className="font-mono text-[10px] text-muted">
                {t("receiver.accepted")} {receiver.data.accepted} · {t("receiver.rejected")}{" "}
                {receiver.data.rejected} · {t("receiver.spans")} {receiver.data.spans}
              </span>
              <button
                type="button"
                className="btn h-7 px-2 text-[10.5px]"
                disabled={stopReceiver.isPending}
                onClick={() => stopReceiver.mutate()}
              >
                {t("receiver.stop")}
              </button>
            </>
          ) : (
            <>
              <span className="text-[11px] text-muted">{t("runtimeOverview.receiverOff")}</span>
              <button
                type="button"
                className="btn-primary h-7 px-2 text-[10.5px]"
                disabled={startReceiver.isPending}
                onClick={() => startReceiver.mutate()}
              >
                {startReceiver.isPending ? t("receiver.starting") : t("receiver.start")}
              </button>
            </>
          )}
          {startReceiver.isError ? <ErrorBox message={errorMessage(startReceiver.error)} /> : null}
        </div>
      </Section>

      <Section title={t("runtimeOverview.quickActions")} dense>
        <div className="flex flex-wrap items-center gap-2 p-3">
          <input
            className="input h-8 min-w-[200px] flex-1 font-mono text-[11px]"
            placeholder={t("runtime.importPath")}
            value={importPath}
            onChange={(event) => setImportPath(event.target.value)}
          />
          <button
            type="button"
            className="btn h-8"
            disabled={!importPath.trim() || importTraces.isPending}
            onClick={() => importTraces.mutate()}
          >
            {importTraces.isPending ? t("runtime.importing") : t("runtime.import")}
          </button>
          <button type="button" className="btn h-8" onClick={() => setView("runtime")}>
            {t("nav.traceExplorer")}
          </button>
          <button type="button" className="btn h-8" onClick={() => setView("execution")}>
            {t("nav.executionGraph")}
          </button>
          <button type="button" className="btn h-8" onClick={() => setView("behaviour")}>
            {t("nav.behaviour")}
          </button>
          <button type="button" className="btn h-8" onClick={() => setView("runtimeDatasets")}>
            {t("nav.runtimeDatasets")}
          </button>
        </div>
        {importTraces.isError ? (
          <div className="px-3 pb-3">
            <ErrorBox message={errorMessage(importTraces.error)} />
          </div>
        ) : null}
      </Section>

      {data.datasets === 0 ? (
        <Empty title={t("runtimeOverview.emptyTitle")} message={t("runtimeOverview.emptyHint")} />
      ) : null}
    </div>
  );
}
