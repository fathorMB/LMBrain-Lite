import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { VisualReviewCard } from "../components/Pulse/VisualReviewCard";
import { getVisualReviews } from "../lib/commands";
import { visualReviewFixture } from "../dev/visualReviewFixture";
import { takeRoadmapTarget } from "../components/Roadmap/target";
import { takeVisualReviewTarget } from "../components/VisualReview/target";
import { renderWithWorkspace } from "../test/testUtils";
import type { Milestone } from "../types";

vi.mock("../lib/commands", () => ({ getVisualReviews: vi.fn() }));

const reviewMilestone: Milestone = {
  id: "M-07", title: "Harbor look", status: "review", priority: 7, outcome: "The look matches.", tasks: [], path: "M-07.md",
  created: "2026-12-18", updated: "2026-12-18", total: 0, done: 0, blocked: 0, progress: 0, malformed: false,
};

function renderCard(profile: string) {
  return renderWithWorkspace(<VisualReviewCard />, {
    state: {
      currentWorkspace: { ...renderWithWorkspaceState(), profile },
      pulseData: { review_milestones: [reviewMilestone] } as never,
    },
  });
}

function renderWithWorkspaceState() {
  return {
    path: "/game", name: "game", kit_version: "1.2.0", health: "ok" as const, diagnostics: [], branch: "main", is_clean: true,
    milestone_count: 1, task_count: 2, active_milestone: null, project_kit_version: "1.2.0", bundled_kit_version: "1.2.0",
    bundled_kit_path: "/kit", kit_migration_status: "up-to-date", standard_project: null,
  };
}

describe("Pulse visual review card", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getVisualReviews).mockResolvedValue(visualReviewFixture());
  });

  it("shows waiting milestones and defects only for gamedev", async () => {
    const { context } = renderCard("gamedev");
    expect(screen.getByText("Waiting for your review")).toBeVisible();
    expect(await screen.findByText(/1 open defect recorded\./)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Open Visual review for M-07" }));
    expect(context.navigateTo).toHaveBeenCalledWith("visual-review");
    expect(takeVisualReviewTarget()).toBe("M-07");
  });

  it("sends a milestone without a visual review to the Roadmap (#113)", async () => {
    vi.mocked(getVisualReviews).mockResolvedValue(visualReviewFixture(true));
    const { context } = renderCard("gamedev");
    fireEvent.click(await screen.findByRole("button", { name: "Open Roadmap for M-07" }));
    expect(context.navigateTo).toHaveBeenCalledWith("roadmap");
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-07", task: null });
    expect(screen.queryByText(/open defect/)).toBeNull();
  });

  it("is absent for standard", () => {
    const { container } = renderCard("standard");
    expect(container).toBeEmptyDOMElement();
    expect(getVisualReviews).not.toHaveBeenCalled();
  });
});
