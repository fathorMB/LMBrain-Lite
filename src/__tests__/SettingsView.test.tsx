import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsView } from "../components/Settings/SettingsView";
import { changeIssues, compareVersions, missingReleases, releaseState } from "../components/Settings/model";
import { SAVED_MS } from "../components/Settings/useSaved";
import { GPU_STORAGE_KEY, MOTION_STORAGE_KEY, setGpuReduced } from "../components/Viz";
import * as commands from "../lib/commands";
import { renderWithWorkspace } from "../test/testUtils";
import type { KitRelease, WorkspaceInfo } from "../types";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn().mockResolvedValue("1.0.0") }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  getCodeIndexSettings: vi.fn(),
  setCodeIndexEnabled: vi.fn(),
  setTokensaveBin: vi.fn(),
  getGitHubPatConfigured: vi.fn(),
  saveGitHubPat: vi.fn(),
  deleteGitHubPat: vi.fn(),
  getKitChangelog: vi.fn(),
  probeHarnesses: vi.fn().mockResolvedValue([]),
  updateHarness: vi.fn(),
  checkForUpdate: vi.fn().mockResolvedValue(null),
  installUpdate: vi.fn(),
  getUpdateSettings: vi.fn(),
  getGraphicsSettings: vi.fn(),
  setReduceGpu: vi.fn(),
  restartApp: vi.fn(),
  setUpdateCheckOnLaunch: vi.fn(),
  PEERING_EVENT: "peering-changed",
  getPeeringStatus: vi.fn().mockReturnValue(new Promise(() => {})),
}));

const RELEASES: KitRelease[] = [
  { version: "1.0.0", date: "2026-11-09", changes: ["`AGENT.md`: a **new** rule (#45).", "`OPERATOR.md`: the tiles (#49)."] },
  { version: "0.2.3", date: "2026-11-09", changes: ["`WRITING.md`: new."] },
  { version: "0.2.2", date: "2026-09-18", changes: ["`memory/README.md`: new."] },
  { version: "0.2.1", date: "2026-09-06", changes: ["Older."] },
];

const workspace = (extra: Partial<WorkspaceInfo> = {}): WorkspaceInfo =>
  ({
    path: "C:/repo",
    name: "repo",
    kit_version: "0.2.2",
    project_kit_version: "0.2.2",
    bundled_kit_version: "1.0.0",
    bundled_kit_path: "kit",
    kit_migration_status: "migration-available",
    ...extra,
  }) as WorkspaceInfo;

