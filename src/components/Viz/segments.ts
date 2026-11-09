import type { ReactNode } from "react";
import { formatInteger } from "./format";

/** One part of a `ProgressRing` or a `SegmentBar`. */
export interface Segment {
  label: string;
  value: number;
  /** A CSS colour, usually from `statusColor` or `seriesColor`. */
  color: string;
  /** A unique key when two segments have the same label, for example one segment per task. */
  key?: string;
  /** `ProgressRing` only: the tooltip of the segment, on pointer and on keyboard focus. */
  tooltip?: ReactNode;
  /** `ProgressRing` only: makes the segment a button. */
  onSelect?: () => void;
  /** `ProgressRing` only: the name of the segment button. Default: the label. */
  ariaLabel?: string;
}

/** `done 4, open 2, blocked 1`: the text of a segmented chart for assistive technology. */
export function describeSegments(segments: Segment[], format: (value: number) => string = formatInteger): string {
  return segments.map((segment) => `${segment.label} ${format(segment.value)}`).join(", ");
}

export function positiveSegments(segments: Segment[]): Segment[] {
  return segments.filter((segment) => Number.isFinite(segment.value) && segment.value > 0);
}
