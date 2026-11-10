import { useState, type KeyboardEvent, type PointerEvent } from "react";
import { interpolateRgb } from "d3-interpolate";
import { scaleLinear } from "d3-scale";
import { area as d3Area, curveMonotoneX, stack as d3Stack } from "d3-shape";
import type { ActorStat, MilestoneLeadTime } from "../../types";
import {
  ProgressRing,
  TooltipRows,
  actorColor,
  hideTooltip,
  showTooltip,
  showTooltipFor,
  useElementSize,
  useTooltip,
  type Segment,
} from "../Viz";
import { KINDS, KIND_LABEL, actorSwatch, ageHeat, ageShare, dayLabel, type AgeItem, type DayPoint, type HeatCell, type Kind } from "./model";

const KIND_COLOR: Record<Kind, string> = { lead: actorColor("lead"), sub: actorColor("sub"), operator: actorColor("operator"), other: "var(--dim)" };

function dayRows(point: DayPoint): Array<[string, string]> {
  return KINDS.filter((kind) => point[kind] > 0).map((kind) => [KIND_LABEL[kind], String(point[kind])]);
}

// ─── Activity: stacked area by actor ─────────────────────────────

const AREA_HEIGHT = 200;
const AREA_PAD = { top: 10, right: 12, bottom: 24, left: 30 };

export interface ActivityAreaProps {
  points: DayPoint[];
  /** The pinned day: the cursor stays there. */
  selected: string | null;
  onSelect: (day: string | null) => void;
}

/**
 * Log entries per day as a stacked area by actor kind. The cursor follows
 * the pointer and shows the day; the arrow keys move it, Enter pins the day.
 */
