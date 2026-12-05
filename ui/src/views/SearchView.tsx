import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Search as SearchIcon } from "lucide-react";
import { api, errorMessage } from "../api";
import { Badge, ErrorBox, Spinner } from "../components";
import { useApp } from "../store";

export default function SearchView({ repositoryId }: { repositoryId: number }) {
  const [text, setText] = useState("");
  const [submitted, setSubmitted] = useState("");
  const { selectFile, setView } = useApp();

  const results = useQuery({
    queryKey: ["search", repositoryId, submitted],
    queryFn: () => api.search(repositoryId, submitted, 60),
    enabled: submitted.trim().length > 0,
  });

  return (
    <div className="flex flex-col gap-4">
      <div className="panel-pad flex flex-col gap-2">
        <form
          className="flex gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            setSubmitted(text.trim());
          }}
        >
          <input
            className="input"
            autoFocus
            placeholder="Search files, symbols and imports (try: kind:symbol DependencyGraph)"
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
          <button type="submit" className="btn-primary">
            <SearchIcon className="h-4 w-4" /> Search
          </button>
        </form>
        <p className="text-xs text-muted">
          Full text search runs against the SQLite FTS5 index built during indexing. Filters: kind:file, kind:symbol,
          kind:import, lang:rust, path:crates/graph.
        </p>
      </div>

      {submitted.length === 0 ? (
        <p className="text-xs text-muted">Enter a query to search the index.</p>
      ) : results.isLoading ? (
        <Spinner label="Searching the index" />
      ) : results.isError ? (
        <ErrorBox message={errorMessage(results.error)} />
      ) : (
        <div className="panel overflow-hidden">
          <div className="border-b border-line px-4 py-2 text-xs text-muted">
            {results.data!.total} matches for {results.data!.query}
          </div>
          <ul className="max-h-[560px] overflow-y-auto">
            {results.data!.hits.length === 0 ? (
              <li className="px-4 py-3 text-xs text-muted">No matches.</li>
            ) : (
              results.data!.hits.map((hit, index) => (
                <li key={hit.kind + hit.path + hit.name + index}>
                  <button
                    type="button"
                    className="flex w-full items-center justify-between gap-3 border-b border-line/60 px-4 py-2 text-left hover:bg-sidebar"
                    onClick={() => {
                      if (hit.kind === "file") {
                        selectFile(hit.path);
                      } else {
                        selectFile(hit.path);
                      }
                      setView("explorer");
                    }}
                  >
                    <span className="min-w-0">
                      <span className="block truncate font-mono text-xs text-ink">{hit.name}</span>
                      <span className="block truncate text-[11px] text-muted">{hit.path}</span>
                    </span>
                    <span className="flex shrink-0 items-center gap-2">
                      <Badge tone={hit.kind === "symbol" ? "resolved" : "external"}>{hit.kind}</Badge>
                      <span className="text-[11px] text-muted">{hit.score.toFixed(2)}</span>
                    </span>
                  </button>
                </li>
              ))
            )}
          </ul>
        </div>
      )}
    </div>
  );
}
