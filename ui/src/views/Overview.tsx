import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, KeyValue, Meter, Section, Spinner, StatCard, Tabs } from "../components";
import { useApp } from "../store";
import { hslVar, seriesColors } from "../theme";

type OverviewTab = "composition" | "resolution" | "runs";

export default function Overview({ repositoryId }: { repositoryId: number }) {
  const [tab, setTab] = useState<OverviewTab>("composition");
  const overview = useQuery({
    queryKey: ["overview", repositoryId],
    queryFn: () => api.overview(repositoryId),
  });

  const theme = useApp((state) => state.theme);
  const data = overview.data;
  const colors = useMemo(() => seriesColors(), [theme, overview.dataUpdatedAt]);

  if (overview.isLoading) return <Spinner label="Reading the index" />;
  if (overview.isError) return <ErrorBox message={errorMessage(overview.error)} />;
  if (!data) return null;

  const counts = data.repository.counts;
  const languages = data.repository.languages;
  const languageTotal = languages.reduce((sum, entry) => sum + entry.lines, 0) || 1;
  const health = data.health;
  const healthTone = health.score >= 90 ? "success" : health.score >= 70 ? "primary" : health.score >= 50 ? "warning" : "danger";
  const severityTotal = Math.max(1, data.quality.total);

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5">
        <StatCard label="Files" value={counts.files} hint={counts.total_lines.toLocaleString() + " lines"} />
        <StatCard
          label="Symbols"
          value={counts.symbols}
          tone="secondary"
          hint={counts.imports.toLocaleString() + " imports"}
        />
        <StatCard
          label="Dependencies"
          value={counts.edges}
          hint={data.graph.roots + " roots · " + data.graph.leaves + " leaves"}
        />
        <StatCard
          label="Health"
          value={health.score}
          tone={healthTone}
          hint={
            (health.weighted === 0 ? "no findings" : health.per_kloc + " per 1k lines") + " · grade " + health.grade
          }
          footnote={<div className="mt-2"><Meter value={health.score / 100} tone={healthTone} /></div>}
        />
        <StatCard
          label="Cycles"
          value={data.graph.cycles}
          tone={data.graph.cycles > 0 ? "danger" : "success"}
          hint={counts.cycle_members + " files in a loop"}
        />
      </div>

      <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1fr)_330px]">
        <div className="flex flex-col gap-4">
          <Section
            title="Repository composition"
          subtitle="Recorded by the last index run"
          action={
            <Tabs
              value={tab}
              onChange={setTab}
              tabs={[
                { id: "composition", label: "Composition" },
                { id: "resolution", label: "Resolution", hint: counts.unresolved_imports },
                { id: "runs", label: "Runs", hint: data.recent_runs.length },
              ]}
            />
          }
        >
          {tab === "composition" ? (
            <div className="flex flex-col gap-4">
              <div>
                <div className="mb-1.5 flex items-center justify-between text-[11px] text-muted">
                  <span>Line share</span>
                  <span className="font-mono">{counts.total_lines.toLocaleString()} lines</span>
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
                <p className="text-[11.5px] text-muted">No supported source files were found.</p>
              ) : (
                <div className="max-h-[404px] overflow-y-auto pr-1">
                <table className="w-full text-left">
                  <thead className="sticky top-0 bg-card">
                    <tr className="text-[10.5px] uppercase tracking-[0.09em] text-muted">
                      <th className="pb-2 font-medium">Language</th>
                      <th className="pb-2 text-right font-medium">Files</th>
                      <th className="pb-2 text-right font-medium">Lines</th>
                      <th className="w-40 pb-2 pl-6 font-medium">Share</th>
                    </tr>
                  </thead>
                  <tbody>
                    {languages.map((entry, index) => (
                      <tr key={entry.language} className="table-row">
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
                  <span>Import outcomes</span>
                  <span className="font-mono">{counts.imports.toLocaleString()} imports</span>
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
                  { label: "Resolved edges", value: counts.edges.toLocaleString() },
                  { label: "Unresolved imports", value: counts.unresolved_imports.toLocaleString() },
                  { label: "External packages", value: counts.external_imports.toLocaleString() },
                  { label: "Average out-degree", value: data.graph.average_out_degree.toFixed(2) },
                  { label: "Root files", value: data.graph.roots },
                  { label: "Leaf files", value: data.graph.leaves },
                ]}
              />
            </div>
          ) : null}

          {tab === "runs" ? (
            <div className="flex flex-col gap-3">
              {data.recent_runs.length === 0 ? (
                <p className="text-[11.5px] text-muted">No runs recorded yet.</p>
              ) : (
                <>
                  <div className="flex gap-2 overflow-x-auto pb-1 scroll-x">
                    {data.recent_runs.map((run) => (
                      <div
                        key={run.id}
                        className="min-w-[168px] shrink-0 rounded-md border border-line bg-canvas/60 p-2.5"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-mono text-[11px] text-muted">run #{run.id}</span>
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
                    Durations and counters are read from the index run log; f = files, s = symbols, e = edges.
                  </p>
                </>
              )}
            </div>
          ) : null}
          </Section>

          <Section title="Findings mix" subtitle={data.quality.total + " findings from " + Object.keys(data.quality.by_rule).length + " rules"}>
            <div className="flex flex-col gap-2.5">
              {[
                { label: "Errors", value: data.quality.errors, tone: "danger" as const },
                { label: "Warnings", value: data.quality.warnings, tone: "warning" as const },
                { label: "Information", value: data.quality.infos, tone: "primary" as const },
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
          <Section title="Repository" subtitle={data.repository.repository.name} dense>
            <div className="flex flex-col gap-3 px-4 py-3">
              <div>
                <p className="eyebrow">Root</p>
                <p className="mt-0.5 break-all font-mono text-[11px] leading-snug text-ink">
                  {data.repository.repository.root}
                </p>
              </div>
              <KeyValue
                rows={[
                  { label: "Last indexed", value: (data.repository.repository.last_indexed_at ?? "never").replace("T", " ").replace("Z", "") },
                  { label: "Commits", value: data.git.commits },
                  { label: "Branch", value: data.git.branch ?? "-" },
                  { label: "Head", value: data.git.head ? data.git.head.slice(0, 8) : "-" },
                ]}
              />
            </div>
          </Section>

          <Section title="Parse status" subtitle="How each file was analysed">
            <div className="flex flex-col gap-2.5">
              {data.repository.parse_status.length === 0 ? (
                <p className="text-[11.5px] text-muted">No files were parsed.</p>
              ) : (
                data.repository.parse_status.map((entry) => (
                  <div key={entry.status}>
                    <div className="mb-1 flex items-center justify-between text-[11.5px]">
                      <span className="text-muted first-letter:uppercase">{entry.status.replace(/_/g, " ")}</span>
                      <span className="font-mono">{entry.files}</span>
                    </div>
                    <Meter
                      value={entry.files / Math.max(1, counts.files)}
                      tone={entry.status === "ok" ? "success" : entry.status === "partial" ? "warning" : "danger"}
                    />
                  </div>
                ))
              )}
            </div>
          </Section>

        </div>
      </div>
    </div>
  );
}