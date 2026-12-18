import { scaleLinear } from "d3-scale";
import { line as d3Line } from "d3-shape";
import type { PerfBudgetChange } from "../../types";
import { Icon } from "../Shared/Icon";
import { ChartFrame, Legend, TooltipRows, seriesColor, useTooltip } from "../Viz";
import {
  changeLabel,
  changeMarkers,
  dayOf,
  formatValue,
  limitsByMilestone,
  seriesTitle,
  type BudgetSeries,
  type TrendPoint,
} from "./model";

const PAD = { top: 12, right: 16, bottom: 24, left: 48 };

function PointMark({ point, view, unit, x, y, color }: { point: TrendPoint; view: string; unit: string; x: number; y: number; color: string }) {
  const tooltip = useTooltip(
    <TooltipRows
      title={`${view} · ${point.milestone}`}
      rows={[
        ["Value", formatValue(point.value, unit)],
        ["Budget", point.limit === null ? "none" : formatValue(point.limit, unit)],
        ["Build", point.measurement.build],
        ["Machine", point.measurement.machine],
      ]}
      note={point.over ? "Over budget" : undefined}
    />,
  );
  return (
    <g {...tooltip}>
      {point.over && <circle className="lt-perf-halo" cx={x} cy={y} r={8} />}
      <circle className={`lt-perf-point${point.over ? " lt-perf-point--over" : ""}`} cx={x} cy={y} r={3.5} style={point.over ? undefined : { fill: color }} />
    </g>
  );
}

function ChangeMark({ change, x, top, bottom, unit }: { change: PerfBudgetChange; x: number; top: number; bottom: number; unit: string }) {
  const tooltip = useTooltip(
    <TooltipRows title={`Budget change · ${dayOf(change.changed)}`} rows={[["Limit", `${changeLabel(change)} ${unit}`.trim()], ["By", change.by]]} note={change.reason} />,
  );
  return (
    <g className="lt-perf-change" {...tooltip}>
      <line x1={x} x2={x} y1={top} y2={bottom} />
      <rect x={x - 4} y={top - 4} width={8} height={8} transform={`rotate(45 ${x} ${top})`} />
    </g>
  );
}

/** The values of each view over the milestones, with the budget line and the budget changes. */
export function TrendChart({ series, width, height }: { series: BudgetSeries; width: number; height: number }) {
  const count = series.milestones.length;
  const innerW = Math.max(width - PAD.left - PAD.right, 10);
  const x = (index: number) => (count <= 1 ? PAD.left + innerW / 2 : PAD.left + (innerW * index) / (count - 1));
  const limits = limitsByMilestone(series);
  const values = [...series.lines.flatMap((line) => line.points.map((point) => point.value)), ...limits.filter((limit): limit is number => limit !== null)];
  const y = scaleLinear([0, Math.max(...values, 1) * 1.15], [height - PAD.bottom, PAD.top]).nice();
  const draw = d3Line<[number, number]>();
  const indexOf = (milestone: string) => series.milestones.indexOf(milestone);

  // A step line: the limit changes at a milestone, and stays flat to the next one.
  const budgetPath: string[] = [];
  limits.forEach((limit, index) => {
    if (limit === null) return;
    const previous = index > 0 ? limits[index - 1] : null;
    const left = count <= 1 ? PAD.left : index === 0 ? PAD.left : (x(index - 1) + x(index)) / 2;
    const right = count <= 1 ? PAD.left + innerW : index === count - 1 ? PAD.left + innerW : (x(index) + x(index + 1)) / 2;
    // A vertical step joins two limits.
    budgetPath.push(`${previous !== null && previous !== undefined ? "L" : "M"}${left},${y(limit)}H${right}`);
  });

  return (
    <svg width={width} height={height} aria-hidden="true" className="lt-perf-svg">
      {y.ticks(4).map((tick) => (
        <g key={tick}>
          <line className="lt-perf-gridline" x1={PAD.left} x2={PAD.left + innerW} y1={y(tick)} y2={y(tick)} />
          <text className="lt-perf-tick" x={PAD.left - 6} y={y(tick) + 3} textAnchor="end">
            {formatValue(tick)}
          </text>
        </g>
      ))}
      {series.milestones.map((milestone, index) => (
        <text key={milestone} className="lt-perf-tick" x={x(index)} y={height - 6} textAnchor="middle">
          {milestone}
        </text>
      ))}
      {budgetPath.length > 0 && <path className="lt-perf-budget" d={budgetPath.join("")} />}
      {changeMarkers(series).map(({ index, change }) => (
        <ChangeMark key={`${change.changed}-${index}`} change={change} x={(x(index - 1) + x(index)) / 2} top={PAD.top} bottom={height - PAD.bottom} unit={series.unit} />
      ))}
      {series.lines.map((line, lineIndex) => {
        const color = seriesColor(lineIndex);
        const points = line.points.map((point) => [x(indexOf(point.milestone)), y(point.value)] as [number, number]);
        return (
          <g key={line.view}>
            {points.length > 1 && <path className="lt-perf-line" d={draw(points) ?? undefined} stroke={color} pathLength={1} />}
            {line.points.map((point, index) => (
              <PointMark key={point.milestone} point={point} view={line.view} unit={series.unit} x={points[index]![0]} y={points[index]![1]} color={color} />
            ))}
          </g>
        );
      })}
    </svg>
  );
}

