import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { Search, X } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, KeyValue, Meter, Section, Spinner } from "../components";
import { ExportButtons } from "../export";
import { useI18n } from "../i18n";
import { chartTheme } from "../theme";

const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

function when(iso: string): string {
  const parsed = new Date(iso);
  return Number.isNaN(parsed.getTime()) ? iso : dateFormat.format(parsed);
}

/** Local midnight for a yyyy-mm-dd input value. */
function dayStart(value: string): number | null {
  if (!value) return null;
  const parsed = new Date(value + "T00:00:00");
  return Number.isNaN(parsed.getTime()) ? null : parsed.getTime();
}

/** Sampled dependency history: one frame per real commit, never invented. */
export default function History({ repositoryId }: { repositoryId: number }) {
  const queryClient = useQueryClient();
  const { t } = useI18n();
  const [selected, setSelected] = useState<number | null>(null);
  const [branch, setBranch] = useState("");
  const [fromDate, setFromDate] = useState("");
  const [toDate, setToDate] = useState("");
  const [fileNeedle, setFileNeedle] = useState("");
  const palette = chartTheme();

  const history = useQuery({
    queryKey: ["history", repositoryId],
    queryFn: () => api.history(repositoryId),
  });

  const build = useMutation({
    mutationFn: () => api.buildHistory(repositoryId, branch.trim() || null),
    onSuccess: (view) => {
      queryClient.setQueryData(["history", repositoryId], view);
      setSelected(null);
      void queryClient.invalidateQueries({ queryKey: ["history", repositoryId] });
    },
  });

  if (history.isLoading) return <Spinner label={t("history.loading")} />;
  if (history.isError)
    return <ErrorBox message={errorMessage(history.error)} title={t("history.unavailable")} />;
  const data = history.data;
  if (!data) return null;

  const frames = data.frames;
  const availability = data.availability;

  const fromTime = dayStart(fromDate);
  const toTime = dayStart(toDate);
  const visibleFrames = frames.filter((entry) => {
    const stamp = new Date(entry.committed_at).getTime();
    if (Number.isNaN(stamp)) return true;
    if (fromTime !== null && stamp < fromTime) return false;
    if (toTime !== null && stamp > toTime + 86_399_999) return false;
    return true;
  });

  // Null means "the newest visible commit", so a date filter always lands on
  // something that is actually in the list.
  const frame = visibleFrames.find((entry) => entry.ordinal === selected) ?? visibleFrames[visibleFrames.length - 1];
  const datesActive = fromDate !== "" || toDate !== "";
  const files = frame ? frame.nodes.filter((path) => path.toLowerCase().includes(fileNeedle.trim().toLowerCase())) : [];

  const activityOption = {
    grid: { left: 46, right: 46, top: 30, bottom: 24 },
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
      data: visibleFrames.map((entry) => String(entry.ordinal)),
      axisLabel: { color: palette.axis, fontSize: 10 },
      axisLine: { lineStyle: { color: palette.grid } },
      axisTick: { show: false },
    },
    yAxis: [
      {
        type: "value",
        axisLabel: { color: palette.axis, fontSize: 10 },
        splitLine: { lineStyle: { color: palette.grid } },
        axisLine: { show: false },
      },
      {
        type: "value",
        min: 0,
        max: 100,
        axisLabel: { color: palette.axis, fontSize: 10 },
        splitLine: { show: false },
        axisLine: { show: false },
      },
    ],
    series: [
      {
        name: t("history.files"),
        type: "line",
        smooth: true,
        symbol: "none",
        lineStyle: { width: 1.5, color: palette.primary },
        areaStyle: { color: palette.primary, opacity: 0.1 },
        data: visibleFrames.map((entry) => entry.node_count),
        markLine: frame
          ? {
              silent: true,
              symbol: "none",
              label: { show: false },
              lineStyle: { color: palette.muted, type: "dashed", width: 1 },
              data: [{ xAxis: String(frame.ordinal) }],
            }
          : undefined,
      },
      {
        name: t("history.edges"),
        type: "line",
        smooth: true,
        symbol: "none",
        lineStyle: { width: 1.5, color: palette.accent },
        data: visibleFrames.map((entry) => entry.edge_count),
      },
      {
        name: t("history.health"),
        type: "line",
        yAxisIndex: 1,
        smooth: true,
        symbol: "none",
        lineStyle: { width: 1.5, type: "dashed", color: palette.success },
        data: visibleFrames.map((entry) => entry.health),
      },
    ],
  };

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center justify-between gap-3 p-4">
          <div className="min-w-0">
            <p className="text-[13px] font-semibold">
              {availability.available ? t("history.title") : t("history.noTitle")}
            </p>
            <p className="text-[11.5px] text-muted">
              {availability.reason ??
                t("history.sampled", {
                  sampled: availability.sampled,
                  commits: availability.commits,
                })}
            </p>
            <p className="mt-0.5 truncate font-mono text-[10.5px] text-muted/80">
              {availability.oldest && availability.newest
                ? t("history.range", { oldest: when(availability.oldest), newest: when(availability.newest) })
                : null}
              {availability.built_at
                ? (availability.oldest ? " · " : "") + t("history.built", { when: when(availability.built_at) })
                : null}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              className="input h-8 w-36 py-1 text-[11.5px]"
              placeholder={t("history.branchPlaceholder")}
              value={branch}
              onChange={(event) => setBranch(event.target.value)}
              title={t("history.branchHint")}
            />
            <button
              type="button"
              className="btn-primary"
              onClick={() => build.mutate()}
              disabled={build.isPending}
            >
              {build.isPending
                ? t("history.rebuilding")
                : availability.built_at
                  ? t("history.rebuild")
                  : t("history.build")}
            </button>
          </div>
        </div>
      </section>

      {build.isError ? (
        <ErrorBox message={errorMessage(build.error)} title={t("history.buildFailed")} />
      ) : null}

      {frames.length === 0 ? (
        <Empty title={t("history.noFrames")} message={t("history.noFramesHint")} />
      ) : (
        <>
          <Section
            title={t("history.activity")}
            subtitle={t("history.activityHint")}
            action={<ExportButtons repositoryId={repositoryId} what="time-lapse" />}
          >
            {visibleFrames.length === 0 ? (
              <p className="py-10 text-center text-[11.5px] text-muted">{t("history.noDateMatch")}</p>
            ) : (
              <ReactECharts option={activityOption} style={{ height: 190 }} notMerge />
            )}
          </Section>

          <div className="grid gap-4 xl:grid-cols-[390px_minmax(0,1fr)]">
            <Section
              title={t("history.timeline")}
              subtitle={t("history.timelineHint")}
              dense
              footer={t("history.framesCount", { count: visibleFrames.length, total: frames.length })}
            >
              <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
                <label className="flex items-center gap-1.5">
                  <span className="text-[10.5px] text-muted">{t("history.from")}</span>
                  <input
                    type="date"
                    className="input h-7 w-[128px] px-1.5 py-0 text-[11px]"
                    value={fromDate}
                    onChange={(event) => setFromDate(event.target.value)}
                  />
                </label>
                <label className="flex items-center gap-1.5">
                  <span className="text-[10.5px] text-muted">{t("history.to")}</span>
                  <input
                    type="date"
                    className="input h-7 w-[128px] px-1.5 py-0 text-[11px]"
                    value={toDate}
                    onChange={(event) => setToDate(event.target.value)}
                  />
                </label>
                {datesActive ? (
                  <button
                    type="button"
                    className="btn-ghost h-6 px-1.5 text-[10.5px]"
                    onClick={() => {
                      setFromDate("");
                      setToDate("");
                    }}
                  >
                    <X className="h-3 w-3" /> {t("history.clearDates")}
                  </button>
                ) : null}
              </div>

              {visibleFrames.length === 0 ? (
                <p className="px-4 py-6 text-[11.5px] text-muted">{t("history.noDateMatch")}</p>
              ) : (
                <ul className="max-h-[430px] overflow-y-auto px-3 py-2">
                  {visibleFrames.map((entry, index) => {
                    const active = entry.ordinal === frame?.ordinal;
                    const last = index === visibleFrames.length - 1;
                    return (
                      <li key={entry.ordinal} className="relative py-0.5 pl-6">
                        {last ? null : (
                          <span className="absolute bottom-0 left-[7px] top-4 w-px bg-line" />
                        )}
                        <span
                          className={
                            "absolute left-[3px] top-[15px] h-2.5 w-2.5 rounded-full border " +
                            (active ? "border-primary bg-primary" : "border-muted/60 bg-card")
                          }
                        />
                        <button
                          type="button"
                          onClick={() => setSelected(entry.ordinal)}
                          className={
                            "flex w-full flex-col gap-1 rounded-[6px] px-2 py-1.5 text-left transition-colors duration-150 " +
                            (active ? "bg-elevated/70" : "hover:bg-elevated/40")
                          }
                        >
                          <span className="flex min-w-0 items-center gap-2">
                            <span className="shrink-0 font-mono text-[11px] text-primary">
                              {entry.commit_sha.slice(0, 7)}
                            </span>
                            <span className="min-w-0 flex-1 truncate text-[12px] text-ink">{entry.summary}</span>
                            {entry.truncated ? <Badge tone="warning">{t("history.truncated")}</Badge> : null}
                            {last ? (
                              <span className="shrink-0 rounded border border-success/40 px-1 font-mono text-[9.5px] text-success">
                                {t("history.latest")}
                              </span>
                            ) : null}
                          </span>
                          <span className="flex min-w-0 items-center gap-2.5 text-[10.5px] text-muted">
                            <span className="truncate font-mono">{when(entry.committed_at)}</span>
                            <span className="ml-auto shrink-0 font-mono">{t("history.filesShort", { count: entry.node_count })}</span>
                            <span className="shrink-0 font-mono">{t("history.edgesShort", { count: entry.edge_count })}</span>
                            <span
                              className={
                                "shrink-0 font-mono " +
                                (entry.health >= 80 ? "text-success" : entry.health >= 50 ? "text-warning" : "text-danger")
                              }
                              title={t("history.health")}
                            >
                              {entry.health}
                            </span>
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )}
            </Section>

            {frame ? (
              <div className="flex min-w-0 flex-col gap-4">
                <Section
                  title={frame.commit_sha.slice(0, 7)}
                  subtitle={frame.summary}
                  action={<span className="chip">{t("history.frameOrdinal", { ordinal: frame.ordinal })}</span>}
                >
                  <div className="grid gap-4 sm:grid-cols-2">
                    <KeyValue
                      rows={[
                        { label: t("history.committed"), value: when(frame.committed_at) },
                        { label: t("history.files"), value: frame.node_count },
                        { label: t("history.edges"), value: frame.edge_count },
                        { label: t("history.cycles"), value: frame.cycle_count },
                        { label: t("history.cycleFiles"), value: frame.cycle_members },
                        { label: t("history.health"), value: frame.health + " / 100" },
                      ]}
                    />
                    <div className="flex flex-col justify-center gap-3">
                      <div>
                        <p className="label">{t("history.health")}</p>
                        <Meter
                          value={frame.health / 100}
                          tone={frame.health >= 80 ? "success" : frame.health >= 50 ? "warning" : "danger"}
                          label={String(frame.health)}
                        />
                      </div>
                      <div>
                        <p className="label">{t("history.edges")}</p>
                        <Meter
                          value={frames.length === 0 ? 0 : frame.edge_count / Math.max(1, ...frames.map((entry) => entry.edge_count))}
                          tone="primary"
                          label={String(frame.edge_count)}
                        />
                      </div>
                      {frame.truncated ? (
                        <p className="text-[10.5px] leading-snug text-warning">{t("history.truncatedHint")}</p>
                      ) : null}
                      <p className="text-[10.5px] leading-snug text-muted">{t("history.frameHint")}</p>
                    </div>
                  </div>
                </Section>

                <Section
                  title={t("history.filesInFrame")}
                  subtitle={t("history.pathsRecorded", { count: frame.nodes.length })}
                  dense
                  action={
                    <label className="flex items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
                      <Search className="h-3 w-3 text-muted" />
                      <input
                        className="w-32 bg-transparent text-[11px] text-ink outline-none placeholder:text-muted"
                        placeholder={t("history.filterFiles")}
                        value={fileNeedle}
                        onChange={(event) => setFileNeedle(event.target.value)}
                      />
                    </label>
                  }
                >
                  {files.length === 0 ? (
                    <p className="px-4 py-4 text-[11.5px] text-muted">{t("history.noFileMatch")}</p>
                  ) : (
                    <ul className="max-h-72 overflow-y-auto px-4 py-2 font-mono text-[11px]">
                      {files.map((path) => (
                        <li key={path} className="truncate py-0.5 text-muted" title={path}>
                          {path}
                        </li>
                      ))}
                    </ul>
                  )}
                </Section>
              </div>
            ) : null}
          </div>

          {data.skipped.length > 0 ? (
            <Section title={t("history.skippedTitle")} subtitle={t("history.skippedHint")}>
              <ul className="flex flex-col gap-1.5 text-[11.5px]">
                {data.skipped.map((entry) => (
                  <li key={entry.commit_sha} className="rounded-[7px] border border-danger/30 bg-danger/5 p-2">
                    <span className="font-mono text-[11px] text-primary">
                      {entry.commit_sha.slice(0, 7)}
                    </span>
                    <span className="ml-2 text-muted">{entry.reason}</span>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
        </>
      )}
    </div>
  );
}
