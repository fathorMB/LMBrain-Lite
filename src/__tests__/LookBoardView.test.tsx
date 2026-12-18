import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { LookBoardView } from "../components/LookBoard/LookBoardView";
import { Sidebar } from "../components/Layout/Sidebar";
import { countReferences, currentVersion, defaultComparison, groupByScene, learnedCount, matchesReference, partCount, safeColor, versionLabel } from "../components/LookBoard/model";
import { getLookBoard, setLookReferenceObsolete } from "../lib/commands";
import { lookBoardFixture } from "../dev/lookBoardFixture";
import { renderWithWorkspace } from "../test/testUtils";

vi.mock("../lib/commands", () => ({
  getLookBoard: vi.fn(),
  setLookReferenceObsolete: vi.fn(),
}));

function workspace(profile: string) {
  return {
    path: "/game", name: "game", kit_version: "1.3.0", health: "ok" as const, diagnostics: [], branch: "main", is_clean: true,
    milestone_count: 1, task_count: 2, active_milestone: null, project_kit_version: "1.3.0", bundled_kit_version: "1.3.0",
    bundled_kit_path: "/kit", kit_migration_status: "up-to-date", standard_project: null, profile,
  };
}

function renderPage(profile = "gamedev") {
  return renderWithWorkspace(<LookBoardView />, { state: { currentWorkspace: workspace(profile) } });
}

describe("Look board model", () => {
  const board = lookBoardFixture();

  it("counts the parts and the reference states", () => {
    expect(partCount(board, "art")).toBe(6);
    expect(partCount(board, "references")).toBe(4);
    expect(partCount(board, "approved")).toBe(2);
    expect(partCount(board, "checklist")).toBe(5);
    expect(learnedCount(board.checklist)).toBe(2);
    const counts = countReferences(board.references);
    expect(counts.get("valid")).toBe(1);
    expect(counts.get("obsolete")).toBe(1);
    expect(counts.get("unrecorded")).toBe(1);
    expect(counts.get("missing")).toBe(1);
    expect(board.references.filter((item) => matchesReference(item, "obsolete")).map((item) => item.file)).toEqual(["harbor-dusk.svg"]);
  });

  it("orders the approved history and accepts only safe colours", () => {
    const shot = board.approved[0]!;
    expect(currentVersion(shot)?.milestone_id).toBe("M-06");
    expect(defaultComparison(shot)).toEqual([0, 1]);
    expect(versionLabel(shot.versions[0]!)).toBe("M-05 · 2026-11-02");
    expect(versionLabel(board.approved[1]!.versions[0]!)).toBe("no milestone · date not known");
    expect(groupByScene(board.approved).map((group) => group.scene)).toEqual(["Scenes/Harbor", null]);
    expect(safeColor("#168296")).toBe("#168296");
    expect(safeColor("red; background: url(x)")).toBeNull();
  });
});

