import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import cytoscape from "cytoscape";
import { ArrowUpRight, CheckCircle2, FileUp, Play, X } from "lucide-react";
import { api, errorMessage, type AffectedFile, type ChangeRadarView } from "../api";
import { AskAssistant, Badge, ConfidenceBadge, Empty, ErrorBox, Metric, Section, SourceLink, Spinner, Tabs } from "../components";
import { Inspector } from "../Inspector";
import { useI18n } from "../i18n";
import { useApp } from "../store";
import { tokenColor } from "../theme";

type RadarScope = "working" | "staged" | "range";
type RadarTab = "overview" | "dependencies" | "tests" | "architecture" | "history";

const SCOPE_LABEL: Record<RadarScope, string> = {
  working: "radar.working",
  staged: "radar.staged",
  range: "radar.range",
};

function groupByDepth(entries: AffectedFile[]): [number, AffectedFile[]][] {
  const grouped = new Map<number, AffectedFile[]>();
  for (const entry of entries) {
    const list = grouped.get(entry.depth) ?? [];
    list.push(entry);
    grouped.set(entry.depth, list);
  }
  return [...grouped.entries()].sort((left, right) => left[0] - right[0]);
}

/** Nodes drawn at once; the rest stay in the depth list below. */
const GRAPH_LIMIT = 250;

function shortName(path: string): string {
  const name = path.split("/").pop() ?? path;
  return name.length > 22 ? name.slice(0, 21) + "…" : name;
}

/**
 * Cytoscape view of a change: changed files are roots, affected files hang off
 * the file that reached them. A solid edge is a direct import (depth 1); a
 * dashed edge means "reached through the graph", which is what the backend
 * reports - no intermediate edge is invented.
 */
