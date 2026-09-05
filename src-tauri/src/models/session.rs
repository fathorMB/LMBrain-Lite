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

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionStartRequest {
    pub host: AgentHost,
    pub route: ModelRoute,
    pub model: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionInfo {
    pub id: String,
    pub label: String,
    pub host: AgentHost,
    pub route: ModelRoute,
    pub model: Option<String>,
    pub status: SessionStatus,
    pub exit_code: Option<i32>,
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
