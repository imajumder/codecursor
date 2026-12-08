import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { AlertTriangle, CheckCircle2, Search, Users } from "lucide-react";
import { api, errorMessage } from "../api";
import { Empty, ErrorBox, Meter, Metric, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { chartTheme, seriesColors } from "../theme";
import { useApp } from "../store";

type OwnerFilter = "all" | "risk" | "shared" | "single";

const FILTERS: { id: OwnerFilter; labelKey: string }[] = [
  { id: "all", labelKey: "ownership.filterAll" },
  { id: "risk", labelKey: "ownership.filterRisk" },
  { id: "shared", labelKey: "ownership.filterShared" },
  { id: "single", labelKey: "ownership.filterSingle" },
];

/**
 * Ownership and bus factor: how concentrated each file's history is in one
 * person, and which well-depended-on files would be knowledge risks.
 */
export default function Ownership({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const [filter, setFilter] = useState<OwnerFilter>("all");
  const [needle, setNeedle] = useState("");

  const query = useQuery({
    queryKey: ["ownership", repositoryId],
    queryFn: () => api.ownership(repositoryId, 500),
  });

  if (query.isLoading) return <Spinner label={t("ownership.loading")} />;
  if (query.isError) return <ErrorBox message={errorMessage(query.error)} />;
  if (!query.data) return null;

  const data = query.data;
  if (data.files.every((file) => file.commits === 0)) {
    return <Empty title={t("ownership.noHistory")} message={t("ownership.noHistoryHint")} />;
  }

  const palette = chartTheme();
  const series = seriesColors();
  const authorTotals = new Map<string, number>();
  for (const file of data.files) {
    for (const share of file.authors) {
      authorTotals.set(share.author, (authorTotals.get(share.author) ?? 0) + share.commits);
    }
  }
  const authors = [...authorTotals.entries()].sort((left, right) => right[1] - left[1]);
  const topAuthors = authors.slice(0, 8);
  const authorColor = new Map<string, string>();
  authors.forEach(([author], index) => authorColor.set(author, series[index % series.length]));

  const visibleFiles = data.files.filter((file) => {
    if (filter === "risk" && !file.risk) return false;
    if (filter === "shared" && file.authors.length < 2) return false;
    if (filter === "single" && file.authors.length !== 1) return false;
    const text = needle.trim().toLowerCase();
    return text === "" || file.path.toLowerCase().includes(text);
  });
  const sharedFiles = data.files
    .filter((file) => file.authors.length > 1)
    .sort((left, right) => left.top_share - right.top_share || right.commits - left.commits);
  const singleAuthorFiles = data.files.filter((file) => file.authors.length === 1);
  const otherSingle = singleAuthorFiles
    .filter((file) => !file.risk)
    .sort((left, right) => right.dependents - left.dependents || right.commits - left.commits);

  function open(path: string) {
    selectFile(path);
    setView("explorer");
  }

  const busTone =
    data.bus_factor <= 1 ? "text-danger" : data.bus_factor <= 2 ? "text-warning" : "text-success";

  const contributorOption = {
    grid: { left: 92, right: 14, top: 6, bottom: 6 },
    tooltip: { trigger: "axis" },
    xAxis: {
      type: "value",
      axisLabel: { color: palette.axis, fontSize: 10 },
      splitLine: { lineStyle: { color: palette.grid } },
    },
    yAxis: {
      type: "category",
      inverse: true,
      data: topAuthors.map(([author]) => author),
      axisLabel: { color: palette.axis, fontSize: 10, width: 86, overflow: "truncate" },
      axisLine: { lineStyle: { color: palette.grid } },
      axisTick: { show: false },
    },
    series: [
      {
        name: t("ownership.commits"),
        type: "bar",
        barWidth: 9,
        data: topAuthors.map(([author, commits]) => ({
          value: commits,
          itemStyle: {
            color: authorColor.get(author) ?? palette.primary,
            borderRadius: [0, 4, 4, 0],
          },
        })),
      },
    ],
  };

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center gap-x-10 gap-y-4 p-4">
          <div className="min-w-[150px] border-line md:border-r md:pr-10">
            <span className="eyebrow">{t("ownership.busFactor")}</span>
            <div className="mt-1 flex items-end gap-2">
              <span className={"font-mono text-[34px] font-semibold leading-none tabular-nums " + busTone}>
                {data.bus_factor}
              </span>
              <Users className="mb-1 h-4 w-4 text-muted" />
            </div>
            <p className="mt-1 text-[10.5px] text-muted">{t("ownership.busFactorHint")}</p>
          </div>
          <div className="flex flex-1 flex-wrap items-center gap-x-10 gap-y-3">
            <Metric
              label={t("ownership.contributors")}
              value={data.contributors}
              tone="secondary"
              hint={t("ownership.contributorsHint")}
            />
            <Metric
              label={t("ownership.risks")}
              value={data.risky_files.length}
              tone={data.risky_files.length > 0 ? "danger" : "success"}
              hint={t("ownership.risksHint")}
            />
            <Metric
              label={t("ownership.files")}
              value={data.files.length}
              tone="primary"
              hint={t("ownership.filesHint")}
            />
          </div>
        </div>
      </section>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_360px]">
        <Section
          title={t("ownership.tableTitle")}
          subtitle={t("ownership.tableCount", { shown: visibleFiles.length, total: data.files.length })}
          dense
          footer={t("ownership.tableHint")}
        >
          <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
            <div className="segmented">
              {FILTERS.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  onClick={() => setFilter(option.id)}
                  className={"segmented-item " + (filter === option.id ? "segmented-item-active" : "")}
                >
                  {t(option.labelKey)}
                </button>
              ))}
            </div>
            <label className="flex min-w-[150px] flex-1 items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
              <Search className="h-3.5 w-3.5 text-muted" />
              <input
                className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
                placeholder={t("ownership.filterPlaceholder")}
                value={needle}
                onChange={(event) => setNeedle(event.target.value)}
              />
            </label>
          </div>
          <div className="max-h-[60vh] overflow-auto">
            <table className="w-full min-w-[680px] text-left">
              <thead className="sticky top-0 z-10 bg-card">
                <tr className="text-[10.5px] uppercase tracking-[0.09em] text-muted">
                  <th className="px-4 py-2 font-medium">{t("ownership.file")}</th>
                  <th className="px-3 py-2 font-medium">{t("ownership.topOwner")}</th>
                  <th className="w-40 px-3 py-2 font-medium">{t("ownership.share")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("ownership.commits")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("ownership.authors")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("ownership.bus")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("ownership.usedBy")}</th>
                </tr>
              </thead>
              <tbody>
                {visibleFiles.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="px-4 py-6 text-[11.5px] text-muted">
                      {t("ownership.noMatch")}
                    </td>
                  </tr>
                ) : (
                  visibleFiles.map((file) => (
                    <tr
                      key={file.path}
                      tabIndex={0}
                      className="table-row cursor-pointer"
                      title={t("ownership.openInExplorer")}
                      onClick={() => open(file.path)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          open(file.path);
                        }
                      }}
                    >
                      <td className="max-w-[340px] px-4 py-1.5">
                        <span className="flex items-center gap-1.5">
                          <span className="block truncate font-mono text-[11.5px]" title={file.path}>
                            {file.path}
                          </span>
                          {file.risk ? (
                            <AlertTriangle
                              className="h-3 w-3 shrink-0 text-danger"
                              aria-label={t("ownership.risk")}
                            />
                          ) : null}
                        </span>
                      </td>
                      <td className="px-3 py-1.5 text-[11.5px] text-muted">
                        {file.top_author ? (
                          <span className="flex items-center gap-1.5">
                            <span
                              className="h-1.5 w-1.5 shrink-0 rounded-full"
                              style={{ background: authorColor.get(file.top_author) ?? palette.muted }}
                            />
                            <span className="truncate">{file.top_author}</span>
                          </span>
                        ) : (
                          "-"
                        )}
                      </td>
                      <td className="px-3 py-1.5">
                        <Meter
                          value={file.top_share}
                          tone={file.top_share >= 0.8 ? "danger" : file.top_share >= 0.5 ? "warning" : "success"}
                          label={Math.round(file.top_share * 100) + "%"}
                        />
                      </td>
                      <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.commits}</td>
                      <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.authors.length}</td>
                      <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.bus_factor}</td>
                      <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.dependents}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </Section>

        <div className="flex min-w-0 flex-col gap-4">
          <Section title={t("ownership.authors")} subtitle={t("ownership.authorsHint")}>
            <ReactECharts
              option={contributorOption}
              style={{ height: Math.max(120, topAuthors.length * 24 + 20) }}
              notMerge
            />
          </Section>

          <Section title={t("ownership.riskList")} subtitle={t("ownership.riskListHint")} dense>
            {data.risky_files.length === 0 ? (
              <p className="flex items-start gap-2 px-3 py-3 text-[11.5px] leading-snug text-muted">
                <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-success" />
                {t("ownership.riskNone")}
              </p>
            ) : (
              <ul className="flex flex-col divide-y divide-line/70">
                {data.risky_files.slice(0, 8).map((path) => {
                  const file = data.files.find((entry) => entry.path === path);
                  return (
                    <li key={path}>
                      <button
                        type="button"
                        onClick={() => open(path)}
                        className="flex w-full items-center gap-2 px-3 py-2 text-left transition-colors duration-150 hover:bg-elevated/40"
                        title={t("ownership.openInExplorer")}
                      >
                        <AlertTriangle className="h-3.5 w-3.5 shrink-0 text-danger" />
                        <span className="min-w-0 flex-1 truncate font-mono text-[11px]">{path}</span>
                        <span className="shrink-0 font-mono text-[10px] text-muted">
                          {t("ownership.usedByCount", { count: file?.dependents ?? 0 })}
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </Section>

          <Section
            title={t("ownership.coverageTitle")}
            subtitle={t("ownership.coverageHint", { count: otherSingle.length })}
            dense
          >
            {otherSingle.length === 0 ? (
              <p className="px-3 py-3 text-[11.5px] text-muted">{t("ownership.coverageNone")}</p>
            ) : (
              <ul className="flex flex-col divide-y divide-line/70">
                {otherSingle.slice(0, 8).map((file) => (
                  <li key={file.path}>
                    <button
                      type="button"
                      onClick={() => open(file.path)}
                      className="flex w-full items-center gap-2 px-3 py-1.5 text-left transition-colors duration-150 hover:bg-elevated/40"
                      title={t("ownership.openInExplorer")}
                    >
                      <span
                        className="h-1.5 w-1.5 shrink-0 rounded-full"
                        style={{ background: authorColor.get(file.authors[0]?.author ?? "") ?? palette.muted }}
                      />
                      <span className="min-w-0 flex-1 truncate font-mono text-[10.5px] text-muted">{file.path}</span>
                      <span className="shrink-0 font-mono text-[10px] text-muted">{file.dependents}</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </Section>
        </div>
      </div>

      <Section
        title={t("ownership.sharedTitle")}
        subtitle={t("ownership.sharedHint", { count: sharedFiles.length })}
        dense
      >
        {sharedFiles.length === 0 ? (
          <p className="px-4 py-4 text-[11.5px] text-muted">{t("ownership.sharedNone")}</p>
        ) : (
          <>
            <div className="flex flex-col divide-y divide-line/60">
              {sharedFiles.slice(0, 12).map((file) => (
                <div key={file.path} className="flex items-center gap-3 px-4 py-2">
                  <span className="w-[38%] min-w-0 truncate font-mono text-[11px]" title={file.path}>
                    {file.path}
                  </span>
                  <div className="flex h-2 min-w-0 flex-1 overflow-hidden rounded-full bg-line">
                    {file.authors.map((share) => (
                      <span
                        key={share.author}
                        style={{
                          width: (share.share * 100).toFixed(2) + "%",
                          background: authorColor.get(share.author) ?? palette.muted,
                        }}
                        title={share.author + " · " + Math.round(share.share * 100) + "%"}
                      />
                    ))}
                  </div>
                  <span
                    className="w-28 shrink-0 truncate text-[10.5px] text-muted"
                    title={file.authors.map((share) => share.author).join(", ")}
                  >
                    {file.authors[0]?.author ?? "-"}
                  </span>
                  <span className="w-10 shrink-0 text-right font-mono text-[10.5px] tabular-nums text-muted">
                    {Math.round(file.top_share * 100)}%
                  </span>
                </div>
              ))}
            </div>
            {sharedFiles.length > 12 ? (
              <p className="border-t border-line px-4 py-2 text-[10.5px] text-muted">
                {t("ownership.sharedShowing", { count: 12 })}
              </p>
            ) : null}
          </>
        )}
      </Section>
    </div>
  );
}
