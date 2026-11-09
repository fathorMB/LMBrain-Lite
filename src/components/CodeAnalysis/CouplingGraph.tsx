import { useMemo, useRef, useState, type PointerEvent } from "react";
import { forceCollide, forceLink, forceManyBody, forceSimulation, forceX, forceY, type SimulationLinkDatum, type SimulationNodeDatum } from "d3-force";
import { scaleSqrt } from "d3-scale";
import type { CodeSnapshot } from "../../types";
import { EmptyState, TooltipRows, formatInteger, hideTooltip } from "../Viz";
import { areaOf, baseName, fileSize, type AreaInfo } from "./model";
import { activateOnKey, tipHandlers } from "./tip";

interface CouplingGraphProps {
  width: number;
  height: number;
  /** The newest snapshot that has git data. */
  snapshot: CodeSnapshot | null;
  areas: AreaInfo[];
  selected: string | null;
  /** Two file paths: the pair that the tour shows. */
  focusPair: string[] | null;
  onSelect: (path: string) => void;
}

interface Node extends SimulationNodeDatum {
  id: string;
  size: number;
  color: string;
  area: string;
}

interface Link extends SimulationLinkDatum<Node> {
  a: string;
  b: string;
  shared: number;
  strength: number;
}

const TOP = 46;
const MAX_PAIRS = 60;

