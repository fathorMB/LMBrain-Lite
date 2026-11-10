import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HarnessesView } from "../components/Harnesses/HarnessesView";
import { probeHarnesses, updateHarness } from "../lib/commands";
import type { HarnessStatus } from "../types";

vi.mock("../lib/commands", () => ({
  probeHarnesses: vi.fn(),
  updateHarness: vi.fn(),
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
  },
];

// A harness the app probes but whose updater it never runs.
const manualStatus: HarnessStatus = {
  ...statuses[0],
  version: "0.2.0",
  install_command: "npm install -g @anthropic-ai/claude-code@latest",
  self_updatable: false,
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
};

const codexStatus: HarnessStatus = {
  host: "codex",
  label: "Codex",
  state: "installed",
  executable: "C:\\Tools\\codex.cmd",
  version: "0.144.1",
  detail: null,
  probed_at: "2026-07-11T10:00:00+02:00",
  install_url: "https://example.com/codex",
  install_command: "npm install -g @openai/codex",
  self_updatable: true,
};

describe("HarnessesView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    vi.mocked(probeHarnesses).mockResolvedValue(statuses);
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

  it("shows Codex beside Claude Code, each with its own update", async () => {
    vi.mocked(probeHarnesses).mockResolvedValue([...statuses, codexStatus]);
    render(<HarnessesView />);

    await screen.findByText("0.144.1");
    expect(screen.getByText("Claude Code")).toBeDefined();
    expect(screen.getByText("Codex")).toBeDefined();
    expect(screen.getByTitle("C:\\Tools\\codex.cmd")).toBeDefined();
    expect(screen.getAllByRole("button", { name: "Check & update" })).toHaveLength(2);
    expect(screen.queryByRole("textbox")).toBeNull();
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
    vi.mocked(probeHarnesses).mockResolvedValue([manualStatus]);
    render(<HarnessesView />);

    await screen.findByText("0.2.0");
    expect(screen.queryByRole("button", { name: "Check & update" })).toBeNull();
    expect(screen.getByText(/LMBrain Lite does not update Claude Code/)).toBeDefined();
    expect(screen.getByText("npm install -g @anthropic-ai/claude-code@latest")).toBeDefined();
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
