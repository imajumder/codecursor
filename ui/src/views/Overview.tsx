import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, KeyValue, Meter, Metric, Section, Spinner, StatCard, Tabs } from "../components";
import { ExportButtons } from "../export";
import { useI18n } from "../i18n";
import { useApp, type ViewId } from "../store";
import { hslVar, seriesColors } from "../theme";

type OverviewTab = "composition" | "resolution" | "runs";

export default function Overview({ repositoryId }: { repositoryId: number }) {
  const [tab, setTab] = useState<OverviewTab>("composition");
  const overview = useQuery({
    queryKey: ["overview", repositoryId],
    queryFn: () => api.overview(repositoryId),
  });
  const intelligence = useQuery({
    queryKey: ["intelligence-overview", repositoryId],
    queryFn: () => api.intelligenceOverview(repositoryId),
  });

  const theme = useApp((state) => state.theme);
  const setView = useApp((state) => state.setView);
  const setExplorerLanguage = useApp((state) => state.setExplorerLanguage);
  const setExplorerParseStatus = useApp((state) => state.setExplorerParseStatus);
  const { t } = useI18n();
  const data = overview.data;
  const colors = useMemo(() => seriesColors(), [theme, overview.dataUpdatedAt]);

  if (overview.isLoading) return <Spinner label={t("overview.loading")} />;
  if (overview.isError) return <ErrorBox message={errorMessage(overview.error)} />;
  if (!data) return null;

  const counts = data.repository.counts;
  const languages = data.repository.languages;
  const languageTotal = languages.reduce((sum, entry) => sum + entry.lines, 0) || 1;
  const health = data.health;
  const healthTone = health.score >= 90 ? "success" : health.score >= 70 ? "primary" : health.score >= 50 ? "warning" : "danger";
  const severityTotal = Math.max(1, data.quality.total);
  const quickActions: { id: ViewId; key: string }[] = [
    { id: "change", key: "intelligence.quickChange" },
    { id: "incident", key: "intelligence.quickIncident" },
    { id: "flow", key: "intelligence.quickFlow" },
    { id: "rules", key: "intelligence.quickRules" },
    { id: "tests", key: "intelligence.quickTests" },
  ];
  const pulse = intelligence.data;

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5">
        <StatCard label={t("overview.files")} value={counts.files} hint={t("overview.linesHint", { lines: counts.total_lines.toLocaleString() })} />
        <StatCard
          label={t("overview.symbols")}
          value={counts.symbols}
          tone="secondary"
          hint={t("overview.importsHint", { imports: counts.imports.toLocaleString() })}
        />
        <StatCard
          label={t("overview.dependencies")}
          value={counts.edges}
          hint={t("overview.rootsLeaves", { roots: data.graph.roots, leaves: data.graph.leaves })}
        />
        <StatCard
          label={t("overview.health")}
          value={health.score}
          tone={healthTone}
          hint={
            (health.weighted === 0 ? t("overview.noFindings") : t("overview.perKloc", { value: health.per_kloc })) +
            " · " +
            t("overview.grade", { grade: health.grade })
          }
          footnote={<div className="mt-2"><Meter value={health.score / 100} tone={healthTone} /></div>}
        />
        <StatCard
          label={t("overview.cycles")}
          value={data.graph.cycles}
          tone={data.graph.cycles > 0 ? "danger" : "success"}
          hint={t("overview.cycleFiles", { files: counts.cycle_members })}
        />
      </div>

      <Section title={t("intelligence.title")} subtitle={t("intelligence.hint")} dense>
        {intelligence.isLoading ? (
          <div className="p-3">
            <Spinner label={t("intelligence.loading")} />
          </div>
        ) : intelligence.isError ? (
          <div className="p-3">
            <ErrorBox message={errorMessage(intelligence.error)} />
          </div>
        ) : pulse ? (
          <div className="flex flex-col gap-3 p-3">
            <div className="flex flex-wrap items-center gap-x-8 gap-y-3">
              <Metric
                label={t("intelligence.architecture")}
                value={pulse.architecture ? pulse.architecture.compliance.toFixed(1) + "%" : "–"}
                tone={
                  pulse.architecture
                    ? pulse.architecture.errors > 0
                      ? "danger"
                      : "success"
                    : undefined
                }
                hint={
                  pulse.architecture
                    ? t("intelligence.violations", { count: pulse.architecture.violations })
                    : t("intelligence.noPolicy")
                }
              />
              <Metric
                label={t("intelligence.change")}
                value={pulse.change?.classification ?? "–"}
                hint={
                  pulse.change
                    ? t("intelligence.changeHint", {
                        files: pulse.change.changed,
                        affected: pulse.change.affected,
                      })
                    : undefined
                }
              />
              <Metric
                label={t("intelligence.investigations")}
                value={pulse.investigations}
                hint={t("intelligence.staleHint", { count: pulse.stale_investigations })}
              />
              <Metric
                label={t("intelligence.history")}
                value={pulse.history_frames}
                hint={
                  pulse.latest_frame
                    ? t("intelligence.latestHint", {
                        ordinal: pulse.latest_frame.ordinal,
                        health: pulse.latest_frame.health,
                      })
                    : undefined
                }
              />
              <Metric
                label={t("intelligence.coverage")}
                value={pulse.coverage_imported ? t("intelligence.imported") : t("intelligence.notImported")}
              />
            </div>
            <div className="flex flex-wrap gap-1.5">
              {quickActions.map((action) => (
                <button
                  key={action.id}
                  type="button"
                  className="btn h-7 px-2 text-[10.5px]"
                  onClick={() => setView(action.id)}
                >
                  {t(action.key)}
                </button>
              ))}
            </div>
          </div>
        ) : null}
      </Section>

      <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1fr)_330px]">
        <div className="flex flex-col gap-4">
          <Section
            title={t("overview.composition")}
            subtitle={t("overview.compositionHint")}
          action={
            <div className="flex items-center gap-2">
              <ExportButtons repositoryId={repositoryId} what="snapshot" />
              <Tabs
                value={tab}
                onChange={setTab}
                tabs={[
                  { id: "composition", label: t("overview.tabComposition") },
                  { id: "resolution", label: t("overview.tabResolution"), hint: counts.unresolved_imports },
                  { id: "runs", label: t("overview.tabRuns"), hint: data.recent_runs.length },
                ]}
              />
            </div>
          }
        >
          {tab === "composition" ? (
            <div className="flex flex-col gap-4">
              <div>
                <div className="mb-1.5 flex items-center justify-between text-[11px] text-muted">
                  <span>{t("overview.lineShare")}</span>
                  <span className="font-mono">{t("overview.totalLines", { lines: counts.total_lines.toLocaleString() })}</span>
                </div>
                <div className="flex h-2 w-full overflow-hidden rounded-full bg-line">
                  {languages.map((entry, index) => (
                    <div
                      key={entry.language}
                      className="h-full transition-[width] duration-500 ease-smooth"
                      style={{
                        width: ((entry.lines / languageTotal) * 100).toFixed(2) + "%",
                        backgroundColor: colors[index % colors.length],
                      }}
                      title={entry.language + ": " + entry.lines + " lines"}
                    />
                  ))}
                </div>
              </div>

              {languages.length === 0 ? (
                <p className="text-[11.5px] text-muted">{t("overview.noSources")}</p>
              ) : (
                <div className="max-h-[404px] overflow-y-auto pr-1">
                <table className="w-full text-left">
                  <thead className="sticky top-0 bg-card">
                    <tr className="text-[10.5px] uppercase tracking-[0.09em] text-muted">
                      <th className="pb-2 font-medium">{t("overview.language")}</th>
                      <th className="pb-2 text-right font-medium">{t("overview.files")}</th>
                      <th className="pb-2 text-right font-medium">{t("overview.lines")}</th>
                      <th className="w-40 pb-2 pl-6 font-medium">{t("overview.share")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {languages.map((entry, index) => (
                      <tr
                        key={entry.language}
                        className="table-row cursor-pointer"
                        onClick={() => {
                          setExplorerLanguage(entry.language);
                          setExplorerParseStatus(null);
                          setView("explorer");
                        }}
                        title={t("overview.openLanguage", { language: entry.language })}
                      >
                        <td className="py-1.5">
                          <span className="flex items-center gap-2">
                            <span
                              className="h-2 w-2 rounded-sm"
                              style={{ backgroundColor: colors[index % colors.length] }}
                            />
                            {entry.language}
                          </span>
                        </td>
                        <td className="py-1.5 text-right font-mono tabular-nums">{entry.files}</td>
                        <td className="py-1.5 text-right font-mono tabular-nums">{entry.lines.toLocaleString()}</td>
                        <td className="py-1.5 pl-6">
                          <Meter
                            value={entry.lines / languageTotal}
                            label={((entry.lines / languageTotal) * 100).toFixed(1) + "%"}
                          />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                </div>
              )}
            </div>
          ) : null}

          {tab === "resolution" ? (
            <div className="flex flex-col gap-4">
              <div>
                <div className="mb-1.5 flex items-center justify-between text-[11px] text-muted">
                  <span>{t("overview.importOutcomes")}</span>
                  <span className="font-mono">{t("overview.totalImports", { imports: counts.imports.toLocaleString() })}</span>
                </div>
                <div className="flex h-2 w-full overflow-hidden rounded-full bg-line">
                  {[
                    { key: "resolved", value: Math.max(0, counts.imports - counts.unresolved_imports - counts.external_imports), color: hslVar("--success") },
                    { key: "unresolved", value: counts.unresolved_imports, color: hslVar("--danger") },
                    { key: "external", value: counts.external_imports, color: hslVar("--muted") },
                  ].map((part) => (
                    <div
                      key={part.key}
                      className="h-full transition-[width] duration-500 ease-smooth"
                      style={{
                        width: ((part.value / Math.max(1, counts.imports)) * 100).toFixed(2) + "%",
                        backgroundColor: part.color,
                      }}
                      title={part.key + ": " + part.value}
                    />
                  ))}
                </div>
              </div>
              <KeyValue
                columns={2}
                rows={[
                  { label: t("overview.resolvedEdges"), value: counts.edges.toLocaleString() },
                  { label: t("overview.unresolvedImports"), value: counts.unresolved_imports.toLocaleString() },
                  { label: t("overview.externalPackages"), value: counts.external_imports.toLocaleString() },
                  { label: t("overview.averageOutDegree"), value: data.graph.average_out_degree.toFixed(2) },
                  { label: t("overview.rootFiles"), value: data.graph.roots },
                  { label: t("overview.leafFiles"), value: data.graph.leaves },
                ]}
              />
            </div>
          ) : null}

          {tab === "runs" ? (
            <div className="flex flex-col gap-3">
              {data.recent_runs.length === 0 ? (
                <p className="text-[11.5px] text-muted">{t("overview.noRuns")}</p>
              ) : (
                <>
                  <div className="flex gap-2 overflow-x-auto pb-1 scroll-x">
                    {data.recent_runs.map((run) => (
                      <div
                        key={run.id}
                        className="min-w-[168px] shrink-0 rounded-md border border-line bg-canvas/60 p-2.5"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-mono text-[11px] text-muted">{t("overview.run", { id: run.id })}</span>
                          <Badge tone={run.status === "completed" ? "resolved" : "error"}>{run.status}</Badge>
                        </div>
                        <p className="mt-1.5 font-mono text-[15px] font-semibold tabular-nums">
                          {(run.duration_ms / 1000).toFixed(1)}s
                        </p>
                        <p className="mt-0.5 truncate text-[10.5px] text-muted">{run.started_at}</p>
                        <div className="mt-1.5 flex gap-2 font-mono text-[10.5px] text-muted">
                          <span>{run.files_indexed}f</span>
                          <span>{run.symbols_indexed}s</span>
                          <span>{run.edges_indexed}e</span>
                        </div>
                      </div>
                    ))}
                  </div>
                  <p className="text-[10.5px] text-muted">
                    {t("overview.runsNote")}
                  </p>
                </>
              )}
            </div>
          ) : null}
          </Section>

          <Section title={t("overview.findingsMix")} subtitle={t("overview.findingsMixHint", { findings: data.quality.total, rules: Object.keys(data.quality.by_rule).length })}>
            <div className="flex flex-col gap-2.5">
              {[
                { label: t("overview.errors"), value: data.quality.errors, tone: "danger" as const },
                { label: t("overview.warnings"), value: data.quality.warnings, tone: "warning" as const },
                { label: t("overview.information"), value: data.quality.infos, tone: "primary" as const },
              ].map((part) => (
                <div key={part.label}>
                  <div className="mb-1 flex items-center justify-between text-[11.5px]">
                    <span className="text-muted">{part.label}</span>
                    <span className="font-mono">{part.value}</span>
                  </div>
                  <Meter value={part.value / severityTotal} tone={part.tone} />
                </div>
              ))}
            </div>
          </Section>
        </div>

        <div className="flex flex-col gap-4">
          <Section title={t("overview.repository")} subtitle={data.repository.repository.name} dense>
            <div className="flex flex-col gap-3 px-4 py-3">
              <div>
                <p className="eyebrow">{t("overview.root")}</p>
                <p className="mt-0.5 break-all font-mono text-[11px] leading-snug text-ink">
                  {data.repository.repository.root}
                </p>
              </div>
              <KeyValue
                rows={[
                  { label: t("overview.lastIndexed"), value: (data.repository.repository.last_indexed_at ?? t("common.never")).replace("T", " ").replace("Z", "") },
                  { label: t("overview.commits"), value: data.git.commits },
                  { label: t("overview.branch"), value: data.git.branch ?? "-" },
                  { label: t("overview.head"), value: data.git.head ? data.git.head.slice(0, 8) : "-" },
                ]}
              />
            </div>
          </Section>

          <Section title={t("overview.parseStatus")} subtitle={t("overview.parseStatusHint")}>
            <div className="flex flex-col gap-2.5">
              {data.repository.parse_status.length === 0 ? (
                <p className="text-[11.5px] text-muted">{t("overview.noParsed")}</p>
              ) : (
                data.repository.parse_status.map((entry) => (
                  <button
                    key={entry.status}
                    type="button"
                    className="w-full text-left"
                    onClick={() => {
                      setExplorerLanguage(null);
                      setExplorerParseStatus(entry.status);
                      setView("explorer");
                    }}
                    title={t("overview.openParseStatus", { status: entry.status })}
                  >
                    <div className="mb-1 flex items-center justify-between text-[11.5px]">
                      <span className="text-muted first-letter:uppercase">{entry.status.replace(/_/g, " ")}</span>
                      <span className="font-mono">{entry.files}</span>
                    </div>
                    <Meter
                      value={entry.files / Math.max(1, counts.files)}
                      tone={entry.status === "ok" ? "success" : entry.status === "partial" ? "warning" : "danger"}
                    />
                  </button>
                ))
              )}
            </div>
          </Section>

        </div>
      </div>
    </div>
  );
}