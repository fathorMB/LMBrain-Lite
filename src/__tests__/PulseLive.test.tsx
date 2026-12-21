import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { ProjectPulse } from "../components/Pulse/ProjectPulse";
import { LogFeed } from "../components/Pulse/PulseSections";
import { activityDays, blockedSince, diagnosticCounts, firstProposed, kindIcon, milestoneTimes, upNext } from "../components/Pulse/model";
import { takeRoadmapTarget } from "../components/Roadmap/target";
import { renderWithWorkspace } from "../test/testUtils";
import type { Diagnostic, LogEntry, Milestone, MilestoneSummary, ProjectDigest } from "../types";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  PEERING_EVENT: "peering-changed",
  getPeeringDigest: vi.fn().mockResolvedValue({ mode: "off" }),
  getInsights: vi.fn().mockResolvedValue({ activity: { buckets: [] } }),
  getProjectLog: vi.fn().mockResolvedValue([]),
  getMcpStatus: vi.fn().mockResolvedValue(null),
  getCodeHistory: vi.fn().mockResolvedValue([]),
  getCodeSnapshot: vi.fn().mockResolvedValue(null),
  getWikiTree: vi.fn().mockResolvedValue(null),
  getCodeIndexStatus: vi.fn().mockResolvedValue(null),
  getKitMigrationPreview: vi.fn().mockResolvedValue(null),
}));

const entry = (timestamp: string, by: string, target: string | null, kind: string, message: string): LogEntry => ({ timestamp, by, target, kind, message });

const LOG: LogEntry[] = [
  entry("2026-09-04T11:52", "lead", "M-02/T-03", "task", "blocked: needs a secret — Deploy"),
  entry("2026-09-04T11:44", "sub:tests", "M-02", "test", "vitest 41 passed"),
  entry("2026-09-04T10:00", "lead", "M-02/T-01", "task", "done — Form"),
  entry("2026-09-01T09:00", "operator", "M-02", "status", "approved -> active"),
  entry("2026-08-30T09:00", "lead", "M-02", "milestone", "created 'Login'"),
];

const ACTIVE: Milestone = {
  id: "M-02", title: "Login", status: "active", priority: 1, outcome: "Users can sign in.", path: ".lmbrain-lite/milestones/M-02.md", created: "2026-08-30", updated: "2026-09-04",
  tasks: [
    { id: "T-01", title: "Form", state: "done", reason: null, line: 0 },
    { id: "T-02", title: "Logout", state: "open", reason: null, line: 1 },
    { id: "T-03", title: "Deploy", state: "blocked", reason: "needs a secret", line: 2 },
  ],
  total: 3, done: 1, blocked: 1, progress: 1 / 3, malformed: false,
};

const summary = (id: string, status: string, priority: number): MilestoneSummary => ({ id, title: `Title ${id}`, status, priority, total: 2, done: 0, blocked: 0, progress: 0 });

const diagnostic = (id: string, severity: Diagnostic["severity"]): Diagnostic => ({
  schema_version: "1", id, code: id, severity, artifact_id: null, path: null, message: `Message ${id}`, next_action: `Fix ${id}`, fixability: "manual",
});

function digest(overrides: Partial<ProjectDigest> = {}): ProjectDigest {
  return {
    project: "Atlas", kit_version: "1.0.0",
    milestones: [summary("M-01", "done", 1), { ...summary("M-02", "active", 2), total: 3, done: 1, blocked: 1 }, summary("M-05", "approved", 5), summary("M-03", "approved", 3), summary("M-04", "proposed", 4)],
    active_milestone: ACTIVE, active_milestones: [ACTIVE], next_milestone: summary("M-03", "approved", 3), open_tasks: [],
    blocked_tasks: [{ milestone_id: "M-02", task_id: "T-03", title: "Deploy", state: "blocked", reason: "needs a secret" }],
    recent_log: LOG, note: null, diagnostics: [diagnostic("D-1", "error"), diagnostic("D-2", "warning"), diagnostic("D-3", "warning")],
    total_tasks: 7, done_tasks: 1, progress: 1 / 7, memory: { total: 0, active: 0, recent: [] }, writing_rules: "", kit_feedback_rule: "",
    ...overrides,
  };
}

