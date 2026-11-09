import { useMemo } from "react";
import type { CodeFile, CodeSnapshot } from "../../types";
import { Icon } from "../Shared/Icon";
import { EmptyState, formatInteger } from "../Viz";
import { areaOf, baseName, fileSize, signed, type AreaInfo, type CodePoint } from "./model";

interface DetailsPanelProps {
  path: string | null;
  points: CodePoint[];
  index: number;
  areas: AreaInfo[];
  /** The newest snapshot that has git or quality data. */
  detail: CodeSnapshot | null;
  onOpen: (path: string) => void;
  onDream: (file: CodeFile, point: CodePoint) => void;
}

const SPARK = { width: 292, height: 54, pad: 6 };

/** The share of the values that are smaller than `value`, as a percentage. */
function higherThan(values: number[], value: number): number {
  if (values.length === 0) return 0;
  return Math.round((values.filter((item) => item < value).length / values.length) * 100);
}

/** The data of the selected file: its size across the milestones, how it compares, its functions, and the actions. */
export function DetailsPanel({ path, points, index, areas, detail, onOpen, onDream }: DetailsPanelProps) {
  const history = useMemo(
    () => (path ? points.map((point) => point.snapshot.files.find((file) => file.path === path) ?? null) : []),
    [path, points],
  );
  const point = points[index];

  if (!path || !point) {
    return <EmptyState compact title="No file selected" hint="Select a file on the map, on the risk chart or on the coupling graph to see its data here." />;
  }

  const file = history[index] ?? null;
  const detailFile = detail?.files.find((item) => item.path === path) ?? null;
  const known = new Set(areas.map((area) => area.id));
  const shown = file ?? detailFile;
  const area = shown ? areas.find((item) => item.id === areaOf(shown, known)) : undefined;
  const sizes = history.map((item) => (item ? fileSize(item) : 0));
  const before = index > 0 ? (sizes[index - 1] ?? 0) : null;
  const size = sizes[index] ?? 0;

  const max = Math.max(...sizes, 1);
  const last = Math.max(sizes.length - 1, 1);
  const sx = (position: number) => SPARK.pad + (position / last) * (SPARK.width - SPARK.pad * 2);
  const sy = (value: number) => SPARK.height - SPARK.pad - (value / max) * (SPARK.height - SPARK.pad * 2);
  const line = sizes.map((value, position) => `${sx(position)},${sy(value)}`).join(" ");

  const all = detail?.files ?? [];
  const meters: Array<{ label: string; value: number; share: number }> = [];
  if (file) meters.push({ label: "Lines", value: size, share: higherThan(point.snapshot.files.map(fileSize), size) });
  if (detailFile?.commits !== undefined) {
    meters.push({
      label: "Commits",
      value: detailFile.commits,
      share: higherThan(all.flatMap((item) => (item.commits !== undefined ? [item.commits] : [])), detailFile.commits),
    });
  }
  if (detailFile?.max_cognitive !== undefined) {
    meters.push({
      label: "Max cognitive complexity",
      value: detailFile.max_cognitive,
      share: higherThan(all.flatMap((item) => (item.max_cognitive !== undefined ? [item.max_cognitive] : [])), detailFile.max_cognitive),
    });
  }
  const functions = [...(detailFile?.top_functions ?? [])].sort((a, b) => b.cognitive - a.cognitive).slice(0, 5);

  return (
    <div className="lt-ca-details">
      <div className="lt-ca-details-head">
        <h3 className="lt-ca-details-name">{baseName(path)}</h3>
        <div className="lt-ca-details-path">{path}</div>
        <div className="lt-ca-details-tags">
          {area && (
            <span className="lt-chip">
              <i className="lt-ca-swatch" style={{ background: area.color }} />
              {area.name}
            </span>
          )}
          {shown && <span className="lt-chip lt-chip--mono">{shown.language}</span>}
          {shown && shown.tests > 0 && <span className="lt-chip">{formatInteger(shown.tests)} tests</span>}
        </div>
      </div>

      {file ? (
        <>
          <div className="lt-ca-details-size">
            <strong>{formatInteger(size)}</strong> lines at {point.label}
            {before !== null && size !== before ? <span className="lt-ca-details-delta"> · {signed(size - before)}</span> : null}
          </div>
          {sizes.length > 1 && (
            <svg className="lt-ca-details-spark" width={SPARK.width} height={SPARK.height} viewBox={`0 0 ${SPARK.width} ${SPARK.height}`} role="img" aria-label={`Lines of the file at each milestone, from ${formatInteger(sizes[0] ?? 0)} to ${formatInteger(sizes[sizes.length - 1] ?? 0)}`}>
              <polyline points={line} />
              <circle cx={sx(index)} cy={sy(size)} r={4} />
            </svg>
          )}
        </>
      ) : (
        <p className="lt-ca-details-note">This file is not in the snapshot of {point.label}.</p>
      )}

      {meters.length > 0 && (
        <div className="lt-ca-meters">
          {meters.map((meter) => (
            <div key={meter.label} className="lt-ca-meter">
              <div className="lt-ca-meter-top">
                <span>{meter.label}</span>
                <strong>{formatInteger(meter.value)}</strong>
              </div>
              <div className="lt-ca-meter-bar" role="img" aria-label={`${meter.label}: higher than ${meter.share}% of the files`}>
                <i style={{ width: `${Math.max(meter.share, 2)}%` }} />
              </div>
              <div className="lt-ca-meter-note">higher than {meter.share}% of the files</div>
            </div>
          ))}
        </div>
      )}

      {functions.length > 0 && (
        <div className="lt-ca-functions">
          <div className="lt-ca-side-label">Most complex functions</div>
          <ul>
            {functions.map((item) => (
              <li key={`${item.name}:${item.line}`}>
                <code>{item.name}</code>
                <span>
                  line {item.line} · complexity {item.cognitive}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div className="lt-ca-details-actions">
        <button type="button" className="lt-btn" onClick={() => onOpen(path)}>
          <Icon name="open_in_new" size={14} />
          Open in editor
        </button>
        {shown && (
          <button type="button" className="lt-btn" onClick={() => onDream(shown, point)}>
            <Icon name="dreams" size={14} />
            Capture as dream
          </button>
        )}
      </div>
    </div>
  );
}
