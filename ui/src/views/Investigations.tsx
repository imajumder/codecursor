import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, Pencil, Search, Trash2 } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, KeyValue, Section, SourceLink, Spinner } from "../components";
import { useI18n } from "../i18n";

const KINDS = [
  "change",
  "incident",
  "data_flow",
  "architecture_drift",
  "archaeology",
  "test_analysis",
  "ai_investigation",
];

/**
 * Saved investigations: list, reopen, rename, export and delete.
 * A reopened report is a historical snapshot - it is never refreshed silently.
 */
export default function Investigations({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const [kind, setKind] = useState("all");
  const [search, setSearch] = useState("");
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);

  const list = useQuery({
    queryKey: ["investigations", repositoryId, kind],
    queryFn: () => api.investigations(repositoryId, kind === "all" ? null : kind),
  });
  const detail = useQuery({
    queryKey: ["investigation", selectedId],
    queryFn: () => api.investigation(selectedId!),
    enabled: selectedId !== null,
  });

  const rename = useMutation({
    mutationFn: () =>
      api.updateInvestigation(selectedId!, renaming?.trim() || null, null),
    onSuccess: () => {
      setRenaming(null);
      void queryClient.invalidateQueries({ queryKey: ["investigations"] });
      void queryClient.invalidateQueries({ queryKey: ["investigation", selectedId] });
    },
  });
  const remove = useMutation({
    mutationFn: () => api.deleteInvestigation(selectedId!),
    onSuccess: () => {
      setSelectedId(null);
      setConfirming(false);
      void queryClient.invalidateQueries({ queryKey: ["investigations"] });
    },
  });

  const needle = search.trim().toLowerCase();
  const rows = (list.data ?? []).filter(
    (entry) => needle === "" || entry.investigation.title.toLowerCase().includes(needle),
  );

  function choose(id: number) {
    setSelectedId(id);
    setRenaming(null);
    setConfirming(false);
    setExported(null);
    setExportError(null);
  }

  async function exportDetail() {
    if (!detail.data) return;
    setExported(null);
    setExportError(null);
    try {
      const path = await api.saveTextFile(
        "investigation-" + detail.data.investigation.id + ".json",
        JSON.stringify(detail.data, null, 2),
      );
      setExported(path);
    } catch (error) {
      setExportError(errorMessage(error));
    }
  }

  return (
    <div className="grid gap-4 xl:grid-cols-[360px_minmax(0,1fr)]">
      <Section
        title={t("investigations.list")}
        subtitle={t("investigations.listHint")}
        dense
        className="self-start xl:sticky xl:top-4"
      >
        <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
          <select
            className="input h-[30px] w-auto py-0 text-[11px]"
            value={kind}
            onChange={(event) => {
              setKind(event.target.value);
              setSelectedId(null);
            }}
            aria-label={t("investigations.kind")}
          >
            <option value="all">{t("investigations.all")}</option>
            {KINDS.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
          <label className="flex min-w-[120px] flex-1 items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
            <Search className="h-3.5 w-3.5 text-muted" />
            <input
              className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
              placeholder={t("investigations.search")}
              value={search}
              onChange={(event) => setSearch(event.target.value)}
            />
          </label>
        </div>
        {list.isLoading ? (
          <div className="p-3">
            <Spinner label={t("investigations.loading")} />
          </div>
        ) : list.isError ? (
          <div className="p-3">
            <ErrorBox message={errorMessage(list.error)} />
          </div>
        ) : rows.length === 0 ? (
          <p className="px-3 py-3 text-[11.5px] leading-snug text-muted">
            {t("investigations.emptyHint")}
          </p>
        ) : (
          <ul className="flex max-h-[560px] flex-col overflow-y-auto">
            {rows.map((entry) => {
              const active = entry.investigation.id === selectedId;
              return (
                <li key={entry.investigation.id}>
                  <button
                    type="button"
                    onClick={() => choose(entry.investigation.id)}
                    className={
                      "flex w-full flex-col gap-0.5 border-b border-line/60 px-3 py-2 text-left transition-colors " +
                      (active ? "bg-elevated" : "hover:bg-elevated/40")
                    }
                  >
                    <span className="flex min-w-0 items-center gap-1.5">
                      <span className="min-w-0 flex-1 truncate text-[11.5px] text-ink">
                        {entry.investigation.title}
                      </span>
                      {entry.stale ? (
                        <Badge tone="warning">{t("investigations.stale")}</Badge>
                      ) : (
                        <Badge tone="resolved">{t("investigations.current")}</Badge>
                      )}
                    </span>
                    <span className="flex min-w-0 items-center gap-2 text-[9.5px] text-muted">
                      <span className="shrink-0 font-mono">{entry.investigation.kind}</span>
                      <span className="shrink-0 font-mono">
                        {entry.investigation.updated_at.slice(0, 10)}
                      </span>
                      <span className="ml-auto shrink-0">
                        {t("investigations.evidenceCount", { count: entry.evidence })}
                      </span>
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </Section>

      <div className="flex min-w-0 flex-col gap-4">
        {selectedId === null ? (
          <Empty title={t("investigations.select")} message={t("investigations.emptyHint")} />
        ) : detail.isLoading ? (
          <Spinner label={t("investigations.loading")} />
        ) : detail.isError ? (
          <ErrorBox message={errorMessage(detail.error)} />
        ) : detail.data ? (
          <>
            <Section
              title={detail.data.investigation.title}
              subtitle={t("investigations.snapshotHint")}
              action={
                <div className="flex flex-wrap items-center gap-1.5">
                  {renaming === null ? (
                    <button
                      type="button"
                      className="btn h-7 px-2 text-[10.5px]"
                      onClick={() => setRenaming(detail.data!.investigation.title)}
                    >
                      <Pencil className="h-3 w-3" /> {t("investigations.rename")}
                    </button>
                  ) : null}
                  <button
                    type="button"
                    className="btn h-7 px-2 text-[10.5px]"
                    onClick={() => void exportDetail()}
                  >
                    <Download className="h-3 w-3" /> {t("investigations.export")}
                  </button>
                  {confirming ? (
                    <>
                      <span className="text-[10px] text-danger">{t("investigations.confirmDelete")}</span>
                      <button
                        type="button"
                        className="btn h-7 px-2 text-[10.5px]"
                        disabled={remove.isPending}
                        onClick={() => remove.mutate()}
                      >
                        {t("investigations.delete")}
                      </button>
                      <button
                        type="button"
                        className="btn h-7 px-2 text-[10.5px]"
                        onClick={() => setConfirming(false)}
                      >
                        {t("investigations.cancel")}
                      </button>
                    </>
                  ) : (
                    <button
                      type="button"
                      className="btn h-7 px-2 text-[10.5px]"
                      onClick={() => setConfirming(true)}
                    >
                      <Trash2 className="h-3 w-3" /> {t("investigations.delete")}
                    </button>
                  )}
                </div>
              }
            >
              <div className="flex flex-col gap-3">
                {renaming !== null ? (
                  <div className="flex items-center gap-1.5">
                    <input
                      className="input h-8 text-[11.5px]"
                      value={renaming}
                      onChange={(event) => setRenaming(event.target.value)}
                    />
                    <button
                      type="button"
                      className="btn h-8 px-2 text-[10.5px]"
                      disabled={rename.isPending}
                      onClick={() => rename.mutate()}
                    >
                      {t("investigations.save")}
                    </button>
                    <button
                      type="button"
                      className="btn h-8 px-2 text-[10.5px]"
                      onClick={() => setRenaming(null)}
                    >
                      {t("investigations.cancel")}
                    </button>
                  </div>
                ) : null}
                {rename.isError ? <ErrorBox message={errorMessage(rename.error)} /> : null}
                {remove.isError ? <ErrorBox message={errorMessage(remove.error)} /> : null}
                {exported ? (
                  <p className="truncate font-mono text-[10px] text-success" title={exported}>
                    {t("investigations.exported", { path: exported })}
                  </p>
                ) : null}
                {exportError ? <p className="text-[10px] text-danger">{exportError}</p> : null}

                <KeyValue
                  columns={2}
                  rows={[
                    { label: t("investigations.kind"), value: detail.data.investigation.kind },
                    {
                      label: t("investigations.revision"),
                      value: detail.data.investigation.revision ?? "–",
                    },
                    {
                      label: t("investigations.run"),
                      value: detail.data.investigation.run_id ?? "–",
                    },
                    {
                      label: t("investigations.version"),
                      value: detail.data.investigation.payload_version,
                    },
                    {
                      label: t("investigations.created"),
                      value: detail.data.investigation.created_at,
                    },
                    {
                      label: t("investigations.updated"),
                      value: detail.data.investigation.updated_at,
                    },
                  ]}
                />

                <div>
                  <p className="overline mb-1">{t("investigations.evidence")}</p>
                  {detail.data.evidence.length === 0 ? (
                    <p className="text-[10.5px] text-muted">{t("investigations.noEvidence")}</p>
                  ) : (
                    <div className="max-h-56 overflow-auto rounded-[7px] border border-line">
                      <table className="w-full min-w-[520px] text-left">
                        <thead className="sticky top-0 bg-card">
                          <tr className="border-b border-line text-[10px] uppercase tracking-[0.09em] text-muted">
                            <th className="px-2 py-1 font-medium">{t("investigations.type")}</th>
                            <th className="px-2 py-1 font-medium">{t("investigations.path")}</th>
                            <th className="px-2 py-1 font-medium">{t("investigations.line")}</th>
                            <th className="px-2 py-1 font-medium">{t("investigations.classification")}</th>
                            <th className="px-2 py-1 font-medium">{t("investigations.label")}</th>
                          </tr>
                        </thead>
                        <tbody>
                          {detail.data.evidence.map((evidence) => (
                            <tr key={evidence.id} className="table-row">
                              <td className="px-2 py-1 font-mono text-[10px]">{evidence.evidence_type}</td>
                              <td className="max-w-[240px] px-2 py-1">
                                {evidence.path ? (
                                  <SourceLink
                                    path={evidence.path}
                                    line={evidence.start_line}
                                    className="text-[10px]"
                                  />
                                ) : (
                                  <span className="font-mono text-[10px]">–</span>
                                )}
                              </td>
                              <td className="px-2 py-1 font-mono text-[10px]">
                                {evidence.start_line ?? "–"}
                              </td>
                              <td className="px-2 py-1">
                                <Badge tone={evidence.classification === "PARSED" ? "resolved" : "external"}>
                                  {evidence.classification}
                                </Badge>
                              </td>
                              <td className="max-w-[200px] truncate px-2 py-1 text-[10px] text-muted" title={evidence.label}>
                                {evidence.label}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </div>

                <details>
                  <summary className="cursor-pointer text-[10.5px] text-muted">
                    {t("investigations.payload")}
                  </summary>
                  <pre className="mt-1 max-h-64 overflow-auto rounded-[7px] border border-line bg-canvas p-2 font-mono text-[10px] text-muted">
                    {detail.data.investigation.payload_json.slice(0, 20_000)}
                  </pre>
                </details>
              </div>
            </Section>
          </>
        ) : null}
      </div>
    </div>
  );
}
