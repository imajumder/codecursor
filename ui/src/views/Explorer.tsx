import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { MonacoEditor } from "../MonacoEditor";
import { api, errorMessage, type FileRecord } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";
import { useApp } from "../store";

const MONACO_LANGUAGE: Record<string, string> = {
  rust: "rust",
  typescript: "typescript",
  tsx: "typescript",
  javascript: "javascript",
  jsx: "javascript",
  python: "python",
  json: "json",
  markdown: "markdown",
  css: "css",
  scss: "scss",
  html: "html",
  shell: "shell",
  yaml: "yaml",
  sql: "sql",
  toml: "ini",
  other: "plaintext",
};

const SORTS = [
  { id: "path", label: "Path" },
  { id: "lines", label: "Lines" },
  { id: "size", label: "Size" },
  { id: "dependents", label: "Dependents" },
  { id: "dependencies", label: "Dependencies" },
];

export default function Explorer({ repositoryId }: { repositoryId: number }) {
  const { selectedFile, selectFile } = useApp();
  const [language, setLanguage] = useState<string>("");
  const [sort, setSort] = useState<string>("dependents");
  const [needle, setNeedle] = useState("");

  const files = useQuery({
    queryKey: ["files", repositoryId, language, sort],
    queryFn: () => api.files(repositoryId, language || null, sort, 500),
  });

  const detail = useQuery({
    queryKey: ["file-detail", repositoryId, selectedFile],
    queryFn: () => api.fileDetail(repositoryId, selectedFile!, 3),
    enabled: selectedFile !== null,
  });

  const source = useQuery({
    queryKey: ["file-source", repositoryId, selectedFile],
    queryFn: () => api.fileSource(repositoryId, selectedFile!),
    enabled: selectedFile !== null,
  });

  const filtered = useMemo<FileRecord[]>(() => {
    const rows = files.data ?? [];
    const term = needle.trim().toLowerCase();
    if (!term) return rows;
    return rows.filter((row) => row.path.toLowerCase().includes(term));
  }, [files.data, needle]);

  const languages = useMemo(() => {
    const seen = new Set<string>();
    (files.data ?? []).forEach((row) => seen.add(row.language));
    return Array.from(seen).sort();
  }, [files.data]);

  return (
    <div className="grid gap-4 xl:grid-cols-[380px_minmax(0,1fr)]">
      <div className="flex flex-col gap-3">
        <div className="flex gap-2">
          <input
            className="input"
            placeholder="Filter files"
            value={needle}
            onChange={(event) => setNeedle(event.target.value)}
          />
        </div>
        <div className="flex gap-2">
          <select className="input" value={language} onChange={(event) => setLanguage(event.target.value)}>
            <option value="">All languages</option>
            {languages.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
          <select className="input" value={sort} onChange={(event) => setSort(event.target.value)}>
            {SORTS.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.label}
              </option>
            ))}
          </select>
        </div>
        <div className="panel max-h-[640px] overflow-y-auto">
          {files.isLoading ? (
            <div className="p-4"><Spinner label="Loading files" /></div>
          ) : files.isError ? (
            <div className="p-4"><ErrorBox message={errorMessage(files.error)} /></div>
          ) : filtered.length === 0 ? (
            <p className="p-4 text-xs text-muted">No indexed files match the filter.</p>
          ) : (
            <ul>
              {filtered.map((file) => {
                const active = file.path === selectedFile;
                return (
                  <li key={file.path}>
                    <button
                      type="button"
                      onClick={() => selectFile(file.path)}
                      className={
                        "flex w-full items-center justify-between gap-2 border-b border-line/60 px-3 py-2 text-left text-xs " +
                        (active ? "bg-primary/10 text-white" : "text-muted hover:bg-sidebar hover:text-ink")
                      }
                    >
                      <span className="truncate font-mono">{file.path}</span>
                      <span className="shrink-0 text-[10px]">
                        {file.language} · {file.line_count}l
                        {file.cycle_member ? " · cycle" : ""}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>

      <div className="flex min-w-0 flex-col gap-4">
        {selectedFile === null ? (
          <Section title="Code explorer" subtitle="Select a file to see its symbols, imports and source">
            <p className="text-xs text-muted">
              Files are listed from the index snapshot. Choosing one shows the parsed symbols, every import with its
              resolution status, and the file contents read from disk on demand.
            </p>
          </Section>
        ) : (
          <>
            <Section
              title={selectedFile}
              subtitle={
                detail.data
                  ? detail.data.file.language +
                    " · " +
                    detail.data.file.line_count +
                    " lines · " +
                    detail.data.file.symbol_count +
                    " symbols · " +
                    detail.data.file.dependent_count +
                    " dependents"
                  : "Loading file intelligence"
              }
              action={detail.data ? <Badge tone="resolved">{detail.data.file.parse_status}</Badge> : null}
            >
              {detail.isLoading ? <Spinner label="Loading detail" /> : null}
              {detail.isError ? <ErrorBox message={errorMessage(detail.error)} /> : null}
              {detail.data ? (
                <div className="grid gap-4 lg:grid-cols-2">
                  <div>
                    <h3 className="mb-2 text-xs uppercase tracking-wide text-muted">Symbols</h3>
                    <ul className="max-h-48 overflow-y-auto text-xs">
                      {detail.data.symbols.length === 0 ? (
                        <li className="text-muted">No symbols parsed for this file.</li>
                      ) : (
                        detail.data.symbols.map((symbol) => (
                          <li key={symbol.id} className="flex justify-between gap-2 py-0.5">
                            <span className="truncate font-mono">{symbol.qualified_name}</span>
                            <span className="shrink-0 text-muted">
                              {symbol.kind} · {symbol.line_start}
                            </span>
                          </li>
                        ))
                      )}
                    </ul>
                  </div>
                  <div>
                    <h3 className="mb-2 text-xs uppercase tracking-wide text-muted">Imports</h3>
                    <ul className="max-h-48 overflow-y-auto text-xs">
                      {detail.data.imports.length === 0 ? (
                        <li className="text-muted">No imports found.</li>
                      ) : (
                        detail.data.imports.map((record) => (
                          <li key={record.id} className="flex items-center justify-between gap-2 py-0.5">
                            <span className="truncate font-mono">{record.specifier}</span>
                            <Badge tone={record.status}>{record.status}</Badge>
                          </li>
                        ))
                      )}
                    </ul>
                  </div>
                </div>
              ) : null}
            </Section>

            <Section
              title="Dependents and dependencies"
              subtitle="Derived from resolved imports only"
              action={
                detail.data ? (
                  <span className="chip">{detail.data.impact.total_affected} affected at depth 3</span>
                ) : null
              }
            >
              {detail.data ? (
                <div className="grid gap-4 lg:grid-cols-2 text-xs">
                  <div>
                    <h3 className="mb-1 uppercase tracking-wide text-muted">Imported by</h3>
                    <ul className="max-h-32 overflow-y-auto font-mono">
                      {detail.data.dependents.length === 0 ? (
                        <li className="text-muted">No indexed file imports this one.</li>
                      ) : (
                        detail.data.dependents.map((path) => (
                          <li key={path}>
                            <button type="button" className="hover:text-primary" onClick={() => selectFile(path)}>
                              {path}
                            </button>
                          </li>
                        ))
                      )}
                    </ul>
                  </div>
                  <div>
                    <h3 className="mb-1 uppercase tracking-wide text-muted">Imports</h3>
                    <ul className="max-h-32 overflow-y-auto font-mono">
                      {detail.data.dependencies.length === 0 ? (
                        <li className="text-muted">This file imports nothing indexed.</li>
                      ) : (
                        detail.data.dependencies.map((path) => (
                          <li key={path}>
                            <button type="button" className="hover:text-primary" onClick={() => selectFile(path)}>
                              {path}
                            </button>
                          </li>
                        ))
                      )}
                    </ul>
                  </div>
                </div>
              ) : null}
            </Section>

            <div className="panel overflow-hidden">
              <div className="flex items-center justify-between border-b border-line px-4 py-2 text-xs text-muted">
                <span>Source</span>
                <span>
                  {source.data
                    ? source.data.total_lines +
                      " lines · " +
                      Math.round(source.data.bytes / 1024) +
                      " KiB" +
                      (source.data.truncated ? " · truncated" : "")
                    : ""}
                </span>
              </div>
              <div className="h-[420px]">
                {source.isLoading ? <div className="p-4"><Spinner label="Reading file" /></div> : null}
                {source.isError ? (
                  <div className="p-4"><ErrorBox message={errorMessage(source.error)} /></div>
                ) : null}
                {source.data ? (
                  <MonacoEditor
                    height="420px"
                    theme="vs-dark"
                    language={MONACO_LANGUAGE[source.data.language] ?? "plaintext"}
                    value={source.data.lines.join("\n")}
                    options={{
                      readOnly: true,
                      minimap: { enabled: false },
                      fontSize: 12,
                      scrollBeyondLastLine: false,
                      renderLineHighlight: "none",
                    }}
                  />
                ) : null}
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
