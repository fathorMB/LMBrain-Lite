import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { McpView } from "../components/Mcp/McpView";
import { approvalSteps, hostView, lastCalls, matchesTool, particleKey } from "../components/Mcp/model";
import { groupToolsByCategory } from "../lib/mcpStatus";
import type { HarnessApprovalStatus, HarnessDriftEntry, McpServerEntry, McpStatus, McpToolEntry } from "../types";

const commands = vi.hoisted(() => ({
  getHarnessApprovalStatus: vi.fn(),
  getHarnessDrift: vi.fn(),
  planHarnessConfiguration: vi.fn(),
  getMcpStatus: vi.fn(),
  getMcpToolCatalog: vi.fn(),
  getMcpOtherServers: vi.fn(),
  getMcpManualSetup: vi.fn(),
}));

const navigateTo = vi.fn();
vi.mock("../lib/commands", () => commands);
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../hooks/useWorkspace", () => ({
  useWorkspace: () => ({ navigateTo, state: { currentWorkspace: { path: "C:/repo" } } }),
}));

// The names are not real tools: the page must show what the command
// returns, not a list that the frontend keeps.
const TOOLS: McpToolEntry[] = [
  { name: "alpha_read", category: "Lite", description: "Reads alpha. A second sentence.", parameters: [], writes: false },
  {
    name: "beta_list",
    category: "Memory",
    description: "Lists beta.",
    parameters: [
      { name: "query", kind: "string", required: true, description: "The text to find." },
      { name: "limit", kind: "integer 1–200", required: false, description: null },
    ],
    writes: false,
  },
  { name: "alpha_write", category: "Lite", description: "Writes alpha.", parameters: [{ name: "by", kind: "string", required: false, description: null }], writes: true },
];

const SERVERS: McpServerEntry[] = [
  { name: "tokensave", host: "claude-code", file: ".mcp.json", command: "tokensave.exe", args: ["serve", "--path", "C:/repo"], written_by: "app", purpose: "Code Index" },
  { name: "github", host: "codex", file: ".codex/config.toml", command: "npx", args: ["github-mcp"], written_by: "operator", purpose: null },
];

const NOW = Math.floor(Date.now() / 1000);

function status(extra: Partial<McpStatus> = {}): McpStatus {
  return {
    registration: "registered",
    command: "lmbrain-lite-mcp",
    command_resolves: true,
    hosts: [
      { host: "claude-code", file: ".mcp.json", state: "written", detail: null },
      { host: "codex", file: ".codex/config.toml", state: "written", detail: null },
    ],
    problems: [],
    connections: [
      { pid: 11, host: "claude-code", client_name: "claude-code", client_version: "2.1.0", started: NOW - 600, last_tool: "alpha_write", last_call: NOW - 5 },
      { pid: 12, host: "claude-code", client_name: "claude-code", client_version: "2.1.0", started: NOW - 300, last_tool: "alpha_read", last_call: NOW - 200 },
    ],
    ...extra,
  };
}

const APPROVED: HarnessApprovalStatus = { state: "approved", manifest_digest: "sha256:abcdef0123456789", approved_digest: "sha256:abcdef0123456789", approved_at: "2026-11-03T10:00:00Z", approved_by: "moreno", workspace_fingerprint: "x" };
const DRIFT: HarnessDriftEntry[] = [
  { path: ".claude/settings.json", state: "changed", expected_digest: "sha256:111111111111aa", actual_digest: "sha256:222222222222bb" },
  { path: ".codex/hooks.json", state: "missing", expected_digest: "sha256:333333333333cc", actual_digest: null },
];

describe("groupToolsByCategory", () => {
  it("keeps the registry order of the categories and of the tools", () => {
    expect(groupToolsByCategory(TOOLS).map((group) => [group.category, group.tools.map((tool) => tool.name)])).toEqual([
      ["Lite", ["alpha_read", "alpha_write"]],
      ["Memory", ["beta_list"]],
    ]);
  });
});

