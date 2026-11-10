import { formatAgo } from "../../lib/mcpStatus";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry, McpConnection, McpServerEntry, McpStatus, McpToolEntry } from "../../types";

/** The app registers the sidecar for both hosts on every open (#31). */
export const HOSTS = [
  { id: "claude-code", label: "Claude Code", file: ".mcp.json", key: "mcpServers.lmbrain-lite", command: "claude" },
  { id: "codex", label: "Codex", file: ".codex/config.toml", key: "mcp_servers.lmbrain-lite", command: "codex" },
] as const;

export type HostId = (typeof HOSTS)[number]["id"];

/** `live`: a sidecar runs for the host. `idle`: registered, no sidecar. `warn`: degraded. `unknown`: not checked yet. */
export type HostTone = "live" | "idle" | "warn" | "unknown";

export interface HostView {
  id: HostId;
  label: string;
  file: string;
  key: string;
  command: string;
  tone: HostTone;
  /** A short state, for example `connected`, `registered`, `failed`. */
  state: string;
  /** Why the host is degraded. */
  reason: string | null;
  connections: McpConnection[];
  /** The newest tool call of the host, in epoch seconds. */
  lastCall: number | null;
  lastTool: string | null;
}

export function hostView(id: HostId, status: McpStatus | null, plan: HarnessConfigurationPlan | null): HostView {
  const host = HOSTS.find((candidate) => candidate.id === id)!;
  const base = { id, label: host.label, file: host.file, key: host.key, command: host.command };
  if (!status) return { ...base, tone: "unknown", state: "not checked", reason: null, connections: [], lastCall: null, lastTool: null };
  const connections = status.connections.filter((connection) => connection.host === id);
  const newest = connections.reduce<McpConnection | null>((best, connection) => ((connection.last_call ?? -1) > (best?.last_call ?? -1) ? connection : best), null);
  const file = status.hosts.find((registered) => registered.host === id) ?? null;
  const notReady = plan?.hosts.find((planned) => planned.host === id)?.ready === false;
  let tone: HostTone = connections.length > 0 ? "live" : "idle";
  let state = connections.length > 0 ? (connections.length === 1 ? "connected" : `${connections.length} connected`) : "registered";
  let reason: string | null = null;
  if (file && file.state !== "written") {
    tone = "warn";
    state = file.state;
    reason = file.detail ?? `${host.file} is ${file.state}.`;
  } else if (!status.command_resolves) {
    tone = "warn";
    state = "command missing";
    reason = "The sidecar command does not resolve to an executable.";
  } else if (notReady) {
    tone = connections.length > 0 ? "live" : "warn";
    reason = "The harness prerequisites of this host are missing.";
  }
  return { ...base, tone, state, reason, connections, lastCall: newest?.last_call ?? null, lastTool: newest?.last_tool ?? null };
}

/** A tool call is recent for this many seconds: the link shows it as a particle. */
export const RECENT_CALL_SECONDS = 60;

/** The key of the particle for the newest call of a host, or `null` when the call is not recent. */
export function particleKey(host: HostView, nowSeconds: number): string | null {
  if (host.lastCall == null || nowSeconds - host.lastCall > RECENT_CALL_SECONDS) return null;
  return `${host.id}:${host.lastCall}:${host.lastTool ?? ""}`;
}

export function hostSummary(host: HostView, nowSeconds: number): string {
  const call = host.lastTool ? `, last call ${host.lastTool}${host.lastCall != null ? ` ${formatAgo(host.lastCall, nowSeconds)}` : ""}` : "";
  return `${host.label}: ${host.state}${host.reason ? ` (${host.reason})` : ""}${call}`;
}

/** The newest call of each tool over all the connections, in epoch seconds. */
export function lastCalls(status: McpStatus | null): Map<string, number> {
  const calls = new Map<string, number>();
  for (const connection of status?.connections ?? []) {
    if (!connection.last_tool || connection.last_call == null) continue;
    const previous = calls.get(connection.last_tool);
    if (previous === undefined || connection.last_call > previous) calls.set(connection.last_tool, connection.last_call);
  }
  return calls;
}

export function matchesTool(tool: McpToolEntry, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [tool.name, tool.description, tool.category, ...tool.parameters.map((parameter) => parameter.name)].some((text) => text.toLowerCase().includes(needle));
}

/** The categories in registry order, with their counts. */
export function categoryCounts(tools: McpToolEntry[]): Array<[string, number]> {
  const counts = new Map<string, number>();
  for (const tool of tools) counts.set(tool.category, (counts.get(tool.category) ?? 0) + 1);
  return [...counts.entries()];
}

export function serverOwner(server: McpServerEntry): string {
  return server.written_by === "app" ? "written by LMBrain" : "yours";
}

export type StepState = "done" | "current" | "todo" | "warn";

export interface ApprovalStep {
  id: "declared" | "approved" | "applied";
  label: string;
  state: StepState;
  detail: string;
}

export function shortDigest(digest: string | null | undefined): string {
  return digest ? `${digest.replace(/^sha256:/, "").slice(0, 12)}…` : "—";
}

/**
 * The approval of HARNESSES.json as three steps. A manifest is declared,
 * the operator approves its exact digest on this machine, and the app
 * applies it. Drift after the approval makes the last step amber.
 */
export function approvalSteps(approval: HarnessApprovalStatus | null, drift: HarnessDriftEntry[]): ApprovalStep[] {
  const state = approval?.state ?? "unconfigured";
  const declared: ApprovalStep =
    state === "unconfigured"
      ? { id: "declared", label: "Declared", state: "current", detail: "No HARNESSES.json in the kit." }
      : { id: "declared", label: "Declared", state: "done", detail: `Digest ${shortDigest(approval?.manifest_digest)}` };
  const approved: ApprovalStep =
    state === "approved"
      ? { id: "approved", label: "Approved", state: "done", detail: approval?.approved_by ? `By ${approval.approved_by}${approval.approved_at ? ` · ${approval.approved_at.slice(0, 10)}` : ""}` : "On this machine" }
      : state === "stale"
        ? { id: "approved", label: "Approved", state: "warn", detail: `The manifest changed after the approval of ${shortDigest(approval?.approved_digest)}.` }
        : state === "approval-required"
          ? { id: "approved", label: "Approved", state: "current", detail: "Waits for the approval of its digest (harness_manifest_approve)." }
          : { id: "approved", label: "Approved", state: "todo", detail: "After a manifest is declared." };
  const applied: ApprovalStep =
    state !== "approved"
      ? { id: "applied", label: "Applied", state: "todo", detail: "After the approval." }
      : drift.length > 0
        ? { id: "applied", label: "Applied", state: "warn", detail: `${drift.length} ${drift.length === 1 ? "file differs" : "files differ"} from the approved state.` }
        : { id: "applied", label: "Applied", state: "done", detail: "The native files match the approved state." };
  return [declared, approved, applied];
}
