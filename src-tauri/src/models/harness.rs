use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The agent hosts LMBrain Lite probes and updates. The app does not start
/// them: the operator starts the host in a terminal (#30).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum AgentHost {
    Claude,
    Codex,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessProbeState {
    Installed,
    Missing,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct HarnessStatus {
    pub host: AgentHost,
    pub label: String,
    pub state: HarnessProbeState,
    pub executable: Option<String>,
    pub version: Option<String>,
    pub detail: Option<String>,
    pub probed_at: String,
    pub install_url: String,
    pub install_command: String,
    /// Whether the app can run the harness's own updater. Claude Code has
    /// `claude update`.
    pub self_updatable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct HarnessUpdateRequest {
    pub host: AgentHost,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct HarnessUpdateResult {
    pub host: AgentHost,
    pub success: bool,
    pub already_current: bool,
    pub before: HarnessStatus,
    pub after: HarnessStatus,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}
