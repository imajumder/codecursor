import { Component, type ReactNode } from "react";
import { AlertTriangle, Info } from "lucide-react";
import { BACKEND_HINT, backendAvailable } from "./api";

export function StatCard(props: {
  label: string;
  value: ReactNode;
  hint?: string;
  tone?: "primary" | "secondary" | "success" | "warning" | "danger";
}) {
  const tone = props.tone ?? "primary";
  const colors: Record<string, string> = {
    primary: "text-primary",
    secondary: "text-secondary",
    success: "text-success",
    warning: "text-warning",
    danger: "text-danger",
  };
  return (
    <div className="panel-pad flex flex-col gap-1">
      <span className="text-xs uppercase tracking-wide text-muted">{props.label}</span>
      <span className={"text-2xl font-semibold " + colors[tone]}>{props.value}</span>
      {props.hint ? <span className="text-xs text-muted">{props.hint}</span> : null}
    </div>
  );
}

export function Section(props: {
  title: string;
  subtitle?: string;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={"panel flex flex-col " + (props.className ?? "")}>
      <header className="flex items-center justify-between gap-3 border-b border-line px-4 py-3">
        <div>
          <h2 className="text-sm font-semibold text-ink">{props.title}</h2>
          {props.subtitle ? <p className="text-xs text-muted">{props.subtitle}</p> : null}
        </div>
        {props.action}
      </header>
      <div className="p-4">{props.children}</div>
    </section>
  );
}

export function Empty(props: { title: string; message: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-line bg-card/40 px-6 py-12 text-center">
      <Info className="h-6 w-6 text-muted" />
      <h3 className="text-sm font-semibold text-ink">{props.title}</h3>
      <p className="max-w-lg text-xs leading-relaxed text-muted">{props.message}</p>
      {props.action}
    </div>
  );
}

export function ErrorBox(props: { message: string; title?: string }) {
  return (
    <div className="flex items-start gap-3 rounded-xl border border-danger/40 bg-danger/10 px-4 py-3 text-sm text-ink">
      <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-danger" />
      <div>
        <p className="font-medium">{props.title ?? "Request failed"}</p>
        <p className="text-xs text-muted">{props.message}</p>
      </div>
    </div>
  );
}

export function BackendNotice() {
  if (backendAvailable) return null;
  return (
    <div className="mb-4 flex items-start gap-3 rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
      <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-warning" />
      <div>
        <p className="font-medium text-ink">Backend not connected</p>
        <p className="text-xs text-muted">{BACKEND_HINT}</p>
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
        <ErrorBox
          title="This screen could not be drawn"
          message={this.state.error.message + " Switch to another screen and come back, or reindex the repository."}
        />
      );
    }
    return this.props.children;
  }
}

export function Badge(props: { children: ReactNode; tone?: string }) {
  const map: Record<string, string> = {
    resolved: "border-success/40 text-success",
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
        "inline-flex items-center rounded-md border px-1.5 py-0.5 text-[11px] " +
        (map[props.tone ?? ""] ?? "border-line text-muted")
      }
    >
      {props.children}
    </span>
  );
}

export function Spinner(props: { label?: string }) {
  return (
    <div className="flex items-center gap-2 text-xs text-muted">
      <span className="h-3 w-3 animate-spin rounded-full border-2 border-line border-t-primary" />
      {props.label ?? "Loading"}
    </div>
  );
}
