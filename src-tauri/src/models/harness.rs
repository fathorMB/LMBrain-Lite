use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::session::AgentHost;
use crate::commands::harnesses::BinarySource;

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
    /// `claude update`; Diorama is a wheel `pip` owns, so the app probes and
    /// reports it but never updates it, and says so instead of offering a
    /// button that cannot work (#20).
    pub self_updatable: bool,
    /// How the executable was resolved: the path the operator configured for
    /// this machine, or `PATH`. `None` when nothing resolved (#20).
    pub binary_source: Option<BinarySource>,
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
