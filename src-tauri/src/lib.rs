pub mod commands;
mod errors;
pub mod models;

use std::path::{Path, PathBuf};

use commands::claude_eli5::{ClaudeEli5Preference, ClaudeEli5Service};
use commands::code_index::{CodeIndexService, CodeIndexSettings, CodeIndexStatus, TokensaveProbe};
use commands::design;
use commands::filesystem::PathGuard;
use commands::git;
use commands::graphics::{self, GraphicsService, GraphicsSettings};
use commands::harness_approval::{HarnessApprovalStatus, HarnessApprovalStore};
use commands::harness_materializer::HarnessDriftEntry;
use commands::harness_planner::HarnessConfigurationPlan;
use commands::harnesses::HarnessManager;
use commands::mcp_status::{
    register_host_files, McpRegistrationStore, McpStatus, RegistrationRecord,
};
use commands::peering::{PeeringService, PeeringSettingsPatch, PeeringStatus};
use commands::scene_runner::{SceneLaunchResult, SceneRun, SceneRunner};
use commands::snapshot;
use commands::updates::{self, UpdateService, UpdateSettings, UpdateStatus};
use commands::watcher::FileWatcherService;
use commands::workspace::WorkspaceService;
use lmbrain_core::{
    kit_migrate, kit_migration_preview, record_kit_baseline, InsightsData, KitMigrationPreview,
    KitMigrationResult,
};
use models::design::{DesignMockup, DesignMockupDetails, DesignMockupHtml};
use models::file::{FileContent, GitInfo, ParsedDocument};
use models::harness::{HarnessStatus, HarnessUpdateRequest, HarnessUpdateResult};
use models::pulse::PulseData;
use models::roadmap::{LogEntry, Milestone, MilestoneSummary, Roadmap};
use models::workspace::{WorkspaceInfo, WorkspaceSnapshot, WorkspaceSummary};
use tauri::{http, AppHandle, Manager, Runtime, State};

// ─── Application State ───────────────────────────────────────────

pub struct AppState {
    pub path_guard: PathGuard,
    pub workspace_service: WorkspaceService,
    pub watcher: FileWatcherService,
    pub harnesses: HarnessManager,
    pub harness_approvals: HarnessApprovalStore,
    pub claude_eli5: ClaudeEli5Service,
    pub updates: UpdateService,
    pub graphics: GraphicsService,
    pub code_index: CodeIndexService,
    pub mcp_registration: McpRegistrationStore,
    pub scenes: SceneRunner,
    pub peering: PeeringService,
}

fn workspace_root(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    state
        .path_guard
        .get_root()
        .ok_or_else(|| "No workspace open".to_string())
}

/// Register the server for the two hosts. Best-effort: a registration that
/// cannot be written never blocks the open of a workspace. The result goes
/// to the MCP chip (#32).
fn register_agent_hosts(state: &AppState, root: &Path) {
    let mcp_command = commands::mcp_registration::resolve_mcp_command_for_root(root);
    let hosts = register_host_files(root, root, &mcp_command);
    // A linked worktree that the app made keeps its registration current:
    // the binary can move between two versions of the app.
    for worktree in commands::worktrees::app_worktree_dirs(root) {
        register_host_files(&worktree, root, &mcp_command);
    }
    state.mcp_registration.set(RegistrationRecord {
        root: root.to_path_buf(),
        command: mcp_command,
        hosts,
    });
    let _ = commands::agents_md::scaffold_agents_md(root);
}

/// The registration state and the live connections of the sidecar (#32).
#[tauri::command(async)]
fn mcp_status(state: State<'_, AppState>) -> Result<McpStatus, String> {
    let root = workspace_root(&state)?;
    let record = state.mcp_registration.for_root(&root);
    Ok(commands::mcp_status::status(
        &root,
        record.as_ref(),
        commands::mcp_status::pid_alive,
    ))
}

/// The tools of the sidecar, from its registry (#34).
#[tauri::command]
fn mcp_tool_catalog() -> Vec<commands::mcp_catalog::McpToolEntry> {
    commands::mcp_catalog::tool_catalog()
}

/// The other MCP servers in the registration files of the workspace (#34).
#[tauri::command(async)]
fn mcp_other_servers(
    state: State<'_, AppState>,
) -> Result<Vec<commands::mcp_catalog::McpServerEntry>, String> {
    let root = workspace_root(&state)?;
    Ok(commands::mcp_catalog::other_servers(&root))
}

// ─── Workspace ────────────────────────────────────────────────────

