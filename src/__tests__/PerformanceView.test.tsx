import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { PerformanceView } from "../components/Performance/PerformanceView";
import { buildSeries, changeMarkers, filterSeries, formatValue, limitAt, limitsByMilestone, perfTotals, STATE_OVER } from "../components/Performance/model";
import { getPerfData } from "../lib/commands";
import { perfFixture } from "../dev/perfFixture";
import { renderWithWorkspace } from "../test/testUtils";
import { visibleNavItems } from "../components/Layout/navItems";

vi.mock("../lib/commands", () => ({
  getPerfData: vi.fn(),
}));

function renderPage(profile = "gamedev") {
  return renderWithWorkspace(<PerformanceView />, {
    state: {
      currentWorkspace: {
        path: "/game", name: "game", kit_version: "1.3.0", health: "ok", diagnostics: [], branch: "main", is_clean: true, milestone_count: 5, task_count: 18,
        active_milestone: "M-05", project_kit_version: "1.3.0", bundled_kit_version: "1.3.0", bundled_kit_path: "/kit", kit_migration_status: "up-to-date", standard_project: null, profile,
      },
    },
  });
}

describe("Performance model", () => {
  const data = perfFixture();
  const series = buildSeries(data);
  const frame = series.find((item) => item.key === "frame_time_p95_ms" && item.view === null)!;

  it("groups the values by budget, with the view budget first", () => {
    const harbor = series.find((item) => item.key === "frame_time_p95_ms" && item.view === "harbor-dawn")!;
    expect(harbor.lines.map((line) => line.view)).toEqual(["harbor-dawn"]);
    expect(frame.lines.map((line) => line.view)).toEqual(["district-a", "menu"]);
    expect(frame.milestones).toEqual(["M-01", "M-02", "M-03", "M-04", "M-05"]);
    const unbudgeted = series.find((item) => item.key === "load_p50_ms")!;
    expect(unbudgeted.budget).toBeNull();
    expect(unbudgeted.unit).toBe("ms");
  });

  it("compares each value with the budget of its time", () => {
    const district = frame.lines.find((line) => line.view === "district-a")!;
    // 16.67 until 2 October, 33.3 until 15 November, then 16.67 again.
    expect(district.points.map((point) => point.limit)).toEqual([16.67, 16.67, 33.3, 33.3, 16.67]);
    expect(district.points.map((point) => point.over)).toEqual([false, true, false, false, false]);
    expect(limitsByMilestone(frame)).toEqual([16.67, 16.67, 33.3, 33.3, 16.67]);
    expect(changeMarkers(frame).map((marker) => marker.index)).toEqual([2, 4]);
    expect(limitAt(10, [], "2026-01-01")).toBe(10);
  });

  it("marks a minimum budget and the series over budget now", () => {
    const fps = series.find((item) => item.key === "district_fps")!;
    expect(fps.minimum).toBe(true);
    expect(fps.lines[0]!.points[0]!.over).toBe(true);
    expect(fps.overNow).toBe(false);
    const memory = series.find((item) => item.key === "memory_mb")!;
    expect(memory.overNow).toBe(true);
    expect(series[0]!.overNow).toBe(true);
    expect(perfTotals(data, series)).toEqual({ budgets: 9, overNow: 1, measurements: 18, changes: 3 });
    expect(filterSeries(series, "all", STATE_OVER).map((item) => item.key)).toEqual(["memory_mb"]);
    expect(filterSeries(series, "menu", "all").map((item) => item.key)).toEqual(["frame_time_p95_ms"]);
    expect(formatValue(16.6667, "ms")).toBe("16.667 ms");
  });
});

describe("Performance page", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getPerfData).mockResolvedValue(perfFixture());
  });

  it("shows the empty state", async () => {
    vi.mocked(getPerfData).mockResolvedValue(perfFixture(true));
    renderPage();
    expect(await screen.findByText("No performance budgets yet")).toBeVisible();
  });

  it("shows the budgets, the values over budget and the history", async () => {
    renderPage();
    expect(await screen.findByRole("region", { name: "Budget memory_mb" })).toBeVisible();
    expect(screen.getByText(/Desktop RTX 3060/)).toBeVisible();
    const memory = screen.getByRole("list", { name: "Latest values of memory_mb" });
    expect(within(memory).getByText("4210 MB")).toBeVisible();
    expect(within(memory).getByText("over budget")).toBeVisible();
    expect(screen.getByRole("region", { name: "Budget frame_time_p95_ms · harbor-dawn" })).toBeVisible();
    expect(screen.getByText("Maximum 16.67 ms · code metric perf.frame_p95.<view>")).toBeVisible();
    expect(screen.getByText("No budget in budgets.json")).toBeVisible();
    const history = screen.getByRole("region", { name: "Budget history" });
    expect(within(history).getByText("60 FPS is the primary target again on the reference machine.")).toBeVisible();
    expect(within(history).getByText("33.3 → 16.67 ms")).toBeVisible();
    expect(screen.getByText("hero")).toBeVisible();
  });

  it("filters the budgets over budget", async () => {
    renderPage();
    await screen.findByRole("region", { name: "Budget memory_mb" });
    fireEvent.click(screen.getByRole("button", { name: /Over budget/ }));
    expect(screen.queryByRole("region", { name: "Budget district_fps" })).toBeNull();
    expect(screen.getByRole("region", { name: "Budget memory_mb" })).toBeVisible();
  });

  it("is absent for a standard project, also in the navigation", () => {
    const { container } = renderPage("standard");
    expect(container).toBeEmptyDOMElement();
    expect(getPerfData).not.toHaveBeenCalled();
    expect(visibleNavItems("standard").map((item) => item.key)).not.toContain("performance");
    expect(visibleNavItems("gamedev").map((item) => item.key)).toEqual(expect.arrayContaining(["visual-review", "performance", "assets"]));
  });
});
