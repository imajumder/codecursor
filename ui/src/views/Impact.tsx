import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowUpRight, GitBranch } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Metric, Section, Spinner, Tabs } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

type SimulationTab = "delete" | "bulk" | "rename";

export default function Impact({ repositoryId }: { repositoryId: number }) {
  const { selectedFile, depth, setDepth, setView } = useApp();
  const { t } = useI18n();
  const [path, setPath] = useState(selectedFile ?? "");
  const [submitted, setSubmitted] = useState(selectedFile ?? "");
  const [simulation, setSimulation] = useState<SimulationTab>("delete");
  const [bulkText, setBulkText] = useState("");
  const [bulkSubmitted, setBulkSubmitted] = useState<string[]>([]);
  const [renameTo, setRenameTo] = useState("");
  const [renameSubmitted, setRenameSubmitted] = useState("");

  // Only react when the globally selected file changes; walking the blast
  // radius inside this screen must not be pulled back to the previous root.
  useEffect(() => {
    if (selectedFile) {
      setPath(selectedFile);
      setSubmitted(selectedFile);
    }
  }, [selectedFile]);

  const report = useQuery({
    queryKey: ["impact", repositoryId, submitted, depth],
    queryFn: () => api.impact(repositoryId, submitted, depth),
    enabled: submitted.trim().length > 0,
    placeholderData: (previousData) => previousData,
  });

  const removal = useQuery({
    queryKey: ["removal", repositoryId, submitted],
    queryFn: () => api.removal(repositoryId, submitted),
    enabled: submitted.trim().length > 0,
    retry: false,
  });

  const bulk = useQuery({
    queryKey: ["removal-many", repositoryId, bulkSubmitted],
    queryFn: () => api.removalMany(repositoryId, bulkSubmitted),
    enabled: bulkSubmitted.length > 0,
    retry: false,
  });

  const rename = useQuery({
    queryKey: ["rename", repositoryId, submitted, renameSubmitted],
    queryFn: () => api.renameSimulation(repositoryId, submitted, renameSubmitted),
    enabled: submitted.trim().length > 0 && renameSubmitted.trim().length > 0,
    retry: false,
  });

  const impact = report.data;
  const depths = impact ? Object.keys(impact.by_depth).sort((a, b) => Number(a) - Number(b)) : [];
  const indirect = impact
    ? Math.max(0, impact.transitive_dependents.length - impact.direct_dependents.length)
    : 0;

  function focus(file: string) {
    setPath(file);
    setSubmitted(file);
  }

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <form
          className="flex flex-wrap items-end gap-3 p-4"
          onSubmit={(event) => {
            event.preventDefault();
            if (path.trim()) setSubmitted(path.trim());
          }}
        >
          <label className="min-w-[240px] flex-1">
            <span className="label">{t("impact.filePath")}</span>
            <input
              className="input"
              placeholder="src/core/engine.ts"
              value={path}
              onChange={(event) => setPath(event.target.value)}
            />
          </label>
          <label>
            <span className="label">{t("impact.depth")}</span>
            <input
              className="input w-20"
              type="number"
              min={1}
              max={12}
              value={depth}
              onChange={(event) =>
                setDepth(Math.min(12, Math.max(1, Number(event.target.value) || 1)))
              }
            />
          </label>
          <button type="submit" className="btn-primary" disabled={path.trim().length === 0}>
            <GitBranch className="h-3.5 w-3.5" /> {t("impact.analyse")}
          </button>
        </form>

        {impact ? (
          <div className="flex flex-wrap items-center gap-x-8 gap-y-3 border-t border-line px-4 py-3">
            <div className="min-w-0 flex-1">
              <span className="eyebrow">{t("impact.root")}</span>
              <p className="truncate font-mono text-[13px] text-ink" title={impact.root}>
                {impact.root}
              </p>
              <p className="mt-0.5 text-[10.5px] text-muted">
                {t("impact.depthHint", { depth: impact.max_depth })}
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-6">
              <Metric label={t("impact.direct")} value={impact.direct_dependents.length} tone="primary" />
              <Metric label={t("impact.indirect")} value={indirect} tone="secondary" />
              <Metric label={t("impact.total")} value={impact.total_affected} tone="warning" />
              <Metric
                label={t("impact.cyclesOnPath")}
                value={impact.cycles.length}
                tone={impact.cycles.length > 0 ? "danger" : undefined}
              />
            </div>
          </div>
        ) : null}
      </section>

      {submitted.length === 0 ? (
        <Empty
          title={t("impact.emptyTitle")}
          message={t("impact.emptyHint")}
          action={
            <button type="button" className="btn" onClick={() => setView("explorer")}>
              {t("impact.browse")}
            </button>
          }
        />
      ) : report.isLoading ? (
        <Spinner label={t("impact.loading")} />
      ) : report.isError ? (
        <ErrorBox message={errorMessage(report.error)} title={t("impact.failed")} />
      ) : impact ? (
        <>
          <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_360px]">
            <div className="flex min-w-0 flex-col gap-4">
              <Section
                title={t("impact.blastRadius")}
                subtitle={t("impact.blastRadiusHint", { root: impact.root })}
                dense
              >
                {depths.length === 0 ? (
                  <div className="flex flex-col gap-1 px-4 py-5 text-[11.5px] text-muted">
                    <p>{t("impact.nothingDepends")}</p>
                    <p className="text-muted/80">{t("impact.nothingDependsHint")}</p>
                  </div>
                ) : (
                  <div className="flex flex-col px-4 py-3">
                    {depths.map((key, index) => {
                      const files = impact.by_depth[key];
                      const isLast = index === depths.length - 1;
                      return (
                        <div key={key} className="relative flex gap-3">
                          <div className="flex flex-col items-center">
                            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-line bg-elevated font-mono text-[10px] text-ink">
                              {key}
                            </span>
                            {isLast ? null : <span className="mt-1 w-px flex-1 bg-line" />}
                          </div>
                          <div className="min-w-0 flex-1 pb-4 last:pb-0">
                            <div className="mb-1 flex items-center gap-2">
                              <span className="text-[11px] font-medium text-muted">
                                {t("impact.depthLabel", { depth: key })}
                              </span>
                              <span className="font-mono text-[10px] text-muted/70">{files.length}</span>
                              {Number(key) === 1 ? <Badge tone="info">{t("impact.directBadge")}</Badge> : null}
                            </div>
                            <ul className="flex flex-col gap-0.5">
                              {files.map((file) => (
                                <li key={file}>
                                  <button
                                    type="button"
                                    onClick={() => focus(file)}
                                    title={t("impact.walkInto", { path: file })}
                                    className="group flex w-full items-center gap-2 rounded-[6px] border border-transparent px-2 py-1 text-left font-mono text-[11.5px] text-muted transition-colors duration-150 hover:border-line hover:bg-elevated/50 hover:text-ink"
                                  >
                                    <span className="h-1 w-1 shrink-0 rounded-full bg-muted/60 group-hover:bg-primary" />
                                    <span className="truncate">{file}</span>
                                    <ArrowUpRight className="ml-auto h-3 w-3 shrink-0 opacity-0 transition-opacity duration-150 group-hover:opacity-100" />
                                  </button>
                                </li>
                              ))}
                            </ul>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </Section>

              {impact.cycles.length > 0 ? (
                <Section title={t("impact.cyclesTitle")} subtitle={t("impact.cyclesHint")} dense>
                  <ul className="flex flex-col gap-2 p-3">
                    {impact.cycles.map((cycle, index) => (
                      <li key={index} className="rounded-[7px] border border-danger/30 bg-danger/5 p-2.5">
                        <div className="flex items-center gap-2">
                          <Badge tone="error">{t("impact.cycleSize", { count: cycle.size })}</Badge>
                        </div>
                        <p className="mt-1.5 break-all font-mono text-[11px] leading-relaxed text-muted">
                          {cycle.files.join(" → ")}
                        </p>
                      </li>
                    ))}
                  </ul>
                </Section>
              ) : null}
            </div>

            <div className="flex min-w-0 flex-col gap-4">
              <Section
                title={t("impact.simulations")}
                subtitle={t("impact.simulationsHint")}
                dense
              >
                <div className="flex flex-col gap-3 p-3">
                  <Tabs
                    value={simulation}
                    onChange={setSimulation}
                    tabs={[
                      { id: "delete", label: t("impact.tabDelete") },
                      { id: "bulk", label: t("impact.tabBulk") },
                      { id: "rename", label: t("impact.tabRename") },
                    ]}
                  />

                  {simulation === "delete" ? (
                    removal.isLoading ? (
                      <Spinner label={t("impact.simulating")} />
                    ) : removal.isError ? (
                      <ErrorBox message={errorMessage(removal.error)} title={t("impact.failed")} />
                    ) : removal.data ? (
                      <div className="flex flex-col gap-3">
                        <div className="grid grid-cols-3 gap-3">
                          <Metric label={t("impact.brokenEdges")} value={removal.data.broken_edges} tone="danger" />
                          <Metric label={t("impact.orphanedFiles")} value={removal.data.orphaned.length} tone="warning" />
                          <Metric label={t("impact.cyclesAffected")} value={removal.data.cycles_affected} tone="secondary" />
                        </div>
                        <p className="text-[11px] text-muted">
                          {t("impact.remaining", {
                            files: removal.data.remaining_nodes,
                            edges: removal.data.remaining_edges,
                          })}
                        </p>
                        {removal.data.orphaned.length > 0 ? (
                          <div>
                            <p className="label">{t("impact.orphanedTitle")}</p>
                            <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto">
                              {removal.data.orphaned.map((orphan) => (
                                <li
                                  key={orphan}
                                  className="truncate rounded-[5px] border border-line bg-canvas/50 px-2 py-1 font-mono text-[10.5px] text-muted"
                                  title={orphan}
                                >
                                  {orphan}
                                </li>
                              ))}
                            </ul>
                          </div>
                        ) : (
                          <p className="text-[11px] text-muted">{t("impact.noOrphans")}</p>
                        )}
                      </div>
                    ) : null
                  ) : simulation === "bulk" ? (
                    <div className="flex flex-col gap-3">
                      <textarea
                        className="input min-h-[64px] font-mono text-[11.5px]"
                        placeholder={"src/core/engine.ts\nsrc/core/parser.ts"}
                        value={bulkText}
                        onChange={(event) => setBulkText(event.target.value)}
                      />
                      <div className="flex flex-wrap items-center gap-2">
                        <button
                          type="button"
                          className="btn"
                          onClick={() =>
                            setBulkSubmitted(
                              bulkText
                                .split(/[\r\n,]+/)
                                .map((entry) => entry.trim())
                                .filter(Boolean),
                            )
                          }
                          disabled={bulkText.trim().length === 0 || bulk.isPending}
                        >
                          {bulk.isPending ? t("impact.simulating") : t("impact.simulateDeletion")}
                        </button>
                        <span className="text-[11px] text-muted">{t("impact.onePathPerLine")}</span>
                      </div>
                      {bulk.isError ? (
                        <ErrorBox message={errorMessage(bulk.error)} title={t("impact.bulkFailed")} />
                      ) : null}
                      {bulk.data ? (
                        <div className="flex flex-col gap-3 border-t border-line pt-3">
                          <div className="grid grid-cols-3 gap-3">
                            <Metric label={t("impact.brokenEdges")} value={bulk.data.broken_edges.length} tone="danger" />
                            <Metric label={t("impact.orphanedFiles")} value={bulk.data.orphaned.length} tone="warning" />
                            <Metric
                              label={t("impact.remainingLabel")}
                              value={bulk.data.remaining_nodes}
                              hint={t("impact.filesEdges", { edges: bulk.data.remaining_edges })}
                              tone="secondary"
                            />
                          </div>
                          {bulk.data.orphaned.length > 0 ? (
                            <div>
                              <p className="label">{t("impact.orphanedTitle")}</p>
                              <ul className="flex max-h-32 flex-col gap-1 overflow-y-auto">
                                {bulk.data.orphaned.map((orphan) => (
                                  <li
                                    key={orphan}
                                    className="truncate rounded-[5px] border border-line bg-canvas/50 px-2 py-1 font-mono text-[10.5px] text-muted"
                                    title={orphan}
                                  >
                                    {orphan}
                                  </li>
                                ))}
                              </ul>
                            </div>
                          ) : null}
                          {bulk.data.broken_edges.length > 0 ? (
                            <div>
                              <p className="label">{t("impact.brokenListTitle")}</p>
                              <ul className="flex max-h-32 flex-col gap-1 overflow-y-auto font-mono text-[10.5px]">
                                {bulk.data.broken_edges.map((edge) => (
                                  <li
                                    key={edge.from + edge.to + edge.line}
                                    className="truncate rounded-[5px] border border-danger/30 bg-danger/5 px-2 py-1 text-muted"
                                    title={edge.from + " → " + edge.to}
                                  >
                                    <span className="text-ink">{edge.from}</span> → {edge.to}:{edge.line}
                                  </li>
                                ))}
                              </ul>
                            </div>
                          ) : null}
                        </div>
                      ) : null}
                    </div>
                  ) : (
                    <div className="flex flex-col gap-3">
                      <div className="flex flex-wrap items-end gap-2">
                        <label className="min-w-[200px] flex-1">
                          <span className="label">{t("impact.newPath")}</span>
                          <input
                            className="input"
                            placeholder="src/core/graph.ts"
                            value={renameTo}
                            onChange={(event) => setRenameTo(event.target.value)}
                          />
                        </label>
                        <button
                          type="button"
                          className="btn"
                          onClick={() => setRenameSubmitted(renameTo.trim())}
                          disabled={renameTo.trim().length === 0 || rename.isPending}
                        >
                          {rename.isPending ? t("impact.simulating") : t("impact.simulateRename")}
                        </button>
                      </div>
                      {rename.isError ? (
                        <ErrorBox message={errorMessage(rename.error)} title={t("impact.renameFailed")} />
                      ) : null}
                      {rename.data ? (
                        <div className="flex flex-col gap-3 border-t border-line pt-3">
                          <p className="truncate font-mono text-[11px] text-muted" title={rename.data.old_path + " → " + rename.data.new_path}>
                            <span className="text-ink">{rename.data.old_path}</span> →{" "}
                            <span className="text-primary">{rename.data.new_path}</span>
                          </p>
                          <div className="grid grid-cols-3 gap-3">
                            <Metric label={t("impact.importsToUpdate")} value={rename.data.broken_if_unchanged} tone="danger" />
                            <Metric label={t("impact.dependents")} value={rename.data.dependents.length} tone="secondary" />
                            <Metric label={t("impact.cyclesAffected")} value={rename.data.cycles_affected} tone="warning" />
                          </div>
                          {rename.data.references.length === 0 ? (
                            <p className="text-[11px] text-muted">{t("impact.noStoredImport")}</p>
                          ) : (
                            <div>
                              <p className="label">{t("impact.referencesTitle")}</p>
                              <ul className="flex max-h-48 flex-col gap-1 overflow-y-auto font-mono text-[10.5px]">
                                {rename.data.references.map((reference) => (
                                  <li
                                    key={reference.importer + reference.line + reference.specifier}
                                    className="rounded-[5px] border border-line bg-canvas/50 px-2 py-1 text-muted"
                                  >
                                    <span className="text-ink">
                                      {reference.importer}:{reference.line}
                                    </span>{" "}
                                    {reference.specifier}
                                    {reference.proposed_specifier ? (
                                      <span className="text-primary"> → {reference.proposed_specifier}</span>
                                    ) : (
                                      <span className="text-warning"> ({reference.reason ?? t("impact.manualUpdate")})</span>
                                    )}
                                  </li>
                                ))}
                              </ul>
                            </div>
                          )}
                        </div>
                      ) : null}
                    </div>
                  )}
                </div>
              </Section>
            </div>
          </div>
        </>
      ) : null}
    </div>
  );
}
