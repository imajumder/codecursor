import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import cytoscape from "cytoscape";
import { Search } from "lucide-react";
import {
  api,
  errorMessage,
  type RuntimeGraphEdge,
  type RuntimeGraphFilter,
  type RuntimeGraphNode,
} from "../api";
import { AskAssistant, Badge, Empty, ErrorBox, Metric, Section, SourceLink, Spinner } from "../components";
import { Inspector } from "../Inspector";
import { useI18n } from "../i18n";
import { tokenColor } from "../theme";

type Mode = "static" | "observed" | "combined";

const MODE_LABEL: Record<Mode, string> = {
  static: "graph.static",
  observed: "graph.observed",
  combined: "graph.combined",
};

const LEGEND: { className: string; key: string }[] = [
  { className: "border-success border-solid", key: "graph.legendBoth" },
  { className: "border-primary border-dashed", key: "graph.legendObserved" },
  { className: "border-muted border-solid", key: "graph.legendStatic" },
  { className: "border-warning border-dotted", key: "graph.legendService" },
];

function formatTime(ns: number): string {
  const date = new Date(ns / 1_000_000);
  return Number.isNaN(date.getTime()) ? String(ns) : date.toLocaleString();
}

/** Static vs observed execution evidence on one bounded canvas. */
export default function ExecutionGraph({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [datasetId, setDatasetId] = useState<number | null>(null);
  const [mode, setMode] = useState<Mode>("combined");
  const [service, setService] = useState("");
  const [minObservations, setMinObservations] = useState(0);
  const [resolvedOnly, setResolvedOnly] = useState(false);
  const [edgeLimit, setEdgeLimit] = useState(300);
  const [search, setSearch] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [focus, setFocus] = useState<string | null>(null);
  const [selection, setSelection] = useState<
    { kind: "node"; value: RuntimeGraphNode } | { kind: "edge"; value: RuntimeGraphEdge } | null
  >(null);
  const graphRef = useRef<HTMLDivElement | null>(null);
  const cyRef = useRef<cytoscape.Core | null>(null);

  const datasets = useQuery({
    queryKey: ["runtime-datasets", repositoryId],
    queryFn: () => api.runtimeDatasets(repositoryId),
  });
  const activeDataset = datasetId ?? datasets.data?.[0]?.id ?? null;
  const services = useQuery({
    queryKey: ["runtime-services", activeDataset],
    queryFn: () => api.runtimeTraceServices(activeDataset!),
    enabled: activeDataset !== null,
  });

  const nanos = (value: string): number | null => {
    const parsed = Date.parse(value);
    return Number.isNaN(parsed) ? null : parsed * 1_000_000;
  };
  const filter: RuntimeGraphFilter = {
    service: service || null,
    min_observations: minObservations,
    start_after: nanos(from),
    start_before: nanos(to),
    include_static: mode !== "observed",
    include_observed: mode !== "static",
    include_service: mode !== "static",
    resolved_only: resolvedOnly,
    focus,
    edge_limit: edgeLimit,
  };
  const graph = useQuery({
    queryKey: ["runtime-graph", repositoryId, activeDataset, filter],
    queryFn: () => api.queryRuntimeGraph(repositoryId, activeDataset!, filter),
    enabled: activeDataset !== null,
  });
  const data = graph.data;

  useEffect(() => {
    if (!graphRef.current || !data) return;
    const elements: cytoscape.ElementDefinition[] = [];
    const ids = new Set(data.nodes.map((node) => node.id));
    for (const node of data.nodes) {
      elements.push({
        data: {
          id: node.id,
          label: node.label,
          kind: node.kind,
          mapped: node.mapped ? "yes" : "no",
        },
      });
    }
    for (const edge of data.edges) {
      if (!ids.has(edge.source) || !ids.has(edge.target)) continue;
      elements.push({
        data: {
          id: edge.id,
          source: edge.source,
          target: edge.target,
          kind: edge.kind,
          observations: edge.observations,
        },
      });
    }
    const palette = {
      primary: tokenColor("--primary"),
      success: tokenColor("--success"),
      warning: tokenColor("--warning"),
      muted: tokenColor("--muted"),
      line: tokenColor("--line"),
      ink: tokenColor("--ink"),
      danger: tokenColor("--danger"),
    };
    const cy = cytoscape({
      container: graphRef.current,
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
            "background-color": palette.primary,
            width: 16,
            height: 16,
            "border-width": 1,
            "border-color": palette.line,
          },
        },
        {
          selector: 'node[kind = "service"]',
          style: {
            shape: "hexagon",
            "background-color": palette.warning,
            width: 26,
            height: 26,
            "font-size": 9,
            color: palette.ink,
          },
        },
        { selector: 'node[kind = "file"]', style: { shape: "round-rectangle" } },
        {
          selector: 'node[kind = "service"][mapped = "no"]',
          style: { "border-width": 2, "border-color": palette.warning },
        },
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
          selector: 'edge[kind = "both"]',
          style: {
            "line-color": palette.success,
            "target-arrow-color": palette.success,
            width: 2,
            opacity: 1,
          },
        },
        {
          selector: 'edge[kind = "observed"]',
          style: {
            "line-color": palette.primary,
            "target-arrow-color": palette.primary,
            "line-style": "dashed",
            opacity: 0.9,
          },
        },
        {
          selector: 'edge[kind = "static"]',
          style: {
            "line-color": palette.muted,
            "target-arrow-color": palette.muted,
            opacity: 0.5,
          },
        },
        {
          selector: 'edge[kind = "service"]',
          style: {
            "line-color": palette.warning,
            "target-arrow-color": palette.warning,
            "line-style": "dotted",
            opacity: 0.8,
          },
        },
        { selector: ".dimmed", style: { opacity: 0.1 } },
        {
          selector: ":selected",
          style: { "border-width": 2, "border-color": palette.ink },
        },
      ] as cytoscape.Stylesheet[],
      layout: {
        name: "cose",
        animate: false,
        padding: 30,
        nodeRepulsion: 9000,
        idealEdgeLength: 80,
        numIter: 400,
      } as cytoscape.LayoutOptions,
      wheelSensitivity: 0.2,
    });
    cy.on("tap", "node", (event) => {
      const node = event.target;
      const found = data.nodes.find((entry) => entry.id === node.id());
      if (found) setSelection({ kind: "node", value: found });
      cy.elements().addClass("dimmed");
      node.removeClass("dimmed");
      node.connectedEdges().removeClass("dimmed");
      node.connectedEdges().connectedNodes().removeClass("dimmed");
    });
    cy.on("tap", "edge", (event) => {
      const edge = event.target;
      const found = data.edges.find((entry) => entry.id === edge.id());
      if (found) setSelection({ kind: "edge", value: found });
    });
    cy.on("tap", (event) => {
      if (event.target !== cy) return;
      setSelection(null);
      cy.elements().removeClass("dimmed");
    });
    cyRef.current = cy;
    return () => {
      cy.destroy();
      cyRef.current = null;
    };
  }, [data]);

  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    if (!search.trim()) {
      cy.elements().removeClass("dimmed");
      return;
    }
    const needle = search.trim().toLowerCase();
    cy.elements().addClass("dimmed");
    cy.nodes()
      .filter((node) => String(node.data("label")).toLowerCase().includes(needle))
      .removeClass("dimmed");
  }, [search, data]);

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-end gap-2 p-4">
          <label>
            <span className="label">{t("graph.dataset")}</span>
            <select
              className="input w-52"
              value={activeDataset ?? ""}
              onChange={(event) => setDatasetId(Number(event.target.value))}
            >
              {(datasets.data ?? []).map((entry) => (
                <option key={entry.id} value={entry.id}>
                  #{entry.id} {entry.name}
                </option>
              ))}
            </select>
          </label>
          <div>
            <span className="label">{t("graph.mode")}</span>
            <div className="segmented">
              {(["static", "observed", "combined"] as Mode[]).map((option) => (
                <button
                  key={option}
                  type="button"
                  className={"segmented-item " + (mode === option ? "segmented-item-active" : "")}
                  onClick={() => setMode(option)}
                >
                  {t(MODE_LABEL[option])}
                </button>
              ))}
            </div>
          </div>
          <label className="min-w-[140px] flex-1">
            <span className="label">{t("graph.service")}</span>
            <select className="input" value={service} onChange={(event) => setService(event.target.value)}>
              <option value="">{t("graph.allServices")}</option>
              {(services.data ?? []).map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="label">{t("graph.minObservations")}</span>
            <input
              className="input w-20"
              type="number"
              min={0}
              value={minObservations}
              onChange={(event) => setMinObservations(Math.max(0, Number(event.target.value) || 0))}
            />
          </label>
          <label className="flex items-center gap-1.5 pb-2 text-[11px] text-muted">
            <input
              type="checkbox"
              checked={resolvedOnly}
              onChange={(event) => setResolvedOnly(event.target.checked)}
            />
            {t("graph.resolvedOnly")}
          </label>
          <button
            type="button"
            className="btn"
            disabled={edgeLimit >= 1500}
            onClick={() => setEdgeLimit(Math.min(1500, edgeLimit + 300))}
          >
            {t("graph.expand", { limit: edgeLimit })}
          </button>
          <label>
            <span className="label">{t("graph.from")}</span>
            <input
              className="input w-44 text-[10.5px]"
              type="datetime-local"
              value={from}
              onChange={(event) => setFrom(event.target.value)}
            />
          </label>
          <label>
            <span className="label">{t("graph.to")}</span>
            <input
              className="input w-44 text-[10.5px]"
              type="datetime-local"
              value={to}
              onChange={(event) => setTo(event.target.value)}
            />
          </label>
          {focus ? (
            <button type="button" className="btn" onClick={() => setFocus(null)}>
              {t("graph.showAll")}
              <span className="max-w-[140px] truncate font-mono text-[10px] text-muted">{focus}</span>
            </button>
          ) : null}
        </div>
        <div className="flex flex-wrap items-center gap-4 border-t border-line px-4 py-1.5">
          {LEGEND.map((item) => (
            <span key={item.key} className="flex items-center gap-1.5 text-[10px] text-muted">
              <span className={"h-0 w-5 border-t-2 " + item.className} />
              {t(item.key)}
            </span>
          ))}
        </div>
      </section>

      {datasets.data && datasets.data.length === 0 ? (
        <Empty title={t("graph.noDataset")} message={t("runtime.emptyHint")} />
      ) : null}
      {graph.isLoading ? <Spinner label={t("graph.loading")} /> : null}
      {graph.isError ? <ErrorBox message={errorMessage(graph.error)} /> : null}

      {data ? (
        <>
          <section className="panel">
            <div className="flex flex-wrap items-center gap-x-8 gap-y-2 p-4">
              <Metric label={t("graph.both")} value={data.summary.both} tone="success" />
              <Metric label={t("graph.observedOnly")} value={data.summary.observed_only} tone="primary" />
              <Metric label={t("graph.staticOnly")} value={data.summary.static_only} />
              <Metric
                label={t("graph.unresolved")}
                value={data.summary.unresolved}
                tone={data.summary.unresolved > 0 ? "warning" : undefined}
              />
              {data.window_start !== null && data.window_end !== null ? (
                <span className="font-mono text-[10px] text-muted">
                  {formatTime(data.window_start)} → {formatTime(data.window_end)}
                </span>
              ) : null}
              {data.truncated ? <Badge tone="warning">{t("graph.truncated")}</Badge> : null}
            </div>
          </section>

          <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
            <Section title={t("graph.canvas")} subtitle={t("graph.canvasHint")} dense>
              <div className="flex items-center gap-1.5 border-b border-line px-3 py-1.5">
                <Search className="h-3.5 w-3.5 shrink-0 text-muted" />
                <input
                  className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
                  placeholder={t("graph.search")}
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                />
                <button
                  type="button"
                  className="btn h-6 shrink-0 px-2 text-[10px]"
                  onClick={() => cyRef.current?.fit(undefined, 30)}
                >
                  {t("graph.fit")}
                </button>
                <button
                  type="button"
                  className="btn h-6 shrink-0 px-2 text-[10px]"
                  onClick={() => {
                    cyRef.current?.elements().removeClass("dimmed");
                    setSelection(null);
                  }}
                >
                  {t("graph.reset")}
                </button>
              </div>
              {data.nodes.length === 0 ? (
                <p className="px-4 py-6 text-[11.5px] text-muted">{t("graph.empty")}</p>
              ) : (
                <div ref={graphRef} className="h-[460px] w-full bg-canvas" />
              )}
              <div className="border-t border-line px-3 py-2">
                <ul className="list-disc space-y-0.5 pl-4 text-[10px] leading-snug text-muted">
                  {data.limitations.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>
            </Section>

            <Inspector
              title={t("graph.inspector")}
              empty={t("graph.select")}
              actions={
                selection ? (
                  <span className="flex items-center gap-1.5">
                    {selection.kind === "node" ? (
                      <button
                        type="button"
                        className="btn h-6 px-2 text-[10px]"
                        onClick={() =>
                          setFocus(focus === selection.value.id ? null : selection.value.id)
                        }
                      >
                        {focus === selection.value.id
                          ? t("graph.showAll")
                          : t("graph.focusNode")}
                      </button>
                    ) : null}
                    {activeDataset !== null ? (
                      <AskAssistant
                        kind="runtime_graph"
                        subject={String(activeDataset)}
                        question={t("assistant.askGraph", {
                          label:
                            selection.kind === "node"
                              ? selection.value.label
                              : selection.value.source + " -> " + selection.value.target,
                        })}
                      />
                    ) : null}
                  </span>
                ) : undefined
              }
              kind={selection ? (selection.kind === "node" ? selection.value.kind : selection.value.kind + " edge") : undefined}
              classification={
                selection?.kind === "edge"
                  ? selection.value.kind === "both"
                    ? "DIRECT"
                    : selection.value.kind === "service"
                      ? "INFERRED"
                      : "PARSED"
                  : undefined
              }
              fields={
                selection === null
                  ? []
                  : selection.kind === "node"
                    ? [
                        { label: t("graph.nodeKind"), value: selection.value.kind },
                        { label: t("graph.service"), value: selection.value.service ?? "–" },
                        { label: t("graph.observed"), value: selection.value.observed },
                        ...(selection.value.kind === "file"
                          ? [
                              {
                                label: t("graph.source"),
                                value: <SourceLink path={selection.value.id} />,
                              },
                            ]
                          : []),
                      ]
                    : [
                        { label: t("graph.edgeKind"), value: selection.value.kind },
                        { label: t("graph.observations"), value: selection.value.observations },
                        {
                          label: t("graph.firstSeen"),
                          value: selection.value.first_seen
                            ? formatTime(selection.value.first_seen)
                            : "–",
                        },
                        {
                          label: t("graph.lastSeen"),
                          value: selection.value.last_seen ? formatTime(selection.value.last_seen) : "–",
                        },
                        { label: t("graph.source"), value: selection.value.source },
                        { label: t("graph.target"), value: selection.value.target },
                      ]
              }
            />
          </div>
        </>
      ) : null}
    </div>
  );
}
