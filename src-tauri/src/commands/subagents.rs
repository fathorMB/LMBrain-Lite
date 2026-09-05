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
    subagent_close, subagent_list, subagent_mark_dispatched, subagent_queue, subagent_read,
    subagent_seed_text, SubagentDispatch, SubagentRequest, SubagentState, SubagentTier,
};

use crate::commands::mcp_registration::{register_mcp_server, resolve_mcp_command_for_root};
use crate::commands::sessions::preflight_session;
use crate::models::session::{AgentHost, ClaudeModel, ModelRoute, SessionStartRequest, SessionStatus};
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

/// The operator confirmed a dispatch for `id` on `model`.
pub fn dispatch(
    app: &AppHandle,
    state: &AppState,
    root: &Path,
    id: &str,
    model: ClaudeModel,
) -> Result<SubagentDispatchOutcome, String> {
    subagent_model_allowed(model)?;
    let request = subagent_read(root, id).map_err(|error| error.to_string())?;
    if request.state != SubagentState::Pending {
        return Err(format!(
            "{id} is {} and cannot be dispatched",
            request.state.as_str()
        ));
    }
    let max = state.subagents.settings().max_concurrent;
    let running = state.sessions.running_subagent_count();
    if slots_free(max, running) == 0 {
        let queued = subagent_queue(root, id, model.alias()).map_err(|error| error.to_string())?;
        return Ok(SubagentDispatchOutcome {
            request: queued,
            session_id: None,
            queued: true,
            detail: format!(
                "{running} of {max} sub-agent slots in use; {id} opens on its own when one frees"
            ),
        });
    }
    let (session_id, dispatched) = open_session(app, state, root, &request, model)?;
    Ok(SubagentDispatchOutcome {
        request: dispatched,
        session_id: Some(session_id.clone()),
        queued: false,
        detail: format!("session {session_id} opened on {}", model.alias()),
    })
}

fn open_session(
    app: &AppHandle,
    state: &AppState,
    root: &Path,
    request: &SubagentRequest,
    model: ClaudeModel,
) -> Result<(String, SubagentRequest), String> {
    let mcp_command = resolve_mcp_command_for_root(root);
    let _ = register_mcp_server(root, &mcp_command);
    let start = SessionStartRequest {
        host: AgentHost::Claude,
        route: ModelRoute::Native,
        model: None,
        claude_model: Some(model),
        label: Some(format!("sub:{}", request.name)),
    };
    preflight_session(&start).map_err(|error| error.to_string())?;
    let session_id = state
        .sessions
        .start_subagent(root, app.clone(), start, &request.id)
        .map_err(|error| error.to_string())?;
    let dispatched = subagent_mark_dispatched(
        root,
        &request.id,
        &SubagentDispatch {
            session_id: session_id.clone(),
            host: "claude".into(),
            model: model.alias().into(),
        },
    )
    .map_err(|error| error.to_string())?;
    seed_session(app.clone(), session_id.clone(), subagent_seed_text(&dispatched));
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
        let model = request
            .model
            .as_deref()
            .and_then(ClaudeModel::parse)
            .filter(|model| subagent_model_allowed(*model).is_ok())
            .unwrap_or_else(|| model_for_tier(request.tier));
        if open_session(app, state, root, &request, model).is_ok() {
            running += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{model_for_tier, slots_free, subagent_model_allowed, SubagentService, DEFAULT_MAX_CONCURRENT};
    use crate::models::session::ClaudeModel;
    use lmbrain_core::SubagentTier;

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
