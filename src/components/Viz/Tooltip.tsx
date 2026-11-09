import { useLayoutEffect, useRef, type ReactNode } from "react";
import { TOOLTIP_ID, useTooltipState } from "./tooltipStore";

const EDGE = 8;
const POINTER_GAP = 14;
const ELEMENT_GAP = 8;

/**
 * The one tooltip of the app. Mount it once, near the root. Targets open it
 * with `useTooltip`, or with `showTooltip` from chart code.
 */
export function TooltipLayer() {
  const tip = useTooltipState();
  const ref = useRef<HTMLDivElement | null>(null);

  // Position after layout, so the size of the content is known. The tooltip
  // stays inside the window.
  useLayoutEffect(() => {
    const node = ref.current;
    if (!node || !tip.open) return;
    const { width, height } = node.getBoundingClientRect();
    const gap = tip.anchor === "pointer" ? POINTER_GAP : ELEMENT_GAP;
    let left = tip.anchor === "pointer" ? tip.x + gap : tip.x - width / 2;
    let top = tip.y + gap;
    if (left + width > window.innerWidth - EDGE) {
      left = tip.anchor === "pointer" ? tip.x - gap - width : window.innerWidth - EDGE - width;
    }
    if (top + height > window.innerHeight - EDGE) top = tip.y - gap - height;
    left = Math.min(left, window.innerWidth - EDGE - width);
    top = Math.min(top, window.innerHeight - EDGE - height);
    node.style.left = `${Math.max(EDGE, left)}px`;
    node.style.top = `${Math.max(EDGE, top)}px`;
  }, [tip]);

  return (
    <div ref={ref} id={TOOLTIP_ID} role="tooltip" className="lt-tooltip" data-open={tip.open ? "true" : "false"}>
      {tip.open ? tip.content : null}
    </div>
  );
}

export interface TooltipRowsProps {
  title?: ReactNode;
  rows?: Array<[label: ReactNode, value: ReactNode]>;
  note?: ReactNode;
}

/** The usual tooltip content: a title, and rows of a label and a value. */
export function TooltipRows({ title, rows = [], note }: TooltipRowsProps) {
  return (
    <>
      {title !== undefined && <div className="lt-tooltip-title">{title}</div>}
      {rows.map(([label, value], index) => (
        <div className="lt-tooltip-row" key={index}>
          <span>{label}</span>
          <b>{value}</b>
        </div>
      ))}
      {note !== undefined && <div className="lt-tooltip-note">{note}</div>}
    </>
  );
}