#[tauri::command(async)]
fn mcp_manual_setup(state: State<'_, AppState>) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let command = commands::mcp_registration::resolve_mcp_command_for_root(&root);
    let entry = commands::code_index::entry_decision(&root).flatten();
    commands::mcp_registration::manual_mcp_toml(&root, &command, entry.as_ref())
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn open_workspace(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<WorkspaceInfo, String> {
    let root = Path::new(&path);
    if !root.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let bundled_path = bundled_kit_path(&app).ok();
    let info = state
        .workspace_service
        .validate_workspace(&path, bundled_path.as_deref())
        .map_err(|e| e.to_string())?;

    state.path_guard.set_root(root);
    let _ = state.claude_eli5.apply_if_enabled(root);
    register_agent_hosts(&state, root);
    // The Code Index builds or syncs in the background; the open never
    // waits for it (0.2.3).
    state
        .code_index
        .ensure(Some(app.clone()), root.to_path_buf());
    // The machine name, the merge driver of ROADMAP.md, the view of origin
    // and the LAN peering (1.4.0). Nothing here blocks the open.
    state
        .peering
        .open_workspace(Some(peering_notifier(&app)), root);

    let summary = WorkspaceSummary {
        path: path.clone(),
        name: info.name.clone(),
        health: info.health.clone(),
        last_opened: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        branch: None,
        is_clean: None,
    };
    let _ = state.workspace_service.add_recent(summary);

    Ok(info)
}

#[tauri::command(async)]
fn initialize_workspace_kit(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<WorkspaceInfo, String> {
    let template = bundled_kit_path(&app).map_err(|e| e.to_string())?;
    let info = state
        .workspace_service
        .initialize_kit(Path::new(&path), &template)
        .map_err(|e| e.to_string())?;
    let root = Path::new(&path);
    // Without a baseline the first migration cannot tell a local edit from a
    // stale file, so record it while the kit is still exactly as it shipped.
    let _ = record_kit_baseline(root, &template);
    let _ = state.claude_eli5.apply_if_enabled(root);
    register_agent_hosts(&state, root);
    state
        .peering
        .open_workspace(Some(peering_notifier(&app)), root);
    Ok(info)
}

/// Take over an LMBrain standard project (#23): the mechanical pass only.
/// Refused once `.lmbrain-lite/` exists; `.lmbrain/` is never written.
#[tauri::command(async)]
fn takeover_standard_project(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<commands::takeover::TakeoverResult, String> {
    let template = bundled_kit_path(&app).map_err(|e| e.to_string())?;
    let root = Path::new(&path);
    let mcp_command = commands::mcp_registration::resolve_mcp_command_for_root(root);
    let result =
        commands::takeover::takeover(root, &template, &state.workspace_service, &mcp_command)
            .map_err(|e| e.to_string())?;
    let _ = state.claude_eli5.apply_if_enabled(root);
    register_agent_hosts(&state, root);
    Ok(result)
}

fn bundled_kit_path(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if cfg!(debug_assertions) {
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kit/.lmbrain-lite"));
    }
    Ok(app.path().resource_dir()?.join("kit/.lmbrain-lite"))
}

#[tauri::command(async)]
fn list_recent_workspaces(state: State<'_, AppState>) -> Vec<WorkspaceSummary> {
    state.workspace_service.list_recent()
}

/// The card of a recent workspace on the launch screen (#38). The picker
/// asks for the visible cards only; the workspace does not have to be open.
#[tauri::command(async)]
fn get_workspace_card(path: String) -> lmbrain_core::WorkspaceCard {
    let root = Path::new(&path);
    let mut card = lmbrain_core::build_workspace_card(root, chrono::Local::now().date_naive());
    if card.exists {
        let git = commands::git::get_git_info(&path);
        card.branch = git.branch;
        card.is_clean = git.is_clean;
    }
    card
}

#[tauri::command(async)]
fn remove_recent_workspace(state: State<'_, AppState>, path: String) -> Result<(), String> {
    state
        .workspace_service
        .remove_recent(&path)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_claude_eli5_preference(state: State<'_, AppState>) -> ClaudeEli5Preference {
    state.claude_eli5.preference()
}

#[tauri::command(async)]
fn get_graphics_settings(state: State<'_, AppState>) -> GraphicsSettings {
    state.graphics.settings()
}

#[tauri::command(async)]
fn set_reduce_gpu(state: State<'_, AppState>, enabled: bool) -> Result<GraphicsSettings, String> {
    state.graphics.set_reduce_gpu(enabled)
}

/// Start the app again, so that the web view gets its new arguments (#89).
#[tauri::command]
fn restart_app(app: AppHandle) {
    app.request_restart();
}

// ─── Peering (1.4.0) ──────────────────────────────────────────────

/// The closure that tells the page to read the peering status again.
fn peering_notifier(app: &AppHandle) -> commands::peering::Notifier {
    use tauri::Emitter;
    let app = app.clone();
    std::sync::Arc::new(move || {
        let _ = app.emit(commands::peering::STATUS_EVENT, "refresh");
    })
}

#[tauri::command(async)]
fn get_peering_status(state: State<'_, AppState>) -> PeeringStatus {
    state.peering.status()
}

/// The `peering` section of the digest, without the rest of the digest.
#[tauri::command(async)]
fn get_peering_digest(
    state: State<'_, AppState>,
) -> Result<lmbrain_core::peering::PeeringDigest, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::peering::peering_digest(&root, None))
}

#[tauri::command(async)]
fn update_peering_settings(
    state: State<'_, AppState>,
    patch: PeeringSettingsPatch,
) -> Result<PeeringStatus, String> {
    let status = state.peering.update_settings(patch)?;
    // The machine name goes to the open workspace at once.
    if let Some(root) = state.path_guard.get_root() {
        let _ = lmbrain_core::machine::write_machine_name(&root, &status.settings.machine_name);
    }
    Ok(status)
}

#[tauri::command(async)]
fn start_peer_pairing(
    state: State<'_, AppState>,
    machine: String,
) -> Result<PeeringStatus, String> {
    state.peering.start_pairing(&machine)
}

#[tauri::command(async)]
fn confirm_peer_pairing(state: State<'_, AppState>, pin: String) -> Result<PeeringStatus, String> {
    state.peering.confirm_pairing(&pin)
}

/// The operator accepts a pairing request from a different computer: the
/// PIN shows only then.
#[tauri::command(async)]
fn accept_peer_request(state: State<'_, AppState>) -> Result<PeeringStatus, String> {
    state.peering.accept_pin_request()
}

/// The operator declines a pairing request from a different computer.
#[tauri::command(async)]
fn decline_peer_request(state: State<'_, AppState>) -> PeeringStatus {
    state.peering.decline_pin_request()
}

#[tauri::command(async)]
fn cancel_peer_pairing(state: State<'_, AppState>) -> PeeringStatus {
    state.peering.cancel_pairing()
}

#[tauri::command(async)]
fn remove_peer_pairing(
    state: State<'_, AppState>,
    machine: String,
) -> Result<PeeringStatus, String> {
    state.peering.remove_pairing(&machine)
}

/// Fetch origin now and make the view again.
#[tauri::command(async)]
fn refresh_origin_now(state: State<'_, AppState>) -> Result<PeeringStatus, String> {
    let root = workspace_root(&state)?;
    state.peering.refresh_origin(&root, true);
    Ok(state.peering.status())
}

// ─── Kit migration ────────────────────────────────────────────────

#[tauri::command(async)]
fn preview_kit_migration(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<KitMigrationPreview, String> {
    let root = workspace_root(&state)?;
    let bundled = bundled_kit_path(&app).map_err(|error| error.to_string())?;
    kit_migration_preview(&root, &bundled).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn migrate_kit(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_digest: String,
    confirmed: bool,
) -> Result<KitMigrationResult, String> {
    let root = workspace_root(&state)?;
    let bundled = bundled_kit_path(&app).map_err(|error| error.to_string())?;
    kit_migrate(&root, &bundled, &expected_digest, confirmed).map_err(|error| error.to_string())
}

// ─── Updates ──────────────────────────────────────────────────────

#[tauri::command]
async fn check_for_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateStatus, String> {
    Ok(updates::check(&app, &state.updates).await)
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    updates::install(&app).await
}

#[tauri::command]
fn get_update_settings(state: State<'_, AppState>) -> UpdateSettings {
    state.updates.settings()
}

#[tauri::command]
fn set_update_check_on_launch(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<UpdateSettings, String> {
    state.updates.set_check_on_launch(enabled)
}

#[tauri::command(async)]
fn set_claude_eli5_preference(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<ClaudeEli5Preference, String> {
    let root = state.path_guard.get_root();
    state.claude_eli5.set_enabled(enabled, root.as_deref())
}

// ─── Files ────────────────────────────────────────────────────────

#[tauri::command(async)]
fn read_file(state: State<'_, AppState>, path: String) -> Result<FileContent, String> {
    state.path_guard.read_file(&path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn list_directory(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<models::file::DirEntry>, String> {
    state
        .path_guard
        .list_directory(&path)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn parse_markdown(state: State<'_, AppState>, path: String) -> Result<ParsedDocument, String> {
    let content = state
        .path_guard
        .read_file(&path)
        .map_err(|e| e.to_string())?;
    Ok(commands::parser::parse_markdown_file(
        &path,
        &content.content,
    ))
}

#[tauri::command(async)]
fn write_export_file(path: String, content: String) -> Result<(), String> {
    let target = Path::new(&path);
    if path.trim().is_empty() {
        return Err("Export path is empty".to_string());
    }
    if target.is_dir() {
        return Err("Export path points to a directory".to_string());
    }
    std::fs::write(target, content).map_err(|error| format!("Unable to write export: {error}"))
}

// ─── Harness environment ──────────────────────────────────────────

#[tauri::command(async)]
fn get_harness_approval_status(
    state: State<'_, AppState>,
) -> Result<HarnessApprovalStatus, String> {
    let root = workspace_root(&state)?;
    state.harness_approvals.status(&root)
}

#[tauri::command(async)]
fn plan_harness_configuration(
    state: State<'_, AppState>,
) -> Result<HarnessConfigurationPlan, String> {
    let root = workspace_root(&state)?;
    let command = commands::mcp_registration::resolve_mcp_command_for_root(&root);
    commands::harness_planner::plan_harness_configuration(&root, &command)
}

#[tauri::command(async)]
fn get_harness_drift(state: State<'_, AppState>) -> Result<Vec<HarnessDriftEntry>, String> {
    let root = workspace_root(&state)?;
    let applied = state.harness_approvals.applied_files(&root)?;
    Ok(commands::harness_materializer::detect_drift(
        &root, &applied,
    ))
}

// ─── Project state (Lite) ─────────────────────────────────────────

#[tauri::command(async)]
fn get_pulse_data(state: State<'_, AppState>) -> Result<PulseData, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::build_digest(&root))
}

#[tauri::command(async)]
fn get_workspace_snapshot(state: State<'_, AppState>) -> Result<WorkspaceSnapshot, String> {
    let root = workspace_root(&state)?;
    snapshot::build_workspace_snapshot(&root).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_roadmap(state: State<'_, AppState>) -> Result<Roadmap, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::read_roadmap(&root))
}

#[tauri::command(async)]
fn get_project_log(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<LogEntry>, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::log_read(&root, limit))
}

/// The one operator control point: `proposed -> approved`.
#[tauri::command(async)]
fn approve_milestone(
    state: State<'_, AppState>,
    milestone_id: String,
) -> Result<Milestone, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::milestone_set_status(&root, &milestone_id, "approved", "operator", None)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_visual_reviews(
    state: State<'_, AppState>,
) -> Result<lmbrain_core::VisualReviewData, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::list_visual_reviews(root).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn add_look_annotation(
    state: State<'_, AppState>,
    review_id: String,
    shot_id: String,
    x: u16,
    y: u16,
    note: String,
) -> Result<lmbrain_core::LookReview, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::add_look_annotation(root, &review_id, &shot_id, x, y, &note)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn approve_look(state: State<'_, AppState>, milestone_id: String) -> Result<Milestone, String> {
    let root = workspace_root(&state)?;
    let milestone =
        lmbrain_core::milestone_set_status(&root, &milestone_id, "done", "operator", None)
            .map_err(|error| error.to_string())?;
    // A failed snapshot must not undo the operator verdict. The current view
    // can request it again after the cause is corrected.
    if let Err(error) = lmbrain_core::code_snapshot(&root, Some(&milestone_id), "operator") {
        eprintln!("The milestone is done, but the code snapshot failed: {error}");
    }
    Ok(milestone)
}

#[tauri::command(async)]
fn request_look_changes(
    state: State<'_, AppState>,
    milestone_id: String,
) -> Result<Milestone, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::request_look_changes(root, &milestone_id).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_look_board(state: State<'_, AppState>) -> Result<lmbrain_core::LookBoardData, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::read_look_board(root).map_err(|error| error.to_string())
}

/// The operator marks a reference as obsolete, or valid again.
#[tauri::command(async)]
fn set_look_reference_obsolete(
    state: State<'_, AppState>,
    file: String,
    obsolete: bool,
    reason: Option<String>,
) -> Result<lmbrain_core::LookReference, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::look_reference_set_obsolete(root, &file, obsolete, reason.as_deref(), "operator")
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_scenes(state: State<'_, AppState>) -> Result<lmbrain_core::ScenesData, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::list_scenes(root).map_err(|error| error.to_string())
}

/// Run the launch command that `scenes.md` gives for the scene. The page
/// sends only the scene name.
#[tauri::command(async)]
fn launch_scene(
    state: State<'_, AppState>,
    scene: String,
    confirmed: bool,
) -> Result<SceneLaunchResult, String> {
    let root = workspace_root(&state)?;
    state.scenes.launch(&root, &scene, confirmed)
}

#[tauri::command(async)]
fn get_scene_runs(state: State<'_, AppState>) -> Result<Vec<SceneRun>, String> {
    let root = workspace_root(&state)?;
    state.scenes.runs(&root)
}

#[tauri::command(async)]
fn stop_scene_run(state: State<'_, AppState>, id: u32) -> Result<SceneRun, String> {
    let root = workspace_root(&state)?;
    state.scenes.stop(&root, id)
}

#[tauri::command(async)]
fn get_perf_data(state: State<'_, AppState>) -> Result<lmbrain_core::PerfData, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::read_perf(root).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_asset_board(state: State<'_, AppState>) -> Result<lmbrain_core::AssetBoardData, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::read_asset_board(root).map_err(|error| error.to_string())
}

/// The operator verdict on an asset in review. The note goes to the log.
#[tauri::command(async)]
fn review_asset(
    state: State<'_, AppState>,
    asset_id: String,
    approve: bool,
    note: String,
) -> Result<lmbrain_core::AssetEntry, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::asset_review(root, &asset_id, approve, &note).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn request_milestone_changes(
    state: State<'_, AppState>,
    milestone_id: String,
    notes: Vec<String>,
) -> Result<Milestone, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::milestone_set_status_with_notes(
        &root,
        &milestone_id,
        "active",
        "operator",
        None,
        &notes,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn reorder_milestones(
    state: State<'_, AppState>,
    milestone_ids: Vec<String>,
) -> Result<Vec<MilestoneSummary>, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::milestones_reorder(&root, &milestone_ids, "operator")
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_dreams(state: State<'_, AppState>) -> Result<Vec<lmbrain_core::Dream>, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::list_dreams(&root))
}

#[tauri::command(async)]
fn get_kit_feedback(state: State<'_, AppState>) -> Result<lmbrain_core::KitFeedbackReport, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::read_kit_feedback(&root).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn get_skills(state: State<'_, AppState>) -> Result<Vec<models::skill::Skill>, String> {
    let root = workspace_root(&state)?;
    snapshot::build_skills(&root).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_project_statistics(
    state: State<'_, AppState>,
) -> Result<models::statistics::ProjectStatistics, String> {
    let root = workspace_root(&state)?;
    snapshot::build_project_statistics(&root).map_err(|e| e.to_string())
}

/// Insights (#21): how the work is going over time, derived from the log and
/// the milestones in one pass. Read-only; nothing is persisted.
#[tauri::command(async)]
/// Insights (#21, #43). `range_days`: the last N days; `None` is the whole history.
fn get_insights(
    state: State<'_, AppState>,
    range_days: Option<u32>,
) -> Result<InsightsData, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::build_insights_in_range(
        &root,
        chrono::Local::now().naive_local(),
        range_days,
    ))
}

// Code analysis (#36): read-only. The sidecar computes the snapshots (#35);
// the app only reads `.lmbrain-lite/codebase/`.

/// The small fields of the snapshot of each milestone, oldest first.
#[tauri::command(async)]
fn get_code_history(
    state: State<'_, AppState>,
) -> Result<Vec<lmbrain_core::CodeSnapshotHead>, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::read_code_history(&root))
}

/// The snapshot of a milestone, or the current one. `None`: there is no such file.
#[tauri::command(async)]
fn get_code_snapshot(
    state: State<'_, AppState>,
    milestone: Option<String>,
) -> Result<Option<lmbrain_core::CodeSnapshot>, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::read_code_snapshot(&root, milestone.as_deref()).map_err(|e| e.to_string())
}

/// The notes of the lead for a snapshot. `None`: the lead wrote no notes.
#[tauri::command(async)]
fn get_code_note(
    state: State<'_, AppState>,
    milestone: Option<String>,
) -> Result<Option<lmbrain_core::CodeNote>, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::read_code_note(&root, milestone.as_deref()).map_err(|e| e.to_string())
}

/// Open a file of the workspace in the program that the system uses for it.
/// The path guard keeps the target in the workspace.
#[tauri::command(async)]
fn open_workspace_file(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let target = state.path_guard.resolve(&path).map_err(|e| e.to_string())?;
    if !target.is_file() {
        return Err(format!("{path} is not a file"));
    }
    open_with_system(&target, &path)
}

/// Opens an evidence file of a Project Memory record in the local copy of
/// its repository (#42). Only a path that the record lists as evidence.
#[tauri::command(async)]
fn open_memory_evidence(
    state: State<'_, AppState>,
    memory_id: String,
    path: String,
) -> Result<(), String> {
    let root = workspace_root(&state)?;
    let target = commands::memory_evidence::evidence_target(&root, &memory_id, &path)?;
    open_with_system(&target, &path)
}

/// Opens a file in the program that the system uses for it.
fn open_with_system(target: &Path, label: &str) -> Result<(), String> {
    let mut command = if cfg!(windows) {
        std::process::Command::new("explorer")
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        std::process::Command::new("xdg-open")
    };
    command.arg(target);
    // explorer.exe gives a non-zero exit code also when it opens the file:
    // only a failure to start is an error.
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open {label}: {e}"))
}

#[tauri::command(async)]
fn get_diagnostics(
    state: State<'_, AppState>,
) -> Result<Vec<models::workspace::KitDiagnostic>, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::build_diagnostics(&root))
}

// ─── Design ───────────────────────────────────────────────────────

#[tauri::command(async)]
fn get_design_mockups(state: State<'_, AppState>) -> Result<Vec<DesignMockup>, String> {
    let root = workspace_root(&state)?;
    design::scan_design_mockups(&root).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn read_design_mockup_html(
    state: State<'_, AppState>,
    entry_path: String,
) -> Result<DesignMockupHtml, String> {
    let root = workspace_root(&state)?;
    design::read_design_html(&root, Path::new(&entry_path)).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_design_mockup_details(
    state: State<'_, AppState>,
    path: String,
) -> Result<DesignMockupDetails, String> {
    let root = workspace_root(&state)?;
    design::read_design_details(&root, Path::new(&path)).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn read_design_mockup_preview_html(
    state: State<'_, AppState>,
    entry_path: String,
) -> Result<DesignMockupHtml, String> {
    let root = workspace_root(&state)?;
    design::read_design_preview_html(&root, Path::new(&entry_path)).map_err(|e| e.to_string())
}

// ─── Toolchain ────────────────────────────────────────────────────

/// The version of the `git` executable, or `None` when git does not run.
#[tauri::command(async)]
fn get_git_version() -> Option<String> {
    lmbrain_core::codebase::git::version()
}

/// The releases of the bundled kit, newest first (Settings → About).
#[tauri::command(async)]
fn get_kit_changelog(app: AppHandle) -> Result<Vec<commands::kit_changelog::KitRelease>, String> {
    let bundled = bundled_kit_path(&app).map_err(|error| error.to_string())?;
    let text =
        std::fs::read_to_string(bundled.join("CHANGELOG.md")).map_err(|error| error.to_string())?;
    Ok(commands::kit_changelog::parse_changelog(&text))
}

// ─── Wiki ─────────────────────────────────────────────────────────

#[tauri::command(async)]
fn get_wikilink_index(
    state: State<'_, AppState>,
) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    let root = workspace_root(&state)?;
    Ok(snapshot::build_wikilink_index(&root))
}

/// Every document of the wiki with its excerpt, its last change and its backlinks (#41).
#[tauri::command(async)]
fn get_wiki_overview(state: State<'_, AppState>) -> Result<models::wiki::WikiOverview, String> {
    let root = workspace_root(&state)?;
    Ok(commands::wiki_overview::build_wiki_overview(&root))
}

#[tauri::command(async)]
fn search_content(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<snapshot::SearchResult>, String> {
    let root = workspace_root(&state)?;
    Ok(snapshot::search_content(&root, &query))
}

#[tauri::command(async)]
fn get_wiki_tree(state: State<'_, AppState>) -> Result<models::wiki::WikiTree, String> {
    let root = workspace_root(&state)?;
    snapshot::build_wiki_tree(&root).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_wiki_page(
    state: State<'_, AppState>,
    path: String,
) -> Result<models::wiki::WikiPage, String> {
    let content = state
        .path_guard
        .read_file(&path)
        .map_err(|e| e.to_string())?;
    let parsed = commands::parser::parse_markdown_file(&path, &content.content);
    let frontmatter: std::collections::HashMap<String, String> = parsed
        .frontmatter
        .into_iter()
        .map(|(k, v)| (k, serde_json::to_string(&v).unwrap_or_default()))
        .collect();

    Ok(models::wiki::WikiPage {
        path: path.clone(),
        name: Path::new(&path)
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        content_html: parsed.body,
        frontmatter,
        wikilinks: parsed.wikilinks,
        backlinks: Vec::new(),
        updated: None,
        word_count: Some(content.content.split_whitespace().count()),
    })
}

// ─── Git and GitHub ───────────────────────────────────────────────

#[tauri::command(async)]
fn get_git_info(state: State<'_, AppState>) -> Result<GitInfo, String> {
    let root = workspace_root(&state)?;
    Ok(git::get_git_info(&root.to_string_lossy()))
}

#[tauri::command(async)]
fn get_git_details(
    state: State<'_, AppState>,
) -> Result<commands::git_details::GitDetails, String> {
    let root = workspace_root(&state)?;
    commands::git_details::get_git_details(&root.to_string_lossy())
}

#[tauri::command(async)]
fn get_git_file_diff(
    state: State<'_, AppState>,
    path: String,
    diff_target: String,
    worktree: Option<String>,
) -> Result<commands::git_details::GitFileDiff, String> {
    let root = workspace_root(&state)?;
    // Worktree paths live outside the PathGuard root, so they are resolved
    // exclusively from git's own worktree registry — never from the client.
    let repo = match worktree.as_deref().filter(|name| !name.is_empty()) {
        Some(name) => std::path::PathBuf::from(commands::git_details::resolve_worktree_path(
            &root.to_string_lossy(),
            name,
        )?),
        None => root,
    };
    commands::git_details::get_git_file_diff(&repo, &path, &diff_target)
}

#[tauri::command(async)]
fn get_git_worktrees(
    state: State<'_, AppState>,
) -> Result<Vec<commands::git_details::GitWorktree>, String> {
    let root = workspace_root(&state)?;
    commands::git_details::get_git_worktrees(&root.to_string_lossy())
}

// Worktree writes (#18): every target resolves through git's registry.

#[tauri::command(async)]
fn create_git_worktree(
    state: State<'_, AppState>,
    branch: String,
) -> Result<commands::git_details::GitWorktree, String> {
    let root = workspace_root(&state)?;
    let worktree = commands::worktrees::create_worktree(&root, &branch)?;
    // Both hosts read their registration from the directory they start in.
    // In a worktree it points at the main tree, the one project state.
    let mcp_command = commands::mcp_registration::resolve_mcp_command_for_root(&root);
    register_host_files(Path::new(&worktree.path), &root, &mcp_command);
    Ok(worktree)
}

#[tauri::command(async)]
fn remove_git_worktree(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<commands::git_details::GitWorktree>, String> {
    let root = workspace_root(&state)?;
    commands::worktrees::remove_worktree(&root, &name)
}

#[tauri::command(async)]
fn prune_git_worktrees(
    state: State<'_, AppState>,
) -> Result<Vec<commands::git_details::GitWorktree>, String> {
    let root = workspace_root(&state)?;
    commands::worktrees::prune_worktrees(&root)
}

#[tauri::command(async)]
fn get_github_pat_configured() -> Result<bool, String> {
    commands::github_integration::get_github_pat().map(|token| token.is_some())
}

#[tauri::command(async)]
fn save_github_pat(token: String) -> Result<(), String> {
    commands::github_integration::save_github_pat(&token)
}

#[tauri::command(async)]
fn delete_github_pat() -> Result<(), String> {
    commands::github_integration::delete_github_pat()
}

#[tauri::command(async)]
fn get_github_dashboard(
    owner: String,
    repo: String,
) -> Result<commands::github_integration::GitHubDashboard, String> {
    commands::github_integration::get_github_dashboard(&owner, &repo)
}

// ─── Watcher ──────────────────────────────────────────────────────

#[tauri::command(async)]
fn start_watcher(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let root = workspace_root(&state)?;
    state
        .watcher
        .start(&root.to_string_lossy(), app)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn stop_watcher(state: State<'_, AppState>) -> Result<(), String> {
    state.watcher.stop();
    Ok(())
}

#[tauri::command]
fn watcher_status(state: State<'_, AppState>) -> bool {
    state.watcher.is_active()
}

// ─── Harnesses ────────────────────────────────────────────────────

#[tauri::command]
async fn probe_harnesses() -> Result<Vec<HarnessStatus>, String> {
    tauri::async_runtime::spawn_blocking(commands::harnesses::probe_all)
        .await
        .map_err(|error| format!("Harness probe worker failed: {error}"))
}

// ─── Code Index (0.2.3) ───────────────────────────────────────────

#[tauri::command(async)]
fn get_code_index_status(state: State<'_, AppState>) -> CodeIndexStatus {
    let root = state.path_guard.get_root();
    state.code_index.status(root.as_deref())
}

#[tauri::command]
fn get_code_index_settings(state: State<'_, AppState>) -> CodeIndexSettings {
    state.code_index.settings()
}

/// Probe tokensave again and, when it resolves, start the index of the open
/// workspace at once. The setup guide calls this after an install.
#[tauri::command(async)]
fn code_index_check_again(app: AppHandle, state: State<'_, AppState>) -> TokensaveProbe {
    let probe = state.code_index.reprobe();
    if let Some(root) = state.path_guard.get_root() {
        state.code_index.ensure(Some(app), root);
    }
    probe
}

#[tauri::command(async)]
fn code_index_sync(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.code_index.ensure(Some(app), workspace_root(&state)?);
    Ok(())
}

#[tauri::command(async)]
fn code_index_rebuild(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.code_index.rebuild(Some(app), workspace_root(&state)?);
    Ok(())
}

/// `scope` is `global` or `workspace`. Off removes the LMBrain-owned
/// `tokensave` entry and leaves `.tokensave/` as it is.
#[tauri::command(async)]
fn set_code_index_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: String,
    enabled: bool,
) -> Result<CodeIndexSettings, String> {
    let root = state.path_guard.get_root();
    let settings = match scope.as_str() {
        "global" => state.code_index.set_enabled_globally(enabled)?,
        "workspace" => state.code_index.set_enabled_for(
            root.as_deref()
                .ok_or_else(|| "No workspace open".to_string())?,
            enabled,
        )?,
        other => return Err(format!("Unknown scope `{other}`: use global or workspace")),
    };
    if let Some(root) = root {
        state.code_index.ensure(Some(app), root);
    }
    Ok(settings)
}

#[tauri::command]
fn set_tokensave_bin(
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<CodeIndexSettings, String> {
    state.code_index.set_tokensave_bin(path)
}

#[tauri::command]
async fn update_harness(
    state: State<'_, AppState>,
    request: HarnessUpdateRequest,
) -> Result<HarnessUpdateResult, String> {
    let lease = state.harnesses.try_begin(&request.host)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        commands::harnesses::update_harness(&request.host)
    })
    .await
    .map_err(|error| format!("Harness update worker failed: {error}"))?
}

// ─── Design preview protocol ──────────────────────────────────────

fn design_preview_protocol<R: Runtime>(
    app: &AppHandle<R>,
    request: http::Request<Vec<u8>>,
) -> http::Response<Vec<u8>> {
    let Some(state) = app.try_state::<AppState>() else {
        return text_response(
            http::StatusCode::SERVICE_UNAVAILABLE,
            "No application state",
        );
    };
    let Some(root) = state.path_guard.get_root() else {
        return text_response(http::StatusCode::SERVICE_UNAVAILABLE, "No workspace open");
    };

    match design::read_design_asset(&root, request.uri().path()) {
        Ok(asset) => http::Response::builder()
            .status(http::StatusCode::OK)
            .header(http::header::CONTENT_TYPE, asset.mime_type)
            .header(http::header::CONTENT_SECURITY_POLICY, design_preview_csp())
            .body(asset.content)
            .unwrap_or_else(|_| {
                text_response(http::StatusCode::INTERNAL_SERVER_ERROR, "Response error")
            }),
        Err(error) => text_response(http::StatusCode::FORBIDDEN, &error.to_string()),
    }
}

fn look_image_protocol<R: Runtime>(
    app: &AppHandle<R>,
    request: http::Request<Vec<u8>>,
) -> http::Response<Vec<u8>> {
    let Some(state) = app.try_state::<AppState>() else {
        return text_response(
            http::StatusCode::SERVICE_UNAVAILABLE,
            "No application state",
        );
    };
    let Some(root) = state.path_guard.get_root() else {
        return text_response(http::StatusCode::SERVICE_UNAVAILABLE, "No workspace open");
    };
    let result = (|| -> Result<(Vec<u8>, &'static str), String> {
        let decoded = percent_encoding::percent_decode_str(request.uri().path())
            .decode_utf8()
            .map_err(|error| error.to_string())?;
        let path = decoded.trim_start_matches('/');
        if !path.starts_with(".lmbrain-lite/look/") || path.split('/').any(|part| part == "..") {
            return Err("The image must be under .lmbrain-lite/look/".into());
        }
        let resolved = root
            .join(path)
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !resolved.starts_with(root.join(".lmbrain-lite/look")) || !resolved.is_file() {
            return Err("The image is outside the look directory".into());
        }
        let mime = match resolved
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
        {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            _ => return Err("The look file is not a supported image".into()),
        };
        Ok((
            std::fs::read(resolved).map_err(|error| error.to_string())?,
            mime,
        ))
    })();
    match result {
        Ok((content, mime)) => http::Response::builder()
            .status(http::StatusCode::OK)
            .header(http::header::CONTENT_TYPE, mime)
            .header("X-Content-Type-Options", "nosniff")
            .body(content)
            .unwrap_or_else(|_| {
                text_response(http::StatusCode::INTERNAL_SERVER_ERROR, "Response error")
            }),
        Err(error) => text_response(http::StatusCode::FORBIDDEN, &error),
    }
}

/// A preview picture of the asset manifest. Only a `preview` that the
/// manifest lists, inside the workspace, is served.
fn asset_image_protocol<R: Runtime>(
    app: &AppHandle<R>,
    request: http::Request<Vec<u8>>,
) -> http::Response<Vec<u8>> {
    let Some(state) = app.try_state::<AppState>() else {
        return text_response(
            http::StatusCode::SERVICE_UNAVAILABLE,
            "No application state",
        );
    };
    let Some(root) = state.path_guard.get_root() else {
        return text_response(http::StatusCode::SERVICE_UNAVAILABLE, "No workspace open");
    };
    let result = (|| -> Result<(Vec<u8>, &'static str), String> {
        let decoded = percent_encoding::percent_decode_str(request.uri().path())
            .decode_utf8()
            .map_err(|error| error.to_string())?;
        let resolved = lmbrain_core::asset_preview_file(&root, decoded.trim_start_matches('/'))
            .map_err(|error| error.to_string())?;
        let mime = match resolved
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            _ => return Err("The preview is not a supported image".into()),
        };
        Ok((
            std::fs::read(resolved).map_err(|error| error.to_string())?,
            mime,
        ))
    })();
    match result {
        Ok((content, mime)) => http::Response::builder()
            .status(http::StatusCode::OK)
            .header(http::header::CONTENT_TYPE, mime)
            .header("X-Content-Type-Options", "nosniff")
            .header(
                http::header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'",
            )
            .body(content)
            .unwrap_or_else(|_| {
                text_response(http::StatusCode::INTERNAL_SERVER_ERROR, "Response error")
            }),
        Err(error) => text_response(http::StatusCode::FORBIDDEN, &error),
    }
}

fn text_response(status: http::StatusCode, body: &str) -> http::Response<Vec<u8>> {
    http::Response::builder()
        .status(status)
        .header(http::header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(body.as_bytes().to_vec())
        .unwrap()
}

fn design_preview_csp() -> &'static str {
    "default-src 'self' data: blob: https:; script-src 'self' 'unsafe-inline' 'unsafe-eval' blob: https:; style-src 'self' 'unsafe-inline' https:; img-src 'self' data: blob: https:; font-src 'self' data: https:; connect-src 'self' https:; worker-src 'self' blob:; frame-src 'self' data: blob: https:"
}

// ─── Application Entry Point ─────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .register_uri_scheme_protocol("lmbrain-design", |ctx, request| {
            design_preview_protocol(ctx.app_handle(), request)
        })
        .register_uri_scheme_protocol("lmbrain-look", |ctx, request| {
            look_image_protocol(ctx.app_handle(), request)
        })
        .register_uri_scheme_protocol("lmbrain-asset", |ctx, request| {
            asset_image_protocol(ctx.app_handle(), request)
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to get app data dir");

            let workspace_service = WorkspaceService::new();
            workspace_service
                .initialize(&app_data_dir)
                .expect("Failed to initialize workspace service");
            let harness_approvals = HarnessApprovalStore::initialize(&app_data_dir)
                .expect("Failed to initialize harness approval store");
            let claude_eli5 = ClaudeEli5Service::initialize(&app_data_dir)
                .expect("Failed to initialize Claude ELI5 preference");
            let updates = UpdateService::initialize(&app_data_dir)
                .expect("Failed to initialize update preferences");
            let code_index = CodeIndexService::initialize(&app_data_dir)
                .expect("Failed to initialize Code Index preferences");

            app.manage(AppState {
                path_guard: PathGuard::new(),
                workspace_service,
                watcher: FileWatcherService::new(),
                harnesses: HarnessManager::new(),
                harness_approvals,
                claude_eli5,
                updates,
                graphics: GraphicsService::initialize(&app_data_dir),
                code_index,
                mcp_registration: McpRegistrationStore::default(),
                scenes: SceneRunner::new(),
                peering: PeeringService::initialize(&app_data_dir),
            });
            // The window comes last: its arguments depend on a setting (#89).
            graphics::create_main_window(app, &app.state::<AppState>().graphics)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_workspace,
            initialize_workspace_kit,
            takeover_standard_project,
            list_recent_workspaces,
            get_workspace_card,
            remove_recent_workspace,
            preview_kit_migration,
            migrate_kit,
            check_for_update,
            install_update,
            get_update_settings,
            set_update_check_on_launch,
            get_claude_eli5_preference,
            set_claude_eli5_preference,
            get_graphics_settings,
            set_reduce_gpu,
            restart_app,
            get_peering_status,
            get_peering_digest,
            update_peering_settings,
            start_peer_pairing,
            confirm_peer_pairing,
            accept_peer_request,
            decline_peer_request,
            cancel_peer_pairing,
            remove_peer_pairing,
            refresh_origin_now,
            read_file,
            list_directory,
            parse_markdown,
            write_export_file,
            get_harness_approval_status,
            plan_harness_configuration,
            get_harness_drift,
            mcp_status,
            mcp_tool_catalog,
            mcp_other_servers,
            mcp_manual_setup,
            get_pulse_data,
            get_workspace_snapshot,
            get_roadmap,
            get_project_log,
            approve_milestone,
            get_visual_reviews,
            add_look_annotation,
            approve_look,
            request_look_changes,
            get_perf_data,
            get_asset_board,
            review_asset,
            get_look_board,
            set_look_reference_obsolete,
            get_scenes,
            launch_scene,
            get_scene_runs,
            stop_scene_run,
            request_milestone_changes,
            reorder_milestones,
            get_dreams,
            get_kit_feedback,
            get_skills,
            get_project_statistics,
            get_diagnostics,
            get_insights,
            get_code_history,
            get_code_snapshot,
            get_code_note,
            open_workspace_file,
            open_memory_evidence,
            get_design_mockups,
            read_design_mockup_html,
            get_design_mockup_details,
            get_git_version,
            get_kit_changelog,
            read_design_mockup_preview_html,
            get_wikilink_index,
            get_wiki_overview,
            search_content,
            get_wiki_tree,
            get_wiki_page,
            get_git_info,
            get_git_details,
            get_git_file_diff,
            get_git_worktrees,
            create_git_worktree,
            remove_git_worktree,
            prune_git_worktrees,
            get_github_pat_configured,
            save_github_pat,
            delete_github_pat,
            get_github_dashboard,
            start_watcher,
            stop_watcher,
            watcher_status,
            probe_harnesses,
            update_harness,
            get_code_index_status,
            get_code_index_settings,
            code_index_check_again,
            code_index_sync,
            code_index_rebuild,
            set_code_index_enabled,
            set_tokensave_bin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
