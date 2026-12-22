import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { scaleLinear } from "d3-scale";
import { area as areaShape, curveMonotoneX } from "d3-shape";
import { Icon } from "../Shared/Icon";
import { formatInteger, useElementSize } from "../Viz";
import { dataRuleChanges, type CodePoint } from "./model";

interface ScrubberProps {
  points: CodePoint[];
  index: number;
  playing: boolean;
  onIndex: (index: number) => void;
  onPlay: () => void;
}

const HEIGHT = 44;

/** The time control of the page: a small chart of the production code, one tick for each milestone, and play. */
export function Scrubber({ points, index, playing, onIndex, onPlay }: ScrubberProps) {
  const [ref, size] = useElementSize<HTMLDivElement>();
  const dragging = useRef(false);
  const width = size.width || 640;
  const last = Math.max(points.length - 1, 0);
  const totals = points.map((point) => point.snapshot.totals.prod_code);
  const x = scaleLinear([0, Math.max(last, 1)], [10, width - 10]);
  const y = scaleLinear([0, Math.max(...totals, 1)], [HEIGHT - 12, 4]);
  const shape = areaShape<number>()
    .x((_, position) => x(position))
    .y0(HEIGHT - 12)
    .y1((value) => y(value))
    .curve(curveMonotoneX)(totals);
  const point = points[index];

  const pick = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const span = box.width - 20;
    const ratio = span > 0 ? (event.clientX - box.left - 10) / span : 0;
    onIndex(Math.max(0, Math.min(last, Math.round(ratio * last))));
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next =
      event.key === "ArrowLeft" || event.key === "ArrowDown"
        ? index - 1
        : event.key === "ArrowRight" || event.key === "ArrowUp"
          ? index + 1
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? last
              : null;
    if (next === null) return;
    event.preventDefault();
    onIndex(Math.max(0, Math.min(last, next)));
  };

  return (
    <div className="lt-ca-scrub">
      <button type="button" className="lt-btn lt-btn--icon lt-ca-play" onClick={onPlay} aria-label={playing ? "Pause the history" : "Play the history"} aria-pressed={playing}>
        <Icon name={playing ? "pause" : "play"} />
      </button>
      <div className="lt-ca-scrub-now">
        <strong>{point?.label ?? "—"}</strong>
        <span>{point ? `${formatInteger(point.snapshot.totals.prod_code)} lines` : ""}</span>
      </div>
      <div
        ref={ref}
        className="lt-ca-scrub-track"
        role="slider"
        tabIndex={0}
        aria-label="Milestone"
        aria-valuemin={0}
        aria-valuemax={last}
        aria-valuenow={index}
        aria-valuetext={point ? `${point.label}, ${formatInteger(point.snapshot.totals.prod_code)} lines of production code` : undefined}
        onKeyDown={onKeyDown}
        onPointerDown={(event) => {
          dragging.current = true;
          event.currentTarget.setPointerCapture?.(event.pointerId);
          pick(event);
        }}
        onPointerMove={(event) => {
          if (dragging.current) pick(event);
        }}
        onPointerUp={() => {
          dragging.current = false;
        }}
        onPointerCancel={() => {
          dragging.current = false;
        }}
      >
        <svg width={width} height={HEIGHT} aria-hidden="true">
          <path className="lt-ca-scrub-area" d={shape ?? ""} />
          {points.map((item, position) => (
            <line key={item.key} className="lt-ca-scrub-tick" data-past={position <= index || undefined} x1={x(position)} x2={x(position)} y1={HEIGHT - 10} y2={HEIGHT - 3} />
          ))}
          {dataRuleChanges(points).map((position) => (
            <line key={position} className="lt-ca-scrub-rule" x1={x(position - 0.5)} x2={x(position - 0.5)} y1={2} y2={HEIGHT - 3} />
          ))}
          <g className="lt-ca-scrub-handle" style={{ transform: `translateX(${x(index)}px)` }}>
            <line x1={0} x2={0} y1={2} y2={HEIGHT - 2} />
            <circle cx={0} cy={y(totals[index] ?? 0)} r={5} />
          </g>
        </svg>
      </div>
      <div className="lt-ca-scrub-ends">
        <span>{points[0]?.label}</span>
        <span>{points[last]?.label}</span>
      </div>
    </div>
  );
}
