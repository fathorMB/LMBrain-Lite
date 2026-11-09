import { invoke } from "@tauri-apps/api/core";
import type {
  AgentHost,
  BrowserStatus,
  ClaudeModel,
  InsightsData,
  SubagentDispatchOutcome,
  SubagentRequest,
  DispatchTarget,
  HarnessSettings,
  CodeIndexSettings,
  CodeIndexStatus,
  TokensaveProbe,
  SubagentSettings,
  TakeoverResult,
  DesignMockup,
  DesignMockupHtml,
  DirEntry,
  Dream,
  FileContent,
  GitDetails,
  GitDiffTarget,
  GitFileDiff,
  GitHubDashboard,
  KitMigrationPreview,
  KitMigrationResult,
  UpdateSettings,
  UpdateStatus,
  GitInfo,
  GitWorktree,
  HarnessApprovalStatus,
  HarnessConfigurationPlan,
  HarnessDriftEntry,
  HarnessStatus,
  HarnessUpdateRequest,
  HarnessUpdateResult,
  KitDiagnostic,
  KitFeedbackReport,
  LogEntry,
  Milestone,
  MilestoneSummary,
  ModelRoute,
  OllamaModel,
  ParsedDocument,
  ProjectStatistics,
  PulseData,
  Roadmap,
  SessionInfo,
  Skill,
  WikiPage,
  WikiTree,
  WorkspaceInfo,
  WorkspaceSnapshot,
  WorkspaceSummary,
} from "../types";

// ─── Workspace ───────────────────────────────────────────────────

export async function openWorkspace(path: string): Promise<WorkspaceInfo> {
  return invoke("open_workspace", { path });
}

export async function initializeWorkspaceKit(path: string): Promise<WorkspaceInfo> {
  return invoke("initialize_workspace_kit", { path });
}

/** The mechanical take-over of an LMBrain standard project (#23); `.lmbrain/` is never written. */
export async function takeoverStandardProject(path: string): Promise<TakeoverResult> {
  return invoke("takeover_standard_project", { path });
}

export async function listRecentWorkspaces(): Promise<WorkspaceSummary[]> {
  return invoke("list_recent_workspaces");
}

export async function removeRecentWorkspace(path: string): Promise<void> {
  return invoke("remove_recent_workspace", { path });
}

// ─── Files ───────────────────────────────────────────────────────

export async function readFile(path: string): Promise<FileContent> {
  return invoke("read_file", { path });
}

export async function listDirectory(path: string): Promise<DirEntry[]> {
  return invoke("list_directory", { path });
}

export async function parseMarkdown(path: string): Promise<ParsedDocument> {
  return invoke("parse_markdown", { path });
}

export async function saveTextFile(path: string, content: string): Promise<void> {
  return invoke("write_export_file", { path, content });
}

// ─── Project state (Lite) ────────────────────────────────────────

export async function getPulseData(): Promise<PulseData> {
  return invoke("get_pulse_data");
}

export async function getWorkspaceSnapshot(): Promise<WorkspaceSnapshot> {
  return invoke("get_workspace_snapshot");
}

export async function getRoadmap(): Promise<Roadmap> {
  return invoke("get_roadmap");
}

export async function getProjectLog(limit?: number): Promise<LogEntry[]> {
  return invoke("get_project_log", { limit: limit ?? null });
}

/** The one operator control point: `proposed -> approved`. */
export async function approveMilestone(milestoneId: string): Promise<Milestone> {
  return invoke("approve_milestone", { milestoneId });
}

export async function reorderMilestones(milestoneIds: string[]): Promise<MilestoneSummary[]> {
  return invoke("reorder_milestones", { milestoneIds });
}

export async function getDreams(): Promise<Dream[]> {
  return invoke("get_dreams");
}

export async function getKitFeedback(): Promise<KitFeedbackReport> {
  return invoke("get_kit_feedback");
}

export async function getSkills(): Promise<Skill[]> {
  return invoke("get_skills");
}

export async function getProjectStatistics(): Promise<ProjectStatistics> {
  return invoke("get_project_statistics");
}

export async function getDiagnostics(): Promise<KitDiagnostic[]> {
  return invoke("get_diagnostics");
}

// ─── Insights (#21) ──────────────────────────────────────────────

