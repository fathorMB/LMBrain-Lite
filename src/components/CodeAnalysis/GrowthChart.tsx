import { useMemo, useState, type PointerEvent } from "react";
import { scaleLinear } from "d3-scale";
import { area as areaShape, curveMonotoneX, line as lineShape, stack } from "d3-shape";
import { TooltipRows, formatCompact, formatInteger, hideTooltip } from "../Viz";
import { areaOf, dataRuleChanges, sameDataRule, signed, type AreaInfo, type CodePoint } from "./model";
import { tipHandlers } from "./tip";

interface GrowthChartProps {
  width: number;
  height: number;
  points: CodePoint[];
  areas: AreaInfo[];
  index: number;
  focusArea: string | null;
  onIndex: (index: number) => void;
}

const MARGIN = { left: 48, right: 18, top: 44, bottom: 84 };
const STRIP = 34;

/** Chapter 2: the production code of each area at each milestone, stacked, and the number of tests below. */
export function GrowthChart({ width, height, points, areas, index, focusArea, onIndex }: GrowthChartProps) {
  const [hover, setHover] = useState<string | null>(null);
  const isolated = hover ?? focusArea;

  const model = useMemo(() => {
    const known = new Set(areas.map((item) => item.id));
    const rows = points.map((point) => {
      const row: Record<string, number> = {};
      for (const item of areas) row[item.id] = 0;
      for (const file of point.snapshot.files) {
        const id = areaOf(file, known);
        row[id] = (row[id] ?? 0) + file.code;
      }
      return row;
    });
    const totals = rows.map((row) => Object.values(row).reduce((sum, value) => sum + value, 0));
    const series = stack<Record<string, number>>().keys(areas.map((item) => item.id))(rows);
    return { rows, totals, series };
  }, [points, areas]);

  const ruleChanges = dataRuleChanges(points);
  const last = Math.max(points.length - 1, 0);
  const plotBottom = height - MARGIN.bottom;
  const x = scaleLinear([0, Math.max(last, 1)], [MARGIN.left, width - MARGIN.right]);
  const y = scaleLinear([0, Math.max(...model.totals, 1) * 1.08], [plotBottom, MARGIN.top]);
  const tests = points.map((point) => point.snapshot.totals.tests);
  const yTests = scaleLinear([0, Math.max(...tests, 1) * 1.1], [height - 22, height - 22 - STRIP]);

  const shape = areaShape<[number, number]>()
    .x((_, position) => x(position))
    .y0((datum) => y(datum[0]))
    .y1((datum) => y(datum[1]))
    .curve(curveMonotoneX);
  const testsPath = lineShape<number>()
    .x((_, position) => x(position))
    .y((value) => yTests(value))
    .curve(curveMonotoneX)(tests);

  const pick = (event: PointerEvent<SVGRectElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const ratio = box.width > 0 ? (event.clientX - box.left) / box.width : 0;
    onIndex(Math.max(0, Math.min(last, Math.round(ratio * last))));
  };

  const point = points[index];
  const total = model.totals[index] ?? 0;
  const before = points[index - 1];
  const comparable = point !== undefined && before !== undefined && sameDataRule(before.snapshot.totals, point.snapshot.totals);
  const delta = comparable ? total - (model.totals[index - 1] ?? 0) : null;
  const cursorX = x(index);
  const calloutLeft = cursorX > width - 190;
  const labelStep = Math.max(1, Math.ceil(points.length / Math.max(2, Math.floor((width - MARGIN.left) / 56))));

  return (
    <svg className="lt-ca-svg" width={width} height={height} role="img" aria-label="Stacked area chart of the production code of each area at each milestone, with the number of automated tests below">
      <text className="lt-ca-title" x={MARGIN.left} y={18}>
        How the code grew
      </text>
      <text className="lt-ca-sub" x={MARGIN.left} y={34}>
        Production code lines by area · click a milestone to move the time
      </text>
      {y.ticks(4).map((tick) => (
        <g key={tick}>
          <line className="lt-ca-grid" x1={MARGIN.left} x2={width - MARGIN.right} y1={y(tick)} y2={y(tick)} />
          <text className="lt-ca-tick" x={MARGIN.left - 8} y={y(tick) + 4} textAnchor="end">
            {formatCompact(tick)}
          </text>
        </g>
      ))}
      {points.map((item, position) =>
        position % labelStep === 0 || position === last ? (
          <text key={item.key} className="lt-ca-tick" x={x(position)} y={plotBottom + 16} textAnchor="middle">
            {item.label}
          </text>
        ) : null,
      )}
      <g className="lt-ca-wipe">
        {model.series.map((layer, position) => {
          const info = areas[position];
          if (!info) return null;
          return (
            <path
              key={info.id}
              className="lt-ca-layer"
              d={shape(layer.map((datum) => [datum[0], datum[1]] as [number, number])) ?? ""}
              fill={info.color}
              data-dim={(isolated !== null && isolated !== info.id) || undefined}
            />
          );
        })}
        <path className="lt-ca-tests-line" d={testsPath ?? ""} />
      </g>
      <text className="lt-ca-strip-label" x={MARGIN.left} y={height - 22 - STRIP - 8}>
        Automated tests
      </text>
      {ruleChanges.map((position) => (
        <g key={position} className="lt-ca-rule">
          <line x1={x(position - 0.5)} x2={x(position - 0.5)} y1={MARGIN.top} y2={plotBottom} />
          <text x={x(position - 0.5) + (position > last * 0.7 ? -6 : 6)} y={MARGIN.top + 10} textAnchor={position > last * 0.7 ? "end" : "start"}>
            The rule for data files changed
          </text>
        </g>
      ))}
      <rect className="lt-ca-hit" x={MARGIN.left} y={MARGIN.top} width={Math.max(width - MARGIN.left - MARGIN.right, 0)} height={Math.max(plotBottom - MARGIN.top, 0)} onPointerDown={pick} />
      {/* Above the hit area: the pointer on a layer gives the area, a click moves the time. */}
      {model.series.map((layer, position) => {
        const info = areas[position];
        if (!info) return null;
        return (
          <path
            key={info.id}
            className="lt-ca-layer-hit"
            d={shape(layer.map((datum) => [datum[0], datum[1]] as [number, number])) ?? ""}
            tabIndex={0}
            role="img"
            aria-label={`${info.name}: ${formatInteger(model.rows[index]?.[info.id] ?? 0)} lines at ${point?.label ?? ""}`}
            onPointerEnter={() => setHover(info.id)}
            onPointerDown={(event) => {
              const svg = event.currentTarget.ownerSVGElement?.getBoundingClientRect();
              const span = width - MARGIN.left - MARGIN.right;
              if (!svg || span <= 0) return;
              const ratio = (event.clientX - svg.left - MARGIN.left) / span;
              onIndex(Math.max(0, Math.min(last, Math.round(ratio * last))));
            }}
            {...tipHandlers(() => (
              <TooltipRows
                title={info.name}
                rows={[
                  [`Lines at ${point?.label ?? ""}`, formatInteger(model.rows[index]?.[info.id] ?? 0)],
                  ["Share", `${total > 0 ? Math.round(((model.rows[index]?.[info.id] ?? 0) / total) * 100) : 0}%`],
                ]}
              />
            ))}
            onPointerLeave={() => {
              setHover(null);
              hideTooltip();
            }}
          />
        );
      })}
      <g className="lt-ca-cursor" style={{ transform: `translateX(${cursorX}px)` }}>
        <line className="lt-ca-cursor-line" x1={0} x2={0} y1={MARGIN.top} y2={height - 22} />
        <circle className="lt-ca-cursor-dot" cx={0} cy={y(total)} r={4.5} />
        <circle className="lt-ca-cursor-dot lt-ca-cursor-dot--tests" cx={0} cy={yTests(tests[index] ?? 0)} r={4} />
        <g transform={`translate(${calloutLeft ? -178 : 10}, ${Math.max(MARGIN.top, Math.min(y(total) - 30, plotBottom - 62))})`}>
          <rect className="lt-ca-callout" width={168} height={56} rx={8} />
          <text className="lt-ca-callout-value" x={10} y={21}>
            {formatInteger(total)} lines
          </text>
          <text className="lt-ca-callout-text" x={10} y={36}>
            {point?.label}
            {delta !== null ? ` · ${signed(delta)}` : ""}
          </text>
          <text className="lt-ca-callout-text" x={10} y={49}>
            {formatInteger(tests[index] ?? 0)} tests · {formatInteger(point?.snapshot.totals.source_files ?? 0)} files
          </text>
        </g>
      </g>
    </svg>
  );
}
