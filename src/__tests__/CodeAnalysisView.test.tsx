import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor } from "@testing-library/react";
import * as commands from "../lib/commands";
import { CodeAnalysisView } from "../components/CodeAnalysis/CodeAnalysisView";
import { CodePulseCard, MilestoneCodeLine } from "../components/CodeAnalysis/CodeLinks";
import { areaDeltas, buildPoints, dataRuleChanges, hotFiles, notesPrompt, signed, type CodePoint } from "../components/CodeAnalysis/model";
import { setCodeAnalysisFile, setCodeAnalysisTarget, takeCodeAnalysisFile, takeCodeAnalysisTarget } from "../components/CodeAnalysis/target";
import { CODE_FIXTURE_LAST_MILESTONE, codeHistoryFixture, codeNoteFixture, codeSnapshotFixture } from "../dev/codeAnalysisFixture";
import { renderWithWorkspace } from "../test/testUtils";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  getCodeHistory: vi.fn(),
  getCodeSnapshot: vi.fn(),
  getCodeNote: vi.fn(),
  openWorkspaceFile: vi.fn(),
}));

const mocked = vi.mocked(commands);

function useFixture() {
  mocked.getCodeHistory.mockResolvedValue(codeHistoryFixture());
  mocked.getCodeSnapshot.mockImplementation(async (milestone?: string) => codeSnapshotFixture(milestone ?? null));
  mocked.getCodeNote.mockImplementation(async (milestone?: string) => codeNoteFixture(milestone ?? null));
  mocked.openWorkspaceFile.mockResolvedValue(undefined);
}

async function renderPage() {
  const view = renderWithWorkspace(<CodeAnalysisView />);
  const slider = await screen.findByRole("slider", { name: "Milestone" });
  return { ...view, slider };
}

