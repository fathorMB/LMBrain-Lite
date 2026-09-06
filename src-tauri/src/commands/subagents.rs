//! Operator-gated sub-agent dispatch (#17).
//!
//! The lead writes a request file through the sidecar; the operator sees it
//! in Sessions and decides. Dispatch opens a real session in the workspace on
//! the model the tier resolves to, seeded with the brief. A concurrency cap
//! keeps a lead from opening twelve implementers: above it, a confirmed
//! dispatch stays pending and marked queued, and the app opens it on its own
//! once a slot frees.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use lmbrain_core::{
    subagent_close, subagent_list, subagent_log_entries, subagent_mark_awaiting_review,
    subagent_mark_dispatched, subagent_queue, subagent_read, subagent_reported,
    subagent_rework_message, subagent_rework_seed_text, subagent_seed_text, ReworkRoute,
    SubagentDispatch, SubagentRequest, SubagentState, SubagentTier,
};

use crate::commands::mcp_registration::{
    register_mcp_server_in, register_subagent_mcp_server_in, resolve_mcp_command_for_root,
};
use crate::commands::sessions::preflight_session;
use crate::commands::worktrees::{agent_branch, create_worktree, session_cwd};
use crate::models::session::{AgentHost, ClaudeModel, ModelRoute, SessionInfo, SessionStartRequest, SessionStatus};
use crate::AppState;

pub const DEFAULT_MAX_CONCURRENT: u32 = 2;
const MAX_CONCURRENT_CEILING: u32 = 8;
/// Claude Code needs a moment to bring up its input before pasted text is
/// read; the brief is seeded after it.
const SEED_DELAY: Duration = Duration::from_millis(2500);

/// `implementation` runs on Sonnet; `mechanical` and `research` on Haiku.
/// Opus is never a tier's answer: the cheap tiers are the point of the
/// feature, and the expensive model stays a deliberate operator choice for
/// the lead's own session.
pub fn model_for_tier(tier: SubagentTier) -> ClaudeModel {
    match tier {
        SubagentTier::Implementation => ClaudeModel::Sonnet,
        SubagentTier::Mechanical | SubagentTier::Research => ClaudeModel::Haiku,
    }
}

/// The operator may override the tier's model on the card, but never to Opus.
pub fn subagent_model_allowed(model: ClaudeModel) -> Result<(), String> {
    match model {
        ClaudeModel::Opus => Err("a sub-agent never runs on Opus; choose Sonnet or Haiku".into()),
        ClaudeModel::Sonnet | ClaudeModel::Haiku => Ok(()),
    }
}

/// Free slots under the cap. Pure so the rule is testable.
pub fn slots_free(max_concurrent: u32, running: usize) -> usize {
    (max_concurrent as usize).saturating_sub(running)
}