export async function getInsights(): Promise<InsightsData> {
  return invoke("get_insights");
}

// ─── Design ──────────────────────────────────────────────────────

export async function getDesignMockups(): Promise<DesignMockup[]> {
  return invoke("get_design_mockups");
}

export async function readDesignMockupHtml(entryPath: string): Promise<DesignMockupHtml> {
  return invoke("read_design_mockup_html", { entryPath });
}

export async function readDesignMockupPreviewHtml(entryPath: string): Promise<DesignMockupHtml> {
  return invoke("read_design_mockup_preview_html", { entryPath });
}

// ─── Wiki ────────────────────────────────────────────────────────

export async function getWikilinkIndex(): Promise<Record<string, string[]>> {
  return invoke("get_wikilink_index");
}

export interface SearchResult {
  path: string;
  snippet: string;
}

export async function searchContent(query: string): Promise<SearchResult[]> {
  return invoke("search_content", { query });
}

export async function getWikiTree(): Promise<WikiTree> {
  return invoke("get_wiki_tree");
}

export async function getWikiPage(path: string): Promise<WikiPage> {
  return invoke("get_wiki_page", { path });
}

// ─── Git and GitHub ──────────────────────────────────────────────

export async function getGitInfo(): Promise<GitInfo> {
  return invoke("get_git_info");
}

export async function getGitDetails(): Promise<GitDetails> {
  return invoke("get_git_details");
}

export async function getGitFileDiff(
  path: string,
  diffTarget: GitDiffTarget,
  worktree?: string,
): Promise<GitFileDiff> {
  return invoke("get_git_file_diff", { path, diffTarget, worktree: worktree ?? null });
}

export async function getGitWorktrees(): Promise<GitWorktree[]> {
  return invoke("get_git_worktrees");
}

// Worktree writes (#18): the backend resolves every target through git's registry.

export async function createGitWorktree(branch: string): Promise<GitWorktree> {
  return invoke("create_git_worktree", { branch });
}

export async function removeGitWorktree(name: string): Promise<GitWorktree[]> {
  return invoke("remove_git_worktree", { name });
}

export async function pruneGitWorktrees(): Promise<GitWorktree[]> {
  return invoke("prune_git_worktrees");
}

export async function getGitHubPatConfigured(): Promise<boolean> {
  return invoke("get_github_pat_configured");
}

export async function saveGitHubPat(token: string): Promise<void> {
  return invoke("save_github_pat", { token });
}

export async function deleteGitHubPat(): Promise<void> {
  return invoke("delete_github_pat");
}

export async function getGitHubDashboard(owner: string, repo: string): Promise<GitHubDashboard> {
  return invoke("get_github_dashboard", { owner, repo });
}

// ─── Watcher ─────────────────────────────────────────────────────

export async function startWatcher(): Promise<void> {
  return invoke("start_watcher");
}

export async function stopWatcher(): Promise<void> {
  return invoke("stop_watcher");
}

export async function watcherStatus(): Promise<boolean> {
  return invoke("watcher_status");
}

// ─── Sessions ────────────────────────────────────────────────────

export interface SessionStartRequest {
  host: AgentHost;
  route: ModelRoute;
  model?: string;
  claude_model?: ClaudeModel;
  label?: string;
  /** A linked worktree to run in, by the name git registers (#18). */
  worktree?: string;
}

export async function sessionStart(request: SessionStartRequest): Promise<string> {
  return invoke("session_start", { request });
}

export async function sessionWrite(id: string, data: string): Promise<void> {
  return invoke("session_write", { id, data });
}

export async function sessionResize(id: string, cols: number, rows: number): Promise<void> {
  return invoke("session_resize", { id, cols, rows });
}

export async function sessionKill(id: string): Promise<void> {
  return invoke("session_kill", { id });
}

export async function sessionAttach(id: string): Promise<string> {
  return invoke("session_attach", { id });
}

export async function sessionList(): Promise<SessionInfo[]> {
  return invoke("session_list");
}

export async function sessionGetTranscript(id: string): Promise<string> {
  return invoke("session_get_transcript", { id });
}

export async function listOllamaModels(): Promise<OllamaModel[]> {
  return invoke("list_ollama_models");
}