export function ActivityArea({ points, selected, onSelect }: ActivityAreaProps) {
  const [ref, size] = useElementSize<HTMLDivElement>();
  const [cursor, setCursor] = useState<number | null>(null);
  const width = Math.max(size.width, 280);
  const innerW = width - AREA_PAD.left - AREA_PAD.right;
  const innerH = AREA_HEIGHT - AREA_PAD.top - AREA_PAD.bottom;
  const max = Math.max(1, ...points.map((point) => point.total));
  const x = scaleLinear([0, Math.max(points.length - 1, 1)], [AREA_PAD.left, AREA_PAD.left + innerW]);
  const y = scaleLinear([0, max], [AREA_PAD.top + innerH, AREA_PAD.top]).nice();
  const layers = d3Stack<DayPoint, Kind>().keys([...KINDS])(points);
  const shape = d3Area<[number, number] & { data: DayPoint }>()
    .x((_, index) => x(index))
    .y0((value) => y(value[0]))
    .y1((value) => y(value[1]))
    .curve(curveMonotoneX);
  const pinned = selected ? points.findIndex((point) => point.day === selected) : -1;
  const active = cursor ?? (pinned >= 0 ? pinned : null);
  const total = points.reduce((all, point) => all + point.total, 0);
  const busiest = points.reduce<DayPoint | null>((best, point) => (!best || point.total > best.total ? point : best), null);
  const summary = points.length
    ? `${total} log entries from ${dayLabel(points[0]!.day)} to ${dayLabel(points[points.length - 1]!.day)}${busiest && busiest.total > 0 ? `, busiest ${dayLabel(busiest.day)} with ${busiest.total}` : ""}`
    : "No days";
  const indexAt = (clientX: number, element: Element) => {
    const box = element.getBoundingClientRect();
    const share = (clientX - box.left - AREA_PAD.left) / innerW;
    return Math.max(0, Math.min(points.length - 1, Math.round(share * (points.length - 1))));
  };
  const tip = (point: DayPoint) => <TooltipRows title={`${dayLabel(point.day)} · ${point.total} ${point.total === 1 ? "entry" : "entries"}`} rows={dayRows(point)} />;

  const onMove = (event: PointerEvent<HTMLDivElement>) => {
    if (points.length === 0) return;
    const index = indexAt(event.clientX, event.currentTarget);
    setCursor(index);
    showTooltip(tip(points[index]!), event.clientX, event.clientY, "insights-area");
  };
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (points.length === 0) return;
    const from = active ?? points.length - 1;
    const moves: Record<string, number> = { ArrowLeft: from - 1, ArrowRight: from + 1, Home: 0, End: points.length - 1 };
    if (event.key in moves) {
      event.preventDefault();
      const index = Math.max(0, Math.min(points.length - 1, moves[event.key]!));
      setCursor(index);
      showTooltipFor(tip(points[index]!), event.currentTarget, "insights-area");
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      const point = points[from];
      if (point) onSelect(point.day === selected ? null : point.day);
    } else if (event.key === "Escape") {
      hideTooltip("insights-area");
    }
  };
  const activePoint = active !== null ? points[active] : undefined;

  return (
    <div
      ref={ref}
      className="lt-ins-area"
      role="slider"
      tabIndex={0}
      aria-label={`Activity by day. ${summary}`}
      aria-valuemin={0}
      aria-valuemax={Math.max(points.length - 1, 0)}
      aria-valuenow={active ?? points.length - 1}
      aria-valuetext={activePoint ? `${dayLabel(activePoint.day)}: ${activePoint.total} entries` : summary}
      onPointerMove={onMove}
      onPointerLeave={() => {
        setCursor(null);
        hideTooltip("insights-area");
      }}
      onClick={(event) => {
        if (points.length === 0) return;
        const point = points[indexAt(event.clientX, event.currentTarget)];
        if (point) onSelect(point.day === selected ? null : point.day);
      }}
      onKeyDown={onKey}
      onBlur={() => {
        setCursor(null);
        hideTooltip("insights-area");
      }}
    >
      <svg width={width} height={AREA_HEIGHT} aria-hidden="true">
        {y.ticks(4).map((tick) => (
          <g key={tick}>
            <line className="lt-ins-gridline" x1={AREA_PAD.left} x2={AREA_PAD.left + innerW} y1={y(tick)} y2={y(tick)} />
            <text className="lt-ins-tick" x={AREA_PAD.left - 6} y={y(tick) + 3} textAnchor="end">
              {tick}
            </text>
          </g>
        ))}
        <g className="lt-ins-layers">
          {layers.map((layer) => (
            <path key={layer.key} className="lt-ins-layer" d={shape(layer as never) ?? undefined} fill={KIND_COLOR[layer.key]} />
          ))}
        </g>
        {points.length > 0 && (
          <>
            <text className="lt-ins-tick" x={AREA_PAD.left} y={AREA_HEIGHT - 6}>
              {dayLabel(points[0]!.day)}
            </text>
            <text className="lt-ins-tick" x={AREA_PAD.left + innerW} y={AREA_HEIGHT - 6} textAnchor="end">
              {dayLabel(points[points.length - 1]!.day)}
            </text>
          </>
        )}
        {pinned >= 0 && <line className="lt-ins-pin" x1={x(pinned)} x2={x(pinned)} y1={AREA_PAD.top} y2={AREA_PAD.top + innerH} />}
        {active !== null && active !== pinned && <line className="lt-ins-cursor" x1={x(active)} x2={x(active)} y1={AREA_PAD.top} y2={AREA_PAD.top + innerH} />}
      </svg>
    </div>
  );
}

export function KindLegend() {
  return (
    <ul className="lt-legend" aria-hidden="true">
      {KINDS.map((kind) => (
        <li key={kind}>
          <i style={{ background: KIND_COLOR[kind] }} />
          {KIND_LABEL[kind]}
        </li>
      ))}
    </ul>
  );
}

// ─── Cadence: calendar heatmap ───────────────────────────────────

const CELL = 13;
const GAP = 3;
const WEEKDAYS = ["Mon", "", "Wed", "", "Fri", "", ""];
/** The cyan ramp of the heatmap, from the empty cell to the busiest day. */
const RAMP = interpolateRgb("#123039", "#22d3ee");

function HeatDay({ cell, selected, onSelect }: { cell: HeatCell; selected: boolean; onSelect: () => void }) {
  const tooltip = useTooltip(<TooltipRows title={dayLabel(cell.day)} rows={[["Log entries", String(cell.total)]]} />);
  return (
    <button
      type="button"
      className={`lt-heat-cell${selected ? " lt-heat-cell--selected" : ""}`}
      style={{ gridColumn: cell.week + 2, gridRow: cell.weekday + 1, background: cell.level === 0 ? undefined : RAMP(cell.level / 4) }}
      aria-label={`${dayLabel(cell.day)}: ${cell.total} ${cell.total === 1 ? "entry" : "entries"}`}
      aria-pressed={selected}
      onClick={onSelect}
      {...tooltip}
    />
  );
}

