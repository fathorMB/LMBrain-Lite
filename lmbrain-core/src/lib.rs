//! LMBrain Lite core: filesystem-backed project state for a single lead agent.
//!
//! Markdown under `.lmbrain-lite/` is the source of truth. Every function here
//! reads or mutates those files directly; the desktop app and the MCP sidecar
//! are thin callers.
pub mod assets;
pub mod code_index;
pub mod codebase;
pub mod diagnostics;
pub mod dream;
pub mod error;
pub mod frontmatter;
pub mod harness_environment;
pub mod harness_manifest;
pub mod insights;
pub mod kit_feedback;
pub mod kit_migration;
pub mod lite;
pub mod look_board;
pub mod look_review;
pub mod machine;
pub mod markdown;
pub mod memory;
mod mutation_lock;
pub mod path;
pub mod peering;
pub mod perf;
pub mod profile;
pub mod scenes;
pub mod workspace_card;
pub mod writing;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use error::{CoreError, ErrorCode};
pub use mutation_lock::WorkspaceLock;

/// Outcome of a governed file mutation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MutationResult {
    pub id: String,
    pub status: String,
    pub path: PathBuf,
    pub forced: bool,
}

pub use assets::{
    asset_preview_file, asset_review, asset_set, read_asset_board, AssetBoardData, AssetEntry,
    AssetSetInput, ASSET_SOURCES, ASSET_STATUSES,
};
pub use codebase::{
    code_history_rebuild, code_metric_set, code_metric_set_for_milestone, code_note_set,
    code_snapshot, compute_snapshot, load_areas, read_code_history, read_code_note,
    read_code_snapshot, CodeAreaDef, CodeAreaMatrix, CodeAreaRow, CodeAreasConfig,
    CodeCategoryPatterns, CodeDeadFunction, CodeDependencies, CodeFile, CodeFunction, CodeGit,
    CodeHealth, CodeHistoryRebuild, CodeHistorySkip, CodeLanguageRow, CodeLanguageShare,
    CodeMetric, CodeMilestones, CodeNote, CodeNoteFocus, CodeNoteStep, CodePair, CodeQuality,
    CodeSnapshot, CodeSnapshotHead, CodeSnapshotOutcome, CodeStatusCount, CodeTestCounter,
    CodeTotals,
};
pub use diagnostics::{
    build_diagnostics, Diagnostic, DiagnosticFixability, DiagnosticSeverity,
    DIAGNOSTIC_SCHEMA_VERSION,
};
pub use dream::{
    capture_dream, list_dreams, Dream, DreamCreateInput, DreamError, DREAM_EVENT_SCHEMA_VERSION,
};
pub use harness_manifest::{
    canonical_manifest_digest, content_digest, load_harness_manifest, parse_harness_manifest,
    set_harness_manifest, validate_harness_manifest, workspace_identity, BrowserMcpCapability,
    BrowserMcpMode, BrowserMcpProvider, CapabilityState, HarnessHost, HarnessManifest,
    HarnessManifestError, HarnessManifestMutation, HarnessValidationIssue, HostConfiguration,
    LspRequirement, WorkspaceIdentity,
};
pub use insights::{build_insights, build_insights_in_range, InsightsData, RangeTotals};
pub use kit_feedback::{
    read_kit_feedback, record_kit_feedback, record_kit_feedback_resolution, KitFeedbackError,
    KitFeedbackInput, KitFeedbackMutation, KitFeedbackNote, KitFeedbackNoteStatus,
    KitFeedbackReport, KitFeedbackResolution, KitFeedbackResolutionInput,
    KitFeedbackResolutionMutation, KIT_FEEDBACK_ERROR_HINT, KIT_FEEDBACK_REPORT_PATH,
    KIT_FEEDBACK_RULE, KIT_FEEDBACK_SCHEMA_VERSION,
};
pub use kit_migration::{
    kit_migrate, kit_migration_preview, record_kit_baseline, KitMigrationError, KitMigrationItem,
    KitMigrationPreview, KitMigrationResult,
};
pub use lite::{
    build_digest, log_append, log_correct, log_read, milestone_create, milestone_note_append,
    milestone_set_status, milestone_set_status_with_notes, milestone_update, milestones_reorder,
    normalize_task_ref, note_read, note_set, read_roadmap, render_roadmap_index, roadmap_is_stale,
    roadmap_regenerate, task_add, task_add_with_kind, task_move, task_renumber, task_set,
    task_set_full, task_set_with_review, LiteError, LogEntry, Milestone, MilestoneCreate,
    MilestoneSummary, MilestoneUpdate, Note, NoteSetOutcome, ProjectDigest, Roadmap, Task,
    TaskKind, TaskRef, TaskRetitle, TaskState, KIT_DIR, LOG_CORRECTION_KIND, LOG_PATH,
    MILESTONES_DIR, MILESTONE_STATUSES, NOTE_PATH, PROJECT_PATH, ROADMAP_PATH,
};
pub use look_board::{
    list_look_references, look_reference_set_obsolete, obsolete_reference_paths, read_look_board,
    ApprovedShot, ApprovedVersion, ArtDirection, ChecklistClass, ChecklistGroup, LookBoardData,
    LookChecklist, LookReference, LookSection, ObsoleteMark, PaletteSwatch,
};
pub use look_review::{
    add_look_annotation, list_visual_reviews, look_review, request_look_changes, LookAnnotation,
    LookDefect, LookReview, LookReviewInput, LookShot, VisualReviewData,
};
pub use memory::{
    archive_memory, list_memories, memory_digest, read_memory, remember_project, MemoryDigest,
    MemoryEncounter, MemoryError, MemoryEvidence, MemoryMutation, MemoryRelationship,
    MemoryRememberInput, MemoryStatus, MemoryTrigger, ProjectMemory, ProjectMemorySummary,
    MEMORY_DIR,
};
pub use path::{read_artifact, ArtifactReadError};
pub use perf::{
    perf_budget_key, perf_budget_set, perf_record, perf_reference_set, read_perf, PerfBudget,
    PerfBudgetChange, PerfBudgetInput, PerfData, PerfMeasurement, PerfMeasurementInput,
    PerfRecordOutcome,
};
pub use profile::profile_set_gamedev;
pub use scenes::{
    list_scenes, scene_launch_command, scene_mark, SceneCapture, SceneEntry, SceneMarker,
    SceneShot, ScenesData,
};
pub use workspace_card::{build_workspace_card, WorkspaceCard, CARD_ACTIVITY_DAYS, CARD_LOG_LINES};
