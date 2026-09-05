import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { BrowserView } from "../components/Browser/BrowserView";
import { browserStart, browserStatus, browserStop, getHarnessApprovalStatus, planHarnessConfiguration } from "../lib/commands";
import type { BrowserStatus } from "../types";

const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>());

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: (event: { payload: unknown }) => void) => {
    listeners.set(name, handler);
    return () => listeners.delete(name);
  }),
}));

vi.mock("../lib/commands", () => ({
  browserStatus: vi.fn(),
  browserStart: vi.fn(),
  browserStop: vi.fn(),
  getHarnessApprovalStatus: vi.fn(),
  planHarnessConfiguration: vi.fn(),
}));

const idle: BrowserStatus = { state: "not-started", reason: null, url: null, title: null, history: [], headed: true, workspace: null };
const running: BrowserStatus = {
  state: "running",
  reason: null,
  url: "https://example.test/login",
  title: "Login",
  history: [
    { at: "10:00:00", url: "about:blank", title: "" },
    { at: "10:00:04", url: "https://example.test/login", title: "Login" },
  ],
  headed: true,
  workspace: "E:/project",
};

function approved(mode: "isolated" | "app-hosted" | null) {
  vi.mocked(getHarnessApprovalStatus).mockResolvedValue({ state: mode ? "approved" : "unconfigured", manifest_digest: null, approved_digest: null, approved_at: null, approved_by: null, workspace_fingerprint: "f" });
  vi.mocked(planHarnessConfiguration).mockResolvedValue({
    manifest_digest: "d",
    has_conflicts: false,
    hosts: mode
      ? [{ host: "claude-code", effective: { enabled: true, required_tools: [], environment: {}, browser_mcp: { provider: "playwright", mode } }, supported_capabilities: [], tools: [], lsp: null, browser_mcp: null, native_files: [], ready: true }]
      : [],
  });
}

describe("BrowserView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listeners.clear();
    vi.mocked(browserStatus).mockResolvedValue(idle);
  });

  // Absence is the healthy state: no dead frame, an explanation of what to approve.
  it("explains what to approve when no app-hosted capability is approved", async () => {
    approved("isolated");
    render(<BrowserView />);
    await screen.findByText("Nothing to show yet");
    expect(screen.getByText(/"mode": "app-hosted"/)).toBeDefined();
    await waitFor(() => expect(screen.getByRole("button", { name: "Start browser" })).toHaveProperty("disabled", true));
  });

  it("starts and stops the supervised browser from the page", async () => {
    approved("app-hosted");
    vi.mocked(browserStart).mockResolvedValue({ ...running, history: [] });
    vi.mocked(browserStop).mockResolvedValue({ ...idle, state: "stopped", reason: "stopped by the operator" });
    render(<BrowserView />);
    const start = await screen.findByRole("button", { name: "Start browser" });
    await waitFor(() => expect(start).toHaveProperty("disabled", false));
    fireEvent.click(start);
    await waitFor(() => expect(browserStart).toHaveBeenCalled());
    await waitFor(() => expect(screen.getAllByText("Running").length).toBeGreaterThan(0));
    fireEvent.click(screen.getByRole("button", { name: "Stop browser" }));
    await waitFor(() => expect(browserStop).toHaveBeenCalled());
    expect((await screen.findAllByText("stopped by the operator")).length).toBeGreaterThan(0);
  });

  it("shows the url, title and the navigation history from status events", async () => {
    approved("app-hosted");
    render(<BrowserView />);
    await waitFor(() => expect(listeners.has("browser-status")).toBe(true));
    listeners.get("browser-status")!({ payload: running });
    expect(await screen.findByText("Visited this session · 2")).toBeDefined();
    expect(screen.getAllByTitle("https://example.test/login").length).toBeGreaterThan(0);
    expect(screen.getByLabelText("Live view of the agent's browser")).toBeDefined();
    // The endpoint and profile never reach the page.
    expect(document.body.textContent).not.toContain("127.0.0.1");
  });
});
