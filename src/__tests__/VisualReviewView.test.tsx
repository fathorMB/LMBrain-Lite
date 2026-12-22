import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor } from "@testing-library/react";
import { VisualReviewView } from "../components/VisualReview/VisualReviewView";
import { addLookAnnotation, approveLook, getVisualReviews, requestLookChanges } from "../lib/commands";
import { lookMediaType } from "../lib/lookImage";
import { visualReviewFixture } from "../dev/visualReviewFixture";
import { setVisualReviewTarget } from "../components/VisualReview/target";
import { renderWithWorkspace } from "../test/testUtils";

vi.mock("../lib/commands", () => ({
  getVisualReviews: vi.fn(),
  addLookAnnotation: vi.fn(),
  approveLook: vi.fn(),
  requestLookChanges: vi.fn(),
}));

function renderPage(profile = "gamedev") {
  return renderWithWorkspace(<VisualReviewView />, {
    state: { currentWorkspace: { ...renderWithWorkspaceState(), profile } },
  });
}

function renderWithWorkspaceState() {
  return {
    path: "/game", name: "game", kit_version: "1.2.0", health: "ok" as const, diagnostics: [], branch: "main", is_clean: true,
    milestone_count: 1, task_count: 2, active_milestone: null, project_kit_version: "1.2.0", bundled_kit_version: "1.2.0",
    bundled_kit_path: "/kit", kit_migration_status: "up-to-date", standard_project: null,
  };
}

