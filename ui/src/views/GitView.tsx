import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { Filter, GitCompare, RefreshCw } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { chartTheme } from "../theme";

export default function GitView({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [limit, setLimit] = useState(50);
  const [branch, setBranch] = useState("");
  const [author, setAuthor] = useState("");
  const [since, setSince] = useState("");
  const [until, setUntil] = useState("");
  const [base, setBase] = useState("");
  const [head, setHead] = useState("");
  const [withGraph, setWithGraph] = useState(true);
  const [compared, setCompared] = useState<{ base: string; head: string; graph: boolean } | null>(null);
  const queryClient = useQueryClient();
  const palette = chartTheme();

  const git = useQuery({
    queryKey: ["git", repositoryId, limit],
    queryFn: () => api.git(repositoryId, limit),
  });

  const repositories = useQuery({ queryKey: ["repositories"], queryFn: api.listRepositories });
  const root = repositories.data?.find((entry) => entry.repository.id === repositoryId)?.repository.root;

  const applyFilters = useMutation({
    mutationFn: () => {
      if (!root) throw new Error("repository root is unknown");
      return api.indexRepository(root, {
        includeGit: true,
        maxCommits: 200,
        gitFilter: {
          branch: branch.trim() || null,
          author: author.trim() || null,
          since: since.trim() || null,
          until: until.trim() || null,
        },
      });
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries();
    },
  });

  const diff = useQuery({
    queryKey: ["commit-diff", repositoryId, compared],
    queryFn: () => api.commitDiff(repositoryId, compared!.base, compared!.head, compared!.graph),
    enabled: compared !== null,
    retry: false,
  });

  if (git.isLoading) return <Spinner label={t("git.loading")} />;
  if (git.isError) return <ErrorBox message={errorMessage(git.error)} />;
  const data = git.data!;

  if (!data.repository.is_repository || data.total_commits === 0) {
    return (
      <div className="flex flex-col gap-3">
        <FilterPanel
          branch={branch}
          author={author}
          since={since}
          until={until}
          onBranch={setBranch}
          onAuthor={setAuthor}
          onSince={setSince}
          onUntil={setUntil}
          pending={applyFilters.isPending}
          onApply={() => applyFilters.mutate()}
        />
        {applyFilters.isError ? <ErrorBox message={errorMessage(applyFilters.error)} /> : null}
        <Empty
          title={t("git.noHistory")}
          message={t("git.noHistoryHint")}
        />
      </div>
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
      <div className="flex flex-wrap items-center gap-3">
        <span className="chip">{t("git.stored", { count: data.total_commits })}</span>
        <label className="flex items-center gap-2 text-xs text-muted">
          {t("git.show")}
          <select className="input w-24" value={limit} onChange={(event) => setLimit(Number(event.target.value))}>
            {[25, 50, 100, 200].map((value) => (
              <option key={value} value={value}>
                {value}
              </option>
            ))}
          </select>
        </label>
        <span className="text-[11px] text-muted">{t("git.filterNote")}</span>
      </div>

      <FilterPanel
        branch={branch}
        author={author}
        since={since}
        until={until}
        onBranch={setBranch}
        onAuthor={setAuthor}
        onSince={setSince}
        onUntil={setUntil}
        pending={applyFilters.isPending}
        onApply={() => applyFilters.mutate()}
      />
      {applyFilters.isError ? <ErrorBox message={errorMessage(applyFilters.error)} /> : null}

      <div className="grid gap-4 xl:grid-cols-2">
        <Section title={t("git.hotFiles")} subtitle={t("git.hotFilesHint")}>
          {data.hot_files.length === 0 ? (
            <p className="text-xs text-muted">{t("git.noChurn")}</p>
          ) : (
            <ReactECharts option={hotOption} style={{ height: 300 }} notMerge />
          )}
        </Section>
        <Section title={t("git.coChanges")} subtitle={t("git.coChangesHint")}>
          {data.co_changes.length === 0 ? (
            <p className="text-xs text-muted">{t("git.noCoChanges")}</p>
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

      <Section title={t("git.authors")} subtitle={t("git.authorsHint")}>
        <div className="flex flex-wrap gap-2">
          {data.authors.map((author) => (
            <span key={author.author} className="chip">
              {author.author} · {author.commits}
            </span>
          ))}
        </div>
      </Section>

      <Section
        title={t("git.compareTitle")}
        subtitle={t("git.compareHint")}
      >
        <div className="flex flex-wrap items-end gap-2">
          <label className="min-w-[220px] flex-1">
            <span className="label">{t("git.base")}</span>
            <select className="input" value={base} onChange={(event) => setBase(event.target.value)}>
              <option value="">{t("git.chooseCommit")}</option>
              {data.commits.map((commit) => (
                <option key={commit.sha} value={commit.sha}>
                  {commit.sha.slice(0, 8)} · {commit.summary}
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-[220px] flex-1">
            <span className="label">{t("git.head")}</span>
            <select className="input" value={head} onChange={(event) => setHead(event.target.value)}>
              <option value="">{t("git.chooseCommit")}</option>
              {data.commits.map((commit) => (
                <option key={commit.sha} value={commit.sha}>
                  {commit.sha.slice(0, 8)} · {commit.summary}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-2 pb-2 text-sm">
            <input
              type="checkbox"
              className="h-4 w-4 rounded border-line bg-sidebar"
              checked={withGraph}
              onChange={(event) => setWithGraph(event.target.checked)}
            />
            {t("git.graphDelta")}
          </label>
          <button
            type="button"
            className="btn"
            disabled={!base || !head || base === head}
            onClick={() => setCompared({ base, head, graph: withGraph })}
          >
            <GitCompare className="h-3.5 w-3.5" /> {t("git.compare")}
          </button>
        </div>

        {diff.isLoading ? (
          <div className="mt-3">
            <Spinner label={t("git.rebuilding")} />
          </div>
        ) : null}
        {diff.isError ? (
          <div className="mt-3">
            <ErrorBox message={errorMessage(diff.error)} title={t("git.compareFailed")} />
          </div>
        ) : null}
        {diff.data ? (
          <div className="mt-3 flex flex-col gap-3">
            <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted">
              <span className="chip">
                {diff.data.base.slice(0, 8)} → {diff.data.head.slice(0, 8)}
              </span>
              <span className="chip">{t("git.filesChanged", { count: diff.data.files.length })}</span>
              {diff.data.graph ? (
                <>
                  <span className="chip">
                    {t("git.importsChip", {
                      added: diff.data.graph.imports_added.length,
                      removed: diff.data.graph.imports_removed.length,
                    })}
                  </span>
                  <span className="chip">
                    {t("git.edgesChip", {
                      added: diff.data.graph.edges_added.length,
                      removed: diff.data.graph.edges_removed.length,
                    })}
                  </span>
                </>
              ) : null}
            </div>
            <ul className="max-h-60 overflow-y-auto font-mono text-[11px]">
              {diff.data.files.map((file) => (
                <li key={file.path} className="flex items-center gap-2 border-b border-line/60 py-0.5">
                  <Badge
                    tone={
                      file.change_type === "added"
                        ? "resolved"
                        : file.change_type === "deleted"
                          ? "error"
                          : "warning"
                    }
                  >
                    {file.change_type}
                  </Badge>
                  <span className="truncate">{file.path}</span>
                </li>
              ))}
            </ul>
            {diff.data.graph ? (
              <div className="grid gap-3 text-[11px] md:grid-cols-2">
                <div>
                  <p className="eyebrow mb-1">{t("git.importsAdded")}</p>
                  <ul className="max-h-40 overflow-y-auto font-mono text-muted">
                    {diff.data.graph.imports_added.slice(0, 40).map((entry) => (
                      <li key={entry.path + entry.line + entry.specifier} className="truncate">
                        + {entry.path}:{entry.line} {entry.specifier}
                      </li>
                    ))}
                  </ul>
                </div>
                <div>
                  <p className="eyebrow mb-1">{t("git.importsRemoved")}</p>
                  <ul className="max-h-40 overflow-y-auto font-mono text-muted">
                    {diff.data.graph.imports_removed.slice(0, 40).map((entry) => (
                      <li key={entry.path + entry.line + entry.specifier} className="truncate">
                        − {entry.path}:{entry.line} {entry.specifier}
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            ) : null}
          </div>
        ) : null}
      </Section>

      <Section title={t("git.commits")} subtitle={t("git.commitsHint")}>
        <table className="w-full text-left">
          <thead>
            <tr className="text-xs uppercase tracking-wide text-muted">
              <th className="pb-2">{t("git.commit")}</th>
              <th className="pb-2">{t("git.author")}</th>
              <th className="pb-2">{t("git.date")}</th>
              <th className="pb-2">{t("git.summary")}</th>
              <th className="pb-2">{t("git.files")}</th>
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

function FilterPanel(props: {
  branch: string;
  author: string;
  since: string;
  until: string;
  onBranch: (value: string) => void;
  onAuthor: (value: string) => void;
  onSince: (value: string) => void;
  onUntil: (value: string) => void;
  pending: boolean;
  onApply: () => void;
}) {
  const { t } = useI18n();
  return (
    <Section title={t("git.filtersTitle")} subtitle={t("git.filtersHint")}>
      <div className="flex flex-wrap items-end gap-2">
        <label className="min-w-[160px] flex-1">
          <span className="label">{t("git.branch")}</span>
          <input
            className="input"
            placeholder="main"
            value={props.branch}
            onChange={(event) => props.onBranch(event.target.value)}
          />
        </label>
        <label className="min-w-[160px] flex-1">
          <span className="label">{t("git.authorFilter")}</span>
          <input
            className="input"
            placeholder="Ada or ada@example.com"
            value={props.author}
            onChange={(event) => props.onAuthor(event.target.value)}
          />
        </label>
        <label className="w-40">
          <span className="label">{t("git.since")}</span>
          <input
            className="input"
            placeholder="2024-01-01"
            value={props.since}
            onChange={(event) => props.onSince(event.target.value)}
          />
        </label>
        <label className="w-40">
          <span className="label">{t("git.until")}</span>
          <input
            className="input"
            placeholder="2024-12-31"
            value={props.until}
            onChange={(event) => props.onUntil(event.target.value)}
          />
        </label>
        <button type="button" className="btn" onClick={props.onApply} disabled={props.pending}>
          {props.pending ? (
            <RefreshCw className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <Filter className="h-3.5 w-3.5" />
          )}
          {props.pending ? t("git.reading") : t("git.applyFilters")}
        </button>
      </div>
    </Section>
  );
}
