import { render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { McpView } from "../components/Mcp/McpView";
import { groupToolsByCategory } from "../lib/mcpStatus";
import type { McpServerEntry, McpToolEntry } from "../types";

const commands = vi.hoisted(() => ({
  getHarnessApprovalStatus: vi.fn(),
  getHarnessDrift: vi.fn(),
  planHarnessConfiguration: vi.fn(),
  getMcpStatus: vi.fn(),
  getMcpToolCatalog: vi.fn(),
  getMcpOtherServers: vi.fn(),
}));

vi.mock("../lib/commands", () => commands);
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../hooks/useWorkspace", () => ({
  useWorkspace: () => ({ navigateTo: vi.fn(), state: { currentWorkspace: { path: "C:/repo" } } }),
}));

// The names are not real tools: the page must show what the command
// returns, not a list that the frontend keeps.
const TOOLS: McpToolEntry[] = [
  { name: "alpha_read", category: "Lite", description: "Reads alpha. A second sentence." },
  { name: "beta_list", category: "Memory", description: "Lists beta." },
  { name: "alpha_write", category: "Lite", description: "Writes alpha." },
];

const SERVERS: McpServerEntry[] = [
  { name: "tokensave", host: "claude-code", file: ".mcp.json", command: "tokensave.exe", args: ["serve", "--path", "C:/repo"], written_by: "app", purpose: "Code Index" },
  { name: "github", host: "codex", file: ".codex/config.toml", command: "npx", args: ["github-mcp"], written_by: "operator", purpose: null },
];

describe("groupToolsByCategory", () => {
  it("keeps the registry order of the categories and of the tools", () => {
    expect(groupToolsByCategory(TOOLS).map((group) => [group.category, group.tools.map((tool) => tool.name)])).toEqual([
      ["Lite", ["alpha_read", "alpha_write"]],
      ["Memory", ["beta_list"]],
    ]);
  });
});

describe("McpView", () => {
  beforeEach(() => {
    commands.getHarnessApprovalStatus.mockResolvedValue(null);
    commands.getHarnessDrift.mockResolvedValue([]);
    commands.planHarnessConfiguration.mockResolvedValue(null);
    commands.getMcpStatus.mockResolvedValue(null);
    commands.getMcpToolCatalog.mockResolvedValue(TOOLS);
    commands.getMcpOtherServers.mockResolvedValue(SERVERS);
  });

  it("shows the tools of the command, by category, with the description of the registry", async () => {
    render(<McpView />);

    await screen.findByText("alpha_read");
    const rows = screen.getAllByRole("row").map((row) => row.textContent);
    expect(rows).toEqual(["ToolDoes", "Lite · 2", "alpha_readReads alpha. A second sentence.", "alpha_writeWrites alpha.", "Memory · 1", "beta_listLists beta."]);
    expect(screen.getByText("Reads alpha. A second sentence.").getAttribute("title")).toBe("Reads alpha. A second sentence.");
  });

  it("lists the other servers and marks the ones that the app wrote", async () => {
    render(<McpView />);

    const tokensave = (await screen.findByText("tokensave")).closest(".lt-item") as HTMLElement;
    expect(within(tokensave).getByText("tokensave.exe serve --path C:/repo")).toBeTruthy();
    expect(within(tokensave).getByText("app · Code Index")).toBeTruthy();

    const github = screen.getByText("github").closest(".lt-item") as HTMLElement;
    expect(within(github).getByText("operator")).toBeTruthy();
    expect(within(github).getByText(/Codex/)).toBeTruthy();
  });

  it("says so when no other server is registered", async () => {
    commands.getMcpOtherServers.mockResolvedValue([]);
    render(<McpView />);
    await waitFor(() => expect(screen.getByText("No other MCP server is registered.")).toBeTruthy());
  });
});