describe("Visual review", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getVisualReviews).mockResolvedValue(visualReviewFixture());
    vi.mocked(addLookAnnotation).mockResolvedValue(visualReviewFixture().reviews[0]!);
    vi.mocked(approveLook).mockResolvedValue({} as never);
    vi.mocked(requestLookChanges).mockResolvedValue({} as never);
  });

  it("shows the empty state", async () => {
    vi.mocked(getVisualReviews).mockResolvedValue(visualReviewFixture(true));
    renderPage();
    expect(await screen.findByText("No visual reviews yet")).toBeVisible();
  });

  it("shows reviews by milestone and shot with all compare modes", async () => {
    renderPage();
    expect(await screen.findByText("One visual defect needs an operator decision.")).toBeVisible();
    expect(screen.getByRole("option", { name: "M-07 · Harbor look · review" })).toBeDefined();
    expect(screen.getByRole("option", { name: "harbor-front" })).toBeDefined();
    expect(screen.getByAltText("Reference for harbor-front")).toBeVisible();
    expect(screen.getByAltText("Previous capture harbor-front")).toBeVisible();
    expect(screen.getByAltText("Approved look harbor-front")).toHaveAttribute("src", expect.stringContaining("approved/M-06/approved.svg"));
    fireEvent.click(screen.getByRole("button", { name: "Slider" }));
    expect(screen.getByRole("slider", { name: "Capture and reference split" })).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Native loupe" }));
    expect(screen.getByAltText("Native resolution capture harbor-front")).toBeVisible();
  });

  it("opens at the milestone that another page asks for (#113)", async () => {
    const data = visualReviewFixture();
    data.reviews.push({ ...data.reviews[0]!, review_id: "VR-20261216-120000", milestone_id: "M-06", critic_verdict: "The structure is correct." });
    vi.mocked(getVisualReviews).mockResolvedValue(data);
    setVisualReviewTarget("M-06");
    renderPage();
    expect(await screen.findByText("The structure is correct.")).toBeVisible();
    expect(screen.getByLabelText("Milestone")).toHaveValue("M-06");
  });

  it("does not open at a milestone in review that has no record (#113)", async () => {
    const data = visualReviewFixture();
    data.milestones.unshift({ ...data.milestones[0]!, id: "M-01", title: "Save system" });
    vi.mocked(getVisualReviews).mockResolvedValue(data);
    renderPage();
    expect(await screen.findByLabelText("Milestone")).toHaveValue("M-07");
    expect(screen.queryByText("No visual reviews yet")).toBeNull();
  });

  it("plays the sound of an audio review and takes a note without a place (#114)", async () => {
    renderPage();
    await screen.findByText("One visual defect needs an operator decision.");
    fireEvent.change(screen.getByLabelText("Review"), { target: { value: "VR-20261216-120000" } });
    const player = screen.getByLabelText("Current sound harbor-waves");
    expect(player.tagName).toBe("AUDIO");
    expect(player).toHaveAttribute("src", expect.stringContaining("captures/M-07/harbor-waves.wav"));
    // No picture comparison, and no empty place for a reference that does not exist.
    expect(screen.queryByRole("button", { name: "Slider" })).toBeNull();
    expect(screen.queryByText("Reference")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Add a note" }));
    fireEvent.change(screen.getByLabelText("Note on harbor-waves"), { target: { value: "Too loud at 0:01" } });
    fireEvent.click(screen.getByRole("button", { name: "Save annotation" }));
    await waitFor(() => expect(addLookAnnotation).toHaveBeenCalledWith("VR-20261216-120000", "harbor-waves", 500, 500, "Too loud at 0:01"));
  });

  it("plays a video, and shows an earlier picture of the same shot as a picture", async () => {
    const data = visualReviewFixture();
    const video = data.reviews.find((review) => review.task_id === "T-04")!;
    data.reviews.push({ ...video, review_id: "VR-20261214-120000", created: "2026-12-14T12:00:00+01:00", shots: [{ ...video.shots[0]!, path: ".lmbrain-lite/look/captures/M-07/boat.png" }] });
    vi.mocked(getVisualReviews).mockResolvedValue(data);
    renderPage();
    await screen.findByText("One visual defect needs an operator decision.");
    const select = (id: string) => fireEvent.change(screen.getByLabelText("Review"), { target: { value: id } });
    select("VR-20261215-120000");
    expect(screen.getByLabelText("Current video harbor-boat").tagName).toBe("VIDEO");
    expect(screen.getByRole("button", { name: "Add a note" })).toBeVisible();
    expect(screen.getByAltText("Previous capture harbor-boat").tagName).toBe("IMG");
    expect(screen.getByAltText("Reference for harbor-boat").tagName).toBe("IMG");
  });

  it("shows an earlier video beside a picture, and names a file that it cannot show", async () => {
    const data = visualReviewFixture();
    data.reviews[1]!.shots[0]!.path = ".lmbrain-lite/look/captures/M-07/harbor.mp4";
    vi.mocked(getVisualReviews).mockResolvedValue(data);
    renderPage();
    expect((await screen.findByLabelText("Previous video harbor-front")).tagName).toBe("VIDEO");
    fireEvent.error(screen.getByAltText("Reference for harbor-front"));
    expect(screen.getByText("The app cannot show .lmbrain-lite/look/references/harbor-reference.svg.")).toBeVisible();
  });

  it("knows the pictures, the sounds and the videos by their extension", () => {
    expect(["a.png", "a.svg", "b.WAV", "b.ogg", "c.mp4", "c.webm"].map(lookMediaType)).toEqual(["image", "image", "sound", "sound", "video", "video"]);
  });

  it("saves a pin with its note", async () => {
    renderPage();
    const target = await screen.findByRole("button", { name: "Place an annotation pin on the current capture" });
    vi.spyOn(target, "getBoundingClientRect").mockReturnValue({ left: 0, top: 0, width: 200, height: 100, right: 200, bottom: 100, x: 0, y: 0, toJSON: () => ({}) });
    fireEvent.click(target, { clientX: 50, clientY: 75 });
    fireEvent.change(screen.getByLabelText(/Note at/), { target: { value: "Keep the roof rim visible" } });
    fireEvent.click(screen.getByRole("button", { name: "Save annotation" }));
    await waitFor(() => expect(addLookAnnotation).toHaveBeenCalledWith("VR-20261218-120000", "harbor-front", 250, 750, "Keep the roof rim visible"));
  });

  it("places a keyboard pin at the center of the capture", async () => {
    renderPage();
    const target = await screen.findByRole("button", { name: "Place an annotation pin on the current capture" });
    fireEvent.keyDown(target, { key: "Enter" });
    fireEvent.click(target, { detail: 0 });
    expect(screen.getByLabelText("Note at 50.0%, 50.0%")).toBeVisible();
  });

  it("sends both operator verdicts", async () => {
    const { context } = renderPage();
    fireEvent.click(await screen.findByRole("button", { name: "Approve the look" }));
    await waitFor(() => expect(approveLook).toHaveBeenCalledWith("M-07"));
    fireEvent.click(screen.getByRole("button", { name: "Request changes" }));
    await waitFor(() => expect(requestLookChanges).toHaveBeenCalledWith("M-07"));
    expect(context.refreshWorkspaceData).toHaveBeenCalled();
  });

  it("is absent for a standard project", () => {
    const { container } = renderPage("standard");
    expect(container).toBeEmptyDOMElement();
    expect(getVisualReviews).not.toHaveBeenCalled();
  });
});
