import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Binary,
  BookOpen,
  Bot,
  Boxes,
  Braces,
  Command,
  CornerDownLeft,
  FolderPlus,
  GitBranch,
  LayoutDashboard,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  RefreshCw,
  Search,
  Settings as SettingsIcon,
  ShieldCheck,
  Sun,
  Waypoints,
} from "lucide-react";
import { api, backendAvailable, errorMessage } from "./api";
import { BackendNotice, Empty, ErrorBox, IconButton, ViewBoundary } from "./components";
import { useApp, type ViewId } from "./store";
import Overview from "./views/Overview";
import Architecture from "./views/Architecture";
import Explorer from "./views/Explorer";
import SearchView from "./views/SearchView";
import Impact from "./views/Impact";
import GitView from "./views/GitView";
import Quality from "./views/Quality";
import Assistant from "./views/Assistant";
import Docs from "./views/Docs";
import SettingsView from "./views/Settings";

interface NavItem {
  id: ViewId;
  label: string;
  icon: typeof LayoutDashboard;
}

interface NavGroup {
  label: string;
  items: NavItem[];
}

const NAV_GROUPS: NavGroup[] = [
  {
    label: "Analyze",
    items: [
      { id: "overview", label: "Overview", icon: LayoutDashboard },
      { id: "architecture", label: "Architecture", icon: Boxes },
      { id: "quality", label: "Quality", icon: ShieldCheck },
      { id: "impact", label: "Impact", icon: Waypoints },
    ],
  },
  {
    label: "Inspect",
    items: [
      { id: "explorer", label: "Explorer", icon: Braces },
      { id: "search", label: "Search", icon: Search },
      { id: "git", label: "Git history", icon: GitBranch },
    ],
  },
  {
    label: "Knowledge",
    items: [
      { id: "assistant", label: "Assistant", icon: Bot },
      { id: "docs", label: "Documentation", icon: BookOpen },
    ],
  },
  { label: "System", items: [{ id: "settings", label: "Settings", icon: SettingsIcon }] },
];

const NAV: NavItem[] = NAV_GROUPS.flatMap((group) => group.items);

const TITLES: Record<ViewId, { title: string; hint: string }> = {
  overview: { title: "Overview", hint: "Every counter comes from the last index run" },
  architecture: { title: "Architecture", hint: "Double-click a file to open it in the explorer" },
  explorer: { title: "Explorer", hint: "Source, symbols and imports for one file" },
  search: { title: "Search", hint: "Symbols, files and paths in one query" },
  impact: { title: "Impact", hint: "What breaks when a file changes" },
  git: { title: "Git history", hint: "Churn, hot files and co-changing pairs" },
  quality: { title: "Quality", hint: "Rules evaluated against the indexed snapshot" },
  assistant: { title: "Assistant", hint: "Answers grounded in indexed facts" },
  docs: { title: "Documentation", hint: "How the index is built" },
  settings: { title: "Settings", hint: "Repositories, indexing and AI provider" },
};

