import type { ReactNode } from "react";
import { ConfidenceBadge, KeyValue, Section, SourceLink } from "./components";

/** One identity/attribute row of an inspected entity. */
export interface InspectorField {
  label: string;
  value: ReactNode;
}

/** One related entity: a file, symbol, test, commit or finding. */
export interface InspectorEvidence {
  label: string;
  /** When set, the entry navigates to this indexed path (and line). */
  path?: string | null;
  line?: number | null;
  /** Categorical confidence, shown as text next to the entry. */
  classification?: string | null;
  /** Why the entry is related, shown as a muted second line. */
  detail?: string | null;
}

/** A named relationship list (dependencies, dependents, tests, commits...). */
export interface InspectorGroup {
  label: string;
  entries: InspectorEvidence[];
}

/**
 * The universal inspector frame: identity, classification, attributes,
 * relationships and actions for any entity kind. Screens supply their own
 * source-specific children (code context, payloads, tables) and every path is
 * navigable through SourceLink.
 */
export function Inspector(props: {
  title: string;
  subtitle?: string;
  /** Entity kind, e.g. `file`, `symbol`, `rule`, `endpoint`, `commit`. */
  kind?: string;
  /** Categorical confidence of the whole record. */
  classification?: string;
  fields?: InspectorField[];
  groups?: InspectorGroup[];
  actions?: ReactNode;
  empty?: string;
  children?: ReactNode;
}) {
  const hasBody =
    (props.fields?.length ?? 0) > 0 ||
    (props.groups?.some((group) => group.entries.length > 0) ?? false) ||
    props.children !== undefined;
  return (
    <Section title={props.title} subtitle={props.subtitle} dense action={props.actions}>
      <div className="flex flex-col gap-3 p-3">
        {props.kind || props.classification ? (
          <div className="flex flex-wrap items-center gap-1.5">
            {props.kind ? <span className="chip">{props.kind}</span> : null}
            {props.classification ? (
              <ConfidenceBadge value={props.classification} />
            ) : null}
          </div>
        ) : null}

        {props.fields && props.fields.length > 0 ? (
          <KeyValue columns={1} rows={props.fields} />
        ) : null}

        {props.groups?.map((group) => (
          <div key={group.label}>
            <p className="overline mb-1">{group.label}</p>
            {group.entries.length === 0 ? (
              <p className="text-[10px] text-muted">–</p>
            ) : (
              <ul className="flex max-h-28 flex-col gap-0.5 overflow-y-auto font-mono text-[10px] text-muted">
                {group.entries.map((entry, index) => (
                  <li
                    key={(entry.path ?? entry.label) + index}
                    className="flex min-w-0 flex-col gap-0.5"
                  >
                    <span className="flex min-w-0 items-center gap-1.5">
                      {entry.path ? (
                        <SourceLink
                          path={entry.path}
                          line={entry.line}
                          label={entry.label}
                          className="text-[10px]"
                        />
                      ) : (
                        <span className="truncate text-[10px]" title={entry.label}>
                          {entry.label}
                        </span>
                      )}
                      {entry.classification ? (
                        <ConfidenceBadge value={entry.classification} />
                      ) : null}
                    </span>
                    {entry.detail ? (
                      <span className="truncate text-[9px] text-muted/70" title={entry.detail}>
                        {entry.detail}
                      </span>
                    ) : null}
                  </li>
                ))}
              </ul>
            )}
          </div>
        ))}

        {props.children}

        {!hasBody ? (
          <p className="text-[11px] leading-snug text-muted">{props.empty ?? ""}</p>
        ) : null}
      </div>
    </Section>
  );
}