describe("MCP (#47)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    commands.getHarnessApprovalStatus.mockResolvedValue(APPROVED);
    commands.getHarnessDrift.mockResolvedValue(DRIFT);
    commands.planHarnessConfiguration.mockResolvedValue(null);
    commands.getMcpStatus.mockResolvedValue(status());
    commands.getMcpToolCatalog.mockResolvedValue(TOOLS);
    commands.getMcpOtherServers.mockResolvedValue(SERVERS);
    commands.getMcpManualSetup.mockResolvedValue('[mcp_servers.lmbrain-lite]\ncommand = "example"\n');
  });

  it("copies the manual setup tables", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    render(<McpView />);
    fireEvent.click(await screen.findByRole("button", { name: "Copy TOML" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith('[mcp_servers.lmbrain-lite]\ncommand = "example"\n'));
    expect(await screen.findByText("Copied")).toBeDefined();
  });

  it("draws one node for each host, linked to the sidecar, with a summary for assistive technology", async () => {
    render(<McpView />);
    const hero = await screen.findByRole("region", { name: /^MCP live map/ });
    await waitFor(() => expect(hero.getAttribute("aria-label")).toContain("Claude Code: 2 connected, last call alpha_write"));
    expect(hero.getAttribute("aria-label")).toContain("Codex: registered");
    expect(within(hero).getByRole("button", { name: /^Claude Code: 2 connected/ }).className).toContain("lt-mcp-node--live");
    expect(within(hero).getByRole("button", { name: /^Codex: registered/ }).className).toContain("lt-mcp-node--idle");
    expect(hero.querySelectorAll(".lt-mcp-particle")).toHaveLength(1);
  });

  it("shows a degraded host in amber with its reason", async () => {
    commands.getMcpStatus.mockResolvedValue(
      status({
        registration: "degraded",
        hosts: [
          { host: "claude-code", file: ".mcp.json", state: "written", detail: null },
          { host: "codex", file: ".codex/config.toml", state: "failed", detail: "The file is not valid TOML." },
        ],
      }),
    );
    render(<McpView />);
    const codex = await screen.findByRole("button", { name: /^Codex: failed/ });
    expect(codex.className).toContain("lt-mcp-node--warn");
    expect(within(codex).getByText("The file is not valid TOML.")).toBeDefined();
  });

  it("opens the details of a host with its sidecars", async () => {
    render(<McpView />);
    fireEvent.click(await screen.findByRole("button", { name: /^Claude Code: 2 connected/ }));
    const panel = screen.getByRole("complementary", { name: "Claude Code details" });
    expect(within(panel).getByText("pid 11 · started", { exact: false })).toBeDefined();
    expect(within(panel).getByText(/alpha_write \d+s ago/)).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: /^lmbrain-lite sidecar/ }));
    expect(screen.getByRole("complementary", { name: "Sidecar details" })).toBeDefined();
  });

  it("shows the tools of the command as cards by category, with parameters and the last call", async () => {
    render(<McpView />);
    const read = await screen.findByRole("article", { name: "alpha_read" });
    expect(within(read).getByText("Reads alpha. A second sentence.")).toBeDefined();
    expect(within(read).getByText("read-only")).toBeDefined();
    await waitFor(() => expect(within(read).getByText(/last called 3m ago/)).toBeDefined());
    const write = screen.getByRole("article", { name: "alpha_write" });
    expect(within(write).getByText("writes")).toBeDefined();
    const list = screen.getByRole("article", { name: "beta_list" });
    expect(within(list).getByText(/Parameters · 2/)).toBeDefined();
    expect(within(list).getByText("integer 1–200")).toBeDefined();
    expect(within(list).getByText("The text to find.")).toBeDefined();
    expect(screen.getAllByRole("heading", { level: 3 }).map((heading) => heading.textContent)).toEqual(["Lite 2", "Memory 1"]);
  });

  it("filters the tools by text, parameter and category", async () => {
    render(<McpView />);
    await screen.findByRole("article", { name: "alpha_read" });
    fireEvent.change(screen.getByLabelText("Search the tools"), { target: { value: "query" } });
    const section = screen.getByRole("region", { name: "Tools the agent sees" });
    expect(within(section).getAllByRole("article").map((card) => card.getAttribute("aria-label"))).toEqual(["beta_list"]);
    fireEvent.change(screen.getByLabelText("Search the tools"), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: /^Lite/ }));
    expect(screen.queryByRole("article", { name: "beta_list" })).toBeNull();
    fireEvent.change(screen.getByLabelText("Search the tools"), { target: { value: "nothing" } });
    expect(screen.getByText("No tool matches")).toBeDefined();
  });

  it("says so when the tool list is not available", async () => {
    commands.getMcpToolCatalog.mockResolvedValue([]);
    render(<McpView />);
    expect(await screen.findByText("The tool list of the sidecar is not available")).toBeDefined();
  });

  it("lists the other servers and marks the ones that LMBrain wrote", async () => {
    render(<McpView />);
    const tokensave = await screen.findByRole("article", { name: /tokensave in \.mcp\.json, written by LMBrain/ });
    expect(within(tokensave).getByText("tokensave.exe serve --path C:/repo")).toBeDefined();
    expect(within(tokensave).getByText("Code Index")).toBeDefined();
    expect(screen.getByRole("article", { name: /github in \.codex\/config\.toml, yours/ })).toBeDefined();
  });

  it("says so when no other server is registered", async () => {
    commands.getMcpOtherServers.mockResolvedValue([]);
    render(<McpView />);
    expect(await screen.findByText("No other MCP server")).toBeDefined();
  });

  it("shows the harness approval as a stepper and the drift as a diff list", async () => {
    render(<McpView />);
    const steps = await screen.findByRole("list", { name: /Harness manifest: 2 of 3 steps done/ });
    expect(steps.getAttribute("aria-label")).toContain("Applied: warn");
    const drift = screen.getByRole("list", { name: "2 drifted files" });
    expect(within(drift).getByText(".codex/hooks.json")).toBeDefined();
    expect(within(drift).getByText("missing", { selector: "ins" })).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: /Open Environment/ }));
    expect(navigateTo).toHaveBeenCalledWith("environment");
  });
});