beforeEach(() => {
  vi.clearAllMocks();
  window.history.replaceState(null, "", "/");
  localStorage.removeItem(MOTION_STORAGE_KEY);
  setGpuReduced(false);
  vi.mocked(commands.getGraphicsSettings).mockResolvedValue({ reduce_gpu: false, web_view_supported: true, restart_required: false });
  vi.mocked(commands.setReduceGpu).mockImplementation(async (enabled) => ({ reduce_gpu: enabled, web_view_supported: true, restart_required: enabled }));
  vi.mocked(commands.restartApp).mockResolvedValue(undefined);
  invoke.mockImplementation(async (command: string, args?: { enabled: boolean }) => (command === "set_claude_eli5_preference" ? { enabled: args?.enabled } : { enabled: false }));
  vi.mocked(commands.getCodeIndexSettings).mockResolvedValue({ enabled: true, tokensave_bin: null, disabled_workspaces: [] });
  vi.mocked(commands.setCodeIndexEnabled).mockResolvedValue({ enabled: false, tokensave_bin: null, disabled_workspaces: [] });
  vi.mocked(commands.getGitHubPatConfigured).mockResolvedValue(false);
  vi.mocked(commands.saveGitHubPat).mockResolvedValue(undefined);
  vi.mocked(commands.getKitChangelog).mockResolvedValue(RELEASES);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("Settings (#51)", () => {
  // The first render of the file loads the whole Settings tree: a slow CI
  // runner needs more than the default 5 seconds.
  it("shows General as section cards with an icon, a title and a purpose", { timeout: 20_000 }, async () => {
    renderWithWorkspace(<SettingsView />);
    for (const title of ["Claude Code", "Code Index", "GitHub", "Appearance"]) {
      expect(screen.getByRole("region", { name: title })).toBeDefined();
    }
    await waitFor(() => expect(screen.getByRole("switch", { name: "Enable ELI5 for Claude Code" })).not.toBeDisabled());
  });

  it("shows the workspace profile and engine", async () => {
    renderWithWorkspace(<SettingsView />, { state: { currentWorkspace: workspace({ profile: "gamedev", engine: "godot" }) } });
    fireEvent.click(screen.getByRole("tab", { name: "About" }));
    expect(await screen.findByText("gamedev")).toBeVisible();
    expect(screen.getByText("engine godot")).toBeVisible();
  });

  it("shows the Unreal engine of a gamedev workspace (#83)", async () => {
    renderWithWorkspace(<SettingsView />, { state: { currentWorkspace: workspace({ profile: "gamedev", engine: "unreal" }) } });
    fireEvent.click(screen.getByRole("tab", { name: "About" }));
    expect(await screen.findByText("engine unreal")).toBeVisible();
  });

  it("confirms a change with a check mark that goes away", async () => {
    renderWithWorkspace(<SettingsView />);
    const claude = screen.getByRole("region", { name: "Claude Code" });
    const toggle = within(claude).getByRole("switch", { name: "Enable ELI5 for Claude Code" });
    await waitFor(() => expect(toggle).not.toBeDisabled());
    vi.useFakeTimers({ shouldAdvanceTime: true });
    fireEvent.click(toggle);
    await waitFor(() => expect(within(claude).getByText("Saved")).toBeDefined());
    expect(invoke).toHaveBeenCalledWith("set_claude_eli5_preference", { enabled: true });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    act(() => {
      vi.advanceTimersByTime(SAVED_MS + 10);
    });
    expect(within(claude).queryByText("Saved")).toBeNull();
  });

  it("saves the GitHub token and the Code Index switch", async () => {
    renderWithWorkspace(<SettingsView />);
    const github = screen.getByRole("region", { name: "GitHub" });
    fireEvent.change(await within(github).findByLabelText("GitHub personal access token"), { target: { value: "secret" } });
    fireEvent.click(within(github).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(commands.saveGitHubPat).toHaveBeenCalledWith("secret"));
    expect(await within(github).findByText("configured")).toBeDefined();

    const index = screen.getByRole("region", { name: "Code Index" });
    const toggle = within(index).getByRole("switch", { name: "Code index for every workspace" });
    await waitFor(() => expect(toggle).not.toBeDisabled());
    fireEvent.click(toggle);
    await waitFor(() => expect(commands.setCodeIndexEnabled).toHaveBeenCalledWith("global", false));
    expect(await within(index).findByText("Saved")).toBeDefined();
  });

  it("makes Background motion the master switch, with a live preview", async () => {
    renderWithWorkspace(<SettingsView />);
    const appearance = screen.getByRole("region", { name: "Appearance" });
    fireEvent.click(within(appearance).getByRole("switch", { name: "Background motion" }));
    expect(localStorage.getItem(MOTION_STORAGE_KEY)).toBe("off");
    await waitFor(() => expect(within(appearance).getByRole("img", { name: /Motion preview\. Still/ })).toBeDefined());
  });

  it("reduces the GPU use immediately and offers the restart (#89)", async () => {
    renderWithWorkspace(<SettingsView />);
    const appearance = screen.getByRole("region", { name: "Appearance" });
    const toggle = within(appearance).getByRole("switch", { name: "Reduce GPU use" });
    await waitFor(() => expect(toggle).not.toBeDisabled());
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(within(appearance).queryByRole("button", { name: "Restart now" })).toBeNull();

    fireEvent.click(toggle);
    const restart = await within(appearance).findByRole("button", { name: "Restart now" });
    expect(commands.setReduceGpu).toHaveBeenCalledWith(true);
    expect(localStorage.getItem(GPU_STORAGE_KEY)).toBe("low");
    expect(within(appearance).getByRole("switch", { name: "Background motion" })).toBeDisabled();
    expect(within(appearance).getByText(/No effect while Reduce GPU use is on/)).toBeVisible();
    expect(within(appearance).getByRole("img", { name: /Reduce GPU use is on/ })).toBeDefined();
    fireEvent.click(restart);
    await waitFor(() => expect(commands.restartApp).toHaveBeenCalled());

    fireEvent.click(toggle);
    await waitFor(() => expect(within(appearance).queryByRole("button", { name: "Restart now" })).toBeNull());
    expect(localStorage.getItem(GPU_STORAGE_KEY)).toBeNull();
  });

  it("does not change the page when the app cannot store the GPU setting (#89)", async () => {
    vi.mocked(commands.setReduceGpu).mockRejectedValue(new Error("Cannot write graphics preferences"));
    renderWithWorkspace(<SettingsView />);
    const toggle = screen.getByRole("switch", { name: "Reduce GPU use" });
    await waitFor(() => expect(toggle).not.toBeDisabled());
    fireEvent.click(toggle);
    expect(await screen.findByText("Cannot write graphics preferences")).toBeVisible();
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(localStorage.getItem(GPU_STORAGE_KEY)).toBeNull();
  });

  it("moves between the tabs with the arrow keys and keeps the tab in the address", () => {
    renderWithWorkspace(<SettingsView />);
    const general = screen.getByRole("tab", { name: "General" });
    fireEvent.keyDown(general, { key: "ArrowLeft" });
    expect(screen.getByRole("tab", { name: "About" }).getAttribute("aria-selected")).toBe("true");
    expect(window.location.hash).toBe("#settings/about");
  });

  it("shows the versions, the kit status and a kit history that opens what the project misses", async () => {
    renderWithWorkspace(<SettingsView initialTab="about" />, { state: { currentWorkspace: workspace() } });
    expect(await screen.findByText("1.0.0", { selector: ".lt-set-version-value" })).toBeDefined();
    expect(screen.getByText("Upgrade available")).toBeDefined();
    const timeline = await screen.findByRole("list", { name: "Kit history: 4 releases, 2 not in this project" });
    const items = within(timeline).getAllByRole("listitem").filter((item) => item.classList.contains("lt-set-release"));
    expect(items.map((item) => item.className.replace("lt-set-release lt-set-release--", ""))).toEqual(["missing", "missing", "current", "past"]);
    expect(items.map((item) => (item.querySelector("details") as HTMLDetailsElement).open)).toEqual([true, true, true, false]);
    expect(within(items[0]!).getByText("new")).toBeDefined();
    expect(within(items[0]!).getByText("#45")).toBeDefined();
    expect(screen.getByText(/This project misses/).textContent).toContain("2 releases of the kit, with 3 changes");
  });

  it("says when the kit history cannot be read", async () => {
    vi.mocked(commands.getKitChangelog).mockRejectedValue(new Error("no CHANGELOG.md"));
    renderWithWorkspace(<SettingsView initialTab="about" />, { state: { currentWorkspace: workspace() } });
    expect(await screen.findByRole("alert")).toHaveTextContent("no CHANGELOG.md");
  });
});

describe("Settings model", () => {
  it("compares versions and places the releases against the project kit", () => {
    expect(compareVersions("1.0.0", "0.2.3")).toBeGreaterThan(0);
    expect(compareVersions("v0.2.10", "0.2.9")).toBeGreaterThan(0);
    expect(compareVersions("1.0.0", "1.0.0")).toBe(0);
    expect(RELEASES.map((release) => releaseState(release, "0.2.3"))).toEqual(["missing", "current", "past", "past"]);
    expect(releaseState(RELEASES[0]!, null)).toBe("past");
    expect(missingReleases(RELEASES, "1.0.0")).toEqual([]);
    expect(changeIssues("`a`: b (#29, #30).")).toEqual([29, 30]);
  });
});
