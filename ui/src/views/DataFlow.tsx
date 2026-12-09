import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import cytoscape from "cytoscape";
import { Play, Search } from "lucide-react";
import {
  api,
  errorMessage,
  type ClientReference,
  type FlowEndpoint,
} from "../api";
import { AskAssistant, Empty, ErrorBox, Section, SourceLink, Spinner } from "../components";
import { Inspector } from "../Inspector";
import { useI18n } from "../i18n";
import { tokenColor } from "../theme";

const GRAPH_LIMIT = 200;

type Selection =
  | { kind: "endpoint"; value: FlowEndpoint }
  | { kind: "client"; value: ClientReference }
  | null;

/**
 * Data Flow Explorer: literal API routes and client references found by the
 * Rust adapters, with an edge only when a client path matches a route exactly.
 * This is static syntax recognition, not a runtime trace.
 */
export default function DataFlow({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const [scope, setScope] = useState("");
  const [request, setRequest] = useState<{ scope: string | null } | null>(null);
  const [search, setSearch] = useState("");
  const [framework, setFramework] = useState("all");
  const [method, setMethod] = useState("all");
  const [selection, setSelection] = useState<Selection>(null);
  // Bounded initial render; expanding adds the next slice up to the hard cap.
  const [visible, setVisible] = useState(80);
  const graphRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setVisible(80);
  }, [request]);

  const query = useQuery({
    queryKey: ["flow", repositoryId, request],
    queryFn: () => api.flow(repositoryId, request!.scope),
    enabled: request !== null,
  });
  const data = query.data;

  const endpoints = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return (data?.endpoints ?? []).filter((entry) => {
      const text = (entry.route + " " + entry.path + " " + (entry.handler ?? "")).toLowerCase();
      return (
        (framework === "all" || entry.framework === framework) &&
        (method === "all" || entry.method === method) &&
        (needle === "" || text.includes(needle))
      );
    });
  }, [data, framework, method, search]);

  const clients = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return (data?.clients ?? []).filter((entry) => {
      const text = (entry.target + " " + entry.path).toLowerCase();
      return (
        (method === "all" || entry.method === method) &&
        (needle === "" || text.includes(needle))
      );
    });
  }, [data, method, search]);

  const frameworks = useMemo(
    () => [...new Set((data?.endpoints ?? []).map((entry) => entry.framework))].sort(),
    [data],
  );
  const methods = useMemo(
    () =>
      [
        ...new Set([
          ...(data?.endpoints ?? []).map((entry) => entry.method),
          ...(data?.clients ?? []).map((entry) => entry.method),
        ]),
      ].sort(),
    [data],
  );

  useEffect(() => {
    if (!graphRef.current || !data) return;
    const elements: cytoscape.ElementDefinition[] = [];
    const endpointIds = new Map<string, string>();
    endpoints.slice(0, visible).forEach((entry, index) => {
      const id = "e:" + index;
      endpointIds.set(entry.route, id);
      elements.push({
        data: { id, label: entry.method + " " + entry.route, kind: "endpoint" },
      });
    });
    clients.slice(0, visible).forEach((entry, index) => {
      const id = "c:" + index;
      elements.push({ data: { id, label: entry.target, kind: "client" } });
      const endpoint = entry.matched_endpoint
        ? endpointIds.get(entry.matched_endpoint)
        : undefined;
      if (endpoint) {
        elements.push({
          data: { id: "x:" + index, source: id, target: endpoint, kind: "calls" },
        });
      }
    });

    const palette = {
      primary: tokenColor("--primary"),
      success: tokenColor("--success"),
      warning: tokenColor("--warning"),
      muted: tokenColor("--muted"),
      line: tokenColor("--line"),
      ink: tokenColor("--ink"),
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
            width: 12,
            height: 12,
            "border-width": 1,
            "border-color": palette.line,
          },
        },
        {
          selector: 'node[kind = "endpoint"]',
          style: {
            "background-color": palette.success,
            width: 18,
            height: 18,
            "font-size": 9,
            color: palette.ink,
          },
        },
        {
          selector: 'node[kind = "client"]',
          style: { "background-color": palette.warning },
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
          selector: "node:selected",
          style: { "border-width": 2, "border-color": palette.ink },
        },
        { selector: ".dimmed", style: { opacity: 0.12 } },
      ] as cytoscape.Stylesheet[],
      layout: {
        name: "breadthfirst",
        directed: true,
        padding: 28,
        spacingFactor: 1.1,
        animate: false,
      } as cytoscape.LayoutOptions,
      wheelSensitivity: 0.2,
    });
    cy.on("tap", "node", (event) => {
      const node = event.target;
      const index = Number(String(node.id()).split(":")[1]);
      if (node.data("kind") === "endpoint") {
        const entry = endpoints[index];
        if (entry) setSelection({ kind: "endpoint", value: entry });
      } else {
        const entry = clients[index];
        if (entry) setSelection({ kind: "client", value: entry });
      }
      cy.elements().addClass("dimmed");
      node.removeClass("dimmed");
      node.connectedEdges().removeClass("dimmed");
      node.connectedEdges().connectedNodes().removeClass("dimmed");
    });
    cy.on("tap", (event) => {
      if (event.target !== cy) return;
      setSelection(null);
      cy.elements().removeClass("dimmed");
    });
    return () => {
      cy.destroy();
    };
  }, [data, endpoints, clients, visible]);

  const matched = clients.filter((entry) => entry.matched_endpoint).length;

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-end gap-2 p-4">
          <label className="min-w-[200px] flex-1">
            <span className="label">{t("flow.scope")}</span>
            <input
              className="input font-mono text-[11px]"
              placeholder={t("flow.scopePlaceholder")}
              value={scope}
              onChange={(event) => setScope(event.target.value)}
            />
          </label>
          <button
            type="button"
            className="btn-primary"
            disabled={query.isFetching}
            onClick={() => setRequest({ scope: scope.trim() || null })}
          >
            <Play className="h-3.5 w-3.5" /> {query.isFetching ? t("flow.scanning") : t("flow.scan")}
          </button>
          {data ? (
            <AskAssistant
              kind="data_flow"
              subject={scope.trim() || null}
              question={t("assistant.askFlow", {
                endpoints: data.endpoints.length,
                clients: data.clients.length,
              })}
            />
          ) : null}
          <label className="flex min-w-[180px] flex-1 items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1.5">
            <Search className="h-3.5 w-3.5 shrink-0 text-muted" />
            <input
              className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
              placeholder={t("flow.search")}
              value={search}
              onChange={(event) => setSearch(event.target.value)}
            />
          </label>
          <label>
            <span className="label">{t("flow.framework")}</span>
            <select className="input" value={framework} onChange={(event) => setFramework(event.target.value)}>
              <option value="all">{t("flow.all")}</option>
              {frameworks.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="label">{t("flow.method")}</span>
            <select className="input" value={method} onChange={(event) => setMethod(event.target.value)}>
              <option value="all">{t("flow.all")}</option>
              {methods.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
        </div>
        <p className="border-t border-line px-4 py-1.5 text-[10.5px] leading-snug text-muted">
          {t("flow.staticNote")}
        </p>
      </section>

      {query.isFetching ? <Spinner label={t("flow.scanning")} /> : null}
      {query.isError ? <ErrorBox message={errorMessage(query.error)} /> : null}
      {!request && !query.isFetching ? (
        <Empty title={t("flow.emptyTitle")} message={t("flow.emptyHint")} />
      ) : null}

      {data ? (
        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
          <Section
            title={t("flow.graph")}
            subtitle={t("flow.graphHint")}
            dense
            footer={t("flow.filesScanned", { count: data.files_scanned })}
          >
            {endpoints.length === 0 && clients.length === 0 ? (
              <p className="px-4 py-6 text-[11.5px] text-muted">{t("flow.noMatch")}</p>
            ) : (
              <>
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-3 py-1.5 text-[10px] text-muted">
                  <span>
                    {t("flow.nodesShown", {
                      shown: Math.min(visible, endpoints.length + clients.length),
                      total: endpoints.length + clients.length,
                    })}
                  </span>
                  <button
                    type="button"
                    className="btn h-6 px-2 text-[10px]"
                    disabled={visible >= GRAPH_LIMIT}
                    onClick={() => setVisible((value) => Math.min(GRAPH_LIMIT, value + 80))}
                  >
                    {t("flow.expand")}
                  </button>
                </div>
                <div ref={graphRef} className="h-[440px] w-full bg-canvas" />
              </>
            )}
          </Section>

          <div className="flex min-w-0 flex-col gap-4">
            <Inspector
              title={t("flow.inspector")}
              empty={t("flow.selectNode")}
              kind={selection ? selection.kind : undefined}
              classification={selection ? selection.value.confidence : undefined}
              fields={
                selection?.kind === "endpoint"
                  ? [
                      { label: t("flow.method"), value: selection.value.method },
                      { label: t("flow.route"), value: selection.value.route },
                      {
                        label: t("flow.file"),
                        value: <SourceLink path={selection.value.path} line={selection.value.line} />,
                      },
                      { label: t("flow.line"), value: selection.value.line },
                      { label: t("flow.frameworkLabel"), value: selection.value.framework },
                      { label: t("flow.handler"), value: selection.value.handler ?? "–" },
                      { label: t("flow.confidence"), value: selection.value.confidence },
                    ]
                  : selection?.kind === "client"
                    ? [
                        { label: t("flow.method"), value: selection.value.method },
                        { label: t("flow.target"), value: selection.value.target },
                        {
                          label: t("flow.file"),
                          value: <SourceLink path={selection.value.path} line={selection.value.line} />,
                        },
                        { label: t("flow.line"), value: selection.value.line },
                        {
                          label: t("flow.matchedEndpoint"),
                          value: selection.value.matched_endpoint ?? "–",
                        },
                        { label: t("flow.confidence"), value: selection.value.confidence },
                      ]
                    : []
              }
            >
              {selection?.kind === "endpoint" && selection.value.dependencies.length > 0 ? (
                <div>
                  <p className="overline mb-1">{t("flow.dependencies")}</p>
                  <ul className="flex max-h-32 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
                    {selection.value.dependencies.map((path) => (
                      <li key={path} className="truncate" title={path}>
                        {path}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
            </Inspector>

            <Section title={t("flow.summary")} dense>
              <div className="grid grid-cols-2 gap-3 p-3 text-[11px]">
                <div>
                  <p className="text-muted">{t("flow.endpoints")}</p>
                  <p className="font-mono text-[16px] text-ink">{data.endpoints.length}</p>
                </div>
                <div>
                  <p className="text-muted">{t("flow.clients")}</p>
                  <p className="font-mono text-[16px] text-ink">{data.clients.length}</p>
                </div>
                <div>
                  <p className="text-muted">{t("flow.matched")}</p>
                  <p className="font-mono text-[16px] text-success">{matched}</p>
                </div>
                <div>
                  <p className="text-muted">{t("flow.unlinked")}</p>
                  <p className="font-mono text-[16px] text-warning">{clients.length - matched}</p>
                </div>
              </div>
            </Section>

            <Section title={t("flow.limitations")}>
              <ul className="list-disc space-y-1 pl-4 text-[10.5px] leading-snug text-muted">
                {data.limitations.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </Section>
          </div>
        </div>
      ) : null}
    </div>
  );
}
