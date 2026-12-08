import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Play, Scale } from "lucide-react";
import { api, errorMessage, type ArchitectureCheckView } from "../api";
import { Badge, ErrorBox, Metric, Section, Spinner, Tabs } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

type PolicyTab = "policy" | "evaluation";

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
  const [check, setCheck] = useState<ArchitectureCheckView | null>(null);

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
    },
  });

  const evaluate = useMutation({
    mutationFn: () => api.architectureCheck(repositoryId),
    onSuccess: (view) => {
      setCheck(view);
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
      </section>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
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

        <div className="flex min-w-0 flex-col gap-4">
          <Section title={t("rules.layers")} subtitle={t("rules.layersHint")} dense>
            {layers.length === 0 ? (
              <p className="px-3 py-3 text-[11.5px] text-muted">{t("rules.noLayers")}</p>
            ) : (
              <ul className="flex max-h-56 flex-col divide-y divide-line/60 overflow-y-auto">
                {layers.map((layer) => {
                  const files = evaluation?.report.layers.find((entry) => entry.id === layer.id)?.files;
                  return (
                    <li key={layer.id} className="flex min-w-0 items-center gap-2 px-3 py-1.5">
                      <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-primary" />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[11.5px] text-ink">{layer.name ?? layer.id}</span>
                        <span className="block truncate font-mono text-[9.5px] text-muted" title={layer.patterns.join(", ")}>
                          {layer.patterns.join(", ")}
                        </span>
                      </span>
                      {files === undefined ? null : (
                        <span className="shrink-0 font-mono text-[10px] text-muted">{files}</span>
                      )}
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
                {rules.map((rule) => (
                  <li key={rule.id} className="flex min-w-0 items-center gap-2 px-3 py-1.5">
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[11.5px] text-ink">{rule.name}</span>
                      <span className="block truncate font-mono text-[9.5px] text-muted">{rule.type}</span>
                    </span>
                    <Badge tone={rule.severity}>{rule.severity}</Badge>
                  </li>
                ))}
              </ul>
            )}
          </Section>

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