/** Log entries per day as a calendar, one column per week. A click pins the day. */
export function CalendarHeatmap({ cells, selected, onSelect }: { cells: HeatCell[]; selected: string | null; onSelect: (day: string | null) => void }) {
  const weeks = Math.max(1, ...cells.map((cell) => cell.week + 1));
  const active = cells.filter((cell) => cell.total > 0).length;
  return (
    <div className="lt-heat" role="group" aria-label={`Calendar: ${active} of ${cells.length} days with log entries`}>
      <div className="lt-heat-grid" style={{ gridTemplateColumns: `auto repeat(${weeks}, ${CELL}px)`, gridTemplateRows: `repeat(7, ${CELL}px)`, gap: GAP }}>
        {WEEKDAYS.map((label, index) => (
          <span key={index} className="lt-heat-weekday" style={{ gridColumn: 1, gridRow: index + 1 }} aria-hidden="true">
            {label}
          </span>
        ))}
        {cells.map((cell) => (
          <HeatDay key={cell.day} cell={cell} selected={cell.day === selected} onSelect={() => onSelect(cell.day === selected ? null : cell.day)} />
        ))}
      </div>
      <div className="lt-heat-scale" aria-hidden="true">
        less
        {[0, 1, 2, 3, 4].map((level) => (
          <i key={level} style={{ background: level === 0 ? undefined : RAMP(level / 4) }} />
        ))}
        more
      </div>
    </div>
  );
}

// ─── Lead time: dot strip ────────────────────────────────────────

const STRIP_HEIGHT = 96;
/** The vertical step between two rows of dots. */
const DOT_ROW = 26;
/** Room above the top row for its label and the median label. */
const STRIP_TOP = 40;

function LeadDot({ milestone, cx, cy, row, onOpen }: { milestone: MilestoneLeadTime; cx: number; cy: number; row: number; onOpen: () => void }) {
  const tooltip = useTooltip(
    <TooltipRows
      title={`${milestone.id} · ${milestone.title}`}
      rows={[
        ["Lead time", `${milestone.days} days`],
        ["Created", milestone.created],
        ["Done", milestone.done_at.slice(0, 10)],
      ]}
      note={milestone.confidence === "logged" ? undefined : "Lower confidence: no logged transition, the updated date stands in."}
    />,
  );
  return (
    <g className="lt-lead-dot" style={{ ["--i" as string]: row }}>
      <circle
        cx={cx}
        cy={cy}
        r={7}
        className={milestone.confidence === "logged" ? "" : "lt-lead-dot--low"}
        role="button"
        tabIndex={0}
        aria-label={`${milestone.id} ${milestone.title}: ${milestone.days} days. Open it on the Roadmap`}
        onClick={onOpen}
        onKeyDown={(event) => {
          tooltip.onKeyDown?.(event);
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            onOpen();
          }
        }}
        onPointerEnter={tooltip.onPointerEnter}
        onPointerMove={tooltip.onPointerMove}
        onPointerLeave={tooltip.onPointerLeave}
        onFocus={tooltip.onFocus}
        onBlur={tooltip.onBlur}
        aria-describedby={tooltip["aria-describedby"]}
      />
      <text x={cx} y={cy - 12} textAnchor="middle" className="lt-lead-label">
        {milestone.id}
      </text>
    </g>
  );
}

