import { useQuery } from "@tanstack/react-query";
import { AlertTriangle, Users } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Meter, Section, Spinner, StatCard } from "../components";
import { useI18n } from "../i18n";

/**
 * Ownership and bus factor: how concentrated each file's history is in one
 * person, and which well-depended-on files would be knowledge risks.
 */
export default function Ownership({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const query = useQuery({
    queryKey: ["ownership", repositoryId],
    queryFn: () => api.ownership(repositoryId, 500),
  });

  if (query.isLoading) return <Spinner label={t("ownership.loading")} />;
  if (query.isError) return <ErrorBox message={errorMessage(query.error)} />;
  if (!query.data) return null;

  const data = query.data;
  if (data.files.every((file) => file.commits === 0)) {
    return <Empty title={t("ownership.noHistory")} message={t("ownership.noHistoryHint")} />;
  }

  const authorTotals = new Map<string, number>();
  for (const file of data.files) {
    for (const share of file.authors) {
      authorTotals.set(share.author, (authorTotals.get(share.author) ?? 0) + share.commits);
    }
  }
  const authors = [...authorTotals.entries()].sort((left, right) => right[1] - left[1]);
  const maxAuthor = Math.max(1, ...authors.map(([, commits]) => commits));

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatCard
          label={t("ownership.busFactor")}
          value={data.bus_factor}
          tone={data.bus_factor <= 1 ? "danger" : data.bus_factor <= 2 ? "warning" : "success"}
          hint={t("ownership.busFactorHint")}
          icon={<Users className="h-3.5 w-3.5" />}
        />
        <StatCard
          label={t("ownership.contributors")}
          value={data.contributors}
          tone="secondary"
          hint={t("ownership.contributorsHint")}
        />
        <StatCard
          label={t("ownership.risks")}
          value={data.risky_files.length}
          tone={data.risky_files.length > 0 ? "danger" : "success"}
          hint={t("ownership.risksHint")}
          icon={<AlertTriangle className="h-3.5 w-3.5" />}
        />
        <StatCard
          label={t("ownership.files")}
          value={data.files.length}
          hint={t("ownership.filesHint")}
        />
      </div>

      <Section title={t("ownership.tableTitle")} subtitle={t("ownership.tableHint")} dense>
        <div className="max-h-[60vh] overflow-y-auto">
          <table className="w-full text-left">
            <thead className="sticky top-0 z-10 bg-card">
              <tr className="text-[10.5px] uppercase tracking-[0.09em] text-muted">
                <th className="px-4 py-2 font-medium">{t("ownership.file")}</th>
                <th className="px-3 py-2 font-medium">{t("ownership.topOwner")}</th>
                <th className="w-40 px-3 py-2 font-medium">{t("ownership.share")}</th>
                <th className="px-3 py-2 text-right font-medium">{t("ownership.commits")}</th>
                <th className="px-3 py-2 text-right font-medium">{t("ownership.authors")}</th>
                <th className="px-3 py-2 text-right font-medium">{t("ownership.bus")}</th>
                <th className="px-3 py-2 text-right font-medium">{t("ownership.usedBy")}</th>
              </tr>
            </thead>
            <tbody>
              {data.files.map((file) => (
                <tr key={file.path} className="table-row">
                  <td className="max-w-[340px] px-4 py-1.5">
                    <span className="block truncate font-mono text-[11.5px]" title={file.path}>
                      {file.path}
                    </span>
                  </td>
                  <td className="px-3 py-1.5 text-[11.5px] text-muted">
                    {file.top_author ?? "-"}
                    {file.risk ? (
                      <Badge tone="error">
                        <AlertTriangle className="h-2.5 w-2.5" /> {t("ownership.risk")}
                      </Badge>
                    ) : null}
                  </td>
                  <td className="px-3 py-1.5">
                    <Meter
                      value={file.top_share}
                      tone={file.top_share >= 0.8 ? "danger" : file.top_share >= 0.5 ? "warning" : "success"}
                      label={Math.round(file.top_share * 100) + "%"}
                    />
                  </td>
                  <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.commits}</td>
                  <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.authors.length}</td>
                  <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.bus_factor}</td>
                  <td className="px-3 py-1.5 text-right font-mono text-[11px] tabular-nums">{file.dependents}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Section>

      <Section title={t("ownership.authors")} subtitle={t("ownership.authorsHint")}>
        <div className="flex flex-wrap gap-2">
          {authors.map(([author, commits]) => (
            <span key={author} className="chip">
              {author} · {commits}
              <span className="ml-1 inline-block h-1.5 w-16 overflow-hidden rounded-full bg-line align-middle">
                <span
                  className="block h-full rounded-full bg-primary"
                  style={{ width: Math.min(100, (commits / maxAuthor) * 100) + "%" }}
                />
              </span>
            </span>
          ))}
        </div>
      </Section>
    </div>
  );
}
