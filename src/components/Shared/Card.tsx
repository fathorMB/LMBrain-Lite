import type { CSSProperties, ReactNode } from "react";

interface CardProps {
  children: ReactNode;
  className?: string;
  style?: CSSProperties;
  accent?: boolean;
  active?: boolean;
  dashed?: boolean;
  flat?: boolean;
  /** Skip the hover trace, e.g. for cards that host their own canvas. */
  noTrace?: boolean;
  onClick?: () => void;
  role?: string;
}

/** Glass panel with a cyan line that draws its border on hover. */
export function Card({ children, className, style, accent, active, dashed, flat, noTrace, onClick, role }: CardProps) {
  const classes = [
    "lt-card",
    accent ? "lt-card--accent" : "",
    active ? "lt-card--active" : "",
    dashed ? "lt-card--dashed" : "",
    flat ? "lt-card--flat" : "",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");
  const interactive = Boolean(onClick);
  return (
    <div
      className={classes}
      style={style}
      onClick={onClick}
      role={role ?? (interactive ? "button" : undefined)}
      tabIndex={interactive ? 0 : undefined}
      onKeyDown={
        interactive
          ? (e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                onClick?.();
              }
            }
          : undefined
      }
    >
      {!noTrace && (
        <svg className="lt-trace" aria-hidden="true">
          <rect x="0.75" y="0.75" width="100%" height="100%" rx="14" pathLength={1} />
        </svg>
      )}
      {children}
    </div>
  );
}

export function Eyebrow({ children, style }: { children: ReactNode; style?: CSSProperties }) {
  return (
    <div className="lt-eyebrow" style={style}>
      {children}
    </div>
  );
}

export function Pill({ kind, children }: { kind: string; children: ReactNode }) {
  return <span className={`lt-pill lt-pill--${kind}`}>{children}</span>;
}

export function ProgressBar({ value, good, thin }: { value: number; good?: boolean; thin?: boolean }) {
  const pct = Math.max(0, Math.min(100, Math.round(value * 100)));
  return (
    <div className={`lt-bar${thin ? " lt-bar--thin" : ""}`} role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
      <i className={good ? "good" : undefined} style={{ width: `${pct}%` }} />
    </div>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className="lt-empty">{children}</div>;
}
