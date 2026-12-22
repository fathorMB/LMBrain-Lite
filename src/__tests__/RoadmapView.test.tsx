import { beforeEach, describe, expect, it, vi } from "vitest";
import { createEvent, fireEvent, screen, waitFor, within } from "@testing-library/react";
import * as commands from "../lib/commands";
import { RoadmapView } from "../components/Roadmap/RoadmapView";
import { burnDown, journeyOrder, moveId, statusCounts, taskChanges, taskEventState, taskFlow } from "../components/Roadmap/model";
import { setRoadmapTarget, takeRoadmapTarget } from "../components/Roadmap/target";
import { takeVisualReviewTarget } from "../components/VisualReview/target";
import { visualReviewFixture } from "../dev/visualReviewFixture";
import { renderWithWorkspace } from "../test/testUtils";
import type { LogEntry, Milestone, Roadmap, TaskState } from "../types";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  getProjectLog: vi.fn(),
  getInsights: vi.fn(),
  getCodeHistory: vi.fn().mockResolvedValue([]),
  getCodeSnapshot: vi.fn().mockResolvedValue(null),
  approveLook: vi.fn(),
  requestMilestoneChanges: vi.fn(),
  getVisualReviews: vi.fn(),
}));

const mocked = vi.mocked(commands);

function milestone(id: string, status: string, priority: number, tasks: Array<[string, TaskState, string?]>, extra: Partial<Milestone> = {}): Milestone {
  const list = tasks.map(([tid, state, reason], line) => ({ id: tid, title: `Task ${tid}`, state, reason: reason ?? null, line }));
  const done = list.filter((t) => t.state === "done").length;
  const blocked = list.filter((t) => t.state === "blocked").length;
  const total = list.filter((t) => t.state !== "dropped").length;
  return {
    id, title: `Title ${id}`, status, priority, outcome: `Outcome ${id}`, tasks: list, path: `.lmbrain-lite/milestones/${id}.md`, created: "2026-09-01", updated: "2026-09-04",
    total, done, blocked, progress: total ? done / total : 0, malformed: false, ...extra,
  };
}

const entry = (timestamp: string, by: string, target: string | null, kind: string, message: string): LogEntry => ({ timestamp, by, target, kind, message });

/** Newest first, as the backend gives it. */
const LOG: LogEntry[] = [
  entry("2026-09-04T11:52", "lead", "M-02/T-03", "task", "blocked: needs a key — Deploy"),
  entry("2026-09-04T10:00", "lead", "M-02/T-02", "task", "done — Logout"),
  entry("2026-09-03T10:00", "lead", "M-02/T-04", "task", "added 'Rate limit'"),
  entry("2026-09-02T10:00", "lead", "M-02/T-01", "task", "done — Form"),
  entry("2026-09-02T09:00", "lead", "M-02/T-01", "task", "open — Form"),
  entry("2026-09-02T08:00", "lead", "M-02/T-01", "task", "done — Form"),
  entry("2026-09-01T09:00", "lead", "M-02", "milestone", "created 'Login' with 3 tasks (proposed)"),
];

const M01 = milestone("M-01", "done", 1, [["T-01", "done"], ["T-02", "done"]]);
const M02 = milestone("M-02", "active", 2, [["T-01", "done"], ["T-02", "done"], ["T-03", "blocked", "needs a key"], ["T-04", "open"]]);
const M03 = milestone("M-03", "proposed", 3, [["T-01", "open"]]);
const M04 = milestone("M-04", "approved", 4, [["T-01", "open"]]);
const M05 = milestone("M-05", "dropped", 5, []);
const ROADMAP: Roadmap = { title: "Roadmap", milestones: [M01, M02, M03, M04, M05], diagnostics: [] };

function renderRoadmap(roadmap: Roadmap = ROADMAP) {
  return renderWithWorkspace(<RoadmapView />, { state: { roadmap } });
}

const cards = () => screen.getAllByRole("article").map((card) => card.getAttribute("aria-label")?.split(" ")[0]);

