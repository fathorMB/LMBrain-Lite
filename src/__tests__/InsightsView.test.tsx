import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { InsightsView } from "../components/Insights/InsightsView";
import { ageHeat, ageShare, dailySeries, delta, entriesOfDay, heatmapCells, type AgeItem } from "../components/Insights/model";
import { takeRoadmapTarget } from "../components/Roadmap/target";
import { getInsights, getProjectLog } from "../lib/commands";
import { renderWithWorkspace } from "../test/testUtils";
import type { InsightsData } from "../types";

vi.mock("../lib/commands", () => ({ getInsights: vi.fn(), getProjectLog: vi.fn() }));

const pad = (value: number) => String(value).padStart(2, "0");
const dayOf = (daysAgo: number) => {
  const at = new Date(Date.now() - daysAgo * 86_400_000);
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
};

const empty: InsightsData = {
  generated_at: "2026-09-05T12:00",
  range_days: 30,
  totals: { entries: 0, active_days: 0, done_milestones: 0, median_lead_days: null },
  previous: { entries: 0, active_days: 0, done_milestones: 0, median_lead_days: null },
  activity: { buckets: [], span_days: 0, denominator: 0, enough: false },
  lead_time: { milestones: [], excluded: [], median_days: null, denominator: 0, low_confidence: 0 },
  stalled: { blocked_tasks: [], active: [], stalled_after_days: 21 },
  actors: { actors: [], denominator: 0 },
  cadence: { last_entry: null, hours_since_last: null, longest_gap_hours: null, longest_gap_from: null, longest_gap_to: null, enough: false },
  reliability: { log_lines_parsed: 0, unparseable_timestamps: 0, milestones_total: 0, milestones_without_created: 0, done_without_logged_transition: 0, malformed_milestones: 0, notes: [] },
};

const busy: InsightsData = {
  generated_at: "2026-09-05T12:00",
  range_days: 30,
  totals: { entries: 6, active_days: 3, done_milestones: 2, median_lead_days: 9.2 },
  previous: { entries: 4, active_days: 4, done_milestones: 1, median_lead_days: 12 },
  activity: {
    buckets: [
      { day: dayOf(3), total: 2, by_kind: [{ kind: "lead", count: 1 }, { kind: "operator", count: 1 }] },
      { day: dayOf(2), total: 3, by_kind: [{ kind: "lead", count: 2 }, { kind: "sub", count: 1 }] },
      { day: dayOf(0), total: 1, by_kind: [{ kind: "lead", count: 1 }] },
    ],
    span_days: 4,
    denominator: 6,
    enough: true,
  },
  lead_time: {
    milestones: [
      { id: "M-01", title: "Login", created: "2026-09-01", done_at: "2026-09-14T09:00", days: 13.4, confidence: "logged" },
      { id: "M-02", title: "Search", created: "2026-09-03", done_at: "2026-09-08T00:00", days: 5, confidence: "updated-date" },
    ],
    excluded: [],
    median_days: 9.2,
    denominator: 2,
    low_confidence: 1,
  },
  stalled: {
    blocked_tasks: [{ milestone_id: "M-04", task_id: "T-02", title: "Deploy", reason: "waiting on key" }],
    active: [{ id: "M-04", title: "Release", last_entry: "2026-08-01T09:00", days_idle: 35, stalled: true }],
    stalled_after_days: 21,
  },
  actors: {
    actors: [
      { actor: "lead", kind: "lead", entries: 4, targets_touched: 3 },
      { actor: "sub:tests", kind: "sub", entries: 1, targets_touched: 1 },
      { actor: "operator", kind: "operator", entries: 1, targets_touched: 1 },
    ],
    denominator: 6,
  },
  cadence: { last_entry: "2026-09-04T18:00", hours_since_last: 12, longest_gap_hours: 56.9, longest_gap_from: "2026-09-02T09:05", longest_gap_to: "2026-09-04T18:00", enough: true },
  reliability: {
    log_lines_parsed: 6,
    unparseable_timestamps: 1,
    milestones_total: 4,
    milestones_without_created: 1,
    done_without_logged_transition: 1,
    malformed_milestones: 0,
    notes: ["Lead time excludes M-03: no valid created date."],
  },
};

