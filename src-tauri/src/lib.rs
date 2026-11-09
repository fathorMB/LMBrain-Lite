pub mod commands;
mod errors;
pub mod models;

use std::path::{Path, PathBuf};

use commands::browser::{BrowserStatus, BrowserSupervisor};
use commands::claude_eli5::{ClaudeEli5Preference, ClaudeEli5Service};
use commands::code_index::{CodeIndexService, CodeIndexSettings, CodeIndexStatus, TokensaveProbe};
use commands::design;
use commands::filesystem::PathGuard;
use commands::git;
use commands::harness_approval::{HarnessApprovalStatus, HarnessApprovalStore};
use commands::harness_materializer::HarnessDriftEntry;
use commands::harness_planner::HarnessConfigurationPlan;
use commands::harnesses::{HarnessManager, HarnessSettings};
use commands::sessions::SessionManager;
use commands::snapshot;
use commands::subagents::{
    DispatchTarget, SubagentDispatchOutcome, SubagentService, SubagentSettings,
};
use commands::updates::{self, UpdateService, UpdateSettings, UpdateStatus};
use lmbrain_core::{kit_migrate, kit_migration_preview, record_kit_baseline, InsightsData, KitMigrationPreview, KitMigrationResult};
use commands::watcher::FileWatcherService;
use commands::workspace::WorkspaceService;
use models::design::{DesignMockup, DesignMockupHtml};
use models::file::{FileContent, GitInfo, ParsedDocument};
use models::harness::{HarnessStatus, HarnessUpdateRequest, HarnessUpdateResult};
use models::pulse::PulseData;
use models::roadmap::{LogEntry, MilestoneSummary, Roadmap, Milestone};
use models::session::{OllamaModel, SessionInfo, SessionStartRequest};
use models::workspace::{WorkspaceInfo, WorkspaceSnapshot, WorkspaceSummary};
use tauri::{http, AppHandle, Listener, Manager, Runtime, State};

// ─── Application State ───────────────────────────────────────────

pub struct AppState {
    pub path_guard: PathGuard,
    pub workspace_service: WorkspaceService,
    pub watcher: FileWatcherService,
    pub sessions: SessionManager,
    pub harnesses: HarnessManager,
    pub harness_approvals: HarnessApprovalStore,
    pub claude_eli5: ClaudeEli5Service,
    pub updates: UpdateService,
    pub subagents: SubagentService,
    pub browser: BrowserSupervisor,
    pub code_index: CodeIndexService,
}

fn workspace_root(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    state
        .path_guard
        .get_root()
        .ok_or_else(|| "No workspace open".to_string())
}

fn register_agent_hosts(root: &Path) {
    // Best-effort: never block opening a workspace if a registration cannot be written.
    let mcp_command = commands::mcp_registration::resolve_mcp_command_for_root(root);
    let _ = commands::mcp_registration::register_mcp_server(root, &mcp_command);
    let _ = commands::antigravity_registration::register_antigravity_mcp_server(root, &mcp_command);
    let _ = commands::agents_md::scaffold_agents_md(root);
}

