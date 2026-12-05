import { create } from "zustand";

export type ViewId =
  | "overview"
  | "architecture"
  | "explorer"
  | "search"
  | "impact"
  | "git"
  | "quality"
  | "assistant"
  | "docs"
  | "settings";

interface AppState {
  repositoryId: number | null;
  view: ViewId;
  selectedFile: string | null;
  depth: number;
  setRepository: (repositoryId: number | null) => void;
  setView: (view: ViewId) => void;
  selectFile: (path: string | null) => void;
  setDepth: (depth: number) => void;
}

export const useApp = create<AppState>((set) => ({
  repositoryId: null,
  view: "overview",
  selectedFile: null,
  depth: 3,
  setRepository: (repositoryId) => set({ repositoryId, selectedFile: null }),
  setView: (view) => set({ view }),
  selectFile: (path) => set({ selectedFile: path }),
  setDepth: (depth) => set({ depth }),
}));