const LOG = [
  { timestamp: `${dayOf(2)}T10:00`, by: "lead", target: "M-04/T-02", kind: "task", message: "blocked: waiting on key — Deploy" },
  { timestamp: `${dayOf(2)}T09:00`, by: "sub:tests", target: null, kind: "test", message: "41 passed" },
];

describe("Insights (#43)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    takeRoadmapTarget();
    vi.mocked(getProjectLog).mockResolvedValue(LOG);
  });

  it("shows the KPI row with the deltas against the range before", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    renderWithWorkspace(<InsightsView />);
    const entries = (await screen.findByText("Log entries")).closest(".lt-kpi") as HTMLElement;
    expect(entries).toHaveTextContent("+2");
    expect(entries).toHaveTextContent("vs the 30 days before");
    const lead = screen.getByText("Median lead time").closest(".lt-kpi") as HTMLElement;
    expect(lead.querySelector(".lt-delta--good")).not.toBeNull();
    expect(screen.getByText("Stalled").closest(".lt-kpi")).toHaveTextContent("2");
    expect(vi.mocked(getInsights)).toHaveBeenCalledWith(30);
  });

  it("asks the backend again for another range", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    renderWithWorkspace(<InsightsView />);
    await screen.findByText("Log entries");
    fireEvent.click(screen.getByRole("button", { name: "7 days" }));
    await waitFor(() => expect(vi.mocked(getInsights)).toHaveBeenLastCalledWith(7));
    fireEvent.click(screen.getByRole("button", { name: "All" }));
    await waitFor(() => expect(vi.mocked(getInsights)).toHaveBeenLastCalledWith(undefined));
  });

  it("draws the activity with a summary and moves the cursor with the keyboard", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    const { container } = renderWithWorkspace(<InsightsView />);
    const area = await screen.findByRole("slider", { name: /Activity by day\. 6 log entries/ });
    expect(container.querySelectorAll(".lt-ins-layer")).toHaveLength(4);
    fireEvent.keyDown(area, { key: "End" });
    fireEvent.keyDown(area, { key: "ArrowLeft" });
    fireEvent.keyDown(area, { key: "ArrowLeft" });
    expect(area.getAttribute("aria-valuetext")).toMatch(/: 3 entries$/);
    fireEvent.keyDown(area, { key: "Enter" });
    const day = await screen.findByText(/· 2 entries/);
    expect(day.closest(".lt-ins-day")).toHaveTextContent("41 passed");
    expect(container.querySelectorAll(".lt-heat-cell[aria-pressed='true']")).toHaveLength(1);
  });

  it("pins a day from the calendar", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    renderWithWorkspace(<InsightsView />);
    const calendar = await screen.findByRole("group", { name: /Calendar: 3 of \d+ days with log entries/ });
    const cells = within(calendar).getAllByRole("button", { name: /: 3 entries$/ });
    fireEvent.click(cells[0]!);
    expect(cells[0]).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByRole("button", { name: "Clear the day" }));
    expect(cells[0]).toHaveAttribute("aria-pressed", "false");
  });

  it("places the lead times with the median, and opens a milestone on the Roadmap", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    const { context } = renderWithWorkspace(<InsightsView />);
    const strip = await screen.findByRole("group", { name: "Lead time of 2 done milestones, median 9.2 days" });
    expect(within(strip).getByText("median 9.2d")).toBeDefined();
    const dot = within(strip).getByRole("button", { name: /M-02 Search: 5 days/ });
    expect(dot.getAttribute("class")).toContain("lt-lead-dot--low");
    fireEvent.keyDown(dot, { key: "Enter" });
    expect(context.navigateTo).toHaveBeenCalledWith("roadmap");
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-02", task: null });
  });

  it("lists what is stuck by age, with the blocked age from the log", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    renderWithWorkspace(<InsightsView />);
    const stuck = await screen.findByRole("region", { name: "What is stuck" });
    await waitFor(() => expect(within(stuck).getByRole("button", { name: /M-04\/T-02 Deploy: 2 days/ })).toBeDefined());
    const items = within(stuck).getAllByRole("button");
    expect(items[0]).toHaveAccessibleName(/M-04 Release: 35 days/);
  });

  it("shows the actor split as a donut with a segment for each actor", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    renderWithWorkspace(<InsightsView />);
    const donut = await screen.findByRole("group", { name: "Actor split of 6 entries" });
    expect(within(donut).getByRole("img", { name: "lead: 4 of 6 entries" })).toBeDefined();
    expect(within(donut).getByRole("img", { name: "sub:tests: 1 of 6 entries" })).toBeDefined();
  });

  it("keeps the reliability notes in a collapsible footnote", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    renderWithWorkspace(<InsightsView />);
    expect(await screen.findByText("What these numbers rest on")).toBeDefined();
    expect(screen.getByText(/1 with an unparseable timestamp, excluded/)).toBeDefined();
    expect(screen.getByText(/1 done without a logged transition/)).toBeDefined();
    expect(screen.getByText("Lead time excludes M-03: no valid created date.")).toBeDefined();
  });

  it("renders an empty state for each section on an empty log", async () => {
    vi.mocked(getInsights).mockResolvedValue(empty);
    const { container } = renderWithWorkspace(<InsightsView />);
    expect(await screen.findByText("No log entries in this range")).toBeDefined();
    expect(screen.getByText("No milestone was done in this range")).toBeDefined();
    expect(screen.getByText("Nothing is stuck")).toBeDefined();
    expect(screen.getByText("Nobody logged anything in this range")).toBeDefined();
    expect(screen.getByText("No timestamped entry yet.")).toBeDefined();
    expect(container.querySelector(".lt-ins-area")).toBeNull();
    expect(screen.queryByText(/Delegation/)).toBeNull();
    expect(screen.queryByText("Worktrees")).toBeNull();
  });

  it("surfaces a failed computation instead of an empty page", async () => {
    vi.mocked(getInsights).mockRejectedValue("No workspace open");
    renderWithWorkspace(<InsightsView />);
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("No workspace open"));
  });
});

