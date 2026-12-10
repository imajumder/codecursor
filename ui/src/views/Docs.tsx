import { useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  ChevronRight,
  FileCode,
  FileText,
  Search,
  X,
} from "lucide-react";
import { useI18n } from "../i18n";
import { useApp } from "../store";

type DocGroup = "guide" | "screens" | "reference";

interface DocLink {
  label: string;
  path: string;
}

interface DocSection {
  id: string;
  group: DocGroup;
  title: string;
  body?: string;
  steps?: string[];
  bullets?: string[];
  links?: DocLink[];
}

// Documentation content is written in English; the surrounding chrome is translated.
const SECTIONS: DocSection[] = [
  {
    id: "how-it-works",
    group: "guide",
    title: "How CodeCursor works",
    steps: [
      "Scan the working tree, honouring exclude rules and .gitignore patterns, and detect credentials.",
      "Parse each supported source file into symbols, imports, exports and calls, reusing the cached analysis of unchanged files.",
      "Resolve every import to a file, package or nothing, keeping a resolution status.",
      "Build the dependency graph, strongly connected components and impact queries.",
      "Evaluate the quality rules against the indexed facts.",
      "Read git history for churn, hotspots and co-change pairs.",
      "Write one snapshot to SQLite, including the FTS5 search index.",
    ],
    links: [
      { label: "Indexing pipeline", path: "crates/indexer/src/lib.rs" },
      { label: "Storage layer", path: "crates/storage/src/lib.rs" },
      { label: "Quality rules", path: "crates/quality/src/lib.rs" },
    ],
  },
  {
    id: "interface",
    group: "guide",
    title: "Interface and shortcuts",
    body: "The shell keeps your workspace between sessions: the selected repository, the current screen, the sidebar width, the theme and the auto-refresh setting. The command palette is the fastest way around.",
    bullets: [
      "Ctrl+K opens the command palette: screens, repositories, file search and actions in one list.",
      "Ctrl+1..9 jumps to a screen; Ctrl+Shift+F opens search; Ctrl+B collapses or expands the sidebar.",
      "F fits the architecture graph when that screen is active; Esc closes an overlay or the palette.",
      "The sidebar can be dragged between 220 and 320 pixels.",
      "Dark and light themes are built from the same tokens; the interface is available in English and Hindi.",
    ],
    links: [
      { label: "Shell and navigation", path: "ui/src/App.tsx" },
      { label: "Design tokens", path: "ui/src/styles.css" },
    ],
  },
  {
    id: "overview",
    group: "screens",
    title: "Overview",
    body: "Counters, language distribution, import resolution states, cycles and the quality score of the last index run. Every number comes from the SQLite snapshot written during indexing.",
    links: [
      { label: "Overview view", path: "ui/src/views/Overview.tsx" },
      { label: "App service", path: "crates/app/src/lib.rs" },
    ],
  },
  {
    id: "architecture",
    group: "screens",
    title: "Architecture",
    body: "The file dependency graph drawn from resolved imports, with three layouts: a force layout where coupled files cluster, a concentric layout that puts the most depended-on files at the core, and a layered layout that follows import direction. Nodes grow with their degree, unrelated files dim while a node is selected, and the side panel lists the dependencies and dependents of the selection. Click a node to inspect it, double-click to open it in the explorer.",
    links: [
      { label: "Graph engine", path: "crates/graph/src/lib.rs" },
      { label: "Architecture view", path: "ui/src/views/Architecture.tsx" },
    ],
  },
  {
    id: "architecture-rules",
    group: "screens",
    title: "Architecture rules",
    body: "The Architecture Constitution is one versioned .codecursor/architecture.toml per repository: layers matched by glob, plus rules for forbidden and allowed dependencies, layer direction, cycles, restricted external packages, fan-in and fan-out limits, protected modules and path exclusions. The editor validates through the Rust engine (invalid documents are never written) and evaluates the saved policy against the stored dependency graph, reporting compliance, every violation and its evidence path.",
    links: [
      { label: "Policy engine", path: "crates/architecture/src/lib.rs" },
      { label: "Architecture rules view", path: "ui/src/views/ArchitectureRules.tsx" },
    ],
  },
  {
    id: "explorer",
    group: "screens",
    title: "Explorer",
    body: "The indexed file list with language, line count and dependents. Selecting a file shows parsed symbols, imports with their resolution status, dependents, dependencies and the source read from disk on demand. The file header and inspector stay visible while you scroll, and the source view is framed with copy support.",
    links: [
      { label: "Explorer view", path: "ui/src/views/Explorer.tsx" },
    ],
  },
  {
    id: "search",
    group: "screens",
    title: "Search",
    body: "Full text search over files, symbols and imports using SQLite FTS5 with prefix matching. Filters: kind:file, kind:symbol, kind:import, lang:rust, path:crates/graph. Results are grouped by kind and can be selected with the arrow keys.",
    links: [
      { label: "Search index", path: "crates/search/src/lib.rs" },
      { label: "Search view", path: "ui/src/views/SearchView.tsx" },
    ],
  },
  {
    id: "impact",
    group: "screens",
    title: "Impact analysis",
    body: "Walks the resolved import graph backwards from a file to find direct and indirect dependents, grouped by depth, and reports cycles that a change would travel through. The blast radius is a depth tree: selecting any affected file makes it the new root. The same screen simulates deleting the file: it reports the edges that would break, the dependents that would be left with no other provider, and how many files and edges would remain. The index itself is never modified.",
    links: [
      { label: "Impact algorithm", path: "crates/graph/src/lib.rs" },
      { label: "Impact view", path: "ui/src/views/Impact.tsx" },
    ],
  },
  {
    id: "history",
    group: "screens",
    title: "Time-lapse",
    body: "Sampled dependency history. For each sampled commit a temporary git worktree is checked out, indexed in memory and removed again, so a frame is a real reconstruction of that commit rather than data borrowed from the present. The timeline can be filtered by date, an activity chart plots files, edges and health over the frames, and selecting a frame shows its counters and a searchable file list.",
    links: [
      { label: "History service", path: "crates/app/src/history.rs" },
      { label: "Time-lapse view", path: "ui/src/views/History.tsx" },
    ],
  },
  {
    id: "git",
    group: "screens",
    title: "Git intelligence",
    body: "Commits read through the git CLI, per-file churn, co-change pairs and author counts. Only real history is stored; nothing is synthesised. The commit table can fill the comparison inspector, which diffs files, imports and edges between two revisions.",
    links: [
      { label: "Git intelligence", path: "crates/gitintel/src/lib.rs" },
      { label: "Git view", path: "ui/src/views/GitView.tsx" },
    ],
  },
  {
    id: "quality",
    group: "screens",
    title: "Quality",
    body: "Twelve rules evaluated against the index: dependency cycles, unresolved imports, parse errors, large files, long functions, high fan-in and fan-out, god objects, unused exports, orphan files, hotspots and exposed secrets. Secret findings name only the kind and the line; the value is never stored. The health score is a density, not a raw penalty, so it stays meaningful on small and large repositories. The report ranks rules by weighted findings, suggests where to start and opens any finding's file in the explorer.",
    links: [
      { label: "Quality rules", path: "crates/quality/src/lib.rs" },
      { label: "Quality view", path: "ui/src/views/Quality.tsx" },
    ],
  },
  {
    id: "ownership",
    group: "screens",
    title: "Ownership",
    body: "Per file contributor shares and a bus factor: the number of authors that together made 80% of a file's commits. A single-author file that other files depend on is flagged as a knowledge risk. The repository bus factor is the number of authors covering half of the committed files. The screen also charts contributor distribution, lists bus-factor risks and files with limited coverage, and breaks shared ownership down per author.",
    links: [
      { label: "Ownership service", path: "crates/app/src/ownership.rs" },
      { label: "Ownership view", path: "ui/src/views/Ownership.tsx" },
    ],
  },
  {
    id: "assistant",
    group: "screens",
    title: "AI assistant",
    body: "Questions are answered from a context bundle built from the index. A configured model provider receives that bundle; without one, CodeCursor answers from the index and labels the answer as such. The conversation rail tracks the session, source references open in the explorer, and fenced code is highlighted through Monaco's tokenizer.",
    links: [
      { label: "Assistant service", path: "crates/app/src/assistant.rs" },
      { label: "Assistant view", path: "ui/src/views/Assistant.tsx" },
    ],
  },
  {
    id: "change-radar",
    group: "screens",
    title: "Change Radar",
    body: "A pre-change investigation: pick the working tree, the staged index or a revision range (optionally with an LCOV/Cobertura report), and the Rust service reports direct and indirect dependents by depth, cycles, architecture violations touching the change, churn and candidate tests. The classification is deterministic and documented - it is potential impact, not a defect prediction. The tabs cover the overview, the dependency graph, tests and coverage, architecture and history; the JSON report can be saved through the native dialog.",
    links: [{ label: "Change Radar view", path: "ui/src/views/ChangeRadar.tsx" }],
  },
  {
    id: "incident-mode",
    group: "screens",
    title: "Incident Mode",
    body: "Paste a stack trace (Rust, Python, JavaScript/TypeScript, Java, Go or .NET) or import a text file. Frames are resolved against the index with their containing symbol, source context, dependencies, dependents, ownership, churn and candidate tests. Every statement is FACT, CORRELATION or HYPOTHESIS; unresolved and ambiguous frames are shown with the reason. Investigations can be saved and reopened as historical snapshots instead of being silently refreshed.",
    links: [{ label: "Incident Mode view", path: "ui/src/views/IncidentMode.tsx" }],
  },
  {
    id: "data-flow",
    group: "screens",
    title: "Data Flow",
    body: "Scans indexed source (or one file) for the supported framework syntax: Express/Fastify route calls, FastAPI/Flask decorators and fetch/axios client references. The graph links a client to an endpoint only when the path matches literally; the inspector shows provenance and the limitations panel states what is not recognised. This is static syntax recognition, not a runtime trace.",
    links: [{ label: "Data Flow view", path: "ui/src/views/DataFlow.tsx" }],
  },
  {
    id: "architecture-drift",
    group: "screens",
    title: "Architecture drift",
    body: "Compares stored time-lapse frames - real reconstructed commits - into a metric timeline (files, edges, cycles, health, density, fan extremes, policy compliance) and a detailed comparison of two frames: edge deltas, newly introduced and removed cycles, new and resolved violations. Metrics that a frame never recorded are shown as unavailable, never as zero.",
    links: [{ label: "Drift view", path: "ui/src/views/Drift.tsx" }],
  },
  {
    id: "code-archaeology",
    group: "screens",
    title: "Code archaeology",
    body: "The stored Git history of one file: introduction, commit timeline with churn, contributors, co-changed files and graph relationships. Co-change is a historical correlation, not a dependency; history is file-level and renames are not followed.",
    links: [{ label: "Archaeology view", path: "ui/src/views/Archaeology.tsx" }],
  },
  {
    id: "test-intelligence",
    group: "screens",
    title: "Test Intelligence",
    body: "Discovers supported tests (Jest/Vitest/Mocha declarations, pytest/unittest, Rust test attributes), lists their cases and maps them to source files through stored import edges (PARSED) or a unique file-name stem (INFERRED). Aggregate coverage never identifies an individual test, and tests are never executed by the indexer or this screen.",
    links: [{ label: "Test Intelligence view", path: "ui/src/views/TestIntelligence.tsx" }],
  },
  {
    id: "runtime",
    group: "guide",
    title: "Runtime Intelligence",
    body: "Runtime evidence lives in a separate database from the repository index. OTLP traces are imported from a file or the optional loopback receiver, then normalized and validated in Rust (64-bit timestamps are never routed through floating point). Static, observed and inferred evidence stay separate: the Execution Graph draws static relationships solid, observed ones dashed and service-level inferences dotted. Source correlation maps spans to indexed files and symbols only when the evidence is unambiguous, and a revision mismatch downgrades the result. Performance statistics use nearest-rank percentiles with the sample count shown, and exclusive durations subtract the union of child spans.",
    links: [
      { label: "Runtime domain", path: "crates/runtime/src/lib.rs" },
      { label: "OTLP integration notes", path: "docs/v0.8.0/OTEL_INTEGRATION.md" },
    ],
  },
  {
    id: "runtime-screens",
    group: "screens",
    title: "Runtime screens",
    body: "Runtime Overview summarizes imported datasets, observed services, mapped and unmapped spans, error spans, storage and the local receiver. Trace Explorer lists filtered traces, draws a waterfall and inspects each span. Execution Graph compares static and observed relationships. Performance aggregates latency and errors per operation. Behaviour Changes compares two datasets with evidence-based classifications. Datasets manages imports (rename, compare, delete).",
    links: [
      { label: "Trace Explorer", path: "ui/src/views/TraceExplorer.tsx" },
      { label: "Execution Graph", path: "ui/src/views/ExecutionGraph.tsx" },
      { label: "Performance", path: "ui/src/views/Performance.tsx" },
      { label: "Behaviour Changes", path: "ui/src/views/BehaviourChanges.tsx" },
      { label: "Runtime Overview", path: "ui/src/views/RuntimeOverview.tsx" },
      { label: "Datasets", path: "ui/src/views/RuntimeDatasets.tsx" },
    ],
  },
  {
    id: "limitations",
    group: "reference",
    title: "Known limitations",
    bullets: [
      "Parsing is structural: import, export, symbol and call shapes are recognised by language-specific tokenisers, not by a full compiler front end. Ambiguous constructs produce diagnostics instead of guesses.",
      "Unresolved imports are stored as unresolved with provenance instead of being dropped or invented.",
      "CodeCursor reaches model providers over HTTP or HTTPS: local runtimes on 127.0.0.1 use plain HTTP, hosted endpoints use rustls with the Mozilla root store. Certificates are always validated and there is no insecure mode.",
      "Storage uses the SQLite library shipped with Windows (winsqlite3), including FTS5.",
      "There is no native file system watcher: `codecursor index --watch` and the desktop Auto-refresh toggle poll the repository, and unchanged files are served from the parse cache.",
      "Git history is read by running the git executable with a fixed argument list; the working tree is never modified. Building the time-lapse adds detached worktrees under the system temp folder and removes them again, so the repository keeps its branches and its working tree.",
      "The interface is available in English and Hindi. Rust messages stay English.",
    ],
    links: [
      { label: "Language parsers", path: "crates/language/src/lib.rs" },
      { label: "SQLite bindings", path: "crates/sqlite/src/lib.rs" },
    ],
  },
];

