import { useId, type ReactNode } from "react";
import { EmptyState } from "./EmptyState";
import { Skeleton } from "./Skeleton";
import { useElementSize, type ElementSize } from "./useElementSize";

export interface ChartFrameProps {
  title: string;
  subtitle?: ReactNode;
  /** The legend of the chart, usually a `Legend`. */
  legend?: ReactNode;
  /** Controls at the right of the header, for example a `ChipFilter`. */
  actions?: ReactNode;
  /** What the chart shows, for assistive technology. */
  ariaLabel: string;
  loading?: boolean;
  /** True when there is no data: the frame shows the empty state, not the chart. */
  empty?: boolean;
  emptyTitle?: string;
  emptyHint?: ReactNode;
  /** The height of the chart area. */
  height?: number | string;
  /** The chart. A function gets the size of the chart area in pixels. */
  children?: ReactNode | ((size: ElementSize) => ReactNode);
  className?: string;
}

/** The frame of each chart: title, subtitle, legend, the loading and empty states, and the size for the chart. */
export function ChartFrame({
  title,
  subtitle,
  legend,
  actions,
  ariaLabel,
  loading = false,
  empty = false,
  emptyTitle = "No data yet",
  emptyHint,
  height = 220,
  children,
  className,
}: ChartFrameProps) {
  const titleId = useId();
  const [ref, size] = useElementSize<HTMLDivElement>();

  let body: ReactNode;
  if (loading) {
    body = <Skeleton variant="block" height="100%" label={`Loading: ${title}`} />;
  } else if (empty) {
    body = <EmptyState compact title={emptyTitle} hint={emptyHint} />;
  } else if (typeof children === "function") {
    // No chart before the first measurement: a chart of 0 × 0 has no meaning.
    body = size.width > 0 && size.height > 0 ? children(size) : null;
  } else {
    body = children;
  }

  return (
    <figure className={["lt-chart", className].filter(Boolean).join(" ")} aria-labelledby={titleId} aria-busy={loading || undefined}>
      <figcaption className="lt-chart-head">
        <div className="lt-chart-titles">
          <div className="lt-chart-title" id={titleId}>
            {title}
          </div>
          {subtitle !== undefined && <div className="lt-chart-sub">{subtitle}</div>}
        </div>
        {legend !== undefined && <div className="lt-chart-legend">{legend}</div>}
        {actions !== undefined && <div className="lt-chart-actions">{actions}</div>}
      </figcaption>
      <div ref={ref} className="lt-chart-body" style={{ height }} role="group" aria-label={ariaLabel}>
        {body}
      </div>
    </figure>
  );
}

export interface LegendItem {
  label: string;
  color: string;
}

/** The legend of a chart: a colour mark and the name of each series. */
export function Legend({ items }: { items: LegendItem[] }) {
  return (
    <ul className="lt-legend">
      {items.map((item) => (
        <li key={item.label}>
          <i style={{ background: item.color }} />
          {item.label}
        </li>
      ))}
    </ul>
  );
}
