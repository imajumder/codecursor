import { Fragment, useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowLeftRight, Download, FolderOpen, Pencil, Trash2 } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return (bytes / (1024 * 1024 * 1024)).toFixed(2) + " GiB";
  if (bytes >= 1024 * 1024) return (bytes / (1024 * 1024)).toFixed(1) + " MiB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(1) + " KiB";
  return bytes + " B";
}

/** Dataset library: inspect, rename, compare, delete. */
export default function RuntimeDatasets({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const setBehaviourBaseline = useApp((state) => state.setBehaviourBaseline);
  const setView = useApp((state) => state.setView);
  const [renaming, setRenaming] = useState<{ id: number; name: string } | null>(null);
  const [confirming, setConfirming] = useState<number | null>(null);
  const [maxAge, setMaxAge] = useState("");
  const [maxSpans, setMaxSpans] = useState("");
  const [maxStorage, setMaxStorage] = useState("");
  const [autoPrune, setAutoPrune] = useState(false);
  const [confirmingRetention, setConfirmingRetention] = useState(false);
  const [includeAttributes, setIncludeAttributes] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  const [configText, setConfigText] = useState<string | null>(null);
  const [reassigning, setReassigning] = useState<{ id: number; repositoryId: string } | null>(null);
  const repositories = useQuery({
    queryKey: ["repositories"],
    queryFn: api.listRepositories,
  });
  const reassign = useMutation({
    mutationFn: () =>
      api.reassignRuntimeDataset(reassigning!.id, Number(reassigning!.repositoryId)),
    onSuccess: () => {
      setReassigning(null);
      invalidate();
    },
  });

  const datasets = useQuery({
    queryKey: ["runtime-datasets", repositoryId],
    queryFn: () => api.runtimeDatasets(repositoryId),
  });
  const overview = useQuery({
    queryKey: ["runtime-overview", repositoryId],
    queryFn: () => api.runtimeOverview(repositoryId),
  });
  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: ["runtime-datasets", repositoryId] });
    void queryClient.invalidateQueries({ queryKey: ["runtime-overview", repositoryId] });
  };
  const rename = useMutation({
    mutationFn: () => api.renameRuntimeDataset(renaming!.id, renaming!.name),
    onSuccess: () => {
      setRenaming(null);
      invalidate();
    },
  });
  const remove = useMutation({
    mutationFn: (id: number) => api.deleteRuntimeDataset(id),
    onSuccess: () => {
      setConfirming(null);
      invalidate();
    },
  });

  const exportDataset = useMutation({
    mutationFn: async (id: number) => {
      const text = await api.exportRuntimeDataset(id, includeAttributes, 20);
      return api.saveTextFile("runtime-dataset-" + id + ".json", text);
    },
    onSuccess: (path) => setExported(path),
  });

  const runtimeConfig = useQuery({
    queryKey: ["runtime-config", repositoryId],
    queryFn: () => api.runtimeConfig(repositoryId),
  });
  const saveConfig = useMutation({
    mutationFn: () =>
      api.saveRuntimeConfig(repositoryId, configText ?? runtimeConfig.data?.text ?? ""),
    onSuccess: (view) => {
      setConfigText(null);
      queryClient.setQueryData(["runtime-config", repositoryId], view);
    },
  });

  const retention = useQuery({
    queryKey: ["runtime-retention", repositoryId],
    queryFn: () => api.runtimeRetention(repositoryId),
  });
  useEffect(() => {
    const policy = retention.data?.policy;
    if (!policy) return;
    setMaxAge(policy.max_age_days === null ? "" : String(policy.max_age_days));
    setMaxSpans(policy.max_spans_per_dataset === null ? "" : String(policy.max_spans_per_dataset));
    setMaxStorage(
      policy.max_storage_bytes === null
        ? ""
        : String(Math.round(policy.max_storage_bytes / (1024 * 1024))),
    );
    setAutoPrune(policy.auto_prune);
  }, [retention.data]);
  const saveRetention = useMutation({
    mutationFn: () =>
      api.saveRuntimeRetention(repositoryId, {
        max_age_days: maxAge.trim() ? Number(maxAge) : null,
        max_spans_per_dataset: maxSpans.trim() ? Number(maxSpans) : null,
        max_storage_bytes: maxStorage.trim() ? Number(maxStorage) * 1024 * 1024 : null,
        auto_prune: autoPrune,
      }),
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["runtime-retention", repositoryId] }),
  });
  const applyRetention = useMutation({
    mutationFn: () => api.applyRuntimeRetention(repositoryId),
    onSuccess: () => {
      setConfirmingRetention(false);
      void queryClient.invalidateQueries({ queryKey: ["runtime-retention", repositoryId] });
      invalidate();
    },
  });

  if (datasets.isLoading) return <Spinner label={t("runtime.loading")} />;
  if (datasets.isError) return <ErrorBox message={errorMessage(datasets.error)} />;
  const rows = datasets.data ?? [];

  return (
    <div className="flex flex-col gap-4">
      <Section
        title={t("runtimeDatasets.title")}
        subtitle={t("runtimeDatasets.hint")}
        dense
        action={
          <label className="flex items-center gap-1.5 text-[10.5px] text-muted">
            <input
              type="checkbox"
              checked={includeAttributes}
              onChange={(event) => setIncludeAttributes(event.target.checked)}
            />
            {t("runtimeDatasets.includeAttributes")}
          </label>
        }
        footer={t("runtimeDatasets.storage", {
          size: formatBytes(overview.data?.storage_bytes ?? 0),
        })}
      >
        {rows.length === 0 ? (
          <p className="px-4 py-4 text-[11.5px] text-muted">{t("runtimeDatasets.empty")}</p>
        ) : (
          <div className="overflow-auto">
            <table className="w-full min-w-[860px] text-left">
              <thead className="sticky top-0 bg-card">
                <tr className="border-b border-line text-[10px] uppercase tracking-[0.09em] text-muted">
                  <th className="px-3 py-1.5 font-medium">{t("runtimeDatasets.name")}</th>
                  <th className="px-2 py-1.5 font-medium">{t("runtimeDatasets.format")}</th>
                  <th className="px-2 py-1.5 font-medium">{t("runtimeDatasets.revision")}</th>
                  <th className="px-2 py-1.5 font-medium">{t("runtimeDatasets.status")}</th>
                  <th className="px-2 py-1.5 text-right font-medium">{t("runtimeOverview.traces")}</th>
                  <th className="px-2 py-1.5 text-right font-medium">{t("runtimeOverview.spans")}</th>
                  <th className="px-2 py-1.5 text-right font-medium">{t("runtimeOverview.services")}</th>
                  <th className="px-2 py-1.5 font-medium">{t("runtimeDatasets.imported")}</th>
                  <th className="px-2 py-1.5" />
                </tr>
              </thead>
              <tbody>
                {rows.map((entry) => (
                  <Fragment key={entry.id}>
                  <tr className="table-row">
                    <td className="max-w-[220px] px-3 py-1">
                      {renaming?.id === entry.id ? (
                        <span className="flex items-center gap-1">
                          <input
                            className="input h-6 text-[11px]"
                            value={renaming.name}
                            onChange={(event) =>
                              setRenaming({ id: entry.id, name: event.target.value })
                            }
                          />
                          <button
                            type="button"
                            className="btn h-6 px-1.5 text-[9.5px]"
                            disabled={rename.isPending}
                            onClick={() => rename.mutate()}
                          >
                            {t("investigations.save")}
                          </button>
                          <button
                            type="button"
                            className="btn h-6 px-1.5 text-[9.5px]"
                            onClick={() => setRenaming(null)}
                          >
                            {t("investigations.cancel")}
                          </button>
                        </span>
                      ) : (
                        <span className="flex items-center gap-1.5">
                          <span className="truncate text-[11px] text-ink" title={entry.name}>
                            {entry.name}
                          </span>
                          <span className="shrink-0 font-mono text-[9px] text-muted">#{entry.id}</span>
                        </span>
                      )}
                    </td>
                    <td className="px-2 py-1 font-mono text-[10px] text-muted">{entry.format}</td>
                    <td
                      className="max-w-[110px] truncate px-2 py-1 font-mono text-[10px] text-muted"
                      title={entry.source_revision ?? ""}
                    >
                      {entry.source_revision?.slice(0, 7) ?? "–"}
                    </td>
                    <td className="px-2 py-1">
                      <Badge
                        tone={
                          entry.status === "complete"
                            ? "resolved"
                            : entry.status === "partial"
                              ? "warning"
                              : "error"
                        }
                      >
                        {entry.status}
                      </Badge>
                    </td>
                    <td className="px-2 py-1 text-right font-mono text-[10px]">{entry.trace_count}</td>
                    <td className="px-2 py-1 text-right font-mono text-[10px]">{entry.span_count}</td>
                    <td className="px-2 py-1 text-right font-mono text-[10px]">{entry.service_count}</td>
                    <td className="px-2 py-1 font-mono text-[10px] text-muted">
                      {entry.imported_at.slice(0, 19).replace("T", " ")}
                    </td>
                    <td className="px-2 py-1">
                      <span className="flex items-center justify-end gap-0.5">
                        <button
                          type="button"
                          className="btn-ghost h-6 w-6"
                          title={t("runtimeDatasets.rename")}
                          aria-label={t("runtimeDatasets.rename")}
                          onClick={() => setRenaming({ id: entry.id, name: entry.name })}
                        >
                          <Pencil className="h-3 w-3" />
                        </button>
                        <button
                          type="button"
                          className="btn-ghost h-6 w-6"
                          title={t("runtimeDatasets.export")}
                          aria-label={t("runtimeDatasets.export")}
                          disabled={exportDataset.isPending}
                          onClick={() => exportDataset.mutate(entry.id)}
                        >
                          <Download className="h-3 w-3" />
                        </button>
                        <button
                          type="button"
                          className="btn-ghost h-6 w-6"
                          title={t("runtimeDatasets.reassign")}
                          aria-label={t("runtimeDatasets.reassign")}
                          onClick={() =>
                            setReassigning({
                              id: entry.id,
                              repositoryId: String(entry.repository_id),
                            })
                          }
                        >
                          <FolderOpen className="h-3 w-3" />
                        </button>
                        <button
                          type="button"
                          className="btn-ghost h-6 w-6"
                          title={t("runtimeDatasets.compare")}
                          aria-label={t("runtimeDatasets.compare")}
                          onClick={() => {
                            setBehaviourBaseline(entry.id);
                            setView("behaviour");
                          }}
                        >
                          <ArrowLeftRight className="h-3 w-3" />
                        </button>
                        {confirming === entry.id ? (
                          <>
                            <button
                              type="button"
                              className="btn h-6 px-1.5 text-[9.5px]"
                              disabled={remove.isPending}
                              onClick={() => remove.mutate(entry.id)}
                            >
                              {t("investigations.delete")}
                            </button>
                            <button
                              type="button"
                              className="btn h-6 px-1.5 text-[9.5px]"
                              onClick={() => setConfirming(null)}
                            >
                              {t("investigations.cancel")}
                            </button>
                          </>
                        ) : (
                          <button
                            type="button"
                            className="btn-ghost h-6 w-6"
                            title={t("runtimeDatasets.delete")}
                            aria-label={t("runtimeDatasets.delete")}
                            onClick={() => setConfirming(entry.id)}
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        )}
                      </span>
                    </td>
                  </tr>
                  {reassigning?.id === entry.id ? (
                    <tr className="border-b border-line/60 bg-elevated/30">
                      <td colSpan={9} className="px-3 py-1.5">
                        <span className="flex flex-wrap items-center gap-2 text-[10.5px] text-muted">
                          {t("runtimeDatasets.reassignConfirm")}
                          <select
                            className="input h-6 w-48 text-[10.5px]"
                            value={reassigning.repositoryId}
                            onChange={(event) =>
                              setReassigning({ id: entry.id, repositoryId: event.target.value })
                            }
                          >
                            {(repositories.data ?? []).map((repository) => (
                              <option
                                key={repository.repository.id}
                                value={repository.repository.id}
                              >
                                {repository.repository.name}
                              </option>
                            ))}
                          </select>
                          <button
                            type="button"
                            className="btn h-6 px-1.5 text-[9.5px]"
                            disabled={
                              reassign.isPending ||
                              Number(reassigning.repositoryId) === entry.repository_id
                            }
                            onClick={() => reassign.mutate()}
                          >
                            {t("runtimeDatasets.move")}
                          </button>
                          <button
                            type="button"
                            className="btn h-6 px-1.5 text-[9.5px]"
                            onClick={() => setReassigning(null)}
                          >
                            {t("investigations.cancel")}
                          </button>
                        </span>
                      </td>
                    </tr>
                  ) : null}
                  </Fragment>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {remove.isError ? (
          <div className="p-3">
            <ErrorBox message={errorMessage(remove.error)} />
          </div>
        ) : null}
        {exportDataset.isError ? (
          <div className="p-3">
            <ErrorBox message={errorMessage(exportDataset.error)} />
          </div>
        ) : null}
        {exported ? (
          <p className="truncate px-3 pb-3 font-mono text-[10px] text-success" title={exported}>
            {t("investigations.exported", { path: exported })}
          </p>
        ) : null}
      </Section>

      <Section title={t("retention.title")} subtitle={t("retention.hint")} dense>
        <div className="flex flex-col gap-3 p-3">
          <div className="flex flex-wrap items-end gap-2">
            <label>
              <span className="label">{t("retention.maxAge")}</span>
              <input className="input w-24" type="number" min={0} value={maxAge} onChange={(event) => setMaxAge(event.target.value)} />
            </label>
            <label>
              <span className="label">{t("retention.maxSpans")}</span>
              <input className="input w-28" type="number" min={0} value={maxSpans} onChange={(event) => setMaxSpans(event.target.value)} />
            </label>
            <label>
              <span className="label">{t("retention.maxStorage")}</span>
              <input className="input w-24" type="number" min={0} value={maxStorage} onChange={(event) => setMaxStorage(event.target.value)} />
            </label>
            <label className="flex items-center gap-1.5 pb-2 text-[11px] text-muted">
              <input type="checkbox" checked={autoPrune} onChange={(event) => setAutoPrune(event.target.checked)} />
              {t("retention.auto")}
            </label>
            <button type="button" className="btn" disabled={saveRetention.isPending} onClick={() => saveRetention.mutate()}>
              {t("retention.save")}
            </button>
          </div>
          <p className="text-[10px] text-muted">{t("retention.autoHint")}</p>

          {retention.data ? (
            <>
              <div className="flex flex-wrap items-center gap-x-6 gap-y-1 text-[10.5px] text-muted">
                <span>{t("retention.storage", { size: formatBytes(retention.data.storage_bytes) })}</span>
                <span>{t("retention.datasets", { count: retention.data.datasets })}</span>
                <span>{t("retention.reclaim", { size: formatBytes(retention.data.estimated_reclaim_bytes) })}</span>
              </div>
              {retention.data.remove.length === 0 ? (
                <p className="text-[11px] text-muted">{t("retention.none")}</p>
              ) : (
                <>
                  <ul className="flex max-h-40 flex-col overflow-y-auto rounded-[7px] border border-line">
                    {retention.data.remove.map((entry) => (
                      <li key={entry.id} className="flex items-center gap-2 border-b border-line/60 px-2 py-1 text-[10.5px] text-muted last:border-b-0">
                        <span className="shrink-0 font-mono text-ink">#{entry.id}</span>
                        <span className="min-w-0 flex-1 truncate">{entry.name}</span>
                        <span className="shrink-0 font-mono">{entry.spans}</span>
                        <span className="shrink-0 font-mono">{entry.age_days}d</span>
                        <Badge tone="warning">{entry.reason}</Badge>
                      </li>
                    ))}
                  </ul>
                  {confirmingRetention ? (
                    <div className="flex items-center gap-2">
                      <span className="text-[10.5px] text-danger">{t("retention.confirm")}</span>
                      <button type="button" className="btn h-7 px-2 text-[10.5px]" disabled={applyRetention.isPending} onClick={() => applyRetention.mutate()}>
                        {t("retention.apply")}
                      </button>
                      <button type="button" className="btn h-7 px-2 text-[10.5px]" onClick={() => setConfirmingRetention(false)}>
                        {t("investigations.cancel")}
                      </button>
                    </div>
                  ) : (
                    <button type="button" className="btn h-7 self-start px-2 text-[10.5px]" onClick={() => setConfirmingRetention(true)}>
                      {t("retention.previewApply")}
                    </button>
                  )}
                </>
              )}
              {applyRetention.data ? (
                <p className="text-[10.5px] text-muted">
                  {t("retention.applied", {
                    count: applyRetention.data.removed.length,
                    spans: applyRetention.data.spans,
                  })}
                </p>
              ) : null}
            </>
          ) : null}
          {saveRetention.isError ? <ErrorBox message={errorMessage(saveRetention.error)} /> : null}
          {applyRetention.isError ? <ErrorBox message={errorMessage(applyRetention.error)} /> : null}
        </div>
      </Section>

      <Section title={t("runtimeConfig.title")} subtitle={t("runtimeConfig.hint")} dense>
        <div className="flex flex-col gap-2 p-3">
          <div className="flex flex-wrap items-center gap-x-6 gap-y-1 text-[10.5px] text-muted">
            <span className="truncate font-mono">{runtimeConfig.data?.path ?? ""}</span>
            <span>{t("runtimeConfig.mappings", { count: runtimeConfig.data?.mappings ?? 0 })}</span>
            <span>{t("runtimeConfig.services", { count: runtimeConfig.data?.services ?? 0 })}</span>
            {runtimeConfig.data && !runtimeConfig.data.valid ? (
              <span className="text-danger">{t("runtimeConfig.invalid")}</span>
            ) : null}
          </div>
          <textarea
            className="input min-h-[140px] font-mono text-[11px]"
            spellCheck={false}
            value={configText ?? runtimeConfig.data?.text ?? ""}
            onChange={(event) => setConfigText(event.target.value)}
          />
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              className="btn h-7 px-2 text-[10.5px]"
              disabled={
                saveConfig.isPending ||
                (configText ?? runtimeConfig.data?.text ?? "") ===
                  (runtimeConfig.data?.text ?? "")
              }
              onClick={() => saveConfig.mutate()}
            >
              {t("runtimeConfig.save")}
            </button>
            {runtimeConfig.data?.error ? (
              <span className="max-w-[420px] truncate text-[10px] text-danger" title={runtimeConfig.data.error}>
                {runtimeConfig.data.error}
              </span>
            ) : null}
          </div>
          {saveConfig.isError ? <ErrorBox message={errorMessage(saveConfig.error)} /> : null}
        </div>
      </Section>
    </div>
  );
}