function DependencyCanvas({ data, onOpen }: { data: ChangeRadarView; onOpen: (path: string) => void }) {
  const { t } = useI18n();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const cyRef = useRef<cytoscape.Core | null>(null);
  const openRef = useRef(onOpen);
  openRef.current = onOpen;
  const [selected, setSelected] = useState<{ path: string; depth: number | null; via: string | null } | null>(
    null,
  );
  const [hidden, setHidden] = useState(0);

  useEffect(() => {
    if (!containerRef.current) return;
    const affected = data.affected.slice(0, GRAPH_LIMIT);
    setHidden(Math.max(0, data.affected.length - affected.length));
    const elements: cytoscape.ElementDefinition[] = [];
    for (const entry of data.changed) {
      elements.push({
        data: { id: "c:" + entry.path, label: shortName(entry.path), path: entry.path, kind: "changed", depth: 0 },
      });
    }
    for (const entry of affected) {
      elements.push({
        data: {
          id: "a:" + entry.path,
          label: shortName(entry.path),
          path: entry.path,
          kind: "affected",
          depth: entry.depth,
          via: entry.via,
        },
      });
      elements.push({
        data: {
          id: "e:" + entry.path,
          source: "c:" + entry.via,
          target: "a:" + entry.path,
          kind: entry.depth === 1 ? "direct" : "reached",
        },
      });
    }

    const palette = {
      primary: tokenColor("--primary"),
      warning: tokenColor("--warning"),
      muted: tokenColor("--muted"),
      line: tokenColor("--line"),
      ink: tokenColor("--ink"),
    };
    const style = [
      {
        selector: "node",
        style: {
          "background-color": palette.primary,
          label: "data(label)",
          color: palette.muted,
          "font-size": 8,
          "font-family": "Geist Mono, Consolas, monospace",
          width: 14,
          height: 14,
          "text-valign": "bottom",
          "text-margin-y": 3,
          "border-width": 1,
          "border-color": palette.line,
        },
      },
      {
        selector: 'node[kind = "changed"]',
        style: {
          "background-color": palette.warning,
          width: 22,
          height: 22,
          "font-size": 9,
          color: palette.ink,
        },
      },
      { selector: "node:selected", style: { "border-width": 2, "border-color": palette.ink } },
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
      { selector: 'edge[kind = "reached"]', style: { "line-style": "dashed", opacity: 0.35 } },
      { selector: ".dimmed", style: { opacity: 0.12 } },
    ] as cytoscape.Stylesheet[];

    const cy = cytoscape({
      container: containerRef.current,
      elements,
      style,
      layout: {
        name: "breadthfirst",
        directed: true,
        padding: 24,
        spacingFactor: 1.1,
        animate: false,
      } as cytoscape.LayoutOptions,
      wheelSensitivity: 0.2,
    });
    cy.on("tap", "node", (event) => {
      const node = event.target;
      setSelected({
        path: node.data("path"),
        depth: node.data("depth") ?? null,
        via: node.data("via") ?? null,
      });
      cy.elements().addClass("dimmed");
      node.removeClass("dimmed");
      node.connectedEdges().removeClass("dimmed");
      node.connectedEdges().connectedNodes().removeClass("dimmed");
    });
    cy.on("dbltap", "node", (event) => openRef.current(event.target.data("path")));
    cy.on("tap", (event) => {
      if (event.target !== cy) return;
      setSelected(null);
      cy.elements().removeClass("dimmed");
    });
    cyRef.current = cy;
    return () => {
      cy.destroy();
      cyRef.current = null;
    };
  }, [data]);

  return (
    <div className="flex flex-col gap-2">
      <div className="relative overflow-hidden rounded-[7px] border border-line bg-canvas">
        <div ref={containerRef} className="h-[320px] w-full" />
        <div className="absolute right-2 top-2 flex items-center gap-1">
          <button type="button" className="btn h-7 px-2 text-[10.5px]" onClick={() => cyRef.current?.fit(undefined, 30)}>
            {t("radar.graphFit")}
          </button>
          <button
            type="button"
            className="btn h-7 px-2 text-[10.5px]"
            onClick={() => {
              cyRef.current?.elements().removeClass("dimmed");
              setSelected(null);
            }}
          >
            {t("radar.graphReset")}
          </button>
        </div>
        <div className="pointer-events-none absolute bottom-2 left-2.5 flex items-center gap-3 font-mono text-[9px] text-muted">
          <span className="flex items-center gap-1">
            <span className="h-1.5 w-1.5 rounded-full" style={{ background: tokenColor("--warning") }} />
            {t("radar.changedNode")}
          </span>
          <span className="flex items-center gap-1">
            <span className="h-1.5 w-1.5 rounded-full" style={{ background: tokenColor("--primary") }} />
            {t("radar.affectedNode")}
          </span>
        </div>
      </div>
      <div className="flex items-center justify-between gap-2 text-[10px] text-muted">
        <span>{t("radar.graphHint")}</span>
        {hidden > 0 ? <span className="shrink-0">{t("radar.graphHidden", { count: hidden })}</span> : null}
      </div>
      <Inspector
        title={t("radar.inspector")}
        empty={t("radar.selectNode")}
        kind={
          selected
            ? selected.depth === null
              ? t("radar.changedNode")
              : t("radar.depthLabel", { depth: selected.depth })
            : undefined
        }
        classification={selected ? (selected.depth === null ? "DIRECT" : "PARSED") : undefined}
        fields={
          selected
            ? [
                { label: t("radar.file"), value: <SourceLink path={selected.path} /> },
                { label: t("radar.depth"), value: selected.depth ?? 0 },
                {
                  label: t("radar.reachedFrom"),
                  value: selected.via ? <SourceLink path={selected.via} /> : "–",
                },
              ]
            : []
        }
        actions={
          selected ? (
            <button
              type="button"
              className="btn h-6 px-2 text-[10px]"
              onClick={() => onOpen(selected.path)}
            >
              {t("radar.openSource")}
            </button>
          ) : undefined
        }
      />
    </div>
  );
}

