export * from "./generated";

import type { Diagnostic, ProjectDigest } from "./generated";
export type KitDiagnostic = Diagnostic;
/** The Pulse page renders the same digest the `lite_digest` MCP tool returns. */
export type PulseData = ProjectDigest;

// ─── UI and view-only types ───────────────────────────────────────

export interface GitWorktree {
  name: string;
  path: string;
  branch: string | null;
  head: string | null;
  prunable: boolean;
  locked: boolean;
  details: GitDetails | null;
}

export type HarnessApprovalState = "unconfigured" | "approval-required" | "approved" | "stale";

export interface HarnessApprovalStatus {
  state: HarnessApprovalState;
  manifest_digest: string | null;
  approved_digest: string | null;
  approved_at: string | null;
  approved_by: string | null;
  workspace_fingerprint: string;
}

export type HarnessPreviewAction = "preserved" | "added" | "changed" | "conflicted";

export interface HarnessNativeFilePreview {
  path: string;
  owned_paths: string[];
  action: HarnessPreviewAction;
  detail: string;
}

export interface HarnessToolReadiness {
  tool: string;
  available: boolean;
  resolved_path: string | null;
}

export interface HarnessBrowserMcpCapability {
  provider: "playwright";
  /** `isolated`: the provider spawns its own throwaway Chromium. It is the only mode. */
  mode: "isolated";
  headed?: boolean;
}

export interface HarnessBrowserMcpReadiness {
  provider: string;
  package_available: boolean;
  package_version: string | null;
  browser_runtime_found: boolean;
  state: "configured" | "prerequisite-ready" | "active" | "inactive-lazy" | "failed" | "unknown";
  detail: string;
}

export interface HarnessHostPlan {
  host: "claude-code" | "codex";
  effective: {
    enabled: boolean;
    required_tools: string[];
    environment: Record<string, string>;
    lsp?: { required: boolean };
    browser_mcp?: HarnessBrowserMcpCapability;
  };
  supported_capabilities: string[];
  tools: HarnessToolReadiness[];
  lsp: {
    configured: boolean;
    prerequisite_ready: boolean;
    state: "configured" | "prerequisite-ready" | "active" | "inactive-lazy" | "failed" | "unknown";
  } | null;
  browser_mcp: HarnessBrowserMcpReadiness | null;
  native_files: HarnessNativeFilePreview[];
  ready: boolean;
}

export interface HarnessConfigurationPlan {
  manifest_digest: string;
  hosts: HarnessHostPlan[];
  has_conflicts: boolean;
}

export interface HarnessDriftEntry {
  path: string;
  state: "changed" | "missing";
  expected_digest: string;
  actual_digest: string | null;
}

export type AppView =
  | "pulse"
  | "wiki"
  | "memory"
  | "roadmap"
  | "insights"
  | "code-analysis"
  | "dreams"
  | "feedback"
  | "design"
  | "visual-review"
  | "look-board"
  | "scenes"
  | "performance"
  | "assets"
  | "mcp"
  | "repository"
  | "environment"
  | "skills"
  | "harnesses"
  | "settings";

export interface DetailArtifact {
  title: string;
  path: string;
}

export interface GitFile {
  path: string;
  status: "staged" | "unstaged" | "untracked" | "conflicted" | "deleted" | "renamed";
  diff_target: GitDiffTarget;
  original_path: string | null;
  /** Lines added, from `git diff --numstat`. `null` for a binary file. */
  additions: number | null;
  /** Lines removed. `null` for a binary file. */
  deletions: number | null;
}

export interface GitCommit {
  hash: string;
  short_hash: string;
  subject: string;
  author: string;
  /** The committer date, in RFC 3339. */
  date: string;
  /** The tags that point to the commit. */
  tags: string[];
}

export type GitDiffTarget = "staged" | "unstaged" | "untracked" | "conflicted";

export interface GitFileDiff {
  path: string;
  diff: string;
  binary: boolean;
  truncated: boolean;
}

export interface GitDetails {
  branch: string;
  current_commit: string;
  ahead: number;
  behind: number;
  remote_url: string | null;
  owner: string | null;
  repo: string | null;
  files: GitFile[];
  head_subject: string | null;
  /** The upstream branch, for example `origin/main`. */
  upstream: string | null;
  /** The newest commits of HEAD, newest first. */
  recent_commits: GitCommit[];
}

export interface GitHubPullRequest {
  number: number;
  title: string;
  html_url: string;
  state: string;
  user: string;
  draft: boolean;
  created_at: string;
  updated_at: string;
  head_branch: string;
  head_sha: string;
  /** `null` when the app did not read the reviews (no token). */
  review_state: "approved" | "changes_requested" | "commented" | "review_required" | null;
  /** `null` when the app did not read the check runs. */
  checks: GitHubChecks | null;
}

export interface GitHubChecks {
  passed: number;
  failed: number;
  pending: number;
  skipped: number;
}

export interface GitHubWorkflowRun {
  id: number;
  name: string;
  display_title: string;
  head_branch: string;
  head_sha: string;
  status: string;
  conclusion: string | null;
  event: string;
  run_number: number;
  run_attempt: number;
  actor: string | null;
  html_url: string;
  created_at: string;
  updated_at: string;
  run_started_at: string | null;
}

export interface GitHubDashboard {
  has_token: boolean;
  pull_requests: GitHubPullRequest[];
  workflow_runs: GitHubWorkflowRun[];
}

// ─── Updates ─────────────────────────────────────────────────────

/** Why an update check could not produce an answer. Mirrors `UpdateBlocker`. */
export type UpdateBlocker =
  | "no-token"
  | "token-rejected"
  | "no-access"
  | "offline"
  | "no-release"
  | "no-manifest"
  | "unsupported-platform"
  | "unexpected";

export interface UpdateStatus {
  current_version: string;
  available_version: string | null;
  notes: string | null;
  pub_date: string | null;
  blocked_by: UpdateBlocker | null;
  checked_at: string | null;
  check_on_launch: boolean;
}

export interface UpdateSettings {
  check_on_launch: boolean;
  last_checked: string | null;
}

/** The "Reduce GPU use" setting (#89). */
export interface GraphicsSettings {
  reduce_gpu: boolean;
  /** The web view of this platform can start without the GPU. */
  web_view_supported: boolean;
  /** The web view runs with other arguments than the setting asks for. */
  restart_required: boolean;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}
