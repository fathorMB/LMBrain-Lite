import { invoke } from "@tauri-apps/api/core";
import type {
  InsightsData,
  CodeNote,
  CodeSnapshot,
  CodeSnapshotHead,
  CodeIndexSettings,
  CodeIndexStatus,
  TokensaveProbe,
  TakeoverResult,
  DesignMockup,
  DesignMockupDetails,
  KitRelease,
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
  GraphicsSettings,
  PeeringDigest,
  PeeringSettingsPatch,
  PeeringStatus,
  UpdateSettings,
  UpdateStatus,
  GitInfo,
  GitWorktree,
  HarnessApprovalStatus,
  HarnessConfigurationPlan,
  HarnessDriftEntry,
  McpServerEntry,
  McpStatus,
  McpToolEntry,
  HarnessStatus,
  HarnessUpdateRequest,
  HarnessUpdateResult,
  KitDiagnostic,
  KitFeedbackReport,
  LogEntry,
  Milestone,
  MilestoneSummary,
  ParsedDocument,
  ProjectStatistics,
  PulseData,
  Roadmap,
  Skill,
  WikiPage,
  WikiOverview,
  WikiTree,
  WorkspaceInfo,
  WorkspaceCard,
  WorkspaceSnapshot,
  WorkspaceSummary,
  LookReview,
  VisualReviewData,
  LookBoardData,
  LookReference,
  ScenesData,
  SceneLaunchResult,
  SceneRun,
  PerfData,
  AssetBoardData,
  AssetEntry,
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

/** The launch-screen card of a recent workspace (#38). The workspace does not have to be open. */
export async function getWorkspaceCard(path: string): Promise<WorkspaceCard> {
  return invoke("get_workspace_card", { path });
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

export async function getVisualReviews(): Promise<VisualReviewData> {
  return invoke("get_visual_reviews");
}

/** Gamedev: the budgets, their history and the measurements (#81). */
export async function getPerfData(): Promise<PerfData> {
  return invoke("get_perf_data");
}

/** Gamedev: the asset manifest and the triangle budgets (#80). */
export async function getAssetBoard(): Promise<AssetBoardData> {
  return invoke("get_asset_board");
}

/** The operator verdict on an asset in review. The note goes to the log. */
export async function reviewAsset(assetId: string, approve: boolean, note: string): Promise<AssetEntry> {
  return invoke("review_asset", { assetId, approve, note });
}

export async function addLookAnnotation(
  reviewId: string,
  shotId: string,
  x: number,
  y: number,
  note: string,
): Promise<LookReview> {
  return invoke("add_look_annotation", { reviewId, shotId, x, y, note });
}

export async function approveLook(milestoneId: string): Promise<Milestone> {
  return invoke("approve_look", { milestoneId });
}

export async function requestLookChanges(milestoneId: string): Promise<Milestone> {
  return invoke("request_look_changes", { milestoneId });
}

export async function getLookBoard(): Promise<LookBoardData> {
  return invoke("get_look_board");
}

/** The operator marks a reference as obsolete, or valid again. Only its record changes. */
export async function setLookReferenceObsolete(file: string, obsolete: boolean, reason: string | null): Promise<LookReference> {
  return invoke("set_look_reference_obsolete", { file, obsolete, reason });
}

export async function getScenes(): Promise<ScenesData> {
  return invoke("get_scenes");
}

/** Run the launch command of `scenes.md` for the scene. The page sends the scene name only. */
export async function launchScene(scene: string, confirmed: boolean): Promise<SceneLaunchResult> {
  return invoke("launch_scene", { scene, confirmed });
}

export async function getSceneRuns(): Promise<SceneRun[]> {
  return invoke("get_scene_runs");
}

export async function stopSceneRun(id: number): Promise<SceneRun> {
  return invoke("stop_scene_run", { id });
}

export async function requestMilestoneChanges(milestoneId: string, notes: string[]): Promise<Milestone> {
  return invoke("request_milestone_changes", { milestoneId, notes });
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

/** Insights of the last `rangeDays` days; without it, of the whole history (#43). */
export async function getInsights(rangeDays?: number): Promise<InsightsData> {
  return invoke("get_insights", { rangeDays: rangeDays ?? null });
}

// ─── Code analysis (#36) ─────────────────────────────────────────

/** The small fields of the snapshot of each milestone, oldest first. */
export async function getCodeHistory(): Promise<CodeSnapshotHead[]> {
  return invoke("get_code_history");
}

/** The snapshot of a milestone. Without `milestone`: the current snapshot. */
export async function getCodeSnapshot(milestone?: string): Promise<CodeSnapshot | null> {
  return invoke("get_code_snapshot", { milestone: milestone ?? null });
}

/** The notes of the lead for a snapshot. Without `milestone`: the notes for the current snapshot. */
export async function getCodeNote(milestone?: string): Promise<CodeNote | null> {
  return invoke("get_code_note", { milestone: milestone ?? null });
}

/** Opens an evidence file of a Project Memory record in the local copy of its repository (#42). */
export async function openMemoryEvidence(memoryId: string, path: string): Promise<void> {
  return invoke("open_memory_evidence", { memoryId, path });
}

/** Opens a file of the workspace in the program that the system uses for it. */
export async function openWorkspaceFile(path: string): Promise<void> {
  return invoke("open_workspace_file", { path });
}

// ─── Design ──────────────────────────────────────────────────────

export async function getDesignMockups(): Promise<DesignMockup[]> {
  return invoke("get_design_mockups");
}

export async function getDesignMockupDetails(path: string): Promise<DesignMockupDetails> {
  return invoke("get_design_mockup_details", { path });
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

/** Every document of the wiki with its excerpt, last change and backlinks (#41). */
export async function getWikiOverview(): Promise<WikiOverview> {
  return invoke("get_wiki_overview");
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

// ─── Harnesses ───────────────────────────────────────────────────

/** The releases of the kit that the app bundles, newest first. */
export async function getKitChangelog(): Promise<KitRelease[]> {
  return invoke("get_kit_changelog");
}

/** The version of the `git` executable, or `null` when git does not run. */
export async function getGitVersion(): Promise<string | null> {
  return invoke("get_git_version");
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

/** The registration state and the live connections of the MCP sidecar (#32). */
export async function getMcpStatus(): Promise<McpStatus> {
  return invoke("mcp_status");
}

/** The tools of the sidecar, from its registry, in registry order (#34). */
export async function getMcpToolCatalog(): Promise<McpToolEntry[]> {
  return invoke("mcp_tool_catalog");
}

/** The other MCP servers in the registration files of the workspace (#34). */
export async function getMcpOtherServers(): Promise<McpServerEntry[]> {
  return invoke("mcp_other_servers");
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

// ─── Graphics ────────────────────────────────────────────────────

export async function getGraphicsSettings(): Promise<GraphicsSettings> {
  return invoke("get_graphics_settings");
}

export async function setReduceGpu(enabled: boolean): Promise<GraphicsSettings> {
  return invoke("set_reduce_gpu", { enabled });
}

export async function restartApp(): Promise<void> {
  return invoke("restart_app");
}

// ─── Peering (1.4.0) ─────────────────────────────────────────────

/** The event that the app sends when the peering status changes. */
export const PEERING_EVENT = "peering-changed";

export async function getPeeringStatus(): Promise<PeeringStatus> {
  return invoke("get_peering_status");
}

export async function getPeeringDigest(): Promise<PeeringDigest> {
  return invoke("get_peering_digest");
}

export async function updatePeeringSettings(patch: PeeringSettingsPatch): Promise<PeeringStatus> {
  return invoke("update_peering_settings", { patch });
}

export async function startPeerPairing(machine: string): Promise<PeeringStatus> {
  return invoke("start_peer_pairing", { machine });
}

export async function confirmPeerPairing(pin: string): Promise<PeeringStatus> {
  return invoke("confirm_peer_pairing", { pin });
}

export async function acceptPeerRequest(): Promise<PeeringStatus> {
  return invoke("accept_peer_request");
}

export async function declinePeerRequest(): Promise<PeeringStatus> {
  return invoke("decline_peer_request");
}

export async function cancelPeerPairing(): Promise<PeeringStatus> {
  return invoke("cancel_peer_pairing");
}

export async function removePeerPairing(machine: string): Promise<PeeringStatus> {
  return invoke("remove_peer_pairing", { machine });
}

export async function refreshOriginNow(): Promise<PeeringStatus> {
  return invoke("refresh_origin_now");
}

// ─── Kit migration ───────────────────────────────────────────────

export async function previewKitMigration(): Promise<KitMigrationPreview> {
  return invoke("preview_kit_migration");
}

export async function migrateKit(expectedDigest: string, confirmed: boolean): Promise<KitMigrationResult> {
  return invoke("migrate_kit", { expectedDigest, confirmed });
}

/** Workspace definitions for hosts configured manually. */
export async function getMcpManualSetup(): Promise<string> {
  return invoke("mcp_manual_setup");
}
