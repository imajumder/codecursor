// Typed bridge to the Rust service layer.
//
// Every value below arrives from the index database; the UI never fabricates data.

export interface RepositoryRecord {
  id: number;
  root: string;
  name: string;
  created_at: string;
  last_indexed_at: string | null;
  last_index_status: string | null;
}

export interface RepositoryCounts {
  files: number;
  symbols: number;
  imports: number;
  edges: number;
  total_lines: number;
  unresolved_imports: number;
  external_imports: number;
  cycle_members: number;
}

export interface LanguageStat {
  language: string;
  files: number;
  lines: number;
}

export interface ParseStatusCount {
  status: string;
  files: number;
}

export interface RepositorySummary {
  repository: RepositoryRecord;
  counts: RepositoryCounts;
  languages: LanguageStat[];
  parse_status: ParseStatusCount[];
  cycles: number;
}

export interface GraphStats {
  nodes: number;
  edges: number;
  roots: number;
  leaves: number;
  cycles: number;
  average_out_degree: number;
}

export interface Cycle {
  files: string[];
  size: number;
}

export interface SnapshotNode {
  id: string;
  label: string;
  directory: string;
  language: string;
  in_degree: number;
  out_degree: number;
}

export interface SnapshotEdge {
  source: string;
  target: string;
  kind: string;
  status: string;
}

export interface GraphSnapshot {
  nodes: SnapshotNode[];
  edges: SnapshotEdge[];
  truncated: boolean;
}

export interface GraphNodeInfo {
  node: SnapshotNode;
  cycle_member: boolean;
  line_count: number;
  symbol_count: number;
  parse_status: string;
}

export interface ArchitectureView {
  stats: GraphStats;
  snapshot: GraphSnapshot;
  nodes: GraphNodeInfo[];
  cycles: Cycle[];
}

export interface QualitySummary {
  total: number;
  errors: number;
  warnings: number;
  infos: number;
  by_rule: Record<string, number>;
}

export interface GitHead {
  is_repository: boolean;
  head: string | null;
  branch: string | null;
  commits: number;
}

export interface IndexRun {
  id: number;
  repository_id: number;
  started_at: string;
  finished_at: string | null;
  status: string;
  duration_ms: number;
  files_indexed: number;
  symbols_indexed: number;
  imports_indexed: number;
  edges_indexed: number;
  unresolved_imports: number;
  external_imports: number;
  error: string | null;
  settings_json: string;
}

export interface HealthScore {
  score: number;
  grade: string;
  weighted: number;
  per_kloc: number;
  files: number;
  lines: number;
}

export interface Overview {
  repository: RepositorySummary;
  graph: GraphStats;
  quality: QualitySummary;
  health: HealthScore;
  git: GitHead;
  recent_runs: IndexRun[];
}

export interface FileRecord {
  id: number;
  path: string;
  language: string;
  size_bytes: number;
  line_count: number;
  content_hash: string;
  parse_status: string;
  symbol_count: number;
  imported_count: number;
  dependent_count: number;
  cycle_member: boolean;
}

export interface SymbolRecord {
  id: number;
  file_id: number;
  path: string;
  name: string;
  qualified_name: string;
  kind: string;
  line_start: number;
  line_end: number;
  exported: boolean;
  signature: string | null;
}

export interface ImportRecord {
  id: number;
  path: string;
  line: number;
  specifier: string;
  kind: string;
  status: string;
  package: string | null;
  target: string | null;
  detail: string;
}

export interface ImpactReport {
  root: string;
  max_depth: number;
  direct_dependents: string[];
  transitive_dependents: string[];
  by_depth: Record<string, string[]>;
  cycles: Cycle[];
  total_affected: number;
}

export interface FileDetail {
  file: FileRecord;
  symbols: SymbolRecord[];
  imports: ImportRecord[];
  dependents: string[];
  dependencies: string[];
  impact: ImpactReport;
}

export interface FileSource {
  path: string;
  language: string;
  lines: string[];
  total_lines: number;
  truncated: boolean;
  bytes: number;
}

export interface SearchHit {
  kind: string;
  path: string;
  name: string;
  detail: string;
  score: number;
}

export interface SearchOutcome {
  query: string;
  hits: SearchHit[];
  total: number;
}

export interface FindingRecord {
  rule_id: string;
  severity: string;
  path: string;
  line: number;
  message: string;
  detail: string;
}

export interface RuleDefinition {
  id: string;
  name: string;
  description: string;
  severity: string;
}

