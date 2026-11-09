import type { CodeIndexStatus, HarnessApprovalStatus, HarnessDriftEntry, HarnessPreviewAction, HarnessStatus } from "../../types";

/** `ready`: green. `busy`: working now. `degraded`: amber. `absent`: dim. */
export type ToolTone = "ready" | "busy" | "degraded" | "absent";

export type ToolId = "claude" | "codex" | "tokensave" | "git" | "harness";

export interface ToolTile {
  id: ToolId;
  name: string;
  tone: ToolTone;
  /** A short state, for example `installed`, `update needed`, `not found`. */
  state: string;
  version: string | null;
  /** What makes the tile ready, when it is not. */
  fix: string | null;
}

export const TONE_VALUE: Record<ToolTone, number> = { ready: 1, busy: 0.75, degraded: 0.5, absent: 0 };
export const TONE_COLOR: Record<ToolTone, string> = { ready: "var(--good)", busy: "var(--cyan)", degraded: "var(--warn)", absent: "var(--dim)" };

export function hostTile(id: "claude" | "codex", status: HarnessStatus | null): ToolTile {
  const name = id === "claude" ? "Claude Code" : "Codex";
  if (!status) return { id, name, tone: "absent", state: "not checked", version: null, fix: null };
  if (status.state === "installed") return { id, name: status.label || name, tone: "ready", state: "installed", version: status.version, fix: null };
  if (status.state === "error") return { id, name: status.label || name, tone: "degraded", state: "error", version: status.version, fix: status.detail ?? `Check the ${name} install.` };
  return { id, name: status.label || name, tone: "absent", state: "not found", version: null, fix: `Install it: ${status.install_command}` };
}

const INDEX_STATE: Record<CodeIndexStatus["state"], [ToolTone, string]> = {
  ready: ["ready", "ready"],
  indexing: ["busy", "indexing"],
  syncing: ["busy", "syncing"],
  "not-indexed": ["degraded", "not indexed"],
  failed: ["degraded", "failed"],
  "binary-outdated": ["degraded", "update needed"],
  "binary-missing": ["absent", "not found"],
  disabled: ["absent", "off"],
};

export function tokensaveTile(status: CodeIndexStatus | null): ToolTile {
  if (!status) return { id: "tokensave", name: "tokensave", tone: "absent", state: "not checked", version: null, fix: null };
  const [tone, state] = INDEX_STATE[status.state];
  const fix =
    status.state === "binary-missing"
      ? "Install tokensave, then select Check again."
      : status.state === "binary-outdated"
        ? `Upgrade tokensave to ${status.binary.min_version} or later.`
        : status.state === "not-indexed"
          ? "Select Sync now to build the index."
          : status.state === "failed"
            ? "Read the error, then select Rebuild index."
            : status.state === "disabled"
              ? "Turn the Code Index on for this workspace."
              : null;
  return { id: "tokensave", name: "tokensave", tone, state, version: status.binary.version, fix };
}

export function gitTile(version: string | null | undefined): ToolTile {
  if (version === undefined) return { id: "git", name: "git", tone: "absent", state: "not checked", version: null, fix: null };
  if (version === null) return { id: "git", name: "git", tone: "absent", state: "not found", version: null, fix: "Install Git from git-scm.com, then open the workspace again." };
  return { id: "git", name: "git", tone: "ready", state: "installed", version, fix: null };
}

export function harnessTile(approval: HarnessApprovalStatus | null, drift: HarnessDriftEntry[], conflicts: boolean): ToolTile {
  const base = { id: "harness" as const, name: "Harness manifest", version: null };
  if (!approval) return { ...base, tone: "absent", state: "not checked", fix: null };
  switch (approval.state) {
    case "unconfigured":
      return { ...base, tone: "absent", state: "no manifest", fix: "Ask the lead to declare HARNESSES.json with harness_config_set." };
    case "approval-required":
      return { ...base, tone: "degraded", state: conflicts ? "conflicts" : "waits for approval", fix: conflicts ? "Ask the lead to resolve the conflicts first." : "Ask the lead to preview the plan and approve its digest with harness_manifest_approve." };
    case "stale":
      return { ...base, tone: "degraded", state: "approval is old", fix: "The manifest changed after the approval. Ask the lead to approve the new digest." };
    default:
      return drift.length > 0
        ? { ...base, tone: "degraded", state: `${drift.length} drifted`, fix: "Ask the lead to apply the manifest again with harness_config_apply." }
        : { ...base, tone: "ready", state: "applied", fix: null };
  }
}

/** The freshness of the index against the working tree. */
export interface Freshness {
  /** 1 when the index is newer than the last change, down to 0 after a day behind. */
  score: number;
  /** Minutes that the index is behind the tree. 0 when it is fresh. */
  behindMinutes: number;
  /** The time of the index, RFC 3339. */
  indexedAt: string | null;
  label: string;
}

/** The index is behind for this long, the score is 0. */
export const STALE_AFTER_MINUTES = 24 * 60;

export function freshness(status: CodeIndexStatus | null): Freshness | null {
  if (!status || !status.index.present) return null;
  const indexedAt = status.last_sync ?? status.index.db_modified;
  const index = indexedAt ? Date.parse(indexedAt) : Number.NaN;
  const tree = status.index.tree_modified ? Date.parse(status.index.tree_modified) : Number.NaN;
  if (Number.isNaN(index)) return { score: 0, behindMinutes: 0, indexedAt, label: "unknown" };
  if (Number.isNaN(tree) || tree <= index) return { score: 1, behindMinutes: 0, indexedAt, label: "fresh" };
  const behind = Math.round((tree - index) / 60_000);
  return { score: Math.max(0, 1 - behind / STALE_AFTER_MINUTES), behindMinutes: behind, indexedAt, label: `${duration(behind)} behind` };
}

export function freshnessColor(fresh: Freshness): string {
  if (fresh.score >= 1) return "var(--good)";
  if (fresh.score >= 0.5) return "var(--cyan)";
  if (fresh.score > 0) return "var(--warn)";
  return "var(--crit)";
}

/** `4 min`, `3 h`, `2 d`. */
export function duration(minutes: number): string {
  if (minutes < 60) return `${Math.max(1, minutes)} min`;
  const hours = Math.round(minutes / 60);
  if (hours < 48) return `${hours} h`;
  return `${Math.round(hours / 24)} d`;
}

export function ago(iso: string | null, now: Date = new Date()): string | null {
  if (!iso) return null;
  const at = Date.parse(iso);
  if (Number.isNaN(at)) return iso;
  const minutes = Math.floor((now.getTime() - at) / 60_000);
  if (minutes < 1) return "just now";
  return `${duration(minutes)} ago`;
}

export function formatBytes(bytes: number | null): string | null {
  if (bytes === null) return null;
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** The badge of a planned native file. */
export const FILE_ACTION: Record<HarnessPreviewAction, { label: string; tone: "create" | "update" | "unchanged" | "conflict" }> = {
  added: { label: "create", tone: "create" },
  changed: { label: "update", tone: "update" },
  preserved: { label: "unchanged", tone: "unchanged" },
  conflicted: { label: "conflict", tone: "conflict" },
};