export default function App() {
  const { repositoryId, view, theme, sidebarCollapsed, setRepository, setView, toggleTheme, toggleSidebar } =
    useApp();
  const queryClient = useQueryClient();
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);

  const repositories = useQuery({
    queryKey: ["repositories"],
    queryFn: api.listRepositories,
    enabled: backendAvailable,
  });

  useEffect(() => {
    if (repositoryId === null && repositories.data && repositories.data.length > 0) {
      setRepository(repositories.data[0].repository.id);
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

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const meta = event.ctrlKey || event.metaKey;
      if (meta && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((open) => !open);
      } else if (meta && event.key.toLowerCase() === "b") {
        event.preventDefault();
        toggleSidebar();
      } else if (event.key === "Escape") {
        setPaletteOpen(false);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [toggleSidebar]);

  return (
    <div className="flex h-full min-h-0 bg-canvas text-ink">
      <aside
        className={
          "flex shrink-0 flex-col border-r border-line bg-sidebar transition-[width] duration-200 ease-smooth " +
          (sidebarCollapsed ? "w-[62px]" : "w-[236px]")
        }
      >
        <div className={"flex items-center gap-2.5 px-3 py-3 " + (sidebarCollapsed ? "justify-center" : "")}>
          <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-line bg-card">
            <Binary className="h-4 w-4 text-primary" />
          </div>
          {sidebarCollapsed ? null : (
            <div className="min-w-0 flex-1 animate-fade-in">
              <p className="truncate text-[13px] font-semibold tracking-tight">CodeCursor</p>
              <p className="truncate font-mono text-[10px] text-muted">v0.2.0</p>
            </div>
          )}
          {sidebarCollapsed ? null : (
            <IconButton label="Collapse sidebar (Ctrl+B)" onClick={toggleSidebar}>
              <PanelLeftClose className="h-4 w-4" />
            </IconButton>
          )}
        </div>

        {sidebarCollapsed ? (
          <div className="px-3 pb-2">
            <button
              type="button"
              onClick={toggleSidebar}
              title="Expand sidebar (Ctrl+B)"
              aria-label="Expand sidebar"
              className="btn-ghost h-8 w-full"
            >
              <PanelLeftOpen className="h-4 w-4" />
            </button>
          </div>
        ) : null}

        <nav className="flex-1 overflow-y-auto px-2 pb-3">
          {NAV_GROUPS.map((group) => (
            <div key={group.label} className="mb-3">
              {sidebarCollapsed ? (
                <div className="mx-2 my-2 border-t border-line" />
              ) : (
                <p className="px-2 pb-1 pt-1 text-[10px] font-medium uppercase tracking-[0.1em] text-muted/80">
                  {group.label}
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
                    title={sidebarCollapsed ? item.label : undefined}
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
                    {sidebarCollapsed ? null : <span className="truncate">{item.label}</span>}
                  </button>
                );
              })}
            </div>
          ))}
        </nav>

        <div className={"border-t border-line p-2 " + (sidebarCollapsed ? "flex flex-col items-center gap-1" : "flex items-center gap-1")}>
          <IconButton label={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"} onClick={toggleTheme}>
            {theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
          </IconButton>
          <IconButton label="Command palette (Ctrl+K)" onClick={() => setPaletteOpen(true)}>
            <Command className="h-4 w-4" />
          </IconButton>
          {sidebarCollapsed ? null : (
            <span className="ml-auto pr-1 font-mono text-[10px] text-muted">Ctrl+K</span>
          )}
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex flex-wrap items-center gap-3 border-b border-line bg-sidebar/60 px-5 py-2.5">
          <div className="min-w-0 flex-1">
            <h1 className="truncate text-[15px] font-semibold leading-tight">{TITLES[view].title}</h1>
            <p className="truncate text-[11.5px] text-muted">
              {current
                ? TITLES[view].hint
                : "Add a repository to begin"}
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            {repositories.data && repositories.data.length > 0 ? (
              <div className="flex items-center gap-1.5 rounded-md border border-line bg-card px-2 py-1">
                <span className="font-mono text-[10px] uppercase tracking-wide text-muted">repo</span>
                <select
                  className="max-w-[190px] bg-transparent text-[12.5px] text-ink outline-none"
                  aria-label="Repository"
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
              Add
            </button>
            {current ? (
              <button type="button" className="btn-primary" onClick={() => void reindex()} disabled={busy !== null}>
                <RefreshCw className={"h-3.5 w-3.5 " + (busy === "index" ? "animate-spin" : "")} />
                {busy === "index" ? "Indexing" : "Reindex"}
              </button>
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
                title="No repository indexed yet"
                message="Point CodeCursor at a folder on disk. Nothing leaves your machine: the index, the dependency graph and the quality rules all run locally."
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
                      <FolderPlus className="h-3.5 w-3.5" /> Add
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

        <footer className="flex items-center gap-3 border-t border-line px-5 py-1 text-[10.5px] text-muted">
          <span className="flex items-center gap-1.5">
            <span
              className={"h-1.5 w-1.5 rounded-full " + (backendAvailable ? "bg-success" : "bg-danger")}
            />
            {backendAvailable ? "engine connected" : "engine offline"}
          </span>
          {current ? (
            <>
              <span className="text-line">|</span>
              <span className="max-w-[40%] truncate font-mono">{current.repository.root}</span>
              <span className="text-line">|</span>
              <span className="font-mono">
                {current.counts.files} files · {current.counts.symbols} symbols · {current.counts.edges} edges
              </span>
              <span className="text-line">|</span>
              <span className="font-mono">indexed {current.repository.last_indexed_at ?? "never"}</span>
            </>
          ) : null}
          <span className="ml-auto flex items-center gap-1.5">
            <span className="kbd">Ctrl</span>
            <span className="kbd">K</span>
            <span>palette</span>
          </span>
        </footer>
      </div>

      {paletteOpen ? <CommandPalette onClose={() => setPaletteOpen(false)} /> : null}
    </div>
  );
}

/** Ctrl+K: jump to any screen without leaving the keyboard. */
function CommandPalette({ onClose }: { onClose: () => void }) {
  const view = useApp((state) => state.view);
  const setView = useApp((state) => state.setView);
  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);
  const [cursor, setCursor] = useState(0);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const matches = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return NAV;
    return NAV.filter((item) => item.label.toLowerCase().includes(needle) || item.id.includes(needle));
  }, [query]);

  const active = Math.min(cursor, Math.max(0, matches.length - 1));

  function choose(id: ViewId) {
    setView(id);
    onClose();
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 px-4 pt-[12vh] animate-fade-in"
      onMouseDown={onClose}
    >
      <div
        className="w-full max-w-md overflow-hidden rounded-lg border border-line bg-card animate-fade-up"
        style={{ boxShadow: "0 18px 48px hsl(220 40% 4% / 0.35)" }}
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="flex items-center gap-2 border-b border-line px-3 py-2">
          <Search className="h-3.5 w-3.5 text-muted" />
          <input
            ref={inputRef}
            className="w-full bg-transparent text-[13px] text-ink outline-none placeholder:text-muted"
            placeholder="Jump to a screen"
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
                choose(matches[active].id);
              }
            }}
          />
        </div>
        <ul className="max-h-72 overflow-y-auto p-1.5">
          {matches.length === 0 ? (
            <li className="px-2 py-3 text-[11.5px] text-muted">No screen matches that query.</li>
          ) : (
            matches.map((item, index) => {
              const Icon = item.icon;
              return (
                <li key={item.id}>
                  <button
                    type="button"
                    onMouseEnter={() => setCursor(index)}
                    onClick={() => choose(item.id)}
                    className={
                      "flex w-full items-center gap-2.5 rounded-md px-2 py-1.5 text-left text-[13px] transition-colors " +
                      (index === active ? "bg-canvas text-ink" : "text-muted hover:bg-canvas/60")
                    }
                  >
                    <Icon className="h-3.5 w-3.5" />
                    <span className="flex-1 truncate">{item.label}</span>
                    {item.id === view ? <span className="font-mono text-[10px] text-muted">current</span> : null}
                    {index === active ? <CornerDownLeft className="h-3 w-3 text-muted" /> : null}
                  </button>
                </li>
              );
            })
          )}
        </ul>
      </div>
    </div>
  );
}

function RepositoryView({ view }: { view: ViewId }) {
  const repositoryId = useApp((state) => state.repositoryId);
  if (repositoryId === null) {
    return <Empty title="Select a repository" message="Pick a repository in the header to see its intelligence." />;
  }
  switch (view) {
    case "overview":
      return <Overview repositoryId={repositoryId} />;
    case "architecture":
      return <Architecture repositoryId={repositoryId} />;
    case "explorer":
      return <Explorer repositoryId={repositoryId} />;
    case "search":
      return <SearchView repositoryId={repositoryId} />;
    case "impact":
      return <Impact repositoryId={repositoryId} />;
    case "git":
      return <GitView repositoryId={repositoryId} />;
    case "quality":
      return <Quality repositoryId={repositoryId} />;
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