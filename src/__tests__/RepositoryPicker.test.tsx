import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import * as commands from "../lib/commands";
import { RepositoryPicker } from "../components/Picker/RepositoryPicker";
import { cardHealth, describeActivity, lastActivity, milestoneSegments, nextCardIndex, parseLogTime, relativeTime } from "../components/Picker/model";
import { workspaceCardFixture } from "../dev/workspaceCardFixture";
import { renderWithWorkspace } from "../test/testUtils";
import type { WorkspaceCard, WorkspaceSummary } from "../types";

vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn().mockResolvedValue("1.0.0") }));
vi.mock("../lib/commands", () => ({
  listRecentWorkspaces: vi.fn(),
  removeRecentWorkspace: vi.fn(),
  getWorkspaceCard: vi.fn(),
}));

const mocked = vi.mocked(commands);

const summary = (name: string, path: string, health: WorkspaceSummary["health"] = "ok"): WorkspaceSummary => ({
  path, name, health, last_opened: "yesterday", branch: null, is_clean: null,
});

const RECENT: WorkspaceSummary[] = [
  summary("atlas-api", "C:\\Git\\atlas-api"),
  summary("billing-worker", "C:\\Git\\billing-worker"),
  summary("atlas-web", "C:\\Git\\atlas-web", "warn"),
  summary("infra-terraform", "C:\\Git\\infra", "none"),
  summary("docs-site", "D:\\Projects\\docs-site"),
];

function useFixture(recent: WorkspaceSummary[] = RECENT) {
  mocked.listRecentWorkspaces.mockResolvedValue(recent);
  mocked.removeRecentWorkspace.mockResolvedValue(undefined);
  mocked.getWorkspaceCard.mockImplementation((path: string) => workspaceCardFixture(path, recent));
}

async function renderPicker(recent: WorkspaceSummary[] = RECENT) {
  const view = renderWithWorkspace(<RepositoryPicker />, { state: { screen: "picker", currentWorkspace: null, recentWorkspaces: recent } });
  await waitFor(() => expect(mocked.getWorkspaceCard).toHaveBeenCalledTimes(recent.length));
  await screen.findAllByText("M-02");
  return view;
}

const cardOf = (name: string) => screen.getAllByRole("option").find((option) => within(option).queryByText(name))!;

describe("Workspace picker (#38)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useFixture();
  });

  it("shows a card for each recent workspace with its milestone, branch and state", async () => {
    await renderPicker();
    expect(screen.getAllByRole("option")).toHaveLength(5);
    const atlas = cardOf("atlas-api");
    expect(within(atlas).getByText("feat/login")).toBeDefined();
    expect(within(atlas).getByText("dirty")).toBeDefined();
    expect(within(atlas).getByRole("img", { name: /M-02 Login flow: done 5, open 2, blocked 1/ })).toBeDefined();
    expect(within(atlas).getByRole("img", { name: /log lines in the last 14 days/ })).toBeDefined();
    expect(within(atlas).getByText(/last activity by/)).toBeDefined();
    expect(within(cardOf("billing-worker")).getByText("No active milestone")).toBeDefined();
    expect(within(cardOf("infra-terraform")).getByText(/No kit yet/)).toBeDefined();
    expect(within(cardOf("docs-site")).getByText("The folder is not there any more")).toBeDefined();
  });

  it("asks only for the cards of the listed workspaces, once each", async () => {
    useFixture(RECENT.slice(0, 2));
    await renderPicker(RECENT.slice(0, 2));
    expect(mocked.getWorkspaceCard.mock.calls.map(([path]) => path)).toEqual(["C:\\Git\\atlas-api", "C:\\Git\\billing-worker"]);
  });

  it("previews the selected workspace: tasks, log, diagnostics and code", async () => {
    await renderPicker();
    const preview = screen.getByRole("heading", { level: 2 }).closest(".lt-live") as HTMLElement;
    expect(within(preview).getByText("atlas-api")).toBeDefined();
    expect(within(preview).getByText("Deploy to staging")).toBeDefined();
    expect(within(preview).getByText(/refresh endpoint \+ tests/)).toBeDefined();
    expect(within(preview).getByLabelText("Code analysis")).toBeDefined();

    fireEvent.pointerEnter(cardOf("atlas-web"));
    const next = screen.getByRole("heading", { level: 2 }).closest(".lt-live") as HTMLElement;
    expect(within(next).getByText("atlas-web")).toBeDefined();
    expect(within(next).getByText("Two milestones are active")).toBeDefined();
    expect(within(next).getByText("2 diagnostics")).toBeDefined();
    expect(within(next).getByText("gamedev · unreal")).toBeDefined();
    expect(within(preview).queryByText(/gamedev ·/)).toBeNull();
  });

  it("moves with the arrow keys and opens with Enter", async () => {
    const { context } = await renderPicker();
    const first = cardOf("atlas-api");
    expect(first.tabIndex).toBe(0);
    first.focus();
    fireEvent.keyDown(first, { key: "ArrowRight" });
    const second = cardOf("billing-worker");
    expect(second).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(second);
    expect(second.tabIndex).toBe(0);
    expect(first.tabIndex).toBe(-1);
    fireEvent.keyDown(second, { key: "End" });
    expect(cardOf("docs-site")).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(cardOf("docs-site"), { key: "Enter" });
    expect(context.openWorkspace).toHaveBeenCalledWith("D:\\Projects\\docs-site");
  });

  it("removes a workspace with Delete only after the confirmation", async () => {
    await renderPicker();
    const card = cardOf("atlas-web");
    fireEvent.keyDown(card, { key: "Delete" });
    const dialog = within(card).getByRole("alertdialog");
    expect(mocked.removeRecentWorkspace).not.toHaveBeenCalled();
    fireEvent.keyDown(within(dialog).getByRole("button", { name: "Keep" }), { key: "Escape" });
    expect(within(card).queryByRole("alertdialog")).toBeNull();

    fireEvent.keyDown(card, { key: "Delete" });
    fireEvent.click(within(card).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(mocked.removeRecentWorkspace).toHaveBeenCalledWith("C:\\Git\\atlas-web"));
  });

  it("explains the app in three steps on the first run", async () => {
    useFixture([]);
    renderWithWorkspace(<RepositoryPicker />, { state: { screen: "picker", currentWorkspace: null, recentWorkspaces: [] } });
    expect(await screen.findByText("A project brain beside your code")).toBeDefined();
    expect(screen.getByText("Open a repository")).toBeDefined();
    expect(screen.getByText("Initialise the kit")).toBeDefined();
    expect(screen.getByText("Start the lead")).toBeDefined();
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("keeps the initialize pane for a folder without a kit", async () => {
    renderWithWorkspace(<RepositoryPicker />, { state: { screen: "picker", recentWorkspaces: RECENT, currentWorkspace: { ...baseInfo, health: "none" } } });
    expect(await screen.findByText("Initialize this project brain?")).toBeDefined();
    expect(screen.getByText("The agent decides")).toBeVisible();
    expect(screen.getByText("Standard, or gamedev for Unity, Godot, Unreal or a custom engine, during bootstrap")).toBeVisible();
  });
});

