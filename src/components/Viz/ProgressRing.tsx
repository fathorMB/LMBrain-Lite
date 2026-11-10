import { useState, type ReactNode } from "react";
import { arc as d3Arc } from "d3-shape";
import { describeSegments, positiveSegments, type Segment } from "./segments";
import { useTooltip } from "./tooltipStore";

export interface ProgressRingProps {
  /** One value between 0 and `total`, or use `segments`. */
  value?: number;
  /**
   * The parts of the ring, in order, for example done / open / blocked. A
   * segment with `tooltip` or `onSelect` is interactive: it gets the app
   * tooltip, and with `onSelect` it is a button that the keyboard reaches.
   */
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
/** The extra width of the hit area of an interactive segment, on each side of the arc. */
const HIT_PAD = 4;

interface Arc extends Segment {
  id: string;
  start: number;
  length: number;
}

interface HitProps {
  arc: Arc;
  centre: number;
  inner: number;
  outer: number;
  onHot: (id: string | null) => void;
}

/** The hit area of one interactive segment: a transparent sector over the arc. */
function RingHit({ arc, centre, inner, outer, onHot }: HitProps) {
  const tooltip = useTooltip(arc.tooltip ?? null);
  const turn = (percent: number) => (percent / 100) * Math.PI * 2;
  const path =
    d3Arc()({ innerRadius: inner, outerRadius: outer, startAngle: turn(arc.start), endAngle: turn(arc.start + arc.length) }) ?? undefined;
  const select = arc.onSelect;
  const name = arc.ariaLabel ?? arc.label;
  return (
    <path
      className={`lt-ring-hit${select ? " lt-ring-hit--button" : ""}`}
      d={path}
      transform={`translate(${centre} ${centre})`}
      role={select ? "button" : "img"}
      aria-label={name}
      tabIndex={0}
      {...tooltip}
      onPointerEnter={(event) => {
        onHot(arc.id);
        tooltip.onPointerEnter?.(event);
      }}
      onPointerLeave={(event) => {
        onHot(null);
        tooltip.onPointerLeave?.(event);
      }}
      onFocus={(event) => {
        onHot(arc.id);
        tooltip.onFocus?.(event);
      }}
      onBlur={(event) => {
        onHot(null);
        tooltip.onBlur?.(event);
      }}
      onClick={select}
      onKeyDown={(event) => {
        tooltip.onKeyDown?.(event);
        if (select && (event.key === "Enter" || event.key === " ")) {
          event.preventDefault();
          select();
        }
      }}
    />
  );
}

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
  const [hot, setHot] = useState<string | null>(null);
  const parts = positiveSegments(segments ?? [{ label: "value", value: value ?? 0, color }]);
  const sum = parts.reduce((all, part) => all + part.value, 0);
  const full = Math.max(total ?? (segments ? sum : 1), sum, Number.EPSILON);
  const radius = (size - thickness) / 2;
  const centre = size / 2;
  const gap = parts.length > 1 ? GAP : 0;

  const shares = parts.map((part) => (part.value / full) * 100);
  const arcs: Arc[] = parts.map((part, index) => ({
    ...part,
    id: part.key ?? part.label,
    start: shares.slice(0, index).reduce((all, share) => all + share, 0),
    length: Math.max((shares[index] ?? 0) - gap, 0.5),
  }));
  const interactive = arcs.some((arc) => arc.tooltip !== undefined || arc.onSelect !== undefined);
  // An interactive ring is a group: each segment has its own name, so the group keeps `ariaLabel` as given.
  const label = segments && !interactive ? `${ariaLabel}: ${describeSegments(parts)}` : ariaLabel;
  const inner = Math.max(radius - thickness / 2 - HIT_PAD, 0);
  const outer = radius + thickness / 2 + HIT_PAD;

  return (
    <span
      className={["lt-ring", interactive ? "lt-ring--interactive" : "", hot ? "lt-ring--hot" : "", className].filter(Boolean).join(" ")}
      style={{ width: size, height: size }}
      role={interactive ? "group" : "img"}
      aria-label={label}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
        <circle className="lt-ring-track" cx={centre} cy={centre} r={radius} strokeWidth={thickness} />
        {arcs.map((arc) => (
          <circle
            key={arc.id}
            className={`lt-ring-arc${hot === arc.id ? " lt-ring-arc--hot" : ""}`}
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
      {interactive && (
        <svg className="lt-ring-hits" width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
          {arcs.map((arc) => (
            <RingHit key={arc.id} arc={arc} centre={centre} inner={inner} outer={outer} onHot={setHot} />
          ))}
        </svg>
      )}
    </span>
  );
}