/// Where a rework goes (#22), cheapest first: into the original's session
/// while it runs; by resuming the host's own session when the app assigned
/// one and the host can resume (Claude Code: `--resume`); otherwise a fresh
/// session that is told everything, and told that it was told.
pub fn rework_route(original: &SubagentRequest, sessions: &[SessionInfo]) -> ReworkRoute {
    let live = original
        .session_id
        .as_deref()
        .and_then(|id| sessions.iter().find(|session| session.id == id))
        .is_some_and(|session| session.status == SessionStatus::Running);
    if live {
        return ReworkRoute::Live;
    }
    let resumable = original.host.as_deref() == Some("claude") && original.host_session_id.is_some();
    if resumable {
        ReworkRoute::Resumed
    } else {
        ReworkRoute::Fresh
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SubagentSettings {
    pub max_concurrent: u32,
}

impl Default for SubagentSettings {
    fn default() -> Self {
        Self {
            max_concurrent: DEFAULT_MAX_CONCURRENT,
        }
    }
}

/// Machine-local, like the other preferences: never written into the kit.
pub struct SubagentService {
    settings: Mutex<SubagentSettings>,
    path: PathBuf,
}

impl SubagentService {
    pub fn initialize(app_data_dir: &Path) -> Result<Self, String> {
        let directory = app_data_dir.join("lmbrain");
        fs::create_dir_all(&directory)
            .map_err(|error| format!("Cannot create settings directory: {error}"))?;
        let path = directory.join("subagents.json");
        let settings = fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str::<SubagentSettings>(&content).ok())
            .map(|settings| SubagentSettings {
                max_concurrent: clamp_cap(settings.max_concurrent),
            })
            .unwrap_or_default();
        Ok(Self {
            settings: Mutex::new(settings),
            path,
        })
    }

    pub fn settings(&self) -> SubagentSettings {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn set_max_concurrent(&self, value: u32) -> Result<SubagentSettings, String> {
        if value == 0 || value > MAX_CONCURRENT_CEILING {
            return Err(format!(
                "the sub-agent cap must be between 1 and {MAX_CONCURRENT_CEILING}"
            ));
        }
        let mut settings = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.max_concurrent = value;
        let content = serde_json::to_string_pretty(&*settings).map_err(|error| error.to_string())?;
        fs::write(&self.path, content).map_err(|error| format!("Cannot save sub-agent settings: {error}"))?;
        Ok(settings.clone())
    }
}

fn clamp_cap(value: u32) -> u32 {
    value.clamp(1, MAX_CONCURRENT_CEILING)
}

/// What a confirmed dispatch produced: a session, or a queued request with
/// the reason it waits.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SubagentDispatchOutcome {
    pub request: SubagentRequest,
    pub session_id: Option<String>,
    pub queued: bool,
    pub detail: String,
}

/// The operator confirmed a dispatch for `id` on `model`, optionally into a
/// dedicated worktree on a branch derived from the task (#18). A rework never
/// gets a fresh worktree: it goes back into the original's.
/// What a confirmed dispatch will actually run. A tier resolves to a Claude
/// model when the request goes to Claude Code; on Diorama the tier stays
/// informational, because the engine is that machine's Diorama configuration
/// and LMBrain neither chooses it nor names it (#20). The operator sees this
/// before confirming — never a host or a model they have to infer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "host", rename_all = "lowercase")]
pub enum DispatchTarget {
    Claude { model: ClaudeModel },
    Diorama,
}

/// What is recorded as the model of a Diorama dispatch. Not a model id: the
/// app does not know which one the engine serves, and inventing one would be
/// a claim it cannot support.
const DIORAMA_ENGINE: &str = "engine";

impl DispatchTarget {
    fn host(self) -> AgentHost {
        match self {
            Self::Claude { .. } => AgentHost::Claude,
            Self::Diorama => AgentHost::Diorama,
        }
    }

    fn host_key(self) -> &'static str {
        match self {
            Self::Claude { .. } => "claude",
            Self::Diorama => "diorama",
        }
    }

    fn claude_model(self) -> Option<ClaudeModel> {
        match self {
            Self::Claude { model } => Some(model),
            Self::Diorama => None,
        }
    }

    /// What the operator and the lead read as the model of this dispatch.
    fn model_label(self) -> &'static str {
        match self {
            Self::Claude { model } => model.alias(),
            Self::Diorama => DIORAMA_ENGINE,
        }
    }

    fn parse(host: Option<&str>, model: Option<&str>) -> Option<Self> {
        match host {
            Some("diorama") => Some(Self::Diorama),
            _ => model
                .and_then(ClaudeModel::parse)
                .filter(|model| subagent_model_allowed(*model).is_ok())
                .map(|model| Self::Claude { model }),
        }
    }
}

/// Diorama gives its MCP servers only the environment its `.mcp.json` entry
/// declares, so the one-level dispatch rule cannot ride in the session
/// environment the way it does for Claude Code. It travels in the worktree's
/// own `.mcp.json` instead — which means a Diorama sub-agent must have a
/// worktree. The main tree's file is the lead's too and never carries the
/// flag, so without a worktree there is nowhere to put it, and an
/// unenforceable dispatch is refused rather than opened (#20).
fn diorama_needs_a_worktree() -> String {
    "A Diorama sub-agent needs a worktree of its own: the rule that stops it dispatching further sub-agents travels in that worktree's .mcp.json, and the main tree's file belongs to the lead. Dispatch it with a dedicated worktree."
        .to_string()
}

