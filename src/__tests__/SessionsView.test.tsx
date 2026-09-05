import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { SessionsView } from "../components/Sessions/SessionsView";
import { listOllamaModels, readFile } from "../lib/commands";
import type { SessionInfo } from "../types";

const mockWorkspace = vi.hoisted(() => ({
  currentWorkspace: null as null | { path: string },
  showToast: vi.fn(),
  closeSession: vi.fn(),
  createSession: vi.fn(),
  setActiveSession: vi.fn(),
}));

const runningSession: SessionInfo = {
  id: "session-1",
  label: "Frontend debugging",
  host: "claude",
  route: "native",
  model: null,
  status: "running",
  exit_code: null,
};

const exitedSession: SessionInfo = {
  id: "session-2",
  label: "Backend work",
  host: "claude",
  route: "native",
  model: null,
  status: "exited",
  exit_code: 0,
};

const failedSession: SessionInfo = {
  id: "session-3",
  label: "Failed task",
  host: "claude",
  route: "ollama",
  model: "llama3",
  status: "exited",
  exit_code: 1,
};

vi.mock("../lib/commands", () => ({
  listOllamaModels: vi.fn(),
  readFile: vi.fn(),
}));

vi.mock("../hooks/useWorkspace", () => ({
  useWorkspace: () => ({
    state: {
      sessions: [runningSession, exitedSession, failedSession],
      activeSessionId: "session-1",
      get currentWorkspace() {
        return mockWorkspace.currentWorkspace;
      },
    },
    showToast: mockWorkspace.showToast,
    createSession: mockWorkspace.createSession,
    closeSession: mockWorkspace.closeSession,
    setActiveSession: mockWorkspace.setActiveSession,
  }),
}));

vi.mock("../components/Sessions/SessionTerminal", () => ({
  SessionTerminal: ({ sessionId, active, host }: { sessionId: string; active: boolean; host: string }) => (
    <div data-testid={`terminal-${sessionId}`} data-active={String(active)} data-host={host} />
  ),
}));

