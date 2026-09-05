import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { InsightsView } from "../components/Insights/InsightsView";
import { getInsights } from "../lib/commands";
import { renderWithWorkspace } from "../test/testUtils";
import type { InsightsData } from "../types";

vi.mock("../lib/commands", () => ({ getInsights: vi.fn() }));

const empty: InsightsData = {
  generated_at: "2026-09-05T12:00",
  activity: { buckets: [], span_days: 0, denominator: 0, enough: false },
  lead_time: { milestones: [], excluded: [], median_days: null, denominator: 0, low_confidence: 0 },
  stalled: { blocked_tasks: [], active: [], stalled_after_days: 21 },
  actors: { actors: [], denominator: 0 },
  cadence: { last_entry: null, hours_since_last: null, longest_gap_hours: null, longest_gap_from: null, longest_gap_to: null, enough: false },
  delegation: null,
  worktrees: null,
  reliability: { log_lines_parsed: 0, unparseable_timestamps: 0, milestones_total: 0, milestones_without_created: 0, done_without_logged_transition: 0, malformed_milestones: 0, notes: [] },
};

const busy: InsightsData = {
  generated_at: "2026-09-05T12:00",
  activity: {
    buckets: [
      { day: "2026-09-01", total: 2, by_kind: [{ kind: "lead", count: 1 }, { kind: "operator", count: 1 }] },
      { day: "2026-09-02", total: 3, by_kind: [{ kind: "lead", count: 2 }, { kind: "sub", count: 1 }] },
      { day: "2026-09-04", total: 1, by_kind: [{ kind: "lead", count: 1 }] },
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
    excluded: [{ id: "M-03", reason: "no valid created date" }],
    median_days: 9.2,
    denominator: 3,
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
  delegation: null,
  worktrees: null,
  reliability: { log_lines_parsed: 6, unparseable_timestamps: 1, milestones_total: 4, milestones_without_created: 1, done_without_logged_transition: 1, malformed_milestones: 0, notes: ["1 log line(s) with an unparseable timestamp are excluded from activity, actor split and cadence."] },
};

describe("InsightsView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("renders per-section empty states with no chart on an empty log", async () => {
    vi.mocked(getInsights).mockResolvedValue(empty);
    const { container } = renderWithWorkspace(<InsightsView />);
    await screen.findByText(/No log entries yet/);
    expect(screen.getByText("No milestone is done yet.")).toBeDefined();
    expect(screen.getByText("No blocked task and no active milestone.")).toBeDefined();
    expect(screen.getByText("Nobody has logged anything yet.")).toBeDefined();
    expect(screen.getByText("No timestamped entry yet.")).toBeDefined();
    expect(container.querySelector("svg.lt-insights-chart")).toBeNull();
    // Hidden without data; unknown is never a zero.
    expect(screen.queryByText(/Delegation ·/)).toBeNull();
    expect(screen.queryByText("Worktrees")).toBeNull();
    expect(screen.getByText(/Log lines parsed/)).toBeDefined();
  });

  it("draws the chart and states every denominator, exclusion and confidence", async () => {
    vi.mocked(getInsights).mockResolvedValue(busy);
    const { container } = renderWithWorkspace(<InsightsView />);
    await screen.findByText(/Activity over time · 6 timestamped entries over 4 days/);
    expect(container.querySelector("svg.lt-insights-chart")).not.toBeNull();
    expect(container.querySelectorAll("svg.lt-insights-chart rect").length).toBe(5);
    expect(screen.getByText(/Milestone lead time · 2 of 3 done milestones/)).toBeDefined();
    expect(screen.getByText(/median 9.2 days/)).toBeDefined();
    expect(screen.getByText("lower confidence")).toBeDefined();
    expect(screen.getByText(/Excluded 1: M-03 \(no valid created date\)/)).toBeDefined();
    expect(screen.getByText(/stalled · 35 days/)).toBeDefined();
    expect(screen.getByText("waiting on key")).toBeDefined();
    expect(screen.getByLabelText("lead: 4 of 6 entries")).toBeDefined();
    expect(screen.getByText(/2026-09-04T18:00 · 12 h ago/)).toBeDefined();
    expect(screen.getByText(/2.4 days · 2026-09-02T09:05 → 2026-09-04T18:00/)).toBeDefined();
    expect(screen.getByText(/1 with an unparseable timestamp, excluded/)).toBeDefined();
    expect(screen.getByText(/1 done without a logged transition/)).toBeDefined();
  });

  it("shows the delegation and worktree sections only once they have data", async () => {
    vi.mocked(getInsights).mockResolvedValue({
      ...busy,
      delegation: { total: 3, by_state: [{ key: "closed", count: 1 }, { key: "declined", count: 2 }], by_tier: [{ key: "research", count: 3 }], by_host: [{ key: "claude", count: 1 }], reworks: 1, context_not_reused: 1 },
      worktrees: { requests_in_worktrees: 1, distinct_worktrees: 1, requests_total: 3 },
    });
    renderWithWorkspace(<InsightsView />);
    await screen.findByText("Delegation · 3 requests");
    expect(screen.getByText("closed 1 · declined 2")).toBeDefined();
    expect(screen.getByText(/1 of 3 · 1 without reused context/)).toBeDefined();
    expect(screen.getByText("Worktrees")).toBeDefined();
    expect(screen.getByText("1 of 3 requests")).toBeDefined();
  });

  it("surfaces a failed computation instead of an empty page", async () => {
    vi.mocked(getInsights).mockRejectedValue("No workspace open");
    renderWithWorkspace(<InsightsView />);
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("No workspace open"));
  });
});
