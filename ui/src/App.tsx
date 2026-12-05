import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Binary,
  Boxes,
  Braces,
  BookOpen,
  Bot,
  FolderPlus,
  GitBranch,
  LayoutDashboard,
  RefreshCw,
  Search,
  Settings as SettingsIcon,
  ShieldCheck,
  Waypoints,
} from "lucide-react";
import { api, backendAvailable, errorMessage } from "./api";
import { BackendNotice, Empty, ErrorBox, ViewBoundary } from "./components";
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

const NAV: { id: ViewId; label: string; icon: typeof LayoutDashboard }[] = [
  { id: "overview", label: "Overview", icon: LayoutDashboard },
  { id: "architecture", label: "Architecture", icon: Boxes },
  { id: "explorer", label: "Explorer", icon: Braces },
  { id: "search", label: "Search", icon: Search },
  { id: "impact", label: "Impact Analysis", icon: Waypoints },
  { id: "git", label: "Git Intelligence", icon: GitBranch },
  { id: "quality", label: "Quality", icon: ShieldCheck },
  { id: "assistant", label: "AI Assistant", icon: Bot },
  { id: "docs", label: "Documentation", icon: BookOpen },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];

const TITLES: Record<ViewId, string> = {
  overview: "Repository overview",
  architecture: "Architecture graph",
  explorer: "Code explorer",
  search: "Search",
  impact: "Impact analysis",
  git: "Git intelligence",
  quality: "Code quality",
  assistant: "AI assistant",
  docs: "Documentation",
  settings: "Settings",
};

export default function App() {
  const { repositoryId, view, setRepository, setView } = useApp();
  const queryClient = useQueryClient();
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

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

  async function addRepository() {
    setError(null);
    setBusy("add");
    try {
      let target = path.trim();
      if (!target && backendAvailable) {
        const picked = await api.chooseDirectory();
        target = picked ?? "";
      }
      if (!target) {
        setError("Choose a repository folder first.");
        return;
      }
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
  }

  async function reindex() {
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
  }

  return (
    <div className="flex min-h-screen bg-canvas text-ink">
      <aside className="flex w-60 shrink-0 flex-col border-r border-line bg-sidebar">
        <div className="border-b border-line px-4 py-4">
          <div className="flex items-center gap-2">
            <Binary className="h-5 w-5 text-primary" />
            <span className="text-base font-semibold tracking-tight">CodeAtlas</span>
          </div>
          <p className="mt-1 text-[11px] leading-snug text-muted">See the architecture behind the code.</p>
        </div>
        <nav className="flex-1 overflow-y-auto p-2">
          {NAV.map((item) => {
            const Icon = item.icon;
            const active = item.id === view;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setView(item.id)}
                className={
                  "mb-1 flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-sm transition " +
                  (active
                    ? "bg-primary/15 text-white ring-1 ring-primary/40"
                    : "text-muted hover:bg-card hover:text-ink")
                }
              >
                <Icon className="h-4 w-4" />
                {item.label}
              </button>
            );
          })}
        </nav>
        <div className="border-t border-line p-3 text-[11px] text-muted">
          <p>local-first · offline capable</p>
          <p className="mt-1 truncate">{current ? current.repository.root : "no repository selected"}</p>
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-6 py-4">
          <div className="min-w-0">
            <h1 className="text-lg font-semibold">{TITLES[view]}</h1>
            <p className="truncate text-xs text-muted">
              {current
                ? current.repository.name +
                  " · " +
                  current.counts.files +
                  " files · " +
                  current.counts.symbols +
                  " symbols · indexed " +
                  (current.repository.last_indexed_at ?? "never")
                : "Add a repository to begin"}
            </p>
          </div>
          <div className="flex items-center gap-2">
            {repositories.data && repositories.data.length > 0 ? (
              <select
                className="input w-56"
                value={repositoryId ?? ""}
                onChange={(event) => setRepository(Number(event.target.value))}
              >
                {repositories.data.map((entry) => (
                  <option key={entry.repository.id} value={entry.repository.id}>
                    {entry.repository.name}
                  </option>
                ))}
              </select>
            ) : null}
            {current ? (
              <button type="button" className="btn" onClick={reindex} disabled={busy !== null}>
                <RefreshCw className={"h-4 w-4 " + (busy === "index" ? "animate-spin" : "")} />
                {busy === "index" ? "Indexing" : "Reindex"}
              </button>
            ) : null}
          </div>
        </header>

        <div className="flex-1 overflow-y-auto px-6 py-5">
          <BackendNotice />
          {error ? <div className="mb-4"><ErrorBox message={error} /></div> : null}
          {repositories.isError ? (
            <div className="mb-4"><ErrorBox message={errorMessage(repositories.error)} /></div>
          ) : null}

          {repositories.data && repositories.data.length === 0 ? (
            <Empty
              title="No repository indexed yet"
              message="Point CodeAtlas at a folder on disk. Nothing leaves your machine: the index, the graph and the quality rules all run locally."
              action={
                <div className="flex w-full max-w-lg items-center gap-2">
                  <input
                    className="input"
                    placeholder="C:\projects\my-app"
                    value={path}
                    onChange={(event) => setPath(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") void addRepository();
                    }}
                  />
                  <button type="button" className="btn-primary" onClick={addRepository} disabled={busy !== null}>
                    <FolderPlus className="h-4 w-4" /> Add
                  </button>
                </div>
              }
            />
          ) : (
            <ViewBoundary view={view}>
              <RepositoryView view={view} />
            </ViewBoundary>
          )}
        </div>
      </main>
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