describe("MCP model", () => {
  it("derives the state of a host", () => {
    expect(hostView("codex", null, null).tone).toBe("unknown");
    const live = hostView("claude-code", status(), null);
    expect([live.tone, live.state, live.lastTool]).toEqual(["live", "2 connected", "alpha_write"]);
    const missing = hostView("codex", status({ command_resolves: false }), null);
    expect([missing.tone, missing.state]).toEqual(["warn", "command missing"]);
  });

  it("sends a particle only for a recent call", () => {
    const host = hostView("claude-code", status(), null);
    expect(particleKey(host, NOW)).toBe(`claude-code:${NOW - 5}:alpha_write`);
    expect(particleKey(host, NOW + 120)).toBeNull();
  });

  it("keeps the newest call of each tool", () => {
    const calls = lastCalls(status({ connections: [...status().connections, { pid: 13, host: "codex", client_name: null, client_version: null, started: NOW, last_tool: "alpha_read", last_call: NOW - 1 }] }));
    expect(calls.get("alpha_read")).toBe(NOW - 1);
    expect(calls.get("alpha_write")).toBe(NOW - 5);
  });

  it("matches the parameters too", () => {
    expect(matchesTool(TOOLS[1]!, "LIMIT")).toBe(true);
    expect(matchesTool(TOOLS[0]!, "limit")).toBe(false);
  });

  it("maps the approval to three steps", () => {
    const states = (approval: HarnessApprovalStatus | null, drift: HarnessDriftEntry[] = []) => approvalSteps(approval, drift).map((step) => step.state);
    expect(states(null)).toEqual(["current", "todo", "todo"]);
    expect(states({ ...APPROVED, state: "approval-required" })).toEqual(["done", "current", "todo"]);
    expect(states({ ...APPROVED, state: "stale" })).toEqual(["done", "warn", "todo"]);
    expect(states(APPROVED)).toEqual(["done", "done", "done"]);
    expect(states(APPROVED, DRIFT)).toEqual(["done", "done", "warn"]);
  });
});
