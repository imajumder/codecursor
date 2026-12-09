import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowUpRight, CheckCircle2, ListFilter, Search, X } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Meter, Section, Spinner, Tabs } from "../components";
import { ExportButtons } from "../export";
import { useI18n } from "../i18n";
import { useApp } from "../store";

type QualityTab = "findings" | "rules";
type SeverityFilter = "all" | "error" | "warning" | "info";
type RuleGroup = "structure" | "coupling" | "dependencies" | "hygiene";

const SEVERITY_KEY: Record<string, string> = {
  error: "severity.error",
  warning: "severity.warning",
  info: "severity.info",
};

const SEVERITY_WEIGHT: Record<string, number> = { error: 4, warning: 2, info: 1 };
const SEVERITY_RANK: Record<string, number> = { error: 0, warning: 1, info: 2 };
const SEVERITY_DOT: Record<string, string> = {
  error: "bg-danger",
  warning: "bg-warning",
  info: "bg-primary",
};

const RULE_GROUPS: { id: RuleGroup; labelKey: string }[] = [
  { id: "structure", labelKey: "quality.groupStructure" },
  { id: "coupling", labelKey: "quality.groupCoupling" },
  { id: "dependencies", labelKey: "quality.groupDependencies" },
  { id: "hygiene", labelKey: "quality.groupHygiene" },
];

/** Which section of the rule catalogue a rule belongs to. */
const RULE_GROUP: Record<string, RuleGroup> = {
  "large-file": "structure",
  "long-function": "structure",
  "god-object": "structure",
  "high-fan-in": "coupling",
  "high-fan-out": "coupling",
  "dependency-cycle": "dependencies",
  "unresolved-import": "dependencies",
  "parse-error": "dependencies",
  "unused-export": "hygiene",
  "orphan-file": "hygiene",
  hotspot: "hygiene",
  "secret-exposure": "hygiene",
};

