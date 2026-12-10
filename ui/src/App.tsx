import { Fragment, useCallback, useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  AlertTriangle,
  ArrowLeftRight,
  BarChart3,
  Binary,
  BookOpen,
  Bot,
  Boxes,
  Braces,
  Command,
  Copy,
  CornerDownLeft,
  FlaskConical,
  FolderOpen,
  FolderPlus,
  Minus,
  GitBranch,
  GitCompare,
  LayoutDashboard,
  History as HistoryIcon,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  RefreshCw,
  Scale,
  Search,
  Settings as SettingsIcon,
  Share2,
  ShieldCheck,
  Square,
  Sun,
  Timer,
  Users,
  Waypoints,
  X,
} from "lucide-react";
import { api, backendAvailable, errorMessage } from "./api";
import type { RepositorySummary } from "./api";
import { BackendNotice, Empty, ErrorBox, IconButton, ViewBoundary } from "./components";
import { useApp, type ViewId } from "./store";
import { useI18n } from "./i18n";
import { useToast } from "./toast";
import { version } from "../package.json";
import Overview from "./views/Overview";
import Architecture from "./views/Architecture";
import ArchitectureRules from "./views/ArchitectureRules";
import ChangeRadar from "./views/ChangeRadar";
import IncidentMode from "./views/IncidentMode";
import DataFlow from "./views/DataFlow";
import Drift from "./views/Drift";
import Archaeology from "./views/Archaeology";
import TestIntelligence from "./views/TestIntelligence";
import Investigations from "./views/Investigations";
import TraceExplorer from "./views/TraceExplorer";
import ExecutionGraph from "./views/ExecutionGraph";
import Performance from "./views/Performance";
import BehaviourChanges from "./views/BehaviourChanges";
import RuntimeOverview from "./views/RuntimeOverview";
import RuntimeDatasets from "./views/RuntimeDatasets";
import Explorer from "./views/Explorer";
import SearchView from "./views/SearchView";
import Impact from "./views/Impact";
import History from "./views/History";
import GitView from "./views/GitView";
import Quality from "./views/Quality";
import Ownership from "./views/Ownership";
import Assistant from "./views/Assistant";
import Docs from "./views/Docs";
import SettingsView from "./views/Settings";

interface NavItem {
  id: ViewId;
  labelKey: string;
  icon: typeof LayoutDashboard;
}

interface NavGroup {
  labelKey: string;
  items: NavItem[];
}

const NAV_GROUPS: NavGroup[] = [
  {
    labelKey: "nav.workspace",
    items: [{ id: "overview", labelKey: "nav.overview", icon: LayoutDashboard }],
  },
  {
    labelKey: "nav.understand",
    items: [
      { id: "architecture", labelKey: "nav.architecture", icon: Boxes },
      { id: "flow", labelKey: "nav.flow", icon: Waypoints },
      { id: "explorer", labelKey: "nav.explorer", icon: Braces },
      { id: "search", labelKey: "nav.search", icon: Search },
    ],
  },
  {
    labelKey: "nav.investigate",
    items: [
      { id: "change", labelKey: "nav.change", icon: GitCompare },
      { id: "incident", labelKey: "nav.incident", icon: AlertTriangle },
      { id: "tests", labelKey: "nav.tests", icon: FlaskConical },
      { id: "investigations", labelKey: "nav.investigations", icon: FolderOpen },
    ],
  },
  {
    labelKey: "nav.runtime",
    items: [
      { id: "runtimeOverview", labelKey: "nav.runtimeOverview", icon: LayoutDashboard },
      { id: "runtime", labelKey: "nav.traceExplorer", icon: Timer },
      { id: "execution", labelKey: "nav.executionGraph", icon: Share2 },
      { id: "performance", labelKey: "nav.performance", icon: BarChart3 },
      { id: "behaviour", labelKey: "nav.behaviour", icon: ArrowLeftRight },
      { id: "runtimeDatasets", labelKey: "nav.runtimeDatasets", icon: FolderOpen },
    ],
  },
  {
    labelKey: "nav.govern",
    items: [{ id: "rules", labelKey: "nav.rules", icon: Scale }],
  },
  {
    labelKey: "nav.evolution",
    items: [
      { id: "drift", labelKey: "nav.drift", icon: Activity },
      { id: "archaeology", labelKey: "nav.archaeology", icon: HistoryIcon },
      { id: "git", labelKey: "nav.git", icon: GitBranch },
      { id: "ownership", labelKey: "nav.ownership", icon: Users },
      { id: "history", labelKey: "nav.history", icon: HistoryIcon },
    ],
  },
  {
    labelKey: "nav.analyze",
    items: [
      { id: "quality", labelKey: "nav.quality", icon: ShieldCheck },
      { id: "impact", labelKey: "nav.impact", icon: Waypoints },
    ],
  },
  {
    labelKey: "nav.knowledge",
    items: [
      { id: "assistant", labelKey: "nav.assistant", icon: Bot },
      { id: "docs", labelKey: "nav.docs", icon: BookOpen },
    ],
  },
  { labelKey: "nav.system", items: [{ id: "settings", labelKey: "nav.settings", icon: SettingsIcon }] },
];