pub fn dispatch(
    app: &AppHandle,
    state: &AppState,
    root: &Path,
    id: &str,
    target: DispatchTarget,
    dedicated_worktree: bool,
) -> Result<SubagentDispatchOutcome, String> {
    if let Some(model) = target.claude_model() {
        subagent_model_allowed(model)?;
    }
    let request = subagent_read(root, id).map_err(|error| error.to_string())?;
    if request.state != SubagentState::Pending {
        return Err(format!(
            "{id} is {} and cannot be dispatched",
            request.state.as_str()
        ));
    }
    if let Some(original_id) = request.rework_of.as_deref() {
        let original = subagent_read(root, original_id).map_err(|error| error.to_string())?;
        if rework_route(&original, &state.sessions.list()) == ReworkRoute::Live {
            // Route 1 needs no slot: the session is already running.
            let dispatched = rework_into_live_session(state, root, &request, &original)?;
            return Ok(SubagentDispatchOutcome {
                session_id: dispatched.session_id.clone(),
                request: dispatched,
                queued: false,
                detail: format!("rework sent into the running session sub:{}; context reused", original.name),
            });
        }
    }
    let dedicated_worktree = dedicated_worktree && request.rework_of.is_none();
    // Refused here, before a slot is taken or a request is queued: a queued
    // dispatch that could never open is worse than one that never started.
    if target == DispatchTarget::Diorama && !will_have_a_worktree(root, &request, dedicated_worktree)
    {
        return Err(diorama_needs_a_worktree());
    }
    let max = state.subagents.settings().max_concurrent;
    let running = state.sessions.running_subagent_count();
    if slots_free(max, running) == 0 {
        let queued = subagent_queue(
            root,
            id,
            target.host_key(),
            target.model_label(),
            dedicated_worktree,
        )
        .map_err(|error| error.to_string())?;
        return Ok(SubagentDispatchOutcome {
            request: queued,
            session_id: None,
            queued: true,
            detail: format!(
                "{running} of {max} sub-agent slots in use; {id} opens on its own when one frees"
            ),
        });
    }
    let (session_id, dispatched) = open_session(app, state, root, &request, target, dedicated_worktree)?;
    let where_ = dispatched
        .worktree
        .as_deref()
        .map(|worktree| format!(" in worktree {worktree}"))
        .unwrap_or_default();
    let on = match target {
        DispatchTarget::Claude { model } => model.alias().to_string(),
        DispatchTarget::Diorama => "Diorama's configured engine".to_string(),
    };
    let detail = match dispatched.route {
        Some(ReworkRoute::Resumed) => format!("host session resumed for the rework on {on}{where_}; context reused"),
        Some(ReworkRoute::Fresh) => format!("fresh session opened for the rework on {on}{where_}; CONTEXT NOT REUSED"),
        _ => format!("session opened on {on}{where_}"),
    };
    Ok(SubagentDispatchOutcome {
        request: dispatched,
        session_id: Some(session_id),
        queued: false,
        detail,
    })
}

