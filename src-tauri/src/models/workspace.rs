use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{
    pulse::PulseData, roadmap::Roadmap, skill::Skill, statistics::ProjectStatistics,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
pub enum KitHealth {
    #[serde(rename = "ok")]
    Ok,
    #[serde(rename = "warn")]
    Warn,
    #[serde(rename = "none")]
    None,
}

pub use lmbrain_core::{Diagnostic as KitDiagnostic, DiagnosticFixability, DiagnosticSeverity};

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WorkspaceSummary {
    pub path: String,
    pub name: String,
    pub health: KitHealth,
    pub last_opened: String,
    pub branch: Option<String>,
    pub is_clean: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
pub enum KitMigrationStatus {
    #[serde(rename = "up-to-date")]
    UpToDate,
    #[serde(rename = "migration-available")]
    MigrationAvailable,
    #[serde(rename = "project-newer-than-app")]
    ProjectNewerThanApp,
    #[serde(rename = "unknown-project-version")]
    UnknownProjectVersion,
    #[serde(rename = "unknown-bundled-version")]
    UnknownBundledVersion,
    #[serde(rename = "migration-guidance-missing")]
    MigrationGuidanceMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WorkspaceInfo {
    pub path: String,
    pub name: String,
    pub kit_version: String,
    pub health: KitHealth,
    pub diagnostics: Vec<KitDiagnostic>,
    pub branch: Option<String>,
    pub is_clean: Option<bool>,
    pub milestone_count: usize,
    pub task_count: usize,
    pub active_milestone: Option<String>,
    pub project_kit_version: String,
    pub bundled_kit_version: String,
    pub bundled_kit_path: String,
    pub kit_migration_status: KitMigrationStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WorkspaceRegistry {
    pub recent: Vec<WorkspaceSummary>,
    pub pinned: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WorkspaceSnapshot {
    pub pulse: PulseData,
    pub roadmap: Roadmap,
    pub dreams: Vec<lmbrain_core::Dream>,
    pub skills: Vec<Skill>,
    pub diagnostics: Vec<KitDiagnostic>,
    pub statistics: ProjectStatistics,
}
