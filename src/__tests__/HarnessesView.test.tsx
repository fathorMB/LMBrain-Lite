import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HarnessesView } from "../components/Harnesses/HarnessesView";
import { probeHarnesses, updateHarness } from "../lib/commands";
import type { HarnessStatus } from "../types";

const workspace = vi.hoisted(() => ({ state: { sessions: [] as Array<{ host: "claude"; status: "running" | "exited"; label: string }> } }));

vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => workspace }));
vi.mock("../lib/commands", () => ({ probeHarnesses: vi.fn(), updateHarness: vi.fn() }));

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
  },
];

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
};

describe("HarnessesView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    workspace.state.sessions = [];
    vi.mocked(probeHarnesses).mockResolvedValue(statuses);
  });

  it("shows the installed version and executable path", async () => {
    render(<HarnessesView />);

    await screen.findByText("2.1.206");
    expect(screen.getByTitle("C:\\Tools\\claude.exe")).toBeDefined();
    // Claude Code is the only host: one card, and no executable override field.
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
