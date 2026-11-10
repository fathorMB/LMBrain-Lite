import { type ReactNode } from "react";

export interface EmptyStateProps {
  /** An illustration or an icon above the title. It is decoration. */
  illustration?: ReactNode;
  title: string;
  /** How the state gets filled, usually "Ask the lead to…". */
  hint?: ReactNode;
  /** An optional control, for example a button. */
  action?: ReactNode;
  /** Less padding, for the inside of a card or a chart. */
  compact?: boolean;
  className?: string;
}

/** What a page or a chart shows when it has no data: what is missing and how to get it. */
export function EmptyState({ illustration, title, hint, action, compact = false, className }: EmptyStateProps) {
  return (
    <div className={["lt-emptystate", compact ? "lt-emptystate--compact" : "", className].filter(Boolean).join(" ")}>
      {illustration !== undefined && (
        <div className="lt-emptystate-art" aria-hidden="true">
          {illustration}
        </div>
      )}
      <div className="lt-emptystate-title">{title}</div>
      {hint !== undefined && <p className="lt-emptystate-hint">{hint}</p>}
      {action !== undefined && <div className="lt-emptystate-action">{action}</div>}
    </div>
  );
}
