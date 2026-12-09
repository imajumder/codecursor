import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { api, errorMessage, type DriftViolationSummary } from "../api";
import { AskAssistant, Badge, Empty, ErrorBox, Metric, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { chartTheme } from "../theme";

function signed(value: number): string {
  return (value > 0 ? "+" : "") + value;
}

function CycleList({ title, items, total }: { title: string; items: string[][]; total: number }) {
  return (
    <div>
      <p className="overline mb-1">
        {title} <span className="font-mono text-muted/70">{total}</span>
      </p>
      {items.length === 0 ? (
        <p className="text-[10.5px] text-muted">–</p>
      ) : (
        <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto">
          {items.map((members, index) => (
            <li
              key={index}
              className="truncate rounded-[5px] border border-line bg-canvas/40 px-2 py-1 font-mono text-[10px] text-muted"
              title={members.join(" → ")}
            >
              {members.join(" → ")}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function ViolationList({
  title,
  items,
  total,
}: {
  title: string;
  items: DriftViolationSummary[];
  total: number;
}) {
  return (
    <div>
      <p className="overline mb-1">
        {title} <span className="font-mono text-muted/70">{total}</span>
      </p>
      {items.length === 0 ? (
        <p className="text-[10.5px] text-muted">–</p>
      ) : (
        <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto">
          {items.map((entry, index) => (
            <li key={entry.rule_id + index} className="rounded-[5px] border border-line bg-canvas/40 px-2 py-1">
              <div className="flex items-center gap-1.5">
                <Badge tone={entry.severity}>{entry.severity}</Badge>
                <span className="truncate font-mono text-[10px] text-ink">{entry.rule_id}</span>
              </div>
              <p className="mt-0.5 truncate font-mono text-[9.5px] text-muted" title={entry.source + " → " + entry.target}>
                {entry.source} → {entry.target}
              </p>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** Architecture Drift: metrics over the stored time-lapse and a frame comparison. */
export default function Drift({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const palette = chartTheme();

  const query = useQuery({
    queryKey: ["drift", repositoryId, from, to],
    queryFn: () =>
      api.drift(
        repositoryId,
        from === "" ? null : Number(from),
        to === "" ? null : Number(to),
      ),
  });

  if (query.isLoading) return <Spinner label={t("drift.loading")} />;
  if (query.isError) return <ErrorBox message={errorMessage(query.error)} />;
  const data = query.data;
  if (!data) return null;
  if (data.frames.length === 0) {
    return <Empty title={t("drift.emptyTitle")} message={t("drift.emptyHint")} />;
  }

  const frames = data.frames;
  const comparison = data.comparison;
  const series: Record<string, unknown>[] = [
    {
      name: t("drift.seriesFiles"),
      type: "line",
      smooth: true,
      symbol: "none",
      lineStyle: { width: 1.5, color: palette.primary },
      data: frames.map((frame) => frame.files),
    },
    {
      name: t("drift.seriesEdges"),
      type: "line",
      smooth: true,
      symbol: "none",
      lineStyle: { width: 1.5, color: palette.accent },
      data: frames.map((frame) => frame.edges),
    },
    {
      name: t("drift.seriesHealth"),
      type: "line",
      yAxisIndex: 1,
      smooth: true,
      symbol: "none",
      lineStyle: { width: 1.5, type: "dashed", color: palette.success },
      data: frames.map((frame) => frame.health),
    },
  ];
  if (data.policy_evaluated) {
    series.push({
      name: t("drift.seriesCompliance"),
      type: "line",
      yAxisIndex: 1,
      smooth: true,
      symbol: "none",
      lineStyle: { width: 1.5, type: "dotted", color: palette.warning },
      data: frames.map((frame) => frame.compliance ?? Number.NaN),
    });
  }
  const option = {
    grid: { left: 46, right: 46, top: 28, bottom: 24 },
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
      data: frames.map((frame) => String(frame.ordinal)),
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
    series,
  };

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center gap-3 p-4">
          <label className="flex items-center gap-2 text-[11px] text-muted">
            {t("drift.from")}
            <select className="input w-36" value={from} onChange={(event) => setFrom(event.target.value)}>
              <option value="">{t("drift.oldest")}</option>
              {frames.map((frame) => (
                <option key={frame.ordinal} value={frame.ordinal}>
                  #{frame.ordinal} {frame.commit_sha.slice(0, 7)}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-2 text-[11px] text-muted">
            {t("drift.to")}
            <select className="input w-36" value={to} onChange={(event) => setTo(event.target.value)}>
              <option value="">{t("drift.newest")}</option>
              {frames.map((frame) => (
                <option key={frame.ordinal} value={frame.ordinal}>
                  #{frame.ordinal} {frame.commit_sha.slice(0, 7)}
                </option>
              ))}
            </select>
          </label>
          <Badge tone={data.policy_evaluated ? "resolved" : "external"}>
            {data.policy_evaluated ? t("drift.policyOn") : t("drift.policyOff")}
          </Badge>
          {comparison ? (
            <AskAssistant
              kind="architecture_drift"
              subject={comparison.from + ":" + comparison.to}
              question={t("assistant.askDrift", { from: comparison.from, to: comparison.to })}
            />
          ) : null}
          <span className="ml-auto font-mono text-[10px] text-muted">
            {t("drift.frameCount", { count: frames.length })}
          </span>
        </div>
      </section>

      <Section title={t("drift.trend")} subtitle={t("drift.trendHint")}>
        <ReactECharts option={option} style={{ height: 230 }} notMerge />
      </Section>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
        <Section title={t("drift.comparison")} subtitle={t("drift.comparisonHint")} dense>
          {comparison ? (
            <div className="flex flex-col gap-4 p-3">
              <div className="flex flex-wrap items-center gap-x-8 gap-y-3 border-b border-line pb-3">
                <Metric label={t("drift.files")} value={signed(comparison.files_delta)} />
                <Metric label={t("drift.edges")} value={signed(comparison.edges_delta)} />
                <Metric
                  label={t("drift.cycles")}
                  value={signed(comparison.cycles_delta)}
                  tone={
                    comparison.cycles_delta > 0
                      ? "danger"
                      : comparison.cycles_delta < 0
                        ? "success"
                        : undefined
                  }
                />
                <Metric label={t("drift.cycleMembers")} value={signed(comparison.cycle_members_delta)} />
                <Metric
                  label={t("drift.health")}
                  value={signed(comparison.health_delta)}
                  tone={comparison.health_delta < 0 ? "danger" : "success"}
                />
                <Metric
                  label={t("drift.compliance")}
                  value={
                    comparison.compliance_from === null || comparison.compliance_to === null
                      ? "–"
                      : signed(
                          Math.round((comparison.compliance_to - comparison.compliance_from) * 10) /
                            10,
                        ) + "%"
                  }
                  tone={
                    comparison.compliance_from === null || comparison.compliance_to === null
                      ? undefined
                      : comparison.compliance_to < comparison.compliance_from
                        ? "danger"
                        : "success"
                  }
                />
                <Metric
                  label={t("drift.density")}
                  value={comparison.density_from + " → " + comparison.density_to}
                />
              </div>
              <p className="text-[10.5px] text-muted">
                {t("drift.edgeDelta", {
                  added: comparison.edges_added,
                  removed: comparison.edges_removed,
                })}
              </p>
              <div className="grid gap-3 sm:grid-cols-2">
                <CycleList
                  title={t("drift.newCycles")}
                  items={comparison.new_cycles}
                  total={comparison.new_cycle_total}
                />
                <CycleList
                  title={t("drift.removedCycles")}
                  items={comparison.removed_cycles}
                  total={comparison.removed_cycle_total}
                />
              </div>
              <div className="grid gap-3 sm:grid-cols-2">
                <ViolationList
                  title={t("drift.newViolations")}
                  items={comparison.new_violations}
                  total={comparison.new_violation_total}
                />
                <ViolationList
                  title={t("drift.resolvedViolations")}
                  items={comparison.resolved_violations}
                  total={comparison.resolved_violation_total}
                />
              </div>
            </div>
          ) : (
            <p className="p-4 text-[11.5px] text-muted">{t("drift.noComparison")}</p>
          )}
        </Section>

        <Section
          title={t("drift.timeline")}
          subtitle={t("drift.timelineHint")}
          dense
          footer={t("drift.timelineFooter")}
        >
          <div className="max-h-[420px] overflow-auto">
            <table className="w-full text-left">
              <thead className="sticky top-0 z-10 bg-card">
                <tr className="border-b border-line text-[10px] uppercase tracking-[0.09em] text-muted">
                  <th className="px-3 py-1.5 font-medium">#</th>
                  <th className="px-2 py-1.5 font-medium">{t("drift.commit")}</th>
                  <th className="px-2 py-1.5 text-right font-medium">{t("drift.health")}</th>
                  <th className="px-2 py-1.5 text-right font-medium">{t("drift.compliance")}</th>
                </tr>
              </thead>
              <tbody>
                {frames.map((frame) => {
                  const active =
                    comparison &&
                    (frame.ordinal === comparison.from || frame.ordinal === comparison.to);
                  return (
                    <tr
                      key={frame.ordinal}
                      className={"table-row cursor-pointer " + (active ? "bg-elevated/60" : "")}
                      title={frame.summary}
                      onClick={() => setTo(String(frame.ordinal))}
                    >
                      <td className="px-3 py-1 font-mono text-[10px] text-muted">{frame.ordinal}</td>
                      <td className="px-2 py-1">
                        <div className="flex flex-col">
                          <span className="font-mono text-[10px] text-primary">
                            {frame.commit_sha.slice(0, 7)}
                          </span>
                          <span className="truncate text-[9.5px] text-muted">
                            {frame.committed_at.slice(0, 10)} · {frame.summary}
                          </span>
                        </div>
                      </td>
                      <td className="px-2 py-1 text-right font-mono text-[10px]">{frame.health}</td>
                      <td className="px-2 py-1 text-right font-mono text-[10px]">
                        {frame.compliance === null ? "–" : frame.compliance.toFixed(1) + "%"}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </Section>
      </div>

      <Section title={t("drift.limitations")}>
        <ul className="list-disc space-y-1 pl-4 text-[10.5px] leading-snug text-muted">
          {data.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </Section>
    </div>
  );
}