/** The latest value of each view, marked when it is over budget. */
export function LatestValues({ series }: { series: BudgetSeries }) {
  return (
    <ul className="lt-perf-latest" aria-label={`Latest values of ${seriesTitle(series)}`}>
      {series.lines.map((line, index) => {
        const last = line.points[line.points.length - 1];
        if (!last) return null;
        return (
          <li key={line.view} className={last.over ? "lt-perf-latest--over" : undefined}>
            <i style={{ background: seriesColor(index) }} aria-hidden="true" />
            <span>{line.view}</span>
            <b>{formatValue(last.value, series.unit)}</b>
            <small>{last.milestone}</small>
            {last.over && (
              <span className="lt-chip lt-perf-over">
                <Icon name="warning" size={11} /> over budget
              </span>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** One budget: the trend in a chart frame and the latest values. */
export function BudgetCard({ series }: { series: BudgetSeries }) {
  const limit = series.budget ? `${series.minimum ? "Minimum" : "Maximum"} ${formatValue(series.budget.limit, series.unit)}` : "No budget in budgets.json";
  const link = series.budget?.code_metric ? ` · code metric ${series.budget.code_metric}.<view>` : "";
  const legend = series.lines.length > 1 ? <Legend items={series.lines.map((line, index) => ({ label: line.view, color: seriesColor(index) }))} /> : undefined;
  return (
    <section className={`lt-perf-card${series.overNow ? " lt-perf-card--over" : ""}`} aria-label={`Budget ${seriesTitle(series)}`}>
      <ChartFrame
        title={seriesTitle(series)}
        subtitle={`${limit}${link}`}
        legend={legend}
        ariaLabel={`Trend of ${seriesTitle(series)} over ${series.milestones.length} milestones`}
        empty={series.lines.length === 0}
        emptyTitle="No measurement yet"
        emptyHint={<>The lead records a value with <code>lite_perf_record</code>.</>}
        height={180}
      >
        {(size) => <TrendChart series={series} width={size.width} height={size.height} />}
      </ChartFrame>
      {series.lines.length > 0 && <LatestValues series={series} />}
    </section>
  );
}

/** The triangle budget of each asset class. */
export function TriangleBudgets({ budgets }: { budgets: Record<string, number | undefined> }) {
  const entries = Object.entries(budgets).filter((entry): entry is [string, number] => entry[1] !== undefined);
  if (entries.length === 0) return <p className="lt-dim">No triangle budgets in budgets.json.</p>;
  return (
    <dl className="lt-perf-classes">
      {entries.map(([name, limit]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{formatValue(limit)} triangles</dd>
        </div>
      ))}
    </dl>
  );
}

/** The budget changes, newest first, each with its reason. */
export function HistoryList({ changes, unitOf }: { changes: PerfBudgetChange[]; unitOf: (key: string) => string }) {
  if (changes.length === 0) return <p className="lt-dim">No budget change yet. The lead changes a budget with lite_perf_budget_set and a reason.</p>;
  return (
    <ol className="lt-perf-history">
      {changes.map((change, index) => (
        <li key={`${change.changed}-${change.key}-${index}`}>
          <div className="lt-perf-history-head">
            <code>{change.view ? `${change.key} · ${change.view}` : change.key}</code>
            <b>
              {changeLabel(change)} {unitOf(change.key)}
            </b>
          </div>
          <p>{change.reason}</p>
          <small>
            {dayOf(change.changed)} · by {change.by}
            {change.milestone ? ` · ${change.milestone}` : ""}
          </small>
        </li>
      ))}
    </ol>
  );
}
