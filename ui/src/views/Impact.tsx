import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

export default function Impact({ repositoryId }: { repositoryId: number }) {
  const { selectedFile, depth, setDepth } = useApp();
  const { t } = useI18n();
  const [path, setPath] = useState(selectedFile ?? "");
  const [submitted, setSubmitted] = useState(selectedFile ?? "");
  const [bulkText, setBulkText] = useState("");
  const [bulkSubmitted, setBulkSubmitted] = useState<string[]>([]);
  const [renameTo, setRenameTo] = useState("");
  const [renameSubmitted, setRenameSubmitted] = useState("");

  useEffect(() => {
    if (selectedFile && selectedFile !== submitted) {
      setPath(selectedFile);
      setSubmitted(selectedFile);
    }
  }, [selectedFile, submitted]);

  const report = useQuery({
    queryKey: ["impact", repositoryId, submitted, depth],
    queryFn: () => api.impact(repositoryId, submitted, depth),
    enabled: submitted.trim().length > 0,
  });

  const removal = useQuery({
    queryKey: ["removal", repositoryId, submitted],
    queryFn: () => api.removal(repositoryId, submitted),
    enabled: submitted.trim().length > 0,
    retry: false,
  });

  const bulk = useQuery({
    queryKey: ["removal-many", repositoryId, bulkSubmitted],
    queryFn: () => api.removalMany(repositoryId, bulkSubmitted),
    enabled: bulkSubmitted.length > 0,
    retry: false,
  });

  const rename = useQuery({
    queryKey: ["rename", repositoryId, submitted, renameSubmitted],
    queryFn: () => api.renameSimulation(repositoryId, submitted, renameSubmitted),
    enabled: submitted.trim().length > 0 && renameSubmitted.trim().length > 0,
    retry: false,
  });

  const depths = report.data ? Object.keys(report.data.by_depth).sort((a, b) => Number(a) - Number(b)) : [];

  return (
    <div className="flex flex-col gap-4">
      <div className="panel-pad flex flex-wrap items-end gap-3">
        <form
          className="flex flex-1 gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            setSubmitted(path.trim());
          }}
        >
          <label className="flex-1">
            <span className="label">{t("impact.filePath")}</span>
            <input
              className="input"
              placeholder="src/core/engine.ts"
              value={path}
              onChange={(event) => setPath(event.target.value)}
            />
          </label>
          <button type="submit" className="btn-primary h-[34px]">
            {t("impact.analyse")}
          </button>
        </form>
        <label>
          <span className="label">{t("impact.depth")}</span>
          <input
            className="input w-24"
            type="number"
            min={1}
            max={12}
            value={depth}
            onChange={(event) => setDepth(Number(event.target.value) || 3)}
          />
        </label>
      </div>

      {submitted.length === 0 ? (
        <Empty
          title={t("impact.emptyTitle")}
          message={t("impact.emptyHint")}
        />
      ) : report.isLoading ? (
        <Spinner label={t("impact.loading")} />
      ) : report.isError ? (
        <ErrorBox message={errorMessage(report.error)} title={t("impact.failed")} />
      ) : (
        <>
          <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">{t("impact.direct")}</p>
              <p className="text-2xl font-semibold text-primary">{report.data!.direct_dependents.length}</p>
            </div>
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">{t("impact.transitive")}</p>
              <p className="text-2xl font-semibold text-secondary">{report.data!.transitive_dependents.length}</p>
            </div>
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">{t("impact.total")}</p>
              <p className="text-2xl font-semibold text-warning">{report.data!.total_affected}</p>
            </div>
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">{t("impact.cyclesOnPath")}</p>
              <p className="text-2xl font-semibold text-danger">{report.data!.cycles.length}</p>
            </div>
          </div>

          <Section title={report.data!.root} subtitle={t("impact.maxDepth", { depth: report.data!.max_depth })}>
            {depths.length === 0 ? (
              <p className="text-xs text-muted">{t("impact.nothingDepends")}</p>
            ) : (
              <div className="flex flex-col gap-3">
                {depths.map((key) => (
                  <div key={key}>
                    <p className="mb-1 text-xs uppercase tracking-wide text-muted">{t("impact.depthLabel", { depth: key })}</p>
                    <ul className="flex flex-col gap-1 font-mono text-xs">
                      {report.data!.by_depth[key].map((file) => (
                        <li key={file} className="rounded border border-line bg-sidebar px-2 py-1">
                          {file}
                        </li>
                      ))}
                    </ul>
                  </div>
                ))}
              </div>
            )}
          </Section>

          {removal.data ? (
            <Section
              title={t("impact.ifDeleted")}
              subtitle={t("impact.ifDeletedHint")}
            >
              <div className="grid gap-3 sm:grid-cols-3">
                <div>
                  <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.brokenEdges")}</p>
                  <p className="font-mono text-xl font-semibold text-danger">{removal.data.broken_edges}</p>
                </div>
                <div>
                  <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.orphanedFiles")}</p>
                  <p className="font-mono text-xl font-semibold text-warning">{removal.data.orphaned.length}</p>
                </div>
                <div>
                  <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.cyclesAffected")}</p>
                  <p className="font-mono text-xl font-semibold text-secondary">{removal.data.cycles_affected}</p>
                </div>
              </div>
              <p className="mt-2 text-[11.5px] text-muted">
                {t("impact.remaining", { files: removal.data.remaining_nodes, edges: removal.data.remaining_edges })}
              </p>
              {removal.data.orphaned.length > 0 ? (
                <ul className="mt-2 flex flex-col gap-1 font-mono text-[11px]">
                  {removal.data.orphaned.map((path) => (
                    <li key={path} className="rounded border border-line bg-sidebar px-2 py-1">
                      {path}
                    </li>
                  ))}
                </ul>
              ) : null}
            </Section>
          ) : null}

          <Section
            title={t("impact.bulkTitle")}
            subtitle={t("impact.bulkHint")}
          >
            <div className="flex flex-col gap-2">
              <textarea
                className="input min-h-[64px] font-mono text-[11.5px]"
                placeholder={"src/core/engine.ts\nsrc/core/parser.ts"}
                value={bulkText}
                onChange={(event) => setBulkText(event.target.value)}
              />
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    setBulkSubmitted(
                      bulkText
                        .split(/[\r\n,]+/)
                        .map((entry) => entry.trim())
                        .filter(Boolean),
                    )
                  }
                  disabled={bulkText.trim().length === 0}
                >
                  {t("impact.simulateDeletion")}
                </button>
                <span className="text-[11px] text-muted">{t("impact.onePathPerLine")}</span>
              </div>
            </div>
            {bulk.isError ? (
              <div className="mt-3">
                <ErrorBox message={errorMessage(bulk.error)} title={t("impact.bulkFailed")} />
              </div>
            ) : null}
            {bulk.data ? (
              <div className="mt-3 flex flex-col gap-2">
                <div className="grid gap-3 sm:grid-cols-3">
                  <div>
                    <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.brokenEdges")}</p>
                    <p className="font-mono text-xl font-semibold text-danger">{bulk.data.broken_edges.length}</p>
                  </div>
                  <div>
                    <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.orphanedFiles")}</p>
                    <p className="font-mono text-xl font-semibold text-warning">{bulk.data.orphaned.length}</p>
                  </div>
                  <div>
                    <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.remainingLabel")}</p>
                    <p className="font-mono text-xl font-semibold text-secondary">
                      {bulk.data.remaining_nodes}
                      <span className="text-[11px] text-muted">
                        {" "}
                        {t("impact.filesEdges", { edges: bulk.data.remaining_edges })}
                      </span>
                    </p>
                  </div>
                </div>
                {bulk.data.orphaned.length > 0 ? (
                  <ul className="flex flex-col gap-1 font-mono text-[11px]">
                    {bulk.data.orphaned.map((entry) => (
                      <li key={entry} className="rounded border border-line bg-sidebar px-2 py-1">
                        {t("impact.orphaned", { path: entry })}
                      </li>
                    ))}
                  </ul>
                ) : null}
              </div>
            ) : null}
          </Section>

          <Section
            title={t("impact.renameTitle")}
            subtitle={t("impact.renameHint")}
          >
            <div className="flex flex-wrap items-end gap-2">
              <label className="min-w-[240px] flex-1">
                <span className="label">{t("impact.newPath")}</span>
                <input
                  className="input"
                  placeholder="src/core/graph.ts"
                  value={renameTo}
                  onChange={(event) => setRenameTo(event.target.value)}
                />
              </label>
              <button
                type="button"
                className="btn"
                onClick={() => setRenameSubmitted(renameTo.trim())}
                disabled={!submitted || renameTo.trim().length === 0}
              >
                {t("impact.simulateRename")}
              </button>
            </div>
            {rename.isError ? (
              <div className="mt-3">
                <ErrorBox message={errorMessage(rename.error)} title={t("impact.renameFailed")} />
              </div>
            ) : null}
            {rename.data ? (
              <div className="mt-3 flex flex-col gap-2">
                <div className="grid gap-3 sm:grid-cols-3">
                  <div>
                    <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.importsToUpdate")}</p>
                    <p className="font-mono text-xl font-semibold text-danger">
                      {rename.data.broken_if_unchanged}
                    </p>
                  </div>
                  <div>
                    <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.dependents")}</p>
                    <p className="font-mono text-xl font-semibold text-secondary">
                      {rename.data.dependents.length}
                    </p>
                  </div>
                  <div>
                    <p className="text-[11px] uppercase tracking-wide text-muted">{t("impact.cyclesAffected")}</p>
                    <p className="font-mono text-xl font-semibold text-warning">
                      {rename.data.cycles_affected}
                    </p>
                  </div>
                </div>
                {rename.data.references.length === 0 ? (
                  <p className="text-[11.5px] text-muted">{t("impact.noStoredImport")}</p>
                ) : (
                  <ul className="flex flex-col gap-1 font-mono text-[11px]">
                    {rename.data.references.map((reference) => (
                      <li
                        key={reference.importer + reference.line + reference.specifier}
                        className="rounded border border-line bg-sidebar px-2 py-1"
                      >
                        <span className="text-muted">
                          {reference.importer}:{reference.line}
                        </span>{" "}
                        {reference.specifier}
                        {reference.proposed_specifier ? (
                          <>
                            {" "}
                            <span className="text-primary">→ {reference.proposed_specifier}</span>
                          </>
                        ) : (
                          <span className="text-warning">
                            {" "}
                            ({reference.reason ?? t("impact.manualUpdate")})
                          </span>
                        )}
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            ) : null}
          </Section>

          {report.data!.cycles.length > 0 ? (
            <Section title={t("impact.cyclesTitle")} subtitle={t("impact.cyclesHint")}>
              <ul className="flex flex-col gap-2 text-xs">
                {report.data!.cycles.map((cycle, index) => (
                  <li key={index} className="rounded border border-danger/40 bg-danger/5 p-2">
                    <Badge tone="error">{cycle.size} files</Badge>
                    <p className="mt-1 break-all font-mono text-[11px] text-muted">{cycle.files.join(" -> ")}</p>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
        </>
      )}
    </div>
  );
}
