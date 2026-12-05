import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";
import { useApp } from "../store";

const SEVERITIES = ["all", "error", "warning", "info"];

export default function Quality({ repositoryId }: { repositoryId: number }) {
  const [severity, setSeverity] = useState("all");
  const { selectFile, setView } = useApp();
  const quality = useQuery({
    queryKey: ["quality", repositoryId],
    queryFn: () => api.quality(repositoryId),
  });

  const findings = useMemo(() => {
    if (!quality.data) return [];
    if (severity === "all") return quality.data.findings;
    return quality.data.findings.filter((finding) => finding.severity === severity);
  }, [quality.data, severity]);

  if (quality.isLoading) return <Spinner label="Evaluating rules" />;
  if (quality.isError) return <ErrorBox message={errorMessage(quality.error)} />;
  const data = quality.data!;

  const gauge = {
    series: [
      {
        type: "gauge",
        startAngle: 210,
        endAngle: -30,
        min: 0,
        max: 100,
        progress: { show: true, width: 14, itemStyle: { color: "#3B82F6" } },
        axisLine: { lineStyle: { width: 14, color: [[1, "#22303F"]] } },
        axisTick: { show: false },
        splitLine: { show: false },
        axisLabel: { show: false },
        pointer: { show: false },
        detail: {
          valueAnimation: true,
          formatter: "{value}",
          color: "#E5E7EB",
          fontSize: 34,
          offsetCenter: [0, "0%"],
        },
        data: [{ value: data.score }],
      },
    ],
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="grid gap-4 lg:grid-cols-[280px_minmax(0,1fr)]">
        <div className="panel-pad">
          <p className="text-xs uppercase tracking-wide text-muted">Health score</p>
          <ReactECharts option={gauge} style={{ height: 200 }} notMerge />
          <p className="text-center text-xs text-muted">
            100 - (errors x4 + warnings x2 + infos x1), clamped to 0-100
          </p>
        </div>
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <div className="panel-pad">
            <p className="text-xs uppercase tracking-wide text-muted">Findings</p>
            <p className="text-2xl font-semibold">{data.summary.total}</p>
          </div>
          <div className="panel-pad">
            <p className="text-xs uppercase tracking-wide text-muted">Errors</p>
            <p className="text-2xl font-semibold text-danger">{data.summary.errors}</p>
          </div>
          <div className="panel-pad">
            <p className="text-xs uppercase tracking-wide text-muted">Warnings</p>
            <p className="text-2xl font-semibold text-warning">{data.summary.warnings}</p>
          </div>
          <div className="panel-pad">
            <p className="text-xs uppercase tracking-wide text-muted">Infos</p>
            <p className="text-2xl font-semibold text-primary">{data.summary.infos}</p>
          </div>
        </div>
      </div>

      <Section
        title="Findings"
        subtitle="Every finding points at an indexed file"
        action={
          <select className="input w-32" value={severity} onChange={(event) => setSeverity(event.target.value)}>
            {SEVERITIES.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
        }
      >
        {findings.length === 0 ? (
          <p className="text-xs text-muted">No findings at this severity.</p>
        ) : (
          <table className="w-full text-left">
            <thead>
              <tr className="text-xs uppercase tracking-wide text-muted">
                <th className="pb-2">Severity</th>
                <th className="pb-2">Rule</th>
                <th className="pb-2">Location</th>
                <th className="pb-2">Message</th>
              </tr>
            </thead>
            <tbody>
              {findings.slice(0, 200).map((finding, index) => (
                <tr key={finding.rule_id + finding.path + index} className="table-row">
                  <td className="py-2">
                    <Badge tone={finding.severity}>{finding.severity}</Badge>
                  </td>
                  <td className="py-2 font-mono text-[11px]">{finding.rule_id}</td>
                  <td className="py-2 font-mono text-[11px]">
                    <button
                      type="button"
                      className="hover:text-primary"
                      onClick={() => {
                        selectFile(finding.path);
                        setView("explorer");
                      }}
                    >
                      {finding.path}:{finding.line}
                    </button>
                  </td>
                  <td className="py-2 text-xs text-muted">{finding.message}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Section>

      <Section title="Rules" subtitle={"Evaluated: " + data.rules.length}>
        <ul className="grid gap-2 md:grid-cols-2">
          {data.rules.map((rule) => (
            <li key={rule.id} className="rounded-lg border border-line bg-sidebar p-2 text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="font-medium">{rule.name}</span>
                <Badge tone={rule.severity}>{rule.severity}</Badge>
              </div>
              <p className="mt-1 font-mono text-[11px] text-muted">{rule.id}</p>
              <p className="mt-1 text-muted">{rule.description}</p>
            </li>
          ))}
        </ul>
      </Section>
    </div>
  );
}