const NAV: NavItem[] = NAV_GROUPS.flatMap((group) => group.items);

const TITLES: Record<ViewId, { titleKey: string; hintKey: string }> = {
  overview: { titleKey: "view.overview.title", hintKey: "view.overview.hint" },
  architecture: { titleKey: "view.architecture.title", hintKey: "view.architecture.hint" },
  rules: { titleKey: "view.rules.title", hintKey: "view.rules.hint" },
  explorer: { titleKey: "view.explorer.title", hintKey: "view.explorer.hint" },
  search: { titleKey: "view.search.title", hintKey: "view.search.hint" },
  impact: { titleKey: "view.impact.title", hintKey: "view.impact.hint" },
  change: { titleKey: "view.change.title", hintKey: "view.change.hint" },
  incident: { titleKey: "view.incident.title", hintKey: "view.incident.hint" },
  tests: { titleKey: "view.tests.title", hintKey: "view.tests.hint" },
  investigations: {
    titleKey: "view.investigations.title",
    hintKey: "view.investigations.hint",
  },
  flow: { titleKey: "view.flow.title", hintKey: "view.flow.hint" },
  runtime: { titleKey: "view.runtime.title", hintKey: "view.runtime.hint" },
  execution: { titleKey: "view.executionGraph.title", hintKey: "view.executionGraph.hint" },
  performance: { titleKey: "view.performance.title", hintKey: "view.performance.hint" },
  behaviour: { titleKey: "view.behaviour.title", hintKey: "view.behaviour.hint" },
  runtimeOverview: {
    titleKey: "view.runtimeOverview.title",
    hintKey: "view.runtimeOverview.hint",
  },
  runtimeDatasets: {
    titleKey: "view.runtimeDatasets.title",
    hintKey: "view.runtimeDatasets.hint",
  },
  drift: { titleKey: "view.drift.title", hintKey: "view.drift.hint" },
  archaeology: { titleKey: "view.archaeology.title", hintKey: "view.archaeology.hint" },
  history: { titleKey: "view.history.title", hintKey: "view.history.hint" },
  git: { titleKey: "view.git.title", hintKey: "view.git.hint" },
  quality: { titleKey: "view.quality.title", hintKey: "view.quality.hint" },
  ownership: { titleKey: "view.ownership.title", hintKey: "view.ownership.hint" },
  assistant: { titleKey: "view.assistant.title", hintKey: "view.assistant.hint" },
  docs: { titleKey: "view.docs.title", hintKey: "view.docs.hint" },
  settings: { titleKey: "view.settings.title", hintKey: "view.settings.hint" },
};