/** Chapter 5: the files that the same commits change. */
export function CouplingGraph({ width, height, snapshot, areas, selected, focusPair, onSelect }: CouplingGraphProps) {
  const layout = useMemo(() => {
    const pairs = [...(snapshot?.git?.coupling ?? [])].sort((a, b) => b.shared - a.shared).slice(0, MAX_PAIRS);
    const known = new Set(areas.map((area) => area.id));
    const info = new Map(areas.map((area) => [area.id, area]));
    const files = new Map((snapshot?.files ?? []).map((file) => [file.path, file]));
    const nodes = new Map<string, Node>();
    for (const path of pairs.flatMap((pair) => [pair.a, pair.b])) {
      if (nodes.has(path)) continue;
      const file = files.get(path);
      const area = info.get(file ? areaOf(file, known) : "");
      nodes.set(path, { id: path, size: file ? fileSize(file) : 0, color: area?.color ?? "var(--dim)", area: area?.name ?? "Unmapped" });
    }
    const links: Link[] = pairs.map((pair) => ({ source: pair.a, target: pair.b, a: pair.a, b: pair.b, shared: pair.shared, strength: pair.strength }));
    const list = [...nodes.values()];
    // The layout is computed to its end: the graph does not move while the page shows it.
    forceSimulation(list)
      .force("link", forceLink<Node, Link>(links).id((node) => node.id).distance(92).strength((link) => 0.15 + link.strength * 0.6))
      .force("charge", forceManyBody().strength(-260).distanceMax(260))
      // The pull to the centre keeps the groups that have no link between them in view.
      .force("x", forceX(width / 2).strength(0.07))
      .force("y", forceY((height + TOP) / 2).strength(0.12))
      .force("collide", forceCollide(30))
      .stop()
      .tick(300);
    const position: Record<string, { x: number; y: number }> = {};
    for (const node of list) {
      position[node.id] = {
        x: Math.max(40, Math.min(width - 40, node.x ?? width / 2)),
        y: Math.max(TOP + 24, Math.min(height - 28, node.y ?? height / 2)),
      };
    }
    return { nodes: list, links, position };
  }, [snapshot, areas, width, height]);

  // The positions that the operator gave by a drag. A new layout discards them.
  const [moved, setMoved] = useState<{ layout: unknown; at: Record<string, { x: number; y: number }> }>({ layout: null, at: {} });
  const drag = useRef<{ id: string; dx: number; dy: number; moved: boolean } | null>(null);
  const overrides = moved.layout === layout ? moved.at : {};
  const at = (id: string) => overrides[id] ?? layout.position[id] ?? { x: width / 2, y: height / 2 };

  if (!snapshot?.git || layout.links.length === 0) {
    return (
      <EmptyState
        title="No change coupling yet"
        hint="This chapter needs a snapshot with git history, and files that changed together in at least some commits."
      />
    );
  }

  const radius = scaleSqrt([0, Math.max(...layout.nodes.map((node) => node.size), 1)], [7, 20]);
  const maxShared = Math.max(...layout.links.map((link) => link.shared), 1);
  const inPair = (id: string) => focusPair !== null && focusPair.includes(id);

  const onPointerDown = (id: string) => (event: PointerEvent<SVGGElement>) => {
    const point = at(id);
    drag.current = { id, dx: event.clientX - point.x, dy: event.clientY - point.y, moved: false };
    event.currentTarget.setPointerCapture?.(event.pointerId);
    hideTooltip();
  };
  const onPointerMove = (event: PointerEvent<SVGGElement>) => {
    const current = drag.current;
    if (!current) return;
    current.moved = true;
    const next = {
      x: Math.max(20, Math.min(width - 20, event.clientX - current.dx)),
      y: Math.max(TOP, Math.min(height - 16, event.clientY - current.dy)),
    };
    setMoved((previous) => ({ layout, at: { ...(previous.layout === layout ? previous.at : {}), [current.id]: next } }));
  };
  const onPointerUp = (id: string) => () => {
    const current = drag.current;
    drag.current = null;
    if (current && !current.moved) onSelect(id);
  };

  return (
    <svg className="lt-ca-svg" width={width} height={height} role="img" aria-label="Graph of the files that change in the same commits. A thick line shows many shared commits.">
      <text className="lt-ca-title" x={16} y={18}>
        Files that change together, across areas
      </text>
      <text className="lt-ca-sub" x={16} y={34}>
        From git history · thicker = more shared commits · drag the nodes
      </text>
      <g className="lt-ca-fade">
        {layout.links.map((link) => {
          const from = at(link.a);
          const to = at(link.b);
          const focused = inPair(link.a) && inPair(link.b);
          return (
            <g key={`${link.a}|${link.b}`}>
              <line
                className="lt-ca-link"
                x1={from.x}
                y1={from.y}
                x2={to.x}
                y2={to.y}
                strokeWidth={1.5 + (link.shared / maxShared) * 7}
                strokeOpacity={0.25 + Math.min(link.strength, 1) * 0.6}
                data-focus={focused || undefined}
              />
              {/* A wide transparent line: the pointer target of a thin link. */}
              <line
                className="lt-ca-link-hit"
                x1={from.x}
                y1={from.y}
                x2={to.x}
                y2={to.y}
                {...tipHandlers(() => (
                  <TooltipRows
                    title={`${baseName(link.a)} ↔ ${baseName(link.b)}`}
                    rows={[
                      ["Shared commits", formatInteger(link.shared)],
                      ["Strength", `${Math.round(link.strength * 100)}%`],
                    ]}
                  />
                ))}
              />
            </g>
          );
        })}
        {layout.nodes.map((node) => {
          const point = at(node.id);
          const r = radius(node.size);
          const shared = layout.links.filter((link) => link.a === node.id || link.b === node.id);
          return (
            <g
              key={node.id}
              className="lt-ca-node"
              transform={`translate(${point.x}, ${point.y})`}
              data-selected={selected === node.id || undefined}
              data-focus={inPair(node.id) || undefined}
              tabIndex={0}
              role="button"
              aria-label={`${node.id}, ${node.area}: changes together with ${shared.length} ${shared.length === 1 ? "file" : "files"}`}
              onPointerDown={onPointerDown(node.id)}
              onPointerMove={(event) => {
                if (drag.current) onPointerMove(event);
                else tips(node, shared.length).onPointerMove(event);
              }}
              onPointerUp={onPointerUp(node.id)}
              onPointerLeave={() => hideTooltip()}
              onFocus={(event) => tips(node, shared.length).onFocus(event)}
              onBlur={() => hideTooltip()}
              onKeyDown={activateOnKey(() => onSelect(node.id))}
            >
              <circle r={r} fill={node.color} />
              <text className="lt-ca-node-label" y={r + 13} textAnchor="middle">
                {baseName(node.id)}
              </text>
            </g>
          );
        })}
      </g>
    </svg>
  );
}

function tips(node: Node, pairs: number) {
  return tipHandlers(() => (
    <TooltipRows
      title={node.id}
      rows={[
        ["Area", node.area],
        ["Lines", formatInteger(node.size)],
        ["Coupled files", String(pairs)],
      ]}
    />
  ));
}
