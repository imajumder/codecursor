import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Search } from "lucide-react";
import { api, errorMessage } from "../api";
import { AskAssistant, Badge, Empty, ErrorBox, Metric, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

/**
 * Code Archaeology: the stored Git history of one file with churn,
 * contributors, co-changes and graph relationships. File-level only.
 */
export default function Archaeology({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const selectedFile = useApp((state) => state.selectedFile);
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const [needle, setNeedle] = useState("");
  const [path, setPath] = useState(selectedFile ?? "");
  const [selectedCommit, setSelectedCommit] = useState<string | null>(null);

  const files = useQuery({
    queryKey: ["files", repositoryId, null, "path"],
    queryFn: () => api.files(repositoryId, null, "path", 500),
  });
  const history = useQuery({
    queryKey: ["archaeology", repositoryId, path],
    queryFn: () => api.archaeology(repositoryId, path),
    enabled: path.length > 0,
  });
  const diff = useQuery({
    queryKey: ["archaeology-diff", repositoryId, path, selectedCommit],
    queryFn: () => api.archaeologyDiff(repositoryId, path, selectedCommit!),
    enabled: selectedCommit !== null,
  });

  const data = history.data;
  const filtered = (files.data ?? []).filter(
    (file) =>
      needle.trim() === "" || file.path.toLowerCase().includes(needle.trim().toLowerCase()),
  );

  function open(target: string) {
    selectFile(target);
    setView("explorer");
  }

  function PathList({ entries }: { entries: string[] }) {
    if (entries.length === 0) return <p className="text-[10px] text-muted">–</p>;
    return (
      <ul className="flex max-h-28 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
        {entries.map((entry) => (
          <li key={entry}>
            <button
              type="button"
              className="w-full truncate text-left hover:text-primary"
              title={entry}
              onClick={() => open(entry)}
            >
              {entry}
            </button>
          </li>
        ))}
      </ul>
    );
  }

  return (
    <div className="grid gap-4 xl:grid-cols-[300px_minmax(0,1fr)_320px]">
      <Section
        title={t("archaeology.files")}
        subtitle={t("archaeology.filesHint")}
        dense
        className="self-start xl:sticky xl:top-4"
      >
        <div className="border-b border-line p-2">
          <label className="flex items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
            <Search className="h-3.5 w-3.5 text-muted" />
            <input
              className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
              placeholder={t("archaeology.filter")}
              value={needle}
              onChange={(event) => setNeedle(event.target.value)}
            />
          </label>
        </div>
        {files.isLoading ? (
          <div className="p-3">
            <Spinner label={t("explorer.loadingFiles")} />
          </div>
        ) : (
          <ul className="max-h-[520px] overflow-y-auto">
            {filtered.map((file) => (
              <li key={file.path}>
                <button
                  type="button"
                  onClick={() => setPath(file.path)}
                  className={
                    "flex w-full items-center gap-2 border-b border-line/60 px-3 py-1.5 text-left transition-colors " +
                    (file.path === path
                      ? "bg-elevated text-ink"
                      : "text-muted hover:bg-elevated/40 hover:text-ink")
                  }
                >
                  <span className="min-w-0 flex-1 truncate font-mono text-[11px]">{file.path}</span>
                  <span className="shrink-0 font-mono text-[9.5px]">{file.line_count}l</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </Section>

      <div className="flex min-w-0 flex-col gap-4">
        {!path ? (
          <Empty title={t("archaeology.emptyTitle")} message={t("archaeology.emptyHint")} />
        ) : history.isLoading ? (
          <Spinner label={t("archaeology.loading")} />
        ) : history.isError ? (
          <ErrorBox message={errorMessage(history.error)} />
        ) : data ? (
          <>
            <section className="panel">
              <div className="flex flex-wrap items-center gap-x-8 gap-y-3 p-4">
                <div className="min-w-0 flex-1">
                  <span className="eyebrow">{data.repository}</span>
                  <p className="truncate font-mono text-[13px] text-ink" title={data.path}>
                    {data.path}
                  </p>
                  <p className="mt-0.5 text-[10px] text-muted">{data.last_committed_at ?? "–"}</p>
                </div>
                {!data.indexed ? <Badge tone="warning">{t("archaeology.notIndexed")}</Badge> : null}
                <Metric label={t("archaeology.commits")} value={data.commits} tone="primary" />
                <Metric label={t("archaeology.insertions")} value={data.insertions} tone="success" />
                <Metric label={t("archaeology.deletions")} value={data.deletions} tone="danger" />
                <AskAssistant
                  kind="archaeology"
                  subject={data.path}
                  question={t("assistant.askArchaeology", { path: data.path })}
                />
              </div>
            </section>

            <Section
              title={t("archaeology.timeline")}
              subtitle={t("archaeology.timelineHint")}
              dense
            >
              {data.history.length === 0 ? (
                <p className="px-4 py-4 text-[11.5px] text-muted">{t("archaeology.noHistory")}</p>
              ) : (
                <ul className="flex flex-col px-3 py-2">
                  {data.history.map((commit, index) => (
                    <li key={commit.sha} className="relative py-1 pl-6">
                      {index === data.history.length - 1 ? null : (
                        <span className="absolute bottom-0 left-[7px] top-4 w-px bg-line" />
                      )}
                      <span
                        className={
                          "absolute left-[3px] top-[13px] h-2.5 w-2.5 rounded-full border " +
                          (index === 0 ? "border-primary bg-primary" : "border-muted/60 bg-card")
                        }
                      />
                      <div className="flex min-w-0 items-center gap-2">
                        <button
                          type="button"
                          className="shrink-0 font-mono text-[10.5px] text-primary hover:underline"
                          title={t("archaeology.openDiff")}
                          onClick={() => setSelectedCommit(commit.sha)}
                        >
                          {commit.sha.slice(0, 7)}
                        </button>
                        <span className="min-w-0 flex-1 truncate text-[11.5px] text-ink">
                          {commit.summary}
                        </span>
                        <Badge
                          tone={
                            commit.change_type === "added"
                              ? "resolved"
                              : commit.change_type === "deleted"
                                ? "error"
                                : "warning"
                          }
                        >
                          {commit.change_type}
                        </Badge>
                      </div>
                      <div className="mt-0.5 flex min-w-0 items-center gap-3 text-[10px] text-muted">
                        <span className="truncate">{commit.author}</span>
                        <span className="shrink-0 font-mono">{commit.committed_at.slice(0, 10)}</span>
                        <span className="ml-auto shrink-0 font-mono text-success">
                          +{commit.insertions}
                        </span>
                        <span className="shrink-0 font-mono text-danger">−{commit.deletions}</span>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </Section>

            {selectedCommit ? (
              <Section
                title={t("archaeology.diff")}
                subtitle={selectedCommit.slice(0, 7)}
                dense
                action={
                  <button
                    type="button"
                    className="btn h-6 px-2 text-[10px]"
                    onClick={() => setSelectedCommit(null)}
                  >
                    {t("archaeology.closeDiff")}
                  </button>
                }
              >
                {diff.isLoading ? (
                  <div className="p-3">
                    <Spinner label={t("archaeology.loading")} />
                  </div>
                ) : diff.isError ? (
                  <div className="p-3">
                    <ErrorBox message={errorMessage(diff.error)} />
                  </div>
                ) : diff.data ? (
                  <>
                    <pre className="max-h-80 overflow-auto px-3 py-2 font-mono text-[10px] leading-relaxed">
                      {diff.data.diff.split("\n").map((line, index) => (
                        <div
                          key={index}
                          className={
                            line.startsWith("+++") || line.startsWith("---")
                              ? "text-muted"
                              : line.startsWith("+")
                                ? "text-success"
                                : line.startsWith("-")
                                  ? "text-danger"
                                  : line.startsWith("@@")
                                    ? "text-primary"
                                    : "text-muted"
                          }
                        >
                          {line || " "}
                        </div>
                      ))}
                    </pre>
                    {diff.data.truncated ? (
                      <p className="px-3 pb-2 text-[10px] text-warning">
                        {t("archaeology.diffTruncated")}
                      </p>
                    ) : null}
                  </>
                ) : null}
              </Section>
            ) : null}
          </>
        ) : null}
      </div>

      <div className="flex min-w-0 flex-col gap-4">
        {data ? (
          <>
            <Section title={t("archaeology.introduction")} dense>
              {data.introduction ? (
                <div className="p-3 text-[11px]">
                  <p className="font-mono text-[10.5px] text-primary">
                    {data.introduction.sha.slice(0, 7)}
                  </p>
                  <p className="mt-0.5 text-ink">{data.introduction.summary}</p>
                  <p className="mt-0.5 text-[10px] text-muted">
                    {data.introduction.author} · {data.introduction.committed_at.slice(0, 10)}
                  </p>
                </div>
              ) : (
                <p className="px-3 py-3 text-[11px] text-muted">–</p>
              )}
            </Section>

            <Section title={t("archaeology.contributors")} dense>
              {data.contributors.length === 0 ? (
                <p className="px-3 py-3 text-[11px] text-muted">–</p>
              ) : (
                <ul className="flex flex-col gap-1 p-3">
                  {data.contributors.map((entry) => (
                    <li key={entry.author} className="flex items-center gap-2 text-[10.5px] text-muted">
                      <span className="min-w-0 flex-1 truncate">{entry.author}</span>
                      <span className="shrink-0 font-mono">{entry.commits}</span>
                      <span className="h-1 w-16 shrink-0 overflow-hidden rounded-full bg-line">
                        <span
                          className="block h-full rounded-full bg-primary"
                          style={{ width: entry.share * 100 + "%" }}
                        />
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </Section>

            <Section title={t("archaeology.coChanges")} dense>
              {data.co_changes.length === 0 ? (
                <p className="px-3 py-3 text-[11px] text-muted">–</p>
              ) : (
                <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto p-3">
                  {data.co_changes.slice(0, 20).map((pair) => (
                    <li
                      key={pair.left + pair.right}
                      className="flex min-w-0 items-center gap-1.5 text-[10px] text-muted"
                    >
                      <span className="truncate font-mono">
                        {pair.left === data.path ? pair.right : pair.left}
                      </span>
                      <span className="ml-auto shrink-0 font-mono">{pair.commits}x</span>
                    </li>
                  ))}
                </ul>
              )}
            </Section>

            <Section title={t("archaeology.renames")} dense>
              {data.renames.length === 0 ? (
                <p className="px-3 py-3 text-[11px] text-muted">{t("archaeology.noRenames")}</p>
              ) : (
                <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto p-3">
                  {data.renames.map((rename) => (
                    <li key={rename.commit + rename.from} className="text-[10px] text-muted">
                      <span className="font-mono text-primary">{rename.commit.slice(0, 7)}</span>{" "}
                      <span className="font-mono">{rename.from}</span> →{" "}
                      <span className="font-mono text-ink">{rename.to}</span>
                    </li>
                  ))}
                </ul>
              )}
            </Section>

            <Section title={t("archaeology.relationships")} dense>
              <div className="flex flex-col gap-2 p-3">
                <div>
                  <p className="overline mb-1">{t("archaeology.dependencies")}</p>
                  <PathList entries={data.dependencies} />
                </div>
                <div>
                  <p className="overline mb-1">{t("archaeology.dependents")}</p>
                  <PathList entries={data.dependents} />
                </div>
              </div>
            </Section>

            <Section title={t("archaeology.limitations")} dense>
              <ul className="list-disc space-y-1 px-3 py-3 pl-6 text-[10px] leading-snug text-muted">
                {data.limitations.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </Section>
          </>
        ) : null}
      </div>
    </div>
  );
}