describe("Code analysis page", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    takeCodeAnalysisTarget();
    useFixture();
  });

  it("shows the newest snapshot with the five chapters", async () => {
    const { slider } = await renderPage();
    expect(slider.getAttribute("aria-valuenow")).toBe(slider.getAttribute("aria-valuemax"));
    for (const name of ["Code map", "Growth", "Risk", "Structure", "Change coupling"]) {
      expect(screen.getByRole("tab", { name: new RegExp(name) })).toBeInTheDocument();
    }
    expect(screen.getByRole("tab", { name: /Code map/ })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("group", { name: /^Code map/ })).toBeInTheDocument();
  });

  it("shows an empty state when the workspace has no snapshot", async () => {
    mocked.getCodeHistory.mockResolvedValue([]);
    mocked.getCodeSnapshot.mockResolvedValue(null);
    mocked.getCodeNote.mockResolvedValue(null);
    renderWithWorkspace(<CodeAnalysisView />);
    expect(await screen.findByText("No code snapshot yet")).toBeInTheDocument();
    expect(screen.queryByRole("slider")).toBeNull();
  });

  it("shows the index limits next to the structure figures", async () => {
    await renderPage();
    fireEvent.click(screen.getByRole("tab", { name: /Structure/ }));
    expect(screen.getByRole("img", { name: /health dimensions: acyclicity/ })).toBeInTheDocument();
    expect(screen.getByText("Acyclicity uses name matches from the index. Some matches can be incorrect.")).toBeVisible();
    expect(screen.getByText("0 possible dead functions.")).toBeVisible();
    expect(screen.getByText("The index uses name matches. Check the functions with the compiler before you plan work.")).toBeVisible();
  });

  it("shows the stale reason for the snapshot that supplies the quality figures", async () => {
    const reason = "The tokensave index is older than the working tree.";
    mocked.getCodeSnapshot.mockImplementation(async (milestone) => {
      const snapshot = codeSnapshotFixture(milestone ?? null);
      return snapshot?.quality ? { ...snapshot, quality_stale: reason } : snapshot;
    });
    const { slider } = await renderPage();
    fireEvent.keyDown(slider, { key: "Home" });
    expect(screen.getByText("The quality data can be old.")).toBeVisible();
    expect(screen.getByText(reason)).toBeVisible();
  });

  it("says what the snapshot does not analyse, such as Blueprint assets (#83)", async () => {
    const note = "Blueprint assets: the analysis does not read the Blueprint logic in 2 .uasset and .umap files.";
    mocked.getCodeSnapshot.mockImplementation(async (milestone) => {
      const snapshot = codeSnapshotFixture(milestone ?? null);
      return snapshot ? { ...snapshot, not_analyzed: [note] } : snapshot;
    });
    await renderPage();
    expect(await screen.findByText(note)).toBeVisible();
    expect(screen.getByText("Not analysed.")).toBeVisible();
  });

  it("shows the data files apart from the code, and does not compare two rules (#112)", async () => {
    const { slider } = await renderPage();
    expect(screen.getByText("Data files")).toBeVisible();
    expect(screen.queryByText("The rule for data files changed.")).toBeNull();
    const kpi = (label: string) => screen.getByText(label).closest(".lt-kpi")!;
    expect(kpi("Production code").querySelector(".lt-kpi-delta")).not.toBeNull();

    // M-03 is the first snapshot of the fixture with a data total.
    fireEvent.keyDown(slider, { key: "Home" });
    expect(screen.queryByText("Data files")).toBeNull();
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    expect(screen.getByText("The rule for data files changed.")).toBeVisible();
    expect(document.querySelectorAll(".lt-ca-scrub-rule")).toHaveLength(1);
    for (const label of ["Production code", "Test code", "Source files"]) {
      expect(kpi(label).querySelector(".lt-kpi-delta")).toBeNull();
    }
    expect(kpi("Automated tests").querySelector(".lt-kpi-delta")).not.toBeNull();
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    expect(screen.queryByText("The rule for data files changed.")).toBeNull();
    // The mark stays in the chart when the note is gone.
    fireEvent.click(screen.getByRole("tab", { name: /Growth/ }));
    expect(screen.getByText("The rule for data files changed")).toBeInTheDocument();
  });

  it("shows the sync failure when the snapshot has no quality data", async () => {
    const reason = "The sidecar could not find tokensave.";
    mocked.getCodeHistory.mockResolvedValue([]);
    mocked.getCodeSnapshot.mockResolvedValue({
      ...codeSnapshotFixture(null)!,
      quality: null,
      quality_stale: reason,
    });
    await renderPage();
    expect(screen.getByText(reason)).toBeVisible();
  });

  it("shows the error when the snapshots cannot be read", async () => {
    mocked.getCodeHistory.mockRejectedValue(new Error("no access"));
    renderWithWorkspace(<CodeAnalysisView />);
    expect(await screen.findByText("The code snapshots are not available")).toBeInTheDocument();
    expect(screen.getByText(/no access/)).toBeInTheDocument();
  });

  it("moves through the milestones with the keyboard", async () => {
    const { slider } = await renderPage();
    const last = Number(slider.getAttribute("aria-valuemax"));
    fireEvent.keyDown(slider, { key: "ArrowLeft" });
    expect(slider).toHaveAttribute("aria-valuenow", String(last - 1));
    fireEvent.keyDown(slider, { key: "Home" });
    expect(slider).toHaveAttribute("aria-valuenow", "0");
    expect(slider.getAttribute("aria-valuetext")).toMatch(/^M-01/);
    fireEvent.keyDown(slider, { key: "ArrowLeft" });
    expect(slider).toHaveAttribute("aria-valuenow", "0");
    fireEvent.keyDown(slider, { key: "End" });
    expect(slider).toHaveAttribute("aria-valuenow", String(last));
  });

  it("starts and stops the play of the history", async () => {
    await renderPage();
    fireEvent.click(screen.getByRole("button", { name: "Play the history" }));
    const pause = screen.getByRole("button", { name: "Pause the history" });
    expect(screen.getByRole("slider")).toHaveAttribute("aria-valuenow", "0");
    fireEvent.click(pause);
    expect(screen.getByRole("button", { name: "Play the history" })).toBeInTheDocument();
  });

  it("opens at the milestone that another page asked for", async () => {
    setCodeAnalysisTarget("M-03");
    const { slider } = await renderPage();
    expect(slider.getAttribute("aria-valuetext")).toMatch(/^M-03/);
  });

  it("follows the guided tour to the chapter of each step", async () => {
    await renderPage();
    expect(screen.getByText(/Step 1 of 6/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Next insight/ }));
    expect(screen.getByText(/Step 2 of 6/)).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /Growth/ })).toHaveAttribute("aria-selected", "true");
    fireEvent.click(screen.getByRole("button", { name: /^Step 4:/ }));
    expect(screen.getByRole("tab", { name: /Risk/ })).toHaveAttribute("aria-selected", "true");
  });

  it("gives the prompt for the lead when a snapshot has no tour", async () => {
    const { slider, context } = await renderPage();
    fireEvent.keyDown(slider, { key: "Home" });
    expect(screen.getByText("No guided tour for this snapshot")).toBeInTheDocument();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    fireEvent.click(screen.getByRole("button", { name: /Copy the prompt/ }));
    expect(writeText).toHaveBeenCalledWith(notesPrompt("M-01"));
    await waitFor(() => expect(context.showToast).toHaveBeenCalled());
  });

  it("shows the details of a file and opens it in the editor", async () => {
    const { container } = await renderPage();
    const tile = container.querySelector<HTMLButtonElement>(".lt-ca-tile");
    expect(tile).not.toBeNull();
    const path = (tile!.getAttribute("aria-label") ?? "").split(",")[0]!;
    fireEvent.click(tile!);
    expect(screen.getByRole("tab", { name: "Details" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText(path)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Open in editor/ }));
    expect(mocked.openWorkspaceFile).toHaveBeenCalledWith(path);
    expect(screen.getByRole("button", { name: /Capture as dream/ })).toBeInTheDocument();
  });

  it("opens with the details of a file that another page asks for (#44)", async () => {
    setCodeAnalysisFile("app/src/i18n.ts");
    await renderPage();
    expect(screen.getByRole("tab", { name: "Details" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("app/src/i18n.ts")).toBeInTheDocument();
    expect(takeCodeAnalysisFile()).toBeNull();
  });

  it("changes the colour lens of the map", async () => {
    await renderPage();
    const lens = screen.getByRole("button", { name: "Complexity" });
    fireEvent.click(lens);
    expect(lens).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Area" })).toHaveAttribute("aria-pressed", "false");
  });
});

