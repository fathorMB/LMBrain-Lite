import { useMemo, type CSSProperties } from "react";
import { scaleLinear, scaleSqrt } from "d3-scale";
import type { CodeFile, CodeSnapshot } from "../../types";
import { EmptyState, TooltipRows, formatInteger } from "../Viz";
import { HOT_COMPLEXITY, areaOf, baseName, fileSize, hotChurn, riskScore, type AreaInfo } from "./model";
import { activateOnKey, tipHandlers } from "./tip";

interface RiskChartProps {
  width: number;
  height: number;
  /** The newest snapshot that has git and quality data. */
  snapshot: CodeSnapshot | null;
  areas: AreaInfo[];
  selected: string | null;
  focusFile: string | null;
  onSelect: (path: string) => void;
}

const MARGIN = { left: 58, right: 24, top: 52, bottom: 46 };

/** Chapter 3: a file is a risk when it is complex and when it changes frequently. */
export function RiskChart({ width, height, snapshot, areas, selected, focusFile, onSelect }: RiskChartProps) {
  const files = useMemo(
    () => (snapshot?.files ?? []).filter((file) => file.commits !== undefined && file.max_cognitive !== undefined),
    [snapshot],
  );
  const labelled = useMemo(() => new Set([...files].sort((a, b) => riskScore(b) - riskScore(a)).slice(0, 6).map((file) => file.path)), [files]);

  if (!snapshot || files.length === 0) {
    return (
      <EmptyState
        title="No risk data yet"
        hint="This chapter needs a snapshot with git history and code quality data. Ask the lead to run lite_code_snapshot with the code index on."
      />
    );
  }

  const known = new Set(areas.map((area) => area.id));
  const color = new Map(areas.map((area) => [area.id, area.color]));
  const maxCommits = Math.max(...files.map((file) => file.commits ?? 0), 1);
  const maxComplexity = Math.max(...files.map((file) => file.max_cognitive ?? 0), HOT_COMPLEXITY * 1.2);
  const x = scaleLinear([0, maxCommits * 1.06], [MARGIN.left, width - MARGIN.right]);
  const y = scaleSqrt([0, maxComplexity * 1.06], [height - MARGIN.bottom, MARGIN.top]);
  const radius = scaleSqrt([0, Math.max(...files.map(fileSize), 1)], [3, 22]);
  const churn = hotChurn(snapshot);
  const hotX = x(churn);
  const hotY = y(HOT_COMPLEXITY);
  // The large circles first: a small circle stays reachable above a large one.
  const ordered = [...files].sort((a, b) => fileSize(b) - fileSize(a));

  const tip = (file: CodeFile) => (
    <TooltipRows
      title={file.path}
      rows={[
        ["Commits", formatInteger(file.commits ?? 0)],
        ["Max cognitive complexity", formatInteger(file.max_cognitive ?? 0)],
        ["Lines", formatInteger(fileSize(file))],
      ]}
    />
  );

  return (
    <svg className="lt-ca-svg" width={width} height={height} role="img" aria-label="Scatter chart of the files: commits against the largest cognitive complexity of a function. The circle size is the number of lines.">
      <text className="lt-ca-title" x={MARGIN.left} y={18}>
        Where change meets complexity
      </text>
      <text className="lt-ca-sub" x={MARGIN.left} y={34}>
        Each circle is a file · size = lines · {snapshot.milestone ?? "now"}
      </text>
      <rect className="lt-ca-hot" x={hotX} y={MARGIN.top} width={Math.max(width - MARGIN.right - hotX, 0)} height={Math.max(hotY - MARGIN.top, 0)} rx={8} />
      <text className="lt-ca-hot-label" x={width - MARGIN.right - 10} y={MARGIN.top + 18} textAnchor="end">
        HOT ZONE · complex and often changed
      </text>
      <text className="lt-ca-calm-label" x={MARGIN.left + 10} y={height - MARGIN.bottom - 10}>
        calm: simple and stable
      </text>
      {x.ticks(6).map((tick) => (
        <g key={`x${tick}`}>
          <line className="lt-ca-grid" x1={x(tick)} x2={x(tick)} y1={MARGIN.top} y2={height - MARGIN.bottom} />
          <text className="lt-ca-tick" x={x(tick)} y={height - MARGIN.bottom + 16} textAnchor="middle">
            {tick}
          </text>
        </g>
      ))}
      {y.ticks(5).map((tick) => (
        <g key={`y${tick}`}>
          <line className="lt-ca-grid" x1={MARGIN.left} x2={width - MARGIN.right} y1={y(tick)} y2={y(tick)} />
          <text className="lt-ca-tick" x={MARGIN.left - 8} y={y(tick) + 4} textAnchor="end">
            {tick}
          </text>
        </g>
      ))}
      <text className="lt-ca-axis" x={width - MARGIN.right} y={height - 8} textAnchor="end">
        commits that changed the file →
      </text>
      <text className="lt-ca-axis" transform={`translate(14, ${MARGIN.top}) rotate(-90)`} textAnchor="end">
        max cognitive complexity of a function →
      </text>
      {ordered.map((file, position) => {
        const cx = x(file.commits ?? 0);
        const cy = y(file.max_cognitive ?? 0);
        const r = radius(fileSize(file));
        return (
          <g key={file.path} className="lt-ca-pop" style={{ "--i": position } as CSSProperties}>
            <circle
              className="lt-ca-dot"
              cx={cx}
              cy={cy}
              r={r}
              fill={color.get(areaOf(file, known)) ?? "var(--dim)"}
              data-selected={selected === file.path || undefined}
              data-focus={focusFile === file.path || undefined}
              tabIndex={0}
              role="button"
              aria-label={`${file.path}: ${file.commits ?? 0} commits, max cognitive complexity ${file.max_cognitive ?? 0}, ${formatInteger(fileSize(file))} lines`}
              onClick={() => onSelect(file.path)}
              onKeyDown={activateOnKey(() => onSelect(file.path))}
              {...tipHandlers(() => tip(file))}
            />
            {labelled.has(file.path) && (
              <text className="lt-ca-dot-label" x={cx > width - 150 ? cx - r - 5 : cx + r + 5} y={cy + 4} textAnchor={cx > width - 150 ? "end" : "start"}>
                {baseName(file.path)}
              </text>
            )}
          </g>
        );
      })}
    </svg>
  );
}
