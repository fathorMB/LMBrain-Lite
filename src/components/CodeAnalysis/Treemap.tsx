import { useMemo, type ReactNode } from "react";
import { hierarchy, treemap, treemapSquarify } from "d3-hierarchy";
import type { CodeFile } from "../../types";
import { formatInteger } from "../Viz";
import { areaOf, baseName, fileSize, type AreaInfo } from "./model";
import { tipHandlers } from "./tip";

interface Datum {
  id: string;
  area?: AreaInfo;
  file?: CodeFile;
  children?: Datum[];
}

interface TreemapProps {
  width: number;
  height: number;
  files: CodeFile[];
  areas: AreaInfo[];
  /** The id of the area that fills the map, or `null` for all the areas. */
  zoom: string | null;
  fill: (file: CodeFile, area: string) => string;
  tip: (file: CodeFile) => ReactNode;
  selected: string | null;
  focusArea: string | null;
  focusFile: string | null;
  onZoom: (area: string | null) => void;
  onSelect: (path: string) => void;
}

/** Chapter 1: each file is a tile, its surface is its number of lines, the areas are the groups. */
export function Treemap({ width, height, files, areas, zoom, fill, tip, selected, focusArea, focusFile, onZoom, onSelect }: TreemapProps) {
  const layout = useMemo(() => {
    const known = new Set(areas.map((area) => area.id));
    const groups: Datum[] = areas
      .filter((area) => zoom === null || area.id === zoom)
      .map((area) => ({
        id: area.id,
        area,
        children: files.filter((file) => areaOf(file, known) === area.id && fileSize(file) > 0).map((file) => ({ id: file.path, file })),
      }))
      .filter((group) => (group.children?.length ?? 0) > 0);
    const root = hierarchy<Datum>({ id: "root", children: groups })
      .sum((datum) => (datum.file ? fileSize(datum.file) : 0))
      .sort((a, b) => (b.value ?? 0) - (a.value ?? 0));
    return treemap<Datum>()
      .size([width, height])
      .paddingOuter(2)
      .paddingTop((node) => (node.depth === 1 ? 20 : 0))
      .paddingInner(2)
      .round(true)
      .tile(treemapSquarify.ratio(1.3))(root);
  }, [areas, files, zoom, width, height]);

  return (
    <div className="lt-ca-map" style={{ width, height }} role="group" aria-label="Code map: each tile is a file, the surface of the tile is the number of lines">
      {(layout.children ?? []).map((group) => {
        const area = group.data.area;
        if (!area) return null;
        return (
          <div
            key={area.id}
            className="lt-ca-area"
            data-focus={focusArea === area.id || undefined}
            data-dim={(focusArea !== null && focusArea !== area.id) || undefined}
            style={{ left: group.x0, top: group.y0, width: group.x1 - group.x0, height: group.y1 - group.y0 }}
          >
            <button
              type="button"
              className="lt-ca-area-head"
              style={{ color: area.color }}
              onClick={() => onZoom(zoom === area.id ? null : area.id)}
              aria-label={zoom === area.id ? `Show all the areas` : `Zoom into ${area.name}, ${formatInteger(group.value ?? 0)} lines`}
            >
              <span className="lt-ca-area-name">{area.name}</span>
              {group.x1 - group.x0 > 150 && <span className="lt-ca-area-lines">{formatInteger(group.value ?? 0)}</span>}
            </button>
          </div>
        );
      })}
      {layout.leaves().map((leaf) => {
        const file = leaf.data.file;
        const area = leaf.parent?.data.area;
        if (!file || !area) return null;
        const tileWidth = leaf.x1 - leaf.x0;
        const tileHeight = leaf.y1 - leaf.y0;
        return (
          <button
            key={file.path}
            type="button"
            className="lt-ca-tile"
            data-selected={selected === file.path || undefined}
            data-focus={focusFile === file.path || undefined}
            data-dim={(focusArea !== null && focusArea !== area.id) || undefined}
            style={{ left: leaf.x0, top: leaf.y0, width: tileWidth, height: tileHeight, background: fill(file, area.id) }}
            aria-label={`${file.path}, ${formatInteger(fileSize(file))} lines, ${area.name}`}
            onClick={() => onSelect(file.path)}
            {...tipHandlers(() => tip(file))}
          >
            {tileWidth > 46 && tileHeight > 18 && <span className="lt-ca-tile-name">{baseName(file.path)}</span>}
            {tileWidth > 46 && tileHeight > 34 && <span className="lt-ca-tile-lines">{formatInteger(fileSize(file))}</span>}
          </button>
        );
      })}
    </div>
  );
}
