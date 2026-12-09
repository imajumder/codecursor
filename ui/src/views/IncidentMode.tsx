import { useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FileUp } from "lucide-react";
import { api, errorMessage, type IncidentView } from "../api";
import { AskAssistant, Badge, Empty, ErrorBox, Metric, Section, SourceLink, Spinner } from "../components";
import { useI18n } from "../i18n";
import { Inspector } from "../Inspector";

/**
 * Incident Mode: parse a stack trace, resolve its frames against the index and
 * inspect the evidence behind each one. No code is executed and no AI call is
 * made from this screen.
 */
export default function IncidentMode({ repositoryId }: { repositoryId: number }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const [text, setText] = useState("");
  const [selected, setSelected] = useState(0);
  const [title, setTitle] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const fileInput = useRef<HTMLInputElement | null>(null);

  const run = useMutation({
    mutationFn: () => api.investigate(repositoryId, text),
    onSuccess: (result) => {
      setSelected(0);
      setTitle(result.error ?? result.frames[0]?.file ?? t("incident.untitled"));
    },
  });

  const saved = useQuery({
    queryKey: ["investigations", repositoryId, "incident"],
    queryFn: () => api.investigations(repositoryId, "incident"),
  });

  const save = useMutation({
    mutationFn: () => {
      const result = run.data;
      if (!result) throw new Error("nothing to save");
      const evidence = result.frames
        .filter((entry) => entry.file)
        .slice(0, 50)
        .map((entry) => ({
          evidence_type: "file",
          path: entry.file,
          start_line: entry.frame.line ?? null,
          end_line: entry.frame.line ?? null,
          symbol: entry.symbol,
          commit_sha: null,
          relationship: null,
          classification: entry.status === "resolved" ? "PARSED" : "UNKNOWN",
          label: entry.frame.raw.slice(0, 200),
        }));
      return api.saveInvestigation(repositoryId, {
        kind: "incident",
        title: title.trim() || t("incident.untitled"),
        description: "",
        revision: null,
        run_id: null,
        payload_version: 1,
        payload_json: JSON.stringify({ trace: text, view: result }),
        evidence,
      });
    },
    onSuccess: (detail) => {
      setNotice(t("incident.savedAs", { title: detail.investigation.title }));
      void queryClient.invalidateQueries({
        queryKey: ["investigations", repositoryId, "incident"],
      });
    },
  });

  const reopen = useMutation({
    mutationFn: (id: number) => api.investigation(id),
    onSuccess: (detail) => {
      if (!detail) return;
      try {
        const payload = JSON.parse(detail.investigation.payload_json) as {
          trace?: string;
          view?: IncidentView;
        };
        if (typeof payload.trace !== "string") throw new Error("no trace");
        setText(payload.trace);
        setNotice(
          t("incident.reopened", {
            title: detail.investigation.title,
            when: detail.investigation.updated_at.slice(0, 10),
          }),
        );
      } catch {
        setNotice(t("incident.payloadUnreadable"));
      }
    },
  });

  const view = run.data;
  const frame = view?.frames[Math.min(selected, Math.max(0, (view?.frames.length ?? 1) - 1))];

  async function importTrace(file: File | undefined) {
    if (!file) return;
    const content = await file.text();
    setText(content.slice(0, 1024 * 1024));
  }

  return (
    <div className="grid gap-4 xl:grid-cols-[320px_minmax(0,1fr)_300px]">
      <div className="flex min-w-0 flex-col gap-4">
        <Section title={t("incident.trace")} subtitle={t("incident.traceHint")} dense>
          <div className="flex flex-col gap-2 p-3">
            <textarea
              className="input min-h-[220px] resize-y font-mono text-[11px] leading-relaxed"
              value={text}
              spellCheck={false}
              placeholder={t("incident.pastePlaceholder")}
              onChange={(event) => setText(event.target.value)}
            />
            <div className="flex flex-wrap items-center gap-2">
              <input
                ref={fileInput}
                type="file"
                accept=".txt,.log,.trace,text/plain"
                className="hidden"
                onChange={(event) => void importTrace(event.target.files?.[0])}
              />
              <button
                type="button"
                className="btn h-8 px-2 text-[11px]"
                onClick={() => fileInput.current?.click()}
              >
                <FileUp className="h-3 w-3" /> {t("incident.import")}
              </button>
              <button
                type="button"
                className="btn h-8 px-2 text-[11px]"
                disabled={!text}
                onClick={() => setText("")}
              >
                {t("incident.clear")}
              </button>
              <button
                type="button"
                className="btn-primary ml-auto"
                disabled={!text.trim() || run.isPending}
                onClick={() => run.mutate()}
              >
                {run.isPending ? t("incident.investigating") : t("incident.investigate")}
              </button>
            </div>
          </div>
        </Section>

        <Section title={t("incident.savedList")} subtitle={t("incident.savedHint")} dense>
          {saved.isLoading ? (
            <div className="p-3">
              <Spinner label={t("incident.savedLoading")} />
            </div>
          ) : saved.data && saved.data.length > 0 ? (
            <ul className="flex max-h-56 flex-col p-1.5">
              {saved.data.map((entry) => (
                <li key={entry.investigation.id}>
                  <button
                    type="button"
                    className="flex w-full items-center gap-2 rounded-[6px] px-2 py-1.5 text-left transition-colors hover:bg-elevated/40"
                    onClick={() => reopen.mutate(entry.investigation.id)}
                  >
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[11px] text-ink">
                        {entry.investigation.title}
                      </span>
                      <span className="block truncate font-mono text-[9.5px] text-muted">
                        {entry.investigation.updated_at.slice(0, 10)} ·{" "}
                        {t("incident.evidenceCount", { count: entry.evidence })}
                      </span>
                    </span>
                    {entry.stale ? (
                      <Badge tone="warning">{t("incident.stale")}</Badge>
                    ) : (
                      <Badge tone="resolved">{t("incident.current")}</Badge>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="px-3 py-3 text-[11px] text-muted">{t("incident.noSaved")}</p>
          )}
        </Section>

        {view ? (
          <Section
            title={t("incident.frames")}
            subtitle={t("incident.frameCount", { count: view.frames.length })}
            dense
          >
            <ul className="flex max-h-[420px] flex-col gap-0.5 overflow-y-auto p-1.5">
              {view.frames.map((entry, index) => (
                <li key={index}>
                  <button
                    type="button"
                    className={
                      "flex w-full items-center gap-2 rounded-[6px] px-2 py-1.5 text-left transition-colors " +
                      (index === selected ? "bg-elevated" : "hover:bg-elevated/40")
                    }
                    onClick={() => setSelected(index)}
                  >
                    <Badge
                      tone={
                        entry.status === "resolved"
                          ? "resolved"
                          : entry.status === "ambiguous"
                            ? "warning"
                            : "error"
                      }
                    >
                      {entry.status}
                    </Badge>
                    <span className="min-w-0 flex-1 truncate font-mono text-[10.5px] text-muted">
                      {entry.file ?? entry.frame.raw}
                    </span>
                    {entry.frame.line ? (
                      <span className="shrink-0 font-mono text-[10px] text-muted">
                        {entry.frame.line}
                      </span>
                    ) : null}
                  </button>
                </li>
              ))}
            </ul>
          </Section>
        ) : null}
      </div>

      <div className="flex min-w-0 flex-col gap-4">
        {notice ? <p className="text-[10.5px] leading-snug text-muted">{notice}</p> : null}
        {run.isPending ? <Spinner label={t("incident.investigating")} /> : null}
        {run.isError ? <ErrorBox message={errorMessage(run.error)} /> : null}
        {!view && !run.isPending && !run.isError ? (
          <Empty title={t("incident.emptyTitle")} message={t("incident.emptyHint")} />
        ) : null}
        {view ? (
          <>
            <section className="panel">
              <div className="flex flex-wrap items-center gap-x-8 gap-y-3 p-4">
                <div className="min-w-0 flex-1">
                  <span className="eyebrow">{t("incident.error")}</span>
                  <p className="truncate text-[13px] text-ink" title={view.error ?? ""}>
                    {view.error ?? "–"}
                  </p>
                  <p className="mt-0.5 font-mono text-[10px] text-muted">
                    {view.languages.join(" · ")}
                  </p>
                </div>
                <Metric label={t("incident.resolved")} value={view.resolved} tone="success" />
                <Metric label={t("incident.ambiguous")} value={view.ambiguous} tone="warning" />
                <Metric label={t("incident.unresolved")} value={view.unresolved} tone="danger" />
              </div>
            </section>

            <div className="panel flex flex-wrap items-center gap-2 p-2">
              <input
                className="input h-8 min-w-[160px] flex-1"
                placeholder={t("incident.titlePlaceholder")}
                value={title}
                onChange={(event) => setTitle(event.target.value)}
              />
              <button
                type="button"
                className="btn h-8"
                disabled={save.isPending}
                onClick={() => save.mutate()}
              >
                {save.isPending ? t("incident.saving") : t("incident.save")}
              </button>
              <AskAssistant
                kind="incident"
                subject={text}
                question={t("assistant.askIncident", {
                  frames: view.frames.length,
                  resolved: view.resolved,
                })}
              />
              {save.isError ? (
                <span className="w-full truncate text-[10px] text-danger" title={errorMessage(save.error)}>
                  {errorMessage(save.error)}
                </span>
              ) : null}
            </div>

            {view.unparsed.length > 0 ? (
              <Section title={t("incident.unparsed")} dense>
                <ul className="max-h-40 overflow-y-auto p-3 font-mono text-[10px] text-muted">
                  {view.unparsed.map((line, index) => (
                    <li key={index} className="truncate" title={line}>
                      {line}
                    </li>
                  ))}
                </ul>
              </Section>
            ) : null}

            <Section title={t("incident.evidence")} subtitle={frame?.status} dense>
              <ul className="flex flex-col gap-1.5 p-3">
                {(frame?.evidence ?? []).map((entry, index) => (
                  <li key={index} className="flex items-start gap-2">
                    <Badge
                      tone={
                        entry.category === "FACT"
                          ? "resolved"
                          : entry.category === "CORRELATION"
                            ? "ambiguous"
                            : "warning"
                      }
                    >
                      {entry.category}
                    </Badge>
                    <span className="text-[11px] leading-snug text-muted">{entry.statement}</span>
                  </li>
                ))}
              </ul>
            </Section>

            <ul className="list-disc space-y-0.5 pl-4 text-[10.5px] leading-snug text-muted">
              {view.limitations.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </>
        ) : null}
      </div>

      <div className="flex min-w-0 flex-col gap-4">
        <Inspector
          title={t("incident.inspector")}
          empty={t("incident.selectFrame")}
          kind={frame ? frame.frame.language + " frame" : undefined}
          classification={frame ? (frame.status === "resolved" ? "PARSED" : "UNKNOWN") : undefined}
          fields={
            frame
              ? [
                  {
                    label: t("incident.file"),
                    value: frame.file ? (
                      <SourceLink path={frame.file} line={frame.frame.line} />
                    ) : (
                      <span
                        className="truncate font-mono text-[10.5px] text-muted"
                        title={frame.frame.raw}
                      >
                        {frame.frame.raw}
                      </span>
                    ),
                  },
                  { label: t("incident.symbol"), value: frame.symbol ?? "–" },
                  {
                    label: t("incident.owner"),
                    value: frame.owner
                      ? frame.owner +
                        (frame.owner_share === null
                          ? ""
                          : " · " + Math.round(frame.owner_share * 100) + "%")
                      : "–",
                  },
                  { label: t("incident.churn"), value: frame.churn },
                  { label: t("incident.impact"), value: frame.impact },
                ]
              : []
          }
          groups={
            frame
              ? [
                  {
                    label: t("incident.dependencies"),
                    entries: frame.dependencies.map((path) => ({ label: path, path })),
                  },
                  {
                    label: t("incident.dependents"),
                    entries: frame.dependents.map((path) => ({ label: path, path })),
                  },
                  {
                    label: t("incident.candidateTests"),
                    entries: frame.candidate_tests.map((test) => ({
                      label: test.path,
                      path: test.path,
                      classification: test.confidence,
                    })),
                  },
                ]
              : []
          }
        >

          {frame && frame.source.length > 0 ? (
            <div>
              <p className="overline mb-1">{t("incident.source")}</p>
              <pre className="overflow-x-auto rounded-[6px] border border-line bg-canvas px-2 py-1.5 font-mono text-[10px] leading-relaxed">
                {frame.source.map((line) => (
                  <div
                    key={line.number}
                    className={line.is_frame ? "bg-warning/10 text-ink" : "text-muted"}
                  >
                    <span className="mr-2 inline-block w-8 text-right text-muted/60">
                      {line.number}
                    </span>
                    {line.text}
                  </div>
                ))}
              </pre>
            </div>
          ) : null}

          {frame && frame.candidates.length > 0 ? (
            <div>
              <p className="overline mb-1">{t("incident.candidates")}</p>
              <ul className="flex flex-col gap-0.5 font-mono text-[10px] text-muted">
                {frame.candidates.map((path) => (
                  <li key={path}>
                    <SourceLink path={path} className="text-[10px]" />
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
        </Inspector>
      </div>
    </div>
  );
}