/** One dot per done milestone, placed by its days from created to done. The median is a reference line. */
export function LeadTimeStrip({ milestones, median, onOpen }: { milestones: MilestoneLeadTime[]; median: number | null; onOpen: (id: string) => void }) {
  const [ref, size] = useElementSize<HTMLDivElement>();
  const width = Math.max(size.width, 260);
  const max = Math.max(1, ...milestones.map((milestone) => milestone.days), median ?? 0);
  const x = scaleLinear([0, max], [16, width - 16]).nice();
  // Dots closer than their size go on a second row.
  const rows: number[] = [];
  const placed: Array<{ cx: number; row: number }> = [];
  for (const milestone of [...milestones].sort((a, b) => a.days - b.days)) {
    const cx = x(milestone.days);
    let row = 0;
    while (placed.some((other) => other.row === row && Math.abs(other.cx - cx) < 34)) row += 1;
    placed.push({ cx, row });
    rows.push(row);
  }
  const sorted = [...milestones].sort((a, b) => a.days - b.days);
  // Many milestones with a near lead time make tall stacks: the chart grows with them.
  const topRow = rows.length > 0 ? Math.max(...rows) : 0;
  const height = Math.max(STRIP_HEIGHT, 20 + 16 + topRow * DOT_ROW + STRIP_TOP);
  const axisY = height - 20;
  return (
    <div ref={ref} className="lt-lead" role="group" aria-label={`Lead time of ${milestones.length} done milestones${median !== null ? `, median ${median} days` : ""}`}>
      <svg width={width} height={height}>
        <line className="lt-ins-gridline" x1={x(0)} x2={x(max)} y1={axisY} y2={axisY} />
        {x.ticks(5).map((tick) => (
          <text key={tick} className="lt-ins-tick" x={x(tick)} y={height - 4} textAnchor="middle">
            {tick}d
          </text>
        ))}
        {median !== null && (
          <g className="lt-lead-median">
            <line x1={x(median)} x2={x(median)} y1={8} y2={axisY} />
            <text x={x(median) + 4} y={14}>
              median {median}d
            </text>
          </g>
        )}
        {sorted.map((milestone, index) => (
          <LeadDot key={milestone.id} milestone={milestone} cx={placed[index]!.cx} cy={axisY - 16 - rows[index]! * DOT_ROW} row={index} onOpen={() => onOpen(milestone.id)} />
        ))}
      </svg>
    </div>
  );
}

// ─── What is stuck: ageing list ──────────────────────────────────

const AGE_COLOR = interpolateRgb("#fbbf24", "#f87171");

export function AgeingList({ items, onOpen }: { items: AgeItem[]; onOpen: (item: AgeItem) => void }) {
  return (
    <ul className="lt-age">
      {items.map((item, index) => {
        const share = ageShare(item, items);
        return (
          <li key={item.key} style={{ ["--i" as string]: index }}>
            <button type="button" onClick={() => onOpen(item)} aria-label={`${item.label} ${item.title}: ${item.age === null ? "age unknown" : `${item.age} days`}. Open it on the Roadmap`}>
              <span className="lt-mono lt-age-id">{item.label}</span>
              <span className="lt-age-title">
                {item.title}
                {item.detail && <span className="lt-age-detail">{item.detail}</span>}
              </span>
              <span className="lt-age-track" aria-hidden="true">
                <span className="lt-age-bar" style={{ width: `${Math.max(share * 100, item.age === null ? 0 : 3)}%`, background: AGE_COLOR(ageHeat(item)) }} />
                <span className="lt-age-limit" style={{ left: `${(item.threshold / Math.max(item.threshold, ...items.map((other) => other.age ?? 0))) * 100}%` }} />
              </span>
              <span className="lt-age-days">{item.age === null ? "?" : `${item.age}d`}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}

// ─── Actor split: donut ──────────────────────────────────────────

export function ActorDonut({ actors, denominator }: { actors: ActorStat[]; denominator: number }) {
  let sub = 0;
  const colored = actors.map((actor) => ({ actor, color: actorSwatch(actor, actor.kind === "sub" ? sub++ : 0) }));
  const segments: Segment[] = colored.map(({ actor, color }) => ({
    key: actor.actor,
    label: actor.actor,
    value: actor.entries,
    color,
    ariaLabel: `${actor.actor}: ${actor.entries} of ${denominator} entries`,
    tooltip: (
      <TooltipRows
        title={actor.actor}
        rows={[
          ["Entries", `${actor.entries} of ${denominator}`],
          ["Share", `${denominator ? Math.round((actor.entries / denominator) * 100) : 0}%`],
          ["Targets", String(actor.targets_touched)],
        ]}
      />
    ),
  }));
  return (
    <div className="lt-donut">
      <ProgressRing size={150} thickness={20} segments={segments} total={Math.max(denominator, 1)} ariaLabel={`Actor split of ${denominator} entries`}>
        <span className="lt-donut-centre">
          <b>{denominator}</b>
          <small>entries</small>
        </span>
      </ProgressRing>
      <ul className="lt-donut-legend">
        {colored.map(({ actor, color }) => (
          <li key={actor.actor}>
            <i style={{ background: color }} />
            <span className="lt-mono">{actor.actor}</span>
            <b>{actor.entries}</b>
            <span className="lt-dim">{denominator ? Math.round((actor.entries / denominator) * 100) : 0}%</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