describe("Look board", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getLookBoard).mockResolvedValue(lookBoardFixture());
    vi.mocked(setLookReferenceObsolete).mockResolvedValue(lookBoardFixture().references[0]!);
  });

  it("is absent for a standard project", () => {
    const { container } = renderPage("standard");
    expect(container).toBeEmptyDOMElement();
    expect(getLookBoard).not.toHaveBeenCalled();
  });

  it("shows an empty state for each missing part", async () => {
    vi.mocked(getLookBoard).mockResolvedValue(lookBoardFixture(true));
    renderPage();
    expect(await screen.findByText("No art direction yet")).toBeVisible();
    expect(screen.getByText(".lmbrain-lite/look/ART-DIRECTION.md")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: /^References/ }));
    expect(screen.getByText("No reference pictures yet")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: /^Approved looks/ }));
    expect(screen.getByText("No approved looks yet")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: /^Checklist/ }));
    expect(screen.getByText("No defect checklist yet")).toBeVisible();
  });

  it("renders the art direction with palette swatches and sections", async () => {
    renderPage();
    expect(await screen.findByLabelText("Palette")).toBeVisible();
    expect(screen.getByText("Harbor water")).toBeVisible();
    expect(screen.getByText("Camera bands")).toBeVisible();
    expect(screen.getByText("Do not do")).toBeVisible();
  });

  it("marks a reference obsolete through its record", async () => {
    renderPage();
    fireEvent.click(await screen.findByRole("button", { name: /^References/ }));
    expect(screen.getByRole("button", { name: /Reference harbor-dusk.svg: obsolete/ })).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: /Reference harbor-reference.svg: valid/ }));
    const drawer = screen.getByRole("complementary", { name: "Reference details" });
    fireEvent.change(within(drawer).getByLabelText("Why is this reference not valid now?"), { target: { value: "The target changed." } });
    fireEvent.click(within(drawer).getByRole("button", { name: "Mark obsolete" }));
    await waitFor(() => expect(setLookReferenceObsolete).toHaveBeenCalledWith("harbor-reference.svg", true, "The target changed."));
    expect(getLookBoard).toHaveBeenCalledTimes(2);
  });

  it("makes an obsolete reference valid again", async () => {
    renderPage();
    fireEvent.click(await screen.findByRole("button", { name: /^References/ }));
    fireEvent.click(screen.getByRole("button", { name: "obsolete 1" }));
    fireEvent.click(screen.getByRole("button", { name: /Reference harbor-dusk.svg: obsolete/ }));
    expect(screen.getByText(/The agent sees this reference as not valid/)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Mark as valid again" }));
    await waitFor(() => expect(setLookReferenceObsolete).toHaveBeenCalledWith("harbor-dusk.svg", false, null));
  });

  it("shows the history of a shot in order with a compare slider", async () => {
    renderPage();
    fireEvent.click(await screen.findByRole("button", { name: /^Approved looks/ }));
    expect(screen.getByLabelText("Scene Scenes/Harbor")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: /Shot harbor-front: 2 approved versions/ }));
    const history = screen.getByRole("list", { name: "Approved versions of harbor-front, oldest first" });
    const items = within(history).getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("1. M-05");
    expect(items[1]).toHaveTextContent("2. M-06");
    expect(items[1]).toHaveTextContent("baseline");
    fireEvent.click(screen.getByRole("tab", { name: "Compare" }));
    expect(screen.getByAltText("Before: M-05 · 2026-11-02")).toBeVisible();
    expect(screen.getByAltText("After: M-06 · 2026-12-02")).toBeVisible();
    fireEvent.change(screen.getByRole("slider", { name: "Before and after split" }), { target: { value: "30" } });
    expect(screen.getByAltText("Before: M-05 · 2026-11-02").parentElement).toHaveStyle({ clipPath: "inset(0 70% 0 0)" });
  });

  it("shows the defect classes with the learned group and its sources", async () => {
    renderPage();
    fireEvent.click(await screen.findByRole("button", { name: /^Checklist/ }));
    expect(screen.getByText("learned by the project")).toBeVisible();
    expect(screen.getByText("source · M-12 VR-20261218-120000")).toBeVisible();
  });

  it("shows a load error", async () => {
    vi.mocked(getLookBoard).mockRejectedValue(new Error("invalid references.json"));
    renderPage();
    expect(await screen.findByRole("alert")).toHaveTextContent("invalid references.json");
  });
});

describe("Gamedev pages in the sidebar", () => {
  it("shows the Look board and Scenes only for the gamedev profile", () => {
    const { unmount } = renderWithWorkspace(<Sidebar />, { state: { currentWorkspace: workspace("gamedev") } });
    const nav = screen.getByRole("navigation", { name: "Workspace" });
    expect(within(nav).getByRole("button", { name: "Look board" })).toBeVisible();
    expect(within(nav).getByRole("button", { name: "Scenes" })).toBeVisible();
    unmount();
    renderWithWorkspace(<Sidebar />, { state: { currentWorkspace: workspace("standard") } });
    const standard = screen.getByRole("navigation", { name: "Workspace" });
    expect(within(standard).queryByRole("button", { name: "Look board" })).toBeNull();
    expect(within(standard).queryByRole("button", { name: "Scenes" })).toBeNull();
    expect(within(standard).queryByRole("button", { name: "Visual review" })).toBeNull();
  });
});