describe("Insights model", () => {
  const today = new Date(2026, 8, 14, 12);

  it("fills every day of the range and splits by actor kind", () => {
    const points = dailySeries([{ day: "2026-09-12", total: 3, by_kind: [{ kind: "lead", count: 2 }, { kind: "robot", count: 1 }] }], 7, today);
    expect(points).toHaveLength(7);
    expect(points[0]!.day).toBe("2026-09-08");
    expect(points[4]).toMatchObject({ day: "2026-09-12", total: 3, lead: 2, other: 1 });
    expect(dailySeries([{ day: "2026-09-10", total: 1, by_kind: [] }], null, today)).toHaveLength(5);
  });

  it("lays the days out as a calendar with Monday on top", () => {
    const cells = heatmapCells(dailySeries([{ day: "2026-09-14", total: 4, by_kind: [] }, { day: "2026-09-13", total: 1, by_kind: [] }], 7, today));
    // 2026-09-08 is a Tuesday.
    expect(cells[0]).toMatchObject({ day: "2026-09-08", week: 0, weekday: 1, level: 0 });
    expect(cells[6]).toMatchObject({ day: "2026-09-14", week: 1, weekday: 0, level: 4 });
    expect(cells[5]!.level).toBe(1);
  });

  it("computes deltas, the day entries and the ageing of an item", () => {
    expect(delta(6, 4)).toBe(2);
    expect(delta(9.2, 12)).toBe(-2.8);
    expect(delta(5, null)).toBeUndefined();
    expect(entriesOfDay(LOG, dayOf(2))).toHaveLength(2);
    const item = (age: number | null): AgeItem => ({ key: String(age), label: "", title: "", detail: null, age, threshold: 10, milestone: "M-01", task: null });
    expect(ageHeat(item(5))).toBe(0);
    expect(ageHeat(item(10))).toBe(0.5);
    expect(ageHeat(item(20))).toBe(1);
    expect(ageShare(item(5), [item(5), item(20)])).toBe(0.25);
    expect(ageShare(item(null), [item(5)])).toBe(0);
  });
});