function renderPulse(pulse: ProjectDigest = digest()) {
  return renderWithWorkspace(<ProjectPulse />, { state: { pulseData: pulse } });
}

describe("Pulse (#39)", () => {
  it("shows every active milestone", () => {
    const second = { ...ACTIVE, id: "M-04", title: "Parallel work" };
    renderPulse(digest({ active_milestones: [ACTIVE, second] }));
    expect(screen.getByText("Login")).toBeDefined();
    expect(screen.getByText("Parallel work")).toBeDefined();
  });

  it("shows milestones that wait for operator review", () => {
    const review = { ...ACTIVE, id: "M-03", title: "Review the look", status: "review" };
    renderPulse(digest({ active_milestone: null, active_milestones: [], review_milestones: [review] }));
    expect(screen.getByText("Review the look")).toBeVisible();
    expect(screen.getByText("Operator review")).toBeVisible();
  });

  beforeEach(() => {
    vi.clearAllMocks();
    takeRoadmapTarget();
  });

  it("shows the blocked tasks as an alert band that opens the task on the Roadmap", async () => {
    const { context } = renderPulse();
    const band = screen.getByRole("alert", { name: "1 blocked task" });
    expect(within(band).getByText("needs a secret")).toBeDefined();
    fireEvent.click(within(band).getByRole("button"));
    expect(context.navigateTo).toHaveBeenCalledWith("roadmap");
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-02", task: "T-03" });
    await waitFor(() => expect(within(band).getByText(/^blocked /)).toBeDefined());
  });

  it("hides the band when nothing is blocked", () => {
    renderPulse(digest({ blocked_tasks: [] }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("draws one ring segment per task; a segment has a tooltip on focus and opens the task", () => {
    const { context } = renderPulse();
    const ring = screen.getByRole("group", { name: "Tasks of M-02: 1 done, 1 open, 1 blocked" });
    const segments = within(ring).getAllByRole("button");
    expect(segments).toHaveLength(3);
    const blocked = within(ring).getByRole("button", { name: "T-03 Deploy, blocked. Open it on the Roadmap" });
    fireEvent.focus(blocked);
    expect(blocked).toHaveAttribute("aria-describedby", "lt-tooltip");
    fireEvent.keyDown(blocked, { key: "Enter" });
    expect(context.navigateTo).toHaveBeenCalledWith("roadmap");
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-02", task: "T-03" });
  });

  it("shows a dropped task outside the progress ring and opens it on the Roadmap", async () => {
    const active = {
      ...ACTIVE,
      tasks: [
        ...ACTIVE.tasks,
        { id: "T-04", title: "Old adapter", state: "dropped" as const, reason: "The new adapter replaces it.", line: 3 },
      ],
    };
    const { context } = renderPulse(digest({
      active_milestone: active,
      active_milestones: [active],
    }));
    const ring = screen.getByRole("group", { name: "Tasks of M-02: 1 done, 1 open, 1 blocked" });
    expect(within(ring).getAllByRole("button")).toHaveLength(3);
    expect(within(ring).queryByRole("button", { name: /T-04/ })).toBeNull();
    const dropped = screen.getByRole("list", { name: "Dropped tasks" });
    expect(within(dropped).getByText("The new adapter replaces it.")).toBeVisible();
    fireEvent.click(within(dropped).getByRole("button", { name: "T-04 Old adapter, dropped. Open it on the Roadmap" }));
    await waitFor(() => expect(context.navigateTo).toHaveBeenCalledWith("roadmap"));
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-02", task: "T-04" });
  });

  it("shows the outcome and when the milestone started and last changed", () => {
    renderPulse();
    expect(screen.getByText("Users can sign in.")).toBeDefined();
    expect(screen.getByText(/^started /)).toBeDefined();
    expect(screen.getByText(/^last change /)).toBeDefined();
  });

  it("queues the approved milestones by priority and offers to approve the first proposed one", () => {
    const { context } = renderPulse();
    const next = screen.getByRole("region", { name: "Up next" });
    expect(within(next).getAllByRole("listitem").map((item) => item.textContent)).toEqual([expect.stringContaining("M-03"), expect.stringContaining("M-05")]);
    fireEvent.click(within(next).getByRole("button", { name: /Approve M-04/ }));
    expect(context.approveMilestone).toHaveBeenCalledWith("M-04");
  });

  it("shows the diagnostics as chips that expand to the list", () => {
    renderPulse();
    const health = screen.getByRole("region", { name: "Kit health" });
    const warnings = within(health).getByRole("button", { name: /2 warnings/ });
    expect(within(health).queryByText("Message D-2")).toBeNull();
    fireEvent.click(warnings);
    expect(warnings).toHaveAttribute("aria-expanded", "true");
    expect(within(health).getByText("Message D-2")).toBeDefined();
    expect(within(health).queryByText("Message D-1")).toBeNull();
  });

  it("says all clear without diagnostics, and shows the empty states of a new project", () => {
    renderPulse(digest({ active_milestone: null, active_milestones: [], milestones: [], recent_log: [], diagnostics: [], blocked_tasks: [], next_milestone: null }));
    expect(screen.getByText("All clear")).toBeDefined();
    expect(screen.getByText("Nothing is active")).toBeDefined();
    expect(screen.getByText("No log lines yet")).toBeDefined();
    expect(screen.getByText(/No approved milestones/)).toBeDefined();
  });
});

describe("Live log feed", () => {
  it("marks the entries that arrive after the first render", () => {
    const { container, rerender } = render(<LogFeed entries={LOG.slice(1)} onOpenRoadmap={() => {}} />);
    expect(container.querySelectorAll(".lt-feed-item--new")).toHaveLength(0);
    act(() => rerender(<LogFeed entries={LOG} onOpenRoadmap={() => {}} />));
    const fresh = container.querySelectorAll(".lt-feed-item--new");
    expect(fresh).toHaveLength(1);
    expect(fresh[0]).toHaveTextContent("blocked: needs a secret");
  });
});

describe("Pulse model", () => {
  it("fills the 14 days of activity, today last", () => {
    const today = new Date(2026, 8, 14, 10, 0);
    const days = activityDays([{ day: "2026-09-01", total: 3, by_kind: [] }, { day: "2026-09-14", total: 5, by_kind: [] }, { day: "2026-08-01", total: 9, by_kind: [] }], 14, today);
    expect(days).toHaveLength(14);
    expect(days[0]).toBe(3);
    expect(days[13]).toBe(5);
    expect(days.reduce((a, b) => a + b, 0)).toBe(8);
  });

  it("finds when the milestone started, when it changed, and when a task was blocked", () => {
    expect(milestoneTimes(ACTIVE, LOG)).toEqual({ started: "2026-09-01T09:00", lastChange: "2026-09-04T11:52" });
    expect(milestoneTimes(ACTIVE, [])).toEqual({ started: "2026-08-30", lastChange: null });
    expect(blockedSince({ milestone_id: "M-02", task_id: "T-03", title: "", state: "blocked", reason: null }, LOG)).toBe("2026-09-04T11:52");
    expect(blockedSince({ milestone_id: "M-02", task_id: "T-02", title: "", state: "blocked", reason: null }, LOG)).toBeNull();
  });

  it("orders the queue and counts the diagnostics", () => {
    const milestones = digest().milestones;
    expect(upNext(milestones).map((m) => m.id)).toEqual(["M-03", "M-05"]);
    expect(firstProposed(milestones)?.id).toBe("M-04");
    expect(diagnosticCounts(digest().diagnostics)).toEqual({ error: 1, warning: 2, info: 0 });
    expect(kindIcon("commit")).toBe("branch");
    expect(kindIcon("unknown")).toBe("pending");
  });
});
