import { scaleLinear } from "d3-scale";
import { area as d3Area, curveMonotoneX, line as d3Line } from "d3-shape";

export interface SparklineProps {
  data: number[];
  width?: number;
  height?: number;
  /** A CSS colour. Default: the accent. */
  color?: string;
  /** Fill the area below the line. */
  area?: boolean;
  /** With a label the chart is an image for assistive technology; without one it is decoration. */
  ariaLabel?: string;
  className?: string;
}

const PAD = 3;

/** A small line of a trend, without axes. It draws in once; the duration is `--dur`. */
export function Sparkline({
  data,
  width = 120,
  height = 32,
  color = "var(--cyan)",
  area = true,
  ariaLabel,
  className,
}: SparklineProps) {
  const values = data.filter((value) => Number.isFinite(value));
  const a11y = ariaLabel ? ({ role: "img", "aria-label": ariaLabel } as const) : ({ "aria-hidden": true } as const);
  const classes = ["lt-spark", className].filter(Boolean).join(" ");
  if (values.length < 2) {
    return <svg className={classes} width={width} height={height} viewBox={`0 0 ${width} ${height}`} {...a11y} />;
  }

  const min = Math.min(...values);
  const max = Math.max(...values);
  const x = scaleLinear([0, values.length - 1], [PAD, width - PAD]);
  // A flat series is drawn in the middle, not on the baseline.
  const y = scaleLinear(min === max ? [min - 1, max + 1] : [min, max], [height - PAD, PAD]);
  const line = d3Line<number>()
    .x((_, index) => x(index))
    .y((value) => y(value))
    .curve(curveMonotoneX);
  const fill = d3Area<number>()
    .x((_, index) => x(index))
    .y0(height)
    .y1((value) => y(value))
    .curve(curveMonotoneX);
  const last = values.length - 1;

  return (
    <svg className={classes} width={width} height={height} viewBox={`0 0 ${width} ${height}`} {...a11y}>
      {area && <path className="lt-spark-area" d={fill(values) ?? undefined} fill={color} />}
      <path className="lt-spark-line" d={line(values) ?? undefined} stroke={color} pathLength={1} />
      <circle className="lt-spark-dot" cx={x(last)} cy={y(values[last] ?? 0)} r={2.5} fill={color} />
    </svg>
  );
}