export default function App() {
  const { repositoryId, view, theme, sidebarCollapsed, sidebarWidth, autoRefresh, autoRefreshSeconds, setRepository, setView, toggleTheme, toggleSidebar, setSidebarWidth, toggleAutoRefresh } =
    useApp();
  const queryClient = useQueryClient();
  const toast = useToast();
  const { t } = useI18n();
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const autoBusy = useRef(false);

  const repositories = useQuery({
    queryKey: ["repositories"],
    queryFn: api.listRepositories,
    enabled: backendAvailable,
  });

  useEffect(() => {
    if (!repositories.data) return;
    const exists = repositories.data.some(
      (entry) => entry.repository.id === repositoryId,
    );
    if (!exists) {
      setRepository(repositories.data[0]?.repository.id ?? null);
    }
  }, [repositoryId, repositories.data, setRepository]);

  const current = repositories.data?.find((entry) => entry.repository.id === repositoryId) ?? null;

  const addRepository = useCallback(async () => {
    setError(null);
    try {
      const target = path.trim() || (backendAvailable ? ((await api.chooseDirectory()) ?? "") : "");
      if (!target) {
        setError("Choose a repository folder first.");
        return;
      }
      setBusy("add");
      const record = await api.addRepository(target);
      setPath("");
      await queryClient.invalidateQueries({ queryKey: ["repositories"] });
      setRepository(record.id);
      setView("settings");
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(null);
    }
  }, [path, queryClient, setRepository, setView]);

  const reindex = useCallback(async () => {
    if (!current) return;
    setError(null);
    setBusy("index");
    try {
      await api.indexRepository(current.repository.root, { includeGit: true, maxCommits: 200 });
      await queryClient.invalidateQueries();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(null);
    }
  }, [current, queryClient]);

  // Auto-refresh polls the incremental index while it is enabled.
  useEffect(() => {
    if (!autoRefresh || !current || !backendAvailable) return;
    const root = current.repository.root;
    const timer = window.setInterval(() => {
      if (autoBusy.current) return;
      autoBusy.current = true;
      void api
        .indexRepository(root, { includeGit: true, maxCommits: 200 })
        .then(() => queryClient.invalidateQueries())
        .catch((cause: unknown) => {
          toast.push({ title: "Auto-refresh failed", message: errorMessage(cause), tone: "warning" });
        })
        .finally(() => {
          autoBusy.current = false;
        });
    }, Math.max(5, autoRefreshSeconds) * 1000);
    return () => window.clearInterval(timer);
  }, [autoRefresh, autoRefreshSeconds, current, queryClient, toast]);

  // Alerts produced by the last index run become toasts, once each.
  const alerts = useQuery({
    queryKey: ["alerts", repositoryId],
    queryFn: () => api.alerts(repositoryId!),
    enabled: backendAvailable && repositoryId !== null,
  });
  useEffect(() => {
    if (!alerts.data) return;
    for (const alert of alerts.data.alerts) {
      if (wasSeen(alert.key)) continue;
      markSeen(alert.key);
      toast.push({
        title: alert.title,
        message: alert.message,
        tone:
          alert.severity === "danger" ? "danger" : alert.severity === "warning" ? "warning" : "info",
      });
    }
  }, [alerts.data, toast]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const meta = event.ctrlKey || event.metaKey;
      if (meta && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((open) => !open);
      } else if (meta && event.shiftKey && event.key.toLowerCase() === "f") {
        event.preventDefault();
        setView("search");
      } else if (meta && /^[1-9]$/.test(event.key)) {
        event.preventDefault();
        const target = NAV[Number(event.key) - 1];
        if (target) setView(target.id);
      } else if (meta && event.key.toLowerCase() === "b") {
        event.preventDefault();
        toggleSidebar();
      } else if (event.key === "Escape") {
        setPaletteOpen(false);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [toggleSidebar, setView]);

  return (
    <div className="flex h-full min-h-0 bg-canvas text-ink">
      <aside
        className="flex shrink-0 flex-col border-r border-line bg-sidebar transition-[width] duration-200 ease-smooth"
        style={{ width: sidebarCollapsed ? 64 : sidebarWidth }}
      >
        <div className={"flex items-center gap-2.5 px-3 py-3 " + (sidebarCollapsed ? "justify-center" : "")}>
          <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-line bg-card">
            <Binary className="h-4 w-4 text-primary" />
          </div>
          {sidebarCollapsed ? null : (
            <div className="min-w-0 flex-1 animate-fade-in">
              <p className="truncate text-[13px] font-semibold tracking-tight">{t("app.name")}</p>
              <p className="truncate font-mono text-[10px] text-muted">v{version}</p>
            </div>
          )}
          {sidebarCollapsed ? null : (
            <IconButton label={t("sidebar.collapse")} onClick={toggleSidebar}>
              <PanelLeftClose className="h-4 w-4" />
            </IconButton>
          )}
        </div>

        {sidebarCollapsed ? (
          <div className="px-3 pb-2">
            <button
              type="button"
              onClick={toggleSidebar}
              title={t("sidebar.expand")}
              aria-label={t("sidebar.expand")}
              className="btn-ghost h-8 w-full"
            >
              <PanelLeftOpen className="h-4 w-4" />
            </button>
          </div>
        ) : null}

        <nav className="flex-1 overflow-y-auto px-2 pb-3">
          {NAV_GROUPS.map((group) => (
            <div key={group.labelKey} className="mb-3">
              {sidebarCollapsed ? (
                <div className="mx-2 my-2 border-t border-line" />
              ) : (
                <p className="overline px-2 pb-1 pt-1">
                  {t(group.labelKey)}
                </p>
              )}
              {group.items.map((item) => {
                const Icon = item.icon;
                const active = item.id === view;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setView(item.id)}
                    title={sidebarCollapsed ? t(item.labelKey) : undefined}
                    aria-current={active ? "page" : undefined}
                    className={
                      "nav-item " +
                      (active ? "nav-item-active " : "") +
                      (sidebarCollapsed ? "justify-center px-0" : "")
                    }
                  >
                    {active ? (
                      <span className="absolute left-0 top-1/2 h-4 w-[2px] -translate-y-1/2 rounded-r bg-primary" />
                    ) : null}
                    <Icon className={"h-4 w-4 shrink-0 " + (active ? "text-primary" : "")} />
                    {sidebarCollapsed ? null : <span className="truncate">{t(item.labelKey)}</span>}
                  </button>
                );
              })}
            </div>
          ))}
        </nav>

        <div className={"border-t border-line p-2 " + (sidebarCollapsed ? "flex flex-col items-center gap-1" : "flex items-center gap-1")}>
          <IconButton label={theme === "dark" ? t("theme.toLight") : t("theme.toDark")} onClick={toggleTheme}>
            {theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
          </IconButton>
          <IconButton label={t("palette.open")} onClick={() => setPaletteOpen(true)}>
            <Command className="h-4 w-4" />
          </IconButton>
          {sidebarCollapsed ? null : (
            <span className="ml-auto pr-1 font-mono text-[10px] text-muted">Ctrl+K</span>
          )}
        </div>
      </aside>

      {sidebarCollapsed ? null : (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label={t("sidebar.resize")}
          title={t("sidebar.resize")}
          className="group relative z-10 -ml-[3px] -mr-[3px] w-[7px] shrink-0 cursor-col-resize"
          onPointerDown={(event) => {
            event.preventDefault();
            const startX = event.clientX;
            const startWidth = sidebarWidth;
            const move = (moveEvent: PointerEvent) =>
              setSidebarWidth(startWidth + moveEvent.clientX - startX);
            const stop = () => {
              window.removeEventListener("pointermove", move);
              window.removeEventListener("pointerup", stop);
            };
            window.addEventListener("pointermove", move);
            window.addEventListener("pointerup", stop);
          }}
        >
          <span className="absolute inset-y-0 left-[3px] w-px bg-transparent transition-colors group-hover:bg-primary/60" />
        </div>
      )}

      <div className="flex min-w-0 flex-1 flex-col">
        <header
          data-tauri-drag-region
          className="flex h-16 items-center gap-3 border-b border-line bg-sidebar/60 px-5"
        >
          <div data-tauri-drag-region className="min-w-0 flex-1">
            <h1
              data-tauri-drag-region
              className="truncate text-[17px] font-semibold leading-tight tracking-[-0.01em]"
            >
              {t(TITLES[view].titleKey)}
            </h1>
            <p data-tauri-drag-region className="truncate text-[11.5px] text-muted">
              {current ? t(TITLES[view].hintKey) : t("header.addRepository")}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            {repositories.data && repositories.data.length > 0 ? (
              <div className="flex items-center gap-1.5 rounded-[7px] border border-line bg-card px-2 py-1">
                <span className="font-mono text-[10px] uppercase tracking-wide text-muted">{t("header.repo")}</span>
                <select
                  className="max-w-[190px] bg-transparent text-[12px] text-ink outline-none"
                  aria-label={t("header.repo")}
                  value={repositoryId ?? ""}
                  onChange={(event) => setRepository(Number(event.target.value))}
                >
                  {repositories.data.map((entry) => (
                    <option key={entry.repository.id} value={entry.repository.id}>
                      {entry.repository.name}
                    </option>
                  ))}
                </select>
              </div>
            ) : null}
            <button type="button" className="btn" onClick={() => void addRepository()} disabled={busy !== null}>
              <FolderPlus className="h-3.5 w-3.5" />
              {t("header.add")}
            </button>
            {current ? (
              <button
                type="button"
                className={"btn " + (autoRefresh ? "border-primary/50 text-primary" : "")}
                onClick={toggleAutoRefresh}
                title={
                  autoRefresh
                    ? t("header.autoOn", { seconds: autoRefreshSeconds })
                    : t("header.autoOff")
                }
              >
                <RefreshCw className="h-3.5 w-3.5" />
                {autoRefresh ? t("header.autoSeconds", { seconds: autoRefreshSeconds }) : t("header.auto")}
              </button>
            ) : null}
            {current ? (
              <button type="button" className="btn-primary" onClick={() => void reindex()} disabled={busy !== null}>
                <RefreshCw className={"h-3.5 w-3.5 " + (busy === "index" ? "animate-spin" : "")} />
                {busy === "index" ? t("header.indexing") : t("header.reindex")}
              </button>
            ) : null}
            {backendAvailable ? (
              <div className="ml-1 flex items-center gap-0.5 border-l border-line pl-2">
                <WindowControls />
              </div>
            ) : null}
          </div>
        </header>

        <main className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto w-full max-w-[1500px] px-5 py-4">
            <BackendNotice />
            {error ? (
              <div className="mb-3">
                <ErrorBox message={error} />
              </div>
            ) : null}
            {repositories.isError ? (
              <div className="mb-3">
                <ErrorBox message={errorMessage(repositories.error)} />
              </div>
            ) : null}

            {repositories.data && repositories.data.length === 0 ? (
              <Empty
                title={t("empty.noRepository")}
                message={t("empty.noRepositoryHint")}
                action={
                  <div className="flex w-full max-w-lg items-center gap-2">
                    <input
                      className="input"
                      placeholder="C:\\projects\\my-app"
                      value={path}
                      onChange={(event) => setPath(event.target.value)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") void addRepository();
                      }}
                    />
                    <button
                      type="button"
                      className="btn-primary"
                      onClick={() => void addRepository()}
                      disabled={busy !== null}
                    >
                      <FolderPlus className="h-3.5 w-3.5" /> {t("header.add")}
                    </button>
                  </div>
                }
              />
            ) : (
              <div key={view} className="animate-fade-up">
                <ViewBoundary view={view}>
                  <RepositoryView view={view} />
                </ViewBoundary>
              </div>
            )}
          </div>
        </main>

        <footer className="flex h-[34px] items-center gap-3 border-t border-line px-5 text-[10.5px] text-muted">
          <span className="flex items-center gap-1.5">
            <span
              className={"h-1.5 w-1.5 rounded-full " + (backendAvailable ? "bg-success" : "bg-danger")}
            />
            {backendAvailable ? t("footer.connected") : t("footer.offline")}
          </span>
          {current ? (
            <>
              <span className="text-line">|</span>
              <span className="max-w-[40%] truncate font-mono">{current.repository.root}</span>
              <span className="text-line">|</span>
              <span className="font-mono">
                {t("footer.counts", {
                  files: current.counts.files,
                  symbols: current.counts.symbols,
                  edges: current.counts.edges,
                })}
              </span>
              <span className="text-line">|</span>
              <span className="font-mono">
                {t("footer.indexed", {
                  when: current.repository.last_indexed_at ?? t("common.never"),
                })}
              </span>
            </>
          ) : null}
          <span className="ml-auto flex items-center gap-1.5">
            <span className="kbd">Ctrl</span>
            <span className="kbd">K</span>
            <span>{t("footer.palette")}</span>
          </span>
        </footer>
      </div>

      {paletteOpen ? (
        <CommandPalette
          onClose={() => setPaletteOpen(false)}
          repositories={repositories.data ?? []}
          onReindex={() => void reindex()}
        />
      ) : null}
    </div>
  );
}

