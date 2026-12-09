import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import cytoscape from "cytoscape";
import { Search } from "lucide-react";
import { api, errorMessage, type DiscoveredTest } from "../api";
import { AskAssistant, Badge, ConfidenceBadge, Empty, ErrorBox, Metric, Section, SourceLink, Spinner, Tabs } from "../components";
import { useI18n } from "../i18n";
import { tokenColor } from "../theme";
import { Inspector } from "../Inspector";

function shortLabel(path: string): string {
  const name = path.split("/").pop() ?? path;
  return name.length > 22 ? name.slice(0, 21) + "…" : name;
}

/** Test files and the source files they map to. */
function TestGraph({ tests }: { tests: DiscoveredTest[] }) {
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!containerRef.current) return;
    const elements: cytoscape.ElementDefinition[] = [];
    const seen = new Set<string>();
    const LIMIT = 200;
    for (const test of tests) {
      const testId = "t:" + test.path;
      if (!seen.has(testId) && seen.size < LIMIT) {
        seen.add(testId);
        elements.push({ data: { id: testId, label: shortLabel(test.path), kind: "test" } });
      }
      for (const source of test.mapped_sources) {
        const sourceId = "s:" + source.path;
        if (!seen.has(sourceId) && seen.size < LIMIT) {
          seen.add(sourceId);
          elements.push({
            data: { id: sourceId, label: shortLabel(source.path), kind: "source" },
          });
        }
        if (seen.has(testId) && seen.has(sourceId)) {
          elements.push({
            data: {
              id: testId + ">" + sourceId,
              source: testId,
              target: sourceId,
              kind: source.confidence,
            },
          });
        }
      }
    }
    const palette = {
      test: tokenColor("--warning"),
      source: tokenColor("--primary"),
      line: tokenColor("--line"),
      muted: tokenColor("--muted"),
      ink: tokenColor("--ink"),
    };
    const cy = cytoscape({
      container: containerRef.current,
      elements,
      style: [
        {
          selector: "node",
          style: {
            label: "data(label)",
            "font-size": 8,
            "font-family": "Geist Mono, Consolas, monospace",
            color: palette.muted,
            "text-valign": "bottom",
            "text-margin-y": 3,
            width: 14,
            height: 14,
            "border-width": 1,
            "border-color": palette.line,
          },
        },
        {
          selector: 'node[kind = "test"]',
          style: {
            "background-color": palette.test,
            width: 18,
            height: 18,
            "font-size": 9,
            color: palette.ink,
          },
        },
        { selector: 'node[kind = "source"]', style: { "background-color": palette.source } },
        {
          selector: "edge",
          style: {
            width: 1,
            "line-color": palette.line,
            "target-arrow-color": palette.line,
            "target-arrow-shape": "triangle",
            "arrow-scale": 0.6,
            "curve-style": "bezier",
            opacity: 0.7,
          },
        },
        {
          selector: 'edge[kind = "INFERRED"]',
          style: { "line-style": "dashed", opacity: 0.35 },
        },
      ] as cytoscape.Stylesheet[],
      layout: {
        name: "breadthfirst",
        directed: true,
        padding: 24,
        spacingFactor: 1.1,
        animate: false,
      } as cytoscape.LayoutOptions,
      wheelSensitivity: 0.2,
    });
    return () => {
      cy.destroy();
    };
  }, [tests]);

  return <div ref={containerRef} className="h-[420px] w-full bg-canvas" />;
}

