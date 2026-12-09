import { Component, type ReactNode } from "react";
import { AlertTriangle, Bot, Info } from "lucide-react";
import { backendAvailable } from "./api";
import { useI18n } from "./i18n";
import { useApp } from "./store";

export type Tone = "primary" | "secondary" | "success" | "warning" | "danger";

const TONE_TEXT: Record<Tone, string> = {
  primary: "text-primary",
  secondary: "text-secondary",
  success: "text-success",
  warning: "text-warning",
  danger: "text-danger",
};

const TONE_BAR: Record<Tone, string> = {
  primary: "bg-primary",
  secondary: "bg-secondary",
  success: "bg-success",
  warning: "bg-warning",
  danger: "bg-danger",
};

/** One number with the context a reader needs to trust it. */
export function StatCard(props: {
  label: string;
  value: ReactNode;
  hint?: ReactNode;
  tone?: Tone;
  icon?: ReactNode;
  footnote?: ReactNode;
}) {
  const tone = props.tone ?? "primary";
  return (
    <div className="stat-tile">
      <div className="flex items-center justify-between gap-2">
        <span className="eyebrow">{props.label}</span>
        <span className={"flex items-center gap-1 text-xs " + TONE_TEXT[tone]}>
          {props.icon}
          <span className={"h-1.5 w-1.5 rounded-full " + TONE_BAR[tone]} />
        </span>
      </div>
      <span className="mt-2 font-mono text-[22px] font-semibold leading-none tracking-tight tabular-nums text-ink">
        {props.value}
      </span>
      {props.hint ? <span className="mt-1.5 truncate text-[11.5px] text-muted">{props.hint}</span> : null}
      {props.footnote}
    </div>
  );
}

/** One number with a label, for dense summary strips inside a panel. */
export function Metric(props: { label: string; value: ReactNode; tone?: Tone; hint?: ReactNode }) {
  return (
    <div className="min-w-0">
      <p className="text-[10.5px] leading-tight text-muted">{props.label}</p>
      <p
        className={
          "mt-1 font-mono text-[17px] font-semibold leading-none tabular-nums " +
          (props.tone ? TONE_TEXT[props.tone] : "text-ink")
        }
      >
        {props.value}
      </p>
      {props.hint ? <p className="mt-1 truncate text-[10.5px] text-muted">{props.hint}</p> : null}
    </div>
  );
}

export function Section(props: {
  title: string;
  subtitle?: string;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
  dense?: boolean;
  footer?: ReactNode;
  /** Keeps the section header visible while its content scrolls past. */
  stickyHeader?: boolean;
}) {
  return (
    <section className={"panel flex min-w-0 flex-col " + (props.className ?? "")}>
      <header
        className={
          "section-head " + (props.stickyHeader ? "sticky top-0 z-20 rounded-t-[8px] bg-card" : "")
        }
      >
        <div className="min-w-0">
          <h2 className="truncate text-[13px] font-semibold text-ink">{props.title}</h2>
          {props.subtitle ? <p className="truncate text-[11.5px] text-muted">{props.subtitle}</p> : null}
        </div>
        {props.action ? <div className="flex shrink-0 items-center gap-1.5">{props.action}</div> : null}
      </header>
      <div className={props.dense ? "flex-1 p-0" : "flex-1 p-4"}>{props.children}</div>
      {props.footer ? <footer className="border-t border-line px-4 py-2 text-[11.5px] text-muted">{props.footer}</footer> : null}
    </section>
  );
}

export function Tabs<T extends string>(props: {
  tabs: { id: T; label: string; hint?: ReactNode }[];
  value: T;
  onChange: (id: T) => void;
  className?: string;
}) {
  return (
    <div role="tablist" className={"segmented " + (props.className ?? "")}>
      {props.tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          aria-selected={tab.id === props.value}
          className={"segmented-item " + (tab.id === props.value ? "segmented-item-active" : "")}
          onClick={() => props.onChange(tab.id)}
        >
          {tab.label}
          {tab.hint === undefined ? null : <span className="ml-1.5 text-muted">{tab.hint}</span>}
        </button>
      ))}
    </div>
  );
}

/** Horizontal proportion bar, used where a value has a ceiling. */
export function Meter(props: { value: number; tone?: Tone; label?: string }) {
  const pct = Math.max(0, Math.min(1, props.value)) * 100;
  return (
    <div className="flex items-center gap-2">
      <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-line">
        <div
          className={"h-full rounded-full transition-[width] duration-500 ease-smooth " + TONE_BAR[props.tone ?? "primary"]}
          style={{ width: pct.toFixed(1) + "%" }}
        />
      </div>
      {props.label ? <span className="w-10 text-right font-mono text-[11px] text-muted">{props.label}</span> : null}
    </div>
  );
}

/** Label and value on one line: dense, scannable, no vertical scroll. */
export function KeyValue(props: { rows: { label: string; value: ReactNode }[]; columns?: 1 | 2 }) {
  return (
    <dl className={"grid gap-x-6 gap-y-2 " + (props.columns === 2 ? "sm:grid-cols-2" : "")}>
      {props.rows.map((row) => (
        <div key={row.label} className="flex items-baseline justify-between gap-3 border-b border-line/60 pb-1.5">
          <dt className="text-[11.5px] text-muted">{row.label}</dt>
          <dd className="min-w-0 truncate text-right font-mono text-[12px] text-ink">{row.value}</dd>
        </div>
      ))}
    </dl>
  );
}

