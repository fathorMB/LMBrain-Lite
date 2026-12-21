import type { PerfBudget, PerfBudgetChange, PerfData, PerfMeasurement } from "../../types";

/** One point of a trend: the latest value of a view in one milestone. */
export interface TrendPoint {
  milestone: string;
  value: number;
  /** The budget that was in effect when the value was recorded. */
  limit: number | null;
  over: boolean;
  measurement: PerfMeasurement;
}

export interface TrendLine {
  view: string;
  points: TrendPoint[];
}

/** A budget, or a key without a budget, with the values that it checks. */
export interface BudgetSeries {
  id: string;
  key: string;
  /** The view of a view budget. `null` for a default budget. */
  view: string | null;
  budget: PerfBudget | null;
  unit: string;
  minimum: boolean;
  /** The milestones with a value, in id order. */
  milestones: string[];
  lines: TrendLine[];
  changes: PerfBudgetChange[];
  /** True when the latest value of a view is over its budget. */
  overNow: boolean;
}

export interface PerfTotals {
  budgets: number;
  overNow: number;
  measurements: number;
  changes: number;
}

const milestoneNumber = (id: string) => Number(id.replace(/^M-/, "")) || 0;

export function compareMilestones(left: string, right: string): number {
  return milestoneNumber(left) - milestoneNumber(right) || left.localeCompare(right);
}

export function isOver(value: number, limit: number | null, minimum: boolean): boolean {
  if (limit === null) return false;
  return minimum ? value < limit : value > limit;
}

/** Up to three decimals, without trailing zeros. */
export function formatValue(value: number, unit = ""): string {
  const text = Number.isInteger(value) ? String(value) : String(Number(value.toFixed(3)));
  return unit ? `${text} ${unit}` : text;
}

export function seriesTitle(series: Pick<BudgetSeries, "key" | "view">): string {
  return series.view ? `${series.key} · ${series.view}` : series.key;
}

const time = (value: string) => {
  const parsed = Date.parse(value);
  return Number.isNaN(parsed) ? 0 : parsed;
};

/** The changes of one budget: same key and same view. Oldest first. */
export function changesOf(history: PerfBudgetChange[], key: string, view: string | null): PerfBudgetChange[] {
  return history.filter((change) => change.key === key && (change.view ?? null) === view).sort((left, right) => time(left.changed) - time(right.changed));
}

/**
 * The limit at a time: start from the current limit and undo each change
 * that came later than the time.
 */
export function limitAt(current: number | null, changes: PerfBudgetChange[], when: string): number | null {
  let limit = current;
  const moment = time(when);
  for (const change of [...changes].sort((left, right) => time(right.changed) - time(left.changed))) {
    if (time(change.changed) > moment) limit = change.from;
  }
  return limit;
}

function findBudget(budgets: PerfBudget[], key: string, view: string): PerfBudget | null {
  return budgets.find((budget) => budget.key === key && budget.view === view) ?? budgets.find((budget) => budget.key === key && budget.view === null) ?? null;
}

/** The unit from the suffix of a budget key. */
export const unitOf = (key: string) => {
  if (key === "triangles") return "triangles";
  const suffix = key.includes("_") ? key.slice(key.lastIndexOf("_") + 1) : key;
  return ({ ms: "ms", s: "s", us: "µs", mb: "MB", kb: "KB", gb: "GB", fps: "fps" } as Record<string, string>)[suffix] ?? "";
};

