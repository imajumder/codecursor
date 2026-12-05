import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Section, Spinner } from "../components";
import { chartTheme } from "../theme";

export default function GitView({ repositoryId }: { repositoryId: number }) {
  const [limit, setLimit] = useState(50);
  const palette = chartTheme();
  const git = useQuery({
    queryKey: ["git", repositoryId, limit],
    queryFn: () => api.git(repositoryId, limit),
  });

  if (git.isLoading) return <Spinner label="Reading git history" />;
  if (git.isError) return <ErrorBox message={errorMessage(git.error)} />;
  const data = git.data!;

  if (!data.repository.is_repository || data.total_commits === 0) {
    return (
      <Empty
        title="No git history stored"
        message="CodeCursor records commits when a repository is indexed with git intelligence enabled and the folder is a git working tree. Reindex after enabling it in Settings."
      />
    );
  }

  const hotOption = {
    grid: { left: 200, right: 30, top: 10, bottom: 20 },
    tooltip: { trigger: "axis" },
    xAxis: {
      type: "value",
      axisLabel: { color: palette.axis },
      splitLine: { lineStyle: { color: palette.grid } },
    },
    yAxis: {
      type: "category",
      inverse: true,
      data: data.hot_files.map((file) => file.path),
      axisLabel: { color: palette.axis, fontSize: 10, width: 190, overflow: "truncate" },
      axisLine: { lineStyle: { color: palette.grid } },
    },
    series: [
      {
        type: "bar",
        barWidth: 10,
        itemStyle: { color: palette.accent, borderRadius: [0, 4, 4, 0] },
        data: data.hot_files.map((file) => file.commits),
      },
    ],
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-3">
        <span className="chip">{data.total_commits} commits stored</span>
        <label className="flex items-center gap-2 text-xs text-muted">
          Show
          <select className="input w-24" value={limit} onChange={(event) => setLimit(Number(event.target.value))}>
            {[25, 50, 100, 200].map((value) => (
              <option key={value} value={value}>
                {value}
              </option>
            ))}
          </select>
        </label>
      </div>

      <div className="grid gap-4 xl:grid-cols-2">
        <Section title="Hot files" subtitle="Commits that touched each file">
          {data.hot_files.length === 0 ? (
            <p className="text-xs text-muted">No file churn recorded.</p>
          ) : (
            <ReactECharts option={hotOption} style={{ height: 300 }} notMerge />
          )}
        </Section>
        <Section title="Co-changes" subtitle="Files that change together">
          {data.co_changes.length === 0 ? (
            <p className="text-xs text-muted">No repeated pair of files found in this history.</p>
          ) : (
            <ul className="flex flex-col gap-1 text-xs">
              {data.co_changes.map((pair) => (
                <li key={pair.left + pair.right} className="flex items-center justify-between gap-2">
                  <span className="min-w-0 truncate font-mono">
                    {pair.left} <span className="text-muted">+</span> {pair.right}
                  </span>
                  <Badge tone="external">{pair.commits}x</Badge>
                </li>
              ))}
            </ul>
          )}
        </Section>
      </div>

      <Section title="Authors" subtitle="Commit counts from the stored history">
        <div className="flex flex-wrap gap-2">
          {data.authors.map((author) => (
            <span key={author.author} className="chip">
              {author.author} · {author.commits}
            </span>
          ))}
        </div>
      </Section>

      <Section title="Commits" subtitle="Newest first, with line churn">
        <table className="w-full text-left">
          <thead>
            <tr className="text-xs uppercase tracking-wide text-muted">
              <th className="pb-2">Commit</th>
              <th className="pb-2">Author</th>
              <th className="pb-2">Date</th>
              <th className="pb-2">Summary</th>
              <th className="pb-2">Files</th>
              <th className="pb-2">+/-</th>
            </tr>
          </thead>
          <tbody>
            {data.commits.map((commit) => (
              <tr key={commit.sha} className="table-row">
                <td className="py-2 font-mono text-xs">{commit.sha.slice(0, 8)}</td>
                <td className="py-2 text-xs">{commit.author}</td>
                <td className="py-2 text-xs text-muted">{commit.committed_at.slice(0, 10)}</td>
                <td className="max-w-[420px] truncate py-2 text-xs">{commit.summary}</td>
                <td className="py-2 text-xs">{commit.files_changed}</td>
                <td className="py-2 text-xs">
                  <span className="text-success">+{commit.insertions}</span>{" "}
                  <span className="text-danger">-{commit.deletions}</span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Section>
    </div>
  );
}
