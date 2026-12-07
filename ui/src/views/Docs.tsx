import { Section } from "../components";

const SCREENS: { title: string; body: string }[] = [
  {
    title: "Overview",
    body: "Counters, language distribution, import resolution states, cycles and the quality score of the last index run. Every number comes from the SQLite snapshot written during indexing.",
  },
  {
    title: "Architecture",
    body: "The file dependency graph drawn from resolved imports, with three layouts: a force layout where coupled files cluster, a concentric layout that puts the most depended-on files at the core, and a layered layout that follows import direction. Nodes grow with their degree, unrelated files dim while a node is selected, and the side panel lists the dependencies and dependents of the selection. Click a node to inspect it, double-click to open it in the explorer.",
  },
  {
    title: "Explorer",
    body: "The indexed file list with language, line count and dependents. Selecting a file shows parsed symbols, imports with their resolution status, dependents, dependencies and the source read from disk on demand.",
  },
  {
    title: "Search",
    body: "Full text search over files, symbols and imports using SQLite FTS5 with prefix matching. Filters: kind:file, kind:symbol, kind:import, lang:rust, path:crates/graph.",
  },
  {
    title: "Impact analysis",
    body: "Walks the resolved import graph backwards from a file to find direct and transitive dependents, grouped by depth, and reports cycles that a change would travel through. The same screen simulates deleting the file: it reports the edges that would break, the dependents that would be left with no other provider, and how many files and edges would remain. The index itself is never modified.",
  },
  {
    title: "Time-lapse",
    body: "Sampled dependency history. For each sampled commit a temporary git worktree is checked out, indexed in memory and removed again, so a frame is a real reconstruction of that commit rather than data borrowed from the present. Selecting a frame shows its files, edge count, cycles and health.",
  },
  {
    title: "Git intelligence",
    body: "Commits read through the git CLI, per-file churn, co-change pairs and author counts. Only real history is stored; nothing is synthesised.",
  },
  {
    title: "Quality",
    body: "Twelve rules evaluated against the index: dependency cycles, unresolved imports, parse errors, large files, long functions, high fan-in and fan-out, god objects, unused exports, orphan files, hotspots and exposed secrets. Secret findings name only the kind and the line; the value is never stored. The health score is a density, not a raw penalty, so it stays meaningful on small and large repositories.",
  },
  {
    title: "Ownership",
    body: "Per file contributor shares and a bus factor: the number of authors that together made 80% of a file's commits. A single-author file that other files depend on is flagged as a knowledge risk. The repository bus factor is the number of authors covering half of the committed files.",
  },
  {
    title: "AI assistant",
    body: "Questions are answered from a context bundle built from the index. A configured model provider receives that bundle; without one, CodeCursor answers from the index and labels the answer as such.",
  },
];

const LIMITATIONS: string[] = [
  "Parsing is structural: import, export, symbol and call shapes are recognised by language-specific tokenisers, not by a full compiler front end. Ambiguous constructs produce diagnostics instead of guesses.",
  "Unresolved imports are stored as unresolved with provenance instead of being dropped or invented.",
  "CodeCursor talks to model providers over plain HTTP only. Local runtimes on 127.0.0.1 work; hosted HTTPS endpoints are rejected with an explicit TLS-not-supported error.",
  "Storage uses the SQLite library shipped with Windows (winsqlite3), including FTS5.",
  "There is no native file system watcher: `codecursor index --watch` and the desktop Auto-refresh toggle poll the repository, and unchanged files are served from the parse cache.",
  "Git history is read by running the git executable with a fixed argument list; the working tree is never modified. Building the time-lapse adds detached worktrees under the system temp folder and removes them again, so the repository keeps its branches and its working tree.",
  "The interface is available in English and Hindi. Rust messages stay English.",
];

export default function Docs() {
  return (
    <div className="flex flex-col gap-4">
      <Section title="How CodeCursor works" subtitle="Local-first developer intelligence">
        <ol className="list-decimal space-y-1 pl-5 text-sm text-muted">
          <li>Scan the working tree, honouring exclude rules and .gitignore patterns, and detect credentials.</li>
          <li>Parse each supported source file into symbols, imports, exports and calls, reusing the cached analysis of unchanged files.</li>
          <li>Resolve every import to a file, package or nothing, keeping a resolution status.</li>
          <li>Build the dependency graph, strongly connected components and impact queries.</li>
          <li>Evaluate the quality rules against the indexed facts.</li>
          <li>Read git history for churn, hotspots and co-change pairs.</li>
          <li>Write one snapshot to SQLite, including the FTS5 search index.</li>
        </ol>
      </Section>

      <div className="grid gap-4 md:grid-cols-2">
        {SCREENS.map((screen) => (
          <Section key={screen.title} title={screen.title}>
            <p className="text-sm leading-relaxed text-muted">{screen.body}</p>
          </Section>
        ))}
      </div>

      <Section title="Known limitations" subtitle="Documented instead of hidden">
        <ul className="list-disc space-y-1 pl-5 text-sm text-muted">
          {LIMITATIONS.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </Section>
    </div>
  );
}
