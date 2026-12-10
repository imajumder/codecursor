import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bot, Check, Copy, Folder, RotateCcw, Send, Trash2, User } from "lucide-react";
import { api, errorMessage, type AssistantAnswer, type NewMessage } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";
import { useI18n } from "../i18n";
import { highlightSnippet, type HighlightedLine } from "../monaco";
import { useApp } from "../store";

interface Turn {
  id: number;
  question: string;
  askedAt: string;
  answer: AssistantAnswer | null;
  error: string | null;
  context: { kind: string; subject: string | null } | null;
}

type Segment =
  | { kind: "text"; content: string }
  | { kind: "code"; content: string; language: string };

const SUGGESTIONS = [
  "assistant.suggestionCycles",
  "assistant.suggestionHotspots",
  "assistant.suggestionUnresolved",
  "assistant.suggestionQuality",
  "assistant.suggestionSummary",
];

/** Common fence labels mapped to the grammar Monaco actually registers. */
const LANGUAGE_ALIAS: Record<string, string> = {
  ts: "typescript",
  tsx: "typescript",
  js: "javascript",
  jsx: "javascript",
  rs: "rust",
  py: "python",
  sh: "shell",
  bash: "shell",
  zsh: "shell",
  yml: "yaml",
  md: "markdown",
  htm: "html",
  jsonc: "json",
  toml: "ini",
  ps1: "powershell",
  cs: "csharp",
  "c++": "cpp",
  kt: "kotlin",
  rb: "ruby",
};

function normalizeLanguage(language: string): string {
  const value = language.trim().toLowerCase();
  if (!value) return "plaintext";
  return LANGUAGE_ALIAS[value] ?? value;
}

/** Splits an answer into prose and fenced code without interpreting anything else. */
function splitFences(text: string): Segment[] {
  const segments: Segment[] = [];
  const fence = /```([\w+#.-]*)[ \t]*\r?\n([\s\S]*?)```/g;
  let last = 0;
  let match: RegExpExecArray | null;
  while ((match = fence.exec(text)) !== null) {
    if (match.index > last) {
      segments.push({ kind: "text", content: text.slice(last, match.index) });
    }
    segments.push({
      kind: "code",
      language: match[1] || "plaintext",
      content: match[2].replace(/\r?\n$/, ""),
    });
    last = fence.lastIndex;
  }
  if (last < text.length) segments.push({ kind: "text", content: text.slice(last) });
  return segments.filter((segment) => segment.kind === "code" || segment.content.trim() !== "");
}

/** Token classes from Monaco, coloured with the app's own design tokens. */
function tokenClass(type: string): string {
  switch (type.split(".")[0]) {
    case "keyword":
    case "tag":
      return "text-purple";
    case "string":
      return "text-success";
    case "comment":
      return "italic text-muted";
    case "number":
    case "constant":
      return "text-warning";
    case "type":
    case "type.identifier":
      return "text-primary";
    case "regexp":
      return "text-danger";
    case "operator":
    case "delimiter":
      return "text-muted";
    case "attribute":
      return "text-info";
    default:
      return "text-ink";
  }
}

const timeFormat = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });

function clock(iso: string): string {
  const parsed = new Date(iso);
  return Number.isNaN(parsed.getTime()) ? "" : timeFormat.format(parsed);
}

function CodeBlock({ code, language }: { code: string; language: string }) {
  const { t } = useI18n();
  const [lines, setLines] = useState<HighlightedLine[] | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let active = true;
    setLines(null);
    setCopied(false);
    void highlightSnippet(code, normalizeLanguage(language)).then((result) => {
      if (active) setLines(result);
    });
    return () => {
      active = false;
    };
  }, [code, language]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Clipboard access can be denied; the code stays selectable.
    }
  }

  return (
    <div className="my-2 overflow-hidden rounded-[7px] border border-line bg-canvas">
      <div className="flex items-center justify-between border-b border-line bg-elevated/30 px-2.5 py-1">
        <span className="font-mono text-[10px] text-muted">{language || "text"}</span>
        <button
          type="button"
          className="btn-ghost h-6 gap-1 px-1.5 text-[10.5px]"
          onClick={() => void copy()}
          title={t("assistant.copyCode")}
        >
          {copied ? <Check className="h-3 w-3 text-success" /> : <Copy className="h-3 w-3" />}
          {copied ? t("assistant.copied") : t("assistant.copy")}
        </button>
      </div>
      <pre className="overflow-x-auto px-3 py-2 font-mono text-[11.5px] leading-relaxed">
        <code>
          {lines === null ? (
            <span className="text-muted">{code}</span>
          ) : (
            lines.map((line, index) => (
              <span key={index} className="block">
                {line.tokens.length === 0
                  ? "\u00a0"
                  : line.tokens.map((token, tokenIndex) => (
                      <span key={tokenIndex} className={tokenClass(token.type)}>
                        {token.text}
                      </span>
                    ))}
              </span>
            ))
          )}
        </code>
      </pre>
    </div>
  );
}

