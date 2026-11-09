import type { McpConnection, McpStatus, McpToolEntry } from "../types";

// The MCP chip of the top bar (#32): the registration state first, then the
// live connections of the sidecar.

export type McpChipTone = "good" | "idle" | "warn";

export interface McpChipView {
  tone: McpChipTone;
  label: string;
  /** The tooltip, one line for each connection and each problem. */
  lines: string[];
}

export const MCP_HOST_LABELS: Record<string, string> = {
  "claude-code": "Claude Code",
  codex: "Codex",
};

/** The host of a connection, with the name that the client gave as fallback. */
export function connectionHostLabel(connection: McpConnection): string {
  return MCP_HOST_LABELS[connection.host] ?? connection.client_name ?? "Unknown client";
}

/** `12s`, `4m`, `3h`, `2d`: how long ago, from two epoch times in seconds. */
export function formatAgo(thenSeconds: number, nowSeconds: number): string {
  const seconds = Math.max(0, Math.floor(nowSeconds - thenSeconds));
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}

/** The local time of day of an epoch time in seconds. */
export function formatStartTime(seconds: number): string {
  return new Date(seconds * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

/** The last tool of a connection and how long ago it ran. */
export function describeLastCall(connection: McpConnection, nowSeconds: number): string {
  if (!connection.last_tool) return "no tool call yet";
  if (connection.last_call == null) return connection.last_tool;
  return `${connection.last_tool} ${formatAgo(connection.last_call, nowSeconds)}`;
}

export function describeConnection(connection: McpConnection, nowSeconds: number): string {
  const version = connection.client_version ? ` ${connection.client_version}` : "";
  return `${connectionHostLabel(connection)}${version} · started ${formatStartTime(connection.started)} · ${describeLastCall(connection, nowSeconds)}`;
}

export function describeMcpChip(status: McpStatus | null, nowSeconds: number): McpChipView {
  if (!status) {
    return { tone: "idle", label: "MCP", lines: ["The MCP sidecar is not checked yet."] };
  }
  const connections = status.connections.map((connection) => describeConnection(connection, nowSeconds));
  const connected = connections.length ? connections : ["No agent host is connected."];

  if (status.registration !== "registered") {
    return {
      tone: "warn",
      label: `MCP ${status.registration}`,
      lines: [...status.problems, ...connected],
    };
  }
  if (status.connections.length > 0) {
    return { tone: "good", label: `MCP · ${status.connections.length} connected`, lines: connected };
  }
  return { tone: "idle", label: "MCP idle", lines: ["Registered for Claude Code and Codex.", ...connected] };
}

export interface McpToolGroup {
  category: string;
  tools: McpToolEntry[];
}

/**
 * The tools by category (#34). The categories come in the order of their
 * first tool in the registry, and the tools keep the registry order.
 */
export function groupToolsByCategory(tools: McpToolEntry[]): McpToolGroup[] {
  const groups: McpToolGroup[] = [];
  for (const tool of tools) {
    const group = groups.find((candidate) => candidate.category === tool.category);
    if (group) group.tools.push(tool);
    else groups.push({ category: tool.category, tools: [tool] });
  }
  return groups;
}
