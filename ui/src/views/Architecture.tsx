import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import cytoscape from "cytoscape";
import elk from "cytoscape-elk";
import { useApp } from "../store";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";

cytoscape.use(elk);

const LANGUAGE_COLORS: Record<string, string> = {
  rust: "#F59E0B",
  typescript: "#3B82F6",
  tsx: "#8B5CF6",
  javascript: "#FACC15",
  jsx: "#22D3EE",
  python: "#22C55E",
  json: "#9CA3AF",
  markdown: "#64748B",
  css: "#EC4899",
  scss: "#EC4899",
  html: "#FB923C",
  toml: "#94A3B8",
  yaml: "#A78BFA",
  sql: "#F472B6",
  shell: "#34D399",
  other: "#6B7280",
};

export default function Architecture({ repositoryId }: { repositoryId: number }) {
  const [maxNodes, setMaxNodes] = useState(600);
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const container = useRef<HTMLDivElement | null>(null);
  const instance = useRef<cytoscape.Core | null>(null);
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);

  const query = useQuery({
    queryKey: ["architecture", repositoryId, maxNodes],
    queryFn: () => api.architecture(repositoryId, maxNodes),
  });

  const elements = useMemo(() => {
    if (!query.data) return [] as cytoscape.ElementDefinition[];
    const nodes = query.data.nodes.map((info) => ({
      data: {
        id: info.node.id,
        label: info.node.label,
        language: info.node.language,
        color: LANGUAGE_COLORS[info.node.language] ?? LANGUAGE_COLORS.other,
        size: 12 + Math.min(30, info.node.in_degree * 2),
        cycle: info.cycle_member ? 1 : 0,
        directory: info.node.directory,
        lines: info.line_count,
        symbols: info.symbol_count,
        parseStatus: info.parse_status,
        inDegree: info.node.in_degree,
        outDegree: info.node.out_degree,
      },
    }));
    const edges = query.data.snapshot.edges.map((edge, index) => ({
      data: {
        id: "e" + index,
        source: edge.source,
        target: edge.target,
        kind: edge.kind,
        status: edge.status,
      },
    }));
    return [...nodes, ...edges] as cytoscape.ElementDefinition[];
  }, [query.data]);

  useEffect(() => {
    if (!container.current) return;
    if (!instance.current) {
      instance.current = cytoscape({
        container: container.current,
        elements: [],
        style: [
          {
            selector: "node",
            style: {
              "background-color": "data(color)",
              width: "data(size)",
              height: "data(size)",
              label: "data(label)",
              color: "#E5E7EB",
              "font-size": 8,
              "text-valign": "bottom",
              "text-margin-y": 4,
              "text-max-width": "120px",
              "border-width": 1,
              "border-color": "#22303F",
            },
          },
          {
            selector: "node[cycle = 1]",
            style: { "border-width": 3, "border-color": "#EF4444" },
          },
          {
            selector: "node:selected",
            style: { "border-width": 3, "border-color": "#8B5CF6" },
          },
          {
            selector: "edge",
            style: {
              width: 1,
              "line-color": "#2C3B4D",
              "target-arrow-color": "#2C3B4D",
              "target-arrow-shape": "triangle",
              "curve-style": "bezier",
              "arrow-scale": 0.7,
              opacity: 0.7,
            },
          },
          {
            selector: "edge[status = 'partially_resolved']",
            style: { "line-color": "#F59E0B", "target-arrow-color": "#F59E0B", "line-style": "dashed" },
          },
        ],
        wheelSensitivity: 0.2,
      });
      instance.current.on("tap", "node", (event) => {
        setSelected(event.target.id());
      });
      instance.current.on("dbltap", "node", (event) => {
        selectFile(event.target.id());
        setView("explorer");
      });
    }
    const cy = instance.current;
    cy.elements().remove();
    cy.add(elements);
    if (elements.length > 0) {
      const layout = cy.layout({
        name: "elk",
        animate: false,
        nodeDimensionsIncludeLabels: true,
        elk: {
          "elk.algorithm": "layered",
          "elk.direction": "RIGHT",
          "elk.spacing.nodeNode": "18",
          "elk.layered.spacing.nodeNodeBetweenLayers": "60",
        },
      } as unknown as cytoscape.LayoutOptions);
      layout.run();
      cy.fit(undefined, 40);
    }
  }, [elements, selectFile, setView]);

  useEffect(() => {
    const cy = instance.current;
    if (!cy) return;
    cy.nodes().forEach((node) => {
      const term = filter.trim().toLowerCase();
      const match =
        term.length === 0 ||
        (node.data("id") as string).toLowerCase().includes(term) ||
        (node.data("label") as string).toLowerCase().includes(term);
      node.style({ opacity: match ? 1 : 0.12 });
    });
    cy.edges().forEach((edge) => {
      const active = edge.source().style("opacity") === 1 && edge.target().style("opacity") === 1;
      edge.style({ opacity: active ? 0.7 : 0.05 });
    });
  }, [filter, elements]);

  if (query.isLoading) return <Spinner label="Building the graph" />;
  if (query.isError) return <ErrorBox message={errorMessage(query.error)} />;
  const data = query.data!;
  const selectedInfo = data.nodes.find((info) => info.node.id === selected) ?? null;

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <input
          className="input max-w-xs"
          placeholder="Filter files by path"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
        />
        <label className="flex items-center gap-2 text-xs text-muted">
          Node limit
          <input
            className="input w-24"
            type="number"
            min={50}
            max={5000}
            value={maxNodes}
            onChange={(event) => setMaxNodes(Number(event.target.value) || 600)}
          />
        </label>
        <span className="chip">{data.stats.nodes} nodes</span>
        <span className="chip">{data.stats.edges} edges</span>
        <span className="chip">{data.stats.cycles} cycles</span>
        {data.snapshot.truncated ? <Badge tone="warning">graph truncated to {maxNodes} nodes</Badge> : null}
      </div>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
        <div className="panel h-[560px] overflow-hidden">
          <div ref={container} className="h-full w-full" />
        </div>
        <div className="flex flex-col gap-4">
          <Section title="Selection" subtitle="Double click a node to open it in the explorer">
            {selectedInfo ? (
              <ul className="flex flex-col gap-1 text-sm">
                <li className="break-all font-mono text-xs">{selectedInfo.node.id}</li>
                <li className="text-muted">
                  {selectedInfo.node.language} · {selectedInfo.line_count} lines · {selectedInfo.symbol_count} symbols
                </li>
                <li className="text-muted">
                  dependents {selectedInfo.node.in_degree} · dependencies {selectedInfo.node.out_degree}
                </li>
                <li className="flex gap-2 pt-1">
                  <Badge tone="resolved">{selectedInfo.parse_status}</Badge>
                  {selectedInfo.cycle_member ? <Badge tone="error">cycle member</Badge> : null}
                </li>
                <li className="pt-2">
                  <button
                    type="button"
                    className="btn w-full justify-center"
                    onClick={() => {
                      selectFile(selectedInfo.node.id);
                      setView("impact");
                    }}
                  >
                    Analyse impact
                  </button>
                </li>
              </ul>
            ) : (
              <p className="text-xs text-muted">Nothing selected. Click a node in the graph.</p>
            )}
          </Section>

          <Section title="Cycles" subtitle="Strongly connected components of the import graph">
            {data.cycles.length === 0 ? (
              <p className="text-xs text-muted">No dependency cycles detected.</p>
            ) : (
              <ul className="flex flex-col gap-2 text-xs">
                {data.cycles.slice(0, 8).map((cycle, index) => (
                  <li key={index} className="rounded-lg border border-line bg-sidebar p-2">
                    <p className="mb-1 text-danger">{cycle.size} files</p>
                    <p className="break-all font-mono text-[11px] text-muted">{cycle.files.join(" -> ")}</p>
                  </li>
                ))}
              </ul>
            )}
          </Section>
        </div>
      </div>
    </div>
  );
}
