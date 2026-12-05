import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Bot, Send, User } from "lucide-react";
import { api, errorMessage, type AssistantAnswer } from "../api";
import { Badge, ErrorBox, Section, Spinner } from "../components";

interface Turn {
  id: number;
  question: string;
  answer: AssistantAnswer | null;
  error: string | null;
}

const SUGGESTIONS = [
  "Which files form dependency cycles?",
  "What are the current hotspots in git history?",
  "Which imports could not be resolved?",
  "How is the quality of this repository?",
  "Summarise this repository",
];

export default function Assistant({ repositoryId }: { repositoryId: number }) {
  const [question, setQuestion] = useState("");
  const [turns, setTurns] = useState<Turn[]>([]);
  const config = useQuery({ queryKey: ["ai-config"], queryFn: api.aiConfig });

  const ask = useMutation({
    mutationFn: (value: string) => api.ask(repositoryId, value),
    onMutate: (value) => {
      const id = Date.now();
      setTurns((current) => [...current, { id, question: value, answer: null, error: null }]);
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

  function submit(value: string) {
    const trimmed = value.trim();
    if (!trimmed || ask.isPending) return;
    ask.mutate(trimmed);
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="panel-pad text-xs text-muted">
        {config.data ? (
          <p>
            {config.data.enabled ? (
              <>
                Model provider configured: <span className="text-ink">{config.data.provider}</span> ·{" "}
                <span className="text-ink">{config.data.model}</span> at {config.data.base_url}. Answers are grounded in
                the indexed context below.
              </>
            ) : (
              <>
                No model provider is configured, so answers are generated from the index only and say so. Enable a
                provider in Settings (Ollama, LM Studio, llama.cpp or any OpenAI compatible HTTP endpoint).
              </>
            )}
          </p>
        ) : (
          <Spinner label="Reading assistant settings" />
        )}
      </div>

      <div className="flex flex-col gap-3">
        {turns.length === 0 ? (
          <Section title="Ask about this repository" subtitle="Every answer is built from indexed facts">
            <div className="flex flex-wrap gap-2">
              {SUGGESTIONS.map((suggestion) => (
                <button
                  key={suggestion}
                  type="button"
                  className="chip hover:border-primary hover:text-ink"
                  onClick={() => submit(suggestion)}
                >
                  {suggestion}
                </button>
              ))}
            </div>
          </Section>
        ) : null}

        {turns.map((turn) => (
          <div key={turn.id} className="flex flex-col gap-2">
            <div className="flex items-start gap-2 self-end rounded-xl border border-line bg-sidebar px-3 py-2 text-sm">
              <User className="mt-0.5 h-4 w-4 text-muted" />
              <span>{turn.question}</span>
            </div>
            <div className="panel p-4">
              <div className="mb-2 flex items-center gap-2 text-xs text-muted">
                <Bot className="h-4 w-4 text-primary" />
                {turn.answer ? (
                  turn.answer.fallback ? (
                    <Badge tone="warning">index only</Badge>
                  ) : (
                    <Badge tone="resolved">
                      {turn.answer.provider} · {turn.answer.model} · {turn.answer.latency_ms} ms
                    </Badge>
                  )
                ) : (
                  <span>thinking</span>
                )}
                {turn.answer ? <span>{turn.answer.context_chars} chars of context</span> : null}
              </div>
              {turn.error ? <ErrorBox message={turn.error} /> : null}
              {turn.answer ? (
                <>
                  <p className="whitespace-pre-wrap text-sm leading-relaxed text-ink">{turn.answer.text}</p>
                  {turn.answer.sources.length > 0 ? (
                    <p className="mt-3 text-[11px] text-muted">
                      Sources: {turn.answer.sources.slice(0, 8).join(" · ")}
                    </p>
                  ) : null}
                </>
              ) : (
                <Spinner label="Working" />
              )}
            </div>
          </div>
        ))}
      </div>

      <form
        className="flex gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          submit(question);
        }}
      >
        <input
          className="input"
          placeholder="Ask about architecture, dependencies, quality or history"
          value={question}
          onChange={(event) => setQuestion(event.target.value)}
        />
        <button type="submit" className="btn-primary" disabled={ask.isPending}>
          <Send className="h-4 w-4" /> Send
        </button>
      </form>
    </div>
  );
}
