use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct StatusCount {
    pub status: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ProjectStatistics {
    pub milestones_total: usize,
    pub milestones_by_status: Vec<StatusCount>,
    pub tasks_total: usize,
    pub tasks_done: usize,
    pub tasks_blocked: usize,
    pub tasks_by_state: Vec<StatusCount>,
    pub progress: f64,
    pub log_entries: usize,
    pub dreams: usize,
    pub memories: usize,
    pub skills: usize,
    pub diagnostics_total: usize,
    pub diagnostics_by_severity: Vec<StatusCount>,
}
