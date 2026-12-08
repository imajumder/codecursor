import { useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import ReactECharts from "echarts-for-react";
import { ArrowLeftRight, Filter, GitCompare, RefreshCw, X } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { chartTheme, seriesColors } from "../theme";

const commitDateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

function formatCommitDate(iso: string): string {
  const parsed = new Date(iso);
  return Number.isNaN(parsed.getTime()) ? iso : commitDateFormat.format(parsed);
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

function Avatar({ name, color }: { name: string; color?: string }) {
  return (
    <span
      className={
        "flex h-5 w-5 shrink-0 items-center justify-center rounded-full border text-[8.5px] font-semibold " +
        (color ? "" : "border-line text-muted")
      }
      style={color ? { color, borderColor: color } : undefined}
      title={name}
    >
      {initials(name)}
    </span>
  );
}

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
  const compareRef = useRef<HTMLDivElement>(null);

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

  const filtersActive = Boolean(branch || author || since || until);

  const filterPanel = (
    <FilterPanel
      branch={branch}
      author={author}
      since={since}
      until={until}
      onBranch={setBranch}
      onAuthor={setAuthor}
      onSince={setSince}
      onUntil={setUntil}
      active={filtersActive}
      onClear={() => {
        setBranch("");
        setAuthor("");
        setSince("");
        setUntil("");
      }}
      pending={applyFilters.isPending}
      onApply={() => applyFilters.mutate()}
    />
  );

  if (!data.repository.is_repository || data.total_commits === 0) {
    return (
      <div className="flex flex-col gap-3">
        {filterPanel}
        {applyFilters.isError ? <ErrorBox message={errorMessage(applyFilters.error)} /> : null}
        <Empty title={t("git.noHistory")} message={t("git.noHistoryHint")} />
      </div>
    );
  }

  const series = seriesColors();
  const authorColor = new Map<string, string>();
  data.authors.forEach((entry, index) => authorColor.set(entry.author, series[index % series.length]));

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

  function compareFrom(index: number) {
    const commit = data.commits[index];
    const previous = data.commits[index + 1];
    if (!commit) return;
    setHead(commit.sha);
    setBase(previous ? previous.sha : commit.sha);
    compareRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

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

      {filterPanel}
      {applyFilters.isError ? <ErrorBox message={errorMessage(applyFilters.error)} /> : null}

      <Section
        title={t("git.commits")}
        subtitle={t("git.commitsHint")}
        dense
        footer={t("git.commitsFooter", { shown: data.commits.length, total: data.total_commits })}
      >
        <div className="max-h-[520px] overflow-auto">
          <table className="w-full min-w-[760px] text-left">
            <thead className="sticky top-0 z-10 bg-card">
              <tr className="border-b border-line text-[10.5px] uppercase tracking-[0.09em] text-muted">
                <th className="px-4 py-2 font-medium">{t("git.commit")}</th>
                <th className="px-3 py-2 font-medium">{t("git.author")}</th>
                <th className="px-3 py-2 font-medium">{t("git.date")}</th>
                <th className="px-3 py-2 font-medium">{t("git.summary")}</th>
                <th className="px-3 py-2 text-right font-medium">{t("git.files")}</th>
                <th className="px-3 py-2 text-right font-medium">+/-</th>
                <th className="w-9 px-3 py-2" />
              </tr>
            </thead>
            <tbody>
              {data.commits.map((commit, index) => (
                <tr
                  key={commit.sha}
                  tabIndex={0}
                  className="table-row group cursor-pointer"
                  title={t("git.compareFrom")}
                  onClick={() => compareFrom(index)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      compareFrom(index);
                    }
                  }}
                >
                  <td className="whitespace-nowrap px-4 py-1.5 font-mono text-[11px] text-primary">
                    {commit.sha.slice(0, 8)}
                  </td>
                  <td className="px-3 py-1.5">
                    <span className="flex items-center gap-2">
                      <Avatar name={commit.author} color={authorColor.get(commit.author)} />
                      <span className="max-w-[150px] truncate text-[11.5px]">{commit.author}</span>
                    </span>
                  </td>
                  <td
                    className="whitespace-nowrap px-3 py-1.5 font-mono text-[10.5px] text-muted"
                    title={formatCommitDate(commit.committed_at)}
                  >
                    {commit.committed_at.slice(0, 10)}
                  </td>
                  <td className="max-w-[380px] truncate px-3 py-1.5 text-[11.5px]" title={commit.summary}>
                    {commit.summary}
                  </td>
                  <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">
                    {commit.files_changed}
                  </td>
                  <td className="whitespace-nowrap px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">
                    <span className="text-success">+{commit.insertions}</span>{" "}
                    <span className="text-danger">−{commit.deletions}</span>
                  </td>
                  <td className="px-3 py-1.5 text-right">
                    <GitCompare className="ml-auto h-3 w-3 text-muted opacity-0 transition-opacity duration-150 group-hover:opacity-100" />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Section>

      <div ref={compareRef} className="scroll-mt-4">
        <Section title={t("git.compareTitle")} subtitle={t("git.compareHint")}>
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
            <button
              type="button"
              className="btn w-[34px] px-0"
              onClick={() => {
                setBase(head);
                setHead(base);
              }}
              disabled={!base && !head}
              title={t("git.swap")}
              aria-label={t("git.swap")}
            >
              <ArrowLeftRight className="h-3.5 w-3.5" />
            </button>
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
              className="btn-primary"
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
              <ul className="max-h-60 overflow-y-auto rounded-[7px] border border-line">
                {diff.data.files.map((file) => (
                  <li
                    key={file.path}
                    className="flex items-center gap-2 border-b border-line/60 px-2.5 py-1 last:border-b-0"
                  >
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
                    <span className="truncate font-mono text-[11px]">{file.path}</span>
                  </li>
                ))}
              </ul>
              {diff.data.graph ? (
                <div className="grid gap-3 text-[11px] md:grid-cols-2">
                  <div>
                    <p className="eyebrow mb-1">{t("git.importsAdded")}</p>
                    <ul className="max-h-40 overflow-y-auto font-mono text-muted">
                      {diff.data.graph.imports_added.length === 0 ? (
                        <li className="text-muted/70">-</li>
                      ) : (
                        diff.data.graph.imports_added.slice(0, 40).map((entry) => (
                          <li key={entry.path + entry.line + entry.specifier} className="truncate">
                            + {entry.path}:{entry.line} {entry.specifier}
                          </li>
                        ))
                      )}
                    </ul>
                  </div>
                  <div>
                    <p className="eyebrow mb-1">{t("git.importsRemoved")}</p>
                    <ul className="max-h-40 overflow-y-auto font-mono text-muted">
                      {diff.data.graph.imports_removed.length === 0 ? (
                        <li className="text-muted/70">-</li>
                      ) : (
                        diff.data.graph.imports_removed.slice(0, 40).map((entry) => (
                          <li key={entry.path + entry.line + entry.specifier} className="truncate">
                            − {entry.path}:{entry.line} {entry.specifier}
                          </li>
                        ))
                      )}
                    </ul>
                  </div>
                </div>
              ) : null}
            </div>
          ) : null}
        </Section>
      </div>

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
        <div className="grid gap-x-6 gap-y-2 sm:grid-cols-2 lg:grid-cols-3">
          {data.authors.map((entry) => {
            const color = authorColor.get(entry.author);
            return (
              <div key={entry.author} className="flex items-center gap-2 border-b border-line/60 pb-1.5">
                <Avatar name={entry.author} color={color} />
                <span className="min-w-0 flex-1 truncate text-[11.5px]">{entry.author}</span>
                <span className="font-mono text-[11px] tabular-nums text-muted">{entry.commits}</span>
                <span className="h-1 w-16 shrink-0 overflow-hidden rounded-full bg-line">
                  <span
                    className="block h-full rounded-full"
                    style={{
                      width:
                        Math.min(100, (entry.commits / Math.max(1, data.authors[0]?.commits ?? 1)) * 100) + "%",
                      background: color ?? palette.primary,
                    }}
                  />
                </span>
              </div>
            );
          })}
        </div>
      </Section>
    </div>
  );
}

function FilterPanel(props: {
  branch: string;
  author: string;
  since: string;
  until: string;
  active: boolean;
  onBranch: (value: string) => void;
  onAuthor: (value: string) => void;
  onSince: (value: string) => void;
  onUntil: (value: string) => void;
  onClear: () => void;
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
        {props.active ? (
          <button type="button" className="btn" onClick={props.onClear}>
            <X className="h-3.5 w-3.5" /> {t("git.clearFilters")}
          </button>
        ) : null}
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