/** Change Radar: run the Rust impact analysis and explore its evidence. */
export default function ChangeRadar({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const [scope, setScope] = useState<RadarScope>("working");
  const [base, setBase] = useState("");
  const [target, setTarget] = useState("");
  const [depth, setDepth] = useState(3);
  const [coveragePath, setCoveragePath] = useState("");
  const [tab, setTab] = useState<RadarTab>("overview");
  const [savedPath, setSavedPath] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [coverageOpen, setCoverageOpen] = useState(false);
  const [coverageFile, setCoverageFile] = useState("");

  const radar = useMutation({
    mutationFn: () =>
      api.changeRadar(
        repositoryId,
        scope === "range" ? base.trim() || null : null,
        scope === "range" ? target.trim() || null : null,
        scope === "staged",
        depth,
        coveragePath.trim() || null,
      ),
  });

  const data = radar.data;
  const saveInvestigation = useMutation({
    mutationFn: () =>
      api.saveInvestigation(repositoryId, {
        kind: "change",
        title: t("radar.investigationTitle", {
          classification: data?.classification ?? "",
          date: new Date().toISOString().slice(0, 16).replace("T", " "),
        }),
        description: "",
        revision: data?.target ?? data?.base ?? null,
        run_id: null,
        payload_version: 1,
        payload_json: JSON.stringify({ view: data }),
        evidence: (data?.changed ?? []).slice(0, 50).map((entry) => ({
          evidence_type: "file",
          path: entry.path,
          start_line: null,
          end_line: null,
          symbol: null,
          commit_sha: null,
          relationship: null,
          classification: entry.indexed ? "PARSED" : "UNKNOWN",
          label: entry.change_type,
        })),
      }),
  });
  const changedPaths = data?.changed.map((entry) => entry.path) ?? [];
  const history = useQuery({
    queryKey: ["change-history", repositoryId, changedPaths.join("|")],
    queryFn: () => api.changeHistory(repositoryId, changedPaths, 50),
    enabled: tab === "history" && changedPaths.length > 0,
  });
  const coverageImport = useMutation({
    mutationFn: (path: string) => api.importCoverage(repositoryId, path),
  });
  const tone =
    data?.classification === "critical"
      ? "text-danger"
      : data?.classification === "high"
        ? "text-warning"
        : data?.classification === "moderate"
          ? "text-primary"
          : "text-success";

  function open(path: string) {
    if (!path) return;
    selectFile(path);
    setView("explorer");
  }

  const saveMarkdown = useMutation({
    mutationFn: async () => {
      if (!data) throw new Error("no report");
      const markdown = await api.renderChangeReport(data);
      return api.saveTextFile(
        "change-radar-" + new Date().toISOString().slice(0, 10) + ".md",
        markdown,
      );
    },
    onSuccess: (path) => setSavedPath(path),
  });

  async function saveReport() {
    if (!data) return;
    setSaveError(null);
    setSavedPath(null);
    try {
      const path = await api.saveTextFile(
        "change-radar-" + new Date().toISOString().slice(0, 10) + ".json",
        JSON.stringify(data, null, 2),
      );
      setSavedPath(path);
    } catch (error) {
      setSaveError(errorMessage(error));
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-end gap-2 p-4">
          <div>
            <span className="label">{t("radar.source")}</span>
            <div className="segmented">
              {(["working", "staged", "range"] as RadarScope[]).map((option) => (
                <button
                  key={option}
                  type="button"
                  className={"segmented-item " + (scope === option ? "segmented-item-active" : "")}
                  onClick={() => setScope(option)}
                >
                  {t(SCOPE_LABEL[option])}
                </button>
              ))}
            </div>
          </div>
          {scope === "range" ? (
            <>
              <label className="min-w-[130px] flex-1">
                <span className="label">{t("radar.base")}</span>
                <input
                  className="input font-mono text-[11.5px]"
                  placeholder="HEAD~5"
                  value={base}
                  onChange={(event) => setBase(event.target.value)}
                />
              </label>
              <label className="min-w-[130px] flex-1">
                <span className="label">{t("radar.target")}</span>
                <input
                  className="input font-mono text-[11.5px]"
                  placeholder="HEAD"
                  value={target}
                  onChange={(event) => setTarget(event.target.value)}
                />
              </label>
            </>
          ) : null}
          <label>
            <span className="label">{t("radar.depth")}</span>
            <input
              className="input w-20"
              type="number"
              min={1}
              max={8}
              value={depth}
              onChange={(event) =>
                setDepth(Math.min(8, Math.max(1, Number(event.target.value) || 1)))
              }
            />
          </label>
          <label className="min-w-[180px] flex-1">
            <span className="label">{t("radar.coverage")}</span>
            <input
              className="input font-mono text-[11px]"
              placeholder="coverage.lcov"
              value={coveragePath}
              onChange={(event) => setCoveragePath(event.target.value)}
            />
          </label>
          <button
            type="button"
            className="btn h-[34px] px-2"
            title={t("radar.coverageDialog")}
            aria-label={t("radar.coverageDialog")}
            onClick={() => setCoverageOpen(true)}
          >
            <FileUp className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            className="btn-primary"
            onClick={() => radar.mutate()}
            disabled={radar.isPending || (scope === "range" && (!base.trim() || !target.trim()))}
          >
            <Play className="h-3.5 w-3.5" /> {radar.isPending ? t("radar.running") : t("radar.run")}
          </button>
        </div>
        <p className="border-t border-line px-4 py-1.5 text-[10.5px] leading-snug text-muted">
          {t("radar.hint")}
        </p>
      </section>

      {radar.isPending ? <Spinner label={t("radar.running")} /> : null}
      {radar.isError ? <ErrorBox message={errorMessage(radar.error)} /> : null}
      {!data && !radar.isPending && !radar.isError ? (
        <Empty title={t("radar.emptyTitle")} message={t("radar.emptyHint")} />
      ) : null}

      {data ? (
        <>
          <section className="panel">
            <div className="flex flex-wrap items-center gap-x-8 gap-y-3 p-4">
              <div className="min-w-[140px] border-line md:border-r md:pr-8">
                <span className="eyebrow">{t("radar.impact")}</span>
                <p className={"mt-1 text-[22px] font-semibold capitalize leading-none " + tone}>
                  {data.classification}
                </p>
                <p className="mt-1 text-[10.5px] text-muted">{t("radar.impactHint")}</p>
              </div>
              <Metric label={t("radar.direct")} value={data.direct} tone="primary" />
              <Metric label={t("radar.indirect")} value={data.indirect} tone="secondary" />
              <Metric label={t("radar.totalAffected")} value={data.affected_total} tone="warning" />
              <Metric
                label={t("radar.cycles")}
                value={data.cycles}
                tone={data.cycles > 0 ? "danger" : undefined}
              />
              <Metric label={t("radar.maxDepth")} value={data.max_depth} />
              <div className="ml-auto flex flex-col items-end gap-1">
                <AskAssistant
                  kind="change"
                  subject={data.changed[0]?.path ?? null}
                  question={t("assistant.askChange", {
                    files: data.changed.length,
                    affected: data.affected_total,
                  })}
                />
                <button
                  type="button"
                  className="btn h-7 px-2 text-[11px]"
                  disabled={saveInvestigation.isPending}
                  onClick={() => saveInvestigation.mutate()}
                >
                  {saveInvestigation.isPending
                    ? t("radar.savingInvestigation")
                    : t("radar.saveInvestigation")}
                </button>
                <button
                  type="button"
                  className="btn h-7 px-2 text-[11px]"
                  onClick={() => void saveReport()}
                >
                  {t("radar.saveJson")}
                </button>
                <button
                  type="button"
                  className="btn h-7 px-2 text-[11px]"
                  disabled={saveMarkdown.isPending}
                  onClick={() => saveMarkdown.mutate()}
                >
                  {saveMarkdown.isPending ? t("radar.saving") : t("radar.saveMarkdown")}
                </button>
                {saveInvestigation.isSuccess ? (
                  <span className="max-w-[200px] truncate text-[9.5px] text-success">
                    {t("radar.investigationSaved")}
                  </span>
                ) : null}
                {saveInvestigation.isError ? (
                  <span
                    className="max-w-[200px] truncate text-[9.5px] text-danger"
                    title={errorMessage(saveInvestigation.error)}
                  >
                    {errorMessage(saveInvestigation.error)}
                  </span>
                ) : null}
                {savedPath ? (
                  <span
                    className="max-w-[220px] truncate font-mono text-[9.5px] text-success"
                    title={savedPath}
                  >
                    {t("radar.saved")} {savedPath}
                  </span>
                ) : null}
                {saveError ? (
                  <span
                    className="max-w-[220px] truncate text-[9.5px] text-danger"
                    title={saveError}
                  >
                    {saveError}
                  </span>
                ) : null}
              </div>
            </div>
          </section>

          <Section
            title={t("radar.report")}
            subtitle={t("radar.reportHint", { files: data.changed.length, tests: data.tests.length })}
            dense
            action={
              <Tabs
                value={tab}
                onChange={setTab}
                tabs={[
                  { id: "overview", label: t("radar.tabOverview") },
                  { id: "dependencies", label: t("radar.tabDependencies"), hint: data.affected_total },
                  { id: "tests", label: t("radar.tabTests"), hint: data.tests.length },
                  { id: "architecture", label: t("radar.tabArchitecture"), hint: data.violations.length },
                  {
                    id: "history",
                    label: t("radar.tabHistory"),
                    hint: history.data?.commits.length,
                  },
                ]}
              />
            }
          >
            {tab === "overview" ? (
              <div className="flex flex-col gap-4 p-3">
                <div>
                  <p className="overline mb-1.5">{t("radar.factors")}</p>
                  <ul className="grid gap-1.5 sm:grid-cols-2">
                    {data.factors.map((factor) => (
                      <li
                        key={factor.id}
                        className="rounded-[7px] border border-line bg-canvas/40 px-2.5 py-1.5"
                      >
                        <div className="flex items-baseline justify-between gap-2">
                          <span className="text-[11.5px] text-ink">{factor.label}</span>
                          <span className="font-mono text-[12px] tabular-nums text-ink">
                            {factor.value}
                          </span>
                        </div>
                        <p className="text-[10px] leading-snug text-muted">{factor.detail}</p>
                      </li>
                    ))}
                  </ul>
                </div>

                <div>
                  <p className="overline mb-1.5">{t("radar.changedFiles")}</p>
                  <div className="max-h-64 overflow-auto rounded-[7px] border border-line">
                    <table className="w-full min-w-[560px] text-left">
                      <thead className="sticky top-0 bg-card">
                        <tr className="border-b border-line text-[10px] uppercase tracking-[0.09em] text-muted">
                          <th className="px-2.5 py-1.5 font-medium">{t("radar.change")}</th>
                          <th className="px-2.5 py-1.5 font-medium">{t("radar.file")}</th>
                          <th className="px-2.5 py-1.5 font-medium">{t("radar.indexed")}</th>
                          <th className="px-2.5 py-1.5 text-right font-medium">{t("radar.direct")}</th>
                          <th className="px-2.5 py-1.5 text-right font-medium">{t("radar.totalAffected")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {data.changed.map((entry) => (
                          <tr
                            key={entry.path}
                            className="table-row cursor-pointer"
                            onClick={() => open(entry.path)}
                            title={t("radar.openSource")}
                          >
                            <td className="px-2.5 py-1.5">
                              <Badge
                                tone={
                                  entry.change_type === "added"
                                    ? "resolved"
                                    : entry.change_type === "deleted"
                                      ? "error"
                                      : "warning"
                                }
                              >
                                {entry.change_type}
                              </Badge>
                            </td>
                            <td className="max-w-[320px] truncate px-2.5 py-1.5 font-mono text-[11px]">
                              {entry.path}
                            </td>
                            <td className="px-2.5 py-1.5 text-[10.5px] text-muted">
                              {entry.indexed ? t("radar.indexedYes") : t("radar.indexedNo")}
                            </td>
                            <td className="px-2.5 py-1.5 text-right font-mono text-[11px] tabular-nums">
                              {entry.direct}
                            </td>
                            <td className="px-2.5 py-1.5 text-right font-mono text-[11px] tabular-nums">
                              {entry.total}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>

                <div>
                  <p className="overline mb-1">{t("radar.limitations")}</p>
                  <ul className="list-disc space-y-0.5 pl-4 text-[11px] leading-snug text-muted">
                    {data.limitations.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </div>
              </div>
            ) : tab === "dependencies" ? (
              <div className="flex flex-col gap-3 p-3">
                <DependencyCanvas data={data} onOpen={open} />
                {data.affected.length === 0 ? (
                  <p className="text-[11.5px] text-muted">{t("radar.noAffected")}</p>
                ) : (
                  groupByDepth(data.affected).map(([level, entries]) => (
                    <div key={level}>
                      <div className="mb-1 flex items-center gap-2">
                        <span className="flex h-5 w-5 items-center justify-center rounded-full border border-line bg-elevated font-mono text-[10px] text-ink">
                          {level}
                        </span>
                        <span className="text-[11px] text-muted">
                          {t("radar.depthLabel", { depth: level })}
                        </span>
                        <span className="font-mono text-[10px] text-muted/70">{entries.length}</span>
                      </div>
                      <ul className="flex flex-col gap-0.5 border-l border-line pl-3">
                        {entries.map((entry) => (
                          <li key={entry.path}>
                            <button
                              type="button"
                              className="group flex w-full items-center gap-2 rounded-[6px] px-2 py-1 text-left font-mono text-[11px] text-muted transition-colors hover:bg-elevated/50 hover:text-ink"
                              onClick={() => open(entry.path)}
                              title={entry.path}
                            >
                              <span className="truncate">{entry.path}</span>
                              <span className="ml-auto shrink-0 text-[9.5px] text-muted/70">
                                {t("radar.via", { path: entry.via })}
                              </span>
                              <ArrowUpRight className="h-3 w-3 shrink-0 opacity-0 transition-opacity group-hover:opacity-100" />
                            </button>
                          </li>
                        ))}
                      </ul>
                    </div>
                  ))
                )}
              </div>
            ) : tab === "tests" ? (
              <div className="flex flex-col gap-4 p-3">
                {data.coverage ? (
                  <div className="flex flex-col gap-2 border-b border-line pb-3">
                    <div className="flex flex-wrap items-center gap-x-8 gap-y-2">
                      <Metric
                        label={t("radar.coverageRate")}
                        value={(data.coverage.rate * 100).toFixed(1) + "%"}
                        tone="success"
                        hint={data.coverage.format}
                      />
                      <Metric
                        label={t("radar.coverageLines")}
                        value={data.coverage.lines_hit + "/" + data.coverage.lines_total}
                        hint={t("radar.coverageFiles", { count: data.coverage.files })}
                      />
                      <Metric
                        label={t("radar.changedMissed")}
                        value={data.coverage.changed_missed}
                        tone={data.coverage.changed_missed > 0 ? "warning" : "success"}
                      />
                      <Metric
                        label={t("radar.coverageRemapped")}
                        value={data.coverage.remapped}
                        tone="primary"
                      />
                    </div>
                    {data.coverage.ambiguous.length > 0 ? (
                      <div>
                        <p className="overline mb-1 text-warning">{t("radar.coverageAmbiguous")}</p>
                        <ul className="flex max-h-24 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
                          {data.coverage.ambiguous.map((path) => (
                            <li key={path} className="truncate" title={path}>
                              {path}
                            </li>
                          ))}
                        </ul>
                      </div>
                    ) : null}
                    {data.coverage.unmatched.length > 0 ? (
                      <div>
                        <p className="overline mb-1">{t("radar.coverageUnmatched")}</p>
                        <ul className="flex max-h-24 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
                          {data.coverage.unmatched.map((path) => (
                            <li key={path} className="truncate" title={path}>
                              {path}
                            </li>
                          ))}
                        </ul>
                      </div>
                    ) : null}
                  </div>
                ) : null}
                {data.tests.length === 0 ? (
                  <p className="text-[11.5px] text-muted">{t("radar.noTests")}</p>
                ) : (
                  <ul className="flex flex-col gap-1">
                    {data.tests.map((test) => (
                      <li key={test.path}>
                        <button
                          type="button"
                          className="flex w-full items-center gap-2 rounded-[7px] border border-line bg-canvas/40 px-2.5 py-1.5 text-left transition-colors hover:bg-elevated/40"
                          onClick={() => open(test.path)}
                        >
                          <ConfidenceBadge value={test.confidence} />
                          <span className="min-w-0 flex-1">
                            <span className="block truncate font-mono text-[11px] text-ink">
                              {test.path}
                            </span>
                            <span className="block truncate text-[10px] text-muted">
                              {test.reason}
                            </span>
                          </span>
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                <p className="text-[10.5px] leading-snug text-muted">{t("radar.testCaveat")}</p>
              </div>
            ) : tab === "history" ? (
              <div className="flex flex-col gap-4 p-3">
                {history.isLoading ? (
                  <Spinner label={t("radar.historyLoading")} />
                ) : history.isError ? (
                  <ErrorBox message={errorMessage(history.error)} />
                ) : history.data ? (
                  <>
                    <div>
                      <p className="overline mb-1.5">{t("radar.historyFiles")}</p>
                      <div className="grid gap-1.5 sm:grid-cols-2">
                        {history.data.paths.map((entry) => (
                          <div
                            key={entry.path}
                            className="min-w-0 rounded-[7px] border border-line bg-canvas/40 p-2.5"
                          >
                            <button
                              type="button"
                              className="block w-full truncate text-left font-mono text-[11px] text-ink hover:text-primary"
                              title={entry.path}
                              onClick={() => open(entry.path)}
                            >
                              {entry.path}
                            </button>
                            <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[10px] text-muted">
                              <span>{t("radar.historyCommitsCount", { count: entry.commits })}</span>
                              <span className="text-success">+{entry.insertions}</span>
                              <span className="text-danger">−{entry.deletions}</span>
                              {entry.last_committed_at ? (
                                <span className="font-mono">{entry.last_committed_at.slice(0, 10)}</span>
                              ) : null}
                            </div>
                            {entry.contributors.length > 0 ? (
                              <div className="mt-1.5 flex flex-col gap-1">
                                {entry.contributors.slice(0, 3).map((share) => (
                                  <div
                                    key={share.author}
                                    className="flex items-center gap-2 text-[10px] text-muted"
                                  >
                                    <span className="min-w-0 flex-1 truncate">{share.author}</span>
                                    <span className="shrink-0 font-mono">
                                      {Math.round(share.share * 100)}%
                                    </span>
                                    <span className="h-1 w-16 shrink-0 overflow-hidden rounded-full bg-line">
                                      <span
                                        className="block h-full rounded-full bg-primary"
                                        style={{ width: share.share * 100 + "%" }}
                                      />
                                    </span>
                                  </div>
                                ))}
                              </div>
                            ) : null}
                          </div>
                        ))}
                      </div>
                    </div>

                    <div>
                      <p className="overline mb-1.5">{t("radar.historyCommitsTitle")}</p>
                      <ul className="flex max-h-64 flex-col overflow-y-auto rounded-[7px] border border-line">
                        {history.data.commits.map((commit) => (
                          <li
                            key={commit.sha}
                            className="flex items-center gap-2 border-b border-line/60 px-2.5 py-1 last:border-b-0"
                          >
                            <span className="shrink-0 font-mono text-[10px] text-primary">
                              {commit.sha.slice(0, 8)}
                            </span>
                            <span className="min-w-0 flex-1 truncate text-[11px]">{commit.summary}</span>
                            <span className="max-w-[120px] shrink-0 truncate text-[10px] text-muted">
                              {commit.author}
                            </span>
                            <span className="shrink-0 font-mono text-[10px] text-muted">
                              {commit.committed_at.slice(0, 10)}
                            </span>
                          </li>
                        ))}
                      </ul>
                    </div>

                    {history.data.co_changes.length > 0 ? (
                      <div>
                        <p className="overline mb-1.5">{t("radar.historyCoChanges")}</p>
                        <ul className="flex flex-col gap-1">
                          {history.data.co_changes.slice(0, 12).map((pair) => (
                            <li
                              key={pair.left + pair.right}
                              className="flex min-w-0 items-center gap-2 text-[10.5px] text-muted"
                            >
                              <span className="truncate font-mono">{pair.left}</span>
                              <span className="shrink-0">+</span>
                              <span className="truncate font-mono">{pair.right}</span>
                              <span className="ml-auto shrink-0 font-mono">{pair.commits}x</span>
                            </li>
                          ))}
                        </ul>
                      </div>
                    ) : null}

                    <ul className="list-disc space-y-0.5 pl-4 text-[10.5px] leading-snug text-muted">
                      {history.data.limitations.map((item) => (
                        <li key={item}>{item}</li>
                      ))}
                    </ul>
                  </>
                ) : (
                  <p className="text-[11.5px] text-muted">{t("radar.historyNoData")}</p>
                )}
              </div>
            ) : (
              <div className="flex flex-col gap-2 p-3">
                {data.violations.length === 0 ? (
                  <p className="flex items-start gap-2 text-[11.5px] text-muted">
                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-success" />
                    {t("radar.noViolations")}
                  </p>
                ) : (
                  data.violations.map((violation, index) => (
                    <div
                      key={violation.rule_id + index}
                      className="rounded-[7px] border border-line bg-canvas/40 p-2.5"
                    >
                      <div className="flex flex-wrap items-center gap-2">
                        <Badge tone={violation.severity}>{violation.severity}</Badge>
                        <span className="text-[11.5px] font-medium text-ink">
                          {violation.rule_name}
                        </span>
                        <span className="font-mono text-[9.5px] text-muted">
                          {violation.rule_kind}
                        </span>
                      </div>
                      <p className="mt-1 text-[11px] leading-snug text-muted">{violation.message}</p>
                      {violation.path.length > 0 ? (
                        <p className="mt-1 break-all font-mono text-[10px] text-muted/80">
                          {violation.path.join(" → ")}
                        </p>
                      ) : null}
                      <button
                        type="button"
                        className="mt-1 text-[10.5px] text-primary hover:underline"
                        onClick={() => open(violation.source)}
                      >
                        {t("radar.openSource")}
                      </button>
                    </div>
                  ))
                )}
              </div>
            )}
          </Section>
        </>
      ) : null}

      {coverageOpen ? (
        <div
          className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 px-4 pt-[12vh] animate-fade-in"
          onMouseDown={() => setCoverageOpen(false)}
        >
          <div
            className="w-full max-w-lg overflow-hidden rounded-[9px] border border-line bg-card animate-fade-up"
            onMouseDown={(event) => event.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-line px-3 py-2">
              <span className="text-[12.5px] font-medium">{t("radar.coverageDialog")}</span>
              <button
                type="button"
                className="btn-ghost h-7 w-7"
                aria-label={t("radar.close")}
                onClick={() => setCoverageOpen(false)}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
            <div className="flex flex-col gap-2 p-3">
              <div className="flex items-center gap-2">
                <input
                  className="input font-mono text-[11px]"
                  placeholder="coverage.lcov or coverage.xml"
                  value={coverageFile}
                  onChange={(event) => setCoverageFile(event.target.value)}
                />
                <button
                  type="button"
                  className="btn shrink-0"
                  disabled={!coverageFile.trim() || coverageImport.isPending}
                  onClick={() => coverageImport.mutate(coverageFile.trim())}
                >
                  {coverageImport.isPending ? t("radar.importing") : t("radar.import")}
                </button>
              </div>

              {coverageImport.isError ? (
                <ErrorBox message={errorMessage(coverageImport.error)} />
              ) : null}

              {coverageImport.data ? (
                <div className="flex flex-col gap-2">
                  <div className="flex flex-wrap gap-x-6 gap-y-2">
                    <Metric
                      label={t("radar.coverageRate")}
                      value={
                        (
                          (coverageImport.data.lines_hit /
                            Math.max(1, coverageImport.data.lines_total)) *
                          100
                        ).toFixed(1) + "%"
                      }
                      tone="success"
                    />
                    <Metric
                      label={t("radar.coverageLines")}
                      value={coverageImport.data.lines_hit + "/" + coverageImport.data.lines_total}
                      hint={t("radar.coverageFiles", { count: coverageImport.data.files.length })}
                    />
                    <Metric
                      label={t("radar.coverageRemapped")}
                      value={coverageImport.data.remapped}
                      tone="primary"
                    />
                  </div>
                  {coverageImport.data.ambiguous.length > 0 ? (
                    <div>
                      <p className="overline mb-1 text-warning">{t("radar.coverageAmbiguous")}</p>
                      <ul className="flex max-h-24 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
                        {coverageImport.data.ambiguous.map((path) => (
                          <li key={path} className="truncate" title={path}>
                            {path}
                          </li>
                        ))}
                      </ul>
                    </div>
                  ) : null}
                  {coverageImport.data.unmatched.length > 0 ? (
                    <div>
                      <p className="overline mb-1">{t("radar.coverageUnmatched")}</p>
                      <ul className="flex max-h-24 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
                        {coverageImport.data.unmatched.map((path) => (
                          <li key={path} className="truncate" title={path}>
                            {path}
                          </li>
                        ))}
                      </ul>
                    </div>
                  ) : null}
                  <button
                    type="button"
                    className="btn self-start"
                    onClick={() => {
                      setCoveragePath(coverageFile.trim());
                      setCoverageOpen(false);
                    }}
                  >
                    {t("radar.useCoverage")}
                  </button>
                </div>
              ) : null}

              <p className="text-[10px] leading-snug text-muted">{t("radar.coverageDialogHint")}</p>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
