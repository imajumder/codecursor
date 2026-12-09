import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import cytoscape from "cytoscape";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Copy,
  Play,
  Plus,
  Scale,
  Trash2,
} from "lucide-react";
import {
  api,
  errorMessage,
  type ArchitectureCheckView,
  type ArchitectureLayer,
  type ArchitecturePolicy,
  type ArchitectureRule,
} from "../api";
import { AskAssistant, Badge, ErrorBox, Metric, Section, Spinner, Tabs } from "../components";
import { Inspector } from "../Inspector";
import { useI18n } from "../i18n";
import { useApp } from "../store";
import { tokenColor } from "../theme";

type PolicyTab = "policy" | "visual" | "graph" | "evaluation";

/** Comma-separated form fields become list values; empty entries are dropped. */
function splitList(value: string): string[] {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

/**
 * Cytoscape view of the evaluated policy: one node per layer (plus
 * unassigned), one edge per aggregated layer pair. Edges carrying rule
 * violations are red. Every number comes from the Rust compliance report.
 */
function LayerGraph({
  check,
  rules,
  onSelectRule,
}: {
  check: ArchitectureCheckView;
  rules: ArchitectureRule[];
  onSelectRule: (id: string) => void;
}) {
  const { t } = useI18n();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  // The graph is rebuilt only for new data: the callbacks are read through
  // refs so a selection does not recreate the instance.
  const selectRef = useRef(onSelectRule);
  selectRef.current = onSelectRule;
  const rulesRef = useRef(rules);
  rulesRef.current = rules;

  useEffect(() => {
    if (!containerRef.current) return;
    const report = check.report;
    const elements: cytoscape.ElementDefinition[] = [];
    const ids = new Set<string>();
    for (const layer of report.layers) {
      ids.add(layer.id);
      elements.push({ data: { id: "l:" + layer.id, label: layer.name, files: layer.files } });
    }
    if (report.unassigned_total > 0) {
      ids.add("unassigned");
      elements.push({
        data: { id: "l:unassigned", label: t("rules.unassigned"), files: report.unassigned_total },
      });
    }
    for (const edge of report.layer_edges) {
      if (!ids.has(edge.source) || !ids.has(edge.target)) continue;
      elements.push({
        data: {
          id: "p:" + edge.source + ">" + edge.target,
          source: "l:" + edge.source,
          target: "l:" + edge.target,
          edges: edge.edges,
          violations: edge.violations,
        },
      });
    }

    const palette = {
      primary: tokenColor("--primary"),
      danger: tokenColor("--danger"),
      muted: tokenColor("--muted"),
      line: tokenColor("--line"),
      ink: tokenColor("--ink"),
      card: tokenColor("--raised"),
    };
    const cy = cytoscape({
      container: containerRef.current,
      elements,
      style: [
        {
          selector: "node",
          style: {
            "background-color": palette.card,
            "border-width": 1,
            "border-color": palette.line,
            label: "data(label)",
            color: palette.ink,
            "font-size": 9,
            "font-family": "Geist Mono, Consolas, monospace",
            "text-valign": "center",
            "text-halign": "center",
            width: "mapData(files, 0, 400, 42, 74)",
            height: "mapData(files, 0, 400, 42, 74)",
          },
        },
        {
          selector: "edge",
          style: {
            width: "mapData(edges, 1, 80, 1, 5)",
            "line-color": palette.line,
            "target-arrow-color": palette.line,
            "target-arrow-shape": "triangle",
            "arrow-scale": 0.7,
            "curve-style": "bezier",
            "font-size": 7,
            color: palette.muted,
            label: "data(edges)",
            "text-rotation": "autorotate",
            opacity: 0.7,
          },
        },
        {
          selector: "edge[violations > 0]",
          style: {
            "line-color": palette.danger,
            "target-arrow-color": palette.danger,
            opacity: 1,
          },
        },
        {
          selector: "node:selected",
          style: { "border-width": 2, "border-color": palette.primary },
        },
      ] as cytoscape.Stylesheet[],
      layout: { name: "circle", padding: 34, animate: false } as cytoscape.LayoutOptions,
      wheelSensitivity: 0.2,
    });
    cy.on("tap", "node", (event) => {
      const node = event.target;
      setSelected(t("rules.layerSelected", { name: node.data("label"), files: node.data("files") }));
    });
    cy.on("tap", "edge", (event) => {
      const edge = event.target;
      setSelected(
        t("rules.edgeSelected", {
          edges: edge.data("edges"),
          violations: edge.data("violations"),
        }),
      );
      // A violating boundary edge selects the rule that produced it.
      const source = String(edge.source().id()).replace("l:", "");
      const target = String(edge.target().id()).replace("l:", "");
      const rule = rulesRef.current.find(
        (entry) =>
          (entry.type === "forbidden_dependency" || entry.type === "protected_module") &&
          entry.from.includes(source) &&
          entry.to.includes(target),
      );
      if (rule) selectRef.current(rule.id);
    });
    cy.on("tap", (event) => {
      if (event.target === cy) setSelected(null);
    });
    return () => {
      cy.destroy();
    };
  }, [check, t]);

  return (
    <div className="flex flex-col gap-2 p-3">
      <div className="relative overflow-hidden rounded-[7px] border border-line bg-canvas">
        <div ref={containerRef} className="h-[340px] w-full" />
        <div className="pointer-events-none absolute bottom-2 left-2.5 flex items-center gap-3 font-mono text-[9px] text-muted">
          <span className="flex items-center gap-1">
            <span className="h-px w-4" style={{ background: tokenColor("--danger") }} />
            {t("rules.violatingEdge")}
          </span>
        </div>
      </div>
      <p className="text-[10px] text-muted">{t("rules.graphHint")}</p>
      {selected ? (
        <p className="rounded-[7px] border border-line bg-canvas/40 px-2.5 py-1.5 font-mono text-[10.5px] text-ink">
          {selected}
        </p>
      ) : null}
      {check.report.unassigned.length > 0 ? (
        <div>
          <p className="overline mb-1">
            {t("rules.unassignedFiles", { count: check.report.unassigned_total })}
          </p>
          <ul className="flex max-h-28 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
            {check.report.unassigned.map((path) => (
              <li key={path} className="truncate" title={path}>
                {path}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  );
}

/**
 * The Architecture Constitution: edit the versioned TOML policy, validate it
 * through the Rust engine and evaluate it against the stored graph.
 */
export default function ArchitectureRules({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const queryClient = useQueryClient();
  const [text, setText] = useState("");
  const [tab, setTab] = useState<PolicyTab>("policy");
  const [visual, setVisual] = useState<ArchitecturePolicy | null>(null);
  const [check, setCheck] = useState<ArchitectureCheckView | null>(null);
  const [selected, setSelected] = useState<{ kind: "layer" | "rule"; id: string } | null>(null);
  const [delta, setDelta] = useState<{ fresh: number; resolved: number } | null>(null);
  const [rulesetName, setRulesetName] = useState("");

  const policy = useQuery({
    queryKey: ["architecture-policy", repositoryId],
    queryFn: () => api.architecturePolicy(repositoryId),
  });

  useEffect(() => {
    if (policy.data) setText(policy.data.text);
  }, [policy.data]);

  const save = useMutation({
    mutationFn: () => api.saveArchitecturePolicy(repositoryId, text),
    onSuccess: (view) => {
      queryClient.setQueryData(["architecture-policy", repositoryId], view);
      setText(view.text);
      setCheck(null);
      setDelta(null);
    },
  });

  // The visual editor never writes TOML itself: Rust serializes the model and
  // validates the text before it replaces the editor content.
  const toToml = useMutation({
    mutationFn: (policy: ArchitecturePolicy) => api.serializeArchitecturePolicy(policy),
    onSuccess: (result) => {
      if (!result.text) return;
      setText(result.text);
      setVisual(null);
      setTab("policy");
    },
  });

  const rulesets = useQuery({
    queryKey: ["architecture-rulesets", repositoryId],
    queryFn: () => api.architectureRulesets(repositoryId),
  });
  const saveRuleset = useMutation({
    mutationFn: () => api.saveArchitectureRuleset(repositoryId, rulesetName.trim(), text),
    onSuccess: () => {
      setRulesetName("");
      void queryClient.invalidateQueries({ queryKey: ["architecture-rulesets", repositoryId] });
    },
  });
  const activateRuleset = useMutation({
    mutationFn: (name: string) => api.activateArchitectureRuleset(repositoryId, name),
    onSuccess: (view) => {
      queryClient.setQueryData(["architecture-policy", repositoryId], view);
      setText(view.text);
      setCheck(null);
      setDelta(null);
      void queryClient.invalidateQueries({ queryKey: ["architecture-rulesets", repositoryId] });
    },
  });
  const deleteRuleset = useMutation({
    mutationFn: (name: string) => api.deleteArchitectureRuleset(repositoryId, name),
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["architecture-rulesets", repositoryId] }),
  });

  const evaluate = useMutation({
    mutationFn: () => api.architectureEvaluate(repositoryId),
    onSuccess: (view) => {
      setCheck(view.check);
      setDelta({
        fresh: view.new_violations.length,
        resolved: view.resolved_violations.length,
      });
      setTab("evaluation");
    },
  });

  if (policy.isLoading) return <Spinner label={t("rules.loading")} />;
  if (policy.isError) return <ErrorBox message={errorMessage(policy.error)} />;
  const view = save.data ?? policy.data;
  if (!view) return null;

  const dirty = text !== view.text;
  const diagnostics = save.data?.diagnostics ?? view.diagnostics;
  const parsed = save.data?.policy ?? view.policy;
  const layers = parsed?.layers ?? [];
  const rules = parsed?.rules ?? [];
  const shortPath = view.path.split(/[\\/]/).slice(-2).join("/");
  const evaluation = check;
  const draft = visual ?? parsed;
  const selectedLayer =
    selected?.kind === "layer" ? (layers.find((entry) => entry.id === selected.id) ?? null) : null;
  const selectedRule =
    selected?.kind === "rule" ? (rules.find((entry) => entry.id === selected.id) ?? null) : null;
  const selectedViolations =
    selectedRule && evaluation
      ? evaluation.report.violations.filter((violation) => violation.rule_id === selectedRule.id)
      : [];
  const selectedLayerEdges =
    selectedLayer && evaluation
      ? evaluation.report.layer_edges.filter((edge) => edge.source === selectedLayer.id)
      : [];
  const selectedLayerFiles =
    selectedLayer && evaluation
      ? evaluation.report.layers.find((entry) => entry.id === selectedLayer.id)?.files
      : undefined;

  function editLayer(index: number, patch: Partial<ArchitectureLayer>) {
    if (!draft) return;
    const current = draft.layers[index];
    const nextId = patch.id;
    const renamedFrom = current && nextId !== undefined && nextId !== current.id ? current.id : null;
    const replacement = nextId ?? "";
    const layers = draft.layers.map((layer, slot) =>
      slot === index ? { ...layer, ...patch } : layer,
    );
    // Renaming a layer id keeps every rule reference valid.
    const rules = renamedFrom
      ? draft.rules.map((rule) => ({
          ...rule,
          from: rule.from.map((id) => (id === renamedFrom ? replacement : id)),
          to: rule.to.map((id) => (id === renamedFrom ? replacement : id)),
        }))
      : draft.rules;
    setVisual({ ...draft, layers, rules });
  }

  function removeLayer(index: number) {
    if (!draft) return;
    setVisual({ ...draft, layers: draft.layers.filter((_, slot) => slot !== index) });
  }

  function addLayer() {
    if (!draft) return;
    const id = "layer-" + (draft.layers.length + 1);
    setVisual({
      ...draft,
      layers: [...draft.layers, { id, name: null, patterns: [] }],
    });
  }

  function moveLayer(index: number, offset: number) {
    if (!draft) return;
    const target = index + offset;
    if (target < 0 || target >= draft.layers.length) return;
    const layers = [...draft.layers];
    const [entry] = layers.splice(index, 1);
    layers.splice(target, 0, entry);
    // Layer order is the first-match order, so it is part of the policy.
    setVisual({ ...draft, layers });
  }

  function editRule(index: number, patch: Partial<ArchitectureRule>) {
    if (!draft) return;
    setVisual({
      ...draft,
      rules: draft.rules.map((rule, slot) => (slot === index ? { ...rule, ...patch } : rule)),
    });
  }

  function removeRule(index: number) {
    if (!draft) return;
    setVisual({ ...draft, rules: draft.rules.filter((_, slot) => slot !== index) });
  }

  function duplicateRule(index: number) {
    if (!draft) return;
    const rule = draft.rules[index];
    if (!rule) return;
    setVisual({
      ...draft,
      rules: [
        ...draft.rules,
        { ...rule, id: rule.id + "-copy", name: t("rules.copyName", { name: rule.name }) },
      ],
    });
  }

  function addRule() {
    if (!draft) return;
    setVisual({
      ...draft,
      rules: [
        ...draft.rules,
        {
          id: "rule-" + (draft.rules.length + 1),
          name: t("rules.newRule"),
          type: "forbidden_dependency",
          from: [],
          to: [],
          paths: [],
          max: null,
          severity: "error",
          reason: null,
          exceptions: [],
        },
      ],
    });
  }

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div className="flex min-w-0 items-center gap-2.5">
            <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px] border border-line bg-elevated">
              <Scale className="h-3.5 w-3.5 text-muted" />
            </span>
            <div className="min-w-0">
              <div className="flex min-w-0 items-center gap-2">
                <span className="truncate font-mono text-[11.5px] text-ink" title={view.path}>
                  {shortPath}
                </span>
                <Badge tone={view.valid ? "resolved" : view.exists ? "error" : "external"}>
                  {view.valid ? t("rules.valid") : view.exists ? t("rules.invalid") : t("rules.missing")}
                </Badge>
                {dirty ? <span className="shrink-0 text-[10.5px] text-warning">{t("rules.unsaved")}</span> : null}
              </div>
              <p className="mt-0.5 truncate text-[10.5px] text-muted">{t("rules.hint")}</p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {evaluation ? (
              <AskAssistant
                kind="architecture_rules"
                question={t("assistant.askRules", {
                  violations: evaluation.report.violations.length,
                  rules: evaluation.report.total_rules,
                })}
              />
            ) : null}
            <button
              type="button"
              className="btn"
              disabled={!dirty}
              onClick={() => {
                setText(view.text);
                save.reset();
              }}
            >
              {t("rules.discard")}
            </button>
            <button
              type="button"
              className="btn-primary"
              disabled={!dirty || save.isPending}
              onClick={() => save.mutate()}
            >
              {save.isPending ? t("rules.saving") : t("rules.save")}
            </button>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-x-8 gap-y-2 border-t border-line px-4 py-2">
          <Metric
            label={t("rules.compliance")}
            value={evaluation ? evaluation.report.compliance.toFixed(1) + "%" : "–"}
            tone={
              evaluation
                ? evaluation.report.compliance >= 90
                  ? "success"
                  : evaluation.report.compliance >= 60
                    ? "warning"
                    : "danger"
                : undefined
            }
          />
          <Metric label={t("rules.activeRules")} value={parsed?.rules.length ?? 0} />
          <Metric
            label={t("rules.violationsLabel")}
            value={evaluation ? evaluation.report.violations.length : "–"}
            tone={
              evaluation && evaluation.report.counts.errors > 0 ? "danger" : undefined
            }
          />
          <Metric
            label={t("rules.newViolations")}
            value={delta ? delta.fresh : "–"}
            tone={delta && delta.fresh > 0 ? "danger" : undefined}
          />
          <Metric
            label={t("rules.resolvedViolations")}
            value={delta ? delta.resolved : "–"}
            tone={delta && delta.resolved > 0 ? "success" : undefined}
          />
        </div>
      </section>

      <div className="grid gap-4 xl:grid-cols-[230px_minmax(0,1fr)_310px]">
        <div className="flex min-w-0 flex-col gap-4 self-start xl:sticky xl:top-4">
          <Section title={t("rules.rulesets")} subtitle={t("rules.rulesetsHint")} dense>
            <div className="flex flex-col">
              {rulesets.data && rulesets.data.length > 0 ? (
                <ul className="flex max-h-40 flex-col divide-y divide-line/60 overflow-y-auto">
                  {rulesets.data.map((entry) => (
                    <li key={entry.name} className="flex min-w-0 items-center gap-1.5 px-2.5 py-1.5">
                      <span className="min-w-0 flex-1">
                        <span className="flex items-center gap-1.5">
                          <span className="truncate text-[11px] text-ink">{entry.name}</span>
                          {entry.active ? <Badge tone="resolved">{t("rules.active")}</Badge> : null}
                          {entry.valid ? null : <Badge tone="error">{t("rules.invalidShort")}</Badge>}
                        </span>
                        <span className="block truncate font-mono text-[9px] text-muted">
                          {t("rules.rulesetMeta", { layers: entry.layers, rules: entry.rules })}
                        </span>
                      </span>
                      <button
                        type="button"
                        className="btn h-6 px-1.5 text-[9.5px]"
                        disabled={entry.active || !entry.valid || activateRuleset.isPending}
                        onClick={() => activateRuleset.mutate(entry.name)}
                      >
                        {t("rules.activate")}
                      </button>
                      <button
                        type="button"
                        className="btn-ghost h-6 w-6"
                        title={t("rules.deleteRuleset")}
                        aria-label={t("rules.deleteRuleset")}
                        onClick={() => deleteRuleset.mutate(entry.name)}
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="px-3 py-2 text-[10.5px] text-muted">{t("rules.noRulesets")}</p>
              )}
              <div className="flex items-center gap-1.5 border-t border-line p-2">
                <input
                  className="input h-7 text-[11px]"
                  placeholder={t("rules.rulesetName")}
                  value={rulesetName}
                  onChange={(event) => setRulesetName(event.target.value)}
                />
                <button
                  type="button"
                  className="btn h-7 shrink-0 px-2 text-[10px]"
                  disabled={!rulesetName.trim() || saveRuleset.isPending}
                  onClick={() => saveRuleset.mutate()}
                >
                  {t("rules.saveRuleset")}
                </button>
              </div>
              {saveRuleset.isError ? (
                <div className="px-2 pb-2">
                  <ErrorBox message={errorMessage(saveRuleset.error)} />
                </div>
              ) : null}
            </div>
          </Section>

          <Section title={t("rules.layers")} subtitle={t("rules.layersHint")} dense>
            {layers.length === 0 ? (
              <p className="px-3 py-3 text-[11.5px] text-muted">{t("rules.noLayers")}</p>
            ) : (
              <ul className="flex max-h-56 flex-col divide-y divide-line/60 overflow-y-auto">
                {layers.map((layer) => {
                  const files = evaluation?.report.layers.find((entry) => entry.id === layer.id)?.files;
                  const active = selected?.kind === "layer" && selected.id === layer.id;
                  return (
                    <li key={layer.id}>
                      <button
                        type="button"
                        className={
                          "flex w-full min-w-0 items-center gap-2 px-3 py-1.5 text-left transition-colors " +
                          (active ? "bg-elevated" : "hover:bg-elevated/40")
                        }
                        onClick={() => setSelected({ kind: "layer", id: layer.id })}
                      >
                        <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-primary" />
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[11.5px] text-ink">
                            {layer.name ?? layer.id}
                          </span>
                          <span
                            className="block truncate font-mono text-[9.5px] text-muted"
                            title={layer.patterns.join(", ")}
                          >
                            {layer.patterns.join(", ")}
                          </span>
                        </span>
                        {files === undefined ? null : (
                          <span className="shrink-0 font-mono text-[10px] text-muted">{files}</span>
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </Section>

          <Section title={t("rules.ruleList")} subtitle={t("rules.ruleListHint")} dense>
            {rules.length === 0 ? (
              <p className="px-3 py-3 text-[11.5px] text-muted">{t("rules.noRules")}</p>
            ) : (
              <ul className="flex max-h-64 flex-col divide-y divide-line/60 overflow-y-auto">
                {rules.map((rule) => {
                  const active = selected?.kind === "rule" && selected.id === rule.id;
                  return (
                    <li key={rule.id}>
                      <button
                        type="button"
                        className={
                          "flex w-full min-w-0 items-center gap-2 px-3 py-1.5 text-left transition-colors " +
                          (active ? "bg-elevated" : "hover:bg-elevated/40")
                        }
                        onClick={() => setSelected({ kind: "rule", id: rule.id })}
                      >
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[11.5px] text-ink">{rule.name}</span>
                          <span className="block truncate font-mono text-[9.5px] text-muted">
                            {rule.type}
                          </span>
                        </span>
                        <Badge tone={rule.severity}>{rule.severity}</Badge>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </Section>
        </div>

        <Section
          title={t("rules.title")}
          subtitle={t("rules.subtitle")}
          dense
          action={
            <Tabs
              value={tab}
              onChange={setTab}
              tabs={[
                { id: "policy", label: t("rules.tabPolicy") },
                { id: "visual", label: t("rules.tabVisual") },
                { id: "graph", label: t("rules.tabGraph") },
                {
                  id: "evaluation",
                  label: t("rules.tabEvaluation"),
                  hint: evaluation ? evaluation.report.violations.length : undefined,
                },
              ]}
            />
          }
        >
          {tab === "policy" ? (
            <div className="flex flex-col">
              <div className="flex items-center justify-between gap-2 border-b border-line px-3 py-1.5 text-[10.5px] text-muted">
                <span className="truncate font-mono" title={view.path}>
                  {view.path}
                </span>
                <span className="shrink-0 font-mono">{t("rules.lines", { count: text.split("\n").length })}</span>
              </div>
              <textarea
                className="min-h-[420px] w-full resize-y bg-transparent px-3 py-2 font-mono text-[11.5px] leading-relaxed text-ink outline-none placeholder:text-muted"
                spellCheck={false}
                value={text}
                placeholder={t("rules.placeholder")}
                onChange={(event) => {
                  setText(event.target.value);
                  if (save.isSuccess || save.isError) save.reset();
                }}
              />
              {diagnostics.length > 0 ? (
                <div className="border-t border-line px-3 py-2">
                  <p className="mb-1 text-[10px] font-semibold text-muted">{t("rules.diagnostics")}</p>
                  <ul className="flex flex-col gap-1">
                    {diagnostics.map((entry, index) => (
                      <li
                        key={index}
                        className={
                          "flex items-start gap-1.5 text-[11px] " +
                          (entry.severity === "error" ? "text-danger" : "text-warning")
                        }
                      >
                        <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" />
                        <span>
                          {entry.line ? t("rules.line", { line: entry.line }) + " " : ""}
                          {entry.message}
                        </span>
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              {save.isError ? (
                <div className="border-t border-line p-3">
                  <ErrorBox message={errorMessage(save.error)} />
                </div>
              ) : null}
            </div>
          ) : tab === "visual" ? (
            dirty ? (
              <div className="flex flex-col gap-2 p-4 text-[11.5px] leading-snug text-muted">
                <p>{t("rules.visualDirty")}</p>
                <button
                  type="button"
                  className="btn self-start"
                  onClick={() => {
                    setText(view.text);
                    save.reset();
                  }}
                >
                  {t("rules.discard")}
                </button>
              </div>
            ) : !draft ? (
              <p className="p-4 text-[11.5px] text-muted">{t("rules.noPolicyModel")}</p>
            ) : (
              <div className="flex flex-col gap-4 p-3">
                <div>
                  <div className="mb-1.5 flex items-center justify-between">
                    <span className="overline">{t("rules.layers")}</span>
                    <button type="button" className="btn h-7 px-2 text-[11px]" onClick={addLayer}>
                      <Plus className="h-3 w-3" /> {t("rules.addLayer")}
                    </button>
                  </div>
                  <div className="flex flex-col gap-1.5">
                    {draft.layers.length === 0 ? (
                      <p className="text-[11px] text-muted">{t("rules.noLayers")}</p>
                    ) : null}
                    {draft.layers.map((layer, index) => (
                      <div key={index} className="rounded-[7px] border border-line bg-canvas/40 p-2">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <input
                            className="input h-7 w-32 font-mono text-[11px]"
                            value={layer.id}
                            placeholder={t("rules.layerId")}
                            onChange={(event) => editLayer(index, { id: event.target.value })}
                          />
                          <input
                            className="input h-7 min-w-[120px] flex-1"
                            value={layer.name ?? ""}
                            placeholder={t("rules.layerName")}
                            onChange={(event) => editLayer(index, { name: event.target.value || null })}
                          />
                          <button
                            type="button"
                            className="btn-ghost h-7 w-6"
                            disabled={index === 0}
                            title={t("rules.moveUp")}
                            onClick={() => moveLayer(index, -1)}
                          >
                            <ChevronUp className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            className="btn-ghost h-7 w-6"
                            disabled={index === draft.layers.length - 1}
                            title={t("rules.moveDown")}
                            onClick={() => moveLayer(index, 1)}
                          >
                            <ChevronDown className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            className="btn-ghost h-7 w-7"
                            title={t("rules.remove")}
                            onClick={() => removeLayer(index)}
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                        <input
                          className="input mt-1.5 h-7 w-full font-mono text-[11px]"
                          value={layer.patterns.join(", ")}
                          placeholder={t("rules.layerPatterns")}
                          onChange={(event) => editLayer(index, { patterns: splitList(event.target.value) })}
                        />
                      </div>
                    ))}
                  </div>
                </div>

                <div>
                  <div className="mb-1.5 flex items-center justify-between">
                    <span className="overline">{t("rules.ruleList")}</span>
                    <button type="button" className="btn h-7 px-2 text-[11px]" onClick={addRule}>
                      <Plus className="h-3 w-3" /> {t("rules.addRule")}
                    </button>
                  </div>
                  <div className="flex flex-col gap-1.5">
                    {draft.rules.length === 0 ? (
                      <p className="text-[11px] text-muted">{t("rules.noRules")}</p>
                    ) : null}
                    {draft.rules.map((rule, index) => (
                      <div key={index} className="rounded-[7px] border border-line bg-canvas/40 p-2">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <input
                            className="input h-7 w-28 font-mono text-[11px]"
                            value={rule.id}
                            placeholder={t("rules.ruleId")}
                            onChange={(event) => editRule(index, { id: event.target.value })}
                          />
                          <input
                            className="input h-7 min-w-[120px] flex-1"
                            value={rule.name}
                            placeholder={t("rules.ruleName")}
                            onChange={(event) => editRule(index, { name: event.target.value })}
                          />
                          <select
                            className="input h-7 w-auto font-mono text-[11px]"
                            value={rule.type}
                            onChange={(event) => editRule(index, { type: event.target.value })}
                          >
                            {(view.rule_kinds.length > 0 ? view.rule_kinds : [rule.type]).map((kind) => (
                              <option key={kind} value={kind}>
                                {kind}
                              </option>
                            ))}
                          </select>
                          <select
                            className="input h-7 w-auto text-[11px]"
                            value={rule.severity}
                            onChange={(event) => editRule(index, { severity: event.target.value })}
                          >
                            <option value="error">error</option>
                            <option value="warning">warning</option>
                            <option value="info">info</option>
                          </select>
                          <button
                            type="button"
                            className="btn-ghost h-7 w-7"
                            title={t("rules.duplicate")}
                            onClick={() => duplicateRule(index)}
                          >
                            <Copy className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            className="btn-ghost h-7 w-7"
                            title={t("rules.remove")}
                            onClick={() => removeRule(index)}
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                        <div className="mt-1.5 grid gap-1.5 sm:grid-cols-3">
                          <input
                            className="input h-7 font-mono text-[11px]"
                            value={rule.from.join(", ")}
                            placeholder={t("rules.fromLayers")}
                            onChange={(event) => editRule(index, { from: splitList(event.target.value) })}
                          />
                          <input
                            className="input h-7 font-mono text-[11px]"
                            value={rule.to.join(", ")}
                            placeholder={t("rules.toLayers")}
                            onChange={(event) => editRule(index, { to: splitList(event.target.value) })}
                          />
                          <input
                            className="input h-7 font-mono text-[11px]"
                            value={rule.paths.join(", ")}
                            placeholder={t("rules.paths")}
                            onChange={(event) => editRule(index, { paths: splitList(event.target.value) })}
                          />
                        </div>
                        <input
                          className="input mt-1.5 h-7 w-full font-mono text-[11px]"
                          value={rule.exceptions.join(", ")}
                          placeholder={t("rules.exceptions")}
                          onChange={(event) =>
                            editRule(index, { exceptions: splitList(event.target.value) })
                          }
                        />
                        {rule.type === "max_fan_in" || rule.type === "max_fan_out" ? (
                          <label className="mt-1.5 flex items-center gap-2 text-[11px] text-muted">
                            {t("rules.maxThreshold")}
                            <input
                              type="number"
                              min={1}
                              className="input h-7 w-20"
                              value={rule.max ?? 1}
                              onChange={(event) =>
                                editRule(index, { max: Math.max(1, Number(event.target.value) || 1) })
                              }
                            />
                          </label>
                        ) : null}
                      </div>
                    ))}
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2 border-t border-line pt-3">
                  <button
                    type="button"
                    className="btn-primary"
                    onClick={() => toToml.mutate(draft)}
                    disabled={toToml.isPending}
                  >
                    {toToml.isPending ? t("rules.generating") : t("rules.generateToml")}
                  </button>
                  <span className="text-[10.5px] text-muted">{t("rules.generateHint")}</span>
                  {toToml.isError ? <ErrorBox message={errorMessage(toToml.error)} /> : null}
                </div>
              </div>
            )
          ) : tab === "graph" ? (
            evaluation ? (
              <LayerGraph
                check={evaluation}
                rules={rules}
                onSelectRule={(id) => setSelected({ kind: "rule", id })}
              />
            ) : (
              <p className="p-4 text-[11.5px] text-muted">{t("rules.graphNeedsCheck")}</p>
            )
          ) : evaluation ? (
            <div className="flex flex-col gap-4 p-3">
              <div className="flex flex-wrap items-center gap-x-8 gap-y-3 border-b border-line pb-3">
                <Metric
                  label={t("rules.compliance")}
                  value={evaluation.report.compliance.toFixed(1) + "%"}
                  tone={
                    evaluation.report.compliance >= 90
                      ? "success"
                      : evaluation.report.compliance >= 60
                        ? "warning"
                        : "danger"
                  }
                />
                <Metric
                  label={t("rules.rulesCount")}
                  value={evaluation.report.total_rules}
                  hint={t("rules.evaluated", { count: evaluation.report.evaluated_rules })}
                />
                <Metric
                  label={t("rules.violations")}
                  value={evaluation.report.violations.length}
                  tone={
                    evaluation.report.counts.errors > 0
                      ? "danger"
                      : evaluation.report.violations.length > 0
                        ? "warning"
                        : "success"
                  }
                  hint={t("rules.severityCounts", {
                    errors: evaluation.report.counts.errors,
                    warnings: evaluation.report.counts.warnings,
                    infos: evaluation.report.counts.infos,
                  })}
                />
                <Metric
                  label={t("rules.graph")}
                  value={evaluation.files}
                  hint={t("rules.graphHint", {
                    edges: evaluation.edges,
                    external: evaluation.external,
                  })}
                />
              </div>

              {delta ? (
                <p className="text-[10.5px] text-muted">
                  {t("rules.deltaNew", { count: delta.fresh })} ·{" "}
                  {t("rules.deltaResolved", { count: delta.resolved })}
                </p>
              ) : null}

              {evaluation.report.violations.length === 0 ? (
                <p className="flex items-start gap-2 text-[11.5px] text-muted">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-success" />
                  {t("rules.noViolations")}
                </p>
              ) : (
                <ul className="flex max-h-[46vh] flex-col gap-1.5 overflow-y-auto">
                  {evaluation.report.violations.map((violation, index) => (
                    <li key={violation.rule_id + index} className="rounded-[7px] border border-line bg-canvas/40 p-2.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <Badge tone={violation.severity}>{violation.severity}</Badge>
                        <span className="text-[11.5px] font-medium text-ink">{violation.rule_name}</span>
                        <span className="font-mono text-[9.5px] text-muted">{violation.rule_kind}</span>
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
                        onClick={() => {
                          selectFile(violation.source);
                          setView("explorer");
                        }}
                      >
                        {t("rules.openSource")}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          ) : (
            <p className="p-4 text-[11.5px] text-muted">{t("rules.notEvaluated")}</p>
          )}
        </Section>

        <div className="flex min-w-0 flex-col gap-4 self-start xl:sticky xl:top-4">
          <Inspector
            title={t("rules.inspector")}
            subtitle={t("rules.inspectorHint")}
            empty={t("rules.selectItem")}
            kind={selectedLayer ? "layer" : selectedRule ? "rule" : undefined}
            classification={selectedRule ? selectedRule.severity : undefined}
            fields={
              selectedLayer
                ? [
                    { label: t("rules.layerIdLabel"), value: selectedLayer.id },
                    { label: t("rules.layerName"), value: selectedLayer.name ?? "–" },
                    { label: t("rules.layerFiles"), value: selectedLayerFiles ?? "–" },
                  ]
                : selectedRule
                  ? [
                      { label: t("rules.ruleIdLabel"), value: selectedRule.id },
                      { label: t("rules.ruleNameLabel"), value: selectedRule.name },
                      { label: t("rules.ruleTypeLabel"), value: selectedRule.type },
                      { label: t("rules.severity"), value: selectedRule.severity },
                      { label: t("rules.fromLayers"), value: selectedRule.from.join(", ") || "–" },
                      { label: t("rules.toLayers"), value: selectedRule.to.join(", ") || "–" },
                      { label: t("rules.paths"), value: selectedRule.paths.join(", ") || "–" },
                      { label: t("rules.maxThreshold"), value: selectedRule.max ?? "–" },
                    ]
                  : []
            }
            groups={
              selectedLayer
                ? [
                    {
                      label: t("rules.outgoingEdges"),
                      entries: selectedLayerEdges.map((edge) => ({
                        label: edge.target,
                        detail: t("rules.edgeSelected", {
                          edges: edge.edges,
                          violations: edge.violations,
                        }),
                      })),
                    },
                  ]
                : selectedRule
                  ? [
                      {
                        label: t("rules.violationsFound", { count: selectedViolations.length }),
                        entries: selectedViolations.map((violation) => ({
                          label: violation.path.join(" → ") || violation.source,
                          path: violation.source,
                          classification: violation.severity,
                        })),
                      },
                    ]
                  : []
            }
          >
            {selectedLayer ? (
              <div>
                <p className="overline mb-1">{t("rules.layerPatternsShort")}</p>
                <ul className="flex flex-col gap-0.5 font-mono text-[10px] text-muted">
                  {selectedLayer.patterns.map((pattern) => (
                    <li key={pattern} className="truncate" title={pattern}>
                      {pattern}
                    </li>
                  ))}
                </ul>
              </div>
            ) : null}
          </Inspector>

          <Section title={t("rules.evaluate")} subtitle={t("rules.evaluateHint")}>
            <button
              type="button"
              className="btn-primary w-full justify-center"
              disabled={dirty || !view.valid || evaluate.isPending}
              onClick={() => evaluate.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              {evaluate.isPending ? t("rules.evaluating") : t("rules.runCheck")}
            </button>
            {dirty ? <p className="mt-1.5 text-[10.5px] text-warning">{t("rules.saveFirst")}</p> : null}
            {evaluate.isError ? (
              <div className="mt-2">
                <ErrorBox message={errorMessage(evaluate.error)} />
              </div>
            ) : null}
          </Section>
        </div>
      </div>
    </div>
  );
}
