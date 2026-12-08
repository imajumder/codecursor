import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FolderPlus, PanelLeftClose, PanelLeftOpen, Play, RefreshCw, Trash2, Users } from "lucide-react";
import {
  api,
  errorMessage,
  type AiConfig,
  type IndexReport,
  type RepositorySettings,
  type SqlQueryResult,
  type WatchlistInput,
} from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";
import { LANGUAGES, useI18n } from "../i18n";
import { useApp } from "../store";

const PROVIDERS = [
  { id: "ollama", label: "Ollama (local)" },
  { id: "open_ai_compatible", label: "OpenAI compatible (local or proxy)" },
  { id: "groq", label: "Groq (cloud, HTTPS)" },
];

export default function SettingsView() {
  const queryClient = useQueryClient();
  const {
    repositoryId,
    setRepository,
    theme,
    setTheme,
    sidebarCollapsed,
    toggleSidebar,
    autoRefresh,
    autoRefreshSeconds,
    toggleAutoRefresh,
    setAutoRefreshSeconds,
  } = useApp();
  const [path, setPath] = useState("");
  const [includeGit, setIncludeGit] = useState(true);
  const [maxCommits, setMaxCommits] = useState(200);
  const [report, setReport] = useState<IndexReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<AiConfig | null>(null);

  // Repository settings editor.
  const [settingsDraft, setSettingsDraft] = useState<RepositorySettings | null>(null);
  const [excludedDirs, setExcludedDirs] = useState("");
  const [excludedPatterns, setExcludedPatterns] = useState("");
  const [includedLanguages, setIncludedLanguages] = useState("");

  // Workspaces.
  const [workspaceName, setWorkspaceName] = useState("");
  const [workspaceDescription, setWorkspaceDescription] = useState("");

  // Watchlist editor.
  const [watchDraft, setWatchDraft] = useState<WatchlistInput[]>([]);
  const [watchPath, setWatchPath] = useState("");
  const [watchMetric, setWatchMetric] = useState("lines");
  const [watchThreshold, setWatchThreshold] = useState(500);

  // Read-only SQL console.
  const [sql, setSql] = useState(
    "SELECT path, language, line_count, dependent_count FROM files ORDER BY dependent_count DESC LIMIT 20",
  );
  const [sqlResult, setSqlResult] = useState<SqlQueryResult | null>(null);
  const [sqlError, setSqlError] = useState<string | null>(null);
  const { t, language, setLanguage } = useI18n();

  const repositories = useQuery({ queryKey: ["repositories"], queryFn: api.listRepositories });
  const aiConfig = useQuery({
    queryKey: ["ai-config"],
    queryFn: async () => {
      const config = await api.aiConfig();
      setDraft(config);
      return config;
    },
  });
  const workspaces = useQuery({ queryKey: ["workspaces"], queryFn: api.listWorkspaces });
  const repositorySettings = useQuery({
    queryKey: ["repository-settings", repositoryId],
    queryFn: () => api.repositorySettings(repositoryId!),
    enabled: repositoryId !== null,
  });
  const alerts = useQuery({
    queryKey: ["alerts", repositoryId],
    queryFn: () => api.alerts(repositoryId!),
    enabled: repositoryId !== null,
  });

  useEffect(() => {
    if (!repositorySettings.data) return;
    setSettingsDraft(repositorySettings.data);
    setExcludedDirs(repositorySettings.data.scan.excluded_directories.join("\n"));
    setExcludedPatterns(repositorySettings.data.scan.excluded_patterns.join("\n"));
    setIncludedLanguages(repositorySettings.data.included_languages.join(", "));
  }, [repositorySettings.data]);

  useEffect(() => {
    if (!alerts.data) return;
    setWatchDraft(
      alerts.data.watchlist.map((entry) => ({
        path: entry.path,
        metric: entry.metric,
        threshold: entry.threshold,
      })),
    );
  }, [alerts.data]);

  const addRepository = useMutation({
    mutationFn: async (root: string) => {
      const picked = root.trim() || (await api.chooseDirectory()) || "";
      if (!picked) throw new Error("no folder selected");
      return api.addRepository(picked);
    },
    onSuccess: async (record) => {
      setPath("");
      setError(null);
      setRepository(record.id);
      await queryClient.invalidateQueries({ queryKey: ["repositories"] });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const removeRepository = useMutation({
    mutationFn: (id: number) => api.removeRepository(id),
    onSuccess: async () => {
      setReport(null);
      setRepository(null);
      await queryClient.invalidateQueries();
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const runIndex = useMutation({
    mutationFn: (root: string) => api.indexRepository(root, { includeGit, maxCommits }),
    onSuccess: async (result) => {
      setReport(result);
      setError(null);
      await queryClient.invalidateQueries();
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const saveConfig = useMutation({
    mutationFn: (config: AiConfig) => api.saveAiConfig(config),
    onSuccess: async () => {
      setError(null);
      await queryClient.invalidateQueries({ queryKey: ["ai-config"] });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const saveWorkspace = useMutation({
    mutationFn: () => api.saveWorkspace(workspaceName, workspaceDescription),
    onSuccess: async () => {
      setWorkspaceName("");
      setWorkspaceDescription("");
      await queryClient.invalidateQueries({ queryKey: ["workspaces"] });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const removeWorkspace = useMutation({
    mutationFn: (workspaceId: number) => api.removeWorkspace(workspaceId),
    onSuccess: async () => queryClient.invalidateQueries({ queryKey: ["workspaces"] }),
    onError: (cause) => setError(errorMessage(cause)),
  });

  const assignWorkspace = useMutation({
    mutationFn: (workspaceId: number) => api.assignRepository(workspaceId, repositoryId!),
    onSuccess: async () => queryClient.invalidateQueries({ queryKey: ["workspaces"] }),
    onError: (cause) => setError(errorMessage(cause)),
  });

  const unassignWorkspace = useMutation({
    mutationFn: (workspaceId: number) => api.unassignRepository(workspaceId, repositoryId!),
    onSuccess: async () => queryClient.invalidateQueries({ queryKey: ["workspaces"] }),
    onError: (cause) => setError(errorMessage(cause)),
  });

  const saveSettings = useMutation({
    mutationFn: (settings: RepositorySettings) =>
      api.saveRepositorySettings(repositoryId!, settings),
    onSuccess: async () =>
      queryClient.invalidateQueries({ queryKey: ["repository-settings", repositoryId] }),
    onError: (cause) => setError(errorMessage(cause)),
  });

  const saveWatchlist = useMutation({
    mutationFn: () => api.saveWatchlist(repositoryId!, watchDraft),
    onSuccess: async () => queryClient.invalidateQueries({ queryKey: ["alerts", repositoryId] }),
    onError: (cause) => setError(errorMessage(cause)),
  });

  const runSql = useMutation({
    mutationFn: () => api.runSql(repositoryId!, sql),
    onSuccess: (result) => {
      setSqlResult(result);
      setSqlError(null);
    },
    onError: (cause) => {
      setSqlResult(null);
      setSqlError(errorMessage(cause));
    },
  });

  // The settings actually sent to the backend, and whether they differ from
  // what is stored. Save stays disabled until something really changed.
  const pendingSettings: RepositorySettings | null = settingsDraft
    ? {
        ...settingsDraft,
        scan: {
          ...settingsDraft.scan,
          excluded_directories: splitLines(excludedDirs),
          excluded_patterns: splitLines(excludedPatterns),
        },
        included_languages: splitCommas(includedLanguages),
      }
    : null;
  const settingsDirty =
    pendingSettings !== null &&
    repositorySettings.data !== undefined &&
    JSON.stringify(pendingSettings) !== JSON.stringify(repositorySettings.data);

  function resetSettings() {
    const original = repositorySettings.data;
    if (!original) return;
    setSettingsDraft(original);
    setExcludedDirs(original.scan.excluded_directories.join("\n"));
    setExcludedPatterns(original.scan.excluded_patterns.join("\n"));
    setIncludedLanguages(original.included_languages.join(", "));
  }

  const current = repositories.data?.find((entry) => entry.repository.id === repositoryId) ?? null;

  return (
    <div className="flex flex-col gap-4">
      {error ? <ErrorBox message={error} /> : null}

      <Section title={t("settings.appearance")} subtitle={t("settings.appearanceHint")}>
        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <span className="label">{t("settings.language")}</span>
            <div className="segmented">
              {LANGUAGES.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  className={"segmented-item " + (language === option.id ? "segmented-item-active" : "")}
                  onClick={() => setLanguage(option.id)}
                >
                  {option.label}
                </button>
              ))}
            </div>
            <p className="mt-1.5 text-[11px] leading-snug text-muted">{t("settings.languageHint")}</p>
          </div>
          <div>
            <span className="label">{t("settings.theme")}</span>
            <div className="segmented">
              {(["dark", "light"] as const).map((option) => (
                <button
                  key={option}
                  type="button"
                  className={"segmented-item " + (theme === option ? "segmented-item-active" : "")}
                  onClick={() => setTheme(option)}
                >
                  {option === "dark" ? t("settings.dark") : t("settings.light")}
                </button>
              ))}
            </div>
            <p className="mt-1.5 text-[11px] leading-snug text-muted">
              {t("settings.themeHint")}
            </p>
          </div>
          <div>
            <span className="label">{t("settings.sidebar")}</span>
            <div className="flex items-center gap-2">
              <button type="button" className="btn" onClick={toggleSidebar}>
                {sidebarCollapsed ? (
                  <PanelLeftOpen className="h-3.5 w-3.5" />
                ) : (
                  <PanelLeftClose className="h-3.5 w-3.5" />
                )}
                {sidebarCollapsed ? t("settings.expand") : t("settings.collapse")}
              </button>
              <span className="kbd">Ctrl</span>
              <span className="kbd">B</span>
            </div>
            <p className="mt-1.5 text-[11px] leading-snug text-muted">
              {t("settings.sidebarHint")}
            </p>
          </div>
          <div className="sm:col-span-2">
            <span className="label">{t("settings.autoRefresh")}</span>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className={"btn " + (autoRefresh ? "border-primary/50 text-primary" : "")}
                onClick={toggleAutoRefresh}
              >
                <RefreshCw className="h-3.5 w-3.5" /> {autoRefresh ? t("settings.on") : t("settings.off")}
              </button>
              <input
                className="input w-24"
                type="number"
                min={5}
                max={600}
                value={autoRefreshSeconds}
                onChange={(event) => setAutoRefreshSeconds(Number(event.target.value) || 15)}
              />
              <span className="text-[11.5px] text-muted">{t("settings.secondsBetween")}</span>
            </div>
            <p className="mt-1.5 text-[11px] leading-snug text-muted">
              {t("settings.autoRefreshHint")}
            </p>
          </div>
        </div>
      </Section>

      <Section title={t("settings.shortcuts")} subtitle={t("settings.shortcutsHint")}>
        <ul className="grid gap-1.5 sm:grid-cols-2">
          {(
            [
              ["Ctrl+K", "settings.shortcutPalette"],
              ["Ctrl+B", "settings.shortcutSidebar"],
              ["Ctrl+1..9", "settings.shortcutScreens"],
              ["Ctrl+Shift+F", "settings.shortcutSearch"],
              ["F", "settings.shortcutFit"],
              ["Esc", "settings.shortcutEscape"],
            ] as const
          ).map(([keys, label]) => (
            <li key={keys} className="flex items-center justify-between gap-2 border-b border-line/60 py-1 text-[11.5px] text-muted">
              <span>{t(label)}</span>
              <span className="kbd shrink-0">{keys}</span>
            </li>
          ))}
        </ul>
      </Section>

      <Section title={t("settings.repositories")} subtitle={t("settings.repositoriesHint")}>
        {repositories.isLoading ? <Spinner /> : null}
        <ul className="mb-3 flex flex-col gap-2">
          {(repositories.data ?? []).map((entry) => (
            <li
              key={entry.repository.id}
              className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-sidebar px-3 py-2 text-xs"
            >
              <div className="min-w-0">
                <p className="font-medium text-ink">{entry.repository.name}</p>
                <p className="truncate text-muted">{entry.repository.root}</p>
              </div>
              <div className="flex items-center gap-2">
                <Badge tone={entry.repository.last_index_status === "completed" ? "resolved" : "warning"}>
                  {entry.repository.last_index_status ?? "not indexed"}
                </Badge>
                <span className="text-muted">{entry.counts.files} files</span>
                <button
                  type="button"
                  className="btn"
                  onClick={() => setRepository(entry.repository.id)}
                  disabled={entry.repository.id === repositoryId}
                >
                  {t("settings.select")}
                </button>
                <button
                  type="button"
                  className="btn"
                  onClick={() => removeRepository.mutate(entry.repository.id)}
                  disabled={removeRepository.isPending}
                >
                  <Trash2 className="h-3.5 w-3.5" /> {t("settings.remove")}
                </button>
              </div>
            </li>
          ))}
        </ul>
        <div className="flex gap-2">
          <input
            className="input"
            placeholder="C:\\projects\\my-app"
            value={path}
            onChange={(event) => setPath(event.target.value)}
          />
          <button
            type="button"
            className="btn"
            onClick={() => addRepository.mutate(path)}
            disabled={addRepository.isPending}
          >
            <FolderPlus className="h-4 w-4" /> {t("header.add")}
          </button>
        </div>
      </Section>

      <Section
        title={t("settings.repositorySettings")}
        subtitle={current ? current.repository.name : t("settings.selectRepositoryFirst")}
      >
        {repositoryId === null ? (
          <p className="text-[11.5px] text-muted">Pick a repository in the header to edit its settings.</p>
        ) : !settingsDraft ? (
          <Spinner label="Loading repository settings" />
        ) : (
          <div className="flex flex-col gap-3">
            <div className="grid gap-3 md:grid-cols-2">
              <label>
                <span className="label">Excluded directories (one per line)</span>
                <textarea
                  className="input min-h-[76px] font-mono text-[11px]"
                  value={excludedDirs}
                  onChange={(event) => setExcludedDirs(event.target.value)}
                />
              </label>
              <label>
                <span className="label">Excluded patterns (one per line)</span>
                <textarea
                  className="input min-h-[76px] font-mono text-[11px]"
                  value={excludedPatterns}
                  onChange={(event) => setExcludedPatterns(event.target.value)}
                />
              </label>
              <label>
                <span className="label">Included languages (comma separated, empty = all)</span>
                <input
                  className="input"
                  placeholder="rust, typescript"
                  value={includedLanguages}
                  onChange={(event) => setIncludedLanguages(event.target.value)}
                />
              </label>
              <label>
                <span className="label">Health threshold for alerts (0-100)</span>
                <input
                  className="input"
                  type="number"
                  min={0}
                  max={100}
                  value={settingsDraft.health_threshold ?? ""}
                  onChange={(event) =>
                    setSettingsDraft({
                      ...settingsDraft,
                      health_threshold:
                        event.target.value === ""
                          ? null
                          : Math.max(0, Math.min(100, Number(event.target.value))),
                    })
                  }
                />
              </label>
            </div>
            <div className="grid gap-3 sm:grid-cols-3">
              {(
                [
                  ["large_file_lines", "Large file (lines)"],
                  ["long_function_lines", "Long function (lines)"],
                  ["high_fan_in", "High fan-in"],
                  ["high_fan_out", "High fan-out"],
                  ["god_object_members", "God object (members)"],
                  ["hotspot_commits", "Hotspot (commits)"],
                ] as const
              ).map(([key, label]) => (
                <label key={key}>
                  <span className="label">{label}</span>
                  <input
                    className="input"
                    type="number"
                    min={1}
                    value={settingsDraft.quality[key]}
                    onChange={(event) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        quality: {
                          ...settingsDraft.quality,
                          [key]: Number(event.target.value) || 1,
                        },
                      })
                    }
                  />
                </label>
              ))}
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className="btn-primary"
                disabled={!settingsDirty || saveSettings.isPending}
                onClick={() => pendingSettings && saveSettings.mutate(pendingSettings)}
              >
                {saveSettings.isPending ? t("settings.saving") : t("settings.save")}
              </button>
              <button
                type="button"
                className="btn"
                disabled={!settingsDirty}
                onClick={resetSettings}
              >
                {t("settings.reset")}
              </button>
              {settingsDirty ? (
                <span className="text-[11px] text-warning">{t("settings.unsaved")}</span>
              ) : saveSettings.isSuccess ? (
                <span className="text-[11px] text-success">{t("settings.saved")}</span>
              ) : (
                <span className="text-[11px] text-muted">{t("settings.noChanges")}</span>
              )}
            </div>
          </div>
        )}
      </Section>

      <Section title={t("settings.workspaces")} subtitle={t("settings.workspacesHint")}>
        {workspaces.isLoading ? <Spinner label="Loading workspaces" /> : null}
        <ul className="mb-3 flex flex-col gap-2">
          {(workspaces.data ?? []).map((workspace) => {
            const assigned = repositoryId !== null && workspace.repository_ids.includes(repositoryId);
            return (
              <li
                key={workspace.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-sidebar px-3 py-2 text-xs"
              >
                <div className="min-w-0">
                  <p className="font-medium text-ink">{workspace.name}</p>
                  <p className="truncate text-muted">
                    {workspace.description || "No description"} · {workspace.repository_ids.length} repositories
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  {repositoryId !== null ? (
                    assigned ? (
                      <button
                        type="button"
                        className="btn"
                        onClick={() => unassignWorkspace.mutate(workspace.id)}
                      >
                        Unassign
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="btn"
                        onClick={() => assignWorkspace.mutate(workspace.id)}
                      >
                        Assign current
                      </button>
                    )
                  ) : null}
                  <button
                    type="button"
                    className="btn"
                    onClick={() => removeWorkspace.mutate(workspace.id)}
                  >
                    <Trash2 className="h-3.5 w-3.5" /> Remove
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
        <div className="flex flex-wrap gap-2">
          <input
            className="input flex-1"
            placeholder="Workspace name"
            value={workspaceName}
            onChange={(event) => setWorkspaceName(event.target.value)}
          />
          <input
            className="input flex-1"
            placeholder="Description (optional)"
            value={workspaceDescription}
            onChange={(event) => setWorkspaceDescription(event.target.value)}
          />
          <button
            type="button"
            className="btn"
            onClick={() => saveWorkspace.mutate()}
            disabled={!workspaceName.trim() || saveWorkspace.isPending}
          >
            <Users className="h-4 w-4" /> Create
          </button>
        </div>
      </Section>

      <Section
        title={t("settings.watchlist")}
        subtitle={t("settings.watchlistHint")}
      >
        {repositoryId === null ? (
          <p className="text-[11.5px] text-muted">Select a repository to configure its watchlist.</p>
        ) : (
          <div className="flex flex-col gap-2">
            {watchDraft.length === 0 ? (
              <p className="text-[11.5px] text-muted">Nothing watched yet.</p>
            ) : (
              watchDraft.map((entry, index) => (
                <div key={index} className="flex flex-wrap items-center gap-2">
                  <input
                    className="input min-w-[200px] flex-1 font-mono text-[11.5px]"
                    value={entry.path}
                    onChange={(event) =>
                      setWatchDraft(
                        watchDraft.map((row, position) =>
                          position === index ? { ...row, path: event.target.value } : row,
                        ),
                      )
                    }
                  />
                  <select
                    className="input w-32"
                    value={entry.metric}
                    onChange={(event) =>
                      setWatchDraft(
                        watchDraft.map((row, position) =>
                          position === index ? { ...row, metric: event.target.value } : row,
                        ),
                      )
                    }
                  >
                    {["lines", "findings", "dependents"].map((metric) => (
                      <option key={metric} value={metric}>
                        {metric}
                      </option>
                    ))}
                  </select>
                  <input
                    className="input w-24"
                    type="number"
                    min={0}
                    value={entry.threshold}
                    onChange={(event) =>
                      setWatchDraft(
                        watchDraft.map((row, position) =>
                          position === index
                            ? { ...row, threshold: Number(event.target.value) || 0 }
                            : row,
                        ),
                      )
                    }
                  />
                  <button
                    type="button"
                    className="btn"
                    onClick={() => setWatchDraft(watchDraft.filter((_, position) => position !== index))}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))
            )}
            <div className="flex flex-wrap items-center gap-2 border-t border-line pt-2">
              <input
                className="input min-w-[200px] flex-1 font-mono text-[11.5px]"
                placeholder="src/core/engine.ts"
                value={watchPath}
                onChange={(event) => setWatchPath(event.target.value)}
              />
              <select
                className="input w-32"
                value={watchMetric}
                onChange={(event) => setWatchMetric(event.target.value)}
              >
                {["lines", "findings", "dependents"].map((metric) => (
                  <option key={metric} value={metric}>
                    {metric}
                  </option>
                ))}
              </select>
              <input
                className="input w-24"
                type="number"
                min={0}
                value={watchThreshold}
                onChange={(event) => setWatchThreshold(Number(event.target.value) || 0)}
              />
              <button
                type="button"
                className="btn"
                disabled={!watchPath.trim()}
                onClick={() => {
                  setWatchDraft([
                    ...watchDraft,
                    { path: watchPath.trim(), metric: watchMetric, threshold: watchThreshold },
                  ]);
                  setWatchPath("");
                }}
              >
                Add
              </button>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                className="btn-primary"
                onClick={() => saveWatchlist.mutate()}
                disabled={saveWatchlist.isPending}
              >
                Save watchlist
              </button>
              <span className="text-[11px] text-muted">
                {alerts.data?.alerts.length ?? 0} alert(s) in the current state.
              </span>
            </div>
          </div>
        )}
      </Section>

      <Section
        title={t("settings.sqlConsole")}
        subtitle={t("settings.sqlConsoleHint")}
      >
        {repositoryId === null ? (
          <p className="text-[11.5px] text-muted">Select a repository to query its index.</p>
        ) : (
          <>
            <textarea
              className="input min-h-[90px] font-mono text-[11.5px]"
              value={sql}
              onChange={(event) => setSql(event.target.value)}
            />
            <div className="mt-2 flex flex-wrap items-center gap-2">
              <button
                type="button"
                className="btn-primary"
                onClick={() => runSql.mutate()}
                disabled={runSql.isPending || !sql.trim()}
              >
                <Play className="h-4 w-4" /> {runSql.isPending ? "Running" : "Run"}
              </button>
              <span className="text-[11px] text-muted">
                Only SELECT/WITH is accepted; SQLite rejects every write itself.
              </span>
            </div>
            {sqlError ? (
              <div className="mt-2">
                <ErrorBox message={sqlError} title="Query rejected" />
              </div>
            ) : null}
            {sqlResult ? (
              <div className="mt-3 max-h-[360px] overflow-auto">
                <table className="w-full text-left font-mono text-[11px]">
                  <thead className="sticky top-0 bg-card">
                    <tr>
                      {sqlResult.columns.map((column) => (
                        <th key={column} className="px-2 py-1 text-muted">
                          {column}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {sqlResult.rows.map((row, index) => (
                      <tr key={index} className="table-row">
                        {row.map((cell, position) => (
                          <td key={position} className="max-w-[280px] truncate px-2 py-1" title={String(cell)}>
                            {cell === null ? "NULL" : String(cell)}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
                {sqlResult.truncated ? (
                  <p className="mt-1 text-[11px] text-muted">Truncated at 500 rows.</p>
                ) : null}
              </div>
            ) : null}
          </>
        )}
      </Section>

      <Section title={t("settings.indexing")} subtitle={t("settings.indexingHint")}>
        <div className="flex flex-wrap items-end gap-4">
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={includeGit}
              onChange={(event) => setIncludeGit(event.target.checked)}
              className="h-4 w-4 rounded border-line bg-sidebar"
            />
            Read git history
          </label>
          <label>
            <span className="label">Commit walk limit</span>
            <input
              className="input w-28"
              type="number"
              min={1}
              max={5000}
              value={maxCommits}
              onChange={(event) => setMaxCommits(Number(event.target.value) || 200)}
            />
          </label>
          <button
            type="button"
            className="btn-primary"
            disabled={!current || runIndex.isPending}
            onClick={() => current && runIndex.mutate(current.repository.root)}
          >
            <Play className="h-4 w-4" /> {runIndex.isPending ? "Indexing" : "Index now"}
          </button>
        </div>

        {report ? (
          <div className="mt-4 rounded-lg border border-line bg-sidebar p-3 text-xs text-muted">
            <p className="mb-1 text-ink">
              Run #{report.run_id} finished in {report.duration_ms} ms
            </p>
            <p>
              files {report.counters.files_indexed} · symbols {report.counters.symbols_indexed} · imports{" "}
              {report.counters.imports_indexed} · edges {report.counters.edges_indexed}
            </p>
            <p>
              resolved {report.resolution.resolved} · partial {report.resolution.partially_resolved} · unresolved{" "}
              {report.resolution.unresolved} · external {report.resolution.external}
            </p>
            <p>
              quality score {report.quality.score} with {report.quality.summary.total} findings · git{" "}
              {report.git.is_repository ? report.git.commits + " commits" : (report.git.error ?? "not a repository")}
            </p>
            {report.warnings.length > 0 ? <p>warnings: {report.warnings.slice(0, 3).join(" | ")}</p> : null}
          </div>
        ) : null}
      </Section>

      <Section title={t("settings.aiProvider")} subtitle={t("settings.aiProviderHint")}>
        {aiConfig.isLoading || !draft ? (
          <Spinner label="Loading settings" />
        ) : (
          <div className="grid gap-3 md:grid-cols-2">
            <label className="flex items-center gap-2 text-sm md:col-span-2">
              <input
                type="checkbox"
                className="h-4 w-4 rounded border-line bg-sidebar"
                checked={draft.enabled}
                onChange={(event) => setDraft({ ...draft, enabled: event.target.checked })}
              />
              Enable model answers (otherwise answers are built from the index only)
            </label>

            <label>
              <span className="label">Provider</span>
              <select
                className="input"
                value={draft.provider}
                onChange={(event) => setDraft({ ...draft, provider: event.target.value })}
              >
                {PROVIDERS.map((provider) => (
                  <option key={provider.id} value={provider.id}>
                    {provider.label}
                  </option>
                ))}
              </select>
            </label>

            <label>
              <span className="label">Model</span>
              <input
                className="input"
                value={draft.model}
                onChange={(event) => setDraft({ ...draft, model: event.target.value })}
              />
            </label>

            <label className="md:col-span-2">
              <span className="label">Base URL (plain HTTP)</span>
              <input
                className="input"
                value={draft.base_url}
                onChange={(event) => setDraft({ ...draft, base_url: event.target.value })}
              />
            </label>

            <label>
              <span className="label">Temperature</span>
              <input
                className="input"
                type="number"
                step="0.1"
                min={0}
                max={2}
                value={draft.temperature}
                onChange={(event) => setDraft({ ...draft, temperature: Number(event.target.value) })}
              />
            </label>

            <label>
              <span className="label">Max tokens</span>
              <input
                className="input"
                type="number"
                min={64}
                max={8192}
                value={draft.max_tokens}
                onChange={(event) => setDraft({ ...draft, max_tokens: Number(event.target.value) })}
              />
            </label>

            <label className="md:col-span-2">
              <span className="label">API key (stored locally, optional for local runtimes)</span>
              <input
                className="input"
                type="password"
                value={draft.api_key ?? ""}
                onChange={(event) => setDraft({ ...draft, api_key: event.target.value || null })}
              />
            </label>

            <div className="md:col-span-2 flex items-center gap-3">
              <button
                type="button"
                className="btn-primary"
                onClick={() => draft && saveConfig.mutate(draft)}
                disabled={saveConfig.isPending}
              >
                Save settings
              </button>
              <p className="text-xs text-muted">
                HTTPS endpoints are not supported by this build; use a local runtime or an HTTP proxy.
              </p>
            </div>
          </div>
        )}
      </Section>
    </div>
  );
}

function splitLines(value: string): string[] {
  return value
    .split(/[\r\n]+/)
    .map((entry) => entry.trim())
    .filter(Boolean);
}

function splitCommas(value: string): string[] {
  return value
    .split(",")
    .map((entry) => entry.trim())
    .filter(Boolean);
}
