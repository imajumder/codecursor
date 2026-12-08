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
  health_score: number | null;
  reused_files: number;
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

export interface ParsedQuery {
  text: string;
  kind: string | null;
  language: string | null;
  path_prefix: string | null;
}

export interface SearchOutcome {
  query: ParsedQuery;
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

export interface ArchitectureDiagnostic {
  severity: string;
  message: string;
  line: number | null;
}

export interface ArchitectureLayer {
  id: string;
  name: string | null;
  patterns: string[];
}

export interface ArchitectureRule {
  id: string;
  name: string;
  type: string;
  from: string[];
  to: string[];
  paths: string[];
  max: number | null;
  severity: string;
  reason: string | null;
}

export interface ArchitecturePolicy {
  architecture: { version: number; enforce_layers: boolean; forbid_cycles: boolean };
  layers: ArchitectureLayer[];
  rules: ArchitectureRule[];
}

export interface ArchitecturePolicyView {
  path: string;
  exists: boolean;
  text: string;
  valid: boolean;
  diagnostics: ArchitectureDiagnostic[];
  policy: ArchitecturePolicy | null;
}

export interface ArchitectureViolation {
  rule_id: string;
  rule_name: string;
  rule_kind: string;
  severity: string;
  message: string;
  source: string;
  target: string;
  path: string[];
}

export interface ArchitectureComplianceReport {
  total_rules: number;
  evaluated_rules: number;
  compliance: number;
  counts: { errors: number; warnings: number; infos: number };
  violations: ArchitectureViolation[];
  layers: { id: string; name: string; files: number }[];
}

export interface ArchitectureCheckView {
  policy: ArchitecturePolicyView;
  files: number;
  edges: number;
  external: number;
  report: ArchitectureComplianceReport;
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

export interface HistoryFrame {
  ordinal: number;
  commit_sha: string;
  committed_at: string;
  summary: string;
  node_count: number;
  edge_count: number;
  cycle_count: number;
  cycle_members: number;
  health: number;
  nodes: string[];
  edges: [string, string][];
  truncated: boolean;
}

export interface HistorySkip {
  commit_sha: string;
  reason: string;
}

export interface HistoryAvailability {
  available: boolean;
  reason: string | null;
  built_at: string | null;
  commits: number;
  sampled: number;
  oldest: string | null;
  newest: string | null;
}

export interface HistoryView {
  repository: RepositoryRecord;
  frames: HistoryFrame[];
  availability: HistoryAvailability;
  skipped: HistorySkip[];
}

export interface RemovalSimulation {
  path: string;
  direct_dependents: string[];
  transitive_dependents: string[];
  broken_edges: number;
  orphaned: string[];
  cycles_affected: number;
  remaining_nodes: number;
  remaining_edges: number;
}

export interface BrokenEdge {
  from: string;
  to: string;
  kind: string;
  line: number;
}

export interface BulkRemovalSimulation {
  removed: string[];
  broken_edges: BrokenEdge[];
  orphaned: string[];
  transitive_dependents: string[];
  cycles_affected: number;
  remaining_nodes: number;
  remaining_edges: number;
}

export interface RenameReference {
  importer: string;
  line: number;
  specifier: string;
  proposed_specifier: string | null;
  reason: string | null;
}

export interface RenameSimulation {
  old_path: string;
  new_path: string;
  references: RenameReference[];
  dependents: string[];
  cycles_affected: number;
  broken_if_unchanged: number;
}

export interface PathChange {
  path: string;
  change_type: string;
}

export interface ImportDelta {
  path: string;
  line: number;
  specifier: string;
  status: string;
  target: string | null;
}

export interface EdgeDelta {
  source: string;
  target: string;
  kind: string;
  line: number;
}

export interface CommitGraphDiff {
  imports_added: ImportDelta[];
  imports_removed: ImportDelta[];
  edges_added: EdgeDelta[];
  edges_removed: EdgeDelta[];
  nodes_base: number;
  nodes_head: number;
  edges_base: number;
  edges_head: number;
}

export interface CommitDiff {
  base: string;
  head: string;
  files: PathChange[];
  graph: CommitGraphDiff | null;
}

export interface AuthorShare {
  author: string;
  commits: number;
  share: number;
}

export interface FileOwnership {
  path: string;
  commits: number;
  authors: AuthorShare[];
  bus_factor: number;
  top_author: string | null;
  top_share: number;
  dependents: number;
  risk: boolean;
}

export interface OwnershipView {
  repository: RepositoryRecord;
  bus_factor: number;
  contributors: number;
  risky_files: string[];
  files: FileOwnership[];
}

export interface WorkspaceRecord {
  id: number;
  name: string;
  description: string;
  created_at: string;
  repository_ids: number[];
}

export interface ScanSettings {
  excluded_directories: string[];
  excluded_patterns: string[];
  max_file_size_bytes: number;
  max_files: number;
  follow_symlinks: boolean;
  include_hidden: boolean;
  respect_gitignore: boolean;
}

export interface QualitySettings {
  large_file_lines: number;
  long_function_lines: number;
  high_fan_in: number;
  high_fan_out: number;
  god_object_members: number;
  hotspot_commits: number;
}

export interface RepositorySettings {
  scan: ScanSettings;
  quality: QualitySettings;
  included_languages: string[];
  health_threshold: number | null;
}

export interface SqlQueryResult {
  columns: string[];
  rows: (string | number | boolean | null)[][];
  truncated: boolean;
}

export interface WatchlistEntry {
  id: number;
  path: string;
  metric: string;
  threshold: number;
  created_at: string;
}

export interface Alert {
  key: string;
  kind: string;
  severity: string;
  title: string;
  message: string;
  path: string | null;
  value: number;
  threshold: number;
}

export interface AlertView {
  alerts: Alert[];
  health_threshold: number | null;
  watchlist: WatchlistEntry[];
}

export interface WatchlistInput {
  path: string;
  metric: string;
  threshold: number;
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
    reused_files: number;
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
  indexRepository: (root: string, options: { includeGit: boolean; maxCommits: number; gitFilter?: { branch?: string | null; author?: string | null; since?: string | null; until?: string | null } }) =>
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
  removal: (repositoryId: number, path: string) =>
    invoke<RemovalSimulation>("repository_removal", { repositoryId, path }),
  history: (repositoryId: number) => invoke<HistoryView>("repository_history", { repositoryId }),
  buildHistory: (repositoryId: number, branch: string | null) =>
    invoke<HistoryView>("build_repository_history", { repositoryId, branch }),
  removalMany: (repositoryId: number, paths: string[]) =>
    invoke<BulkRemovalSimulation>("repository_removal_many", { repositoryId, paths }),
  renameSimulation: (repositoryId: number, oldPath: string, newPath: string) =>
    invoke<RenameSimulation>("repository_rename_simulation", { repositoryId, oldPath, newPath }),
  commitDiff: (repositoryId: number, base: string, head: string, includeGraph: boolean) =>
    invoke<CommitDiff>("repository_commit_diff", { repositoryId, base, head, includeGraph }),
  ownership: (repositoryId: number, limit: number) =>
    invoke<OwnershipView>("repository_ownership", { repositoryId, limit }),
  listWorkspaces: () => invoke<WorkspaceRecord[]>("list_workspaces"),
  saveWorkspace: (name: string, description: string) =>
    invoke<WorkspaceRecord>("save_workspace", { name, description }),
  removeWorkspace: (workspaceId: number) => invoke<void>("remove_workspace", { workspaceId }),
  assignRepository: (workspaceId: number, repositoryId: number) =>
    invoke<void>("assign_repository", { workspaceId, repositoryId }),
  unassignRepository: (workspaceId: number, repositoryId: number) =>
    invoke<void>("unassign_repository", { workspaceId, repositoryId }),
  repositorySettings: (repositoryId: number) =>
    invoke<RepositorySettings>("repository_settings", { repositoryId }),
  saveRepositorySettings: (repositoryId: number, settings: RepositorySettings) =>
    invoke<void>("save_repository_settings", { repositoryId, settings }),
  runSql: (repositoryId: number, query: string) =>
    invoke<SqlQueryResult>("run_sql", { repositoryId, query }),
  exportReport: (repositoryId: number, what: string, format: string, path: string | null) =>
    invoke<string>("export_report", { repositoryId, what, format, path }),
  alerts: (repositoryId: number) => invoke<AlertView>("repository_alerts", { repositoryId }),
  saveWatchlist: (repositoryId: number, entries: WatchlistInput[]) =>
    invoke<void>("save_watchlist", { repositoryId, entries }),
  quality: (repositoryId: number) => invoke<QualityView>("repository_quality", { repositoryId }),
  architecturePolicy: (repositoryId: number) =>
    invoke<ArchitecturePolicyView>("architecture_policy", { repositoryId }),
  saveArchitecturePolicy: (repositoryId: number, text: string) =>
    invoke<ArchitecturePolicyView>("save_architecture_policy", { repositoryId, text }),
  architectureCheck: (repositoryId: number) =>
    invoke<ArchitectureCheckView>("architecture_check", { repositoryId }),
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