// ─── App-hosted browser (#16) ────────────────────────────────────

export async function browserStatus(): Promise<BrowserStatus> {
  return invoke("browser_status");
}

export async function browserStart(): Promise<BrowserStatus> {
  return invoke("browser_start");
}

export async function browserStop(): Promise<BrowserStatus> {
  return invoke("browser_stop");
}

// ─── Sub-agents (#17) ────────────────────────────────────────────

export async function subagentList(): Promise<SubagentRequest[]> {
  return invoke("subagent_list");
}

export async function subagentDispatch(id: string, target: DispatchTarget, worktree = false): Promise<SubagentDispatchOutcome> {
  return invoke("subagent_dispatch", { id, target, worktree });
}

export async function subagentDecline(id: string, reason: string): Promise<SubagentRequest> {
  return invoke("subagent_decline", { id, reason });
}

export async function subagentClose(id: string): Promise<SubagentRequest> {
  return invoke("subagent_close", { id });
}

export async function getSubagentSettings(): Promise<SubagentSettings> {
  return invoke("get_subagent_settings");
}

export async function setSubagentMaxConcurrent(value: number): Promise<SubagentSettings> {
  return invoke("set_subagent_max_concurrent", { value });
}

// ─── Harnesses ───────────────────────────────────────────────────

export async function getHarnessSettings(): Promise<HarnessSettings> {
  return invoke("get_harness_settings");
}

/** An empty value clears the configured path, so Diorama is resolved on PATH again. */
export async function setDioramaBin(path: string | null): Promise<HarnessSettings> {
  return invoke("set_diorama_bin", { path });
}

export async function probeHarnesses(): Promise<HarnessStatus[]> {
  return invoke("probe_harnesses");
}

export async function updateHarness(request: HarnessUpdateRequest): Promise<HarnessUpdateResult> {
  return invoke("update_harness", { request });
}

export async function getHarnessApprovalStatus(): Promise<HarnessApprovalStatus> {
  return invoke("get_harness_approval_status");
}

export async function planHarnessConfiguration(): Promise<HarnessConfigurationPlan> {
  return invoke("plan_harness_configuration");
}

export async function getHarnessDrift(): Promise<HarnessDriftEntry[]> {
  return invoke("get_harness_drift");
}

// ─── Code Index (0.2.3) ──────────────────────────────────────────

export async function getCodeIndexStatus(): Promise<CodeIndexStatus> {
  return invoke("get_code_index_status");
}

export async function getCodeIndexSettings(): Promise<CodeIndexSettings> {
  return invoke("get_code_index_settings");
}

/** Probes tokensave again and, when it resolves, starts the index of the open workspace. */
export async function codeIndexCheckAgain(): Promise<TokensaveProbe> {
  return invoke("code_index_check_again");
}

export async function codeIndexSync(): Promise<void> {
  return invoke("code_index_sync");
}

export async function codeIndexRebuild(): Promise<void> {
  return invoke("code_index_rebuild");
}

export async function setCodeIndexEnabled(scope: "global" | "workspace", enabled: boolean): Promise<CodeIndexSettings> {
  return invoke("set_code_index_enabled", { scope, enabled });
}

/** An empty value clears the configured path, so tokensave is resolved on PATH again. */
export async function setTokensaveBin(path: string | null): Promise<CodeIndexSettings> {
  return invoke("set_tokensave_bin", { path });
}

// ─── Updates ─────────────────────────────────────────────────────

export async function checkForUpdate(): Promise<UpdateStatus> {
  return invoke("check_for_update");
}

export async function installUpdate(): Promise<void> {
  return invoke("install_update");
}

export async function getUpdateSettings(): Promise<UpdateSettings> {
  return invoke("get_update_settings");
}

export async function setUpdateCheckOnLaunch(enabled: boolean): Promise<UpdateSettings> {
  return invoke("set_update_check_on_launch", { enabled });
}

// ─── Kit migration ───────────────────────────────────────────────

export async function previewKitMigration(): Promise<KitMigrationPreview> {
  return invoke("preview_kit_migration");
}

export async function migrateKit(expectedDigest: string, confirmed: boolean): Promise<KitMigrationResult> {
  return invoke("migrate_kit", { expectedDigest, confirmed });
}
