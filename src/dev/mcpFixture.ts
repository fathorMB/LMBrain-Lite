// Sample data for the MCP page in `?mock`.
// `?mock&mcp=idle`: registered, no sidecar, the manifest waits for approval.
// `?mock&mcp=degraded`: Codex failed, the command does not resolve, the approval is stale.
// `?mock&mcp=empty`: no tool list, no other server, no manifest.
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry, McpServerEntry, McpStatus, McpToolEntry } from "../types";
import { MOCK_MCP_TOOL_CATALOG } from "./mcpToolCatalog.generated";

type McpMode = "live" | "idle" | "degraded" | "empty";

function mode(): McpMode {
  const value = new URLSearchParams(window.location.search).get("mcp");
  return value === "idle" || value === "degraded" || value === "empty" ? value : "live";
}

const COMMAND = "C:\\Program Files\\LMBrain Lite\\lmbrain-lite-mcp.exe";

export function mcpStatusFixture(): McpStatus {
  const now = Math.floor(Date.now() / 1000);
  const current = mode();
  if (current === "degraded") {
    return {
      registration: "degraded",
      command: COMMAND,
      command_resolves: false,
      hosts: [
        { host: "claude-code", file: ".mcp.json", state: "written", detail: null },
        { host: "codex", file: ".codex/config.toml", state: "failed", detail: "The file is not valid TOML: line 4, an unclosed table." },
      ],
      problems: ["The command does not resolve to an executable.", ".codex/config.toml could not be written."],
      connections: [{ pid: 18244, host: "claude-code", client_name: "claude-code", client_version: "2.1.0", started: now - 5400, last_tool: "lite_digest", last_call: now - 3000 }],
    };
  }
  return {
    registration: "registered",
    command: COMMAND,
    command_resolves: true,
    hosts: [
      { host: "claude-code", file: ".mcp.json", state: "written", detail: null },
      { host: "codex", file: ".codex/config.toml", state: "written", detail: null },
    ],
    problems: [],
    connections:
      current === "live"
        ? [
            { pid: 18244, host: "claude-code", client_name: "claude-code", client_version: "2.1.0", started: now - 1500, last_tool: "lite_task_set", last_call: now - 8 },
            { pid: 18990, host: "claude-code", client_name: "claude-code", client_version: "2.1.0", started: now - 600, last_tool: "lite_digest", last_call: now - 140 },
            { pid: 20112, host: "codex", client_name: "codex-mcp-client", client_version: "0.144.1", started: now - 240, last_tool: "lite_roadmap", last_call: now - 20 },
          ]
        : [],
  };
}

export function mcpCatalogFixture(): McpToolEntry[] {
  return mode() === "empty" ? [] : MOCK_MCP_TOOL_CATALOG;
}

export function mcpServersFixture(): McpServerEntry[] {
  if (mode() === "empty") return [];
  return [
    { name: "tokensave", host: "claude-code", file: ".mcp.json", command: "C:\\Tools\\tokensave.exe", args: ["serve", "--path", "C:\\Git\\atlas-api"], written_by: "app", purpose: "Code Index" },
    { name: "playwright", host: "claude-code", file: ".mcp.json", command: "npx", args: ["@playwright/mcp@latest", "--isolated"], written_by: "app", purpose: "Browser capability" },
    { name: "github", host: "claude-code", file: ".mcp.json", command: "npx", args: ["-y", "@modelcontextprotocol/server-github"], written_by: "operator", purpose: null },
    { name: "tokensave", host: "codex", file: ".codex/config.toml", command: "tokensave", args: ["serve"], written_by: "operator", purpose: null },
  ];
}

const DIGEST = "sha256:9f2c41ab77e0d3c5b8a1f4e6d2c09b7a5e3f1d8c6b4a2e0f9d7c5b3a1e8f6d4c";
const OLD_DIGEST = "sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b";

export function harnessApprovalFixture(): HarnessApprovalStatus {
  const base = { approved_at: null, approved_by: null, approved_digest: null, workspace_fingerprint: "x" };
  switch (mode()) {
    case "empty":
      return { ...base, state: "unconfigured", manifest_digest: null };
    case "idle":
      return { ...base, state: "approval-required", manifest_digest: DIGEST };
    case "degraded":
      return { state: "stale", manifest_digest: DIGEST, approved_digest: OLD_DIGEST, approved_at: "2026-10-02T09:12:00Z", approved_by: "moreno", workspace_fingerprint: "x" };
    default:
      return { state: "approved", manifest_digest: DIGEST, approved_digest: DIGEST, approved_at: "2026-11-03T16:40:00Z", approved_by: "moreno", workspace_fingerprint: "x" };
  }
}

export function harnessDriftFixture(): HarnessDriftEntry[] {
  if (mode() !== "live") return [];
  return [
    { path: ".claude/settings.json", state: "changed", expected_digest: "sha256:4be1c0aa93d2", actual_digest: "sha256:77d0e1f5a8c3" },
    { path: ".codex/hooks.json", state: "missing", expected_digest: "sha256:0c9a4e7b21f6", actual_digest: null },
  ];
}

export function harnessPlanFixture(): HarnessConfigurationPlan {
  const current = mode();
  if (current === "empty") return { manifest_digest: "", hosts: [], has_conflicts: false };
  const conflicts = current === "degraded";
  return {
    manifest_digest: DIGEST,
    has_conflicts: conflicts,
    hosts: [
      {
        host: "claude-code",
        effective: { enabled: true, required_tools: ["node", "rust-analyzer"], environment: {}, lsp: { required: true }, browser_mcp: { provider: "playwright", mode: "isolated" } },
        supported_capabilities: ["lsp", "browser_mcp"],
        tools: [
          { tool: "node", available: true, resolved_path: "C:/Program Files/nodejs/node.exe" },
          { tool: "rust-analyzer", available: true, resolved_path: "C:/Users/dev/.cargo/bin/rust-analyzer.exe" },
        ],
        lsp: { configured: true, prerequisite_ready: true, state: "configured" },
        browser_mcp: { provider: "playwright", package_available: true, package_version: "0.0.41", browser_runtime_found: true, state: "prerequisite-ready", detail: "Chromium found" },
        native_files: [
          { path: ".claude/settings.json", owned_paths: ["env", "enabledPlugins"], action: "changed", detail: "Adds the LSP plugin and two environment values." },
          { path: ".mcp.json", owned_paths: ["mcpServers.playwright"], action: "preserved", detail: "The playwright server is already as planned." },
        ],
        ready: true,
      },
      {
        host: "codex",
        effective: { enabled: true, required_tools: ["node"], environment: {} },
        supported_capabilities: [],
        tools: [{ tool: "node", available: !conflicts, resolved_path: conflicts ? null : "C:/Program Files/nodejs/node.exe" }],
        lsp: null,
        browser_mcp: null,
        native_files: [
          { path: ".codex/hooks.json", owned_paths: ["hooks"], action: conflicts ? "conflicted" : "added", detail: conflicts ? "The file has hooks that the manifest does not own." : "Creates the hooks of the manifest." },
        ],
        ready: !conflicts,
      },
    ],
  };
}