interface PaletteEntry {
  id: string;
  label: string;
  hint?: string;
  group: string;
  icon?: typeof LayoutDashboard;
  run: () => void;
}

/** Ctrl+K: one launcher for screens, repositories, files and actions. */
function CommandPalette({
  onClose,
  repositories,
  onReindex,
}: {
  onClose: () => void;
  repositories: RepositorySummary[];
  onReindex: () => void;
}) {
  const view = useApp((state) => state.view);
  const repositoryId = useApp((state) => state.repositoryId);
  const setView = useApp((state) => state.setView);
  const setRepository = useApp((state) => state.setRepository);
  const selectFile = useApp((state) => state.selectFile);
  const toggleTheme = useApp((state) => state.toggleTheme);
  const toggleSidebar = useApp((state) => state.toggleSidebar);
  const toggleAutoRefresh = useApp((state) => state.toggleAutoRefresh);
  const autoRefresh = useApp((state) => state.autoRefresh);
  const { t } = useI18n();
  const [query, setQuery] = useState("");
  const [submitted, setSubmitted] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);
  const [cursor, setCursor] = useState(0);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  // File results are searched after a short pause, never on every keystroke.
  useEffect(() => {
    const timer = window.setTimeout(() => setSubmitted(query.trim()), 180);
    return () => window.clearTimeout(timer);
  }, [query]);

  const files = useQuery({
    queryKey: ["palette-files", repositoryId, submitted],
    queryFn: () => api.search(repositoryId!, submitted, 8),
    enabled: repositoryId !== null && submitted.length >= 2,
  });

  const entries: PaletteEntry[] = [];
  for (const item of NAV) {
    entries.push({
      id: "nav:" + item.id,
      label: t(item.labelKey),
      group: t("palette.screens"),
      icon: item.icon,
      run: () => {
        setView(item.id);
        onClose();
      },
    });
  }
  for (const repository of repositories) {
    entries.push({
      id: "repo:" + repository.repository.id,
      label: repository.repository.name,
      hint: repository.repository.root,
      group: t("palette.repositories"),
      run: () => {
        setRepository(repository.repository.id);
        onClose();
      },
    });
  }
  if (repositoryId !== null) {
    for (const hit of files.data?.hits ?? []) {
      entries.push({
        id: "file:" + hit.kind + hit.path + hit.name,
        label: hit.name,
        hint: hit.path,
        group: t("palette.files"),
        run: () => {
          selectFile(hit.path);
          setView("explorer");
          onClose();
        },
      });
    }
  }
  entries.push({
    id: "action:theme",
    label: t("palette.toggleTheme"),
    group: t("palette.actions"),
    run: () => {
      toggleTheme();
      onClose();
    },
  });
  entries.push({
    id: "action:sidebar",
    label: t("palette.toggleSidebar"),
    group: t("palette.actions"),
    run: () => {
      toggleSidebar();
      onClose();
    },
  });
  entries.push({
    id: "action:auto",
    label: t(autoRefresh ? "palette.autoOff" : "palette.autoOn"),
    group: t("palette.actions"),
    run: () => {
      toggleAutoRefresh();
      onClose();
    },
  });
  if (repositoryId !== null) {
    entries.push({
      id: "action:reindex",
      label: t("palette.reindex"),
      group: t("palette.actions"),
      run: () => {
        onReindex();
        onClose();
      },
    });
  }
  entries.push({
    id: "action:settings",
    label: t("palette.openSettings"),
    group: t("palette.actions"),
    run: () => {
      setView("settings");
      onClose();
    },
  });

  const needle = query.trim().toLowerCase();
  const matches = needle
    ? entries.filter((entry) =>
        (entry.label + " " + (entry.hint ?? "") + " " + entry.group)
          .toLowerCase()
          .includes(needle),
      )
    : entries;
  const active = Math.min(cursor, Math.max(0, matches.length - 1));

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 px-4 pt-[12vh] animate-fade-in"
      onMouseDown={onClose}
    >
      <div
        className="w-full max-w-lg overflow-hidden rounded-[9px] border border-line bg-card animate-fade-up"
        style={{ boxShadow: "0 18px 48px hsl(220 40% 4% / 0.35)" }}
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="flex items-center gap-2 border-b border-line px-3 py-2.5">
          <Search className="h-3.5 w-3.5 text-muted" />
          <input
            ref={inputRef}
            className="w-full bg-transparent text-[13px] text-ink outline-none placeholder:text-muted"
            placeholder={t("palette.placeholderLong")}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setCursor(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setCursor((value) => (value + 1) % Math.max(1, matches.length));
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setCursor((value) => (value - 1 + matches.length) % Math.max(1, matches.length));
              } else if (event.key === "Enter" && matches[active]) {
                matches[active].run();
              }
            }}
          />
          <span className="kbd">Esc</span>
        </div>
        <ul className="max-h-[60vh] overflow-y-auto p-1.5">
          {matches.length === 0 ? (
            <li className="px-2 py-3 text-[11.5px] text-muted">{t("palette.noMatch")}</li>
          ) : (
            matches.map((entry, index) => {
              const Icon = entry.icon;
              const header = index === 0 || matches[index - 1].group !== entry.group;
              return (
                <Fragment key={entry.id}>
                  {header ? (
                    <li className="overline px-2 pb-1 pt-2">{entry.group}</li>
                  ) : null}
                  <li>
                    <button
                      type="button"
                      onMouseEnter={() => setCursor(index)}
                      onClick={entry.run}
                      className={
                        "flex w-full items-center gap-2.5 rounded-[6px] px-2 py-1.5 text-left text-[13px] transition-colors " +
                        (index === active ? "bg-elevated text-ink" : "text-muted hover:bg-elevated/60")
                      }
                    >
                      <span className="flex h-3.5 w-3.5 shrink-0 items-center justify-center">
                        {Icon ? (
                          <Icon className="h-3.5 w-3.5" />
                        ) : (
                          <span className="h-1.5 w-1.5 rounded-full bg-muted/60" />
                        )}
                      </span>
                      <span className="min-w-0 flex-1">
                        <span className="block truncate">{entry.label}</span>
                        {entry.hint ? (
                          <span className="block truncate font-mono text-[10px] text-muted/70">
                            {entry.hint}
                          </span>
                        ) : null}
                      </span>
                      {entry.id === "nav:" + view ? (
                        <span className="font-mono text-[10px] text-muted">{t("palette.current")}</span>
                      ) : null}
                      {index === active ? <CornerDownLeft className="h-3 w-3 text-muted" /> : null}
                    </button>
                  </li>
                </Fragment>
              );
            })
          )}
        </ul>
      </div>
    </div>
  );
}

