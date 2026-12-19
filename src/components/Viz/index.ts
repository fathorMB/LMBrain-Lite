/**
 * The shared visual components of LMBrain Lite. Their styles and the palette
 * tokens are in `src/styles/global.css` ("Viz" sections).
 *
 * Motion: a component animates only through the CSS duration variables
 * (`--dur-1`, `--dur-2`, `--dur-3`, `--dur`, `--dur-stagger`) or through
 * `useMotion()`. With motion off, each duration is 0.
 */
export { AnimatedNumber, DeltaChip } from "./AnimatedNumber";
export type { AnimatedNumberProps, DeltaChipProps, DeltaGood } from "./AnimatedNumber";
export { ChartFrame, Legend } from "./ChartFrame";
export type { ChartFrameProps, LegendItem } from "./ChartFrame";
export { ChipFilter, CHIP_ALL } from "./ChipFilter";
export type { ChipFilterProps, ChipOption } from "./ChipFilter";
export { DetailDrawer } from "./DetailDrawer";
export type { DetailDrawerProps, DrawerTab } from "./DetailDrawer";
export { EmptyState } from "./EmptyState";
export type { EmptyStateProps } from "./EmptyState";
export { KpiTile } from "./KpiTile";
export type { KpiTileProps } from "./KpiTile";
export { ProgressRing } from "./ProgressRing";
export type { ProgressRingProps } from "./ProgressRing";
export { SegmentBar } from "./SegmentBar";
export type { SegmentBarProps } from "./SegmentBar";
export { Skeleton } from "./Skeleton";
export type { SkeletonProps } from "./Skeleton";
export { Sparkline } from "./Sparkline";
export type { SparklineProps } from "./Sparkline";
export { TooltipLayer, TooltipRows } from "./Tooltip";
export type { TooltipRowsProps } from "./Tooltip";
export { formatCompact, formatInteger, formatPercent } from "./format";
export { GPU_EVENT, GPU_STORAGE_KEY, gpuReduced, installGpu, setGpuReduced, useGpuReduced } from "./gpu";
export { MOTION_EVENT, MOTION_STORAGE_KEY, applyMotionAttribute, installMotion, motionEnabled, useMotion } from "./motion";
export type { Motion } from "./motion";
export {
  ACTOR_HEX,
  SERIES_HEX,
  STATUS_HEX,
  actorColor,
  actorHex,
  actorKind,
  seriesColor,
  seriesHex,
  statusColor,
  statusHex,
} from "./palette";
export type { ActorName, StatusName } from "./palette";
export { describeSegments } from "./segments";
export type { Segment } from "./segments";
export { TOOLTIP_ID, hideTooltip, showTooltip, showTooltipFor, useTooltip, useTooltipState } from "./tooltipStore";
export type { TooltipState, TooltipTargetProps } from "./tooltipStore";
export { useElementSize } from "./useElementSize";
export type { ElementSize } from "./useElementSize";
