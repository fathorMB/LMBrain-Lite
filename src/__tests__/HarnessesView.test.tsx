import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HarnessesView } from "../components/Harnesses/HarnessesView";
import { getHarnessSettings, probeHarnesses, setDioramaBin, updateHarness } from "../lib/commands";
import type { HarnessStatus } from "../types";

const workspace = vi.hoisted(() => ({ state: { sessions: [] as Array<{ host: "claude"; status: "running" | "exited"; label: string }> } }));

vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => workspace }));
vi.mock("../lib/commands", () => ({
  probeHarnesses: vi.fn(),
  updateHarness: vi.fn(),
  getHarnessSettings: vi.fn(),
  setDioramaBin: vi.fn(),
}));

const writeText = vi.fn().mockResolvedValue(undefined);
Object.assign(navigator, { clipboard: { writeText } });

const statuses: HarnessStatus[] = [
  {
    host: "claude",
    label: "Claude Code",
    state: "installed",
    executable: "C:\\Tools\\claude.exe",
    version: "2.1.206",
    detail: null,
    probed_at: "2026-07-11T10:00:00+02:00",
    install_url: "https://example.com/claude",
    install_command: "npm install -g @anthropic-ai/claude-code",
    self_updatable: true,
    binary_source: "path",
  },
];

// Diorama is probed and reported like any other host, but the app never runs
// its updater: the wheel belongs to pip (#20).
const dioramaStatus: HarnessStatus = {
  host: "diorama",
  label: "Diorama",
  state: "installed",
  executable: "E:/Git/Diorama/.venv/Scripts/diorama.exe",
  version: "0.2.0",
  detail: null,
  probed_at: "2026-07-11T10:00:00+02:00",
  install_url: "https://github.com/fathorMB/Diorama",
  install_command: "pip install --upgrade diorama",
  self_updatable: false,
  binary_source: "configured",
};

const missingStatus: HarnessStatus = {
  host: "claude",
  label: "Claude Code",
  state: "missing",
  executable: null,
  version: null,
  detail: "Executable not found",
  probed_at: "2026-07-11T10:00:00+02:00",
  install_url: "https://example.com/claude",
  install_command: "npm install -g @anthropic-ai/claude-code",
  self_updatable: true,
  binary_source: null,
};

describe("HarnessesView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    workspace.state.sessions = [];
    vi.mocked(probeHarnesses).mockResolvedValue(statuses);
    vi.mocked(getHarnessSettings).mockResolvedValue({ diorama_bin: null });
  });

  it("shows the installed version and executable path", async () => {
    render(<HarnessesView />);

    await screen.findByText("2.1.206");
    expect(screen.getByTitle("C:\\Tools\\claude.exe")).toBeDefined();
    // One card per probed host, and no executable override field.
    expect(screen.getAllByRole("button", { name: "Check & update" })).toHaveLength(1);
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(probeHarnesses).toHaveBeenCalledWith();
  });

  it("shows missing-install guidance and copies the install command", async () => {
    vi.mocked(probeHarnesses).mockResolvedValue([missingStatus]);
    render(<HarnessesView />);

    await screen.findByText("Not installed");
    fireEvent.click(screen.getByRole("button", { name: "Copy install command" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("npm install -g @anthropic-ai/claude-code"));
  });

  it("requires confirmation and presents the post-update verified result", async () => {
    vi.mocked(updateHarness).mockResolvedValue({
      host: "claude",
      success: true,
      already_current: false,
      before: statuses[0],
      after: { ...statuses[0], version: "2.1.207" },
      exit_code: 0,
      timed_out: false,
      stdout: "Updated Claude Code",
      stderr: "",
    });
    render(<HarnessesView />);

    await screen.findByText("2.1.206");
    fireEvent.click(screen.getAllByRole("button", { name: "Check & update" })[0]);
    expect(screen.getByRole("dialog")).toBeDefined();
    expect(updateHarness).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Confirm update" }));

    await screen.findByText("2.1.207");
    expect(updateHarness).toHaveBeenCalledWith({ host: "claude" });
    expect(screen.getByText("Update verified")).toBeDefined();
  });

  it("says a harness the app never updates is updated elsewhere, and offers no button", async () => {
    vi.mocked(probeHarnesses).mockResolvedValue([...statuses, dioramaStatus]);
    render(<HarnessesView />);

    await screen.findByText("0.2.0");
    expect(screen.getAllByRole("button", { name: "Check & update" })).toHaveLength(1);
    expect(screen.getByText(/LMBrain Lite does not update Diorama/)).toBeDefined();
    expect(screen.getByText("pip install --upgrade diorama")).toBeDefined();
  });

  it("saves the machine's Diorama path and reprobes with it", async () => {
    vi.mocked(probeHarnesses).mockResolvedValue([...statuses, dioramaStatus]);
    vi.mocked(setDioramaBin).mockResolvedValue({ diorama_bin: "E:/Git/Diorama/.venv/Scripts/diorama.exe" });
    render(<HarnessesView />);

    await screen.findByText("0.2.0");
    const field = screen.getByLabelText("Diorama path on this machine");
    fireEvent.change(field, { target: { value: "  E:/Git/Diorama/.venv/Scripts/diorama.exe  " } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    // The path is trimmed, and the probe runs again so the card reports what
    // the new path resolves to rather than the previous reading.
    await waitFor(() => expect(setDioramaBin).toHaveBeenCalledWith("E:/Git/Diorama/.venv/Scripts/diorama.exe"));
    await waitFor(() => expect(probeHarnesses).toHaveBeenCalledTimes(2));
  });

  it("says which route resolved the executable", async () => {
    vi.mocked(probeHarnesses).mockResolvedValue([...statuses, dioramaStatus]);
    render(<HarnessesView />);

    await screen.findByText("0.2.0");
    expect(screen.getByText("Executable (configured)")).toBeDefined();
    expect(screen.getByText("Executable (on PATH)")).toBeDefined();
  });

  it("blocks updates while a matching harness session is running", async () => {
    workspace.state.sessions = [{ host: "claude", status: "running", label: "Review work" }];
    render(<HarnessesView />);

    await screen.findByText("2.1.206");
    expect(screen.getByText("Close running session: Review work")).toBeDefined();
    const blockedButton = screen.getByRole("button", { name: "Close sessions first" });
    expect(blockedButton).toHaveProperty("disabled", true);
    expect(updateHarness).not.toHaveBeenCalled();
  });

  it("keeps the current status and exposes backend update failures", async () => {
    vi.mocked(updateHarness).mockRejectedValue("Another harness update is already running for Claude Code");
    render(<HarnessesView />);

    await screen.findByText("2.1.206");
    fireEvent.click(screen.getAllByRole("button", { name: "Check & update" })[0]);
    fireEvent.click(screen.getByRole("button", { name: "Confirm update" }));

    await screen.findByText("Another harness update is already running for Claude Code");
    expect(screen.getByText("2.1.206")).toBeDefined();
  });
});
