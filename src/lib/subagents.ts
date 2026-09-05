import type { ClaudeModel, SubagentTier } from "../types";

/** The model a tier resolves to. Mirrors `model_for_tier` in the backend; Opus is never offered. */
export function modelForTier(tier: SubagentTier): ClaudeModel {
  return tier === "implementation" ? "sonnet" : "haiku";
}

/** Sub-agents never resolve to Opus: the cheap tiers are the point. */
export const SUBAGENT_MODELS: ClaudeModel[] = ["sonnet", "haiku"];
