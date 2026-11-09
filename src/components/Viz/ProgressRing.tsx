import { type ReactNode } from "react";
import { describeSegments, positiveSegments, type Segment } from "./segments";

export interface ProgressRingProps {
  /** One value between 0 and `total`, or use `segments`. */
  value?: number;
  /** The parts of the ring, in order, for example done / open / blocked. */
  segments?: Segment[];
  /** The full ring. Default: 1 for `value`, the sum for `segments`. */
  total?: number;
  size?: number;
  thickness?: number;
  /** The colour for `value`. */
  color?: string;
  /** The content of the centre, for example a percentage. */
  children?: ReactNode;
  ariaLabel: string;
  className?: string;
}

/** The gap between two segments, in percent of the ring. */
const GAP = 1.2;

/** A ring of progress. It can show segments. It draws in once; the duration is `--dur`. */
export function ProgressRing({
  value,
  segments,
  total,
  size = 64,
  thickness = 7,
  color = "var(--cyan)",
  children,
  ariaLabel,
  className,
}: ProgressRingProps) {
  const parts = positiveSegments(segments ?? [{ label: "value", value: value ?? 0, color }]);
  const sum = parts.reduce((all, part) => all + part.value, 0);
  const full = Math.max(total ?? (segments ? sum : 1), sum, Number.EPSILON);
  const radius = (size - thickness) / 2;
  const centre = size / 2;
  const gap = parts.length > 1 ? GAP : 0;

  const shares = parts.map((part) => (part.value / full) * 100);
  const arcs = parts.map((part, index) => ({
    ...part,
    start: shares.slice(0, index).reduce((all, share) => all + share, 0),
    length: Math.max((shares[index] ?? 0) - gap, 0.5),
  }));
  const label = segments ? `${ariaLabel}: ${describeSegments(parts)}` : ariaLabel;

  return (
    <span
      className={["lt-ring", className].filter(Boolean).join(" ")}
      style={{ width: size, height: size }}
      role="img"
      aria-label={label}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
        <circle className="lt-ring-track" cx={centre} cy={centre} r={radius} strokeWidth={thickness} />
        {arcs.map((arc) => (
          <circle
            key={arc.label}
            className="lt-ring-arc"
            cx={centre}
            cy={centre}
            r={radius}
            strokeWidth={thickness}
            stroke={arc.color}
            pathLength={100}
            strokeDasharray={`${arc.length} ${100 - arc.length}`}
            strokeDashoffset={-arc.start}
            transform={`rotate(-90 ${centre} ${centre})`}
          />
        ))}
      </svg>
      {children !== undefined && <span className="lt-ring-centre" aria-hidden="true">{children}</span>}
    </span>
  );
}