/// Route 1 (#22): write the feedback into the running session. The session
/// now serves the rework; the original is closed as superseded.
fn rework_into_live_session(
    state: &AppState,
    root: &Path,
    rework: &SubagentRequest,
    original: &SubagentRequest,
) -> Result<SubagentRequest, String> {
    let session_id = original
        .session_id
        .clone()
        .ok_or_else(|| format!("{} has no session", original.id))?;
    let message = subagent_rework_message(rework, original);
    let paste = format!("\u{1b}[200~{}\u{1b}[201~\r", message.trim_end());
    state
        .sessions
        .write(&session_id, &paste)
        .map_err(|error| error.to_string())?;
    state
        .sessions
        .reassign_subagent(&session_id, &rework.id)
        .map_err(|error| error.to_string())?;
    let dispatched = subagent_mark_dispatched(
        root,
        &rework.id,
        &SubagentDispatch {
            session_id,
            host: original.host.clone().unwrap_or_else(|| "claude".into()),
            model: original.model.clone().unwrap_or_else(|| "default".into()),
            host_session_id: original.host_session_id.clone(),
            route: Some(ReworkRoute::Live),
            worktree: original.worktree.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    let _ = subagent_close(root, &original.id, Some(&format!("superseded by rework {}", rework.id)));
    Ok(dispatched)
}

/// Whether a dispatch of this request will run in a worktree: one it already
/// names, one a rework inherits from the original, or one it is about to get.
/// The same three sources `open_session` resolves, asked before anything is
/// opened or queued.
fn will_have_a_worktree(root: &Path, request: &SubagentRequest, dedicated_worktree: bool) -> bool {
    if let Some(original) = request.rework_of.as_deref() {
        return subagent_read(root, original)
            .ok()
            .and_then(|original| original.worktree)
            .is_some();
    }
    request.worktree.is_some() || dedicated_worktree
}

fn open_session(
    app: &AppHandle,
    state: &AppState,
    root: &Path,
    request: &SubagentRequest,
    target: DispatchTarget,
    dedicated_worktree: bool,
) -> Result<(String, SubagentRequest), String> {
    // A rework whose session is gone: resume the host's own session when the
    // app assigned one (route 2), else start fresh and say so (route 3).
    let original = match request.rework_of.as_deref() {
        Some(id) => Some(subagent_read(root, id).map_err(|error| error.to_string())?),
        None => None,
    };
    // The worktree follows the work (#18): a rework lands where the original
    // ran, and a missing worktree is an error, not a fresh one.
    let worktree = match (&original, request.worktree.as_deref(), dedicated_worktree) {
        (Some(original), _, _) => {
            if let Some(name) = original.worktree.as_deref() {
                session_cwd(root, Some(name)).map_err(|_| {
                    format!(
                        "{} ran in worktree {name}, which no longer exists; recreate it in Repository or withdraw {}",
                        original.id, request.id
                    )
                })?;
            }
            original.worktree.clone()
        }
        (None, Some(name), _) => Some(name.to_string()),
        (None, None, true) => {
            let branch = agent_branch(&request.task, &request.name);
            Some(create_worktree(root, &branch)?.name)
        }
        (None, None, false) => None,
    };
    let cwd = session_cwd(root, worktree.as_deref())?;
    // The sidecar's --root stays pinned to the main tree: project state is
    // single-sourced, and Pulse keeps following it.
    let mcp_command = resolve_mcp_command_for_root(root);
    if cwd == root {
        // No worktree: the flag cannot go in this file, which the lead reads
        // too. Claude Code still gets it through the session environment, and
        // Diorama never gets here — `dispatch` refused it already.
        if target == DispatchTarget::Diorama {
            return Err(diorama_needs_a_worktree());
        }
        let _ = register_mcp_server_in(&cwd, &mcp_command, root);
    } else {
        // The worktree's own file, so the rule reaches a host that passes its
        // MCP servers nothing but what the entry declares (#20). Claude Code
        // gets it twice over, which costs nothing and keeps one rule.
        register_subagent_mcp_server_in(&cwd, &mcp_command, root, &request.id)
            .map_err(|error| error.to_string())?;
    }
    let start = SessionStartRequest {
        host: target.host(),
        route: ModelRoute::Native,
        model: None,
        claude_model: target.claude_model(),
        label: Some(format!("sub:{}", request.name)),
        worktree: worktree.clone(),
    };
    let harness_settings = state.harnesses.settings();
    preflight_session(&start, &cwd, &harness_settings).map_err(|error| error.to_string())?;
    let env = crate::commands::browser::session_env(app, &state.browser, &state.harness_approvals, root)?;
    let route = original
        .as_ref()
        .map(|original| match rework_route(original, &state.sessions.list()) {
            ReworkRoute::Live => ReworkRoute::Resumed,
            other => other,
        });
    let resume = match route {
        Some(ReworkRoute::Resumed) => original.as_ref().and_then(|o| o.host_session_id.clone()),
        _ => None,
    };
    let session_id = state
        .sessions
        .start(
            &cwd,
            app.clone(),
            start,
            crate::commands::sessions::SessionLaunch {
                subagent_request: Some(&request.id),
                resume: resume.as_deref(),
                env: &env,
                settings: &harness_settings,
            },
        )
        .map_err(|error| error.to_string())?;
    let host_session_id = state
        .sessions
        .info(&session_id)
        .and_then(|info| info.host_session_id);
    let dispatched = subagent_mark_dispatched(
        root,
        &request.id,
        &SubagentDispatch {
            session_id: session_id.clone(),
            host: target.host_key().into(),
            model: target.model_label().into(),
            host_session_id,
            route,
            worktree,
        },
    )
    .map_err(|error| error.to_string())?;
    let seed = match (route, original.as_ref()) {
        // A resumed session still holds the brief: only the feedback travels.
        (Some(ReworkRoute::Resumed), Some(original)) => subagent_rework_message(&dispatched, original),
        (Some(ReworkRoute::Fresh), Some(original)) => {
            subagent_rework_seed_text(&dispatched, original, &subagent_log_entries(root, original))
        }
        _ => subagent_seed_text(&dispatched),
    };
    if let Some(original) = original.as_ref() {
        let _ = subagent_close(root, &original.id, Some(&format!("superseded by rework {}", dispatched.id)));
    }
    seed_session(app.clone(), session_id.clone(), seed);
    Ok((session_id, dispatched))
}

/// Paste the brief into the session once its input is up, as one bracketed
/// paste followed by Enter, through the same `session_write` path the
/// terminal uses.
fn seed_session(app: AppHandle, session_id: String, text: String) {
    thread::spawn(move || {
        thread::sleep(SEED_DELAY);
        let state = app.state::<AppState>();
        let paste = format!("\u{1b}[200~{}\u{1b}[201~", text.trim_end());
        if state.sessions.write(&session_id, &paste).is_err() {
            return;
        }
        thread::sleep(Duration::from_millis(300));
        let _ = state.sessions.write(&session_id, "\r");
    });
}

/// Keep the request files honest about the sessions that served them, then
/// open queued requests while slots are free. Called after a session exits or
/// is killed, and when a workspace opens (which never dispatches: a queued
/// request from a previous run goes back to plain pending).
pub fn reconcile(app: &AppHandle, state: &AppState, root: &Path, drain_queue: bool) {
    // A sub-agent that logged its report stays open, marked awaiting review,
    // rather than being closed the moment it delivers (#22).
    for id in subagent_reported(root) {
        let _ = subagent_mark_awaiting_review(root, &id);
    }
    let sessions = state.sessions.list();
    for request in subagent_list(root) {
        if request.malformed {
            continue;
        }
        match request.state {
            SubagentState::Dispatched => {
                let session = request
                    .session_id
                    .as_deref()
                    .and_then(|id| sessions.iter().find(|session| session.id == id));
                let reason = match session {
                    None => Some("session is gone".to_string()),
                    Some(session) if session.status == SessionStatus::Exited => Some(format!(
                        "session exited (code {})",
                        session
                            .exit_code
                            .map(|code| code.to_string())
                            .unwrap_or_else(|| "unknown".into())
                    )),
                    Some(_) => None,
                };
                if let Some(reason) = reason {
                    let _ = subagent_close(root, &request.id, Some(&reason));
                }
            }
            SubagentState::Pending if request.queued && !drain_queue => {
                let _ = lmbrain_core::subagents::subagent_unqueue(root, &request.id);
            }
            _ => {}
        }
    }
    if !drain_queue {
        return;
    }
    let max = state.subagents.settings().max_concurrent;
    let mut running = state.sessions.running_subagent_count();
    for request in subagent_list(root) {
        if request.malformed || request.state != SubagentState::Pending || !request.queued {
            continue;
        }
        if slots_free(max, running) == 0 {
            break;
        }
        // The queued request opens on the target the operator confirmed, host
        // included; a request queued before this existed falls back to its
        // tier's Claude model (#20).
        let target = DispatchTarget::parse(request.host.as_deref(), request.model.as_deref())
            .unwrap_or(DispatchTarget::Claude {
                model: model_for_tier(request.tier),
            });
        if open_session(app, state, root, &request, target, request.worktree_requested).is_ok() {
            running += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        model_for_tier, rework_route, slots_free, subagent_model_allowed, will_have_a_worktree,
        DispatchTarget, SubagentService, DEFAULT_MAX_CONCURRENT,
    };
    use crate::models::session::{AgentHost, ClaudeModel, ModelRoute, SessionInfo, SessionStatus};
    use lmbrain_core::{ReworkRoute, SubagentRequest, SubagentState, SubagentTier};

    fn original(session_id: Option<&str>, host_session_id: Option<&str>) -> SubagentRequest {
        SubagentRequest {
            id: "SA-01".into(),
            task: "M-01".into(),
            title: "t".into(),
            name: "t".into(),
            tier: SubagentTier::Mechanical,
            state: SubagentState::Closed,
            created: String::new(),
            updated: String::new(),
            by: "lead".into(),
            files: Vec::new(),
            brief: String::new(),
            done_when: String::new(),
            queued: false,
            session_id: session_id.map(str::to_string),
            host: Some("claude".into()),
            model: Some("haiku".into()),
            declined_reason: None,
            closed_reason: None,
            host_session_id: host_session_id.map(str::to_string),
            rework_of: None,
            route: None,
            context_reused: None,
            awaiting_review: false,
            worktree: None,
            worktree_requested: false,
            path: String::new(),
            malformed: false,
        }
    }

    /// #20: a dispatch says which host and which model it will use, and the
    /// tier stops resolving to a model on a host whose engine is not ours to
    /// choose. A queued request reopens on the target that was confirmed.
    #[test]
    fn a_dispatch_target_names_its_host_and_what_that_host_will_actually_run() {
        let claude = DispatchTarget::Claude {
            model: ClaudeModel::Haiku,
        };
        assert_eq!(claude.host(), AgentHost::Claude);
        assert_eq!(claude.host_key(), "claude");
        assert_eq!(claude.model_label(), "haiku");
        assert_eq!(claude.claude_model(), Some(ClaudeModel::Haiku));

        let diorama = DispatchTarget::Diorama;
        assert_eq!(diorama.host(), AgentHost::Diorama);
        assert_eq!(diorama.host_key(), "diorama");
        assert_eq!(diorama.claude_model(), None);
        // Not a model id: the app does not know which one the engine serves.
        assert_eq!(diorama.model_label(), "engine");

        assert_eq!(
            DispatchTarget::parse(Some("diorama"), Some("engine")),
            Some(DispatchTarget::Diorama)
        );
        assert_eq!(
            DispatchTarget::parse(Some("claude"), Some("haiku")),
            Some(claude)
        );
        // Opus is never a sub-agent's, however a request was queued.
        assert_eq!(DispatchTarget::parse(Some("claude"), Some("opus")), None);
        // A request queued before hosts existed carries no host.
        assert_eq!(DispatchTarget::parse(None, Some("sonnet")), Some(DispatchTarget::Claude { model: ClaudeModel::Sonnet }));
    }

    /// The three places a worktree can come from, asked before anything is
    /// opened or queued so a Diorama dispatch that could not enforce the
    /// one-level rule is refused up front (#20).
    #[test]
    fn a_worktree_is_foreseen_from_the_request_or_the_choice() {
        let dir = tempfile::tempdir().unwrap();
        let mut request = original(None, None);
        request.state = SubagentState::Pending;

        assert!(!will_have_a_worktree(dir.path(), &request, false));
        assert!(will_have_a_worktree(dir.path(), &request, true));

        request.worktree = Some("agent-m-01".into());
        assert!(will_have_a_worktree(dir.path(), &request, false));

        // A rework takes the original's worktree, and an original that cannot
        // be read has none to give.
        let mut rework = original(None, None);
        rework.rework_of = Some("SA-99".into());
        rework.worktree = Some("agent-m-01".into());
        assert!(!will_have_a_worktree(dir.path(), &rework, true));
    }

    fn session(id: &str, status: SessionStatus) -> SessionInfo {
        SessionInfo {
            id: id.into(),
            label: "sub:t".into(),
            host: AgentHost::Claude,
            route: ModelRoute::Native,
            model: None,
            status,
            exit_code: None,
            subagent_request: Some("SA-01".into()),
            host_session_id: Some(id.into()),
            worktree: None,
        }
    }

    /// #22: cheapest route first, and never a fresh session pretending to be
    /// the old one.
    #[test]
    fn rework_routes_are_live_then_resumed_then_fresh() {
        let running = vec![session("s1", SessionStatus::Running)];
        let exited = vec![session("s1", SessionStatus::Exited)];
        assert_eq!(rework_route(&original(Some("s1"), Some("s1")), &running), ReworkRoute::Live);
        assert_eq!(rework_route(&original(Some("s1"), Some("s1")), &exited), ReworkRoute::Resumed);
        assert_eq!(rework_route(&original(Some("s1"), Some("s1")), &[]), ReworkRoute::Resumed);
        assert_eq!(rework_route(&original(Some("s1"), None), &exited), ReworkRoute::Fresh);
        let mut other_host = original(Some("s1"), Some("s1"));
        other_host.host = Some("unknown".into());
        assert_eq!(rework_route(&other_host, &[]), ReworkRoute::Fresh);
        assert!(ReworkRoute::Live.context_reused());
        assert!(ReworkRoute::Resumed.context_reused());
        assert!(!ReworkRoute::Fresh.context_reused());
    }

    #[test]
    fn tiers_resolve_to_cheap_models_and_never_opus() {
        assert_eq!(model_for_tier(SubagentTier::Implementation), ClaudeModel::Sonnet);
        assert_eq!(model_for_tier(SubagentTier::Mechanical), ClaudeModel::Haiku);
        assert_eq!(model_for_tier(SubagentTier::Research), ClaudeModel::Haiku);
        for tier in [SubagentTier::Implementation, SubagentTier::Mechanical, SubagentTier::Research] {
            assert_ne!(model_for_tier(tier), ClaudeModel::Opus);
        }
        assert!(subagent_model_allowed(ClaudeModel::Opus).is_err());
        assert!(subagent_model_allowed(ClaudeModel::Sonnet).is_ok());
        assert!(subagent_model_allowed(ClaudeModel::Haiku).is_ok());
    }

    #[test]
    fn cap_counts_running_subagents_only() {
        assert_eq!(slots_free(2, 0), 2);
        assert_eq!(slots_free(2, 2), 0);
        assert_eq!(slots_free(2, 5), 0);
        assert_eq!(slots_free(1, 0), 1);
    }

    #[test]
    fn settings_default_to_two_and_are_bounded_and_persisted() {
        let dir = tempfile::tempdir().unwrap();
        let service = SubagentService::initialize(dir.path()).unwrap();
        assert_eq!(service.settings().max_concurrent, DEFAULT_MAX_CONCURRENT);
        assert!(service.set_max_concurrent(0).is_err());
        assert!(service.set_max_concurrent(99).is_err());
        assert_eq!(service.set_max_concurrent(3).unwrap().max_concurrent, 3);
        let reloaded = SubagentService::initialize(dir.path()).unwrap();
        assert_eq!(reloaded.settings().max_concurrent, 3);
    }
}