// ─── Workspace ────────────────────────────────────────────────────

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

    // The app-hosted browser belongs to one workspace: leaving it behind
    // would leak a process and a profile (#16).
    state.browser.stop(Some(&app));
    state.path_guard.set_root(root);
    let _ = state.claude_eli5.apply_if_enabled(root);
    register_agent_hosts(root);
    // The Code Index builds or syncs in the background; the open never
    // waits for it (0.2.3).
    state.code_index.ensure(Some(app.clone()), root.to_path_buf());
    // Requests left `dispatched` by a previous run have no session any more;
    // say so in the file rather than leaving them stuck. Nothing is opened.
    commands::subagents::reconcile(&app, &state, root, false);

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
    register_agent_hosts(root);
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
    let result = commands::takeover::takeover(root, &template, &state.workspace_service, &mcp_command)
        .map_err(|e| e.to_string())?;
    let _ = state.claude_eli5.apply_if_enabled(root);
    register_agent_hosts(root);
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
async fn check_for_update(app: AppHandle, state: State<'_, AppState>) -> Result<UpdateStatus, String> {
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
    Ok(commands::parser::parse_markdown_file(&path, &content.content))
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
    Ok(commands::harness_materializer::detect_drift(&root, &applied))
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
fn get_insights(state: State<'_, AppState>) -> Result<InsightsData, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::build_insights(&root, chrono::Local::now().naive_local()))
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
fn read_design_mockup_preview_html(
    state: State<'_, AppState>,
    entry_path: String,
) -> Result<DesignMockupHtml, String> {
    let root = workspace_root(&state)?;
    design::read_design_preview_html(&root, Path::new(&entry_path)).map_err(|e| e.to_string())
}

// ─── Wiki ─────────────────────────────────────────────────────────

#[tauri::command(async)]
fn get_wikilink_index(
    state: State<'_, AppState>,
) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    let root = workspace_root(&state)?;
    Ok(snapshot::build_wikilink_index(&root))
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
    commands::worktrees::create_worktree(&root, &branch)
}

#[tauri::command(async)]
fn remove_git_worktree(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<commands::git_details::GitWorktree>, String> {
    let root = workspace_root(&state)?;
    let sessions = state.sessions.list();
    commands::worktrees::remove_worktree(&root, &name, &sessions)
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

// ─── Sessions and harnesses ───────────────────────────────────────

#[tauri::command(async)]
fn session_start(
    app: AppHandle,
    state: State<'_, AppState>,
    request: SessionStartRequest,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    // A session may run in a linked worktree (#18): the cwd is resolved through
    // git's registry, and its `.mcp.json` pins the sidecar's --root to the
    // main tree so every lite_* call lands in the one project state.
    let cwd = commands::worktrees::session_cwd(&root, request.worktree.as_deref())?;
    let mcp_command = commands::mcp_registration::resolve_mcp_command_for_root(&root);
    let _ = commands::mcp_registration::register_mcp_server_in(&cwd, &mcp_command, &root);
    // Diorama's own `doctor` runs here, before a tab exists: an unreachable
    // engine or an unset model must be read by the operator, not by an agent
    // inside a session that already opened (#20).
    let harness_settings = state.harnesses.settings();
    commands::sessions::preflight_session(&request, &cwd, &harness_settings)
        .map_err(|err| err.to_string())?;
    // An approved app-hosted browser rides into the session as its loopback
    // endpoint in the environment, never in a file (#16).
    let env = match request.route {
        models::session::ModelRoute::Native => {
            commands::browser::session_env(&app, &state.browser, &state.harness_approvals, &root)?
        }
        models::session::ModelRoute::Ollama => Vec::new(),
    };
    state
        .sessions
        .start(
            &cwd,
            app,
            request,
            commands::sessions::SessionLaunch {
                subagent_request: None,
                resume: None,
                env: &env,
                settings: &harness_settings,
            },
        )
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn session_write(state: State<'_, AppState>, id: String, data: String) -> Result<(), String> {
    state
        .sessions
        .write(&id, &data)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn session_resize(
    state: State<'_, AppState>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state
        .sessions
        .resize(&id, cols, rows)
        .map_err(|err| err.to_string())
}

#[tauri::command(async)]
fn session_kill(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.sessions.kill(&id).map_err(|err| err.to_string())?;
    if let Some(root) = state.path_guard.get_root() {
        commands::subagents::reconcile(&app, &state, &root, true);
    }
    Ok(())
}

#[tauri::command(async)]
fn session_attach(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.sessions.attach(&id).map_err(|err| err.to_string())
}

#[tauri::command]
fn session_list(state: State<'_, AppState>) -> Vec<SessionInfo> {
    state.sessions.list()
}

#[tauri::command(async)]
fn session_get_transcript(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state
        .sessions
        .get_transcript(&id)
        .map_err(|err| err.to_string())
}

// ─── App-hosted browser (#16) ─────────────────────────────────────

#[tauri::command]
fn browser_status(state: State<'_, AppState>) -> BrowserStatus {
    state.browser.status()
}

/// Start the supervised Chromium for the open workspace. Requires an approved
/// `app-hosted` capability; absence is reported, never worked around.
#[tauri::command(async)]
fn browser_start(app: AppHandle, state: State<'_, AppState>) -> Result<BrowserStatus, String> {
    let root = workspace_root(&state)?;
    let Some(capability) = commands::browser::app_hosted_capability(&root, &state.harness_approvals) else {
        return Err("no approved app-hosted browser capability: declare browser_mcp with mode app-hosted under claude-code in .lmbrain-lite/HARNESSES.json, then approve and apply it".into());
    };
    let executable = commands::browser::chromium_executable(&root).ok_or_else(|| {
        "the Playwright Chromium runtime is not provisioned; run `npx playwright install chromium` in the workspace".to_string()
    })?;
    state
        .browser
        .ensure_started(&app, &root, &executable, capability.headed)?;
    Ok(state.browser.status())
}

#[tauri::command(async)]
fn browser_stop(app: AppHandle, state: State<'_, AppState>) -> BrowserStatus {
    state.browser.stop(Some(&app));
    state.browser.status()
}

// ─── Sub-agents (#17) ─────────────────────────────────────────────

#[tauri::command(async)]
fn subagent_list(state: State<'_, AppState>) -> Result<Vec<lmbrain_core::SubagentRequest>, String> {
    let root = workspace_root(&state)?;
    Ok(lmbrain_core::subagent_list(&root))
}

#[tauri::command(async)]
fn subagent_dispatch(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    target: DispatchTarget,
    worktree: Option<bool>,
) -> Result<SubagentDispatchOutcome, String> {
    let root = workspace_root(&state)?;
    commands::subagents::dispatch(&app, &state, &root, &id, target, worktree.unwrap_or(false))
}

#[tauri::command(async)]
fn subagent_decline(
    state: State<'_, AppState>,
    id: String,
    reason: String,
) -> Result<lmbrain_core::SubagentRequest, String> {
    let root = workspace_root(&state)?;
    lmbrain_core::subagent_decline(&root, &id, &reason).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn subagent_close(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<lmbrain_core::SubagentRequest, String> {
    let root = workspace_root(&state)?;
    let request = lmbrain_core::subagent_read(&root, &id).map_err(|error| error.to_string())?;
    if let Some(session_id) = request.session_id.as_deref() {
        let _ = state.sessions.kill(session_id);
    }
    let closed = lmbrain_core::subagent_close(&root, &id, Some("closed by the operator"))
        .map_err(|error| error.to_string())?;
    commands::subagents::reconcile(&app, &state, &root, true);
    Ok(closed)
}

#[tauri::command]
fn get_subagent_settings(state: State<'_, AppState>) -> SubagentSettings {
    state.subagents.settings()
}

#[tauri::command(async)]
fn set_subagent_max_concurrent(
    app: AppHandle,
    state: State<'_, AppState>,
    value: u32,
) -> Result<SubagentSettings, String> {
    let settings = state.subagents.set_max_concurrent(value)?;
    // A raised cap may free a slot for a queued request.
    if let Some(root) = state.path_guard.get_root() {
        commands::subagents::reconcile(&app, &state, &root, true);
    }
    Ok(settings)
}

#[tauri::command(async)]
fn list_ollama_models() -> Result<Vec<OllamaModel>, String> {
    commands::sessions::list_ollama_models().map_err(|err| err.to_string())
}

#[tauri::command]
async fn probe_harnesses(state: State<'_, AppState>) -> Result<Vec<HarnessStatus>, String> {
    let settings = state.harnesses.settings();
    tauri::async_runtime::spawn_blocking(move || commands::harnesses::probe_all(&settings))
        .await
        .map_err(|error| format!("Harness probe worker failed: {error}"))
}

#[tauri::command]
fn get_harness_settings(state: State<'_, AppState>) -> HarnessSettings {
    state.harnesses.settings()
}

/// Sets the machine's Diorama path, or clears it with an empty value so the
/// harness is resolved on `PATH` again (#20).
#[tauri::command]
fn set_diorama_bin(
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<HarnessSettings, String> {
    state.harnesses.set_diorama_bin(path)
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
            root.as_deref().ok_or_else(|| "No workspace open".to_string())?,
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
    let running = state.sessions.running_labels_for_host(&request.host);
    if let Some(error) = commands::harnesses::active_session_error(&request.host, &running) {
        return Err(error);
    }
    let lease = state.harnesses.try_begin(&request.host)?;
    let settings = state.harnesses.settings();
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        commands::harnesses::update_harness(&request.host, &settings)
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
            let subagents = SubagentService::initialize(&app_data_dir)
                .expect("Failed to initialize sub-agent preferences");
            let browser = BrowserSupervisor::new(&app_data_dir);
            let code_index = CodeIndexService::initialize(&app_data_dir)
                .expect("Failed to initialize Code Index preferences");

            app.manage(AppState {
                path_guard: PathGuard::new(),
                workspace_service,
                watcher: FileWatcherService::new(),
                sessions: SessionManager::new(),
                harnesses: HarnessManager::initialize(&app_data_dir)
                    .expect("Failed to initialize harness preferences"),
                harness_approvals,
                claude_eli5,
                updates,
                subagents,
                browser,
                code_index,
            });

            // A sub-agent session that exits frees a slot: close its request
            // honestly and open the next queued one, without the frontend.
            let handle = app.handle().clone();
            app.listen("session-exit", move |_event| {
                let handle = handle.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let state = handle.state::<AppState>();
                    if let Some(root) = state.path_guard.get_root() {
                        commands::subagents::reconcile(&handle, &state, &root, true);
                    }
                });
            });
            // A sub-agent that logs its report is marked awaiting review as
            // soon as the watcher sees the log change (#22).
            let handle = app.handle().clone();
            app.listen("file-changed", move |_event| {
                let handle = handle.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let state = handle.state::<AppState>();
                    if let Some(root) = state.path_guard.get_root() {
                        for id in lmbrain_core::subagent_reported(&root) {
                            let _ = lmbrain_core::subagent_mark_awaiting_review(&root, &id);
                        }
                    }
                });
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_workspace,
            initialize_workspace_kit,
            takeover_standard_project,
            list_recent_workspaces,
            remove_recent_workspace,
            preview_kit_migration,
            migrate_kit,
            check_for_update,
            install_update,
            get_update_settings,
            set_update_check_on_launch,
            get_claude_eli5_preference,
            set_claude_eli5_preference,
            read_file,
            list_directory,
            parse_markdown,
            write_export_file,
            get_harness_approval_status,
            plan_harness_configuration,
            get_harness_drift,
            get_pulse_data,
            get_workspace_snapshot,
            get_roadmap,
            get_project_log,
            approve_milestone,
            reorder_milestones,
            get_dreams,
            get_kit_feedback,
            get_skills,
            get_project_statistics,
            get_diagnostics,
            get_insights,
            get_design_mockups,
            read_design_mockup_html,
            read_design_mockup_preview_html,
            get_wikilink_index,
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
            session_start,
            session_write,
            session_resize,
            session_kill,
            session_attach,
            session_list,
            session_get_transcript,
            browser_status,
            browser_start,
            browser_stop,
            subagent_list,
            subagent_dispatch,
            subagent_decline,
            subagent_close,
            get_harness_settings,
            set_diorama_bin,
            get_subagent_settings,
            set_subagent_max_concurrent,
            list_ollama_models,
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
