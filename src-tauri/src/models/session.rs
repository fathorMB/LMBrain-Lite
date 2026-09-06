use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The agent hosts LMBrain Lite can launch. The 0.1.x hosts were removed with
/// their preflights in 0.2.0 (#19), leaving Claude Code alone; Diorama takes
/// the second seat in 0.2.1 (#20). A host is not a model: Claude Code runs
/// natively or through Ollama, while Diorama runs against whatever local
/// engine its own configuration points at, which is why it is native-only.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum AgentHost {
    Claude,
    Diorama,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum ModelRoute {
    Native,
    Ollama,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    Running,
    Exited,
}

/// The Claude models a native session may be pinned to with `--model`. A closed
/// set: the alias passed to the process is one of these constants, never a
/// string supplied by the frontend or by an agent (#17).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum ClaudeModel {
    Opus,
    Sonnet,
    Haiku,
}

impl ClaudeModel {
    /// The alias Claude Code accepts for `--model`.
    pub fn alias(self) -> &'static str {
        match self {
            Self::Opus => "opus",
            Self::Sonnet => "sonnet",
            Self::Haiku => "haiku",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "opus" => Some(Self::Opus),
            "sonnet" => Some(Self::Sonnet),
            "haiku" => Some(Self::Haiku),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionStartRequest {
    pub host: AgentHost,
    pub route: ModelRoute,
    /// The Ollama model on the Ollama route.
    pub model: Option<String>,
    /// The Claude model on the native route; `None` leaves the host's default.
    #[serde(default)]
    pub claude_model: Option<ClaudeModel>,
    pub label: Option<String>,
    /// A linked git worktree to run in, by the name git registers (#18). The
    /// path is resolved through git's registry, never taken from the client.
    #[serde(default)]
    pub worktree: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionInfo {
    pub id: String,
    pub label: String,
    pub host: AgentHost,
    pub route: ModelRoute,
    /// The model the session runs on, for display: the Ollama model or the
    /// Claude alias. `None` when the host's default is in use.
    pub model: Option<String>,
    pub status: SessionStatus,
    pub exit_code: Option<i32>,
    /// The sub-agent request (`SA-NN`) this session was dispatched for, if any.
    pub subagent_request: Option<String>,
    /// The host's own session id, assigned by the app at launch (#22). Claude
    /// Code stores its sessions itself, so this survives the LMBrain session.
    pub host_session_id: Option<String>,
    /// The worktree the session runs in (#18); `None` for the main tree. A
    /// session on another tree must never look like one on the main tree.
    pub worktree: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionOutputPayload {
    pub id: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionExitPayload {
    pub id: String,
    pub code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct OllamaModel {
    pub name: String,
    pub cloud: bool,
    pub capabilities: Vec<String>,
}