/** One series for each budget and for each key that has values but no budget. */
export function buildSeries(data: PerfData): BudgetSeries[] {
  const groups = new Map<string, { key: string; view: string | null; budget: PerfBudget | null; values: PerfMeasurement[] }>();
  for (const budget of data.budgets) {
    groups.set(`${budget.key}|${budget.view ?? ""}`, { key: budget.key, view: budget.view, budget, values: [] });
  }
  for (const measurement of data.measurements) {
    const budget = findBudget(data.budgets, measurement.key, measurement.view);
    const id = budget ? `${budget.key}|${budget.view ?? ""}` : `${measurement.key}|`;
    const group = groups.get(id) ?? { key: measurement.key, view: null, budget: null, values: [] };
    group.values.push(measurement);
    groups.set(id, group);
  }
  const series: BudgetSeries[] = [];
  for (const [id, group] of groups) {
    const minimum = group.budget?.minimum ?? group.key.endsWith("fps");
    const changes = changesOf(data.history, group.key, group.view);
    const byView = new Map<string, Map<string, PerfMeasurement>>();
    for (const measurement of group.values) {
      const perMilestone = byView.get(measurement.view) ?? new Map<string, PerfMeasurement>();
      const previous = perMilestone.get(measurement.milestone);
      if (!previous || time(previous.recorded) <= time(measurement.recorded)) perMilestone.set(measurement.milestone, measurement);
      byView.set(measurement.view, perMilestone);
    }
    const lines: TrendLine[] = [...byView.entries()]
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([view, perMilestone]) => ({
        view,
        points: [...perMilestone.values()]
          .sort((left, right) => compareMilestones(left.milestone, right.milestone))
          .map((measurement) => {
            const limit = group.budget ? limitAt(group.budget.limit, changes, measurement.recorded) : null;
            return { milestone: measurement.milestone, value: measurement.value, limit, over: isOver(measurement.value, limit, minimum), measurement };
          }),
      }));
    const milestones = [...new Set(lines.flatMap((line) => line.points.map((point) => point.milestone)))].sort(compareMilestones);
    series.push({
      id,
      key: group.key,
      view: group.view,
      budget: group.budget,
      unit: group.budget?.unit ?? unitOf(group.key),
      minimum,
      milestones,
      lines,
      changes,
      overNow: lines.some((line) => line.points[line.points.length - 1]?.over ?? false),
    });
  }
  // Budgets over their limit first, then budgets with values, then by key.
  return series.sort(
    (left, right) =>
      Number(right.overNow) - Number(left.overNow) ||
      Number(right.lines.length > 0) - Number(left.lines.length > 0) ||
      left.key.localeCompare(right.key) ||
      (left.view ?? "").localeCompare(right.view ?? ""),
  );
}

export function perfTotals(data: PerfData, series: BudgetSeries[]): PerfTotals {
  return {
    budgets: data.budgets.length + Object.keys(data.triangle_budgets).length,
    overNow: series.filter((item) => item.overNow).length,
    measurements: data.measurements.length,
    changes: data.history.length,
  };
}

/** All views with a value, sorted. */
export function viewsOf(series: BudgetSeries[]): string[] {
  return [...new Set(series.flatMap((item) => item.lines.map((line) => line.view)))].sort();
}

export const STATE_OVER = "over";

/** The series that show a view, and only the series over budget when `state` is `over`. */
export function filterSeries(series: BudgetSeries[], view: string, state: string): BudgetSeries[] {
  return series
    .map((item) => {
      if (view === "all") return item;
      const lines = item.lines.filter((line) => line.view === view);
      return { ...item, lines, overNow: lines.some((line) => line.points[line.points.length - 1]?.over ?? false) };
    })
    .filter((item) => view === "all" || item.lines.length > 0 || item.view === view)
    .filter((item) => state !== STATE_OVER || item.overNow);
}

/** The history of all budgets, newest first. */
export function sortedHistory(history: PerfBudgetChange[]): PerfBudgetChange[] {
  return [...history].sort((left, right) => time(right.changed) - time(left.changed));
}

export function changeLabel(change: PerfBudgetChange): string {
  // A change of text: the reference machine, or an asset class with no mesh (1.4.0).
  if (change.from_text !== undefined || change.to_text !== undefined) {
    return `${change.from_text ?? "none"} → ${change.to_text ?? "none"}`;
  }
  const from = change.from === null ? "none" : formatValue(change.from);
  const to = change.to === null ? "removed" : formatValue(change.to);
  return `${from} → ${to}`;
}

export interface ChangeMarker {
  /** The marker goes between milestone `index - 1` and milestone `index`. */
  index: number;
  change: PerfBudgetChange;
}

/** Where each budget change goes on the trend: before the first milestone that was recorded later. */
export function changeMarkers(series: BudgetSeries): ChangeMarker[] {
  const first = series.milestones.map((milestone) => {
    const times = series.lines.flatMap((line) => line.points.filter((point) => point.milestone === milestone).map((point) => time(point.measurement.recorded)));
    return times.length ? Math.min(...times) : 0;
  });
  const markers: ChangeMarker[] = [];
  for (const change of series.changes) {
    const index = first.findIndex((moment) => moment > time(change.changed));
    if (index > 0) markers.push({ index, change });
  }
  return markers;
}

/** The budget line: the limit at each milestone of the trend. */
export function limitsByMilestone(series: BudgetSeries): Array<number | null> {
  return series.milestones.map((milestone) => {
    for (const line of series.lines) {
      const point = line.points.find((item) => item.milestone === milestone);
      if (point) return point.limit;
    }
    return series.budget?.limit ?? null;
  });
}

/** The date part of an RFC 3339 time. */
export function dayOf(value: string): string {
  return value.slice(0, 10);
}
