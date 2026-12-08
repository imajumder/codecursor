import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Search as SearchIcon } from "lucide-react";
import { api, errorMessage, type SearchHit } from "../api";
import { Badge, ErrorBox, Spinner } from "../components";
import { useI18n } from "../i18n";
import { useApp } from "../store";

/** Fixed order for the result groups; unknown kinds follow alphabetically. */
const KIND_ORDER = ["file", "symbol", "import"];

export default function SearchView({ repositoryId }: { repositoryId: number }) {
  const [text, setText] = useState("");
  const [submitted, setSubmitted] = useState("");
  const [cursor, setCursor] = useState(0);
  const { selectFile, setView } = useApp();
  const { t } = useI18n();
  const activeRef = useRef<HTMLButtonElement | null>(null);

  // Live results: search while typing, but only after a short pause.
  useEffect(() => {
    const trimmed = text.trim();
    const timer = window.setTimeout(() => setSubmitted(trimmed), trimmed.length >= 2 ? 220 : 0);
    return () => window.clearTimeout(timer);
  }, [text]);

  useEffect(() => {
    setCursor(0);
  }, [submitted]);

  const results = useQuery({
    queryKey: ["search", repositoryId, submitted],
    queryFn: () => api.search(repositoryId, submitted, 60),
    enabled: submitted.trim().length > 0,
  });

  const hits: SearchHit[] = results.data?.hits ?? [];

  useEffect(() => {
    activeRef.current?.scrollIntoView({ block: "nearest" });
  }, [cursor, submitted]);

  const byKind = new Map<string, { hit: SearchHit; index: number }[]>();
  hits.forEach((hit, index) => {
    const list = byKind.get(hit.kind) ?? [];
    list.push({ hit, index });
    byKind.set(hit.kind, list);
  });
  const groups = [...byKind.entries()]
    .sort((left, right) => {
      const leftRank = KIND_ORDER.includes(left[0]) ? KIND_ORDER.indexOf(left[0]) : KIND_ORDER.length;
      const rightRank = KIND_ORDER.includes(right[0]) ? KIND_ORDER.indexOf(right[0]) : KIND_ORDER.length;
      return leftRank - rightRank || left[0].localeCompare(right[0]);
    })
    .map(([kind, items]) => ({ kind, items }));

  function open(path: string) {
    selectFile(path);
    setView("explorer");
  }

  function kindLabel(kind: string): string {
    if (kind === "file") return t("search.kindFile");
    if (kind === "symbol") return t("search.kindSymbol");
    if (kind === "import") return t("search.kindImport");
    return kind;
  }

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
            placeholder={t("search.placeholder")}
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setCursor((value) => Math.min(Math.max(0, hits.length - 1), value + 1));
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setCursor((value) => Math.max(0, value - 1));
              } else if (event.key === "Escape") {
                setText("");
                setSubmitted("");
                setCursor(0);
              } else if (event.key === "Enter" && text.trim() === submitted && hits[cursor]) {
                event.preventDefault();
                open(hits[cursor].path);
              }
            }}
          />
          <button type="submit" className="btn-primary">
            <SearchIcon className="h-4 w-4" /> {t("search.submit")}
          </button>
        </form>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-xs text-muted">{t("search.hint")}</p>
          <span className="shrink-0 font-mono text-[10px] text-muted/80">{t("search.keyboardHint")}</span>
        </div>
      </div>

      {submitted.length === 0 ? (
        <p className="text-xs text-muted">{t("search.empty")}</p>
      ) : results.isLoading ? (
        <Spinner label={t("search.loading")} />
      ) : results.isError ? (
        <ErrorBox message={errorMessage(results.error)} />
      ) : (
        <div className="panel overflow-hidden">
          <div className="flex items-center justify-between gap-2 border-b border-line px-4 py-2 text-xs text-muted">
            <span>
              {t("search.matches", {
                total: results.data!.total,
                query: results.data!.query.text || submitted,
              })}
            </span>
            <span className="font-mono text-[10px] text-muted/80">
              {t("search.shown", { shown: hits.length })}
            </span>
          </div>
          <ul className="max-h-[560px] overflow-y-auto">
            {hits.length === 0 ? (
              <li className="px-4 py-3 text-xs text-muted">{t("search.noMatches")}</li>
            ) : (
              groups.map((group) => (
                <li key={group.kind}>
                  <div className="sticky top-0 z-[1] flex items-center justify-between gap-2 border-b border-line bg-card px-4 py-1.5">
                    <span className="overline">{kindLabel(group.kind)}</span>
                    <span className="font-mono text-[10px] text-muted">{group.items.length}</span>
                  </div>
                  <ul>
                    {group.items.map(({ hit, index }) => (
                      <li key={hit.kind + hit.path + hit.name + index}>
                        <button
                          ref={index === cursor ? activeRef : undefined}
                          type="button"
                          className={
                            "flex w-full items-center justify-between gap-3 border-b border-line/60 px-4 py-2 text-left transition-colors duration-150 " +
                            (index === cursor ? "bg-elevated" : "hover:bg-elevated/40")
                          }
                          onMouseEnter={() => setCursor(index)}
                          onClick={() => open(hit.path)}
                        >
                          <span className="min-w-0">
                            <span className="block truncate font-mono text-xs text-ink">{hit.name}</span>
                            <span className="block truncate text-[11px] text-muted">{hit.path}</span>
                          </span>
                          <span className="flex shrink-0 items-center gap-2">
                            {hit.detail ? <Badge tone="external">{hit.detail}</Badge> : null}
                            <span className="w-9 text-right font-mono text-[11px] tabular-nums text-muted">
                              {hit.score.toFixed(2)}
                            </span>
                          </span>
                        </button>
                      </li>
                    ))}
                  </ul>
                </li>
              ))
            )}
          </ul>
        </div>
      )}
    </div>
  );
}
