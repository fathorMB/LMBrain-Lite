import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { ScenesView } from "../components/Scenes/ScenesView";
import { countBy, latestRun, markerIsStale, matchesFilter, matchesQuery, orderScenes, runState, shortName } from "../components/Scenes/model";
import { getSceneRuns, getScenes, launchScene, stopSceneRun } from "../lib/commands";
import { sceneRunFixture, scenesFixture } from "../dev/scenesFixture";
import { renderWithWorkspace } from "../test/testUtils";

vi.mock("../lib/commands", () => ({
  getScenes: vi.fn(),
  getSceneRuns: vi.fn(),
  launchScene: vi.fn(),
  stopSceneRun: vi.fn(),
}));

function workspace(profile: string) {
  return {
    path: "/game", name: "game", kit_version: "1.3.0", health: "ok" as const, diagnostics: [], branch: "main", is_clean: true,
    milestone_count: 1, task_count: 2, active_milestone: null, project_kit_version: "1.3.0", bundled_kit_version: "1.3.0",
    bundled_kit_path: "/kit", kit_migration_status: "up-to-date", standard_project: null, profile,
  };
}

function renderPage(profile = "gamedev") {
  return renderWithWorkspace(<ScenesView />, { state: { currentWorkspace: workspace(profile) } });
}

describe("Scenes model", () => {
  const data = scenesFixture();

  it("filters, searches and orders the scenes", () => {
    expect(countBy(data.scenes)).toEqual({ all: 3, launchable: 2, captured: 1, "no-command": 1 });
    expect(data.scenes.filter((scene) => matchesFilter(scene, "no-command")).map((scene) => scene.name)).toEqual(["Scenes/FoliageStress"]);
    expect(data.scenes.filter((scene) => matchesQuery(scene, "lot-top")).map((scene) => scene.name)).toEqual(["Scenes/TestLot"]);
    expect(orderScenes(data.scenes)[0]?.name).toBe("Scenes/Harbor");
    expect(shortName("Assets/Scenes/TestLot.unity")).toBe("TestLot");
    expect(markerIsStale(data)).toBe(false);
    expect(markerIsStale({ ...data, marker: { ...data.marker!, scene: "Scenes/Gone" } })).toBe(true);
  });

  it("gives the newest run of a scene and its state", () => {
    const runs = [sceneRunFixture(1, "Scenes/Harbor", "game.exe", false), sceneRunFixture(2, "Scenes/Harbor", "game.exe", true)];
    expect(latestRun(runs, "Scenes/Harbor")?.id).toBe(2);
    expect(latestRun(runs, "Scenes/TestLot")).toBeNull();
    expect(runState(runs[0]!)).toBe("finished");
    expect(runState({ ...runs[0]!, exit_code: 1 })).toBe("failed");
    expect(runState(runs[1]!)).toBe("running");
  });
});

describe("Scenes", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getScenes).mockResolvedValue(scenesFixture());
    vi.mocked(getSceneRuns).mockResolvedValue([]);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("is absent for a standard project", () => {
    const { container } = renderPage("standard");
    expect(container).toBeEmptyDOMElement();
    expect(getScenes).not.toHaveBeenCalled();
  });

  it("shows the empty state without scenes.md", async () => {
    vi.mocked(getScenes).mockResolvedValue(scenesFixture(true));
    renderPage();
    expect(await screen.findByText("No scenes.md yet")).toBeVisible();
    expect(screen.getByText(/No state-of-the-art scene yet/)).toBeVisible();
  });

  it("lists the scenes with the marker, shots and last captures", async () => {
    renderPage();
    expect(await screen.findByText("It has the approved harbor look of M-06 and the new roofs of M-07.")).toBeVisible();
    const harbor = screen.getByRole("article", { name: "Scene Scenes/Harbor" });
    expect(within(harbor).getByText("state of the art")).toBeVisible();
    expect(within(harbor).getByAltText("Last capture of Scenes/Harbor")).toHaveAttribute("src", expect.stringContaining("captures/M-07/harbor.svg"));
    expect(within(harbor).getByText("M-05 · M-06 · M-07")).toBeVisible();
    const foliage = screen.getByRole("article", { name: "Scene Scenes/FoliageStress" });
    expect(within(foliage).queryByRole("button", { name: /Launch/ })).toBeNull();
    expect(within(foliage).getByText("No launch command in scenes.md")).toBeVisible();
    fireEvent.click(within(harbor).getByRole("button", { name: "Harbor: open the details" }));
    expect(screen.getAllByAltText(/^Capture harbor-front/)).toHaveLength(2);
  });

  it("launches only by scene name and shows the output", async () => {
    const run = sceneRunFixture(1, "Scenes/Harbor", "game.exe --scene Harbor --windowed", true);
    vi.mocked(launchScene).mockResolvedValue({ run, warnings: [] });
    renderPage();
    const harbor = await screen.findByRole("article", { name: "Scene Scenes/Harbor" });
    vi.mocked(getSceneRuns).mockResolvedValue([run]);
    fireEvent.click(within(harbor).getByRole("button", { name: /Launch/ }));
    await waitFor(() => expect(launchScene).toHaveBeenCalledWith("Scenes/Harbor", false));
    expect(await screen.findByLabelText("Output of Scenes/Harbor")).toHaveTextContent("Loading the scene");
    expect(screen.getByRole("tab", { name: "Output · running" })).toHaveAttribute("aria-selected", "true");
    vi.mocked(stopSceneRun).mockResolvedValue({ ...run, running: false });
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(stopSceneRun).toHaveBeenCalledWith(1));
  });

  it("asks before a second instance", async () => {
    vi.mocked(launchScene).mockResolvedValueOnce({ run: null, warnings: ["Scenes/TestLot is still running from the app (process 4201)."] });
    renderPage();
    const harbor = await screen.findByRole("article", { name: "Scene Scenes/Harbor" });
    fireEvent.click(within(harbor).getByRole("button", { name: /Launch/ }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/still running from the app/)).toBeVisible();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(launchScene).toHaveBeenCalledTimes(1);

    vi.mocked(launchScene).mockResolvedValueOnce({ run: null, warnings: ["The Unity editor can be open on this project: ./Temp/UnityLockfile exists."] });
    fireEvent.click(within(harbor).getByRole("button", { name: /Launch/ }));
    const second = await screen.findByRole("dialog");
    vi.mocked(launchScene).mockResolvedValueOnce({ run: sceneRunFixture(2, "Scenes/Harbor", "game.exe", true), warnings: [] });
    fireEvent.click(within(second).getByRole("button", { name: "Start a second instance" }));
    await waitFor(() => expect(launchScene).toHaveBeenLastCalledWith("Scenes/Harbor", true));
  });

  it("reads the output again while a scene runs", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const run = sceneRunFixture(1, "Scenes/Harbor", "game.exe", true);
    vi.mocked(getSceneRuns).mockResolvedValue([run]);
    renderPage();
    await screen.findByRole("article", { name: "Scene Scenes/Harbor" });
    const calls = vi.mocked(getSceneRuns).mock.calls.length;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2100);
    });
    expect(vi.mocked(getSceneRuns).mock.calls.length).toBeGreaterThan(calls);
  });
});