function AnswerBody({ text }: { text: string }) {
  return (
    <div className="flex flex-col">
      {splitFences(text).map((segment, index) =>
        segment.kind === "code" ? (
          <CodeBlock key={index} code={segment.content} language={segment.language} />
        ) : (
          <p key={index} className="whitespace-pre-wrap text-[13px] leading-relaxed text-ink">
            {segment.content}
          </p>
        ),
      )}
    </div>
  );
}

function TurnCard({ turn, onRetry }: { turn: Turn; onRetry: () => void }) {
  const { t } = useI18n();
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const openRuntime = useApp((state) => state.openRuntime);

  const runtimeContext =
    turn.context?.subject &&
    turn.context.kind &&
    ["runtime_trace", "runtime_span", "runtime_performance", "runtime_graph"].includes(
      turn.context.kind,
    )
      ? turn.context
      : null;

  return (
    <article id={"turn-" + turn.id} className="flex scroll-mt-4 flex-col gap-2">
      <div className="flex items-start gap-2.5">
        <span className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-line bg-elevated">
          <User className="h-3.5 w-3.5 text-muted" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 text-[10.5px] text-muted">
            <span className="font-medium text-ink">{t("assistant.you")}</span>
            <span className="font-mono">{clock(turn.askedAt)}</span>
          </div>
          <p className="mt-0.5 whitespace-pre-wrap text-[13px] leading-relaxed text-ink">{turn.question}</p>
        </div>
      </div>

      <div className="ml-[34px] min-w-0 overflow-hidden rounded-[9px] border border-line bg-card">
        <header className="flex flex-wrap items-center gap-2 border-b border-line bg-elevated/20 px-3 py-1.5 text-[10.5px] text-muted">
          <Bot className="h-3.5 w-3.5 text-primary" />
          <span className="font-medium text-ink">{t("assistant.assistant")}</span>
          {turn.answer ? (
            turn.answer.fallback ? (
              <Badge tone="warning">{t("assistant.indexOnly")}</Badge>
            ) : (
              <Badge tone="resolved">
                {turn.answer.provider} · {turn.answer.model}
              </Badge>
            )
          ) : turn.error ? (
            <Badge tone="error">{t("assistant.failed")}</Badge>
          ) : (
            <span className="animate-pulse-soft">{t("assistant.thinking")}</span>
          )}
          {turn.answer ? (
            <>
              <span className="font-mono">{turn.answer.latency_ms} ms</span>
              <span className="font-mono">
                {t("assistant.contextChars", { chars: turn.answer.context_chars })}
              </span>
            </>
          ) : null}
        </header>
        <div className="px-3 py-2.5">
          {turn.error ? (
            <div className="flex flex-col gap-2">
              <ErrorBox message={turn.error} />
              <button
                type="button"
                className="btn h-7 self-start px-2 text-[10.5px]"
                onClick={onRetry}
              >
                <RotateCcw className="h-3 w-3" /> {t("assistant.retry")}
              </button>
            </div>
          ) : null}
          {turn.answer ? (
            <>
              <AnswerBody text={turn.answer.text} />
              {turn.answer.citations.length > 0 ? (
                <div className="mt-3 border-t border-line/60 pt-2">
                  <p className="mb-1 text-[10px] font-semibold text-muted">
                    {t("assistant.citations")}
                  </p>
                  <div className="flex flex-wrap gap-1">
                    {turn.answer.citations.slice(0, 12).map((citation) => (
                      <button
                        key={citation.kind + citation.path + citation.line}
                        type="button"
                        className="chip gap-1 hover:border-primary hover:text-ink"
                        title={
                          citation.line > 0
                            ? citation.path + ":" + citation.line
                            : citation.path
                        }
                        onClick={() => {
                          selectFile(citation.path, citation.line || null);
                          setView("explorer");
                        }}
                      >
                        <span className="text-[9px] text-muted/80">{citation.kind}</span>
                        <span className="max-w-[220px] truncate">
                          {citation.path}
                          {citation.line > 0 ? ":" + citation.line : ""}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}
              {turn.answer.sources.length > 0 ? (
                <div className="mt-3 border-t border-line/60 pt-2">
                  <p className="mb-1 text-[10px] font-semibold text-muted">{t("assistant.sources")}</p>
                  <div className="flex flex-wrap gap-1">
                    {turn.answer.sources.slice(0, 8).map((source) => (
                      <button
                        key={source}
                        type="button"
                        className="chip max-w-[240px] truncate hover:border-primary hover:text-ink"
                        title={source}
                        onClick={() => {
                          selectFile(source);
                          setView("explorer");
                        }}
                      >
                        {source}
                      </button>
                    ))}
                    {turn.answer.sources.length > 8 ? (
                      <span className="chip">
                        {t("assistant.moreSources", { count: turn.answer.sources.length - 8 })}
                      </span>
                    ) : null}
                  </div>
                </div>
              ) : null}
              {runtimeContext ? (
                <button
                  type="button"
                  className="btn mt-3 h-6 px-2 text-[10px]"
                  onClick={() => {
                    const [first, second] = (runtimeContext.subject ?? "").split(":");
                    const datasetId = Number(first);
                    if (!Number.isFinite(datasetId) || datasetId <= 0) return;
                    openRuntime({
                      datasetId,
                      traceId:
                        runtimeContext.kind === "runtime_trace" ||
                        runtimeContext.kind === "runtime_span"
                          ? second ?? null
                          : null,
                    });
                  }}
                >
                  {t("assistant.openRuntime")}
                </button>
              ) : null}
            </>
          ) : turn.error ? null : (
            <Spinner label={t("assistant.working")} />
          )}
        </div>
      </div>
    </article>
  );
}

export default function Assistant({ repositoryId }: { repositoryId: number }) {
  const prompt = useApp((state) => state.assistantPrompt);
  const clearPrompt = useApp((state) => state.clearAssistantPrompt);
  const [question, setQuestion] = useState(prompt?.question ?? "");
  const [investigation, setInvestigation] = useState<{ kind: string; subject: string | null } | null>(
    null,
  );
  const [turns, setTurns] = useState<Turn[]>([]);
  const queryClient = useQueryClient();
  const { t } = useI18n();

  // A question handed over by another screen is consumed once, then cleared.
  useEffect(() => {
    if (!prompt) return;
    setQuestion(prompt.question);
    setInvestigation(prompt.kind ? { kind: prompt.kind, subject: prompt.subject } : null);
    clearPrompt();
  }, [prompt, clearPrompt]);
  const config = useQuery({ queryKey: ["ai-config"], queryFn: api.aiConfig });
  const repositories = useQuery({ queryKey: ["repositories"], queryFn: api.listRepositories });
  const repository = repositories.data?.find((entry) => entry.repository.id === repositoryId)?.repository;

  const ask = useMutation({
    mutationFn: (request: {
      question: string;
      context: { kind: string; subject: string | null } | null;
    }) =>
      api.ask(
        repositoryId,
        request.question,
        request.context?.kind ?? null,
        request.context?.subject ?? null,
      ),
    onSettled: () => setInvestigation(null),
    onMutate: (request) => {
      const id = Date.now();
      setTurns((current) => [
        ...current,
        {
          id,
          question: request.question,
          askedAt: new Date().toISOString(),
          answer: null,
          error: null,
          context: request.context,
        },
      ]);
      setQuestion("");
      return { id };
    },
    onSuccess: (answer, _value, context) => {
      const id = context?.id;
      setTurns((current) =>
        current.map((turn) => (turn.id === id ? { ...turn, answer, error: null } : turn)),
      );
    },
    onError: (error, _value, context) => {
      const id = context?.id;
      setTurns((current) =>
        current.map((turn) =>
          turn.id === id ? { ...turn, error: errorMessage(error) } : turn,
        ),
      );
    },
  });

  const saved = useQuery({
    queryKey: ["conversations", repositoryId],
    queryFn: () => api.conversations(repositoryId),
  });
  const saveConversation = useMutation({
    mutationFn: () => {
      const messages: NewMessage[] = [];
      for (const turn of turns) {
        messages.push({
          role: "user",
          content: turn.question,
          context_json: turn.context ? JSON.stringify(turn.context) : "{}",
        });
        if (turn.answer) {
          messages.push({ role: "assistant", content: turn.answer.text, context_json: "{}" });
        }
      }
      return api.saveConversation(
        repositoryId,
        turns[0]?.question.slice(0, 80) || t("assistant.untitled"),
        messages,
      );
    },
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["conversations", repositoryId] }),
  });
  const reopenConversation = useMutation({
    mutationFn: (id: number) => api.conversation(id),
    onSuccess: (view) => {
      if (!view) return;
      const next: Turn[] = [];
      let pending: Turn | null = null;
      for (const message of view.messages) {
        if (message.role === "user") {
          pending = {
            id: next.length + 1,
            question: message.content,
            askedAt: message.created_at,
            answer: null,
            error: null,
            context: null,
          };
          next.push(pending);
        } else if (message.role === "assistant" && pending) {
          pending.answer = {
            text: message.content,
            fallback: true,
            provider: null,
            model: null,
            latency_ms: 0,
            context_chars: 0,
            sources: [],
            citations: [],
          };
          pending = null;
        }
      }
      setTurns(next);
    },
  });
  const removeConversation = useMutation({
    mutationFn: (id: number) => api.deleteConversation(id),
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["conversations", repositoryId] }),
  });
  const preview = useMutation({
    mutationFn: () =>
      api.contextPreview(
        repositoryId,
        question.trim(),
        investigation?.kind ?? null,
        investigation?.subject ?? null,
      ),
  });

  function submit(value: string) {
    const trimmed = value.trim();
    if (!trimmed || ask.isPending) return;
    ask.mutate({ question: trimmed, context: investigation });
    setInvestigation(null);
  }

  function jumpTo(id: number) {
    document.getElementById("turn-" + id)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  return (
    <div className="flex flex-col gap-4">
      <section className="panel">
        <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div className="flex min-w-0 items-center gap-2.5">
            <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px] border border-line bg-elevated">
              <Folder className="h-3.5 w-3.5 text-muted" />
            </span>
            <div className="min-w-0">
              <p className="truncate text-[12.5px] font-medium text-ink">
                {repository?.name ?? t("assistant.repository")}
              </p>
              <p className="truncate font-mono text-[10.5px] text-muted">{repository?.root ?? ""}</p>
            </div>
          </div>
          {config.data ? (
            config.data.enabled ? (
              <span className="chip border-success/40 text-success">
                <span className="h-1.5 w-1.5 rounded-full bg-success" />
                {config.data.provider} · {config.data.model}
              </span>
            ) : (
              <span className="chip border-warning/40 text-warning">
                <span className="h-1.5 w-1.5 rounded-full bg-warning" />
                {t("assistant.indexOnlyShort")}
              </span>
            )
          ) : (
            <Spinner label={t("assistant.readingSettings")} />
          )}
        </div>
        {config.data ? (
          <p className="border-t border-line px-4 py-1.5 text-[10.5px] leading-snug text-muted">
            {config.data.enabled
              ? config.data.base_url + " · " + t("assistant.grounded")
              : t("assistant.noProvider")}
          </p>
        ) : null}
      </section>

      <div className="grid gap-4 xl:grid-cols-[220px_minmax(0,1fr)]">
        <aside className="panel flex min-w-0 flex-col self-start xl:sticky xl:top-4">
          <header className="section-head">
            <h2 className="text-[13px] font-semibold text-ink">{t("assistant.session")}</h2>
            <span className="font-mono text-[10.5px] text-muted">{turns.length}</span>
          </header>
          {turns.length === 0 ? (
            <p className="px-3 py-3 text-[11px] leading-snug text-muted">{t("assistant.sessionEmpty")}</p>
          ) : (
            <ul className="flex max-h-[50vh] flex-col gap-0.5 overflow-y-auto p-1.5">
              {turns.map((turn, index) => (
                <li key={turn.id}>
                  <button type="button" className="nav-item" onClick={() => jumpTo(turn.id)}>
                    <span
                      className={
                        "h-1.5 w-1.5 shrink-0 rounded-full " +
                        (turn.error
                          ? "bg-danger"
                          : turn.answer
                            ? "bg-success"
                            : "animate-pulse-soft bg-warning")
                      }
                    />
                    <span className="w-4 shrink-0 font-mono text-[10px] text-muted">{index + 1}</span>
                    <span className="min-w-0 flex-1 truncate text-[11.5px]">{turn.question}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          {turns.length > 0 ? (
            <button
              type="button"
              className="btn m-2 mt-0 justify-center text-[11.5px]"
              onClick={() => setTurns([])}
            >
              <RotateCcw className="h-3 w-3" /> {t("assistant.clear")}
            </button>
          ) : null}

          <div className="border-t border-line">
            <header className="flex items-center justify-between gap-2 px-3 py-1.5">
              <span className="overline">{t("assistant.saved")}</span>
              <button
                type="button"
                className="btn h-6 px-1.5 text-[10px]"
                disabled={turns.length === 0 || saveConversation.isPending}
                onClick={() => saveConversation.mutate()}
              >
                {t("assistant.saveConversation")}
              </button>
            </header>
            {saved.data && saved.data.length > 0 ? (
              <ul className="flex max-h-56 flex-col gap-0.5 overflow-y-auto p-1.5 pt-0">
                {saved.data.map((entry) => (
                  <li key={entry.id} className="flex items-center gap-1">
                    <button
                      type="button"
                      className="nav-item min-w-0 flex-1"
                      onClick={() => reopenConversation.mutate(entry.id)}
                    >
                      <span className="min-w-0 flex-1 truncate text-[11px]">{entry.title}</span>
                      <span className="shrink-0 font-mono text-[9px] text-muted">
                        {entry.updated_at.slice(0, 10)}
                      </span>
                    </button>
                    <button
                      type="button"
                      className="btn-ghost h-6 w-6 shrink-0"
                      title={t("assistant.deleteConversation")}
                      aria-label={t("assistant.deleteConversation")}
                      onClick={() => removeConversation.mutate(entry.id)}
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="px-3 pb-3 text-[10.5px] text-muted">{t("assistant.noSaved")}</p>
            )}
          </div>
        </aside>

        <div className="flex min-w-0 flex-col gap-3">
          {turns.length === 0 ? (
            <Section title={t("assistant.askTitle")} subtitle={t("assistant.askHint")}>
              <div className="flex flex-wrap gap-2">
                {SUGGESTIONS.map((suggestion) => (
                  <button
                    key={suggestion}
                    type="button"
                    className="chip max-w-full hover:border-primary hover:text-ink"
                    onClick={() => submit(t(suggestion))}
                  >
                    {t(suggestion)}
                  </button>
                ))}
              </div>
            </Section>
          ) : null}

          {turns.map((turn) => (
            <TurnCard
              key={turn.id}
              turn={turn}
              onRetry={() => ask.mutate({ question: turn.question, context: turn.context })}
            />
          ))}

          {investigation ? (
            <div className="flex items-center gap-2">
              <span className="chip min-w-0">
                <span className="shrink-0 text-muted">{investigation.kind}</span>
                {investigation.subject ? (
                  <span className="max-w-[320px] truncate font-mono text-[10px]">
                    {investigation.subject}
                  </span>
                ) : null}
              </span>
              <button
                type="button"
                className="btn-ghost h-6 w-6"
                title={t("assistant.clearContext")}
                aria-label={t("assistant.clearContext")}
                onClick={() => setInvestigation(null)}
              >
                <span className="text-[11px]">×</span>
              </button>
            </div>
          ) : null}

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              className="btn h-7 px-2 text-[10.5px]"
              disabled={!question.trim() || preview.isPending}
              onClick={() => preview.mutate()}
            >
              {preview.isPending ? t("assistant.previewing") : t("assistant.previewContext")}
            </button>
            {preview.data ? (
              <button
                type="button"
                className="btn-ghost h-7 px-1.5 text-[10px]"
                onClick={() => preview.reset()}
              >
                {t("assistant.hideContext")}
              </button>
            ) : null}
          </div>
          {preview.data ? (
            <pre className="max-h-56 overflow-auto rounded-[7px] border border-line bg-canvas p-2 font-mono text-[10px] leading-relaxed text-muted">
              {preview.data}
            </pre>
          ) : null}

          <form
            className="panel sticky bottom-0 z-20 flex items-center gap-2 p-2"
            onSubmit={(event) => {
              event.preventDefault();
              submit(question);
            }}
          >
            <input
              className="input h-9 border-0 bg-transparent"
              placeholder={t("assistant.placeholder")}
              value={question}
              onChange={(event) => setQuestion(event.target.value)}
            />
            <button type="submit" className="btn-primary h-9" disabled={ask.isPending}>
              <Send className="h-4 w-4" /> {t("assistant.send")}
            </button>
          </form>
        </div>
      </div>
    </div>
  );
}
