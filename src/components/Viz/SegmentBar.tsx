import { formatInteger } from "./format";
import { describeSegments, positiveSegments, type Segment } from "./segments";
import { TooltipRows } from "./Tooltip";
import { useTooltip } from "./tooltipStore";

export interface SegmentBarProps {
  segments: Segment[];
  ariaLabel: string;
  /** Show the label and the value of each segment below the bar. */
  legend?: boolean;
  height?: number;
  format?: (value: number) => string;
  className?: string;
}

function Part({ segment, total, format }: { segment: Segment; total: number; format: (value: number) => string }) {
  const share = total > 0 ? Math.round((segment.value / total) * 100) : 0;
  const tooltip = useTooltip(<TooltipRows title={segment.label} rows={[["Value", format(segment.value)], ["Share", `${share}%`]]} />);
  return <span className="lt-segbar-part" style={{ flexGrow: segment.value, background: segment.color }} {...tooltip} />;
}

/** One bar, divided into parts of a whole. It draws in once; the duration is `--dur`. */
export function SegmentBar({ segments, ariaLabel, legend = false, height = 8, format = formatInteger, className }: SegmentBarProps) {
  const parts = positiveSegments(segments);
  const total = parts.reduce((all, part) => all + part.value, 0);
  return (
    <div className={["lt-segbar", className].filter(Boolean).join(" ")}>
      <div className="lt-segbar-track" style={{ height }} role="img" aria-label={`${ariaLabel}: ${describeSegments(parts, format) || "no data"}`}>
        <div className="lt-segbar-fill">
          {parts.map((part) => (
            <Part key={part.label} segment={part} total={total} format={format} />
          ))}
        </div>
      </div>
      {legend && (
        <ul className="lt-legend" aria-hidden="true">
          {segments.map((segment) => (
            <li key={segment.label}>
              <i style={{ background: segment.color }} />
              {segment.label} <b>{format(segment.value)}</b>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
