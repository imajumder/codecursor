import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowUpRight, ListFilter, Search } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Meter, Section, Spinner, StatCard, Tabs } from "../components";
import { ExportButtons } from "../export";
import { useI18n } from "../i18n";
import { useApp } from "../store";

type QualityTab = "findings" | "rules";
type SeverityFilter = "all" | "error" | "warning" | "info";

const SEVERITY_KEY: Record<string, string> = {
  error: "severity.error",
  warning: "severity.warning",
  info: "severity.info",
};

export default function Quality({ repositoryId }: { repositoryId: number }) {
  const view = useQuery({
    queryKey: ["quality", repositoryId],
    queryFn: () => api.quality(repositoryId),
  });
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const { t } = useI18n();
  const [tab, setTab] = useState<QualityTab>("findings");
  const [severity, setSeverity] = useState<SeverityFilter>("all");
  const [rule, setRule] = useState("all");
  const [needle, setNeedle] = useState("");

  const data = view.data;
  const rules = data?.summary.by_rule ?? {};
  const ruleIds = useMemo(() => Object.keys(rules).sort(), [data?.summary.by_rule]);

  if (view.isLoading) return <Spinner label={t("quality.loading")} />;
  if (view.isError) return <ErrorBox message={errorMessage(view.error)} />;
  if (!data) return null;

  const health = data.health;
  const scoreTone =
    health.score >= 90 ? "success" : health.score >= 70 ? "primary" : health.score >= 50 ? "warning" : "danger";
  const severityTotal = Math.max(1, data.summary.total);
  const severityLabel = (value: string) =>
    SEVERITY_KEY[value] ? t(SEVERITY_KEY[value]) : value;

  const findings = data.findings.filter((finding) => {
    if (severity !== "all" && finding.severity !== severity) return false;
    if (rule !== "all" && finding.rule_id !== rule) return false;
    const text = needle.trim().toLowerCase();
    if (!text) return true;
    return (
      finding.path.toLowerCase().includes(text) ||
      finding.message.toLowerCase().includes(text) ||
      finding.rule_id.toLowerCase().includes(text)
    );
  });

  const ruleDetail = (id: string) => data.rules.find((entry) => entry.id === id);

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="grid gap-5 p-4 md:grid-cols-[220px_minmax(0,1fr)_minmax(0,1fr)]">
          <div className="flex flex-col justify-center border-line md:border-r md:pr-5">
            <span className="eyebrow">{t("quality.healthScore")}</span>
            <div className="mt-1 flex items-end gap-2">
              <span className="font-mono text-[44px] font-semibold leading-none tabular-nums text-ink">
                {health.score}
              </span>
              <span className="pb-1 text-[11.5px] text-muted">/ 100</span>
              <span
                className={
                  "mb-1 rounded border px-1.5 py-0.5 font-mono text-[11px] " +
                  (scoreTone === "success"
                    ? "border-success/40 text-success"
                    : scoreTone === "primary"
                      ? "border-primary/40 text-primary"
                      : scoreTone === "warning"
                        ? "border-warning/40 text-warning"
                        : "border-danger/40 text-danger")
                }
              >
                {health.grade}
              </span>
            </div>
            <div className="mt-3">
              <Meter value={health.score / 100} tone={scoreTone} />
            </div>
            <p className="mt-2 text-[11px] leading-snug text-muted">
              {t("quality.filesLines", {
                files: health.files.toLocaleString(),
                lines: health.lines.toLocaleString(),
              })}
            </p>
          </div>

          <div className="flex flex-col justify-center gap-2.5">
            <div className="flex items-baseline justify-between text-[11.5px]">
              <span className="text-muted">{t("quality.weightedFindings")}</span>
              <span className="font-mono text-ink">{health.weighted}</span>
            </div>
            {[
              { label: t("quality.errors"), value: data.summary.errors, weight: "x4", tone: "danger" as const },
              { label: t("quality.warnings"), value: data.summary.warnings, weight: "x2", tone: "warning" as const },
              { label: t("quality.information"), value: data.summary.infos, weight: "x1", tone: "primary" as const },
            ].map((part) => (
              <div key={part.label}>
                <div className="mb-1 flex items-center justify-between text-[11px]">
                  <span className="text-muted">
                    {part.label} <span className="font-mono text-muted/70">{part.weight}</span>
                  </span>
                  <span className="font-mono tabular-nums">{part.value}</span>
                </div>
                <Meter value={part.value / severityTotal} tone={part.tone} />
              </div>
            ))}
          </div>

          <div className="flex flex-col justify-center gap-2 border-line md:border-l md:pl-5">
            <span className="eyebrow">{t("quality.howComputed")}</span>
            <p className="text-[11.5px] leading-relaxed text-muted">
              {t("quality.howComputedHint")}{" "}
              <span className="font-mono text-ink">
                {t("quality.perKloc", { value: health.per_kloc })}
              </span>
              {t("quality.howComputedTail")}
            </p>
            <p className="font-mono text-[11px] text-muted">
              score = 100 · e^-(weighted / (kloc + 2) / 55)
            </p>
          </div>
        </div>
      </section>

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatCard
          label={t("quality.findings")}
          value={data.summary.total}
          hint={t("quality.rulesEvaluated", { count: data.rules.length })}
        />
        <StatCard label={t("quality.errors")} value={data.summary.errors} tone="danger" hint={t("quality.errorsHint")} />
        <StatCard label={t("quality.warnings")} value={data.summary.warnings} tone="warning" hint={t("quality.warningsHint")} />
        <StatCard label={t("quality.information")} value={data.summary.infos} tone="secondary" hint={t("quality.infoHint")} />
      </div>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
        <Section
          title={t("quality.report")}
          subtitle={t("quality.reportHint", { shown: findings.length, total: data.summary.total })}
          dense
          action={
            <div className="flex items-center gap-2">
              <ExportButtons repositoryId={repositoryId} what="findings" />
              <Tabs
                value={tab}
                onChange={setTab}
                tabs={[
                  { id: "findings", label: t("quality.tabFindings") },
                  { id: "rules", label: t("quality.tabRules"), hint: data.rules.length },
                ]}
              />
            </div>
          }
        >
          {tab === "findings" ? (
            <div className="flex flex-col">
              <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
                <div className="segmented">
                  {(["all", "error", "warning", "info"] as SeverityFilter[]).map((option) => (
                    <button
                      key={option}
                      type="button"
                      onClick={() => setSeverity(option)}
                      className={"segmented-item " + (severity === option ? "segmented-item-active" : "")}
                    >
                      {option === "all" ? t("quality.all") : severityLabel(option)}
                    </button>
                  ))}
                </div>
                <label className="flex items-center gap-1.5 rounded-md border border-line bg-card px-2 py-1">
                  <ListFilter className="h-3.5 w-3.5 text-muted" />
                  <select
                    className="max-w-[210px] bg-transparent text-[12px] text-ink outline-none"
                    aria-label={t("quality.rule")}
                    value={rule}
                    onChange={(event) => setRule(event.target.value)}
                  >
                    <option value="all">{t("quality.everyRule")}</option>
                    {ruleIds.map((id) => (
                      <option key={id} value={id}>
                        {ruleDetail(id)?.name ?? id} ({rules[id]})
                      </option>
                    ))}
                  </select>
                </label>
                <label className="flex min-w-[160px] flex-1 items-center gap-1.5 rounded-md border border-line bg-card px-2 py-1">
                  <Search className="h-3.5 w-3.5 text-muted" />
                  <input
                    className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
                    placeholder={t("quality.filterPlaceholder")}
                    value={needle}
                    onChange={(event) => setNeedle(event.target.value)}
                  />
                </label>
              </div>

              <div className="max-h-[52vh] overflow-y-auto">
                {findings.length === 0 ? (
                  <p className="px-4 py-6 text-[11.5px] text-muted">
                    {t("quality.noFilterMatch")}
                  </p>
                ) : (
                  <table className="w-full text-left">
                    <thead className="sticky top-0 z-10 bg-card">
                      <tr className="text-[10.5px] uppercase tracking-[0.09em] text-muted">
                        <th className="px-3 py-2 font-medium">{t("quality.severity")}</th>
                        <th className="px-3 py-2 font-medium">{t("quality.rule")}</th>
                        <th className="px-3 py-2 font-medium">{t("quality.file")}</th>
                        <th className="px-3 py-2 font-medium">{t("quality.line")}</th>
                        <th className="px-3 py-2 font-medium">{t("quality.message")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {findings.map((finding, index) => (
                        <tr
                          key={finding.rule_id + finding.path + finding.line + index}
                          className="table-row group cursor-pointer"
                          onClick={() => {
                            selectFile(finding.path);
                            setView("explorer");
                          }}
                          title={t("quality.openInExplorer")}
                        >
                          <td className="whitespace-nowrap px-3 py-1.5">
                            <Badge tone={finding.severity}>{severityLabel(finding.severity)}</Badge>
                          </td>
                          <td className="whitespace-nowrap px-3 py-1.5 text-[11.5px] text-muted" title={finding.rule_id}>
                            {ruleDetail(finding.rule_id)?.name ?? finding.rule_id}
                          </td>
                          <td className="px-3 py-1.5">
                            <div className="max-w-[250px] truncate font-mono text-[11.5px]">{finding.path}</div>
                          </td>
                          <td className="whitespace-nowrap px-3 py-1.5 font-mono text-[11px] tabular-nums text-muted">{finding.line}</td>
                          <td className="px-3 py-1.5 text-[12px] text-muted">
                            <span className="flex items-center gap-1">
                              <span className="truncate">{finding.message}</span>
                              <ArrowUpRight className="h-3 w-3 shrink-0 opacity-0 transition-opacity duration-150 group-hover:opacity-100" />
                            </span>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            </div>
          ) : (
            <div className="grid gap-2 p-3 sm:grid-cols-2">
              {data.rules.map((definition) => (
                <div
                  key={definition.id}
                  className="rounded-md border border-line bg-canvas/50 p-2.5 transition-colors duration-150 hover:border-muted/40"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-[12.5px] font-medium">{definition.name}</span>
                    <Badge tone={definition.severity}>{severityLabel(definition.severity)}</Badge>
                  </div>
                  <p className="mt-1 font-mono text-[10.5px] text-muted">{definition.id}</p>
                  <p className="mt-1 text-[11px] leading-snug text-muted">{definition.description}</p>
                  <p className="mt-1.5 font-mono text-[10.5px] text-muted">
                    {t("quality.findingsCount", { count: rules[definition.id] ?? 0 })}
                  </p>
                </div>
              ))}
            </div>
          )}
        </Section>

        <Section title={t("quality.byRule")} subtitle={t("quality.byRuleHint")} dense>
          <div className="flex max-h-[336px] flex-col gap-2 overflow-y-auto px-3 py-3">
            {ruleIds.length === 0 ? (
              <p className="text-[11.5px] text-muted">{t("quality.noRuleFinding")}</p>
            ) : (
              ruleIds
                .slice()
                .sort((left, right) => (rules[right] ?? 0) - (rules[left] ?? 0))
                .map((id) => {
                  const count = rules[id] ?? 0;
                  const defined = ruleDetail(id);
                  const tone =
                    defined?.severity === "error" ? "danger" : defined?.severity === "warning" ? "warning" : "primary";
                  return (
                    <button
                      key={id}
                      type="button"
                      onClick={() => {
                        setRule(id);
                        setTab("findings");
                      }}
                      className="text-left"
                      title={t("quality.showOnly", { rule: id })}
                    >
                      <div className="mb-1 flex items-center justify-between gap-2 text-[11px]">
                        <span className="truncate text-muted">{defined?.name ?? id}</span>
                        <span className="font-mono tabular-nums">{count}</span>
                      </div>
                      <Meter value={count / severityTotal} tone={tone} />
                    </button>
                  );
                })
            )}
          </div>
        </Section>
      </div>
    </div>
  );
}
