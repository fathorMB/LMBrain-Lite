import type { MilestoneSummary, PerfData, PerfMeasurement } from "../types";

const milestones: MilestoneSummary[] = [
  { id: "M-01", title: "Bench views", status: "done", priority: 1, total: 3, done: 3, blocked: 0, progress: 1 },
  { id: "M-02", title: "District streaming", status: "done", priority: 2, total: 4, done: 4, blocked: 0, progress: 1 },
  { id: "M-03", title: "Steam Deck target", status: "done", priority: 3, total: 2, done: 2, blocked: 0, progress: 1 },
  { id: "M-04", title: "Harbor lights", status: "done", priority: 4, total: 5, done: 5, blocked: 0, progress: 1 },
  { id: "M-05", title: "60 FPS again", status: "active", priority: 5, total: 4, done: 2, blocked: 0, progress: 0.5 },
];

let sequence = 0;
function value(milestone: string, day: string, view: string, metric: string, percentile: string | null, key: string, amount: number): PerfMeasurement {
  sequence += 1;
  return {
    id: `P-${String(sequence).padStart(3, "0")}`, milestone, view, metric, percentile, key, value: amount,
    build: `b${100 + sequence}`, machine: "RTX 3060, 1440p", recorded: `2026-${day}T10:00:00+01:00`, by: "lead",
  };
}

const frame = (milestone: string, day: string, view: string, amount: number) => value(milestone, day, view, "frame_time_ms", "p95", "frame_time_p95_ms", amount);

/** The Performance page: `?mock&performance` for the full state, `?mock&performance=empty` for the empty state. */
export function perfFixture(empty = false): PerfData {
  if (empty) {
    return { budgets_found: false, reference_machine: "", budgets: [], triangle_budgets: {}, classes_without_mesh: [], history: [], measurements: [], milestones: [], problems: [] };
  }
  sequence = 0;
  return {
    budgets_found: true,
    reference_machine: "Desktop RTX 3060, Ryzen 5 5600X, 1440p",
    budgets: [
      { key: "frame_time_p95_ms", view: null, limit: 16.67, unit: "ms", minimum: false, code_metric: "perf.frame_p95" },
      { key: "frame_time_p95_ms", view: "harbor-dawn", limit: 20, unit: "ms", minimum: false, code_metric: null },
      { key: "memory_mb", view: null, limit: 4096, unit: "MB", minimum: false, code_metric: null },
      { key: "district_fps", view: null, limit: 60, unit: "fps", minimum: true, code_metric: null },
      { key: "load_s", view: null, limit: 8, unit: "s", minimum: false, code_metric: null },
    ],
    triangle_budgets: { prop: 10000, hero: 50000, building: 80000, foliage: 2500 },
    classes_without_mesh: ["ground_material"],
    history: [
      { key: "frame_time_p95_ms", view: null, from: 16.67, to: 33.3, reason: "The operator chose 30 FPS on the Steam Deck as the target.", by: "operator", changed: "2026-10-02T09:00:00+01:00", milestone: "M-03" },
      { key: "frame_time_p95_ms", view: "harbor-dawn", from: null, to: 20, reason: "The harbor has the heaviest lights. It gets its own limit.", by: "operator", changed: "2026-10-20T09:00:00+01:00", milestone: "M-04" },
      { key: "frame_time_p95_ms", view: null, from: 33.3, to: 16.67, reason: "60 FPS is the primary target again on the reference machine.", by: "operator", changed: "2026-11-15T09:00:00+01:00", milestone: "M-05" },
    ],
    measurements: [
      frame("M-01", "09-10", "district-a", 14.1),
      frame("M-01", "09-10", "menu", 6.2),
      frame("M-02", "09-28", "district-a", 19.4),
      frame("M-02", "09-28", "menu", 6.4),
      frame("M-03", "10-10", "district-a", 24.8),
      frame("M-03", "10-10", "menu", 6.1),
      frame("M-04", "10-30", "district-a", 21.3),
      frame("M-04", "10-30", "harbor-dawn", 22.6),
      frame("M-05", "11-20", "district-a", 15.9),
      frame("M-05", "11-20", "menu", 5.8),
      frame("M-05", "11-21", "harbor-dawn", 18.9),
      value("M-01", "09-10", "district-a", "memory_mb", null, "memory_mb", 2810),
      value("M-03", "10-10", "district-a", "memory_mb", null, "memory_mb", 3550),
      value("M-05", "11-20", "district-a", "memory_mb", null, "memory_mb", 4210),
      value("M-02", "09-28", "district-a", "district_fps", null, "district_fps", 58),
      value("M-04", "10-30", "district-a", "district_fps", null, "district_fps", 61),
      value("M-05", "11-20", "district-a", "district_fps", null, "district_fps", 63),
      value("M-04", "10-30", "boot", "load_ms", "p50", "load_p50_ms", 4200),
    ],
    milestones,
    problems: [],
  };
}