describe("Roadmap (#40)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    takeRoadmapTarget();
    mocked.getProjectLog.mockResolvedValue(LOG);
    mocked.getInsights.mockResolvedValue({ lead_time: { milestones: [{ id: "M-01", title: "", created: "2026-08-20", done_at: "2026-08-24T10:00", days: 4.2, confidence: "logged" }] } } as never);
    mocked.approveLook.mockResolvedValue({} as never);
    mocked.requestMilestoneChanges.mockResolvedValue({} as never);
  });

  it("shows the journey lane in status order and scrolls to a card", () => {
    renderRoadmap();
    const lane = screen.getByRole("navigation", { name: "Journey: 1 of 5 milestones done" });
    const nodes = within(lane).getAllByRole("button");
    expect(nodes.map((node) => node.getAttribute("aria-label")?.split(" ")[0])).toEqual(["M-01", "M-02", "M-04", "M-03", "M-05"]);
    fireEvent.click(nodes[0]!);
    expect(screen.getByRole("article", { name: "M-01 Title M-01" }).querySelector(".lt-mscard-toggle")).toHaveAttribute("aria-expanded", "true");
  });

  it("shows and filters milestones that wait for operator review", () => {
    const review = milestone("M-06", "review", 6, [["T-01", "done"]]);
    renderRoadmap({ ...ROADMAP, milestones: [...ROADMAP.milestones, review] });
    fireEvent.click(screen.getByRole("button", { name: /^review 1$/i }));
    expect(cards()).toEqual(["M-06"]);
    expect(screen.getByRole("button", { name: /M-06 Title M-06, review, 100% done/ })).toBeVisible();
  });

  it("accepts a standard review and returns it with change notes", async () => {
    const review = milestone("M-06", "review", 6, [["T-01", "done"]]);
    const { context } = renderRoadmap({ ...ROADMAP, milestones: [review] });
    fireEvent.click(screen.getByRole("button", { name: "Accept" }));
    await waitFor(() => expect(mocked.approveLook).toHaveBeenCalledWith("M-06"));
    fireEvent.click(screen.getByRole("button", { name: "Request changes" }));
    const dialog = screen.getByRole("dialog", { name: "Request changes for M-06" });
    fireEvent.change(within(dialog).getByLabelText("Change notes"), { target: { value: "Clarify the failure state" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Request changes" }));
    await waitFor(() => expect(mocked.requestMilestoneChanges).toHaveBeenCalledWith("M-06", ["Clarify the failure state"]));
    expect(context.refreshWorkspaceData).toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  describe("the verdict in a gamedev project (#113)", () => {
    const missing = "A look, feel or audio task has no recorded review.";
    const renderGame = (review: Milestone) =>
      renderWithWorkspace(<RoadmapView />, {
        state: { roadmap: { ...ROADMAP, milestones: [M02, review] }, currentWorkspace: { path: "/game", name: "game", profile: "gamedev" } as never },
      });

    beforeEach(() => {
      mocked.getVisualReviews.mockResolvedValue(visualReviewFixture());
    });

    it("accepts a milestone without sensory tasks, or returns it with notes", async () => {
      renderGame(milestone("M-06", "review", 6, [["T-01", "done"]]));
      fireEvent.click(await screen.findByRole("button", { name: "Accept" }));
      await waitFor(() => expect(mocked.approveLook).toHaveBeenCalledWith("M-06"));
      expect(screen.queryByText(missing)).toBeNull();
      expect(screen.queryByRole("button", { name: "Open Visual review" })).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Request changes" }));
      const dialog = screen.getByRole("dialog", { name: "Request changes for M-06" });
      fireEvent.change(within(dialog).getByLabelText("Change notes"), { target: { value: "Save on exit" } });
      fireEvent.click(within(dialog).getByRole("button", { name: "Request changes" }));
      await waitFor(() => expect(mocked.requestMilestoneChanges).toHaveBeenCalledWith("M-06", ["Save on exit"]));
    });

    it("opens the visual review of a milestone that has one", async () => {
      const { context } = renderGame(milestone("M-07", "review", 7, [["T-01", "done"]]));
      expect(screen.queryByRole("button", { name: "Accept" })).toBeNull();
      fireEvent.click(await screen.findByRole("button", { name: "Open Visual review" }));
      expect(context.navigateTo).toHaveBeenCalledWith("visual-review");
      expect(takeVisualReviewTarget()).toBe("M-07");
      expect(screen.queryByRole("button", { name: "Accept" })).toBeNull();
    });

    it("tells that a sensory task has no review, and keeps the actions", async () => {
      const review = milestone("M-06", "review", 6, [["T-01", "done"]]);
      review.tasks[0]!.kind = "look";
      renderGame(review);
      expect(await screen.findByText(missing)).toBeVisible();
      expect(screen.getByRole("button", { name: "Accept" })).toBeVisible();
      expect(screen.getByRole("button", { name: "Request changes" })).toBeVisible();
    });

    it("keeps the actions when the reviews cannot be read", async () => {
      mocked.getVisualReviews.mockRejectedValue(new Error("no access"));
      const review = milestone("M-06", "review", 6, [["T-01", "done"]]);
      review.tasks[0]!.kind = "look";
      renderGame(review);
      expect(await screen.findByRole("button", { name: "Accept" })).toBeVisible();
      expect(screen.getByText("The review records cannot be read: no access")).toBeVisible();
      expect(screen.queryByText(missing)).toBeNull();
    });

    it("names an unreadable record in place of a missing review", async () => {
      mocked.getVisualReviews.mockResolvedValue({ ...visualReviewFixture(true), unreadable: ["look/reviews/VR-bad.json"] });
      const review = milestone("M-06", "review", 6, [["T-01", "done"]]);
      review.tasks[0]!.kind = "look";
      renderGame(review);
      expect(await screen.findByText("A review record cannot be read: look/reviews/VR-bad.json")).toBeVisible();
      expect(screen.queryByText(missing)).toBeNull();
    });
  });

  it("shows and filters waiting milestones with their reason", () => {
    const waiting = milestone("M-06", "waiting", 6, [["T-01", "open"]], { waiting_reason: "Market opens tomorrow" });
    renderRoadmap({ ...ROADMAP, milestones: [...ROADMAP.milestones, waiting] });
    expect(within(screen.getByRole("article", { name: "M-06 Title M-06" })).getByText("Market opens tomorrow")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: /^waiting 1$/i }));
    expect(cards()).toEqual(["M-06"]);
  });

  it("opens the active milestone with the task flow and the change time of each task", async () => {
    renderRoadmap();
    const card = screen.getByRole("article", { name: "M-02 Title M-02" });
    const blocked = within(card).getByRole("region", { name: "blocked tasks" });
    expect(within(blocked).getByText("needs a key")).toBeDefined();
    await waitFor(() => expect(within(card).getAllByRole("time").length).toBeGreaterThan(0));
    expect(within(card).getByRole("region", { name: "done tasks" }).querySelectorAll("li")).toHaveLength(2);
    expect(within(card).getByRole("img", { name: /Burn-down of M-02: 3 tasks to do on .*, 2 now/ })).toBeDefined();
  });

  it("shows the lead time of a done milestone", async () => {
    renderRoadmap();
    const card = screen.getByRole("article", { name: "M-01 Title M-01" });
    await waitFor(() => expect(within(card).getByText(/lead time 4\.2 d/)).toBeDefined());
  });

  it("shows dropped tasks with their reason and excludes them from progress and open work", () => {
    const active = milestone("M-02", "active", 2, [
      ["T-01", "done"],
      ["T-02", "open"],
      ["T-03", "dropped", "The new adapter replaces it."],
    ]);
    renderRoadmap({ ...ROADMAP, milestones: [active] });
    const card = screen.getByRole("article", { name: "M-02 Title M-02" });
    const dropped = within(card).getByRole("region", { name: "dropped tasks" });
    expect(within(dropped).getByText("Task T-03")).toBeVisible();
    expect(within(dropped).getByText("The new adapter replaces it.")).toBeVisible();
    const open = within(card).getByRole("region", { name: "open tasks" });
    expect(within(open).getAllByRole("listitem")).toHaveLength(1);
    expect(within(open).queryByText("Task T-03")).toBeNull();
    expect(within(card).getByText("1/2")).toBeVisible();
    expect(screen.getByRole("button", { name: /M-02 Title M-02, active, 50% done/ })).toBeVisible();
  });

  it("approves only after the confirmation, then glows", async () => {
    const { context } = renderRoadmap();
    const card = screen.getByRole("article", { name: "M-03 Title M-03" });
    fireEvent.click(within(card).getByRole("button", { name: "Approve" }));
    expect(context.approveMilestone).not.toHaveBeenCalled();
    const dialog = within(card).getByRole("alertdialog", { name: "Approve M-03?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Approve M-03" }));
    await waitFor(() => expect(context.approveMilestone).toHaveBeenCalledWith("M-03"));
    await waitFor(() => expect(card).toHaveClass("lt-mscard--glow"));
    expect(context.showToast).toHaveBeenCalledWith("M-03 approved. The lead can start it.");
  });

  it("cancels the approval", () => {
    const { context } = renderRoadmap();
    const card = screen.getByRole("article", { name: "M-03 Title M-03" });
    fireEvent.click(within(card).getByRole("button", { name: "Approve" }));
    fireEvent.click(within(card).getByRole("button", { name: "Cancel" }));
    expect(within(card).queryByRole("alertdialog")).toBeNull();
    expect(context.approveMilestone).not.toHaveBeenCalled();
  });

  it("reorders with the buttons and with drag and drop", async () => {
    const { context } = renderRoadmap();
    fireEvent.click(screen.getByRole("button", { name: "Move M-03 up" }));
    await waitFor(() => expect(context.reorderMilestones).toHaveBeenCalledWith(["M-01", "M-03", "M-02", "M-04", "M-05"]));

    const grip = screen.getByRole("article", { name: "M-05 Title M-05" }).querySelector(".lt-mscard-grip")!;
    const target = screen.getByRole("article", { name: "M-01 Title M-01" });
    const dataTransfer = { setData: vi.fn(), setDragImage: vi.fn(), effectAllowed: "" };
    vi.spyOn(target, "getBoundingClientRect").mockReturnValue({ top: 0, height: 100 } as DOMRect);
    // jsdom has no DragEvent, so the pointer position is set on the event by hand.
    const at = (event: Event) => Object.defineProperty(event, "clientY", { value: 10 });
    fireEvent.dragStart(grip, { dataTransfer });
    fireEvent(target, at(createEvent.dragOver(target, { dataTransfer })));
    fireEvent(target, at(createEvent.drop(target, { dataTransfer })));
    await waitFor(() => expect(context.reorderMilestones).toHaveBeenLastCalledWith(["M-05", "M-01", "M-02", "M-03", "M-04"]));
  });

  it("filters by status and then does not offer to reorder", () => {
    renderRoadmap();
    fireEvent.click(screen.getByRole("button", { name: /^approved/ }));
    expect(cards()).toEqual(["M-04"]);
    expect(screen.queryByRole("button", { name: /Move M-04/ })).toBeNull();
    expect(screen.getByText("Show all milestones to change the order.")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: /^All/ }));
    expect(cards()).toHaveLength(5);
  });

  it("opens the milestone and marks the task that Pulse links to", async () => {
    setRoadmapTarget("M-02", "T-03");
    renderRoadmap();
    await waitFor(() => expect(document.querySelector('[data-task="M-02/T-03"]')).toHaveClass("lt-task--target"));
  });

  it("explains the empty roadmap", () => {
    renderRoadmap({ title: "Roadmap", milestones: [], diagnostics: [] });
    expect(screen.getByText("No milestones yet")).toBeDefined();
    expect(screen.queryByRole("navigation")).toBeNull();
  });
});