const baseInfo = {
  path: "E:/repo", name: "repo", kit_version: "", health: "none" as const, diagnostics: [], branch: null, is_clean: null, milestone_count: 0, task_count: 0,
  active_milestone: null, project_kit_version: "", bundled_kit_version: "1.0.0", bundled_kit_path: "", kit_migration_status: "up-to-date" as const, standard_project: null,
};

describe("Workspace picker model", () => {
  it("reads the local log time and says how long ago it was", () => {
    const now = new Date(2026, 8, 4, 12, 0);
    expect(parseLogTime("2026-09-04T11:52")?.getMinutes()).toBe(52);
    expect(parseLogTime("not a time")).toBeNull();
    expect(relativeTime("2026-09-04T11:59:40", now)).toBe("just now");
    expect(relativeTime("2026-09-04T11:48", now)).toBe("12 min ago");
    expect(relativeTime("2026-09-04T10:00", now)).toBe("2 h ago");
    expect(relativeTime("2026-09-03T09:00", now)).toBe("yesterday");
    expect(relativeTime("2026-08-30T09:00", now)).toBe("5 d ago");
    expect(relativeTime("2026-01-01T09:00", now)).toBe("2026-01-01");
  });

  it("moves through a grid and stops at the edges", () => {
    expect(nextCardIndex("ArrowRight", 0, 5, 2)).toBe(1);
    expect(nextCardIndex("ArrowDown", 1, 5, 2)).toBe(3);
    expect(nextCardIndex("ArrowDown", 3, 5, 2)).toBe(4);
    expect(nextCardIndex("ArrowUp", 0, 5, 2)).toBe(0);
    expect(nextCardIndex("ArrowLeft", 0, 5, 2)).toBe(0);
    expect(nextCardIndex("Home", 4, 5, 2)).toBe(0);
    expect(nextCardIndex("End", 0, 5, 2)).toBe(4);
    expect(nextCardIndex("a", 0, 5, 2)).toBeNull();
    expect(nextCardIndex("ArrowRight", 0, 0, 2)).toBeNull();
  });

  it("takes the health, the segments and the activity from the live card", async () => {
    const recent = [summary("atlas-web", "C:\\Git\\atlas-web"), summary("docs-site", "D:\\docs")];
    const web: WorkspaceCard = await workspaceCardFixture("C:\\Git\\atlas-web", recent);
    const gone: WorkspaceCard = await workspaceCardFixture("D:\\docs", recent);
    expect(cardHealth(recent[0]!, undefined)).toBe("ok");
    expect(cardHealth(recent[0]!, web)).toBe("warn");
    expect(cardHealth(recent[1]!, gone)).toBe("none");
    expect(milestoneSegments(web).map((part) => [part.label, part.value])).toEqual([["done", 1], ["open", 3], ["blocked", 0]]);
    expect(milestoneSegments(gone)).toEqual([]);
    expect(describeActivity(web)).toBe("6 log lines in the last 14 days, 0 today");
    expect(lastActivity(web)?.by).toBe("lead");
    expect(lastActivity(gone)).toBeNull();
  });
});
