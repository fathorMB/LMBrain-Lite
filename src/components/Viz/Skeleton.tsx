import { type CSSProperties } from "react";

export interface SkeletonProps {
  variant?: "text" | "block" | "circle";
  width?: number | string;
  height?: number | string;
  /** The number of lines, for `text`. The last line is shorter. */
  lines?: number;
  /** With a label the placeholder is a status for assistive technology, for example `Loading the roadmap`. */
  label?: string;
  className?: string;
}

/** A shimmering placeholder for content that loads. With motion off it does not move. */
export function Skeleton({ variant = "text", width, height, lines = 1, label, className }: SkeletonProps) {
  const count = variant === "text" ? Math.max(1, lines) : 1;
  const bones = Array.from({ length: count }, (_, index) => {
    const style: CSSProperties = { width, height };
    if (variant === "text" && count > 1 && index === count - 1 && width === undefined) style.width = "62%";
    return <span key={index} className={`lt-skel lt-skel--${variant}`} style={style} aria-hidden="true" />;
  });
  const classes = ["lt-skel-group", className].filter(Boolean).join(" ");
  if (!label) return <span className={classes}>{bones}</span>;
  return (
    <span className={classes} role="status">
      <span className="lt-viz-sr">{label}</span>
      {bones}
    </span>
  );
}