/** Custom window chrome: the window is undecorated, so these are the only controls. */
function WindowControls() {
  const { t } = useI18n();
  const [maximized, setMaximized] = useState(true);

  useEffect(() => {
    let active = true;
    // Restoring or maximizing from the OS (double click, Win+arrow) also
    // resizes the window, so the icon follows the real state.
    const sync = () => {
      void api
        .windowIsMaximized()
        .then((value) => {
          if (active) setMaximized(value);
        })
        .catch(() => {});
    };
    sync();
    window.addEventListener("resize", sync);
    return () => {
      active = false;
      window.removeEventListener("resize", sync);
    };
  }, []);

  const toggle = () => {
    void api
      .windowToggleMaximize()
      .then((value) => setMaximized(value))
      .catch(() => {});
  };

  return (
    <>
      <button
        type="button"
        className="window-control"
        onClick={() => void api.windowMinimize()}
        title={t("window.minimize")}
        aria-label={t("window.minimize")}
      >
        <Minus className="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        className="window-control"
        onClick={toggle}
        title={maximized ? t("window.restore") : t("window.maximize")}
        aria-label={maximized ? t("window.restore") : t("window.maximize")}
      >
        {maximized ? <Copy className="h-3 w-3" /> : <Square className="h-3 w-3" />}
      </button>
      <button
        type="button"
        className="window-control window-control-close"
        onClick={() => void api.windowClose()}
        title={t("window.close")}
        aria-label={t("window.close")}
      >
        <X className="h-3.5 w-3.5" />
      </button>
    </>
  );
}

