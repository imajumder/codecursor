import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import cytoscape, { type Core, type ElementDefinition, type LayoutOptions, type NodeSingular } from "cytoscape";
import {
  ArrowRight,
  Crosshair,
  ExternalLink,
  Maximize2,
  Minus,
  Plus,
  Search,
  Sparkles,
} from "lucide-react";
import { api, errorMessage, type ArchitectureView, type SnapshotEdge } from "../api";
import { Badge, ErrorBox, IconButton, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";
import { tokenColor } from "../theme";


type LayoutKind = "nerve" | "rings" | "flow";

const LAYOUTS: { id: LayoutKind; labelKey: string; hintKey: string }[] = [
  { id: "nerve", labelKey: "architecture.nerve", hintKey: "architecture.nerveHint" },
  { id: "rings", labelKey: "architecture.rings", hintKey: "architecture.ringsHint" },
  { id: "flow", labelKey: "architecture.flow", hintKey: "architecture.flowHint" },
];

const SIZES = [200, 600, 1200];

export default function Architecture({ repositoryId }: { repositoryId: number }) {
  const [maxNodes, setMaxNodes] = useState(600);
  const [layout, setLayout] = useState<LayoutKind>("nerve");
  const [focusMode, setFocusMode] = useState(true);
  const [connectedOnly, setConnectedOnly] = useState(true);
  const [needle, setNeedle] = useState("");
  const [language, setLanguage] = useState("all");
  const [selected, setSelected] = useState<string | null>(null);
  const theme = useApp((state) => state.theme);
  const { t } = useI18n();
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const cyRef = useRef<Core | null>(null);

  // F fits the graph, matching the toolbar button, unless a field has focus.
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key.toLowerCase() !== "f" || event.ctrlKey || event.metaKey || event.altKey) return;
      const target = event.target as HTMLElement | null;
      if (target?.closest("input, textarea, select, [contenteditable='true']")) return;
      event.preventDefault();
      cyRef.current?.fit(undefined, 50);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const query = useQuery({
    queryKey: ["architecture", repositoryId, maxNodes],
    queryFn: () => api.architecture(repositoryId, maxNodes),
  });

  const data = query.data;

  const info = useMemo(() => {
    const map = new Map<string, ArchitectureView["nodes"][number]>();
    for (const entry of data?.nodes ?? []) map.set(entry.node.id, entry);
    return map;
  }, [data]);

  const neighbours = useMemo(() => {
    const outgoing = new Map<string, SnapshotEdge[]>();
    const incoming = new Map<string, SnapshotEdge[]>();
    for (const edge of data?.snapshot.edges ?? []) {
      (outgoing.get(edge.source) ?? outgoing.set(edge.source, []).get(edge.source)!).push(edge);
      (incoming.get(edge.target) ?? incoming.set(edge.target, []).get(edge.target)!).push(edge);
    }
    return { outgoing, incoming };
  }, [data]);

  const languages = useMemo(() => {
    const set = new Set<string>();
    for (const node of data?.snapshot.nodes ?? []) set.add(node.language);
    return Array.from(set).sort();
  }, [data]);

  // Graph-level facts for the empty inspector: connected components, isolated
  // files, cycle membership and the most connected files.
  const insights = useMemo(() => {
    const nodes = data?.snapshot.nodes ?? [];
    const parent = new Map<string, string>();
    for (const node of nodes) parent.set(node.id, node.id);
    const find = (value: string): string => {
      let current = value;
      while (parent.get(current) !== current) current = parent.get(current)!;
      return current;
    };
    for (const edge of data?.snapshot.edges ?? []) {
      if (!parent.has(edge.source) || !parent.has(edge.target)) continue;
      const left = find(edge.source);
      const right = find(edge.target);
      if (left !== right) parent.set(left, right);
    }
    const components = new Set(nodes.map((node) => find(node.id))).size;
    const top = [...nodes]
      .sort(
        (left, right) =>
          right.in_degree + right.out_degree - (left.in_degree + left.out_degree) ||
          left.id.localeCompare(right.id),
      )
      .slice(0, 6);
    const isolated = nodes.filter((node) => node.in_degree === 0 && node.out_degree === 0).length;
    const cycleMembers = new Set(data?.cycles.flatMap((cycle) => cycle.files) ?? []).size;
    return { components, top, isolated, cycleMembers };
  }, [data]);

  const elements = useMemo<ElementDefinition[]>(() => {
    if (!data) return [];
    const visible = data.snapshot.nodes.filter(
      (node) => !connectedOnly || node.in_degree + node.out_degree > 0,
    );
    const important = new Set(
      [...visible]
        .sort((left, right) => right.in_degree - left.in_degree)
        .slice(0, 14)
        .map((node) => node.id),
    );
    const nodes: ElementDefinition[] = visible.map((node) => {
      const extra = info.get(node.id);
      const size = 16 + Math.min(34, Math.sqrt(node.in_degree) * 9 + node.out_degree * 1.4);
      return {
        data: {
          id: node.id,
          important: important.has(node.id),
          label: node.label,
          path: node.id,
          directory: node.directory,
          language: node.language,
          size,
          in_degree: node.in_degree,
          out_degree: node.out_degree,
          lines: extra?.line_count ?? 0,
          symbols: extra?.symbol_count ?? 0,
          status: extra?.parse_status ?? "unknown",
          cycle: extra?.cycle_member ? "yes" : "no",
        },
      };
    });
    const kept = new Set(visible.map((node) => node.id));
    const edges: ElementDefinition[] = data.snapshot.edges
      .filter((edge) => kept.has(edge.source) && kept.has(edge.target))
      .map((edge, index) => ({
      data: {
        id: "e" + index + ":" + edge.source + "->" + edge.target,
        source: edge.source,
        target: edge.target,
        kind: edge.kind,
        status: edge.status,
      },
      }));
    return [...nodes, ...edges];
  }, [connectedOnly, data, info]);

  const stylesheet = useMemo(() => {
    const colors = {
      node: tokenColor("--primary"),
      nodeBorder: tokenColor("--primary", 0.65),
      label: tokenColor("--ink"),
      edge: tokenColor("--primary"),
      danger: tokenColor("--danger"),
      warning: tokenColor("--warning"),
      focus: tokenColor("--primary"),
    };
    return [
      {
        selector: "node",
        style: {
          "background-color": colors.node,
          "background-opacity": "mapData(in_degree, 0, 10, 0.14, 0.62)" as unknown as number,
          "border-width": "mapData(in_degree, 0, 10, 1.2, 2.2)" as unknown as number,
          "border-color": colors.nodeBorder,
          width: "data(size)",
          height: "data(size)",
          label: "data(label)",
          color: colors.label,
          "font-size": 9,
          "font-family": "Cascadia Mono, Consolas, monospace",
          "text-opacity": 0,
          "text-valign": "bottom",
          "text-halign": "center",
          "text-margin-y": 4,
          "text-max-width": 120,
          "text-wrap": "ellipsis",
          "overlay-padding": 6,
          "overlay-opacity": 0,
          "transition-property": "opacity, border-width, border-color, overlay-opacity",
          "transition-duration": 160,
        },
      },
      { selector: "node.labeled", style: { "text-opacity": 0.95 } },
      { selector: "node[cycle = \"yes\"]", style: { "border-color": colors.danger, "border-style": "dashed" } },
      {
        selector: "node:selected",
        style: {
          "border-width": 2.5,
          "border-color": colors.focus,
          "overlay-color": colors.focus,
          "overlay-opacity": 0.16,
          "text-opacity": 1,
          "font-size": 11,
          "font-weight": "bold",
          "z-index": 20,
        },
      },
      {
        selector: "node.match",
        style: {
          "border-color": colors.warning,
          "border-width": 2.5,
          "text-opacity": 1,
          "z-index": 15,
        },
      },
      { selector: "node.dimmed", style: { opacity: 0.2, "text-opacity": 0 } },
      {
        selector: "edge",
        style: {
          "curve-style": "bezier",
          "control-point-step-size": 36,
          width: 1,
          "line-color": colors.edge,
          "target-arrow-color": colors.edge,
          "target-arrow-shape": "triangle",
          "arrow-scale": 0.45,
          "line-opacity": 0.24,
          opacity: 1,
          "transition-property": "opacity, line-opacity, width, line-color",
          "transition-duration": 160,
        },
      },
      {
        selector: "edge[status = \"unresolved\"]",
        style: {
          "line-style": "dashed",
          "line-color": colors.danger,
          "target-arrow-color": colors.danger,
          "line-opacity": 0.45,
        },
      },
      {
        selector: "edge[status = \"external\"]",
        style: {
          "line-style": "dotted",
          "line-color": colors.edge,
          "target-arrow-shape": "none",
          "line-opacity": 0.25,
        },
      },
      { selector: "edge.dimmed", style: { opacity: 0.05 } },
      {
        selector: "edge.focus",
        style: {
          "line-color": colors.focus,
          "target-arrow-color": colors.focus,
          "line-opacity": 0.9,
          width: 1.8,
          "z-index": 12,
        },
      },
    ];
  }, [theme]);

  const runLayout = useCallback(
    (graph: Core, kind: LayoutKind) => {
      // Extensions add keys the base typings do not know (the elk block), so the
      // object is built as a plain record and narrowed at the call site.
      const options = (
        kind === "rings"
          ? {
              name: "concentric",
              fit: true,
              padding: 50,
              minNodeSpacing: 18,
              avoidOverlap: true,
              // Degrees, not a flag: a string "no" is truthy and would collapse
              // every file onto a single ring.
              concentric: (node: NodeSingular) =>
                (node.data("in_degree") as number) * 2 + (node.data("out_degree") as number),
              animate: true,
              animationDuration: 350,
              animationEasing: "ease-out",
            }
          : kind === "flow"
            ? {
                name: "breadthfirst",
                directed: true,
                circle: false,
                grid: false,
                fit: true,
                padding: 40,
                animate: false,
                avoidOverlap: true,
                spacingFactor: 1.1,
              }
            : {
                name: "cose",
                fit: true,
                padding: 45,
                animate: false,
                randomize: true,
                nodeRepulsion: 2600,
                idealEdgeLength: 46,
                edgeElasticity: 110,
                gravity: 95,
                nestingFactor: 1.2,
                nodeOverlap: 6,
                numIter: 1600,
                initialTemp: 320,
                coolingFactor: 0.95,
                minTemp: 1,
                componentSpacing: 32,
              }
      ) as unknown as LayoutOptions;
      const run = graph.layout(options);
      // Isolated files push the bounding box out, so the fitted zoom is clamped
      // instead of shrinking the connected core into a dot.
      run.one("layoutstop", () => {
        graph.fit(undefined, 40);
        if (graph.zoom() < 0.42) {
          graph.zoom({ level: 0.55, renderedPosition: { x: graph.width() / 2, y: graph.height() / 2 } });
        }
      });
      run.run();
    },
    [],
  );

  // Create the graph once per data set; styles are re-applied when the theme flips.
  useEffect(() => {
    if (!containerRef.current) return;
    const graph = cytoscape({
      container: containerRef.current,
      elements,
      style: stylesheet as never,
      wheelSensitivity: 0.2,
      minZoom: 0.08,
      maxZoom: 3.2,
      boxSelectionEnabled: false,
      selectionType: "single",
    });
    cyRef.current = graph;
    runLayout(graph, layout);
    // Labels for the best connected files are painted here as well: the graph is
    // rebuilt whenever the data set changes, which is not a selection change.
    graph.nodes().forEach((node) => {
      if (node.data("important")) node.addClass("labeled");
    });

    graph.on("tap", "node", (event) => setSelected(event.target.id() as string));
    graph.on("tap", (event) => {
      if (event.target === graph) setSelected(null);
    });
    graph.on("dbltap", "node", (event) => {
      const path = event.target.id() as string;
      selectFile(path);
      setView("explorer");
    });
    graph.on("mouseover", "node", (event) => {
      const node = event.target;
      node.addClass("labeled");
      if (focusMode && !node.selected()) node.addClass("match");
    });
    graph.on("mouseout", "node", (event) => {
      const node = event.target;
      if (!node.selected()) {
        node.removeClass("labeled");
        node.removeClass("match");
      }
    });

    return () => {
      graph.destroy();
      cyRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [elements]);

  // Theme changes rebuild the canvas colours without recomputing the layout.
  useEffect(() => {
    const graph = cyRef.current;
    if (!graph) return;
    graph.style(stylesheet as never);
  }, [stylesheet]);

  useEffect(() => {
    const graph = cyRef.current;
    if (!graph) return;
    const element = containerRef.current;
    if (!element) return;
    const observer = new ResizeObserver(() => graph.resize());
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  // Selection drives the neighbourhood highlight.
  useEffect(() => {
    const graph = cyRef.current;
    if (!graph) return;
    graph.elements().removeClass("dimmed");
    graph.edges().removeClass("focus");
    graph.nodes().removeClass("labeled");
    if (!selected) {
      graph.nodes().forEach((node) => {
        if (node.data("important")) node.addClass("labeled");
      });
      return;
    }
    const node = graph.getElementById(selected);
    if (node.empty()) return;
    const closed = node.closedNeighborhood();
    closed.nodes().addClass("labeled");
    if (focusMode) {
      graph.elements().difference(closed).addClass("dimmed");
    }
    closed.edges().addClass("focus");
  }, [selected, focusMode]);

  // Search highlights matches and dims everything else.
  useEffect(() => {
    const graph = cyRef.current;
    if (!graph) return;
    graph.nodes().removeClass("match");
    const text = needle.trim().toLowerCase();
    const valid = language === "all";
    if (!text && valid) return;
    const matches = graph.nodes().filter((node) => {
      const path = (node.data("path") as string).toLowerCase();
      const lang = node.data("language") as string;
      const pathHit = !text || path.includes(text);
      const languageHit = language === "all" || lang === language;
      return pathHit && languageHit;
    });
    matches.addClass("match");
    if (matches.length > 0) {
      graph.animate({ fit: { eles: matches, padding: 80 } }, { duration: 350 });
    }
  }, [needle, language]);

  const zoomBy = (factor: number) => {
    const graph = cyRef.current;
    if (!graph) return;
    graph.zoom({ level: graph.zoom() * factor, renderedPosition: { x: graph.width() / 2, y: graph.height() / 2 } });
  };

  if (query.isLoading) return <Spinner label={t("architecture.loading")} />;
  if (query.isError) return <ErrorBox message={errorMessage(query.error)} />;
  if (!data) return null;

  const selectedInfo = selected ? info.get(selected) : undefined;
  const selectedOut = selected ? (neighbours.outgoing.get(selected) ?? []) : [];
  const selectedIn = selected ? (neighbours.incoming.get(selected) ?? []) : [];
  const shown = data.snapshot.nodes.length;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <div className="flex items-center gap-1.5 text-[11px] text-muted">
          <span className="chip">{t("architecture.nodes", { count: shown })}</span>
          <span className="chip">{t("architecture.edges", { count: data.snapshot.edges.length })}</span>
          <span className="chip">{t("architecture.cycles", { count: data.stats.cycles })}</span>
          <span className="chip">{t("architecture.avgDegree", { value: data.stats.average_out_degree.toFixed(2) })}</span>
          {data.snapshot.truncated ? <Badge tone="warning">{t("architecture.truncated")}</Badge> : null}
        </div>
        <div className="ml-auto flex items-center gap-1.5">
          <div className="segmented">
            {LAYOUTS.map((entry) => (
              <button
                key={entry.id}
                type="button"
                title={t(entry.hintKey)}
                className={"segmented-item " + (layout === entry.id ? "segmented-item-active" : "")}
                onClick={() => {
                  setLayout(entry.id);
                  if (cyRef.current) runLayout(cyRef.current, entry.id);
                }}
              >
                {t(entry.labelKey)}
              </button>
            ))}
          </div>
          <div className="segmented">
            {[
              { id: true, labelKey: "architecture.connected", hintKey: "architecture.connectedHint" },
              { id: false, labelKey: "architecture.allFiles", hintKey: "architecture.allFilesHint" },
            ].map((option) => (
              <button
                key={String(option.id)}
                type="button"
                className={"segmented-item " + (connectedOnly === option.id ? "segmented-item-active" : "")}
                onClick={() => setConnectedOnly(option.id)}
                title={t(option.hintKey)}
              >
                {t(option.labelKey)}
              </button>
            ))}
          </div>
          <div className="segmented">
            {SIZES.map((size) => (
              <button
                key={size}
                type="button"
                className={"segmented-item " + (maxNodes === size ? "segmented-item-active" : "")}
                onClick={() => setMaxNodes(size)}
                title={t("architecture.drawAtMost", { size })}
              >
                {size}
              </button>
            ))}
          </div>
          <button
            type="button"
            className={"btn " + (focusMode ? "border-primary/50 text-primary" : "")}
            onClick={() => setFocusMode((value) => !value)}
            title={t("architecture.focusHint")}
          >
            <Sparkles className="h-3.5 w-3.5" />
            {t("architecture.focus")}
          </button>
        </div>
      </div>

      <div className="grid gap-3 xl:grid-cols-[minmax(0,1fr)_320px]">
        <div className="panel relative overflow-hidden">
          <div className="flex items-center gap-2 border-b border-line px-3 py-2">
            <label className="flex min-w-[180px] flex-1 items-center gap-1.5 rounded-md border border-line bg-canvas px-2 py-1">
              <Search className="h-3.5 w-3.5 text-muted" />
              <input
                className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
                placeholder={t("architecture.findPlaceholder")}
                value={needle}
                onChange={(event) => setNeedle(event.target.value)}
              />
            </label>
            <select
              className="rounded-md border border-line bg-canvas px-2 py-1 text-[12px] text-ink outline-none"
              aria-label={t("architecture.languageFilter")}
              value={language}
              onChange={(event) => setLanguage(event.target.value)}
            >
              <option value="all">{t("architecture.everyLanguage")}</option>
              {languages.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
            <div className="flex items-center gap-0.5">
              <IconButton label={t("architecture.zoomOut")} onClick={() => zoomBy(0.8)}>
                <Minus className="h-3.5 w-3.5" />
              </IconButton>
              <IconButton label={t("architecture.zoomIn")} onClick={() => zoomBy(1.25)}>
                <Plus className="h-3.5 w-3.5" />
              </IconButton>
              <IconButton label={t("architecture.fit")} onClick={() => cyRef.current?.fit(undefined, 50)}>
                <Maximize2 className="h-3.5 w-3.5" />
              </IconButton>
            </div>
          </div>

          <div className="relative">
            <div ref={containerRef} className="h-[calc(100vh-260px)] min-h-[440px] w-full" />
            <div className="pointer-events-none absolute bottom-2 left-3 flex flex-wrap items-center gap-3 font-mono text-[10px] text-muted">
              <span className="flex items-center gap-1">
                <span className="h-1.5 w-4 rounded-full bg-primary/60" /> {t("architecture.legendImport")}
              </span>
              <span className="flex items-center gap-1">
                <span className="h-1.5 w-4 rounded-full border-t border-dashed border-danger" /> {t("architecture.legendUnresolved")}
              </span>
              <span className="flex items-center gap-1">
                <span className="h-2 w-2 rounded-full border border-danger" /> {t("architecture.legendCycle")}
              </span>
              <span>{t("architecture.legendSize")}</span>
              <span>{t("architecture.legendDoubleClick")}</span>
            </div>
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <Section
            title={selected ? t("architecture.selectedFile") : t("architecture.nothingSelected")}
            subtitle={selected ? undefined : t("architecture.clickToInspect")}
            action={
              selected ? (
                <button
                  type="button"
                  className="btn"
                  onClick={() => {
                    selectFile(selected);
                    setView("explorer");
                  }}
                >
                  <ExternalLink className="h-3.5 w-3.5" /> {t("architecture.open")}
                </button>
              ) : null
            }
          >
            {selectedInfo ? (
              <div className="flex flex-col gap-3">
                <div>
                  <p className="break-all font-mono text-[11.5px] leading-snug text-ink">{selectedInfo.node.id}</p>
                  <p className="mt-1 flex flex-wrap items-center gap-1.5 text-[10.5px] text-muted">
                    <Badge>{selectedInfo.node.language}</Badge>
                    <Badge tone={selectedInfo.parse_status === "ok" ? "resolved" : "warning"}>
                      {selectedInfo.parse_status}
                    </Badge>
                    {selectedInfo.cycle_member ? <Badge tone="error">cycle</Badge> : null}
                  </p>
                </div>
                <div className="grid grid-cols-2 gap-1.5 font-mono text-[11px]">
                  {[
                    [t("architecture.metricLines"), selectedInfo.line_count],
                    [t("architecture.metricSymbols"), selectedInfo.symbol_count],
                    [t("architecture.metricDependsOn"), selectedInfo.node.out_degree],
                    [t("architecture.metricUsedBy"), selectedInfo.node.in_degree],
                  ].map(([label, value]) => (
                    <div key={label as string} className="rounded border border-line bg-canvas/60 px-2 py-1.5">
                      <p className="text-[9.5px] uppercase tracking-wide text-muted">{label}</p>
                      <p className="tabular-nums text-ink">{value as number}</p>
                    </div>
                  ))}
                </div>
                <div>
                  <p className="eyebrow mb-1">{t("architecture.dependsOn", { count: selectedOut.length })}</p>
                  <ul className="max-h-32 overflow-y-auto">
                    {selectedOut.length === 0 ? (
                      <li className="text-[11px] text-muted">{t("architecture.noOutgoing")}</li>
                    ) : (
                      selectedOut.slice(0, 40).map((edge) => (
                        <li key={"out" + edge.target}>
                          <button
                            type="button"
                            className="flex w-full items-center gap-1 truncate rounded px-1 py-0.5 text-left font-mono text-[11px] text-muted transition-colors hover:bg-canvas hover:text-ink"
                            onClick={() => focusNode(edge.target)}
                            title={edge.target}
                          >
                            <ArrowRight className="h-3 w-3 shrink-0" />
                            <span className="truncate">{edge.target}</span>
                          </button>
                        </li>
                      ))
                    )}
                  </ul>
                </div>
                <div>
                  <p className="eyebrow mb-1">{t("architecture.usedBy", { count: selectedIn.length })}</p>
                  <ul className="max-h-32 overflow-y-auto">
                    {selectedIn.length === 0 ? (
                      <li className="text-[11px] text-muted">{t("architecture.noIncoming")}</li>
                    ) : (
                      selectedIn.slice(0, 40).map((edge) => (
                        <li key={"in" + edge.source}>
                          <button
                            type="button"
                            className="flex w-full items-center gap-1 truncate rounded px-1 py-0.5 text-left font-mono text-[11px] text-muted transition-colors hover:bg-canvas hover:text-ink"
                            onClick={() => focusNode(edge.source)}
                            title={edge.source}
                          >
                            <ArrowRight className="h-3 w-3 shrink-0 rotate-180" />
                            <span className="truncate">{edge.source}</span>
                          </button>
                        </li>
                      ))
                    )}
                  </ul>
                </div>
              </div>
            ) : (
              <div className="flex flex-col gap-3">
                <p className="text-[11.5px] leading-relaxed text-muted">
                  {t("architecture.nothingSelectedHint")}
                </p>
                <div className="grid grid-cols-2 gap-1.5 font-mono text-[11px]">
                  {[
                    [t("architecture.components"), insights.components],
                    [t("architecture.isolated"), insights.isolated],
                    [t("architecture.cycleMembers"), insights.cycleMembers],
                    [t("architecture.edgesShort"), data.snapshot.edges.length],
                  ].map(([label, value]) => (
                    <div
                      key={String(label)}
                      className="rounded border border-line bg-canvas/60 px-2 py-1.5"
                    >
                      <p className="text-[9.5px] uppercase tracking-wide text-muted">{label}</p>
                      <p className="tabular-nums text-ink">{value}</p>
                    </div>
                  ))}
                </div>
                <div>
                  <p className="eyebrow mb-1">{t("architecture.mostConnected")}</p>
                  <ul className="flex flex-col gap-0.5">
                    {insights.top.map((node) => (
                      <li key={node.id}>
                        <button
                          type="button"
                          className="flex w-full items-center gap-1 truncate rounded px-1 py-0.5 text-left font-mono text-[11px] text-muted transition-colors hover:bg-canvas hover:text-ink"
                          onClick={() => focusNode(node.id)}
                          title={node.id}
                        >
                          <ArrowRight className="h-3 w-3 shrink-0" />
                          <span className="truncate">{node.id}</span>
                          <span className="ml-auto shrink-0 text-[10px]">
                            {node.in_degree}/{node.out_degree}
                          </span>
                        </button>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            )}
          </Section>

          <Section title={t("architecture.cyclesTitle")} subtitle={t("architecture.cyclesHint", { count: data.cycles.length })} dense>
            <div className="max-h-56 overflow-y-auto px-3 py-2">
              {data.cycles.length === 0 ? (
                <p className="text-[11px] text-muted">{t("architecture.noCycle")}</p>
              ) : (
                <ul className="flex flex-col gap-1.5">
                  {data.cycles.slice(0, 20).map((cycle, index) => (
                    <li key={"cycle" + index}>
                      <button
                        type="button"
                        className="w-full rounded border border-line bg-canvas/50 px-2 py-1.5 text-left transition-colors hover:border-danger/50"
                        onClick={() => {
                          setSelected(cycle.files[0] ?? null);
                          focusNode(cycle.files[0] ?? null);
                        }}
                      >
                        <p className="flex items-center justify-between text-[11px]">
                          <span className="text-muted">{cycle.size} files</span>
                          <Crosshair className="h-3 w-3 text-muted" />
                        </p>
                        <p className="mt-0.5 truncate font-mono text-[10.5px] text-ink">{cycle.files[0]}</p>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </Section>
        </div>
      </div>
    </div>
  );

  function focusNode(id: string | null) {
    const graph = cyRef.current;
    if (!graph || !id) return;
    const node = graph.getElementById(id);
    if (node.empty()) return;
    setSelected(id);
    graph.animate({ center: { eles: node }, zoom: Math.max(0.9, graph.zoom()) }, { duration: 300 });
  }
}