export function IconButton(props: {
  label: string;
  onClick: () => void;
  children: ReactNode;
  active?: boolean;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      title={props.label}
      aria-label={props.label}
      aria-pressed={props.active}
      disabled={props.disabled}
      onClick={props.onClick}
      className={
        "btn-ghost h-8 w-8 " + (props.active ? "bg-card text-ink" : "") + (props.disabled ? " opacity-50" : "")
      }
    >
      {props.children}
    </button>
  );
}

/**
 * A source reference that opens Explorer, at the named line when one is known.
 * Every screen uses this so evidence navigation behaves the same everywhere.
 */
export function SourceLink(props: {
  path: string;
  line?: number | null;
  label?: string;
  className?: string;
}) {
  const selectFile = useApp((state) => state.selectFile);
  const setView = useApp((state) => state.setView);
  const line = props.line && props.line > 0 ? props.line : null;
  return (
    <button
      type="button"
      className={
        "min-w-0 truncate text-left font-mono text-[10.5px] text-muted transition-colors hover:text-primary " +
        (props.className ?? "")
      }
      title={line ? props.path + ":" + line : props.path}
      onClick={() => {
        selectFile(props.path, line);
        setView("explorer");
      }}
    >
      {props.label ?? props.path}
      {line ? ":" + line : ""}
    </button>
  );
}

/** Categorical confidence with a text label, so colour is never the only signal. */
export function ConfidenceBadge(props: { value: string }) {
  const tone =
    props.value === "DIRECT" || props.value === "PARSED" || props.value === "OBSERVED"
      ? "resolved"
      : props.value === "INFERRED"
        ? "warning"
        : "external";
  return <Badge tone={tone}>{props.value}</Badge>;
}

/** Hands a prepared question and its module context to the assistant. */
export function AskAssistant(props: { question: string; kind?: string; subject?: string | null }) {
  const { t } = useI18n();
  const askAssistant = useApp((state) => state.askAssistant);
  return (
    <button
      type="button"
      className="btn h-7 gap-1 px-2 text-[10.5px]"
      title={t("assistant.askFromHere")}
      onClick={() => askAssistant(props.question, props.kind ?? null, props.subject ?? null)}
    >
      <Bot className="h-3 w-3" /> {t("assistant.ask")}
    </button>
  );
}

export function Empty(props: { title: string; message: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed border-line bg-card/60 px-6 py-12 text-center">
      <Info className="h-5 w-5 text-muted" />
      <h2 className="text-[13px] font-semibold text-ink">{props.title}</h2>
      <p className="max-w-lg text-[11.5px] leading-relaxed text-muted">{props.message}</p>
      {props.action}
    </div>
  );
}

export function ErrorBox(props: { message: string; title?: string }) {
  const { t } = useI18n();
  return (
    <div className="flex items-start gap-3 rounded-lg border border-danger/40 bg-danger/10 px-4 py-3 text-sm text-ink">
      <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-danger" />
      <div className="min-w-0">
        <p className="font-medium">{props.title ?? t("common.requestFailed")}</p>
        <p className="text-[11.5px] text-muted">{props.message}</p>
      </div>
    </div>
  );
}

export function BackendNotice() {
  const { t } = useI18n();
  if (backendAvailable) return null;
  return (
    <div className="mb-4 flex items-start gap-3 rounded-lg border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
      <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-warning" />
      <div>
        <p className="font-medium text-ink">{t("backend.notConnected")}</p>
        <p className="text-[11.5px] text-ink/85">{t("backend.hint")}</p>
      </div>
    </div>
  );
}

/**
 * Keeps a rendering mistake inside one screen: the navigation and the repository
 * selector stay usable, and switching to another screen clears the message.
 */
export class ViewBoundary extends Component<{ children: ReactNode; view: string }, { error: Error | null }> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidUpdate(previous: { view: string }) {
    if (previous.view !== this.props.view && this.state.error) {
      this.setState({ error: null });
    }
  }

  render() {
    if (this.state.error) {
      return (
        <BoundaryError
          message={
            this.state.error.message +
            " Switch to another screen and come back, or reindex the repository."
          }
        />
      );
    }
    return this.props.children;
  }
}

function BoundaryError({ message }: { message: string }) {
  const { t } = useI18n();
  return <ErrorBox title={t("boundary.title")} message={message} />;
}

export function Badge(props: { children: ReactNode; tone?: string }) {
  const map: Record<string, string> = {
    resolved: "border-success/40 text-success",
    completed: "border-success/40 text-success",
    partially_resolved: "border-warning/40 text-warning",
    unresolved: "border-danger/40 text-danger",
    external: "border-line text-muted",
    ambiguous: "border-secondary/40 text-secondary",
    error: "border-danger/40 text-danger",
    warning: "border-warning/40 text-warning",
    info: "border-primary/40 text-primary",
  };
  return (
    <span
      className={
        "inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10.5px] leading-4 " +
        (map[props.tone ?? ""] ?? "border-line text-muted")
      }
    >
      {props.children}
    </span>
  );
}

export function Spinner(props: { label?: string }) {
  const { t } = useI18n();
  return (
    <div className="flex items-center gap-2 text-[11.5px] text-muted">
      <span className="h-3 w-3 animate-spin rounded-full border-2 border-line border-t-primary" />
      {props.label ?? t("common.loading")}
    </div>
  );
}