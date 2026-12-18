import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { AssetsView } from "../components/Assets/AssetsView";
import { FLAG_LICENCE, FLAG_OVER, assetTotals, boardColumns, budgetShare, isOverBudget, matchesAsset, missingLicence } from "../components/Assets/model";
import { getAssetBoard, reviewAsset } from "../lib/commands";
import { assetsFixture } from "../dev/assetsFixture";
import { assetImageUrl } from "../lib/assetImage";
import { renderWithWorkspace } from "../test/testUtils";

vi.mock("../lib/commands", () => ({
  getAssetBoard: vi.fn(),
  reviewAsset: vi.fn(),
}));

function renderPage(profile = "gamedev") {
  return renderWithWorkspace(<AssetsView />, {
    state: {
      currentWorkspace: {
        path: "/game", name: "game", kit_version: "1.3.0", health: "ok", diagnostics: [], branch: "main", is_clean: true, milestone_count: 5, task_count: 18,
        active_milestone: "M-05", project_kit_version: "1.3.0", bundled_kit_version: "1.3.0", bundled_kit_path: "/kit", kit_migration_status: "up-to-date", standard_project: null, profile,
      },
    },
  });
}

describe("Assets model", () => {
  const board = assetsFixture();
  const byId = (id: string) => board.assets.find((asset) => asset.id === id)!;

  it("marks an asset over its triangle budget and an asset without a licence", () => {
    expect(isOverBudget(byId("crate"), board.triangle_budgets)).toBe(true);
    expect(isOverBudget(byId("barrel"), board.triangle_budgets)).toBe(false);
    expect(budgetShare(byId("pine"), board.triangle_budgets)).toBeCloseTo(0.76);
    expect(missingLicence(byId("warehouse"))).toBe(true);
    expect(missingLicence({ ...byId("crate"), licence: "replace-with-licence" })).toBe(true);
    expect(missingLicence(byId("crate"))).toBe(false);
  });

  it("counts the totals and builds one column for each status", () => {
    const totals = assetTotals(board.assets, board.triangle_budgets);
    expect(totals.byStatus).toEqual({ proposed: 2, generated: 1, imported: 1, "in-review": 2, approved: 2, rejected: 1 });
    expect(totals.credits).toBe(198);
    expect(totals.noLicence).toBe(3);
    expect(totals.overBudget).toBe(3);
    expect(boardColumns(board.assets).map((column) => column.status)).toEqual(["proposed", "generated", "imported", "in-review", "approved", "rejected"]);
    const filter = { query: "", classes: [], sources: [], flag: "all" };
    expect(board.assets.filter((asset) => matchesAsset(asset, board.triangle_budgets, { ...filter, flag: FLAG_OVER })).map((asset) => asset.id)).toEqual(["crate", "harbor-master", "gull"]);
    expect(board.assets.filter((asset) => matchesAsset(asset, board.triangle_budgets, { ...filter, flag: FLAG_LICENCE })).map((asset) => asset.id)).toEqual(["lantern", "net-pile", "warehouse"]);
    expect(board.assets.filter((asset) => matchesAsset(asset, board.triangle_budgets, { ...filter, query: "cork" })).map((asset) => asset.id)).toEqual(["net-pile"]);
  });

  it("serves a preview only through the asset protocol", () => {
    expect(assetImageUrl("art\\review\\crate.svg", "Windows")).toBe("http://lmbrain-asset.localhost/art/review/crate.svg");
    expect(assetImageUrl("art/review/a b.png", "Mac")).toBe("lmbrain-asset://localhost/art/review/a%20b.png");
  });
});

describe("Assets page", () => {
  const writeText = vi.fn().mockResolvedValue(undefined);

  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getAssetBoard).mockResolvedValue(assetsFixture());
    vi.mocked(reviewAsset).mockResolvedValue(assetsFixture().assets[4]!);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  });

  afterEach(() => {
    Reflect.deleteProperty(navigator, "clipboard");
  });

  it("shows the empty state", async () => {
    vi.mocked(getAssetBoard).mockResolvedValue(assetsFixture(true));
    renderPage();
    expect(await screen.findByText("No asset manifest yet")).toBeVisible();
  });

  it("shows the board, the totals, the marks and the copy button", async () => {
    renderPage();
    const review = await screen.findByRole("region", { name: "In review: 2 assets" });
    expect(within(review).getByText("Harbor warehouse")).toBeVisible();
    expect(screen.getByRole("region", { name: "Rejected: 1 asset" })).toBeVisible();
    expect(screen.getByText("Generator credits")).toBeVisible();
    const crate = screen.getByRole("article", { name: "Wooden crate" });
    expect(within(crate).getByText("over budget")).toBeVisible();
    expect(within(crate).getByRole("img", { name: "12,800 of 10,000 triangles" })).toBeDefined();
    expect(within(crate).getByAltText("Preview of Wooden crate")).toHaveAttribute("src", expect.stringContaining("art/review/crate.svg"));
    const warehouse = screen.getByRole("article", { name: "Harbor warehouse" });
    expect(within(warehouse).getByText("no licence")).toBeVisible();
    fireEvent.click(within(crate).getByRole("button", { name: "Copy the prompt of Wooden crate" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("A wooden cargo crate with iron corners, low poly, 1 m cube"));
    expect(within(warehouse).queryByRole("button", { name: /Copy the prompt/ })).toBeNull();
  });

  it("sends the operator verdicts with the note", async () => {
    const { context } = renderPage();
    fireEvent.click(await screen.findByRole("button", { name: "Open Harbor warehouse" }));
    const drawer = screen.getByRole("form", { name: "Operator verdict" });
    const reject = within(drawer).getByRole("button", { name: "Reject" });
    expect(reject).toBeDisabled();
    fireEvent.change(within(drawer).getByLabelText("Note for the agent"), { target: { value: "Record the licence of the store pack." } });
    fireEvent.click(reject);
    await waitFor(() => expect(reviewAsset).toHaveBeenCalledWith("warehouse", false, "Record the licence of the store pack."));
    await waitFor(() => expect(getAssetBoard).toHaveBeenCalledTimes(2));
    expect(context.showToast).toHaveBeenCalledWith("Asset rejected. The note is in the log for the agent.");

    fireEvent.click(screen.getByRole("button", { name: "Open Harbor master" }));
    fireEvent.click(within(screen.getByRole("form", { name: "Operator verdict" })).getByRole("button", { name: "Approve" }));
    await waitFor(() => expect(reviewAsset).toHaveBeenCalledWith("harbor-master", true, ""));
  });

  it("filters the assets over budget", async () => {
    renderPage();
    await screen.findByRole("region", { name: "In review: 2 assets" });
    fireEvent.click(screen.getByRole("button", { name: /^Over budget/ }));
    expect(screen.queryByRole("article", { name: "Harbor warehouse" })).toBeNull();
    expect(screen.getByRole("article", { name: "Sea gull" })).toBeVisible();
  });

  it("is absent for a standard project", () => {
    const { container } = renderPage("standard");
    expect(container).toBeEmptyDOMElement();
    expect(getAssetBoard).not.toHaveBeenCalled();
  });
});
