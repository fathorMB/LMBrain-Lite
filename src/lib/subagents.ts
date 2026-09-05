import type { ClaudeModel, ReworkRoute, SessionInfo, SubagentRequest, SubagentTier } from "../types";

/** The model a tier resolves to. Mirrors `model_for_tier` in the backend; Opus is never offered. */
export function modelForTier(tier: SubagentTier): ClaudeModel {
  return tier === "implementation" ? "sonnet" : "haiku";
}

/** Sub-agents never resolve to Opus: the cheap tiers are the point. */
export const SUBAGENT_MODELS: ClaudeModel[] = ["sonnet", "haiku"];

/**
 * Where a rework will go, cheapest first (#22). Mirrors `rework_route` in the
 * backend so the card can say it before the operator confirms: into the
 * running session; by resuming the host's own session when the app assigned
 * one; otherwise a fresh session whose context is not reused.
 */
export function reworkRoute(original: SubagentRequest, sessions: SessionInfo[]): ReworkRoute {
  const session = sessions.find((candidate) => candidate.id === original.session_id);
  if (session?.status === "running") return "live";
  if (original.host === "claude" && original.host_session_id) return "resumed";
  return "fresh";
}

export const REWORK_ROUTE_LABEL: Record<ReworkRoute, string> = {
  live: "Route 1 · into the running session, context reused",
  resumed: "Route 2 · resumes the host session by id, context reused",
  fresh: "Route 3 · fresh session, context NOT reused",
};

/** `agent/<task-id>-<slug>`: the branch a dispatched sub-agent gets (#18). Mirrors `agent_branch` in the backend. */
export function agentBranch(task: string, name: string): string {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9.]+/g, "-")
    .replace(/^[-.]+|[-.]+$/g, "");
  return `agent/${task.toLowerCase().replace(/\//g, "-")}-${slug || "worktree"}`;
}
