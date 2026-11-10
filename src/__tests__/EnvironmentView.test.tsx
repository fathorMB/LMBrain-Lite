import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { EnvironmentView } from "../components/Environment/EnvironmentView";
import { freshness, gitTile, harnessTile, hostTile, tokensaveTile } from "../components/Environment/model";
import * as commands from "../lib/commands";
import type { CodeIndexState, CodeIndexStatus, HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry, HarnessStatus } from "../types";

const navigateTo = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => ({ navigateTo }) }));
vi.mock("../lib/commands", () => ({
  probeHarnesses: vi.fn(),
  getGitVersion: vi.fn(),
  getHarnessApprovalStatus: vi.fn(),
  planHarnessConfiguration: vi.fn(),
  getHarnessDrift: vi.fn(),
  getCodeIndexStatus: vi.fn(),
  getCodeIndexSettings: vi.fn(),
  codeIndexSync: vi.fn(),
  codeIndexRebuild: vi.fn(),
  codeIndexCheckAgain: vi.fn(),
  setCodeIndexEnabled: vi.fn(),
  setTokensaveBin: vi.fn(),
}));

const minutesAgo = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

function index(state: CodeIndexState, overrides: Partial<CodeIndexStatus["index"]> = {}): CodeIndexStatus {
  const present = state === "ready" || state === "syncing";
  return {
    state,
    workspace: "D:/Projects/atlas",
    enabled_globally: true,
    enabled_for_workspace: state !== "disabled",
    binary: { found: state !== "binary-missing", executable: "C:/bin/tokensave.exe", source: "path", version: "7.16.0", outdated: false, min_version: "7.16.0", detail: null },
    index: { present, default_branch: "main", tracked_branches: 1, db_bytes: 2_000_000, db_modified: minutesAgo(120), nodes: present ? 4_200 : null, edges: present ? 9_100 : null, files: present ? 310 : null, tree_modified: minutesAgo(30), ...overrides },
    entry: "owned",
    last_sync: present ? minutesAgo(120) : null,
    last_error: null,
    job_started: state === "syncing" ? minutesAgo(1) : null,
  };
}

const HOSTS: HarnessStatus[] = [
  { host: "claude", label: "Claude Code", state: "installed", executable: "C:/bin/claude.exe", version: "2.1.206", detail: null, probed_at: minutesAgo(5), install_url: "https://example.com/claude", install_command: "npm install -g @anthropic-ai/claude-code", self_updatable: true },
  { host: "codex", label: "Codex", state: "missing", executable: null, version: null, detail: "`codex` was not found on PATH", probed_at: minutesAgo(5), install_url: "https://example.com/codex", install_command: "npm install -g @openai/codex", self_updatable: true },
];

const APPROVED: HarnessApprovalStatus = { state: "approved", manifest_digest: "sha256:abcdef0123456789", approved_digest: "sha256:abcdef0123456789", approved_at: "2026-11-03T10:00:00Z", approved_by: "moreno", workspace_fingerprint: "x" };
const DRIFT: HarnessDriftEntry[] = [{ path: ".claude/settings.json", state: "changed", expected_digest: "sha256:111111111111", actual_digest: "sha256:222222222222" }];
const PLAN: HarnessConfigurationPlan = {
  manifest_digest: "sha256:abcdef0123456789",
  has_conflicts: false,
  hosts: [
    {
      host: "claude-code",
      effective: { enabled: true, required_tools: ["node"], environment: {} },
      supported_capabilities: [],
      tools: [{ tool: "node", available: true, resolved_path: "C:/node.exe" }],
      lsp: null,
      browser_mcp: null,
      native_files: [
        { path: ".claude/settings.json", owned_paths: ["env"], action: "changed", detail: "Adds two values." },
        { path: ".mcp.json", owned_paths: ["mcpServers.x"], action: "preserved", detail: "As planned." },
        { path: ".claude/hooks.json", owned_paths: ["hooks"], action: "added", detail: "Creates the hooks." },
      ],
      ready: true,
    },
  ],
};

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(commands.probeHarnesses).mockResolvedValue(HOSTS);
  vi.mocked(commands.getGitVersion).mockResolvedValue("2.47.1");
  vi.mocked(commands.getHarnessApprovalStatus).mockResolvedValue(APPROVED);
  vi.mocked(commands.planHarnessConfiguration).mockResolvedValue(PLAN);
  vi.mocked(commands.getHarnessDrift).mockResolvedValue(DRIFT);
  vi.mocked(commands.getCodeIndexStatus).mockResolvedValue(index("ready"));
  vi.mocked(commands.getCodeIndexSettings).mockResolvedValue({ enabled: true, tokensave_bin: null, disabled_workspaces: [] });
  vi.mocked(commands.codeIndexSync).mockResolvedValue(undefined);
});

