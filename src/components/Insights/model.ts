import type { ActivityBucket, ActorStat, LogEntry } from "../../types";
import { actorColor, seriesColor } from "../Viz";
import { localDay, parseLogTime } from "../../lib/logTime";

export interface RangeOption {
  value: string;
  label: string;
  days: number | null;
}

export const RANGES: RangeOption[] = [
  { value: "7", label: "7 days", days: 7 },
  { value: "30", label: "30 days", days: 30 },
  { value: "all", label: "All", days: null },
];

/** The actor kinds of the stacked chart, bottom to top. */
export const KINDS = ["lead", "sub", "operator", "other"] as const;
export type Kind = (typeof KINDS)[number];

export const KIND_LABEL: Record<Kind, string> = { lead: "lead", sub: "sub-agents", operator: "operator", other: "other" };

export interface DayPoint {
  day: string;
  total: number;
  lead: number;
  sub: number;
  operator: number;
  other: number;
}

const dayDate = (day: string) => {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y!, (m ?? 1) - 1, d ?? 1);
};

/**
 * One point for each calendar day, oldest first, with zeros for the days
 * without entries. With a range: the last `rangeDays` days up to `today`.
 * Without: from the first day with entries up to `today`.
 */
export function dailySeries(buckets: ActivityBucket[], rangeDays: number | null, today: Date = new Date()): DayPoint[] {
  const byDay = new Map(buckets.map((bucket) => [bucket.day, bucket]));
  const end = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  const first = buckets[0] ? dayDate(buckets[0].day) : end;
  const start = rangeDays ? new Date(end.getFullYear(), end.getMonth(), end.getDate() - (rangeDays - 1)) : first < end ? first : end;
  const points: DayPoint[] = [];
  for (let at = new Date(start); at <= end; at.setDate(at.getDate() + 1)) {
    const day = localDay(at);
    const bucket = byDay.get(day);
    const point: DayPoint = { day, total: bucket?.total ?? 0, lead: 0, sub: 0, operator: 0, other: 0 };
    for (const item of bucket?.by_kind ?? []) {
      const kind = (KINDS as readonly string[]).includes(item.kind) ? (item.kind as Kind) : "other";
      point[kind] += item.count;
    }
    points.push(point);
  }
  return points;
}

export interface HeatCell {
  day: string;
  total: number;
  /** 0 for no entry, then 1 to 4 by the share of the busiest day. */
  level: number;
  /** The column (week) and the row (0 = Monday). */
  week: number;
  weekday: number;
}

/** The days as a calendar: one column per week, Monday on top. */
export function heatmapCells(points: DayPoint[]): HeatCell[] {
  const max = Math.max(0, ...points.map((point) => point.total));
  const first = points[0] ? dayDate(points[0].day) : new Date();
  const offset = (first.getDay() + 6) % 7;
  return points.map((point, index) => {
    const position = index + offset;
    const level = point.total === 0 || max === 0 ? 0 : Math.min(4, Math.max(1, Math.ceil((point.total / max) * 4)));
    return { day: point.day, total: point.total, level, week: Math.floor(position / 7), weekday: position % 7 };
  });
}

/** `Sep 4` for a `YYYY-MM-DD` day. */
export function dayLabel(day: string): string {
  return dayDate(day).toLocaleDateString("en-US", { month: "short", day: "numeric" });
}

/** The log entries of one local day, newest first. */
export function entriesOfDay(log: LogEntry[], day: string): LogEntry[] {
  return log.filter((entry) => {
    const at = parseLogTime(entry.timestamp);
    return at ? localDay(at) === day : entry.timestamp.startsWith(day);
  });
}

/** `current - previous`, or undefined when there is nothing to compare with. */
export function delta(current: number | null | undefined, previous: number | null | undefined): number | undefined {
  if (current === null || current === undefined || previous === null || previous === undefined) return undefined;
  return Math.round((current - previous) * 10) / 10;
}

export interface AgeItem {
  key: string;
  label: string;
  title: string;
  detail: string | null;
  /** Days, or null when the age is not known. */
  age: number | null;
  /** The age in days past which the item is a problem. */
  threshold: number;
  milestone: string;
  task: string | null;
}

/** The share of the bar of an item: its age against the oldest item, at least the threshold. */
export function ageShare(item: AgeItem, items: AgeItem[]): number {
  const longest = Math.max(item.threshold, ...items.map((other) => other.age ?? 0));
  return item.age === null ? 0 : Math.min(1, item.age / longest);
}

/** 0 = amber, 1 = red: how far past its threshold the item is (red at twice the threshold). */
export function ageHeat(item: AgeItem): number {
  if (item.age === null) return 0;
  return Math.max(0, Math.min(1, (item.age - item.threshold) / item.threshold + (item.age >= item.threshold ? 0.5 : 0)));
}

/** The colour of an actor: the kind colour for lead and operator, a series colour for each sub-agent. */
export function actorSwatch(actor: ActorStat, subIndex: number): string {
  return actor.kind === "sub" ? seriesColor(subIndex + 2) : actor.kind === "other" ? "var(--dim)" : actorColor(actor.actor);
}