describe("Code analysis links", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useFixture();
  });

  it("shows the last analysed milestone on Pulse", async () => {
    const onOpen = vi.fn();
    renderWithWorkspace(<CodePulseCard onOpen={onOpen} />);
    const link = await screen.findByRole("button", { name: /analysed/ });
    expect(link).toHaveTextContent(CODE_FIXTURE_LAST_MILESTONE);
    await waitFor(() => expect(link).toHaveTextContent(/hot files?/));
    fireEvent.click(link);
    expect(onOpen).toHaveBeenCalledWith(CODE_FIXTURE_LAST_MILESTONE);
  });

  it("shows nothing on Pulse without a snapshot", async () => {
    mocked.getCodeHistory.mockResolvedValue([]);
    const { container } = renderWithWorkspace(<CodePulseCard onOpen={vi.fn()} />);
    await waitFor(() => expect(mocked.getCodeHistory).toHaveBeenCalled());
    expect(container.querySelector(".lt-code-link")).toBeNull();
  });

  it("shows the code that a milestone added on the Roadmap", async () => {
    const heads = codeHistoryFixture();
    const onOpen = vi.fn();
    const { container, rerender } = renderWithWorkspace(<MilestoneCodeLine milestone="M-02" heads={heads} onOpen={onOpen} />);
    const link = await screen.findByRole("button", { name: /Code:/ });
    const added = (heads[1]?.totals.prod_code ?? 0) - (heads[0]?.totals.prod_code ?? 0);
    expect(link).toHaveTextContent(`${signed(added)} lines`);
    fireEvent.click(link);
    expect(onOpen).toHaveBeenCalledWith("M-02");
    // The rule for data files changes between the second and the third snapshot (#112).
    rerender(<MilestoneCodeLine milestone={heads[2]!.milestone!} heads={heads} onOpen={onOpen} />);
    expect(await screen.findByRole("button", { name: /Code:/ })).toHaveTextContent(`${heads[2]!.totals.prod_code.toLocaleString("en-US")} lines in total`);
    rerender(<MilestoneCodeLine milestone="M-99" heads={heads} onOpen={onOpen} />);
    expect(container.querySelector(".lt-code-link")).toBeNull();
  });
});

describe("Code analysis model", () => {
  it("writes a signed number", () => {
    expect(signed(1940)).toBe("+1,940");
    expect(signed(-120)).toBe("−120");
  });

  it("puts the current snapshot after the milestones only when it is newer", () => {
    const last = codeSnapshotFixture(CODE_FIXTURE_LAST_MILESTONE)!;
    const current = codeSnapshotFixture(null)!;
    const points = buildPoints([{ snapshot: last, note: null }], current, null);
    expect(points.length).toBeGreaterThanOrEqual(1);
    expect(points[0]?.milestone).toBe(CODE_FIXTURE_LAST_MILESTONE);
  });

  it("finds the snapshots where the rule for data files changes (#112)", () => {
    const point = (data?: number) => ({ snapshot: { totals: data === undefined ? {} : { data_lines: data } } }) as CodePoint;
    expect(dataRuleChanges([point(), point(), point(0), point(5)])).toEqual([2]);
    expect(dataRuleChanges([point(1), point(2)])).toEqual([]);
    expect(dataRuleChanges([])).toEqual([]);
  });

  it("computes the change of each area between two snapshots", () => {
    const first = codeSnapshotFixture("M-01")!;
    const second = codeSnapshotFixture("M-02")!;
    const deltas = areaDeltas(first, second);
    const sizes = deltas.map((item) => Math.abs(item.delta));
    expect(sizes).toEqual([...sizes].sort((a, b) => b - a));
    expect(deltas.every((item) => item.delta !== 0)).toBe(true);
    expect(areaDeltas(null, first).reduce((sum, item) => sum + item.delta, 0)).toBe(
      first.areas.reduce((sum, area) => sum + area.code + area.test_code, 0),
    );
  });

  it("finds hot files only with git and quality data", () => {
    const detailed = codeSnapshotFixture(null)!;
    expect(hotFiles(detailed).length).toBeGreaterThan(0);
    expect(hotFiles({ ...detailed, quality: null })).toEqual([]);
  });
});