function RepositoryView({ view }: { view: ViewId }) {
  const repositoryId = useApp((state) => state.repositoryId);
  const { t } = useI18n();
  if (repositoryId === null) {
    return <Empty title={t("empty.selectRepository")} message={t("empty.selectRepositoryHint")} />;
  }
  switch (view) {
    case "overview":
      return <Overview repositoryId={repositoryId} />;
    case "architecture":
      return <Architecture repositoryId={repositoryId} />;
    case "rules":
      return <ArchitectureRules repositoryId={repositoryId} />;
    case "explorer":
      return <Explorer repositoryId={repositoryId} />;
    case "search":
      return <SearchView repositoryId={repositoryId} />;
    case "impact":
      return <Impact repositoryId={repositoryId} />;
    case "change":
      return <ChangeRadar repositoryId={repositoryId} />;
    case "incident":
      return <IncidentMode repositoryId={repositoryId} />;
    case "tests":
      return <TestIntelligence repositoryId={repositoryId} />;
    case "investigations":
      return <Investigations repositoryId={repositoryId} />;
    case "flow":
      return <DataFlow repositoryId={repositoryId} />;
    case "runtime":
      return <TraceExplorer repositoryId={repositoryId} />;
    case "execution":
      return <ExecutionGraph repositoryId={repositoryId} />;
    case "performance":
      return <Performance repositoryId={repositoryId} />;
    case "behaviour":
      return <BehaviourChanges repositoryId={repositoryId} />;
    case "runtimeOverview":
      return <RuntimeOverview repositoryId={repositoryId} />;
    case "runtimeDatasets":
      return <RuntimeDatasets repositoryId={repositoryId} />;
    case "drift":
      return <Drift repositoryId={repositoryId} />;
    case "archaeology":
      return <Archaeology repositoryId={repositoryId} />;
    case "history":
      return <History repositoryId={repositoryId} />;
    case "git":
      return <GitView repositoryId={repositoryId} />;
    case "quality":
      return <Quality repositoryId={repositoryId} />;
    case "ownership":
      return <Ownership repositoryId={repositoryId} />;
    case "assistant":
      return <Assistant repositoryId={repositoryId} />;
    case "docs":
      return <Docs />;
    case "settings":
      return <SettingsView />;
    default:
      return null;
  }
}

const SEEN_ALERTS_KEY = "codecursor.seenAlerts";

function readSeenAlerts(): string[] {
  try {
    const raw = window.localStorage.getItem(SEEN_ALERTS_KEY);
    const list: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(list) ? list.filter((entry): entry is string => typeof entry === "string") : [];
  } catch {
    return [];
  }
}

function wasSeen(key: string): boolean {
  return readSeenAlerts().includes(key);
}

function markSeen(key: string) {
  const list = [...readSeenAlerts().filter((entry) => entry !== key), key].slice(-200);
  try {
    window.localStorage.setItem(SEEN_ALERTS_KEY, JSON.stringify(list));
  } catch {
    // Storage can be disabled; the toast simply repeats next session.
  }
}