describe("Environment (#49)", () => {
  it("shows one tile for each tool with its state and version", async () => {
    render(<EnvironmentView />);
    await screen.findByRole("button", { name: /^git: installed, version 2\.47\.1/ });
    expect(screen.getByRole("button", { name: /^Claude Code: installed, version 2\.1\.206/ }).className).toContain("lt-env-tile--ready");
    expect(screen.getByRole("button", { name: /^Codex: not found/ }).className).toContain("lt-env-tile--absent");
    // The Code Index status comes from its own hook: wait for it too.
    expect(await screen.findByRole("button", { name: /^tokensave: ready, version 7\.16\.0/ })).toBeDefined();
    expect(screen.getByRole("button", { name: /^Harness manifest: 1 drifted/ }).className).toContain("lt-env-tile--degraded");
    expect(screen.getByText("3 of 5 ready")).toBeDefined();
  });

  it("opens a tile in a drawer that says what makes it ready", async () => {
    render(<EnvironmentView />);
    fireEvent.click(await screen.findByRole("button", { name: /^Codex: not found/ }));
    const drawer = screen.getByRole("complementary", { name: "Codex details" });
    expect(within(drawer).getAllByText(/npm install -g @openai\/codex/).length).toBeGreaterThan(0);
    fireEvent.click(within(drawer).getByRole("button", { name: /Open Settings → Harnesses/ }));
    expect(navigateTo).toHaveBeenCalledWith("harnesses");
  });

  it("shows the freshness of the index, its counts, and syncs on request", async () => {
    render(<EnvironmentView />);
    const gauge = await screen.findByRole("img", { name: /^Index freshness: 2 h behind/ });
    expect(gauge).toBeDefined();
    expect(screen.getByText("Symbols")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: /Sync now/ }));
    await waitFor(() => expect(commands.codeIndexSync).toHaveBeenCalled());
  });

  it("shows a running sync as a progress status", async () => {
    vi.mocked(commands.getCodeIndexStatus).mockResolvedValue(index("syncing"));
    render(<EnvironmentView />);
    expect(await screen.findByRole("status", { name: /^Syncing, started/ })).toBeDefined();
    expect((screen.getByRole("button", { name: /Sync now/ }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("says how to set up a missing tokensave", async () => {
    vi.mocked(commands.getCodeIndexStatus).mockResolvedValue(index("binary-missing"));
    render(<EnvironmentView />);
    expect(await screen.findByText("No index yet")).toBeDefined();
    expect(screen.getByText("tokensave is not installed on this machine.")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Show the setup" }));
    expect(screen.getByRole("complementary", { name: "tokensave details" })).toBeDefined();
  });

  it("shows the harness steps, the planned files with badges and the drift", async () => {
    render(<EnvironmentView />);
    expect(await screen.findByRole("list", { name: /Harness manifest: 2 of 3 steps done/ })).toBeDefined();
    const files = screen.getByRole("list", { name: "Planned files for Claude Code" });
    const rows = within(files).getAllByRole("listitem");
    expect(rows.map((row) => row.querySelector(".lt-env-badge")?.textContent)).toEqual(["update", "unchanged", "create"]);
    expect(rows[0]!.className).toContain("is-drifted");
    expect(screen.getByRole("list", { name: "1 drifted file" })).toBeDefined();
  });

  it("explains a project without a manifest", async () => {
    vi.mocked(commands.getHarnessApprovalStatus).mockResolvedValue({ ...APPROVED, state: "unconfigured", manifest_digest: null, approved_digest: null });
    render(<EnvironmentView />);
    expect(await screen.findByText("No harness manifest")).toBeDefined();
    expect(commands.planHarnessConfiguration).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: /^Harness manifest: no manifest/ })).toBeDefined();
  });
});

describe("Environment model", () => {
  it("maps each source to a tile tone", () => {
    expect(hostTile("codex", HOSTS[1]!).fix).toBe("Install it: npm install -g @openai/codex");
    expect(hostTile("claude", null).tone).toBe("absent");
    expect([tokensaveTile(index("ready")).tone, tokensaveTile(index("syncing")).tone, tokensaveTile(index("failed")).tone, tokensaveTile(index("binary-missing")).tone]).toEqual(["ready", "busy", "degraded", "absent"]);
    expect([gitTile(undefined).state, gitTile(null).state, gitTile("2.4").state]).toEqual(["not checked", "not found", "installed"]);
    expect(harnessTile({ ...APPROVED, state: "approval-required" }, [], true).state).toBe("conflicts");
    expect(harnessTile(APPROVED, [], false).tone).toBe("ready");
  });

  it("scores the freshness of the index against the tree", () => {
    expect(freshness(index("binary-missing"))).toBeNull();
    expect(freshness(index("ready", { tree_modified: minutesAgo(300) }))?.label).toBe("fresh");
    const behind = freshness(index("ready"))!;
    expect(behind.behindMinutes).toBe(90);
    expect(behind.score).toBeCloseTo(1 - 90 / 1440, 3);
    expect(freshness(index("ready", { tree_modified: minutesAgo(-3000) }))?.score).toBe(0);
  });
});
