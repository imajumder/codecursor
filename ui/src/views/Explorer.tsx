import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Check, Copy, FileCode } from "lucide-react";
import { MonacoEditor } from "../MonacoEditor";
import { api, errorMessage, type FileRecord } from "../api";
import { Badge, ErrorBox, Section, Spinner, Tabs } from "../components";
import { useI18n } from "../i18n";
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
  { id: "path", labelKey: "explorer.sortPath" },
  { id: "lines", labelKey: "explorer.sortLines" },
  { id: "size", labelKey: "explorer.sortSize" },
  { id: "dependents", labelKey: "explorer.sortDependents" },
  { id: "dependencies", labelKey: "explorer.sortDependencies" },
];

type InspectorTab = "symbols" | "imports" | "dependents" | "dependencies";

/// The slice of the Monaco editor this screen drives, kept structural so the
/// heavy Monaco types stay behind the lazy loader.
interface SourceEditor {
  revealLineInCenter: (line: number) => void;
  setPosition: (position: { lineNumber: number; column: number }) => void;
  focus: () => void;
}

/** The parser reports ok, syntax errors, or why a file was not analysed. */
function parseTone(status: string): string {
  if (status === "ok") return "bg-success";
  if (status === "syntax_errors") return "bg-danger";
  return "bg-warning";
}