describe("Roadmap model", () => {
  it("reads the state of a task log line", () => {
    expect(taskEventState("done — Form")).toBe("done");
    expect(taskEventState("blocked: needs a key — Deploy")).toBe("blocked");
    expect(taskEventState("dropped: The new adapter replaces it. — Old adapter")).toBe("dropped");
    expect(taskEventState("open — Form")).toBe("open");
    expect(taskEventState("added 'Rate limit'")).toBe("added");
    expect(taskEventState("renamed")).toBeNull();
  });

  it("replays the burn-down and ends on the current state", () => {
    expect(burnDown(M02, LOG).map((point) => point.open)).toEqual([3, 2, 3, 2, 3, 2, 2]);
    // Without a log: the creation date and the current state only.
    expect(burnDown(M02, [])).toEqual([
      { at: "2026-09-01", open: 4 },
      { at: "2026-09-04", open: 2 },
    ]);
  });

  it("finds when each task last changed", () => {
    const changes = taskChanges(M02, LOG);
    expect(changes.get("T-01")).toBe("2026-09-02T10:00");
    expect(changes.get("T-03")).toBe("2026-09-04T11:52");
  });

  it("removes dropped work from the burn-down and restores it when it reopens", () => {
    const active = milestone("M-02", "active", 2, [["T-01", "open"], ["T-02", "dropped", "The plan changed."]]);
    const log = [
      entry("2026-09-04T10:00", "lead", "M-02/T-02", "task", "dropped: The plan changed. — Adapter"),
      entry("2026-09-03T10:01", "lead", "M-02/T-01", "task", "open — Tests"),
      entry("2026-09-03T10:00", "lead", "M-02/T-01", "task", "dropped: The plan changed. — Tests"),
      entry("2026-09-02T10:00", "lead", "M-02/T-01", "task", "done — Tests"),
    ];
    expect(burnDown(active, log).map((point) => point.open)).toEqual([2, 1, 1, 2, 1]);
    expect(taskChanges(active, log).get("T-02")).toBe("2026-09-04T10:00");
  });

  it("orders the journey, counts the statuses, groups the tasks and moves ids", () => {
    expect(journeyOrder([M05, M03, M04, M02, M01]).map((m) => m.id)).toEqual(["M-01", "M-02", "M-04", "M-03", "M-05"]);
    expect(statusCounts(ROADMAP.milestones)).toEqual({ done: 1, active: 1, proposed: 1, approved: 1, dropped: 1 });
    expect(taskFlow(M02.tasks).map((group) => [group.state, group.tasks.length])).toEqual([["blocked", 1], ["open", 1], ["done", 2]]);
    expect(moveId(["a", "b", "c"], "c", 0)).toEqual(["c", "a", "b"]);
    expect(moveId(["a", "b", "c"], "a", 9)).toEqual(["b", "c", "a"]);
  });
});