/** One actionable sentence per rule; the fallback stays generic but honest. */
const RECOMMENDATION_KEY: Record<string, string> = {
  "dependency-cycle": "quality.recCycle",
  "unresolved-import": "quality.recUnresolved",
  "parse-error": "quality.recParse",
  "large-file": "quality.recLargeFile",
  "long-function": "quality.recLongFunction",
  "high-fan-in": "quality.recFanIn",
  "high-fan-out": "quality.recFanOut",
  "god-object": "quality.recGodObject",
  "unused-export": "quality.recUnusedExport",
  "orphan-file": "quality.recOrphan",
  hotspot: "quality.recHotspot",
  "secret-exposure": "quality.recSecret",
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

  // Findings per rule and file, so each recommendation can name its worst file.
  const filesByRule = useMemo(() => {
    const map = new Map<string, Map<string, number>>();
    for (const finding of data?.findings ?? []) {
      const byPath = map.get(finding.rule_id) ?? new Map<string, number>();
      byPath.set(finding.path, (byPath.get(finding.path) ?? 0) + 1);
      map.set(finding.rule_id, byPath);
    }
    return map;
  }, [data?.findings]);

  if (view.isLoading) return <Spinner label={t("quality.loading")} />;
  if (view.isError) return <ErrorBox message={errorMessage(view.error)} />;
  if (!data) return null;

  const health = data.health;
  const scoreTone =
    health.score >= 90 ? "success" : health.score >= 70 ? "primary" : health.score >= 50 ? "warning" : "danger";
  const severityTotal = Math.max(1, data.summary.total);
  const severityLabel = (value: string) =>
    SEVERITY_KEY[value] ? t(SEVERITY_KEY[value]) : value;
  const ruleDetail = (id: string) => data.rules.find((entry) => entry.id === id);
  const maxRuleCount = Math.max(1, ...ruleIds.map((id) => rules[id] ?? 0));

  const severityParts = [
    { id: "error", count: data.summary.errors, bar: "bg-danger", label: t("quality.errors"), weight: "x4" },
    { id: "warning", count: data.summary.warnings, bar: "bg-warning", label: t("quality.warnings"), weight: "x2" },
    { id: "info", count: data.summary.infos, bar: "bg-primary", label: t("quality.information"), weight: "x1" },
  ];

  const findings = data.findings
    .filter((finding) => {
      if (severity !== "all" && finding.severity !== severity) return false;
      if (rule !== "all" && finding.rule_id !== rule) return false;
      const text = needle.trim().toLowerCase();
      if (!text) return true;
      return (
        finding.path.toLowerCase().includes(text) ||
        finding.message.toLowerCase().includes(text) ||
        finding.rule_id.toLowerCase().includes(text)
      );
    })
    .sort(
      (left, right) =>
        (SEVERITY_RANK[left.severity] ?? 3) - (SEVERITY_RANK[right.severity] ?? 3) ||
        left.path.localeCompare(right.path) ||
        left.line - right.line,
    );

  const filtersActive = severity !== "all" || rule !== "all" || needle.trim() !== "";

  const recommendations = ruleIds
    .map((id) => {
      const definition = ruleDetail(id);
      const byPath = filesByRule.get(id);
      let worst: { path: string; count: number } | null = null;
      for (const [path, count] of byPath ?? []) {
        if (!worst || count > worst.count) worst = { path, count };
      }
      const entrySeverity = definition?.severity ?? "info";
      return {
        id,
        name: definition?.name ?? id,
        severity: entrySeverity,
        count: rules[id] ?? 0,
        files: byPath?.size ?? 0,
        worst,
        impact: (rules[id] ?? 0) * (SEVERITY_WEIGHT[entrySeverity] ?? 1),
      };
    })
    .filter((entry) => entry.count > 0)
    .sort((left, right) => right.impact - left.impact)
    .slice(0, 5);

  const groupedRules = RULE_GROUPS.map((group) => ({
    ...group,
    rules: data.rules.filter((definition) => (RULE_GROUP[definition.id] ?? "hygiene") === group.id),
  }));

  function openFinding(path: string, line?: number) {
    selectFile(path, line ?? null);
    setView("explorer");
  }

  function focusRule(id: string) {
    setRule(id);
    setTab("findings");
  }

  return (
    <div className="flex flex-col gap-4">
      {/* Score band: the number, its severity mix and the method behind it. */}
      <section className="panel">
        <div className="grid gap-5 p-4 md:grid-cols-[210px_minmax(0,1fr)_minmax(0,1fr)]">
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

          <div className="flex flex-col justify-center gap-2.5 md:border-r md:border-line md:pr-5">
            <div className="flex items-baseline justify-between">
              <span className="eyebrow">{t("quality.distribution")}</span>
              <span className="font-mono text-[11px] tabular-nums text-muted">{data.summary.total}</span>
            </div>
            <div
              className="flex h-2 gap-px overflow-hidden rounded-full bg-line"
              role="img"
              aria-label={t("quality.distributionHint")}
            >
              {severityParts.map((part) =>
                part.count > 0 ? (
                  <div
                    key={part.id}
                    className={part.bar}
                    style={{ width: ((part.count / severityTotal) * 100).toFixed(2) + "%" }}
                    title={`${part.label}: ${part.count}`}
                  />
                ) : null,
              )}
            </div>
            {severityParts.map((part) => (
              <div key={part.id} className="flex items-center justify-between gap-2 text-[11px]">
                <span className="flex items-center gap-1.5 text-muted">
                  <span className={"h-1.5 w-1.5 rounded-full " + part.bar} />
                  {part.label}
                  <span className="font-mono text-muted/70">{part.weight}</span>
                </span>
                <span className="font-mono tabular-nums text-ink">{part.count}</span>
              </div>
            ))}
            <div className="flex items-center justify-between border-t border-line/60 pt-1.5 text-[11px] text-muted">
              <span>{t("quality.weightedFindings")}</span>
              <span className="font-mono tabular-nums text-ink">{health.weighted}</span>
            </div>
          </div>

          <div className="flex flex-col justify-center gap-2">
            <span className="eyebrow">{t("quality.howComputed")}</span>
            <p className="text-[11.5px] leading-relaxed text-muted">
              {t("quality.howComputedHint")}{" "}
              <span className="font-mono text-ink">
                {t("quality.perKloc", { value: health.per_kloc })}
              </span>
              {t("quality.howComputedTail")}
            </p>
            <p className="rounded-[6px] border border-line bg-canvas/60 px-2 py-1 font-mono text-[10.5px] text-muted">
              score = 100 · e^-(weighted / (kloc + 2) / 55)
            </p>
          </div>
        </div>
      </section>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_330px]">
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
                <label className="flex items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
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
                <label className="flex min-w-[160px] flex-1 items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
                  <Search className="h-3.5 w-3.5 text-muted" />
                  <input
                    className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
                    placeholder={t("quality.filterPlaceholder")}
                    value={needle}
                    onChange={(event) => setNeedle(event.target.value)}
                  />
                </label>
                {filtersActive ? (
                  <button
                    type="button"
                    className="btn h-7 gap-1 px-2 text-[11.5px]"
                    onClick={() => {
                      setSeverity("all");
                      setRule("all");
                      setNeedle("");
                    }}
                  >
                    <X className="h-3 w-3" /> {t("quality.clearFilters")}
                  </button>
                ) : null}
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
                          tabIndex={0}
                          className="table-row group cursor-pointer"
                          onClick={() => openFinding(finding.path, finding.line)}
                          onKeyDown={(event) => {
                            if (event.key === "Enter" || event.key === " ") {
                              event.preventDefault();
                              openFinding(finding.path, finding.line);
                            }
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
            <div className="flex max-h-[52vh] flex-col gap-4 overflow-y-auto p-3">
              {groupedRules.map((group) => (
                <div key={group.id}>
                  <div className="mb-1.5 flex items-center justify-between">
                    <span className="overline">{t(group.labelKey)}</span>
                    <span className="font-mono text-[10.5px] text-muted">{group.rules.length}</span>
                  </div>
                  <div className="grid gap-2 sm:grid-cols-2">
                    {group.rules.map((definition) => {
                      const count = rules[definition.id] ?? 0;
                      return (
                        <button
                          key={definition.id}
                          type="button"
                          disabled={count === 0}
                          onClick={() => focusRule(definition.id)}
                          title={count > 0 ? t("quality.showOnly", { rule: definition.name }) : undefined}
                          className={
                            "rounded-[7px] border p-2.5 text-left transition-colors duration-150 " +
                            (count > 0
                              ? "border-line bg-canvas/40 hover:border-muted/40 hover:bg-elevated/40"
                              : "cursor-default border-line/60 bg-canvas/20 opacity-60")
                          }
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="truncate text-[12.5px] font-medium text-ink">{definition.name}</span>
                            <Badge tone={definition.severity}>{severityLabel(definition.severity)}</Badge>
                          </div>
                          <p className="mt-0.5 font-mono text-[10.5px] text-muted">{definition.id}</p>
                          <p className="mt-1 text-[11px] leading-snug text-muted">{definition.description}</p>
                          <p className={"mt-1.5 font-mono text-[10.5px] " + (count > 0 ? "text-ink" : "text-muted")}>
                            {count > 0 ? t("quality.findingsCount", { count }) : t("quality.ruleClean")}
                          </p>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          )}
        </Section>

        <div className="flex min-w-0 flex-col gap-4">
          <Section title={t("quality.fixFirst")} subtitle={t("quality.fixFirstHint")} dense>
            <div className="flex flex-col divide-y divide-line/70">
              {recommendations.length === 0 ? (
                <div className="flex items-start gap-2 px-3 py-4 text-[11.5px] leading-snug text-muted">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-success" />
                  {t("quality.fixFirstEmpty")}
                </div>
              ) : (
                recommendations.map((entry) => (
                  <button
                    key={entry.id}
                    type="button"
                    onClick={() => focusRule(entry.id)}
                    title={t("quality.showOnly", { rule: entry.name })}
                    className="group flex flex-col gap-1 px-3 py-2.5 text-left transition-colors duration-150 hover:bg-elevated/40"
                  >
                    <span className="flex items-center gap-2">
                      <span className={"h-1.5 w-1.5 shrink-0 rounded-full " + (SEVERITY_DOT[entry.severity] ?? "bg-muted")} />
                      <span className="min-w-0 flex-1 truncate text-[12px] font-medium text-ink">{entry.name}</span>
                      <span className="font-mono text-[11px] tabular-nums text-muted">{entry.count}</span>
                      <ArrowUpRight className="h-3 w-3 text-muted opacity-0 transition-opacity duration-150 group-hover:opacity-100" />
                    </span>
                    <span className="text-[11px] leading-snug text-muted">
                      {t(RECOMMENDATION_KEY[entry.id] ?? "quality.recGeneric")}
                    </span>
                    {entry.worst ? (
                      <span className="truncate font-mono text-[10px] text-muted/80">
                        {t("quality.topFile", { path: entry.worst.path })} · {t("quality.ruleFiles", { count: entry.files })}
                      </span>
                    ) : null}
                  </button>
                ))
              )}
            </div>
          </Section>

          <Section title={t("quality.byRule")} subtitle={t("quality.byRuleHint")} dense>
            <div className="flex max-h-[336px] flex-col gap-2.5 overflow-y-auto px-3 py-3">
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
                        onClick={() => focusRule(id)}
                        className="group text-left"
                        title={t("quality.showOnly", { rule: defined?.name ?? id })}
                      >
                        <div className="mb-1 flex items-center justify-between gap-2 text-[11px]">
                          <span className="flex min-w-0 items-center gap-1.5 text-muted transition-colors group-hover:text-ink">
                            <span className={"h-1.5 w-1.5 shrink-0 rounded-full " + (SEVERITY_DOT[defined?.severity ?? ""] ?? "bg-muted")} />
                            <span className="truncate">{defined?.name ?? id}</span>
                          </span>
                          <span className="font-mono tabular-nums text-ink">{count}</span>
                        </div>
                        <Meter value={count / maxRuleCount} tone={tone} />
                      </button>
                    );
                  })
              )}
            </div>
          </Section>
        </div>
      </div>
    </div>
  );
}