export default function Explorer({ repositoryId }: { repositoryId: number }) {
  const {
    selectedFile,
    selectedLine,
    selectFile,
    theme,
    explorerLanguage: language,
    explorerParseStatus: parseStatus,
    setExplorerLanguage: setLanguage,
    setExplorerParseStatus: setParseStatus,
  } = useApp();
  const { t } = useI18n();
  const [sort, setSort] = useState<string>("dependents");
  const [needle, setNeedle] = useState("");
  const [inspector, setInspector] = useState<InspectorTab>("symbols");
  const [copied, setCopied] = useState(false);
  const editorRef = useRef<SourceEditor | null>(null);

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

  // A citation or finding may name a line; reveal it when the source arrives.
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor || selectedLine === null) return;
    editor.revealLineInCenter(selectedLine);
    editor.setPosition({ lineNumber: selectedLine, column: 1 });
    editor.focus();
  }, [selectedLine, source.data]);

  const filtered = useMemo<FileRecord[]>(() => {
    let rows = files.data ?? [];
    if (parseStatus) rows = rows.filter((row) => row.parse_status === parseStatus);
    const term = needle.trim().toLowerCase();
    if (!term) return rows;
    return rows.filter((row) => row.path.toLowerCase().includes(term));
  }, [files.data, needle, parseStatus]);

  const languages = useMemo(() => {
    const seen = new Set<string>();
    (files.data ?? []).forEach((row) => seen.add(row.language));
    return Array.from(seen).sort();
  }, [files.data]);

  const pathRows = detail.data
    ? inspector === "dependents"
      ? detail.data.dependents
      : detail.data.dependencies
    : [];
  const pathEmpty =
    inspector === "dependents" ? t("explorer.noDependents") : t("explorer.noDependencies");

  async function copySource() {
    if (!source.data) return;
    try {
      await navigator.clipboard.writeText(source.data.lines.join("\n"));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Clipboard access can be denied; the editor text stays selectable.
    }
  }

  return (
    <div className="grid gap-4 xl:grid-cols-[380px_minmax(0,1fr)]">
      <div className="flex flex-col gap-3">
        <input
          className="input"
          placeholder={t("explorer.filterPlaceholder")}
          value={needle}
          onChange={(event) => setNeedle(event.target.value)}
        />
        <div className="flex gap-2">
          <select
            className="input"
            value={language ?? ""}
            onChange={(event) => setLanguage(event.target.value || null)}
          >
            <option value="">{t("explorer.allLanguages")}</option>
            {languages.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
          <select className="input" value={sort} onChange={(event) => setSort(event.target.value)}>
            {SORTS.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {t(entry.labelKey)}
              </option>
            ))}
          </select>
        </div>
        {parseStatus ? (
          <div className="flex">
            <button
              type="button"
              className="chip hover:border-primary hover:text-ink"
              onClick={() => setParseStatus(null)}
              title={t("explorer.clearParseFilter")}
            >
              parse: {parseStatus} ×
            </button>
          </div>
        ) : null}

        <div className="panel flex max-h-[640px] flex-col overflow-hidden">
          <div className="flex shrink-0 items-center justify-between gap-2 border-b border-line px-3 py-1.5 text-[10.5px] text-muted">
            <span>{t("explorer.fileCount", { shown: filtered.length, total: files.data?.length ?? 0 })}</span>
            <span className="truncate">{t(SORTS.find((entry) => entry.id === sort)?.labelKey ?? "")}</span>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">
            {files.isLoading ? (
              <div className="p-4">
                <Spinner label={t("explorer.loadingFiles")} />
              </div>
            ) : files.isError ? (
              <div className="p-4">
                <ErrorBox message={errorMessage(files.error)} />
              </div>
            ) : filtered.length === 0 ? (
              <p className="p-4 text-xs text-muted">{t("explorer.noFilesMatch")}</p>
            ) : (
              <ul>
                {filtered.map((file) => {
                  const active = file.path === selectedFile;
                  return (
                    <li key={file.path}>
                      <button
                        type="button"
                        onClick={() => selectFile(file.path)}
                        title={file.path}
                        className={
                          "flex w-full items-center gap-2 border-b border-l-2 border-line/60 px-2.5 py-1.5 text-left text-xs transition-colors duration-150 " +
                          (active
                            ? "border-l-primary bg-primary/10 text-ink"
                            : "border-l-transparent text-muted hover:bg-elevated/40 hover:text-ink")
                        }
                      >
                        <span
                          className={"h-1.5 w-1.5 shrink-0 rounded-full " + parseTone(file.parse_status)}
                          title={file.parse_status}
                        />
                        <span className="min-w-0 flex-1 truncate font-mono">{file.path}</span>
                        {file.cycle_member ? (
                          <span className="shrink-0 rounded border border-danger/40 px-1 font-mono text-[9px] text-danger">
                            {t("explorer.cycle")}
                          </span>
                        ) : null}
                        <span className="shrink-0 font-mono text-[10px] text-muted">
                          {file.language} · {file.line_count}l
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        </div>
      </div>

      <div className="flex min-w-0 flex-col gap-4">
        {selectedFile === null ? (
          <Section title={t("explorer.codeExplorer")} subtitle={t("explorer.codeExplorerHint")}>
            <p className="text-xs text-muted">{t("explorer.codeExplorerBody")}</p>
          </Section>
        ) : (
          <>
            <Section
              stickyHeader
              title={selectedFile}
              subtitle={
                detail.data
                  ? t("explorer.fileSummary", {
                      language: detail.data.file.language,
                      lines: detail.data.file.line_count,
                      symbols: detail.data.file.symbol_count,
                      dependents: detail.data.file.dependent_count,
                    })
                  : t("explorer.loadingIntelligence")
              }
              action={
                detail.data ? (
                  <div className="flex items-center gap-1.5">
                    <span className="chip">
                      {t("explorer.affected", { count: detail.data.impact.total_affected })}
                    </span>
                    <Badge
                      tone={
                        detail.data.file.parse_status === "ok"
                          ? "resolved"
                          : detail.data.file.parse_status === "syntax_errors"
                            ? "error"
                            : "warning"
                      }
                    >
                      {detail.data.file.parse_status}
                    </Badge>
                  </div>
                ) : null
              }
            >
              {detail.isLoading ? <Spinner label={t("explorer.loadingDetail")} /> : null}
              {detail.isError ? <ErrorBox message={errorMessage(detail.error)} /> : null}
              {detail.data ? (
                <div className="flex flex-col gap-2.5">
                  <Tabs
                    value={inspector}
                    onChange={setInspector}
                    tabs={[
                      { id: "symbols", label: t("explorer.symbols"), hint: detail.data.symbols.length },
                      { id: "imports", label: t("explorer.imports"), hint: detail.data.imports.length },
                      { id: "dependents", label: t("explorer.importedBy"), hint: detail.data.dependents.length },
                      {
                        id: "dependencies",
                        label: t("explorer.dependencies"),
                        hint: detail.data.dependencies.length,
                      },
                    ]}
                  />

                  {inspector === "symbols" ? (
                    <ul className="max-h-64 overflow-y-auto text-xs">
                      {detail.data.symbols.length === 0 ? (
                        <li className="text-muted">{t("explorer.noSymbols")}</li>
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
                  ) : inspector === "imports" ? (
                    <ul className="max-h-64 overflow-y-auto text-xs">
                      {detail.data.imports.length === 0 ? (
                        <li className="text-muted">{t("explorer.noImports")}</li>
                      ) : (
                        detail.data.imports.map((record) => (
                          <li key={record.id} className="flex items-center justify-between gap-2 py-0.5">
                            <span className="truncate font-mono">{record.specifier}</span>
                            <Badge tone={record.status}>{record.status}</Badge>
                          </li>
                        ))
                      )}
                    </ul>
                  ) : (
                    <div className="flex flex-col gap-1">
                      <ul className="max-h-64 overflow-y-auto font-mono text-[11.5px]">
                        {pathRows.length === 0 ? (
                          <li className="text-muted">{pathEmpty}</li>
                        ) : (
                          pathRows.map((path) => (
                            <li key={path}>
                              <button
                                type="button"
                                className="w-full truncate rounded px-1 py-0.5 text-left text-muted transition-colors hover:bg-elevated/50 hover:text-primary"
                                onClick={() => selectFile(path)}
                                title={path}
                              >
                                {path}
                              </button>
                            </li>
                          ))
                        )}
                      </ul>
                      <p className="text-[10.5px] text-muted">{t("explorer.dependentsHint")}</p>
                    </div>
                  )}
                </div>
              ) : null}
            </Section>

            <div className="panel overflow-hidden">
              <div className="flex items-center justify-between gap-2 border-b border-line px-4 py-2">
                <span className="flex min-w-0 items-center gap-2 text-[11px] font-medium text-muted">
                  <FileCode className="h-3.5 w-3.5 shrink-0" />
                  {t("explorer.source")}
                  {source.data ? <span className="chip">{source.data.language}</span> : null}
                </span>
                <span className="flex shrink-0 items-center gap-2 text-[10.5px] text-muted">
                  {source.data
                    ? t("explorer.sourceMeta", {
                        lines: source.data.total_lines,
                        kib: Math.round(source.data.bytes / 1024),
                      }) + (source.data.truncated ? " · " + t("explorer.truncated") : "")
                    : ""}
                  {source.data ? (
                    <button
                      type="button"
                      className="btn-ghost h-6 w-6"
                      onClick={() => void copySource()}
                      title={copied ? t("explorer.copied") : t("explorer.copySource")}
                      aria-label={t("explorer.copySource")}
                    >
                      {copied ? <Check className="h-3 w-3 text-success" /> : <Copy className="h-3 w-3" />}
                    </button>
                  ) : null}
                </span>
              </div>
              <div className="h-[420px] bg-canvas">
                {source.isLoading ? (
                  <div className="p-4">
                    <Spinner label={t("explorer.readingFile")} />
                  </div>
                ) : null}
                {source.isError ? (
                  <div className="p-4">
                    <ErrorBox message={errorMessage(source.error)} />
                  </div>
                ) : null}
                {source.data ? (
                  <MonacoEditor
                    height="420px"
                    theme={theme === "dark" ? "vs-dark" : "vs"}
                    language={MONACO_LANGUAGE[source.data.language] ?? "plaintext"}
                    value={source.data.lines.join("\n")}
                    onMount={(editor) => {
                      editorRef.current = editor;
                    }}
                    options={{
                      readOnly: true,
                      minimap: { enabled: false },
                      fontSize: 12,
                      lineHeight: 18,
                      fontFamily:
                        "Geist Mono, JetBrains Mono, Cascadia Mono, Consolas, monospace",
                      scrollBeyondLastLine: false,
                      renderLineHighlight: "line",
                      automaticLayout: true,
                      padding: { top: 8 },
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