export interface QualityView {
  health: HealthScore;
  summary: QualitySummary;
  findings: FindingRecord[];
  rules: RuleDefinition[];
}

export interface CommitRecord {
  id: number;
  sha: string;
  author: string;
  email: string;
  committed_at: string;
  summary: string;
  files_changed: number;
  insertions: number;
  deletions: number;
}

export interface HotFile {
  path: string;
  commits: number;
  churn: number;
}

export interface CoChange {
  left: string;
  right: string;
  commits: number;
}

export interface AuthorCount {
  author: string;
  commits: number;
}

export interface GitView {
  repository: GitHead;
  commits: CommitRecord[];
  hot_files: HotFile[];
  co_changes: CoChange[];
  authors: AuthorCount[];
  total_commits: number;
}

export interface AssistantAnswer {
  text: string;
  fallback: boolean;
  provider: string | null;
  model: string | null;
  latency_ms: number;
  context_chars: number;
  sources: string[];
}

export interface AiConfig {
  enabled: boolean;
  provider: string;
  base_url: string;
  model: string;
  api_key: string | null;
  temperature: number;
  max_tokens: number;
  timeout_ms: number;
}

export interface IndexReport {
  repository_id: number;
  run_id: number;
  root: string;
  name: string;
  counters: {
    files_indexed: number;
    symbols_indexed: number;
    imports_indexed: number;
    edges_indexed: number;
    unresolved_imports: number;
    external_imports: number;
    duration_ms: number;
  };
  languages: LanguageStat[];
  resolution: {
    total: number;
    resolved: number;
    partially_resolved: number;
    unresolved: number;
    external: number;
    ambiguous: number;
  };
  graph: GraphStats;
  quality: { score: number; summary: QualitySummary };
  git: { is_repository: boolean; commits: number; error: string | null };
  warnings: string[];
  diagnostics: string[];
  duration_ms: number;
}

interface TauriInternals {
  invoke(command: string, args?: Record<string, unknown>): Promise<unknown>;
}

const internals = (window as unknown as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;

export const backendAvailable = Boolean(internals && typeof internals.invoke === "function");

export const BACKEND_HINT =
  "The CodeCursor desktop backend is not connected. Start the app with the Tauri shell (cargo tauri dev) or use the codecursor CLI for the same data.";

async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!internals) {
    throw new Error(BACKEND_HINT);
  }
  return (await internals.invoke(command, args)) as T;
}

export const api = {
  listRepositories: () => invoke<RepositorySummary[]>("list_repositories"),
  addRepository: (root: string) => invoke<RepositoryRecord>("add_repository", { root }),
  removeRepository: (repositoryId: number) =>
    invoke<void>("remove_repository", { repositoryId }),
  indexRepository: (root: string, options: { includeGit: boolean; maxCommits: number }) =>
    invoke<IndexReport>("index_repository", { root, options }),
  overview: (repositoryId: number) => invoke<Overview>("repository_overview", { repositoryId }),
  architecture: (repositoryId: number, maxNodes: number) =>
    invoke<ArchitectureView>("repository_architecture", { repositoryId, maxNodes }),
  files: (repositoryId: number, language: string | null, sort: string, limit: number) =>
    invoke<FileRecord[]>("repository_files", { repositoryId, language, sort, limit }),
  fileDetail: (repositoryId: number, path: string, depth: number) =>
    invoke<FileDetail>("repository_file", { repositoryId, path, depth }),
  fileSource: (repositoryId: number, path: string) =>
    invoke<FileSource>("repository_file_source", { repositoryId, path }),
  search: (repositoryId: number, query: string, limit: number) =>
    invoke<SearchOutcome>("repository_search", { repositoryId, query, limit }),
  impact: (repositoryId: number, path: string, depth: number) =>
    invoke<ImpactReport>("repository_impact", { repositoryId, path, depth }),
  quality: (repositoryId: number) => invoke<QualityView>("repository_quality", { repositoryId }),
  git: (repositoryId: number, limit: number) =>
    invoke<GitView>("repository_git", { repositoryId, limit }),
  ask: (repositoryId: number, question: string) =>
    invoke<AssistantAnswer>("ask_repository", { repositoryId, question }),
  aiConfig: () => invoke<AiConfig>("ai_config"),
  saveAiConfig: (config: AiConfig) => invoke<void>("save_ai_config", { config }),
  chooseDirectory: () => invoke<string | null>("choose_directory"),
};

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}
