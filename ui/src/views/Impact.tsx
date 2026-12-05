import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, errorMessage } from "../api";
import { Badge, Empty, ErrorBox, Section, Spinner } from "../components";
import { useApp } from "../store";

export default function Impact({ repositoryId }: { repositoryId: number }) {
  const { selectedFile, depth, setDepth } = useApp();
  const [path, setPath] = useState(selectedFile ?? "");
  const [submitted, setSubmitted] = useState(selectedFile ?? "");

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
            <span className="label">File path</span>
            <input
              className="input"
              placeholder="src/core/engine.ts"
              value={path}
              onChange={(event) => setPath(event.target.value)}
            />
          </label>
          <button type="submit" className="btn-primary h-[34px]">
            Analyse
          </button>
        </form>
        <label>
          <span className="label">Depth</span>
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
          title="Pick a file to analyse"
          message="Impact analysis walks the resolved import graph backwards to find every file that could be affected by a change."
        />
      ) : report.isLoading ? (
        <Spinner label="Walking the dependency graph" />
      ) : report.isError ? (
        <ErrorBox message={errorMessage(report.error)} title="Impact analysis failed" />
      ) : (
        <>
          <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">Direct dependents</p>
              <p className="text-2xl font-semibold text-primary">{report.data!.direct_dependents.length}</p>
            </div>
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">Transitive dependents</p>
              <p className="text-2xl font-semibold text-secondary">{report.data!.transitive_dependents.length}</p>
            </div>
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">Total affected</p>
              <p className="text-2xl font-semibold text-warning">{report.data!.total_affected}</p>
            </div>
            <div className="panel-pad">
              <p className="text-xs uppercase tracking-wide text-muted">Cycles on path</p>
              <p className="text-2xl font-semibold text-danger">{report.data!.cycles.length}</p>
            </div>
          </div>

          <Section title={report.data!.root} subtitle={"Maximum depth " + report.data!.max_depth}>
            {depths.length === 0 ? (
              <p className="text-xs text-muted">Nothing in the index depends on this file.</p>
            ) : (
              <div className="flex flex-col gap-3">
                {depths.map((key) => (
                  <div key={key}>
                    <p className="mb-1 text-xs uppercase tracking-wide text-muted">Depth {key}</p>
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

          {report.data!.cycles.length > 0 ? (
            <Section title="Cycles" subtitle="Changes can propagate circularly here">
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