/** Stored coverage imports, with an import action and a two-report comparison. */
function CoverageWorkspace({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const [path, setPath] = useState("");
  const [baseId, setBaseId] = useState("");
  const [headId, setHeadId] = useState("");
  const imports = useQuery({
    queryKey: ["coverage-imports", repositoryId],
    queryFn: () => api.coverageImports(repositoryId),
  });
  const store = useMutation({
    mutationFn: () => api.storeCoverage(repositoryId, path.trim()),
    onSuccess: () => {
      setPath("");
      void queryClient.invalidateQueries({ queryKey: ["coverage-imports", repositoryId] });
    },
  });
  const compare = useMutation({
    mutationFn: () => api.compareCoverage(repositoryId, Number(baseId), Number(headId)),
  });

  return (
    <div className="flex flex-col gap-4 p-3">
      <div className="flex flex-wrap items-center gap-2">
        <input
          className="input font-mono text-[11px]"
          placeholder="coverage.lcov or coverage.xml"
          value={path}
          onChange={(event) => setPath(event.target.value)}
        />
        <button
          type="button"
          className="btn shrink-0"
          disabled={!path.trim() || store.isPending}
          onClick={() => store.mutate()}
        >
          {store.isPending ? t("coverage.importing") : t("coverage.import")}
        </button>
      </div>
      {store.isError ? <ErrorBox message={errorMessage(store.error)} /> : null}
      {store.data ? (
        <div className="rounded-[7px] border border-line bg-canvas/40 p-2.5 text-[10.5px] text-muted">
          <p>
            <span className="text-ink">#{store.data.import.id}</span> · {store.data.import.format} ·{" "}
            {store.data.import.lines_hit}/{store.data.import.lines_total} lines ·{" "}
            {store.data.import.revision?.slice(0, 7) ?? t("coverage.unknownRevision")}
          </p>
          {store.data.diagnostics.length > 0 ? (
            <ul className="mt-1 flex flex-col gap-0.5 font-mono">
              {store.data.diagnostics.map((item) => (
                <li key={item} className="truncate" title={item}>
                  {item}
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}

      <div>
        <p className="overline mb-1">{t("coverage.stored")}</p>
        {imports.data && imports.data.length > 0 ? (
          <>
            <div className="mb-2 flex flex-wrap items-center gap-2">
              <select
                className="input h-8 w-auto text-[11px]"
                value={baseId}
                onChange={(event) => setBaseId(event.target.value)}
                aria-label={t("coverage.base")}
              >
                <option value="">{t("coverage.base")}</option>
                {imports.data.map((entry) => (
                  <option key={entry.id} value={entry.id}>
                    #{entry.id} {entry.format} {entry.revision?.slice(0, 7) ?? "?"}
                  </option>
                ))}
              </select>
              <select
                className="input h-8 w-auto text-[11px]"
                value={headId}
                onChange={(event) => setHeadId(event.target.value)}
                aria-label={t("coverage.head")}
              >
                <option value="">{t("coverage.head")}</option>
                {imports.data.map((entry) => (
                  <option key={entry.id} value={entry.id}>
                    #{entry.id} {entry.format} {entry.revision?.slice(0, 7) ?? "?"}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="btn"
                disabled={!baseId || !headId || baseId === headId || compare.isPending}
                onClick={() => compare.mutate()}
              >
                {t("coverage.compare")}
              </button>
            </div>
            <ul className="flex max-h-56 flex-col overflow-y-auto rounded-[7px] border border-line">
              {imports.data.map((entry) => (
                <li
                  key={entry.id}
                  className="flex items-center gap-2 border-b border-line/60 px-2.5 py-1 text-[10.5px] text-muted last:border-b-0"
                >
                  <span className="shrink-0 font-mono text-ink">#{entry.id}</span>
                  <span className="shrink-0">{entry.format}</span>
                  <span className="min-w-0 flex-1 truncate font-mono" title={entry.source_path}>
                    {entry.source_path}
                  </span>
                  <span className="shrink-0 font-mono">
                    {entry.lines_hit}/{entry.lines_total}
                  </span>
                  <span className="shrink-0 font-mono">{entry.imported_at.slice(0, 10)}</span>
                </li>
              ))}
            </ul>
          </>
        ) : (
          <p className="text-[11px] text-muted">{t("coverage.none")}</p>
        )}
      </div>

      {compare.isError ? <ErrorBox message={errorMessage(compare.error)} /> : null}
      {compare.data ? (
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap gap-x-8 gap-y-2">
            <Metric label={t("coverage.gained")} value={compare.data.lines_gained} tone="success" />
            <Metric label={t("coverage.lost")} value={compare.data.lines_lost} tone="danger" />
            <Metric label={t("coverage.unchanged")} value={compare.data.unchanged} />
          </div>
          <ul className="flex max-h-64 flex-col overflow-y-auto rounded-[7px] border border-line font-mono text-[10px]">
            {compare.data.files.map((file) => (
              <li
                key={file.path}
                className="flex items-center gap-2 border-b border-line/60 px-2 py-1 last:border-b-0"
              >
                <span className="min-w-0 flex-1 truncate" title={file.path}>
                  {file.path}
                </span>
                <span className="shrink-0 text-success">+{file.gained}</span>
                <span className="shrink-0 text-danger">−{file.lost}</span>
                <span className="shrink-0 text-muted">
                  {file.base_hit}→{file.head_hit}
                </span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  );
}

/** Ranked candidate tests for a set of changed paths. */
function ImpactWorkspace({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [pathsText, setPathsText] = useState("");
  const impact = useMutation({
    mutationFn: () =>
      api.testImpact(
        repositoryId,
        pathsText
          .split(/[\r\n,]+/)
          .map((entry) => entry.trim())
          .filter(Boolean),
      ),
  });

  return (
    <div className="flex flex-col gap-3 p-3">
      <textarea
        className="input min-h-[70px] font-mono text-[11px]"
        placeholder={"src/auth.ts\nsrc/session.ts"}
        value={pathsText}
        onChange={(event) => setPathsText(event.target.value)}
      />
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          className="btn-primary"
          disabled={!pathsText.trim() || impact.isPending}
          onClick={() => impact.mutate()}
        >
          {impact.isPending ? t("impact.running") : t("impact.run")}
        </button>
        <span className="text-[10px] text-muted">{t("impact.hint")}</span>
      </div>
      {impact.isError ? <ErrorBox message={errorMessage(impact.error)} /> : null}
      {impact.data ? (
        <div className="flex flex-col gap-2">
          {impact.data.coverage_note ? (
            <p className="text-[10.5px] leading-snug text-muted">{impact.data.coverage_note}</p>
          ) : null}
          {impact.data.ranked.length === 0 ? (
            <p className="text-[11px] text-muted">{t("impact.none")}</p>
          ) : (
            <ul className="flex flex-col gap-1">
              {impact.data.ranked.map((test) => (
                <li
                  key={test.path}
                  className="flex items-center gap-2 rounded-[7px] border border-line bg-canvas/40 px-2.5 py-1.5"
                >
                  <ConfidenceBadge value={test.confidence} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-mono text-[11px] text-ink" title={test.path}>
                      {test.path}
                    </span>
                    <span className="block truncate text-[9.5px] text-muted">
                      {test.reasons.join(" · ")}
                    </span>
                  </span>
                  <span className="shrink-0 font-mono text-[11px] text-ink">{test.score}</span>
                </li>
              ))}
            </ul>
          )}
          <ul className="list-disc space-y-0.5 pl-4 text-[10px] leading-snug text-muted">
            {impact.data.limitations.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  );
}

/** Explicit, bounded test run; nothing is executed without this button. */
function TestRunner({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [executable, setExecutable] = useState("cargo");
  const [argumentText, setArgumentText] = useState("test");
  const run = useMutation({
    mutationFn: () =>
      api.runTests(
        repositoryId,
        executable.trim(),
        argumentText.trim() === "" ? [] : argumentText.trim().split(/\s+/),
      ),
  });

  return (
    <Section title={t("tests.runTitle")} subtitle={t("tests.runHint")} dense>
      <div className="flex flex-col gap-2 p-3">
        <div className="flex flex-wrap items-center gap-1.5">
          <input
            className="input h-7 w-28 font-mono text-[11px]"
            value={executable}
            onChange={(event) => setExecutable(event.target.value)}
            aria-label={t("tests.executable")}
          />
          <input
            className="input h-7 min-w-[140px] flex-1 font-mono text-[11px]"
            value={argumentText}
            onChange={(event) => setArgumentText(event.target.value)}
            aria-label={t("tests.arguments")}
          />
          <button
            type="button"
            className="btn-primary h-7 px-2 text-[11px]"
            disabled={!executable.trim() || run.isPending}
            onClick={() => run.mutate()}
          >
            {run.isPending ? t("tests.running") : t("tests.run")}
          </button>
        </div>
        <p className="truncate font-mono text-[9.5px] text-muted">
          {executable} {argumentText}
        </p>
        {run.isError ? <ErrorBox message={errorMessage(run.error)} /> : null}
        {run.data ? (
          <div className="flex flex-col gap-1">
            <div className="flex flex-wrap items-center gap-3 text-[10px] text-muted">
              <span>
                {t("tests.exitCode")}{" "}
                <span className="font-mono text-ink">{run.data.exit_code ?? "?"}</span>
              </span>
              <span className="font-mono">{run.data.duration_ms} ms</span>
              {run.data.timed_out ? <span className="text-danger">{t("tests.timedOut")}</span> : null}
              {run.data.truncated ? <span className="text-warning">{t("tests.truncated")}</span> : null}
            </div>
            <pre className="max-h-56 overflow-auto rounded-[6px] border border-line bg-canvas px-2 py-1.5 font-mono text-[10px] leading-relaxed text-muted">
              {run.data.stdout}
              {run.data.stderr ? "\n" + run.data.stderr : ""}
              {!run.data.stdout && !run.data.stderr ? t("tests.noOutput") : ""}
            </pre>
          </div>
        ) : null}
      </div>
    </Section>
  );
}

/** Historical view: test-file churn and stored coverage imports. */
function HistoryWorkspace({
  repositoryId,
  tests,
}: {
  repositoryId: number;
  tests: DiscoveredTest[];
}) {
  const { t } = useI18n();
  const imports = useQuery({
    queryKey: ["coverage-imports", repositoryId],
    queryFn: () => api.coverageImports(repositoryId),
  });
  const ordered = [...tests].sort((left, right) =>
    (right.last_committed_at ?? "").localeCompare(left.last_committed_at ?? ""),
  );

  return (
    <div className="grid gap-4 p-3 xl:grid-cols-2">
      <div>
        <p className="overline mb-1.5">{t("tests.historyFiles")}</p>
        {ordered.length === 0 ? (
          <p className="text-[11px] text-muted">–</p>
        ) : (
          <ul className="flex max-h-80 flex-col overflow-y-auto rounded-[7px] border border-line">
            {ordered.map((entry) => (
              <li
                key={entry.path}
                className="flex items-center gap-2 border-b border-line/60 px-2.5 py-1 text-[10.5px] text-muted last:border-b-0"
              >
                <span className="min-w-0 flex-1 truncate font-mono" title={entry.path}>
                  {entry.path}
                </span>
                <span className="shrink-0 font-mono">{entry.commits}</span>
                <span className="shrink-0 font-mono">
                  {entry.last_committed_at?.slice(0, 10) ?? "–"}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>
      <div>
        <p className="overline mb-1.5">{t("tests.coverageHistory")}</p>
        {imports.data && imports.data.length > 0 ? (
          <ul className="flex max-h-80 flex-col overflow-y-auto rounded-[7px] border border-line">
            {imports.data.map((entry) => (
              <li
                key={entry.id}
                className="flex items-center gap-2 border-b border-line/60 px-2.5 py-1 text-[10.5px] text-muted last:border-b-0"
              >
                <span className="shrink-0 font-mono text-ink">#{entry.id}</span>
                <span className="shrink-0">{entry.format}</span>
                <span className="min-w-0 flex-1 truncate font-mono">
                  {entry.revision?.slice(0, 7) ?? "?"}
                </span>
                <span className="shrink-0 font-mono">
                  {entry.lines_hit}/{entry.lines_total}
                </span>
                <span className="shrink-0 font-mono">{entry.imported_at.slice(0, 10)}</span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-[11px] text-muted">{t("coverage.none")}</p>
        )}
      </div>
    </div>
  );
}

/** Test Intelligence: discovered tests, their cases and their source mappings. */
export default function TestIntelligence({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [search, setSearch] = useState("");
  const [framework, setFramework] = useState("all");
  const [sort, setSort] = useState("path");
  const [selected, setSelected] = useState(0);
  const [tab, setTab] = useState<"explorer" | "graph" | "coverage" | "impact" | "history">(
    "explorer",
  );

  const query = useQuery({
    queryKey: ["test-intelligence", repositoryId],
    queryFn: () => api.testIntelligence(repositoryId),
  });

  if (query.isLoading) return <Spinner label={t("tests.loading")} />;
  if (query.isError) return <ErrorBox message={errorMessage(query.error)} />;
  const data = query.data;
  if (!data) return null;
  if (data.test_files.length === 0) {
    return <Empty title={t("tests.emptyTitle")} message={t("tests.emptyHint")} />;
  }

  const needle = search.trim().toLowerCase();
  const tests = data.test_files
    .filter(
      (entry) =>
        (framework === "all" || entry.framework === framework) &&
        (needle === "" || entry.path.toLowerCase().includes(needle)),
    )
    .sort((left, right) =>
      sort === "cases"
        ? right.cases.length - left.cases.length
        : sort === "mapped"
          ? left.mapped_sources.length - right.mapped_sources.length
          : sort === "modified"
            ? (right.last_committed_at ?? "").localeCompare(left.last_committed_at ?? "")
            : left.path.localeCompare(right.path),
    );
  const current = tests[Math.min(selected, Math.max(0, tests.length - 1))];

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center gap-x-8 gap-y-3 p-4">
          <Metric
            label={t("tests.files")}
            value={data.test_files.length}
            tone="primary"
            hint={t("tests.examined", { count: data.files_examined })}
          />
          <Metric label={t("tests.cases")} value={data.cases} tone="secondary" />
          <Metric label={t("tests.mapped")} value={data.mapped} tone="success" />
          <Metric
            label={t("tests.unmapped")}
            value={data.unmapped}
            tone={data.unmapped > 0 ? "warning" : "success"}
          />
          <div className="ml-auto flex flex-wrap items-center gap-1.5">
            <AskAssistant
              kind="test_analysis"
              question={t("assistant.askTests", {
                files: data.test_files.length,
                cases: data.cases,
              })}
            />
            {data.frameworks.map(([name, count]) => (
              <span key={name} className="chip">
                {name} · {count}
              </span>
            ))}
          </div>
        </div>
      </section>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <Tabs
          value={tab}
          onChange={setTab}
          tabs={[
            { id: "explorer", label: t("tests.tabExplorer") },
            { id: "graph", label: t("tests.tabGraph") },
            {
              id: "coverage",
              label: t("tests.tabCoverage"),
              hint: data.coverage ? "#" + data.coverage.id : undefined,
            },
            { id: "impact", label: t("tests.tabImpact") },
            { id: "history", label: t("tests.tabHistory") },
          ]}
        />
      </div>

      {tab === "explorer" ? (
      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
        <Section title={t("tests.list")} subtitle={t("tests.listHint")} dense>
          <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
            <label className="flex min-w-[160px] flex-1 items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
              <Search className="h-3.5 w-3.5 text-muted" />
              <input
                className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
                placeholder={t("tests.search")}
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            </label>
            <select
              className="input h-[30px] w-auto py-0 text-[11px]"
              value={framework}
              onChange={(event) => setFramework(event.target.value)}
              aria-label={t("tests.framework")}
            >
              <option value="all">{t("tests.all")}</option>
              {data.frameworks.map(([name]) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
            <select
              className="input h-[30px] w-auto py-0 text-[11px]"
              value={sort}
              onChange={(event) => setSort(event.target.value)}
              aria-label={t("tests.sort")}
            >
              <option value="path">{t("tests.sortPath")}</option>
              <option value="cases">{t("tests.sortCases")}</option>
              <option value="mapped">{t("tests.sortMapped")}</option>
              <option value="modified">{t("tests.sortModified")}</option>
            </select>
          </div>
          {tests.length === 0 ? (
            <p className="p-4 text-[11.5px] text-muted">{t("tests.noMatch")}</p>
          ) : (
            <ul className="max-h-[480px] overflow-y-auto">
              {tests.map((entry, index) => (
                <li key={entry.path}>
                  <button
                    type="button"
                    onClick={() => setSelected(index)}
                    className={
                      "flex w-full items-center gap-2 border-b border-line/60 px-3 py-1.5 text-left transition-colors " +
                      (index === selected
                        ? "bg-elevated text-ink"
                        : "text-muted hover:bg-elevated/40")
                    }
                  >
                    <Badge tone="external">{entry.framework}</Badge>
                    <span className="min-w-0 flex-1 truncate font-mono text-[11px]">{entry.path}</span>
                    <span className="shrink-0 font-mono text-[10px]">{entry.cases.length}</span>
                    <span
                      className={
                        "shrink-0 font-mono text-[10px] " +
                        (entry.mapped_sources.length === 0 ? "text-warning" : "text-success")
                      }
                    >
                      {entry.mapped_sources.length}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </Section>

        <div className="flex min-w-0 flex-col gap-4">
          <Inspector
            title={t("tests.inspector")}
            empty={t("tests.select")}
            kind={current ? current.framework : undefined}
            fields={
              current
                ? [
                    { label: t("tests.list"), value: <SourceLink path={current.path} /> },
                    { label: t("tests.lastModified"), value: current.last_committed_at ?? "–" },
                    { label: t("tests.commits"), value: current.commits },
                  ]
                : []
            }
            groups={
              current
                ? [
                    {
                      label: t("tests.mappings"),
                      entries: current.mapped_sources.map((source) => ({
                        label: source.path,
                        path: source.path,
                        classification: source.confidence,
                        detail: source.reason,
                      })),
                    },
                    {
                      label: t("tests.symbols"),
                      entries: current.mapped_symbols.map((entry) => ({
                        label: entry.symbol + " · " + entry.path,
                        path: entry.path,
                        line: entry.line,
                        classification: entry.confidence,
                      })),
                    },
                  ]
                : []
            }
          >
            {current && current.cases.length > 0 ? (
              <div>
                <p className="overline mb-1">{t("tests.casesTitle")}</p>
                <ul className="flex max-h-48 flex-col gap-0.5 overflow-y-auto text-[10.5px]">
                  {current.cases.map((entry, index) => (
                    <li key={index} className="flex items-center gap-2">
                      <Badge tone={entry.kind === "suite" ? "ambiguous" : "external"}>
                        {entry.kind}
                      </Badge>
                      <span
                        className="min-w-0 flex-1 truncate font-mono text-muted"
                        title={entry.name}
                      >
                        {entry.name}
                      </span>
                      <span className="shrink-0 font-mono text-[9.5px] text-muted">{entry.line}</span>
                    </li>
                  ))}
                </ul>
              </div>
            ) : null}
          </Inspector>

          <Section title={t("tests.limitations")}>
            <ul className="list-disc space-y-1 pl-4 text-[10.5px] leading-snug text-muted">
              {data.limitations.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </Section>

          <TestRunner repositoryId={repositoryId} />
        </div>
      </div>
      ) : tab === "graph" ? (
        <Section title={t("tests.graph")} subtitle={t("tests.graphHint")} dense>
          <TestGraph tests={data.test_files} />
        </Section>
      ) : tab === "coverage" ? (
        <CoverageWorkspace repositoryId={repositoryId} />
      ) : tab === "history" ? (
        <HistoryWorkspace repositoryId={repositoryId} tests={data.test_files} />
      ) : (
        <ImpactWorkspace repositoryId={repositoryId} />
      )}
    </div>
  );
}
