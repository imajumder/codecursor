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
  exceptions: string[];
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
  rule_kinds: string[];
}

export interface PolicyText {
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

export interface ArchitectureLayerEdge {
  source: string;
  target: string;
  edges: number;
  violations: number;
}

export interface ArchitectureComplianceReport {
  total_rules: number;
  evaluated_rules: number;
  compliance: number;
  counts: { errors: number; warnings: number; infos: number };
  violations: ArchitectureViolation[];
  layers: { id: string; name: string; files: number }[];
  layer_edges: ArchitectureLayerEdge[];
  unassigned: string[];
  unassigned_total: number;
}

export interface ArchitectureCheckView {
  policy: ArchitecturePolicyView;
  files: number;
  edges: number;
  external: number;
  report: ArchitectureComplianceReport;
}

export interface RulesetSummary {
  name: string;
  path: string;
  valid: boolean;
  layers: number;
  rules: number;
  active: boolean;
}

export interface ArchitectureEvaluation {
  id: number;
  repository_id: number;
  evaluated_at: string;
  compliance: number;
  violations: number;
  errors: number;
  warnings: number;
  infos: number;
  violations_json: string;
}

export interface ArchitectureEvaluationView {
  check: ArchitectureCheckView;
  evaluation: ArchitectureEvaluation;
  previous: ArchitectureEvaluation | null;
  new_violations: ArchitectureViolation[];
  resolved_violations: ArchitectureViolation[];
}

export interface ChangedFile {
  path: string;
  change_type: string;
  indexed: boolean;
  direct: number;
  total: number;
}

export interface AffectedFile {
  path: string;
  depth: number;
  via: string;
}

export interface RiskFactor {
  id: string;
  label: string;
  value: string;
  detail: string;
}

export interface CandidateTest {
  path: string;
  confidence: string;
  reason: string;
}

export interface CoverageSummary {
  format: string;
  files: number;
  lines_total: number;
  lines_hit: number;
  rate: number;
  changed_missed: number;
  remapped: number;
  unmatched: string[];
  ambiguous: string[];
}

export interface ChangeRadarView {
  repository: string;
  scope: string;
  base: string | null;
  target: string | null;
  changed: ChangedFile[];
  affected: AffectedFile[];
  direct: number;
  indirect: number;
  affected_total: number;
  max_depth: number;
  cycles: number;
  classification: string;
  factors: RiskFactor[];
  violations: ArchitectureViolation[];
  tests: CandidateTest[];
  coverage: CoverageSummary | null;
  limitations: string[];
}

export interface CoverageFile {
  path: string;
  lines_total: number;
  lines_hit: number;
  hit_lines: number[];
  missed_lines: number[];
}

export interface CoverageReport {
  format: string;
  files: CoverageFile[];
  lines_total: number;
  lines_hit: number;
  remapped: number;
  unmatched: string[];
  ambiguous: string[];
}

export interface TraceFrame {
  raw: string;
  language: string;
  path: string | null;
  line: number | null;
  column: number | null;
  function: string | null;
}

export interface FrameSourceLine {
  number: number;
  text: string;
  is_frame: boolean;
}

export interface FrameEvidence {
  category: string;
  statement: string;
}

export interface FrameInvestigation {
  frame: TraceFrame;
  status: string;
  file: string | null;
  candidates: string[];
  symbol: string | null;
  source: FrameSourceLine[];
  dependencies: string[];
  dependents: string[];
  impact: number;
  owner: string | null;
  owner_share: number | null;
  churn: number;
  candidate_tests: CandidateTest[];
  evidence: FrameEvidence[];
}

export interface IncidentView {
  repository: string;
  error: string | null;
  frames: FrameInvestigation[];
  unparsed: string[];
  resolved: number;
  ambiguous: number;
  unresolved: number;
  languages: string[];
  limitations: string[];
}

export interface FlowEndpoint {
  path: string;
  method: string;
  route: string;
  line: number;
  framework: string;
  handler: string | null;
  confidence: string;
  dependencies: string[];
}

export interface ClientReference {
  path: string;
  method: string;
  target: string;
  line: number;
  matched_endpoint: string | null;
  confidence: string;
}

export interface FlowView {
  repository: string;
  files_scanned: number;
  endpoints: FlowEndpoint[];
  clients: ClientReference[];
  limitations: string[];
}

export interface ArchitecturePulse {
  compliance: number;
  violations: number;
  errors: number;
}

export interface ChangePulse {
  classification: string;
  changed: number;
  affected: number;
}

export interface HistoryPulse {
  ordinal: number;
  committed_at: string;
  health: number;
}

export interface IntelligenceOverview {
  repository: string;
  health: number;
  grade: string;
  findings: number;
  error_findings: number;
  warning_findings: number;
  architecture: ArchitecturePulse | null;
  change: ChangePulse | null;
  investigations: number;
  stale_investigations: number;
  history_frames: number;
  latest_frame: HistoryPulse | null;
  coverage_imported: boolean;
  limitations: string[];
}

export interface TestRunView {
  executable: string;
  arguments: string[];
  working_directory: string;
  exit_code: number | null;
  stdout: string;
  stderr: string;
  duration_ms: number;
  timed_out: boolean;
  truncated: boolean;
}

export interface TestCase {
  name: string;
  line: number;
  kind: string;
}

export interface MappedSource {
  path: string;
  confidence: string;
  reason: string;
}

export interface MappedSymbol {
  path: string;
  symbol: string;
  line: number;
  confidence: string;
}

export interface DiscoveredTest {
  path: string;
  framework: string;
  cases: TestCase[];
  mapped_sources: MappedSource[];
  mapped_symbols: MappedSymbol[];
  commits: number;
  last_committed_at: string | null;
}

export interface CoverageImport {
  id: number;
  repository_id: number;
  format: string;
  fingerprint: string;
  revision: string | null;
  imported_at: string;
  source_path: string;
  file_count: number;
  lines_total: number;
  lines_hit: number;
  diagnostics_json: string;
}

export interface CoverageFileRecord {
  id: number;
  import_id: number;
  path: string;
  report_path: string;
  remap_status: string;
  lines_total: number;
  lines_hit: number;
}

export interface CoverageImportView {
  import: CoverageImport;
  files: CoverageFileRecord[];
  diagnostics: string[];
}

export interface FileCoverageDelta {
  path: string;
  base_hit: number;
  head_hit: number;
  base_total: number;
  head_total: number;
  gained: number;
  lost: number;
}

export interface CoverageComparison {
  base: CoverageImport;
  head: CoverageImport;
  lines_gained: number;
  lines_lost: number;
  unchanged: number;
  files: FileCoverageDelta[];
  new_files: string[];
  removed_files: string[];
}

export interface RankedTest {
  path: string;
  score: number;
  confidence: string;
  reasons: string[];
}

export interface TestImpactView {
  paths: string[];
  ranked: RankedTest[];
  coverage_note: string | null;
  limitations: string[];
}

export interface TestIntelligenceView {
  repository: string;
  files_examined: number;
  test_files: DiscoveredTest[];
  mapped: number;
  unmapped: number;
  cases: number;
  frameworks: [string, number][];
  coverage: CoverageImport | null;
  limitations: string[];
}

export interface ArchaeologyCommit {
  sha: string;
  author: string;
  committed_at: string;
  summary: string;
  change_type: string;
  insertions: number;
  deletions: number;
}

export interface ArchaeologyContributor {
  author: string;
  commits: number;
  share: number;
}

export interface RenameEvent {
  commit: string;
  from: string;
  to: string;
}

export interface ArchaeologyView {
  repository: string;
  path: string;
  indexed: boolean;
  commits: number;
  insertions: number;
  deletions: number;
  last_committed_at: string | null;
  introduction: ArchaeologyCommit | null;
  history: ArchaeologyCommit[];
  contributors: ArchaeologyContributor[];
  co_changes: CoChange[];
  renames: RenameEvent[];
  dependents: string[];
  dependencies: string[];
  limitations: string[];
}

export interface ArchaeologyDiffView {
  path: string;
  commit: string;
  diff: string;
  truncated: boolean;
  limitations: string[];
}

export interface DriftFrame {
  ordinal: number;
  commit_sha: string;
  committed_at: string;
  summary: string;
  files: number;
  edges: number;
  cycles: number;
  cycle_members: number;
  health: number;
  density: number;
  max_fan_in: number;
  max_fan_out: number;
  compliance: number | null;
  violations: number | null;
}

export interface DriftViolationSummary {
  rule_id: string;
  severity: string;
  source: string;
  target: string;
}

export interface DriftComparison {
  from: number;
  to: number;
  files_delta: number;
  edges_delta: number;
  cycles_delta: number;
  cycle_members_delta: number;
  health_delta: number;
  density_from: number;
  density_to: number;
  compliance_from: number | null;
  compliance_to: number | null;
  violations_from: number | null;
  violations_to: number | null;
  edges_added: number;
  edges_removed: number;
  added_sample: [string, string][];
  removed_sample: [string, string][];
  new_cycles: string[][];
  removed_cycles: string[][];
  new_cycle_total: number;
  removed_cycle_total: number;
  new_violations: DriftViolationSummary[];
  resolved_violations: DriftViolationSummary[];
  new_violation_total: number;
  resolved_violation_total: number;
}

export interface DriftView {
  repository: string;
  policy_evaluated: boolean;
  frames: DriftFrame[];
  comparison: DriftComparison | null;
  limitations: string[];
}

export interface ConversationRecord {
  id: number;
  repository_id: number;
  title: string;
  created_at: string;
  updated_at: string;
  messages: number;
}

export interface MessageRecord {
  id: number;
  conversation_id: number;
  role: string;
  content: string;
  context_json: string;
  created_at: string;
}

export interface NewMessage {
  role: string;
  content: string;
  context_json: string;
}

export interface ConversationView {
  conversation: ConversationRecord;
  messages: MessageRecord[];
}

export interface SavedInvestigation {
  id: number;
  repository_id: number;
  kind: string;
  title: string;
  description: string;
  created_at: string;
  updated_at: string;
  revision: string | null;
  run_id: number | null;
  payload_version: number;
  payload_json: string;
}

export interface InvestigationEvidence {
  id: number;
  investigation_id: number;
  evidence_type: string;
  path: string | null;
  start_line: number | null;
  end_line: number | null;
  symbol: string | null;
  commit_sha: string | null;
  relationship: string | null;
  classification: string;
  label: string;
}

export interface InvestigationSummary {
  investigation: SavedInvestigation;
  evidence: number;
  stale: boolean;
}

export interface InvestigationDetail {
  investigation: SavedInvestigation;
  evidence: InvestigationEvidence[];
  stale: boolean;
}

export interface NewEvidence {
  evidence_type: string;
  path: string | null;
  start_line: number | null;
  end_line: number | null;
  symbol: string | null;
  commit_sha: string | null;
  relationship: string | null;
  classification: string;
  label: string;
}

export interface NewInvestigation {
  kind: string;
  title: string;
  description: string;
  revision: string | null;
  run_id: number | null;
  payload_version: number;
  payload_json: string;
  evidence: NewEvidence[];
}

export interface ContributorShare {
  author: string;
  commits: number;
  share: number;
}

export interface PathHistory {
  path: string;
  commits: number;
  insertions: number;
  deletions: number;
  last_committed_at: string | null;
  contributors: ContributorShare[];
}

export interface ChangeHistoryView {
  paths: PathHistory[];
  commits: CommitRecord[];
  co_changes: CoChange[];
  limitations: string[];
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

export interface AssistantCitation {
  path: string;
  line: number;
  kind: string;
}

export interface AssistantAnswer {
  text: string;
  fallback: boolean;
  provider: string | null;
  model: string | null;
  latency_ms: number;
  context_chars: number;
  sources: string[];
  citations: AssistantCitation[];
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
  architectureRulesets: (repositoryId: number) =>
    invoke<RulesetSummary[]>("architecture_rulesets", { repositoryId }),
  saveArchitectureRuleset: (repositoryId: number, name: string, text: string) =>
    invoke<RulesetSummary>("save_architecture_ruleset", { repositoryId, name, text }),
  activateArchitectureRuleset: (repositoryId: number, name: string) =>
    invoke<ArchitecturePolicyView>("activate_architecture_ruleset", { repositoryId, name }),
  deleteArchitectureRuleset: (repositoryId: number, name: string) =>
    invoke<boolean>("delete_architecture_ruleset", { repositoryId, name }),
  architectureCheck: (repositoryId: number) =>
    invoke<ArchitectureCheckView>("architecture_check", { repositoryId }),
  architectureEvaluate: (repositoryId: number) =>
    invoke<ArchitectureEvaluationView>("architecture_evaluate", { repositoryId }),
  serializeArchitecturePolicy: (policy: ArchitecturePolicy) =>
    invoke<PolicyText>("serialize_architecture_policy", { policy }),
  changeRadar: (
    repositoryId: number,
    base: string | null,
    target: string | null,
    staged: boolean,
    depth: number,
    coveragePath: string | null,
  ) =>
    invoke<ChangeRadarView>("change_radar", {
      repositoryId,
      base,
      target,
      staged,
      depth,
      coveragePath,
    }),
  investigate: (repositoryId: number, text: string) =>
    invoke<IncidentView>("investigate", { repositoryId, text }),
  flow: (repositoryId: number, scope: string | null) =>
    invoke<FlowView>("flow", { repositoryId, scope }),
  drift: (repositoryId: number, from: number | null, to: number | null) =>
    invoke<DriftView>("drift", { repositoryId, from, to }),
  archaeology: (repositoryId: number, path: string) =>
    invoke<ArchaeologyView>("archaeology", { repositoryId, path }),
  archaeologyDiff: (repositoryId: number, path: string, commit: string) =>
    invoke<ArchaeologyDiffView>("archaeology_diff", { repositoryId, path, commit }),
  testIntelligence: (repositoryId: number) =>
    invoke<TestIntelligenceView>("test_intelligence", { repositoryId }),
  testImpact: (repositoryId: number, paths: string[]) =>
    invoke<TestImpactView>("test_impact", { repositoryId, paths }),
  runTests: (repositoryId: number, executable: string, args: string[]) =>
    invoke<TestRunView>("run_tests", { repositoryId, executable, arguments: args }),
  storeCoverage: (repositoryId: number, path: string) =>
    invoke<CoverageImportView>("store_coverage", { repositoryId, path }),
  coverageImports: (repositoryId: number) =>
    invoke<CoverageImport[]>("coverage_imports", { repositoryId }),
  compareCoverage: (repositoryId: number, baseId: number, headId: number) =>
    invoke<CoverageComparison>("compare_coverage", { repositoryId, baseId, headId }),
  intelligenceOverview: (repositoryId: number) =>
    invoke<IntelligenceOverview>("intelligence_overview", { repositoryId }),
  saveConversation: (repositoryId: number, title: string, messages: NewMessage[]) =>
    invoke<ConversationView>("save_conversation", { repositoryId, title, messages }),
  conversations: (repositoryId: number) =>
    invoke<ConversationRecord[]>("conversations", { repositoryId }),
  conversation: (id: number) => invoke<ConversationView | null>("conversation", { id }),
  deleteConversation: (id: number) => invoke<boolean>("delete_conversation", { id }),
  contextPreview: (
    repositoryId: number,
    question: string,
    contextKind: string | null,
    contextSubject: string | null,
  ) =>
    invoke<string>("context_preview", {
      repositoryId,
      question,
      contextKind,
      contextSubject,
    }),
  investigations: (repositoryId: number, kind: string | null) =>
    invoke<InvestigationSummary[]>("investigations", { repositoryId, kind }),
  investigation: (id: number) =>
    invoke<InvestigationDetail | null>("investigation", { id }),
  saveInvestigation: (repositoryId: number, input: NewInvestigation) =>
    invoke<InvestigationDetail>("save_investigation", { repositoryId, input }),
  updateInvestigation: (id: number, title: string | null, description: string | null) =>
    invoke<boolean>("update_investigation", { id, title, description }),
  deleteInvestigation: (id: number) => invoke<boolean>("delete_investigation", { id }),
  changeHistory: (repositoryId: number, paths: string[], limit: number) =>
    invoke<ChangeHistoryView>("change_history", { repositoryId, paths, limit }),
  renderChangeReport: (view: ChangeRadarView) =>
    invoke<string>("render_change_report", { view }),
  importCoverage: (repositoryId: number, path: string) =>
    invoke<CoverageReport>("import_coverage", { repositoryId, path }),
  saveTextFile: (suggestedName: string, contents: string) =>
    invoke<string | null>("save_text_file", { suggestedName, contents }),
  windowMinimize: () => invoke<void>("window_minimize"),
  windowToggleMaximize: () => invoke<boolean>("window_toggle_maximize"),
  windowIsMaximized: () => invoke<boolean>("window_is_maximized"),
  windowClose: () => invoke<void>("window_close"),
  git: (repositoryId: number, limit: number) =>
    invoke<GitView>("repository_git", { repositoryId, limit }),
  ask: (
    repositoryId: number,
    question: string,
    contextKind: string | null,
    contextSubject: string | null,
  ) =>
    invoke<AssistantAnswer>("ask_repository", {
      repositoryId,
      question,
      contextKind,
      contextSubject,
    }),
  aiConfig: () => invoke<AiConfig>("ai_config"),
  saveAiConfig: (config: AiConfig) => invoke<void>("save_ai_config", { config }),
  chooseDirectory: () => invoke<string | null>("choose_directory"),
};

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}