const GROUPS: { id: DocGroup; labelKey: string }[] = [
  { id: "guide", labelKey: "docs.groupGuide" },
  { id: "screens", labelKey: "docs.groupScreens" },
  { id: "reference", labelKey: "docs.groupReference" },
];

function searchable(section: DocSection): string {
  return [
    section.title,
    section.body ?? "",
    ...(section.steps ?? []),
    ...(section.bullets ?? []),
    ...(section.links ?? []).map((link) => link.label + " " + link.path),
  ]
    .join(" ")
    .toLowerCase();
}

export default function Docs() {
  const { t } = useI18n();
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const [selected, setSelected] = useState(SECTIONS[0].id);
  const [needle, setNeedle] = useState("");

  const query = needle.trim().toLowerCase();
  const matches = query ? SECTIONS.filter((section) => searchable(section).includes(query)) : SECTIONS;
  const current = matches.find((section) => section.id === selected) ?? matches[0] ?? null;
  const group = GROUPS.find((entry) => entry.id === current?.group);
  const currentIndex = current ? SECTIONS.findIndex((section) => section.id === current.id) : -1;
  const previous = currentIndex > 0 ? SECTIONS[currentIndex - 1] : null;
  const next = currentIndex >= 0 && currentIndex < SECTIONS.length - 1 ? SECTIONS[currentIndex + 1] : null;

  function open(path: string) {
    selectFile(path);
    setView("explorer");
  }

  function choose(id: string) {
    setSelected(id);
    window.scrollTo({ top: 0, behavior: "smooth" });
  }

  return (
    <div className="grid gap-4 lg:grid-cols-[250px_minmax(0,1fr)]">
      <aside className="panel flex min-w-0 flex-col self-start lg:sticky lg:top-4">
        <div className="border-b border-line p-2">
          <label className="flex items-center gap-1.5 rounded-[7px] border border-line bg-elevated/40 px-2 py-1">
            <Search className="h-3.5 w-3.5 shrink-0 text-muted" />
            <input
              className="w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted"
              placeholder={t("docs.search")}
              value={needle}
              onChange={(event) => setNeedle(event.target.value)}
            />
            {needle ? (
              <button
                type="button"
                className="text-muted hover:text-ink"
                onClick={() => setNeedle("")}
                aria-label={t("docs.clearSearch")}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            ) : null}
          </label>
        </div>
        <nav className="max-h-[62vh] overflow-y-auto p-1.5">
          {GROUPS.map((entry) => {
            const items = matches.filter((section) => section.group === entry.id);
            if (items.length === 0) return null;
            return (
              <div key={entry.id} className="mb-2">
                <p className="overline px-2 pb-1 pt-1.5">{t(entry.labelKey)}</p>
                <ul className="flex flex-col gap-0.5">
                  {items.map((section) => (
                    <li key={section.id}>
                      <button
                        type="button"
                        className={"nav-item " + (current?.id === section.id ? "nav-item-active" : "")}
                        onClick={() => choose(section.id)}
                      >
                        <FileText className="h-3.5 w-3.5 shrink-0" />
                        <span className="truncate">{section.title}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            );
          })}
          {matches.length === 0 ? (
            <p className="px-2 py-3 text-[11.5px] leading-snug text-muted">{t("docs.noMatch")}</p>
          ) : null}
        </nav>
      </aside>

      <div className="flex min-w-0 flex-col gap-3">
        <nav className="flex min-w-0 items-center gap-1 text-[11px] text-muted" aria-label={t("docs.breadcrumb")}>
          <button
            type="button"
            className="shrink-0 rounded px-1 py-0.5 hover:bg-elevated hover:text-ink"
            onClick={() => {
              setNeedle("");
              choose(SECTIONS[0].id);
            }}
          >
            {t("docs.title")}
          </button>
          {group ? (
            <>
              <ChevronRight className="h-3 w-3 shrink-0" />
              <span className="shrink-0">{t(group.labelKey)}</span>
            </>
          ) : null}
          {current ? (
            <>
              <ChevronRight className="h-3 w-3 shrink-0" />
              <span className="truncate text-ink">{current.title}</span>
            </>
          ) : null}
        </nav>

        {current ? (
          <article className="panel">
            <header className="border-b border-line px-5 py-3">
              <p className="overline">{group ? t(group.labelKey) : ""}</p>
              <h1 className="mt-1 text-[17px] font-semibold leading-tight text-ink">{current.title}</h1>
            </header>
            <div className="flex max-w-[78ch] flex-col gap-3 px-5 py-4">
              {current.body ? (
                <p className="text-[13px] leading-relaxed text-muted">{current.body}</p>
              ) : null}
              {current.steps ? (
                <ol className="list-decimal space-y-1.5 pl-5 text-[13px] leading-relaxed text-muted">
                  {current.steps.map((step) => (
                    <li key={step}>{step}</li>
                  ))}
                </ol>
              ) : null}
              {current.bullets ? (
                <ul className="list-disc space-y-1.5 pl-5 text-[13px] leading-relaxed text-muted">
                  {current.bullets.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              ) : null}
              {current.links && current.links.length > 0 ? (
                <div className="mt-2 border-t border-line/60 pt-3">
                  <p className="mb-1.5 text-[10px] font-semibold text-muted">{t("docs.related")}</p>
                  <div className="flex flex-wrap gap-1.5">
                    {current.links.map((link) => (
                      <button
                        key={link.path}
                        type="button"
                        className="chip gap-1.5 hover:border-primary hover:text-ink"
                        title={t("docs.openInExplorer")}
                        onClick={() => open(link.path)}
                      >
                        <FileCode className="h-3 w-3 shrink-0" />
                        <span>{link.label}</span>
                        <span className="font-mono text-[10px] text-muted/80">{link.path}</span>
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}
            </div>
          </article>
        ) : (
          <div className="panel px-5 py-8 text-center text-[12px] text-muted">{t("docs.noMatch")}</div>
        )}

        <div className="flex items-center justify-between gap-2">
          {previous ? (
            <button type="button" className="btn min-w-0" onClick={() => choose(previous.id)}>
              <ArrowLeft className="h-3.5 w-3.5 shrink-0" />
              <span className="flex min-w-0 flex-col items-start">
                <span className="text-[9.5px] text-muted">{t("docs.previous")}</span>
                <span className="max-w-[220px] truncate text-[11.5px]">{previous.title}</span>
              </span>
            </button>
          ) : (
            <span />
          )}
          {next ? (
            <button type="button" className="btn min-w-0" onClick={() => choose(next.id)}>
              <span className="flex min-w-0 flex-col items-end">
                <span className="text-[9.5px] text-muted">{t("docs.next")}</span>
                <span className="max-w-[220px] truncate text-[11.5px]">{next.title}</span>
              </span>
              <ArrowRight className="h-3.5 w-3.5 shrink-0" />
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}
