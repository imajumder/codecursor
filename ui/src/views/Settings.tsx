import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FolderPlus, PanelLeftClose, PanelLeftOpen, Play, Trash2 } from "lucide-react";
import { api, errorMessage, type AiConfig, type IndexReport } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";
import { useApp } from "../store";

const PROVIDERS = [
  { id: "ollama", label: "Ollama (local)" },
  { id: "open_ai_compatible", label: "OpenAI compatible (local or proxy)" },
  { id: "groq", label: "Groq (cloud, HTTPS)" },
];

export default function SettingsView() {
  const queryClient = useQueryClient();
  const { repositoryId, setRepository, theme, setTheme, sidebarCollapsed, toggleSidebar } = useApp();
  const [path, setPath] = useState("");
  const [includeGit, setIncludeGit] = useState(true);
  const [maxCommits, setMaxCommits] = useState(200);
  const [report, setReport] = useState<IndexReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<AiConfig | null>(null);

  const repositories = useQuery({ queryKey: ["repositories"], queryFn: api.listRepositories });
  const aiConfig = useQuery({
    queryKey: ["ai-config"],
    queryFn: async () => {
      const config = await api.aiConfig();
      setDraft(config);
      return config;
    },
  });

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

  const current = repositories.data?.find((entry) => entry.repository.id === repositoryId) ?? null;

  return (
    <div className="flex flex-col gap-4">
      {error ? <ErrorBox message={error} /> : null}

      <Section title="Appearance" subtitle="Applies immediately and is remembered on this machine">
        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <span className="label">Theme</span>
            <div className="segmented">
              {(["dark", "light"] as const).map((option) => (
                <button
                  key={option}
                  type="button"
                  className={"segmented-item " + (theme === option ? "segmented-item-active" : "")}
                  onClick={() => setTheme(option)}
                >
                  {option === "dark" ? "Dark" : "Light"}
                </button>
              ))}
            </div>
            <p className="mt-1.5 text-[11px] leading-snug text-muted">
              Both themes use the same palette tokens, so charts, the graph and code views stay legible.
            </p>
          </div>
          <div>
            <span className="label">Sidebar</span>
            <div className="flex items-center gap-2">
              <button type="button" className="btn" onClick={toggleSidebar}>
                {sidebarCollapsed ? (
                  <PanelLeftOpen className="h-3.5 w-3.5" />
                ) : (
                  <PanelLeftClose className="h-3.5 w-3.5" />
                )}
                {sidebarCollapsed ? "Expand" : "Collapse"}
              </button>
              <span className="kbd">Ctrl</span>
              <span className="kbd">B</span>
            </div>
            <p className="mt-1.5 text-[11px] leading-snug text-muted">
              Collapsed mode keeps icons only, which leaves the graph the full width of the window.
            </p>
          </div>
        </div>
      </Section>

      <Section title="Repositories" subtitle="Folders registered with CodeCursor">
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
                  Select
                </button>
                <button
                  type="button"
                  className="btn"
                  onClick={() => removeRepository.mutate(entry.repository.id)}
                  disabled={removeRepository.isPending}
                >
                  <Trash2 className="h-3.5 w-3.5" /> Remove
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
            <FolderPlus className="h-4 w-4" /> Add
          </button>
        </div>
      </Section>

      <Section title="Indexing" subtitle="Applies to the selected repository">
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

      <Section title="AI provider" subtitle="Optional; CodeCursor works fully offline without one">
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
