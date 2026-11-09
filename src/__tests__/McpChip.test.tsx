import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { McpChip } from "../components/Layout/McpChip";
import { describeMcpChip, formatAgo } from "../lib/mcpStatus";
import type { McpConnection, McpStatus } from "../types";

const NOW = 1_800_000_000;

function status(overrides: Partial<McpStatus> = {}): McpStatus {
  return {
    registration: "registered",
    command: "C:\\Apps\\lmbrain-lite-mcp.exe",
    command_resolves: true,
    hosts: [
      { host: "claude-code", file: ".mcp.json", state: "written", detail: null },
      { host: "codex", file: ".codex/config.toml", state: "written", detail: null },
    ],
    problems: [],
    connections: [],
    ...overrides,
  };
}

const claude: McpConnection = {
  pid: 10,
  host: "claude-code",
  client_name: "claude-code",
  client_version: "2.1.0",
  started: NOW - 600,
  last_tool: "lite_context",
  last_call: NOW - 12,
};
const codex: McpConnection = {
  pid: 20,
  host: "codex",
  client_name: "codex-mcp-client",
  client_version: "0.144.1",
  started: NOW - 60,
  last_tool: null,
  last_call: null,
};

describe("describeMcpChip", () => {
  it("is idle when the server is registered and no host is connected", () => {
    const view = describeMcpChip(status(), NOW);
    expect(view.tone).toBe("idle");
    expect(view.label).toBe("MCP idle");
    expect(view.lines).toContain("No agent host is connected.");
  });

  it("counts the connections and names the host of each", () => {
    const view = describeMcpChip(status({ connections: [claude, codex] }), NOW);
    expect(view.tone).toBe("good");
    expect(view.label).toBe("MCP · 2 connected");
    expect(view.lines).toHaveLength(2);
    expect(view.lines[0]).toContain("Claude Code 2.1.0");
    expect(view.lines[0]).toContain("lite_context 12s ago");
    expect(view.lines[1]).toContain("Codex 0.144.1");
    expect(view.lines[1]).toContain("no tool call yet");
  });

  it("shows degraded with the reason, also when a host is connected", () => {
    const problem = ".codex/config.toml was not written: access denied";
    const view = describeMcpChip(status({ registration: "degraded", problems: [problem], connections: [claude] }), NOW);
    expect(view.tone).toBe("warn");
    expect(view.label).toBe("MCP degraded");
    expect(view.lines[0]).toBe(problem);
    expect(view.lines[1]).toContain("Claude Code");
  });

  it("shows missing when the command does not resolve", () => {
    const problem = "The command `lmbrain-lite-mcp` does not resolve to an executable.";
    const view = describeMcpChip(status({ registration: "missing", command_resolves: false, problems: [problem] }), NOW);
    expect(view.tone).toBe("warn");
    expect(view.label).toBe("MCP missing");
    expect(view.lines).toContain(problem);
  });

  it("stays neutral before the first answer", () => {
    expect(describeMcpChip(null, NOW)).toMatchObject({ tone: "idle", label: "MCP" });
  });

  it("uses the client name for a host that it does not know", () => {
    const inspector = { ...codex, host: "unknown", client_name: "inspector", client_version: null };
    expect(describeMcpChip(status({ connections: [inspector] }), NOW).lines[0]).toContain("inspector ·");
  });
});

describe("formatAgo", () => {
  it("uses the largest unit that fits", () => {
    expect(formatAgo(NOW - 5, NOW)).toBe("5s ago");
    expect(formatAgo(NOW - 150, NOW)).toBe("2m ago");
    expect(formatAgo(NOW - 7300, NOW)).toBe("2h ago");
    expect(formatAgo(NOW - 200_000, NOW)).toBe("2d ago");
    expect(formatAgo(NOW + 30, NOW)).toBe("0s ago");
  });
});

describe("McpChip", () => {
  it("shows the state, lists the connections in the tooltip, and opens the MCP view", () => {
    const onOpen = vi.fn();
    render(<McpChip status={status({ connections: [claude] })} onOpen={onOpen} now={NOW} />);

    const chip = screen.getByRole("button", { name: /MCP · 1 connected/ });
    expect(chip.getAttribute("title")).toContain("Claude Code 2.1.0");
    expect(chip.querySelector("[data-tone]")?.getAttribute("data-tone")).toBe("good");
    fireEvent.click(chip);
    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it("uses the warning dot for a registration problem", () => {
    render(<McpChip status={status({ registration: "missing", problems: ["nothing was written"] })} onOpen={() => {}} now={NOW} />);
    const chip = screen.getByRole("button", { name: /MCP missing/ });
    expect(chip.querySelector(".lt-dot--warn")).not.toBeNull();
    expect(chip.getAttribute("title")).toContain("nothing was written");
  });
});
