import { create } from "zustand";

export type ViewId =
  | "overview"
  | "architecture"
  | "explorer"
  | "search"
  | "impact"
  | "history"
  | "git"
  | "quality"
  | "ownership"
  | "assistant"
  | "docs"
  | "settings";

export type Theme = "dark" | "light";

const THEME_KEY = "codecursor.theme";
const SIDEBAR_KEY = "codecursor.sidebar.collapsed";
const AUTO_REFRESH_KEY = "codecursor.autorefresh";
const AUTO_REFRESH_SECONDS_KEY = "codecursor.autorefresh.seconds";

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
  depth: number;
  theme: Theme;
  sidebarCollapsed: boolean;
  autoRefresh: boolean;
  autoRefreshSeconds: number;
  setRepository: (repositoryId: number | null) => void;
  setView: (view: ViewId) => void;
  selectFile: (path: string | null) => void;
  setDepth: (depth: number) => void;
  setTheme: (theme: Theme) => void;
  toggleTheme: () => void;
  toggleSidebar: () => void;
  toggleAutoRefresh: () => void;
  setAutoRefreshSeconds: (seconds: number) => void;
}

export const useApp = create<AppState>((set, get) => ({
  repositoryId: null,
  view: "overview",
  selectedFile: null,
  depth: 3,
  theme: startTheme,
  sidebarCollapsed: readStorage(SIDEBAR_KEY) === "1",
  autoRefresh: readStorage(AUTO_REFRESH_KEY) === "1",
  autoRefreshSeconds: Number(readStorage(AUTO_REFRESH_SECONDS_KEY) ?? "15") || 15,
  setRepository: (repositoryId) => set({ repositoryId, selectedFile: null }),
  setView: (view) => set({ view }),
  selectFile: (path) => set({ selectedFile: path }),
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
}));