describe("SessionsView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(listOllamaModels).mockResolvedValue([
      { name: "qwen3.5:cloud", cloud: true, capabilities: ["tools"] },
    ]);
    mockWorkspace.createSession.mockResolvedValue("session-ollama");
  });

  it("copies the template pointer when the workspace kit has the template", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    vi.mocked(readFile).mockResolvedValue({ path: "", content: "" } as never);
    mockWorkspace.currentWorkspace = { path: "E:/project" };
    render(<SessionsView active />);
    const starters = [
      ["Lead bootstrap prompt", "lead-bootstrap-prompt"],
      ["Resume the active milestone", "resume-milestone-prompt"],
      ["Invite a dreaming session", "dreaming-session-prompt"],
      ["Carve out an isolated feature", "carve-out-prompt"],
    ];
    for (const [title, template] of starters) {
      expect(screen.getByText(title)).toBeVisible();
      fireEvent.click(screen.getByRole("button", { name: `Copy ${title}` }));
      await waitFor(() => expect(writeText).toHaveBeenLastCalledWith(`Read .lmbrain-lite/templates/${template}.md and follow it.`));
    }
    await waitFor(() => expect(mockWorkspace.showToast).toHaveBeenCalledTimes(4));
    expect(mockWorkspace.showToast).toHaveBeenLastCalledWith("Copied. Paste it into the agent session.");
    expect(screen.getByRole("button", { name: "New session" })).toBeVisible();
  });

  // A workspace can be on an older kit than the app: the starter must still work.
  it("copies the full prompt when the workspace kit lacks the template", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    vi.mocked(readFile).mockRejectedValue(new Error("not found"));
    mockWorkspace.currentWorkspace = { path: "E:/project" };
    render(<SessionsView active />);
    fireEvent.click(screen.getByRole("button", { name: "Copy Resume the active milestone" }));
    await waitFor(() => expect(writeText).toHaveBeenCalled());
    const copied = writeText.mock.calls[0][0] as string;
    expect(copied).not.toContain("Read .lmbrain-lite/templates/");
    expect(copied).toContain("lite_digest");
  });

  it("renders tabs for each session", () => {
    render(<SessionsView active />);

    expect(screen.getByText("Frontend debugging")).toBeDefined();
    expect(screen.getByText("Backend work")).toBeDefined();
    expect(screen.getByText("Failed task")).toBeDefined();
  });

  it("shows the active tab with a terminal", () => {
    render(<SessionsView active />);

    expect(screen.getByTestId("terminal-session-1").dataset.active).toBe("true");
  });

  it("keeps inactive session terminals mounted to preserve scrollback", () => {
    render(<SessionsView active />);

    expect(screen.getByTestId("terminal-session-1").dataset.active).toBe("true");
    expect(screen.getByTestId("terminal-session-2").dataset.active).toBe("false");
    expect(screen.getByTestId("terminal-session-3").dataset.active).toBe("false");
  });

  it("switching tabs calls setActiveSession", () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByText("Backend work"));
    expect(mockWorkspace.setActiveSession).toHaveBeenCalledWith("session-2");
  });

  it("closing a tab calls closeSession", () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByRole("button", { name: "Close session Backend work" }));
    expect(mockWorkspace.closeSession).toHaveBeenCalledWith("session-2");
  });

  it("shows exit status for exited sessions", () => {
    render(<SessionsView active />);

    expect(screen.getByText("exit 0")).toBeDefined();
    expect(screen.getByText("exit 1")).toBeDefined();
  });

  it("shows mode for running sessions", () => {
    render(<SessionsView active />);

    expect(screen.getByText(/running · claude/)).toBeDefined();
  });

  it("opens the new-session modal when clicking New session", () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByText("New session"));
    expect(screen.getByRole("dialog", { name: "Start a session" })).toBeDefined();
  });

  it("shows the new-session modal above the tab workspace", () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByText("New session"));
    const dialog = screen.getByRole("dialog", { name: "Start a session" });
    const overlay = dialog.parentElement;

    expect(overlay).not.toBeNull();
    expect(overlay?.classList.contains("lt-modal")).toBe(true);
  });

  it("offers only the native and Ollama routes for Claude Code", () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    const modes = screen.getAllByRole("button", { pressed: true }).concat(screen.getAllByRole("button", { pressed: false }));
    expect(modes.map((button) => button.textContent)).toEqual(["Native", "Ollama"]);
  });

  it("submits a native Claude session without a model", async () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.click(screen.getByRole("button", { name: "Start session" }));
    await waitFor(() =>
      expect(mockWorkspace.createSession).toHaveBeenCalledWith({
        host: "claude",
        route: "native",
        model: undefined,
        label: "",
      })
    );
    expect(listOllamaModels).not.toHaveBeenCalled();
  });

  it("loads Ollama models when the Ollama route is selected and submits it", async () => {
    render(<SessionsView active />);

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.click(screen.getByRole("button", { name: "Ollama" }));

    await waitFor(() => expect(listOllamaModels).toHaveBeenCalledTimes(1));
    expect(await screen.findByRole("option", { name: "qwen3.5:cloud" })).toBeDefined();

    fireEvent.click(screen.getByRole("button", { name: "Start session" }));
    await waitFor(() =>
      expect(mockWorkspace.createSession).toHaveBeenCalledWith({
        host: "claude",
        route: "ollama",
        model: "qwen3.5:cloud",
        label: "",
      })
    );
  });

  it("keeps the modal open and shows launch errors", async () => {
    mockWorkspace.createSession.mockRejectedValueOnce("Ollama is not reachable at http://localhost:11434.");
    render(<SessionsView active />);

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.click(screen.getByRole("button", { name: "Ollama" }));
    await screen.findByRole("option", { name: "qwen3.5:cloud" });
    fireEvent.click(screen.getByRole("button", { name: "Start session" }));

    expect(await screen.findByText("Ollama is not reachable at http://localhost:11434.")).toBeDefined();
    expect(screen.getByRole("dialog", { name: "Start a session" })).toBeDefined();
  });

});
