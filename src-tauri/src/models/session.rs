use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The agent hosts LMBrain Lite can launch. Claude Code is the only native
/// host since 0.2.0 (#19); the other 0.1.x hosts were removed with their preflights.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum AgentHost {
    Claude,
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
