import { useQuery } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Section, Spinner, StatCard } from "../components";

export default function Overview({ repositoryId }: { repositoryId: number }) {
  const overview = useQuery({
    queryKey: ["overview", repositoryId],
    queryFn: () => api.overview(repositoryId),
  });

  if (overview.isLoading) return <Spinner label="Reading the index" />;
  if (overview.isError) return <ErrorBox message={errorMessage(overview.error)} />;
  const data = overview.data!;
  const counts = data.repository.counts;

  const languageOption = {
    grid: { left: 90, right: 24, top: 10, bottom: 20 },
    tooltip: { trigger: "axis" },
    xAxis: {
      type: "value",
      axisLabel: { color: "#9CA3AF" },
      splitLine: { lineStyle: { color: "#22303F" } },
    },
    yAxis: {
      type: "category",
      data: data.repository.languages.map((entry) => entry.language),
      axisLabel: { color: "#9CA3AF" },
      axisLine: { lineStyle: { color: "#22303F" } },
    },
    series: [
      {
        type: "bar",
        barWidth: 12,
        itemStyle: { color: "#3B82F6", borderRadius: [0, 4, 4, 0] },
        data: data.repository.languages.map((entry) => entry.lines),
      },
    ],
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatCard label="Files" value={counts.files} hint={counts.total_lines + " lines"} />
        <StatCard label="Symbols" value={counts.symbols} tone="secondary" hint={counts.imports + " imports"} />
        <StatCard
          label="Dependency edges"
          value={counts.edges}
          tone="success"
          hint={data.graph.roots + " roots · " + data.graph.leaves + " leaves"}
        />
        <StatCard
          label="Quality score"
          value={data.score}
          tone={data.score >= 80 ? "success" : data.score >= 50 ? "warning" : "danger"}
          hint={data.quality.total + " findings"}
        />
      </div>

      <div className="grid gap-4 lg:grid-cols-3">
        <Section title="Lines per language" subtitle="Counted while scanning the working tree" className="lg:col-span-2">
          {data.repository.languages.length === 0 ? (
            <p className="text-xs text-muted">No supported source files were found.</p>
          ) : (
            <ReactECharts option={languageOption} style={{ height: 240 }} notMerge />
          )}
        </Section>

        <div className="flex flex-col gap-4">
          <Section title="Resolution" subtitle="Every import keeps its provenance">
            <ul className="flex flex-col gap-2 text-sm">
              <li className="flex items-center justify-between">
                <span className="text-muted">Resolved edges</span>
                <span>{counts.edges}</span>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">Unresolved imports</span>
                <Badge tone={counts.unresolved_imports > 0 ? "warning" : "resolved"}>
                  {counts.unresolved_imports}
                </Badge>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">External packages</span>
                <Badge tone="external">{counts.external_imports}</Badge>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">Cycles</span>
                <Badge tone={data.graph.cycles > 0 ? "error" : "resolved"}>
                  {data.graph.cycles} ({counts.cycle_members} files)
                </Badge>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">Average out-degree</span>
                <span>{data.graph.average_out_degree.toFixed(2)}</span>
              </li>
            </ul>
          </Section>

          <Section title="Repository" subtitle="Stored locally in SQLite">
            <ul className="flex flex-col gap-2 text-sm">
              <li className="flex items-center justify-between">
                <span className="text-muted">Name</span>
                <span>{data.repository.repository.name}</span>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">Last indexed</span>
                <span className="text-xs">{data.repository.repository.last_indexed_at ?? "never"}</span>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">Git commits</span>
                <span>{data.git.commits}</span>
              </li>
              <li className="flex items-center justify-between">
                <span className="text-muted">Parse status</span>
                <span className="text-xs">
                  {data.repository.parse_status
                    .map((entry) => entry.status + ": " + entry.files)
                    .join(" · ") || "-"}
                </span>
              </li>
            </ul>
          </Section>
        </div>
      </div>

      <Section title="Recent index runs" subtitle="Durations and counters come from the index run log">
        {data.recent_runs.length === 0 ? (
          <p className="text-xs text-muted">No runs recorded yet.</p>
        ) : (
          <table className="w-full text-left">
            <thead>
              <tr className="text-xs uppercase tracking-wide text-muted">
                <th className="pb-2">Run</th>
                <th className="pb-2">Started</th>
                <th className="pb-2">Status</th>
                <th className="pb-2">Files</th>
                <th className="pb-2">Symbols</th>
                <th className="pb-2">Edges</th>
                <th className="pb-2">Duration</th>
              </tr>
            </thead>
            <tbody>
              {data.recent_runs.map((run) => (
                <tr key={run.id} className="table-row">
                  <td className="py-2">#{run.id}</td>
                  <td className="py-2 text-xs text-muted">{run.started_at}</td>
                  <td className="py-2">
                    <Badge tone={run.status === "completed" ? "resolved" : "error"}>{run.status}</Badge>
                  </td>
                  <td className="py-2">{run.files_indexed}</td>
                  <td className="py-2">{run.symbols_indexed}</td>
                  <td className="py-2">{run.edges_indexed}</td>
                  <td className="py-2">{run.duration_ms} ms</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Section>
    </div>
  );
}
