import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, errorMessage, type HistoryFrame } from "../api";
import { Badge, Empty, ErrorBox, Meter, Section, Spinner, StatCard } from "../components";
import { ExportButtons } from "../export";
import { useI18n } from "../i18n";

const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

function when(iso: string): string {
  const parsed = new Date(iso);
  return Number.isNaN(parsed.getTime()) ? iso : dateFormat.format(parsed);
}

/** Sampled dependency history: one frame per real commit, never invented. */
export default function History({ repositoryId }: { repositoryId: number }) {
  const queryClient = useQueryClient();
  const { t } = useI18n();
  const [selected, setSelected] = useState(0);
  const [branch, setBranch] = useState("");

  const history = useQuery({
    queryKey: ["history", repositoryId],
    queryFn: () => api.history(repositoryId),
  });

  const build = useMutation({
    mutationFn: () => api.buildHistory(repositoryId, branch.trim() || null),
    onSuccess: (view) => {
      queryClient.setQueryData(["history", repositoryId], view);
      setSelected(0);
      void queryClient.invalidateQueries({ queryKey: ["history", repositoryId] });
    },
  });

  const frames = history.data?.frames ?? [];
  const index = Math.min(selected, Math.max(0, frames.length - 1));
  const frame: HistoryFrame | undefined = frames[index];
  const peak = useMemo(() => {
    return frames.reduce((value, entry) => Math.max(value, entry.edge_count), 0);
  }, [frames]);

  if (history.isLoading) return <Spinner label={t("history.loading")} />;
  if (history.isError)
    return <ErrorBox message={errorMessage(history.error)} title={t("history.unavailable")} />;

  const availability = history.data!.availability;

  return (
    <div className="flex flex-col gap-4">
      <div className="panel-pad flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <p className="text-[13px] font-semibold">
            {availability.available ? t("history.title") : t("history.noTitle")}
          </p>
          <p className="text-[11.5px] text-muted">
            {availability.reason ??
              t("history.sampled", {
                sampled: availability.sampled,
                commits: availability.commits,
              })}
          </p>
        </div>
        <div className="flex items-center gap-3">
          {availability.built_at ? (
            <span className="font-mono text-[11px] text-muted">
              {t("history.built", { when: when(availability.built_at) })}
            </span>
          ) : null}
          <input
            className="input h-8 w-36 py-1 text-[11.5px]"
            placeholder={t("history.branchPlaceholder")}
            value={branch}
            onChange={(event) => setBranch(event.target.value)}
            title={t("history.branchHint")}
          />
          <button
            type="button"
            className="btn-primary"
            onClick={() => build.mutate()}
            disabled={build.isPending}
          >
            {build.isPending
              ? t("history.rebuilding")
              : availability.built_at
                ? t("history.rebuild")
                : t("history.build")}
          </button>
        </div>
      </div>

      {build.isError ? (
        <ErrorBox message={errorMessage(build.error)} title={t("history.buildFailed")} />
      ) : null}

      {frames.length === 0 ? (
        <Empty title={t("history.noFrames")} message={t("history.noFramesHint")} />
      ) : (
        <>
          <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <StatCard
              label={t("history.frames")}
              value={frames.length}
              hint={t("history.ofCommits", { commits: availability.commits })}
            />
            <StatCard
              label={t("history.filesNow")}
              value={frames[frames.length - 1].node_count}
              tone="secondary"
              hint={frame ? t("history.inFrame", { files: frame.node_count }) : undefined}
            />
            <StatCard
              label={t("history.edgesNow")}
              value={frames[frames.length - 1].edge_count}
              tone="warning"
              hint={t("history.peak", { peak })}
            />
            <StatCard
              label={t("history.dropped")}
              value={history.data!.skipped.length}
              tone={history.data!.skipped.length > 0 ? "danger" : "success"}
              hint={t("history.droppedHint")}
            />
          </div>

          <Section
            title={t("history.framesTitle")}
            subtitle={t("history.framesHint")}
            dense
            action={<ExportButtons repositoryId={repositoryId} what="time-lapse" />}
          >
            <ul className="divide-y divide-line">
              {frames.map((entry) => {
                const active = entry.ordinal === frame?.ordinal;
                return (
                  <li key={entry.ordinal}>
                    <button
                      type="button"
                      onClick={() => setSelected(entry.ordinal)}
                      className={
                        "flex w-full items-center gap-3 px-4 py-2 text-left transition-colors " +
                        (active ? "bg-canvas" : "hover:bg-canvas/60")
                      }
                    >
                      <span className="w-6 shrink-0 font-mono text-[11px] text-muted">{entry.ordinal}</span>
                      <span className="w-16 shrink-0 font-mono text-[11px] text-primary">
                        {entry.commit_sha.slice(0, 7)}
                      </span>
                      <span className="min-w-0 flex-1 truncate text-[12.5px]">{entry.summary}</span>
                      <span className="shrink-0 font-mono text-[11px] text-muted">
                        {entry.node_count} files · {entry.edge_count} edges
                      </span>
                      {entry.truncated ? <Badge tone="warning">{t("history.truncated")}</Badge> : null}
                    </button>
                  </li>
                );
              })}
            </ul>
          </Section>

          {frame ? (
            <div className="grid gap-3 lg:grid-cols-2">
              <Section title={frame.commit_sha.slice(0, 7)} subtitle={frame.summary}>
                <dl className="flex flex-col gap-2">
                  {[
                    [t("history.committed"), when(frame.committed_at)],
                    [t("history.files"), String(frame.node_count)],
                    [t("history.edges"), String(frame.edge_count)],
                    [t("history.cycles"), String(frame.cycle_count)],
                    [t("history.cycleFiles"), String(frame.cycle_members)],
                    [t("history.health"), String(frame.health)],
                  ].map(([label, value]) => (
                    <div
                      key={label}
                      className="flex items-baseline justify-between gap-3 border-b border-line/60 pb-1.5"
                    >
                      <dt className="text-[11.5px] text-muted">{label}</dt>
                      <dd className="font-mono text-[12px]">{value}</dd>
                    </div>
                  ))}
                </dl>
                <div className="mt-3">
                  <p className="mb-1 text-[11px] uppercase tracking-wide text-muted">{t("history.edgeDensity")}</p>
                  <Meter
                    value={peak === 0 ? 0 : frame.edge_count / peak}
                    tone="primary"
                    label={String(frame.edge_count)}
                  />
                </div>
              </Section>

              <Section
                title={t("history.filesInFrame")}
                subtitle={t("history.pathsRecorded", { count: frame.nodes.length })}
                dense
              >
                <ul className="max-h-72 overflow-y-auto px-4 py-2 font-mono text-[11px]">
                  {frame.nodes.map((path) => (
                    <li key={path} className="truncate py-0.5 text-muted">
                      {path}
                    </li>
                  ))}
                </ul>
              </Section>
            </div>
          ) : null}

          {history.data!.skipped.length > 0 ? (
            <Section title={t("history.skippedTitle")} subtitle={t("history.skippedHint")}>
              <ul className="flex flex-col gap-1.5 text-[11.5px]">
                {history.data!.skipped.map((entry) => (
                  <li key={entry.commit_sha} className="rounded border border-danger/40 bg-danger/5 p-2">
                    <span className="font-mono text-[11px] text-primary">
                      {entry.commit_sha.slice(0, 7)}
                    </span>
                    <span className="ml-2 text-muted">{entry.reason}</span>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
        </>
      )}
    </div>
  );
}
