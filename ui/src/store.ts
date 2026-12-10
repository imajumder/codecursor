import { create } from "zustand";

export type ViewId =
  | "overview"
  | "architecture"
  | "rules"
  | "explorer"
  | "search"
  | "impact"
  | "change"
  | "incident"
  | "tests"
  | "investigations"
  | "runtime"
  | "execution"
  | "performance"
  | "behaviour"
  | "runtimeOverview"
  | "runtimeDatasets"
  | "flow"
  | "drift"
  | "archaeology"
  | "history"
  | "git"
  | "quality"
  | "ownership"
  | "assistant"
  | "docs"
  | "settings";

export type Theme = "dark" | "light";

/** A question handed to the assistant by another screen, with its module. */
export interface AssistantPrompt {
  question: string;
  kind: string | null;
  subject: string | null;
}

const THEME_KEY = "codecursor.theme";
const SIDEBAR_KEY = "codecursor.sidebar.collapsed";
const SIDEBAR_WIDTH_KEY = "codecursor.sidebar.width";
const AUTO_REFRESH_KEY = "codecursor.autorefresh";
const AUTO_REFRESH_SECONDS_KEY = "codecursor.autorefresh.seconds";
const REPOSITORY_KEY = "codecursor.repository";
const VIEW_KEY = "codecursor.view";

const VIEW_IDS: ViewId[] = [
  "overview",
  "architecture",
  "rules",
  "quality",
  "impact",
  "change",
  "incident",
  "tests",
  "investigations",
  "runtime",
  "execution",
  "performance",
  "behaviour",
  "runtimeOverview",
  "runtimeDatasets",
  "flow",
  "drift",
  "archaeology",
  "history",
  "ownership",
  "explorer",
  "search",
  "git",
  "assistant",
  "docs",
  "settings",
];

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, Math.round(value)));
}

function initialRepository(): number | null {
  const stored = readStorage(REPOSITORY_KEY);
  if (!stored) return null;
  const value = Number(stored);
  return Number.isFinite(value) && value >= 0 ? value : null;
}

function initialView(): ViewId {
  const stored = readStorage(VIEW_KEY);
  return VIEW_IDS.includes(stored as ViewId) ? (stored as ViewId) : "overview";
}

function readStorage(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function writeStorage(key: string, value: string) {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Storage can be disabled; the theme still applies for this session.
  }
}

function initialTheme(): Theme {
  const stored = readStorage(THEME_KEY);
  if (stored === "light" || stored === "dark") return stored;
  const prefersLight =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: light)").matches;
  return prefersLight ? "light" : "dark";
}

function applyTheme(theme: Theme) {
  if (typeof document === "undefined") return;
  document.documentElement.setAttribute("data-theme", theme);
}

const startTheme = initialTheme();
applyTheme(startTheme);

interface AppState {
  repositoryId: number | null;
  view: ViewId;
  selectedFile: string | null;
  /// 1-based line to reveal in the source viewer, when the evidence names one.
  selectedLine: number | null;
  depth: number;
  theme: Theme;
  sidebarCollapsed: boolean;
  sidebarWidth: number;
  autoRefresh: boolean;
  autoRefreshSeconds: number;
  explorerLanguage: string | null;
  explorerParseStatus: string | null;
  /// A question handed to the assistant by another screen, consumed on open.
  assistantPrompt: AssistantPrompt | null;
  /// Dataset preselected as the Behaviour Changes baseline by another screen.
  behaviourBaseline: number | null;
  /// Runtime evidence to open: a dataset and optionally one of its traces.
  runtimeRequest: { datasetId: number; traceId: string | null } | null;
  setRepository: (repositoryId: number | null) => void;
  setView: (view: ViewId) => void;
  selectFile: (path: string | null, line?: number | null) => void;
  setDepth: (depth: number) => void;
  setTheme: (theme: Theme) => void;
  toggleTheme: () => void;
  toggleSidebar: () => void;
  setSidebarWidth: (width: number) => void;
  toggleAutoRefresh: () => void;
  setAutoRefreshSeconds: (seconds: number) => void;
  setExplorerLanguage: (language: string | null) => void;
  setExplorerParseStatus: (status: string | null) => void;
  askAssistant: (question: string, kind?: string | null, subject?: string | null) => void;
  clearAssistantPrompt: () => void;
  setBehaviourBaseline: (id: number | null) => void;
  openRuntime: (request: { datasetId: number; traceId: string | null }) => void;
  clearRuntimeRequest: () => void;
}

export const useApp = create<AppState>((set, get) => ({
  repositoryId: initialRepository(),
  view: initialView(),
  selectedFile: null,
  selectedLine: null,
  depth: 3,
  theme: startTheme,
  sidebarCollapsed: readStorage(SIDEBAR_KEY) === "1",
  sidebarWidth: clamp(Number(readStorage(SIDEBAR_WIDTH_KEY) ?? "256") || 256, 220, 320),
  autoRefresh: readStorage(AUTO_REFRESH_KEY) === "1",
  autoRefreshSeconds: Number(readStorage(AUTO_REFRESH_SECONDS_KEY) ?? "15") || 15,
  explorerLanguage: null,
  explorerParseStatus: null,
  assistantPrompt: null,
  behaviourBaseline: null,
  runtimeRequest: null,
  setRepository: (repositoryId) => {
    if (repositoryId === null) {
      writeStorage(REPOSITORY_KEY, "");
    } else {
      writeStorage(REPOSITORY_KEY, String(repositoryId));
    }
    set({ repositoryId, selectedFile: null });
  },
  setView: (view) => {
    writeStorage(VIEW_KEY, view);
    set({ view });
  },
  selectFile: (path, line = null) => set({ selectedFile: path, selectedLine: line }),
  setDepth: (depth) => set({ depth }),
  setTheme: (theme) => {
    applyTheme(theme);
    writeStorage(THEME_KEY, theme);
    set({ theme });
  },
  toggleTheme: () => get().setTheme(get().theme === "dark" ? "light" : "dark"),
  toggleSidebar: () =>
    set((state) => {
      const collapsed = !state.sidebarCollapsed;
      writeStorage(SIDEBAR_KEY, collapsed ? "1" : "0");
      return { sidebarCollapsed: collapsed };
    }),
  setSidebarWidth: (width) => {
    const value = clamp(width, 220, 320);
    writeStorage(SIDEBAR_WIDTH_KEY, String(value));
    set({ sidebarWidth: value });
  },
  toggleAutoRefresh: () =>
    set((state) => {
      const enabled = !state.autoRefresh;
      writeStorage(AUTO_REFRESH_KEY, enabled ? "1" : "0");
      return { autoRefresh: enabled };
    }),
  setAutoRefreshSeconds: (seconds) => {
    const value = Math.max(5, Math.min(600, Math.round(seconds) || 15));
    writeStorage(AUTO_REFRESH_SECONDS_KEY, String(value));
    set({ autoRefreshSeconds: value });
  },
  setExplorerLanguage: (explorerLanguage) => set({ explorerLanguage }),
  setExplorerParseStatus: (explorerParseStatus) => set({ explorerParseStatus }),
  askAssistant: (question, kind = null, subject = null) => {
    get().setView("assistant");
    set({ assistantPrompt: { question, kind, subject } });
  },
  clearAssistantPrompt: () => set({ assistantPrompt: null }),
  setBehaviourBaseline: (id) => set({ behaviourBaseline: id }),
  openRuntime: (request) => {
    get().setView("runtime");
    set({ runtimeRequest: request });
  },
  clearRuntimeRequest: () => set({ runtimeRequest: null }),
}));