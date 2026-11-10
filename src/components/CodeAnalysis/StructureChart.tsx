import { useMemo, useState } from "react";
import { chordDirected, ribbonArrow, type Chord, type ChordGroup } from "d3-chord";
import { arc } from "d3-shape";
import type { CodeSnapshot } from "../../types";
import { EmptyState, TooltipRows, formatInteger } from "../Viz";
import type { AreaInfo } from "./model";
import { tipHandlers } from "./tip";

interface StructureChartProps {
  width: number;
  height: number;
  /** The newest snapshot that has quality data. */
  snapshot: CodeSnapshot | null;
  areas: AreaInfo[];
  focusArea: string | null;
}

const DIMENSIONS = ["acyclicity", "depth", "equality", "redundancy", "modularity"] as const;

/** Chapter 4: the references between the areas, and the health dimensions of the dependency graph. */
export function StructureChart({ width, height, snapshot, areas, focusArea }: StructureChartProps) {
  const [hover, setHover] = useState<number | null>(null);
  const quality = snapshot?.quality ?? null;
  const matrix = quality?.area_matrix ?? null;

  const chords = useMemo(() => (matrix && matrix.counts.length > 0 ? chordDirected().padAngle(0.05)(matrix.counts) : null), [matrix]);

  if (!quality) {
    return (
      <EmptyState
        title="No structure data yet"
        hint="This chapter needs a snapshot with code quality data. Ask the lead to run lite_code_snapshot with the code index on."
      />
    );
  }

  const info = new Map(areas.map((area) => [area.id, area]));
  const areaAt = (index: number) => info.get(matrix?.areas[index] ?? "");
  const stacked = width < 760;
  const chordWidth = stacked ? width : Math.round(width * 0.58);
  const chordHeight = stacked ? Math.round(height * 0.6) : height;
  const radarWidth = stacked ? width : width - chordWidth;
  const radarHeight = stacked ? height - chordHeight : height;

  const outer = Math.max(Math.min(chordWidth - 220, chordHeight - 110) / 2, 40);
  const arcPath = arc<ChordGroup>().innerRadius(outer - 11).outerRadius(outer);
  const ribbon = ribbonArrow<Chord, Chord["source"]>().radius(outer - 14).padAngle(1 / outer);
  const focusIndex = focusArea && matrix ? matrix.areas.indexOf(focusArea) : -1;
  const active = hover ?? (focusIndex >= 0 ? focusIndex : null);

  const radarRadius = Math.max(Math.min(radarWidth - 150, radarHeight - 130) / 2, 30);
  const angle = (index: number) => (Math.PI * 2 * index) / DIMENSIONS.length - Math.PI / 2;
  const at = (index: number, value: number): [number, number] => [Math.cos(angle(index)) * radarRadius * value, Math.sin(angle(index)) * radarRadius * value];
  const polygon = (value: (index: number) => number) => DIMENSIONS.map((_, index) => at(index, value(index)).join(",")).join(" ");

  return (
    <div className="lt-ca-structure" data-stacked={stacked || undefined} style={{ width, height }}>
      <svg className="lt-ca-svg" width={chordWidth} height={chordHeight} role="img" aria-label="Chord chart of the references between the areas. An arrow goes from the area that uses to the area that it uses.">
        <text className="lt-ca-title" x={16} y={18}>
          How the areas depend on each other
        </text>
        <text className="lt-ca-sub" x={16} y={34}>
          An arrow goes from the area that uses to the area that it uses
        </text>
        {chords ? (
          <g transform={`translate(${chordWidth / 2}, ${chordHeight / 2 + 22})`} className="lt-ca-fade">
            {chords.map((chord) => {
              const source = areaAt(chord.source.index);
              const target = areaAt(chord.target.index);
              const dim = active !== null && chord.source.index !== active && chord.target.index !== active;
              return (
                <path
                  key={`${chord.source.index}-${chord.target.index}`}
                  className="lt-ca-ribbon"
                  d={(ribbon(chord) as unknown as string | null) ?? ""}
                  fill={source?.color ?? "var(--dim)"}
                  data-dim={dim || undefined}
                  {...tipHandlers(() => (
                    <TooltipRows title={`${source?.name ?? "?"} → ${target?.name ?? "?"}`} rows={[["References", formatInteger(chord.source.value)]]} />
                  ))}
                />
              );
            })}
            {chords.groups.map((group) => {
              const area = areaAt(group.index);
              const middle = (group.startAngle + group.endAngle) / 2;
              const right = middle < Math.PI;
              const labelX = Math.sin(middle) * (outer + 10);
              const labelY = -Math.cos(middle) * (outer + 10);
              return (
                <g key={group.index} data-dim={(active !== null && active !== group.index) || undefined} className="lt-ca-group">
                  <path
                    className="lt-ca-arc"
                    d={arcPath(group) ?? ""}
                    fill={area?.color ?? "var(--dim)"}
                    tabIndex={0}
                    role="img"
                    aria-label={`${area?.name ?? "?"}: ${formatInteger(group.value)} references to other areas`}
                    onPointerEnter={() => setHover(group.index)}
                    onPointerLeave={() => setHover(null)}
                    onFocus={() => setHover(group.index)}
                    onBlur={() => setHover(null)}
                  />
                  <text className="lt-ca-arc-label" x={labelX} y={labelY + 4} textAnchor={right ? "start" : "end"}>
                    {area?.name ?? matrix?.areas[group.index]}
                  </text>
                </g>
              );
            })}
          </g>
        ) : (
          <text className="lt-ca-sub" x={16} y={chordHeight / 2}>
            This snapshot has no references between areas.
          </text>
        )}
      </svg>
      <svg className="lt-ca-svg" width={radarWidth} height={radarHeight} role="img" aria-label={`Radar chart of the health dimensions: ${DIMENSIONS.map((name) => `${name} ${quality.health[name].toFixed(2)}`).join(", ")}`}>
        <text className="lt-ca-title" x={16} y={18}>
          Health dimensions
        </text>
        <text className="lt-ca-sub" x={16} y={34}>
          0 = poor · 1 = good
        </text>
        <g transform={`translate(${radarWidth / 2}, ${radarHeight / 2 + 22})`} className="lt-ca-fade">
          {[0.25, 0.5, 0.75, 1].map((level) => (
            <polygon key={level} className="lt-ca-radar-ring" data-half={level === 0.5 || undefined} points={polygon(() => level)} />
          ))}
          {DIMENSIONS.map((name, index) => {
            const [x, y] = at(index, 1);
            return <line key={name} className="lt-ca-grid" x1={0} y1={0} x2={x} y2={y} />;
          })}
          <polygon className="lt-ca-radar-shape" points={polygon((index) => quality.health[DIMENSIONS[index] ?? "depth"])} />
          {DIMENSIONS.map((name, index) => {
            const value = quality.health[name];
            const [x, y] = at(index, value);
            const [labelX, labelY] = at(index, 1.16);
            const anchor = Math.abs(labelX) < 8 ? "middle" : labelX > 0 ? "start" : "end";
            return (
              <g key={name}>
                <circle className="lt-ca-radar-dot" data-low={value < 0.5 || undefined} cx={x} cy={y} r={4.5} />
                <text className="lt-ca-radar-label" x={labelX} y={labelY} textAnchor={anchor}>
                  {name}
                </text>
                <text className="lt-ca-radar-value" data-low={value < 0.5 || undefined} x={labelX} y={labelY + 15} textAnchor={anchor}>
                  {value.toFixed(2)}
                  {value < 0.5 ? " · low" : ""}
                </text>
              </g>
            );
          })}
        </g>
      </svg>
    </div>
  );
}
