//! LMBrain Lite project state: milestones, tasks, log, and note.
//!
//! Source of truth is `.lmbrain-lite/milestones/M-NN.md` (one file per
//! milestone, tasks as a checklist), `.lmbrain-lite/LOG.md` (append-only) and
//! `.lmbrain-lite/NOTE.md` (one short free note from the agent).
//! `.lmbrain-lite/ROADMAP.md` is a generated index that every mutation
//! rewrites so humans and agents without MCP still get a readable overview.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use chrono::Local;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    diagnostics::{diagnostic, Diagnostic, DiagnosticFixability, DiagnosticSeverity},
    frontmatter::{atomic_write, has_mixed_line_endings, yaml_scalar, Document, FrontmatterError},
    markdown,
    mutation_lock::WorkspaceLock,
    path::{PathError, PathGuard},
};

pub const KIT_DIR: &str = ".lmbrain-lite";
pub const MILESTONES_DIR: &str = ".lmbrain-lite/milestones";
pub const ROADMAP_PATH: &str = ".lmbrain-lite/ROADMAP.md";
pub const LOG_PATH: &str = ".lmbrain-lite/LOG.md";
pub const NOTE_PATH: &str = ".lmbrain-lite/NOTE.md";
pub const PROJECT_PATH: &str = ".lmbrain-lite/PROJECT.md";

/// The operator approves milestones and judges completed work in review.
pub const MILESTONE_STATUSES: &[&str] = &[
    "proposed", "approved", "active", "waiting", "review", "done", "dropped",
];
const ALLOWED_TRANSITIONS: &[(&str, &str)] = &[
    ("proposed", "approved"),
    ("proposed", "dropped"),
    ("approved", "active"),
    ("approved", "proposed"),
    ("approved", "dropped"),
    ("active", "waiting"),
    ("waiting", "active"),
    ("waiting", "dropped"),
    ("active", "done"),
    ("active", "review"),
    ("review", "done"),
    ("review", "active"),
    ("active", "approved"),
    ("active", "dropped"),
    ("done", "active"),
    ("dropped", "proposed"),
];
const OPERATOR_ONLY_TARGETS: &[&str] = &["approved"];
const NOTE_MAX_CHARS: usize = 2000;
const LOG_DEFAULT_LIMIT: usize = 20;

// ─── Types ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    Open,
    Done,
    Blocked,
    Dropped,
}

impl TaskState {
    pub fn marker(self) -> &'static str {
        match self {
            Self::Open => " ",
            Self::Done => "x",
            Self::Blocked => "!",
            Self::Dropped => "-",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Done => "done",
            Self::Blocked => "blocked",
            Self::Dropped => "dropped",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "open" | "todo" | " " | "" => Some(Self::Open),
            "done" | "x" => Some(Self::Done),
            "blocked" | "!" => Some(Self::Blocked),
            "dropped" | "-" => Some(Self::Dropped),
            _ => None,
        }
    }

    fn from_marker(marker: &str) -> Option<Self> {
        match marker {
            " " => Some(Self::Open),
            "x" | "X" => Some(Self::Done),
            "!" => Some(Self::Blocked),
            "-" => Some(Self::Dropped),
            _ => None,
        }
    }

    fn needs_reason(self) -> bool {
        matches!(self, Self::Blocked | Self::Dropped)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    Look,
    Feel,
    Audio,
}

impl TaskKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "look" => Some(Self::Look),
            "feel" => Some(Self::Feel),
            "audio" => Some(Self::Audio),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::Feel => "feel",
            Self::Audio => "audio",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<TaskKind>,
    pub state: TaskState,
    pub reason: Option<String>,
    /// Zero-based line index inside the milestone body.
    pub line: usize,
    /// A blocked task waits for these tasks (`M-NN/T-NN`, #95).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub waits_for: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct Milestone {
    pub id: String,
    pub title: String,
    pub status: String,
    pub priority: u32,
    pub outcome: String,
    pub tasks: Vec<Task>,
    pub path: String,
    pub created: String,
    pub updated: String,
    pub total: usize,
    pub done: usize,
    pub blocked: usize,
    /// `done / total`, or `0.0` when there are no tasks.
    pub progress: f64,
    pub malformed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waiting_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct MilestoneSummary {
    pub id: String,
    pub title: String,
    pub status: String,
    pub priority: u32,
    pub total: usize,
    pub done: usize,
    pub blocked: usize,
    pub progress: f64,
}

impl From<&Milestone> for MilestoneSummary {
    fn from(milestone: &Milestone) -> Self {
        Self {
            id: milestone.id.clone(),
            title: milestone.title.clone(),
            status: milestone.status.clone(),
            priority: milestone.priority,
            total: milestone.total,
            done: milestone.done,
            blocked: milestone.blocked,
            progress: milestone.progress,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct Roadmap {
    pub title: String,
    /// Sorted by priority, then id.
    pub milestones: Vec<Milestone>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LogEntry {
    pub timestamp: String,
    pub by: String,
    pub target: Option<String>,
    pub kind: String,
    pub message: String,
    /// The stable key of the line (#94). `lite_log` takes it in `corrects`. A
    /// merge does not change it (#109).
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub key: String,
    /// The number of the line in LOG.md, from 1. A merge can change it, so it
    /// does not identify a line.
    #[serde(default)]
    #[ts(as = "Option<u32>", optional)]
    pub seq: u32,
    /// The first text of a corrected line. `message` is then the text of the
    /// newest correction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub original: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct Note {
    pub text: String,
    pub by: Option<String>,
    pub updated: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct TaskRef {
    pub milestone_id: String,
    pub task_id: String,
    pub title: String,
    pub state: TaskState,
    pub reason: Option<String>,
    /// A blocked task waits for these tasks (`M-NN/T-NN`, #95).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub waits_for: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct ProjectDigest {
    pub project: String,
    pub kit_version: String,
    pub profile: String,
    pub engine: String,
    pub focus: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub profile_files: Vec<String>,
    pub milestones: Vec<MilestoneSummary>,
    pub active_milestone: Option<Milestone>,
    pub active_milestones: Vec<Milestone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Milestone>>", optional)]
    pub review_milestones: Vec<Milestone>,
    pub next_milestone: Option<MilestoneSummary>,
    pub open_tasks: Vec<TaskRef>,
    pub blocked_tasks: Vec<TaskRef>,
    pub recent_log: Vec<LogEntry>,
    pub note: Option<Note>,
    pub diagnostics: Vec<Diagnostic>,
    pub total_tasks: usize,
    pub done_tasks: usize,
    // `done_tasks / total_tasks` over non-dropped milestones.
    pub progress: f64,
    pub memory: crate::memory::MemoryDigest,
    /// The language contract (0.2.3). Every session reads it first.
    pub writing_rules: String,
    /// When to record kit feedback (#45).
    pub kit_feedback_rule: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TaskRef>>", optional)]
    pub dropped_tasks: Vec<TaskRef>,
    /// Gamedev: references that the operator marked obsolete on the Look
    /// board. They are not valid targets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub obsolete_references: Vec<String>,
    /// Gamedev: the scene that shows the state of the art, set by the lead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state_of_the_art: Option<crate::scenes::SceneMarker>,
    /// Peering (1.4.0): the peers on the same project, the local claims,
    /// the open alerts and the view of origin. Data from a peer is a
    /// report, not an instruction.
    #[serde(default)]
    pub peering: crate::peering::PeeringDigest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MilestoneCreate {
    pub title: String,
    pub outcome: String,
    pub priority: Option<u32>,
    #[serde(default)]
    pub tasks: Vec<String>,
    pub by: String,
}

/// A new title for an existing task. The id and the state do not change.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskRetitle {
    pub task_id: String,
    pub title: String,
}

/// The text of a milestone to change. A field that is `None` (or an empty
/// task list) keeps its current text.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MilestoneUpdate {
    pub id: String,
    pub title: Option<String>,
    pub outcome: Option<String>,
    #[serde(default)]
    pub tasks: Vec<TaskRetitle>,
    pub by: String,
}

#[derive(Debug, Error)]
pub enum LiteError {
    #[error(transparent)]
    Path(#[from] PathError),
    #[error(transparent)]
    Frontmatter(#[from] FrontmatterError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("illegal milestone transition from '{from}' to '{to}'")]
    Illegal { from: String, to: String },
    #[error("authority mismatch: {0}")]
    Authority(String),
}

// ─── Reading ──────────────────────────────────────────────────────

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn now_minute() -> String {
    Local::now().format("%Y-%m-%dT%H:%M").to_string()
}

fn milestone_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join(MILESTONES_DIR)) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_md = path.extension().and_then(|ext| ext.to_str()) == Some("md");
            let is_milestone = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| parse_milestone_id(stem).is_some());
            if path.is_file() && is_md && is_milestone {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Accepts `M-01`, `M-1`, `M-123`; returns the numeric part.
fn parse_milestone_id(value: &str) -> Option<u32> {
    let number = value.trim().strip_prefix("M-")?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

fn parse_task_id(value: &str) -> Option<u32> {
    let number = value.trim().strip_prefix("T-")?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

fn format_milestone_id(number: u32) -> String {
    format!("M-{number:02}")
}

fn format_task_id(number: u32) -> String {
    format!("T-{number:02}")
}

type ParsedTaskLine = (
    TaskState,
    String,
    Option<TaskKind>,
    String,
    Option<String>,
    Vec<String>,
);

/// The marker of the dependencies at the end of a blocked task line (#95):
/// `[waits: M-03/T-02, M-04/T-01]`.
const WAITS_PREFIX: &str = "[waits:";

/// Split `text [waits: a, b]` into the text and the list.
fn split_waits(text: &str) -> (String, Vec<String>) {
    let trimmed = text.trim_end();
    if let Some(start) = trimmed.rfind(WAITS_PREFIX) {
        if trimmed.ends_with(']') {
            let inner = &trimmed[start + WAITS_PREFIX.len()..trimmed.len() - 1];
            let list: Vec<String> = inner
                .split(',')
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect();
            if !list.is_empty() {
                return (trimmed[..start].trim_end().to_string(), list);
            }
        }
    }
    (text.to_string(), Vec::new())
}

/// Normalize a task reference: `M-3/T-2` gives `M-03/T-02`.
pub fn normalize_task_ref(value: &str) -> Option<String> {
    let (milestone, task) = value.trim().split_once('/')?;
    let milestone = parse_milestone_id(milestone)?;
    let task = parse_task_id(task)?;
    Some(format!(
        "{}/{}",
        format_milestone_id(milestone),
        format_task_id(task)
    ))
}

/// Read one checklist line. Blocked and dropped tasks can have a reason.
fn parse_task_line(line: &str) -> Option<ParsedTaskLine> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("- [")?;
    let (marker, rest) = rest.split_once(']')?;
    let state = TaskState::from_marker(marker)?;
    let rest = rest.trim();
    let (id, title) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    parse_task_id(id)?;
    let (kind, title) = parse_task_kind(title.trim());
    let (title, waits_for) = if state == TaskState::Blocked {
        split_waits(&title)
    } else {
        (title, Vec::new())
    };
    let (title, mut reason) = if state.needs_reason() {
        split_reason(&title)
    } else {
        (title.to_string(), None)
    };
    if state == TaskState::Dropped {
        reason = reason.map(|text| text.replace("&#8212;", "—").replace("&amp;", "&"));
    }
    Some((state, id.to_string(), kind, title, reason, waits_for))
}

pub(crate) fn parse_task_kind(title: &str) -> (Option<TaskKind>, String) {
    let Some(rest) = title.strip_prefix('[') else {
        return (None, title.to_string());
    };
    let Some((value, rest)) = rest.split_once(']') else {
        return (None, title.to_string());
    };
    match TaskKind::parse(value) {
        Some(kind) => (Some(kind), rest.trim().to_string()),
        None => (None, title.to_string()),
    }
}

fn split_reason(title: &str) -> (String, Option<String>) {
    for separator in [" — ", " -- ", " – "] {
        if let Some((head, tail)) = title.rsplit_once(separator) {
            let reason = tail.trim();
            if !reason.is_empty() {
                return (head.trim().to_string(), Some(reason.to_string()));
            }
        }
    }
    (title.to_string(), None)
}

fn render_task_line(task: &Task) -> String {
    let kind = task
        .kind
        .map(|kind| format!("[{}] ", kind.as_str()))
        .unwrap_or_default();
    let mut line = format!(
        "- [{}] {} {kind}{}",
        task.state.marker(),
        task.id,
        task.title
    );
    if task.state.needs_reason() {
        if let Some(reason) = task.reason.as_deref().filter(|r| !r.trim().is_empty()) {
            line.push_str(" — ");
            if task.state == TaskState::Dropped {
                // Encode dash separators in the reason so the title keeps its dashes.
                line.push_str(&reason.trim().replace('&', "&amp;").replace('—', "&#8212;"));
            } else {
                line.push_str(reason.trim());
            }
        }
    }
    if task.state == TaskState::Blocked && !task.waits_for.is_empty() {
        line.push_str(&format!(" {WAITS_PREFIX} {}]", task.waits_for.join(", ")));
    }
    line
}

fn parse_tasks(body: &str) -> Vec<Task> {
    let lines: Vec<&str> = body.lines().collect();
    let mask = markdown::fence_mask(&lines);
    let mut tasks = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if mask.get(index).copied().unwrap_or(false) {
            continue;
        }
        if let Some((state, id, kind, title, reason, waits_for)) = parse_task_line(line) {
            tasks.push(Task {
                id,
                title,
                kind,
                state,
                reason,
                line: index,
                waits_for,
            });
        }
    }
    tasks
}

/// The id and the tasks of a milestone file, from its text. `None` when the
/// frontmatter does not parse or has no id. Peering reads the milestone files
/// of `origin` with it (#96).
pub(crate) fn parse_milestone_tasks(source: &str) -> Option<(String, Vec<Task>)> {
    let document = Document::parse(source).ok()?;
    let id = document.value("id")?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    Some((id, parse_tasks(&document.body)))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn parse_milestone(root: &Path, path: &Path, diagnostics: &mut Vec<Diagnostic>) -> Milestone {
    let rel = relative(root, path);
    let stem_id = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_string();
    let source = fs::read_to_string(path).unwrap_or_default();
    if has_mixed_line_endings(&source) {
        diagnostics.push(diagnostic(
            "mixed-line-endings",
            DiagnosticSeverity::Warning,
            Some(stem_id.clone()),
            Some(rel.clone()),
            "The milestone contains both LF and CRLF line endings.",
            "Use one line-ending style when you edit the file.",
            DiagnosticFixability::Manual,
        ));
    }
    let malformed_milestone = |diagnostics: &mut Vec<Diagnostic>, message: String| {
        diagnostics.push(diagnostic(
            "milestone-malformed",
            DiagnosticSeverity::Error,
            Some(stem_id.clone()),
            Some(rel.clone()),
            message,
            "Fix the milestone frontmatter (id, title, status) or recreate it with lite_milestone_create.",
            DiagnosticFixability::Manual,
        ));
        Milestone {
            id: stem_id.clone(),
            title: stem_id.clone(),
            status: "proposed".into(),
            waiting_reason: None,
            priority: u32::MAX,
            outcome: String::new(),
            tasks: Vec::new(),
            path: rel.clone(),
            created: String::new(),
            updated: String::new(),
            total: 0,
            done: 0,
            blocked: 0,
            progress: 0.0,
            malformed: true,
        }
    };

    let document = match Document::parse(&source) {
        Ok(document) => document,
        Err(error) => return malformed_milestone(diagnostics, format!("Cannot parse: {error}")),
    };
    let id = document.value("id").unwrap_or_default().trim().to_string();
    if id != stem_id {
        return malformed_milestone(
            diagnostics,
            format!("Frontmatter id '{id}' does not match file name '{stem_id}'"),
        );
    }
    let title = document.value("title").unwrap_or_default();
    if title.is_empty() {
        return malformed_milestone(diagnostics, "Missing title".into());
    }
    let status = document
        .value("status")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if !MILESTONE_STATUSES.contains(&status.as_str()) {
        diagnostics.push(diagnostic(
            "milestone-status-invalid",
            DiagnosticSeverity::Error,
            Some(id.clone()),
            Some(rel.clone()),
            format!(
                "Status '{status}' is not one of {}",
                MILESTONE_STATUSES.join(", ")
            ),
            "Set a valid status with lite_milestone_status.",
            DiagnosticFixability::GovernedMutation,
        ));
    }
    let priority = match document.value("priority") {
        Some(value) => match value.trim().parse::<u32>() {
            Ok(priority) => priority,
            Err(_) => {
                diagnostics.push(diagnostic(
                    "milestone-priority-invalid",
                    DiagnosticSeverity::Warning,
                    Some(id.clone()),
                    Some(rel.clone()),
                    format!("Priority '{value}' is not a whole number"),
                    "Set an integer priority (1 = first).",
                    DiagnosticFixability::Manual,
                ));
                u32::MAX
            }
        },
        None => u32::MAX,
    };
    let outcome = markdown::find_section(&document.body, "Outcome", 2)
        .map(|section| section.trim().to_string())
        .unwrap_or_default();
    let tasks = parse_tasks(&document.body);

    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for task in &tasks {
        *seen.entry(task.id.as_str()).or_default() += 1;
        if task.state == TaskState::Dropped && task.reason.is_none() {
            diagnostics.push(diagnostic(
                "task-drop-reason-missing",
                DiagnosticSeverity::Warning,
                Some(format!("{id}/{}", task.id)),
                Some(rel.clone()),
                "A dropped task needs a reason.",
                "Use lite_task_set to give the reason.",
                DiagnosticFixability::GovernedMutation,
            ));
        }
    }
    for (task_id, count) in seen {
        if count > 1 {
            diagnostics.push(diagnostic(
                "task-id-duplicate",
                DiagnosticSeverity::Error,
                Some(format!("{id}/{task_id}")),
                Some(rel.clone()),
                format!("Task id {task_id} appears {count} times"),
                "Give every task a unique T-NN id with lite_task_renumber.",
                DiagnosticFixability::Manual,
            ));
        }
    }

    let total = tasks
        .iter()
        .filter(|t| t.state != TaskState::Dropped)
        .count();
    let done = tasks.iter().filter(|t| t.state == TaskState::Done).count();
    let blocked = tasks
        .iter()
        .filter(|t| t.state == TaskState::Blocked)
        .count();
    Milestone {
        id,
        title,
        waiting_reason: if status == "waiting" {
            document
                .value("waiting_reason")
                .filter(|r| !r.trim().is_empty())
        } else {
            None
        },
        status,
        priority,
        outcome,
        tasks,
        path: rel,
        created: document.value("created").unwrap_or_default(),
        updated: document.value("updated").unwrap_or_default(),
        total,
        done,
        blocked,
        progress: if total == 0 {
            0.0
        } else {
            done as f64 / total as f64
        },
        malformed: false,
    }
}

/// Read every milestone. Never fails: malformed files become diagnostics.
pub fn read_roadmap(root: &Path) -> Roadmap {
    let mut diagnostics = Vec::new();
    let mut milestones: Vec<Milestone> = milestone_files(root)
        .iter()
        .map(|path| parse_milestone(root, path, &mut diagnostics))
        .collect();
    milestones.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(&b.id)));

    // Two files can give one milestone number, for example `M-7.md` and
    // `M-07.md` after a merge from a second checkout (#92).
    let mut numbers: BTreeMap<u32, Vec<&Milestone>> = BTreeMap::new();
    for milestone in &milestones {
        if let Some(number) = parse_milestone_id(&milestone.id) {
            numbers.entry(number).or_default().push(milestone);
        }
    }
    for (number, list) in numbers {
        if list.len() > 1 {
            diagnostics.push(diagnostic(
                "milestone-id-duplicate",
                DiagnosticSeverity::Error,
                Some(format_milestone_id(number)),
                Some(
                    list.iter()
                        .map(|m| m.path.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                format!(
                    "{} files give milestone {}",
                    list.len(),
                    format_milestone_id(number)
                ),
                "Keep one file for each milestone number. Give the other milestone a new id by hand, and update its frontmatter id.",
                DiagnosticFixability::Manual,
            ));
        }
    }

    let title = fs::read_to_string(root.join(ROADMAP_PATH))
        .ok()
        .and_then(|source| Document::parse(&source).ok())
        .and_then(|document| document.value("title"))
        .unwrap_or_else(|| "Roadmap".into());

    Roadmap {
        title,
        milestones,
        diagnostics,
    }
}

fn project_name(root: &Path) -> String {
    let fallback = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".into());
    let Ok(source) = fs::read_to_string(root.join(PROJECT_PATH)) else {
        return fallback;
    };
    if let Ok(document) = Document::parse(&source) {
        if let Some(title) = document.value("title").filter(|t| !t.trim().is_empty()) {
            return title.trim().to_string();
        }
        if let Some(heading) = document
            .body
            .lines()
            .find_map(|line| line.trim().strip_prefix("# "))
        {
            return heading.trim().to_string();
        }
    } else if let Some(heading) = source
        .lines()
        .find_map(|line| line.trim().strip_prefix("# "))
    {
        return heading.trim().to_string();
    }
    fallback
}

/// Parse `LOG.md`. Returns newest first, at most `limit` entries.
pub fn log_read(root: &Path, limit: Option<usize>) -> Vec<LogEntry> {
    let limit = limit.unwrap_or(LOG_DEFAULT_LIMIT);
    let Ok(source) = fs::read_to_string(root.join(LOG_PATH)) else {
        return Vec::new();
    };
    let mut entries = log_entries(&source);
    entries.reverse();
    entries.truncate(limit);
    entries
}

/// The `kind` of a line that corrects the text of an earlier line.
pub const LOG_CORRECTION_KIND: &str = "correction";

/// What a correction line points to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum CorrectionTarget {
    /// `#<seq>`: the number of the line. Written before 1.4.0. A merge can
    /// change the numbers.
    Seq(u32),
    /// `#<timestamp>~<by>~<target>~<kind>`: stable over a merge (#94).
    Key(String),
}

/// The separator of the parts of a correction key.
const KEY_SEPARATOR: char = '~';

/// Encode one part of a log key, so a space, `~`, `%` or `|` cannot cut it.
fn key_part(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('~', "%7E")
        .replace('|', "%7C")
}

/// The stable key of a log line (#94): the time, the actor, the target, the
/// kind and a short hash of the first text. The hash separates two lines of
/// one minute with the same actor, target and kind.
fn log_key(entry: &LogEntry) -> String {
    use sha2::{Digest, Sha256};
    let text = entry.original.as_deref().unwrap_or(&entry.message);
    let digest = Sha256::digest(text.as_bytes());
    format!(
        "{}{KEY_SEPARATOR}{}{KEY_SEPARATOR}{}{KEY_SEPARATOR}{}{KEY_SEPARATOR}{:02x}{:02x}{:02x}{:02x}",
        key_part(&entry.timestamp),
        key_part(&entry.by),
        key_part(entry.target.as_deref().unwrap_or("-")),
        key_part(&entry.kind),
        digest[0],
        digest[1],
        digest[2],
        digest[3]
    )
}

/// A key with four parts and no hash. No release wrote it, but a reader
/// accepts it.
fn log_key_short(entry: &LogEntry) -> String {
    log_key(entry)
        .rsplit_once(KEY_SEPARATOR)
        .map(|(head, _)| head.to_string())
        .unwrap_or_default()
}

/// Read a correction message: `#<seq> <text>` or `#<key> <text>`.
fn parse_correction(message: &str) -> Option<(CorrectionTarget, &str)> {
    let rest = message.strip_prefix('#')?;
    let (head, text) = rest.split_once(' ').unwrap_or((rest, ""));
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(seq) = head.parse::<u32>().ok().filter(|seq| *seq > 0) {
        return Some((CorrectionTarget::Seq(seq), text));
    }
    matches!(head.matches(KEY_SEPARATOR).count(), 3 | 4)
        .then(|| (CorrectionTarget::Key(head.to_string()), text))
}

/// Every line of LOG.md, oldest first, with its number. A correction line
/// does not show as an entry: it replaces the message of the line it corrects.
fn log_entries(source: &str) -> Vec<LogEntry> {
    log_entries_with_problems(source).0
}

/// As [`log_entries`], and the correction keys that match no line or more
/// than one line. Such a correction does not apply.
fn log_entries_with_problems(source: &str) -> (Vec<LogEntry>, Vec<String>) {
    let mut entries: Vec<LogEntry> = Vec::new();
    let mut corrections: Vec<(CorrectionTarget, String)> = Vec::new();
    for (index, mut entry) in source.lines().filter_map(parse_log_line).enumerate() {
        entry.seq = index as u32 + 1;
        if entry.kind == LOG_CORRECTION_KIND {
            if let Some((target, text)) = parse_correction(&entry.message) {
                corrections.push((target, text.to_string()));
                continue;
            }
        }
        entries.push(entry);
    }
    let mut problems = Vec::new();
    for (target, text) in corrections {
        let index = match &target {
            CorrectionTarget::Seq(seq) => entries.iter().position(|entry| entry.seq == *seq),
            CorrectionTarget::Key(key) => {
                let short = key.matches(KEY_SEPARATOR).count() == 3;
                let found: Vec<usize> = entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| {
                        if short {
                            log_key_short(entry) == *key
                        } else {
                            entry.key == *key
                        }
                    })
                    .map(|(index, _)| index)
                    .collect();
                if found.len() == 1 {
                    Some(found[0])
                } else {
                    problems.push(key.clone());
                    None
                }
            }
        };
        if let Some(entry) = index.and_then(|index| entries.get_mut(index)) {
            let first = std::mem::replace(&mut entry.message, text);
            entry.original.get_or_insert(first);
        }
    }
    (entries, problems)
}

/// The correction keys in LOG.md that match no line or more than one line
/// (#94). The digest shows them as diagnostics.
pub fn log_correction_problems(root: &Path) -> Vec<String> {
    fs::read_to_string(root.join(LOG_PATH))
        .map(|source| log_entries_with_problems(&source).1)
        .unwrap_or_default()
}

fn parse_log_line(line: &str) -> Option<LogEntry> {
    let line = line.trim();
    if !line.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let parts: Vec<&str> = line.split(" | ").map(str::trim).collect();
    if parts.len() < 5 {
        return None;
    }
    let by = parts[1].strip_prefix("by:").unwrap_or(parts[1]).to_string();
    let target = match parts[2] {
        "-" | "" => None,
        value => Some(value.to_string()),
    };
    let mut entry = LogEntry {
        timestamp: parts[0].to_string(),
        by,
        target,
        kind: parts[3].to_string(),
        message: parts[4..].join(" | "),
        key: String::new(),
        seq: 0,
        original: None,
    };
    entry.key = log_key(&entry);
    Some(entry)
}

pub fn note_read(root: &Path) -> Option<Note> {
    let source = fs::read_to_string(root.join(NOTE_PATH)).ok()?;
    let note = match Document::parse(&source) {
        Ok(document) => Note {
            text: document.body.trim().to_string(),
            by: document.value("by"),
            updated: document.value("updated"),
        },
        Err(_) => Note {
            text: source.trim().to_string(),
            by: None,
            updated: None,
        },
    };
    if note.text.is_empty() {
        None
    } else {
        Some(note)
    }
}

/// Everything an agent needs to orient itself, in one read.
pub fn build_digest(root: &Path) -> ProjectDigest {
    let profile = crate::profile::read_profile(root);
    let roadmap = read_roadmap(root);
    let mut diagnostics = crate::diagnostics::build_diagnostics(root);
    diagnostics.dedup_by(|a, b| a.id == b.id);

    let active_milestones: Vec<Milestone> = roadmap
        .milestones
        .iter()
        .filter(|milestone| milestone.status == "active")
        .cloned()
        .collect();
    let review_milestones: Vec<Milestone> = roadmap
        .milestones
        .iter()
        .filter(|milestone| milestone.status == "review")
        .cloned()
        .collect();
    let active_milestone = active_milestones.first().cloned();
    let next_milestone = roadmap
        .milestones
        .iter()
        .find(|m| m.status == "approved")
        .or_else(|| roadmap.milestones.iter().find(|m| m.status == "proposed"))
        .map(MilestoneSummary::from);

    let mut open_tasks = Vec::new();
    let mut blocked_tasks = Vec::new();
    let mut dropped_tasks = Vec::new();
    let mut total_tasks = 0;
    let mut done_tasks = 0;
    for milestone in &roadmap.milestones {
        let counted = milestone.status != "dropped";
        if counted {
            total_tasks += milestone.total;
            done_tasks += milestone.done;
        }
        for task in &milestone.tasks {
            let list = match task.state {
                TaskState::Open if milestone.status == "active" => &mut open_tasks,
                TaskState::Blocked if counted => &mut blocked_tasks,
                TaskState::Dropped => &mut dropped_tasks,
                _ => continue,
            };
            list.push(TaskRef {
                milestone_id: milestone.id.clone(),
                task_id: task.id.clone(),
                title: task.title.clone(),
                state: task.state,
                reason: task.reason.clone(),
                waits_for: task.waits_for.clone(),
            });
        }
    }

    ProjectDigest {
        project: project_name(root),
        kit_version: fs::read_to_string(root.join(KIT_DIR).join("VERSION"))
            .map(|v| v.trim().to_string())
            .unwrap_or_default(),
        profile_files: crate::profile::profile_files(&profile),
        profile: profile.profile,
        engine: profile.engine,
        focus: profile.focus,
        milestones: roadmap
            .milestones
            .iter()
            .map(MilestoneSummary::from)
            .collect(),
        active_milestone,
        active_milestones,
        review_milestones,
        next_milestone,
        open_tasks,
        blocked_tasks,
        recent_log: log_read(root, None),
        note: note_read(root),
        diagnostics,
        total_tasks,
        done_tasks,
        progress: if total_tasks == 0 {
            0.0
        } else {
            done_tasks as f64 / total_tasks as f64
        },
        memory: crate::memory::memory_digest(root),
        writing_rules: crate::writing::WRITING_RULES.to_string(),
        kit_feedback_rule: crate::kit_feedback::KIT_FEEDBACK_RULE.to_string(),
        dropped_tasks,
        obsolete_references: crate::look_board::obsolete_reference_paths(root),
        state_of_the_art: crate::scenes::read_scene_marker(root),
        peering: crate::peering::peering_digest(root, None),
    }
}

// ─── Writing ──────────────────────────────────────────────────────

pub(crate) fn ensure_kit(guard: &PathGuard) -> Result<(), LiteError> {
    if !guard.root().join(KIT_DIR).is_dir() {
        return Err(LiteError::NotFound(format!(
            "{KIT_DIR} does not exist under {}",
            guard.root().display()
        )));
    }
    Ok(())
}

fn require_non_empty(name: &str, value: &str) -> Result<(), LiteError> {
    if value.trim().is_empty() {
        return Err(LiteError::Invalid(format!("{name} is required")));
    }
    Ok(())
}

fn single_line(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "/")
}

pub(crate) fn append_log_line(
    root: &Path,
    by: &str,
    target: Option<&str>,
    kind: &str,
    message: &str,
) -> Result<LogEntry, LiteError> {
    let path = root.join(LOG_PATH);
    let mut content = fs::read_to_string(&path).unwrap_or_default();
    if content.trim().is_empty() {
        content = "# Log\n\nOne line per action. Format: `timestamp | by:<who> | <target or -> | <kind> | <message>`.\n\n".into();
    }
    if !content.ends_with('\n') {
        content.push('\n');
    }
    let by = crate::machine::with_machine(root, by);
    let mut entry = LogEntry {
        timestamp: now_minute(),
        by: single_line(&by),
        target: target.map(single_line).filter(|t| !t.is_empty()),
        kind: single_line(kind),
        message: single_line(message),
        key: String::new(),
        seq: content.lines().filter_map(parse_log_line).count() as u32 + 1,
        original: None,
    };
    entry.key = log_key(&entry);
    content.push_str(&format!(
        "{} | by:{} | {} | {} | {}\n",
        entry.timestamp,
        entry.by,
        entry.target.as_deref().unwrap_or("-"),
        entry.kind,
        entry.message
    ));
    atomic_write(&path, &content)?;
    Ok(entry)
}

/// Append one free log line.
pub fn log_append(
    root: impl AsRef<Path>,
    by: &str,
    target: Option<&str>,
    kind: &str,
    message: &str,
) -> Result<LogEntry, LiteError> {
    require_non_empty("by", by)?;
    require_non_empty("message", message)?;
    let kind = if kind.trim().is_empty() { "note" } else { kind };
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    append_log_line(guard.root(), by, target, kind, message)
}

/// The commit hashes in a log message: words of 7 to 40 lower-case hex
/// characters with at least one digit.
fn commit_hashes(message: &str) -> Vec<&str> {
    message
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| {
            (7..=40).contains(&word.len())
                && word.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
                && word.chars().any(|c| c.is_ascii_digit())
        })
        .collect()
}

/// The error for a line number in place of a key. It names the line that has
/// this number now, so that the caller can examine it and use its key.
fn number_is_not_a_key(source: &str, number: &str) -> LiteError {
    let line = number.parse::<u32>().ok().and_then(|seq| {
        log_entries(source)
            .into_iter()
            .find(|entry| entry.seq == seq)
    });
    let hint = match line {
        Some(line) => format!(
            "Line {number} is now \"{}\". If this is the correct line, use its key: {}",
            line.message, line.key
        ),
        None => format!("No entry has the number {number}. Get the key from lite_log_read"),
    };
    LiteError::Invalid(format!(
        "corrects takes the key of the line, not its number, because a merge changes the numbers. Nothing was written. {hint}"
    ))
}

/// Correct the text of the log line with the stable `key` (#94). LOG.md stays
/// append-only: the tool appends a `correction` line, and `log_read` shows the
/// new text in place of the old one. Returns the corrected entry.
///
/// A line number writes nothing: a merge can give the number to a different
/// line (#109). The error then gives the key and the text of that line.
pub fn log_correct(
    root: impl AsRef<Path>,
    by: &str,
    key: &str,
    message: &str,
) -> Result<LogEntry, LiteError> {
    require_non_empty("by", by)?;
    require_non_empty("corrects", key)?;
    require_non_empty("message", message)?;
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();
    let path = root.join(LOG_PATH);
    let source = fs::read_to_string(&path).unwrap_or_default();
    let key = key.trim();
    let key = key.strip_prefix('#').unwrap_or(key);
    if !key.is_empty() && key.chars().all(|c| c.is_ascii_digit()) {
        return Err(number_is_not_a_key(&source, key));
    }
    let mut found = source
        .lines()
        .filter_map(parse_log_line)
        .filter(|entry| entry.key == key);
    let line = found.next().ok_or_else(|| {
        LiteError::NotFound(format!(
            "log line with the key {key}; get the key from lite_log_read"
        ))
    })?;
    if found.next().is_some() {
        return Err(LiteError::Invalid(format!(
            "two log lines have the key {key}; they are equal, so neither can be corrected"
        )));
    }
    if line.kind == LOG_CORRECTION_KIND {
        if let Some((target, _)) = parse_correction(&line.message) {
            let original = match target {
                CorrectionTarget::Seq(seq) => log_entries(&source)
                    .into_iter()
                    .find(|entry| entry.seq == seq)
                    .map(|entry| entry.key)
                    .unwrap_or_else(|| format!("#{seq}")),
                CorrectionTarget::Key(key) => key,
            };
            return Err(LiteError::Invalid(format!(
                "{key} is a correction; correct the first line instead: {original}"
            )));
        }
    }
    let message = single_line(message);
    if line.kind == "commit" {
        if let Some(hash) = commit_hashes(&line.message)
            .into_iter()
            .find(|hash| !message.contains(hash))
        {
            return Err(LiteError::Invalid(format!(
                "the correction of a commit line must keep the commit hash {hash}"
            )));
        }
    }
    append_log_line(
        root,
        by,
        line.target.as_deref(),
        LOG_CORRECTION_KIND,
        &format!("#{key} {message}"),
    )?;
    let corrected = log_entries(&fs::read_to_string(&path)?)
        .into_iter()
        .find(|entry| entry.key == key)
        .ok_or_else(|| LiteError::NotFound(format!("log line {key} after write")))?;
    if corrected.message != message {
        return Err(LiteError::Invalid(format!(
            "the correction of log line {key} was written, but it does not apply"
        )));
    }
    Ok(corrected)
}

/// Explicit successful note mutation result; errors never imply a clear.
#[derive(Debug, Clone, Serialize)]
pub struct NoteSetOutcome {
    pub note: Option<Note>,
    pub cleared: bool,
}

/// Replace the agent note shown in Pulse. Empty text clears it.
pub fn note_set(root: impl AsRef<Path>, text: &str, by: &str) -> Result<NoteSetOutcome, LiteError> {
    require_non_empty("by", by)?;
    if text.chars().count() > NOTE_MAX_CHARS {
        return Err(LiteError::Invalid(format!(
            "note is longer than {NOTE_MAX_CHARS} characters"
        )));
    }
    if !text.is_empty() && text.trim().is_empty() {
        return Err(LiteError::Invalid(
            "text must contain a note; use an explicit empty string to clear it".into(),
        ));
    }
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let path = guard.root().join(NOTE_PATH);
    let text = text.trim();
    let content = format!(
        "---\nupdated: {}\nby: {}\n---\n{}\n",
        today(),
        yaml_scalar(&single_line(by)),
        text
    );
    // Parse and validate the complete candidate before replacing the prior hand-off.
    let candidate = Document::parse(&content)?;
    if candidate.body.trim() != text {
        return Err(LiteError::Invalid(
            "text did not round-trip in the candidate note".into(),
        ));
    }
    let outcome = NoteSetOutcome {
        note: (!text.is_empty()).then(|| Note {
            text: text.to_string(),
            by: candidate.value("by"),
            updated: candidate.value("updated"),
        }),
        cleared: text.is_empty(),
    };
    atomic_write(&path, &content)?;
    Ok(outcome)
}

fn render_milestone_file(
    id: &str,
    title: &str,
    status: &str,
    priority: u32,
    outcome: &str,
    tasks: &[Task],
    created: &str,
) -> String {
    let mut body = format!(
        "# {id} — {title}\n\n## Outcome\n\n{}\n\n## Tasks\n\n",
        outcome.trim()
    );
    for task in tasks {
        body.push_str(&render_task_line(task));
        body.push('\n');
    }
    if tasks.is_empty() {
        body.push_str("- [ ] T-01 Replace this task\n");
    }
    body.push_str("\n## Notes\n\n");
    format!(
        "---\nid: {id}\ntitle: {}\nstatus: {status}\npriority: {priority}\ncreated: {created}\nupdated: {}\n---\n{body}",
        yaml_scalar(title),
        today()
    )
}

// Retain failed writes for inspection. Errors always identify the on-disk file.
fn validate_milestone(root: &Path, path: &Path) -> Result<Milestone, LiteError> {
    let mut diagnostics = Vec::new();
    let milestone = parse_milestone(root, path, &mut diagnostics);
    if milestone.malformed {
        return Err(LiteError::Invalid(format!(
            "{}: {} (file retained for inspection)",
            path.display(),
            diagnostics
                .iter()
                .map(|d| d.message.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }
    Ok(milestone)
}

// Validate before logging success or regenerating the roadmap.
fn write_milestone(root: &Path, path: &Path, content: &str) -> Result<Milestone, LiteError> {
    atomic_write(path, content)?;
    validate_milestone(root, path)
}

/// Create a `proposed` milestone with its task list.
pub fn milestone_create(
    root: impl AsRef<Path>,
    input: MilestoneCreate,
) -> Result<Milestone, LiteError> {
    require_non_empty("title", &input.title)?;
    require_non_empty("by", &input.by)?;
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();

    let existing = read_roadmap(root);
    let next = existing
        .milestones
        .iter()
        .filter_map(|m| parse_milestone_id(&m.id))
        .max()
        .unwrap_or(0)
        .max(crate::peering::known_max_ids(root).milestone)
        + 1;
    let id = format_milestone_id(next);
    let priority = input.priority.unwrap_or_else(|| {
        existing
            .milestones
            .iter()
            .map(|m| m.priority)
            .filter(|p| *p != u32::MAX)
            .max()
            .unwrap_or(0)
            + 1
    });
    let tasks: Vec<Task> = input
        .tasks
        .iter()
        .map(|t| single_line(t))
        .filter(|t| !t.is_empty())
        .enumerate()
        .map(|(index, title)| {
            let (kind, title) = parse_task_kind(&title);
            Task {
                id: format_task_id(index as u32 + 1),
                title,
                kind,
                state: TaskState::Open,
                reason: None,
                line: 0,
                waits_for: Vec::new(),
            }
        })
        .collect();
    if tasks.is_empty() {
        return Err(LiteError::Invalid(
            "a milestone needs at least one task".into(),
        ));
    }

    let dir = root.join(MILESTONES_DIR);
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{id}.md"));
    let content = render_milestone_file(
        &id,
        &input.title,
        "proposed",
        priority,
        &input.outcome,
        &tasks,
        &today(),
    );
    write_milestone(root, &path, &content)?;
    append_log_line(
        root,
        &input.by,
        Some(&id),
        "milestone",
        &format!(
            "created '{}' with {} tasks (proposed)",
            single_line(&input.title),
            tasks.len()
        ),
    )?;
    render_roadmap_index(root)?;

    validate_milestone(root, &path)
}

fn load_milestone_document(root: &Path, id: &str) -> Result<(PathBuf, Document), LiteError> {
    let number = parse_milestone_id(id)
        .ok_or_else(|| LiteError::Invalid(format!("'{id}' is not a milestone id (M-NN)")))?;
    let candidates = [format_milestone_id(number), format!("M-{number}")];
    for candidate in candidates {
        let path = root.join(MILESTONES_DIR).join(format!("{candidate}.md"));
        if path.is_file() {
            validate_milestone(root, &path)?;
            let source = fs::read_to_string(&path)?;
            return Ok((path, Document::parse(&source)?));
        }
    }
    Err(LiteError::NotFound(format!("milestone {id}")))
}

/// Move a milestone between statuses without review notes.
pub fn milestone_set_status(
    root: impl AsRef<Path>,
    id: &str,
    status: &str,
    by: &str,
    reason: Option<&str>,
) -> Result<Milestone, LiteError> {
    milestone_set_status_with_notes(root, id, status, by, reason, &[])
}

/// Move a milestone between statuses. Each review note becomes a new task when
/// the operator requests changes.
pub fn milestone_set_status_with_notes(
    root: impl AsRef<Path>,
    id: &str,
    status: &str,
    by: &str,
    reason: Option<&str>,
    notes: &[String],
) -> Result<Milestone, LiteError> {
    require_non_empty("by", by)?;
    let status = status.trim().to_lowercase();
    if !MILESTONE_STATUSES.contains(&status.as_str()) {
        return Err(LiteError::Invalid(format!(
            "status must be one of {}",
            MILESTONE_STATUSES.join(", ")
        )));
    }
    if notes.iter().any(|note| note.trim().is_empty()) {
        return Err(LiteError::Invalid("review notes must contain text".into()));
    }
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();

    let (path, mut document) = load_milestone_document(root, id)?;
    let current = document
        .value("status")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if current == status {
        return validate_milestone(root, &path);
    }
    if !ALLOWED_TRANSITIONS.contains(&(current.as_str(), status.as_str())) {
        return Err(LiteError::Illegal {
            from: current,
            to: status,
        });
    }
    if (OPERATOR_ONLY_TARGETS.contains(&status.as_str())
        || matches!(
            (current.as_str(), status.as_str()),
            ("review", "done") | ("review", "active")
        ))
        && by.trim() != "operator"
    {
        return Err(LiteError::Authority(format!(
            "only the operator can set a milestone from '{current}' to '{status}' (by='{by}')"
        )));
    }
    let reason = reason.map(single_line).filter(|r| !r.is_empty());
    if status == "waiting" && reason.is_none() {
        return Err(LiteError::Invalid(
            "a waiting milestone needs a reason".into(),
        ));
    }
    let tasks = parse_tasks(&document.body);
    if current == "active" && status == "review" {
        if by.trim() != "lead" {
            return Err(LiteError::Authority(
                "only the lead can request a milestone review".into(),
            ));
        }
        if tasks
            .iter()
            .any(|task| matches!(task.state, TaskState::Open | TaskState::Blocked))
        {
            return Err(LiteError::Invalid(
                "all tasks must be done or dropped before review".into(),
            ));
        }
    }
    let gamedev = crate::profile::read_profile(root).profile == "gamedev";
    if current == "active"
        && status == "done"
        && gamedev
        && tasks.iter().any(|task| task.kind.is_some())
    {
        return Err(LiteError::Invalid(
            "a gamedev milestone with sensory tasks needs operator review".into(),
        ));
    }
    let approved_captures = if current == "review" && status == "done" && gamedev {
        crate::look_review::approve_captures(root, id)?
    } else {
        Vec::new()
    };
    let milestone_id = document.value("id").unwrap_or_else(|| id.to_string());
    let mut review_tasks = Vec::new();
    if current == "review" && status == "active" {
        for note in notes {
            let next = parse_tasks(&document.body)
                .iter()
                .filter_map(|task| parse_task_id(&task.id))
                .max()
                .unwrap_or(0)
                .max(crate::peering::known_max_ids(root).task_max(&milestone_id))
                + 1;
            let task = Task {
                id: format_task_id(next),
                title: single_line(note),
                kind: None,
                state: TaskState::Open,
                reason: None,
                line: 0,
                waits_for: Vec::new(),
            };
            let line = render_task_line(&task);
            let mut lines: Vec<String> = document.body.lines().map(str::to_string).collect();
            match parse_tasks(&document.body).last() {
                Some(last) => lines.insert(last.line + 1, line),
                None => {
                    let heading = lines
                        .iter()
                        .position(|line| line.trim().eq_ignore_ascii_case("## Tasks"));
                    match heading {
                        Some(index) => lines.insert(index + 1, line),
                        None => {
                            lines.push(String::new());
                            lines.push("## Tasks".into());
                            lines.push(String::new());
                            lines.push(line);
                        }
                    }
                }
            }
            document.body = lines.join(document.newline) + document.newline;
            review_tasks.push(task);
        }
    }
    if status == "waiting" {
        document.set("waiting_reason", reason.as_deref().unwrap());
    } else if current == "waiting" {
        document.set("waiting_reason", "");
    }
    document.set("status", &status);
    document.set("updated", &today());
    write_milestone(root, &path, &document.render())?;
    let message = match reason.as_deref() {
        Some(reason) => format!("{current} -> {status}: {reason}"),
        None => format!("{current} -> {status}"),
    };
    append_log_line(root, by, Some(&milestone_id), "status", &message)?;
    for task in &review_tasks {
        append_log_line(
            root,
            by,
            Some(&format!("{milestone_id}/{}", task.id)),
            "task",
            &format!("added from operator review: '{}'", task.title),
        )?;
    }
    for capture in &approved_captures {
        append_log_line(
            root,
            by,
            Some(&milestone_id),
            "look-review",
            &format!("approved capture: {capture}"),
        )?;
    }
    render_roadmap_index(root)?;

    validate_milestone(root, &path)
}

/// Rewrite priorities so `ids` come first in the given order (1, 2, 3, ...).
/// Milestones not listed keep their relative order after the listed ones.
pub fn milestones_reorder(
    root: impl AsRef<Path>,
    ids: &[String],
    by: &str,
) -> Result<Vec<MilestoneSummary>, LiteError> {
    require_non_empty("by", by)?;
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();

    let roadmap = read_roadmap(root);
    let mut ordered: Vec<String> = Vec::new();
    for id in ids {
        let number = parse_milestone_id(id)
            .ok_or_else(|| LiteError::Invalid(format!("'{id}' is not a milestone id")))?;
        let canonical = roadmap
            .milestones
            .iter()
            .find(|m| parse_milestone_id(&m.id) == Some(number))
            .map(|m| m.id.clone())
            .ok_or_else(|| LiteError::NotFound(format!("milestone {id}")))?;
        if !ordered.contains(&canonical) {
            ordered.push(canonical);
        }
    }
    for milestone in &roadmap.milestones {
        if !ordered.contains(&milestone.id) {
            ordered.push(milestone.id.clone());
        }
    }
    for (index, id) in ordered.iter().enumerate() {
        let (path, mut document) = load_milestone_document(root, id)?;
        let priority = (index + 1).to_string();
        if document.value("priority").as_deref() != Some(priority.as_str()) {
            document.set("priority", &priority);
            document.set("updated", &today());
            write_milestone(root, &path, &document.render())?;
        }
    }
    append_log_line(
        root,
        by,
        None,
        "reorder",
        &format!("priorities: {}", ordered.join(" > ")),
    )?;
    render_roadmap_index(root)?;
    Ok(read_roadmap(root)
        .milestones
        .iter()
        .map(MilestoneSummary::from)
        .collect())
}

/// Append a task to a milestone. Returns the new task.
pub fn task_add(
    root: impl AsRef<Path>,
    milestone_id: &str,
    title: &str,
    by: &str,
) -> Result<Task, LiteError> {
    task_add_with_kind(root, milestone_id, title, None, by)
}

/// Append a task with an optional sensory-review kind.
pub fn task_add_with_kind(
    root: impl AsRef<Path>,
    milestone_id: &str,
    title: &str,
    kind: Option<TaskKind>,
    by: &str,
) -> Result<Task, LiteError> {
    require_non_empty("title", title)?;
    require_non_empty("by", by)?;
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();

    let (path, mut document) = load_milestone_document(root, milestone_id)?;
    let milestone_id = document
        .value("id")
        .unwrap_or_else(|| milestone_id.to_string());
    let tasks = parse_tasks(&document.body);
    let next = tasks
        .iter()
        .filter_map(|t| parse_task_id(&t.id))
        .max()
        .unwrap_or(0)
        .max(crate::peering::known_max_ids(root).task_max(&milestone_id))
        + 1;
    let task = Task {
        id: format_task_id(next),
        title: single_line(title),
        state: TaskState::Open,
        kind,
        reason: None,
        line: 0,
        waits_for: Vec::new(),
    };
    let line = render_task_line(&task);
    let mut lines: Vec<String> = document.body.lines().map(str::to_string).collect();
    match tasks.last() {
        Some(last) => lines.insert(last.line + 1, line),
        None => {
            // Insert after the `## Tasks` heading, or append a new section.
            let heading = lines
                .iter()
                .position(|l| l.trim().eq_ignore_ascii_case("## Tasks"));
            match heading {
                Some(index) => {
                    let mut insert_at = index + 1;
                    while insert_at < lines.len() && lines[insert_at].trim().is_empty() {
                        insert_at += 1;
                    }
                    lines.insert(insert_at, line);
                }
                None => {
                    lines.push(String::new());
                    lines.push("## Tasks".into());
                    lines.push(String::new());
                    lines.push(line);
                }
            }
        }
    }
    document.body = lines.join(document.newline) + document.newline;
    document.set("updated", &today());
    write_milestone(root, &path, &document.render())?;
    append_log_line(
        root,
        by,
        Some(&format!("{milestone_id}/{}", task.id)),
        "task",
        &format!("added '{}'", task.title),
    )?;
    render_roadmap_index(root)?;

    let milestone = validate_milestone(root, &path)?;
    milestone
        .tasks
        .into_iter()
        .find(|t| t.id == task.id)
        .ok_or_else(|| LiteError::NotFound(format!("task {} after write", task.id)))
}

/// Transfer unfinished work, retaining a durable link for safe retries.
pub fn task_move(
    root: impl AsRef<Path>,
    source_id: &str,
    task_id: &str,
    destination_id: &str,
    by: &str,
) -> Result<Task, LiteError> {
    require_non_empty("by", by)?;
    let number = parse_task_id(task_id)
        .ok_or_else(|| LiteError::Invalid(format!("'{task_id}' is not a task id (T-NN)")))?;
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();
    let (source_path, mut source) = load_milestone_document(root, source_id)?;
    let (dest_path, mut dest) = load_milestone_document(root, destination_id)?;
    if source_path == dest_path {
        return Err(LiteError::Invalid(
            "source and destination must differ".into(),
        ));
    }
    for doc in [&source, &dest] {
        let status = doc
            .value("status")
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        if !["proposed", "approved", "active", "waiting"].contains(&status.as_str()) {
            return Err(LiteError::Invalid(format!(
                "cannot move tasks with milestone status {status}"
            )));
        }
    }
    let src_id = source.value("id").unwrap_or_else(|| source_id.to_string());
    let dst_id = dest
        .value("id")
        .unwrap_or_else(|| destination_id.to_string());
    let source_task = parse_tasks(&source.body)
        .into_iter()
        .find(|t| parse_task_id(&t.id) == Some(number))
        .ok_or_else(|| LiteError::NotFound(format!("task {task_id} in {src_id}")))?;
    let source_ref = format!("{src_id}/{}", source_task.id);
    let marker = format!("<!-- moved from {source_ref} -->");
    // A prior destination write can succeed before the source write fails. A
    // retry must finish that transfer, rather than allocate in another milestone.
    for path in milestone_files(root) {
        if path != dest_path && path != source_path {
            let content = fs::read_to_string(&path)?;
            if content.lines().any(|line| line.trim() == marker) {
                return Err(LiteError::Invalid(format!(
                    "{source_ref} already moved or moving to {}; retry that destination",
                    path.display()
                )));
            }
        }
    }
    let dest_tasks = parse_tasks(&dest.body);
    let dest_lines: Vec<&str> = dest.body.lines().collect();
    let existing = dest_tasks
        .iter()
        .find(|t| {
            t.line
                .checked_sub(1)
                .and_then(|i| dest_lines.get(i))
                .map(|s| s.trim())
                == Some(marker.as_str())
        })
        .cloned();
    let task = if let Some(task) = existing {
        task
    } else {
        if !matches!(source_task.state, TaskState::Open | TaskState::Blocked) {
            return Err(LiteError::Invalid(
                "only open or blocked tasks can be moved".into(),
            ));
        }
        if source_task.state == TaskState::Blocked && source_task.reason.is_none() {
            return Err(LiteError::Invalid(
                "blocked task needs a reason before moving".into(),
            ));
        }
        let next = dest_tasks
            .iter()
            .filter_map(|t| parse_task_id(&t.id))
            .max()
            .unwrap_or(0)
            .max(crate::peering::known_max_ids(root).task_max(&dst_id))
            + 1;
        let task = Task {
            id: format_task_id(next),
            title: source_task.title.clone(),
            kind: source_task.kind,
            state: source_task.state,
            reason: source_task.reason.clone(),
            line: 0,
            waits_for: source_task.waits_for.clone(),
        };
        let mut lines: Vec<String> = dest.body.lines().map(str::to_string).collect();
        let at = if let Some(last) = dest_tasks.last() {
            last.line + 1
        } else if let Some(h) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case("## Tasks"))
        {
            h + 1
        } else {
            lines.push(String::new());
            lines.push("## Tasks".into());
            lines.len()
        };
        lines.insert(at, marker);
        lines.insert(at + 1, render_task_line(&task));
        dest.body = lines.join("\n") + "\n";
        dest.set("updated", &today());
        write_milestone(root, &dest_path, &dest.render())?;
        task
    };
    let dest_ref = format!("{dst_id}/{}", task.id);
    let reason = format!("moved to {dest_ref}");
    if source_task.state != TaskState::Dropped
        || source_task.reason.as_deref() != Some(reason.as_str())
    {
        if !matches!(source_task.state, TaskState::Open | TaskState::Blocked) {
            return Err(LiteError::Invalid(
                "source task changed since move began".into(),
            ));
        }
        let mut lines: Vec<String> = source.body.lines().map(str::to_string).collect();
        lines[source_task.line] = render_task_line(&Task {
            state: TaskState::Dropped,
            reason: Some(reason),
            ..source_task
        });
        source.body = lines.join("\n") + "\n";
        source.set("updated", &today());
        write_milestone(root, &source_path, &source.render())?;
    }
    let message = format!("moved {source_ref} to {dest_ref}");
    let logged = fs::read_to_string(root.join(LOG_PATH))
        .unwrap_or_default()
        .lines()
        .filter_map(parse_log_line)
        .any(|e| {
            e.kind == "task"
                && e.target.as_deref() == Some(source_ref.as_str())
                && e.message == message
        });
    if !logged {
        append_log_line(root, by, Some(&source_ref), "task", &message)?;
    }
    render_roadmap_index(root)?;
    Ok(task)
}

/// Set a task state. Give a reason for a blocked or dropped task.
pub fn task_set(
    root: impl AsRef<Path>,
    milestone_id: &str,
    task_id: &str,
    state: TaskState,
    reason: Option<&str>,
    by: &str,
) -> Result<Task, LiteError> {
    task_set_with_review(root, milestone_id, task_id, state, reason, by, None)
}

/// Set a task state and validate the review of a sensory task before writing.
pub fn task_set_with_review(
    root: impl AsRef<Path>,
    milestone_id: &str,
    task_id: &str,
    state: TaskState,
    reason: Option<&str>,
    by: &str,
    review_id: Option<&str>,
) -> Result<Task, LiteError> {
    task_set_full(
        root,
        milestone_id,
        task_id,
        state,
        reason,
        by,
        review_id,
        None,
    )
}

/// Set a task state (see [`task_set_with_review`]). For a blocked task,
/// `waits_for` gives the tasks that it waits for (#95). `None` keeps the
/// current list of a blocked task. Each task in the list must exist.
#[allow(clippy::too_many_arguments)]
pub fn task_set_full(
    root: impl AsRef<Path>,
    milestone_id: &str,
    task_id: &str,
    state: TaskState,
    reason: Option<&str>,
    by: &str,
    review_id: Option<&str>,
    waits_for: Option<&[String]>,
) -> Result<Task, LiteError> {
    require_non_empty("by", by)?;
    if waits_for.is_some_and(|list| !list.is_empty()) && state != TaskState::Blocked {
        return Err(LiteError::Invalid(
            "waits_for is only for a blocked task".into(),
        ));
    }
    let task_number = parse_task_id(task_id)
        .ok_or_else(|| LiteError::Invalid(format!("'{task_id}' is not a task id (T-NN)")))?;
    let reason = reason.map(single_line).filter(|r| !r.is_empty());
    if state.needs_reason() && reason.is_none() {
        return Err(LiteError::Invalid(format!(
            "a {} task needs a reason",
            state.as_str()
        )));
    }
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();

    let (path, mut document) = load_milestone_document(root, milestone_id)?;
    let milestone_id = document
        .value("id")
        .unwrap_or_else(|| milestone_id.to_string());
    let tasks = parse_tasks(&document.body);
    let existing = tasks
        .iter()
        .find(|t| parse_task_id(&t.id) == Some(task_number))
        .cloned()
        .ok_or_else(|| LiteError::NotFound(format!("task {task_id} in {milestone_id}")))?;
    if state == TaskState::Done && existing.kind.is_some() {
        if by != "lead" {
            return Err(LiteError::Invalid(
                "only the lead can close a look, feel or audio task".into(),
            ));
        }
        let valid = review_id
            .map(|id| crate::look_review::valid_review(root, &milestone_id, &existing.id, id))
            .unwrap_or(false);
        if !valid {
            return Err(LiteError::Invalid(format!(
                "task {} needs a valid review_id for this milestone and task",
                existing.id
            )));
        }
    }
    let own_ref = format!(
        "{}/{}",
        format_milestone_id(parse_milestone_id(&milestone_id).unwrap_or(0)),
        format_task_id(task_number)
    );
    let waits_for = match (state, waits_for) {
        (TaskState::Blocked, Some(list)) => validate_waits_for(root, list, &own_ref)?,
        (TaskState::Blocked, None) => existing.waits_for.clone(),
        _ => Vec::new(),
    };
    let updated = Task {
        state,
        reason: if state.needs_reason() {
            reason.clone()
        } else {
            None
        },
        waits_for,
        ..existing.clone()
    };
    let mut lines: Vec<String> = document.body.lines().map(str::to_string).collect();
    lines[existing.line] = render_task_line(&updated);
    document.body = lines.join(document.newline) + document.newline;
    document.set("updated", &today());
    write_milestone(root, &path, &document.render())?;
    let mut message = match (&state, reason.as_deref()) {
        (state, Some(reason)) => format!("{}: {reason}", state.as_str()),
        (state, None) => state.as_str().to_string(),
    };
    if !updated.waits_for.is_empty() {
        message.push_str(&format!(" (waits for {})", updated.waits_for.join(", ")));
    }
    if matches!(state, TaskState::Done | TaskState::Dropped) {
        // A done or dropped task needs no claim any more (#99).
        crate::peering::claims::release_target_unlocked(root, &own_ref);
    }
    append_log_line(
        root,
        by,
        Some(&format!("{milestone_id}/{}", existing.id)),
        "task",
        &format!("{message} — {}", existing.title),
    )?;
    render_roadmap_index(root)?;
    Ok(updated)
}

/// Give a new id to one task of a milestone that has a duplicate id (#92).
/// `occurrence` (from 1) selects which task with `task_id` changes; the
/// default is the last one. The new id is above all ids that this checkout,
/// `origin` and the peers know. References in `waits_for` do not change:
/// they keep the task that keeps the id.
pub fn task_renumber(
    root: impl AsRef<Path>,
    milestone_id: &str,
    task_id: &str,
    occurrence: Option<usize>,
    by: &str,
) -> Result<Task, LiteError> {
    require_non_empty("by", by)?;
    let task_number = parse_task_id(task_id)
        .ok_or_else(|| LiteError::Invalid(format!("'{task_id}' is not a task id (T-NN)")))?;
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();
    let (path, mut document) = load_milestone_document(root, milestone_id)?;
    let milestone_id = document
        .value("id")
        .unwrap_or_else(|| milestone_id.to_string());
    let tasks = parse_tasks(&document.body);
    let matches: Vec<&Task> = tasks
        .iter()
        .filter(|t| parse_task_id(&t.id) == Some(task_number))
        .collect();
    if matches.is_empty() {
        return Err(LiteError::NotFound(format!(
            "task {task_id} in {milestone_id}"
        )));
    }
    if matches.len() < 2 {
        return Err(LiteError::Invalid(format!(
            "task {task_id} in {milestone_id} has no duplicate; nothing to renumber"
        )));
    }
    let index = match occurrence {
        Some(0) => return Err(LiteError::Invalid("occurrence starts at 1".into())),
        Some(n) if n > matches.len() => {
            return Err(LiteError::Invalid(format!(
                "task {task_id} appears {} times",
                matches.len()
            )))
        }
        Some(n) => n - 1,
        None => matches.len() - 1,
    };
    let target = matches[index].clone();
    let next = tasks
        .iter()
        .filter_map(|t| parse_task_id(&t.id))
        .max()
        .unwrap_or(0)
        .max(crate::peering::known_max_ids(root).task_max(&milestone_id))
        + 1;
    let updated = Task {
        id: format_task_id(next),
        ..target.clone()
    };
    let mut lines: Vec<String> = document.body.lines().map(str::to_string).collect();
    lines[target.line] = render_task_line(&updated);
    document.body = lines.join(document.newline) + document.newline;
    document.set("updated", &today());
    write_milestone(root, &path, &document.render())?;
    append_log_line(
        root,
        by,
        Some(&format!("{milestone_id}/{}", updated.id)),
        "task",
        &format!("renumbered from {} — {}", target.id, updated.title),
    )?;
    render_roadmap_index(root)?;
    Ok(updated)
}

/// Check and normalize the dependencies of a blocked task: each one must be
/// a task of the roadmap, and not the task itself.
fn validate_waits_for(
    root: &Path,
    list: &[String],
    own_ref: &str,
) -> Result<Vec<String>, LiteError> {
    let roadmap = read_roadmap(root);
    let mut out: Vec<String> = Vec::new();
    for item in list {
        let normalized = normalize_task_ref(item)
            .ok_or_else(|| LiteError::Invalid(format!("'{item}' in waits_for is not M-NN/T-NN")))?;
        if normalized == own_ref {
            return Err(LiteError::Invalid("a task cannot wait for itself".into()));
        }
        let (milestone, task) = normalized.split_once('/').unwrap_or_default();
        let exists = roadmap.milestones.iter().any(|m| {
            parse_milestone_id(&m.id) == parse_milestone_id(milestone)
                && m.tasks
                    .iter()
                    .any(|t| parse_task_id(&t.id) == parse_task_id(task))
        });
        if !exists {
            return Err(LiteError::NotFound(format!(
                "task {normalized} in waits_for"
            )));
        }
        if !out.contains(&normalized) {
            out.push(normalized);
        }
    }
    Ok(out)
}

/// The statuses in which `milestone_update` can change the outcome and the
/// task titles. The title can change only in `proposed`.
const TEXT_EDIT_STATUSES: &[&str] = &["proposed", "approved", "active"];

/// Collapse the whitespace of a title to single spaces.
fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replace the body of the `## Outcome` section. Add the section before
/// `## Tasks` if it does not exist.
fn replace_outcome(body: &str, outcome: &str) -> String {
    if let Some(section) = markdown::find_section(body, "Outcome", 2) {
        let start = section.as_ptr() as usize - body.as_ptr() as usize;
        let rest = &body[start + section.len()..];
        let gap = if rest.is_empty() { "" } else { "\n" };
        return format!("{}\n{outcome}\n{gap}{rest}", &body[..start]);
    }
    let mut lines: Vec<String> = body.lines().map(str::to_string).collect();
    let mask = markdown::fence_mask(&body.lines().collect::<Vec<_>>());
    let tasks = lines.iter().enumerate().position(|(index, line)| {
        !mask.get(index).copied().unwrap_or(false) && line.trim().eq_ignore_ascii_case("## Tasks")
    });
    let section = [
        "## Outcome".to_string(),
        String::new(),
        outcome.to_string(),
        String::new(),
    ];
    match tasks {
        Some(index) => {
            lines.splice(index..index, section);
        }
        None => {
            lines.push(String::new());
            lines.extend(section);
        }
    }
    lines.join("\n") + "\n"
}

/// Replace the `# M-NN — title` heading. Other headings do not change.
fn replace_heading(body: &str, id: &str, title: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let mask = markdown::fence_mask(&lines);
    let prefix = format!("# {id}");
    let mut out: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    if let Some(index) = lines.iter().enumerate().position(|(index, line)| {
        !mask.get(index).copied().unwrap_or(false) && line.trim_start().starts_with(&prefix)
    }) {
        out[index] = format!("# {id} — {title}");
    }
    out.join("\n") + "\n"
}

/// Change the text of a milestone: the title (only in `proposed`), the
/// outcome and the titles of existing tasks (in `proposed`, `approved` and
/// `active`). Ids, states, reasons and the priority do not change. A
/// milestone that is `done` or `dropped` keeps its text.
pub fn milestone_update(
    root: impl AsRef<Path>,
    input: MilestoneUpdate,
) -> Result<Milestone, LiteError> {
    require_non_empty("by", &input.by)?;
    let title = input.title.as_deref().map(one_line);
    if title.as_deref() == Some("") {
        return Err(LiteError::Invalid("title must contain text".into()));
    }
    let outcome = input.outcome.as_deref().map(str::trim);
    if outcome == Some("") {
        return Err(LiteError::Invalid("outcome must contain text".into()));
    }
    let mut retitles: Vec<(u32, String)> = Vec::new();
    for retitle in &input.tasks {
        let number = parse_task_id(&retitle.task_id).ok_or_else(|| {
            LiteError::Invalid(format!("'{}' is not a task id (T-NN)", retitle.task_id))
        })?;
        let new_title = single_line(&retitle.title);
        if new_title.is_empty() {
            return Err(LiteError::Invalid(format!(
                "the title of {} must contain text",
                retitle.task_id
            )));
        }
        retitles.retain(|(seen, _)| *seen != number);
        retitles.push((number, new_title));
    }
    if title.is_none() && outcome.is_none() && retitles.is_empty() {
        return Err(LiteError::Invalid(
            "give a title, an outcome or tasks to change".into(),
        ));
    }
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();

    let (path, mut document) = load_milestone_document(root, &input.id)?;
    let milestone_id = document.value("id").unwrap_or_else(|| input.id.clone());
    let status = document
        .value("status")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if !TEXT_EDIT_STATUSES.contains(&status.as_str()) {
        return Err(LiteError::Invalid(format!(
            "{milestone_id} is {status}; its text cannot change"
        )));
    }
    if title.is_some() && status != "proposed" {
        return Err(LiteError::Invalid(format!(
            "the title of {milestone_id} can change only while it is proposed (status: {status})"
        )));
    }

    let mut changed: Vec<String> = Vec::new();
    if !retitles.is_empty() {
        let tasks = parse_tasks(&document.body);
        let mut lines: Vec<String> = document.body.lines().map(str::to_string).collect();
        for (number, new_title) in &retitles {
            let task = tasks
                .iter()
                .find(|t| parse_task_id(&t.id) == Some(*number))
                .ok_or_else(|| {
                    LiteError::NotFound(format!(
                        "task {} in {milestone_id}",
                        format_task_id(*number)
                    ))
                })?;
            lines[task.line] = render_task_line(&Task {
                title: new_title.clone(),
                ..task.clone()
            });
            changed.push(task.id.clone());
        }
        document.body = lines.join(document.newline) + document.newline;
    }
    if let Some(outcome) = outcome {
        document.body = replace_outcome(&document.body, outcome);
        changed.insert(0, "outcome".into());
    }
    if let Some(title) = &title {
        document.set("title", title);
        document.body = replace_heading(&document.body, &milestone_id, title);
        changed.insert(0, "title".into());
    }
    document.set("updated", &today());
    write_milestone(root, &path, &document.render())?;
    append_log_line(
        root,
        &input.by,
        Some(&milestone_id),
        "edit",
        &format!("changed the text of {} ({status})", changed.join(", ")),
    )?;
    render_roadmap_index(root)?;

    validate_milestone(root, &path)
}

/// Append Markdown to the Notes section of an editable milestone.
pub fn milestone_note_append(
    root: impl AsRef<Path>,
    id: &str,
    note: &str,
    by: &str,
) -> Result<Milestone, LiteError> {
    require_non_empty("by", by)?;
    let note = note.trim_end();
    if note.trim().is_empty() {
        return Err(LiteError::Invalid("note must contain text".into()));
    }
    let lines: Vec<&str> = note.lines().collect();
    let mask = markdown::fence_mask(&lines);
    let mut fence = None;
    for line in &lines {
        if let Some((marker, count, _)) = markdown::is_fence_line(line) {
            match fence {
                Some((open, size)) if marker == open && count >= size => fence = None,
                None => fence = Some((marker, count)),
                _ => {}
            }
        }
    }
    if fence.is_some() {
        return Err(LiteError::Invalid("note has an unclosed code fence".into()));
    }
    if lines
        .iter()
        .enumerate()
        .any(|(i, line)| !mask[i] && parse_task_line(line).is_some())
    {
        return Err(LiteError::Invalid(
            "note cannot contain milestone task rows".into(),
        ));
    }
    if lines.iter().enumerate().any(|(i, line)| {
        let line = line.trim_start();
        !mask[i] && (line.starts_with("# ") || line.starts_with("## "))
    }) {
        return Err(LiteError::Invalid(
            "note cannot contain a top-level or second-level heading".into(),
        ));
    }
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let root = guard.root();
    let (path, mut document) = load_milestone_document(root, id)?;
    let milestone_id = document.value("id").unwrap_or_else(|| id.to_string());
    let status = document
        .value("status")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if !TEXT_EDIT_STATUSES.contains(&status.as_str()) {
        return Err(LiteError::Invalid(format!(
            "{milestone_id} is {status}; its notes cannot change"
        )));
    }
    if let Some(section) = markdown::find_section(&document.body, "Notes", 2) {
        let start = section.as_ptr() as usize - document.body.as_ptr() as usize;
        let end = start + section.len();
        let content = section.trim_end_matches(['\r', '\n']);
        let separator = if content.trim().is_empty() {
            "\n"
        } else {
            "\n\n"
        };
        let rest = &document.body[end..];
        let suffix = if rest.is_empty() { "\n" } else { "\n\n" };
        document.body = format!(
            "{}{content}{separator}{note}{suffix}{rest}",
            &document.body[..start]
        );
    } else {
        let separator = if document.body.ends_with("\n\n") {
            ""
        } else if document.body.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        document.body = format!("{}{separator}## Notes\n\n{note}\n", document.body);
    }
    document.set("updated", &today());
    write_milestone(root, &path, &document.render())?;
    append_log_line(
        root,
        by,
        Some(&milestone_id),
        "edit",
        &format!("added a note ({status})"),
    )?;
    render_roadmap_index(root)?;
    validate_milestone(root, &path)
}

/// Regenerate `ROADMAP.md` from the milestone files.
pub fn render_roadmap_index(root: impl AsRef<Path>) -> Result<String, LiteError> {
    let root = root.as_ref();
    let out = roadmap_index_text(root);
    atomic_write(&root.join(ROADMAP_PATH), &out)?;
    Ok(out)
}

/// Write `ROADMAP.md` again from the milestone files, for example after a
/// merge kept a stale copy (#93). Returns the new text.
pub fn roadmap_regenerate(root: impl AsRef<Path>) -> Result<String, LiteError> {
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    render_roadmap_index(guard.root())
}

/// True when `ROADMAP.md` exists and is not equal to the text that the
/// milestone files give. The `updated` date does not count (#93).
pub fn roadmap_is_stale(root: &Path) -> bool {
    let Ok(current) = fs::read_to_string(root.join(ROADMAP_PATH)) else {
        return false;
    };
    let without_date = |text: &str| -> String {
        text.replace("\r\n", "\n")
            .lines()
            .filter(|line| !line.starts_with("updated:"))
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_string()
    };
    without_date(&current) != without_date(&roadmap_index_text(root))
}

/// The text of `ROADMAP.md` for the milestone files of `root`.
fn roadmap_index_text(root: &Path) -> String {
    let roadmap = read_roadmap(root);
    let mut out = format!(
        "---\ntitle: {}\nupdated: {}\ngenerated: true\n---\n# {}\n\n> Generated from `milestones/*.md` by LMBrain Lite. Edit the milestone files or use the `lite_*` MCP tools; do not edit this file by hand.\n\n",
        yaml_scalar(&roadmap.title), today(), roadmap.title
    );
    if roadmap.milestones.is_empty() {
        out.push_str("_No milestones yet. Ask the agent to propose the first one._\n");
    } else {
        out.push_str("| Priority | ID | Milestone | Status | Tasks | Progress |\n| --- | --- | --- | --- | --- | --- |\n");
        for m in &roadmap.milestones {
            if m.malformed {
                out.push_str(&format!(
                    "| ! | {} | **Malformed** | invalid file | unavailable | unavailable |\n",
                    m.id
                ));
                continue;
            }
            let priority = if m.priority == u32::MAX {
                "-".to_string()
            } else {
                m.priority.to_string()
            };
            let blocked = if m.blocked > 0 {
                format!(" ({} blocked)", m.blocked)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "| {priority} | {} | {} | {} | {}/{}{blocked} | {:.0}% |\n",
                m.id,
                m.title,
                m.status,
                m.done,
                m.total,
                m.progress * 100.0
            ));
        }
        out.push('\n');
        for m in &roadmap.milestones {
            if m.malformed {
                out.push_str(&format!(
                    "## {} — Malformed milestone\n\nFile: `{}`\n\n",
                    m.id, m.path
                ));
                for diagnostic in roadmap
                    .diagnostics
                    .iter()
                    .filter(|d| d.path.as_deref() == Some(m.path.as_str()))
                {
                    out.push_str(&format!(
                        "> {}\n\n",
                        diagnostic.message.replace('\n', "\n> ")
                    ));
                }
                continue;
            }
            out.push_str(&format!(
                "## {} — {}\n\n- `status`: {}\n- `priority`: {}\n- `file`: milestones/{}.md\n",
                m.id,
                m.title,
                m.status,
                if m.priority == u32::MAX {
                    "-".to_string()
                } else {
                    m.priority.to_string()
                },
                m.id
            ));
            if let Some(reason) = &m.waiting_reason {
                out.push_str(&format!("- **Waiting**: {}\n", single_line(reason)));
            }
            if !m.outcome.is_empty() {
                out.push_str(&format!("- `outcome`: {}\n", single_line(&m.outcome)));
            }
            for task in m
                .tasks
                .iter()
                .filter(|task| task.state == TaskState::Dropped)
            {
                out.push_str(&format!("- **Dropped** ~~{} {}~~", task.id, task.title));
                if let Some(reason) = &task.reason {
                    out.push_str(&format!(" — {reason}"));
                }
                out.push('\n');
            }
            out.push('\n');
        }
    }
    out
}

// ─── Tests ────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(MILESTONES_DIR)).unwrap();
        fs::write(dir.path().join(KIT_DIR).join("VERSION"), "0.1.0\n").unwrap();
        fs::write(dir.path().join(KIT_DIR).join("AGENT.md"), "# Agent\n").unwrap();
        fs::write(
            dir.path().join(PROJECT_PATH),
            "---\ntitle: Demo project\n---\n# Demo\n",
        )
        .unwrap();
        dir
    }

    fn create(dir: &tempfile::TempDir, title: &str, tasks: &[&str]) -> Milestone {
        milestone_create(
            dir.path(),
            MilestoneCreate {
                title: title.into(),
                outcome: "Something useful".into(),
                priority: None,
                tasks: tasks.iter().map(|t| t.to_string()).collect(),
                by: "lead".into(),
            },
        )
        .unwrap()
    }

    #[test]
    fn review_requires_finished_work_and_operator_verdict() {
        let dir = workspace();
        create(&dir, "Review work", &["One"]);
        create(&dir, "Parallel work", &["Other"]);
        for id in ["M-01", "M-02"] {
            milestone_set_status(dir.path(), id, "approved", "operator", None).unwrap();
            milestone_set_status(dir.path(), id, "active", "lead", None).unwrap();
        }
        assert!(
            milestone_set_status(dir.path(), "M-01", "review", "lead", None)
                .unwrap_err()
                .to_string()
                .contains("done or dropped")
        );
        task_set(dir.path(), "M-01", "T-01", TaskState::Done, None, "lead").unwrap();
        milestone_set_status(dir.path(), "M-01", "review", "lead", None).unwrap();
        assert_eq!(build_digest(dir.path()).review_milestones.len(), 1);
        assert_eq!(build_digest(dir.path()).active_milestones.len(), 1);
        assert!(
            milestone_set_status(dir.path(), "M-01", "done", "lead", None)
                .unwrap_err()
                .to_string()
                .contains("operator")
        );
        assert!(
            milestone_set_status(dir.path(), "M-01", "active", "lead", None)
                .unwrap_err()
                .to_string()
                .contains("operator")
        );
        let milestone_path = dir.path().join(KIT_DIR).join("milestones/M-01.md");
        let crlf = fs::read_to_string(&milestone_path)
            .unwrap()
            .replace('\n', "\r\n");
        fs::write(&milestone_path, crlf).unwrap();
        let reopened = milestone_set_status_with_notes(
            dir.path(),
            "M-01",
            "active",
            "operator",
            None,
            &[
                "Fix the first view.".into(),
                "Check the second view.".into(),
            ],
        )
        .unwrap();
        assert_eq!(reopened.tasks.len(), 3);
        assert_eq!(reopened.tasks[1].title, "Fix the first view.");
        let stored = fs::read_to_string(&milestone_path).unwrap();
        assert!(!stored.replace("\r\n", "").contains('\n'));
        let log = fs::read_to_string(dir.path().join(LOG_PATH)).unwrap();
        assert!(log.matches("operator review").count() >= 2);
    }

    #[test]
    fn gamedev_sensory_work_must_pass_review() {
        let dir = workspace();
        fs::write(
            dir.path().join(KIT_DIR).join("PROFILE.json"),
            r#"{"profile":"gamedev","engine":"custom"}"#,
        )
        .unwrap();
        create(&dir, "Look", &["Ordinary"]);
        task_add_with_kind(dir.path(), "M-01", "Picture", Some(TaskKind::Look), "lead").unwrap();
        milestone_set_status(dir.path(), "M-01", "approved", "operator", None).unwrap();
        milestone_set_status(dir.path(), "M-01", "active", "lead", None).unwrap();
        assert!(
            milestone_set_status(dir.path(), "M-01", "done", "lead", None)
                .unwrap_err()
                .to_string()
                .contains("operator review")
        );
    }

    #[test]
    fn move_preserves_blocked_work_and_retries_after_append() {
        let dir = workspace();
        create(&dir, "Source", &["Build feature"]);
        create(&dir, "Destination", &["Existing"]);
        task_set(
            dir.path(),
            "M-01",
            "T-01",
            TaskState::Blocked,
            Some("needs input"),
            "lead",
        )
        .unwrap();
        let first = task_move(dir.path(), "M-01", "T-01", "M-02", "lead").unwrap();
        assert_eq!(first.id, "T-02");
        assert_eq!(first.state, TaskState::Blocked);
        assert_eq!(first.reason.as_deref(), Some("needs input"));
        task_add(dir.path(), "M-02", "Another", "lead").unwrap();
        let again = task_move(dir.path(), "M-01", "T-01", "M-02", "lead").unwrap();
        assert_eq!(again.id, first.id);
        let roadmap = read_roadmap(dir.path());
        assert_eq!(roadmap.milestones[0].total, 0);
        assert_eq!(roadmap.milestones[1].tasks.len(), 3);
        let log = fs::read_to_string(dir.path().join(LOG_PATH)).unwrap();
        assert_eq!(log.matches("moved M-01/T-01 to M-02/T-02").count(), 1);
        assert!(fs::read_to_string(dir.path().join(ROADMAP_PATH))
            .unwrap()
            .contains("M-02"));
    }

    #[test]
    fn interrupted_move_cannot_be_retried_to_another_destination() {
        let dir = workspace();
        create(&dir, "Source", &["Work"]);
        create(&dir, "First destination", &["Existing"]);
        create(&dir, "Second destination", &["Existing"]);
        let source = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let before = fs::read(&source).unwrap();
        task_move(dir.path(), "M-01", "T-01", "M-02", "lead").unwrap();
        // Simulate a destination write followed by a failed source write.
        fs::write(&source, before).unwrap();
        assert!(task_move(dir.path(), "M-01", "T-01", "M-03", "lead").is_err());
        let recovered = task_move(dir.path(), "M-01", "T-01", "M-02", "lead").unwrap();
        assert_eq!(recovered.id, "T-02");
        assert_eq!(read_roadmap(dir.path()).milestones[2].tasks.len(), 1);
    }

    #[test]
    fn move_rejects_invalid_destination_without_writes() {
        let dir = workspace();
        create(&dir, "Source", &["Work"]);
        create(&dir, "Destination", &["Existing"]);
        let source = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let before = fs::read(&source).unwrap();
        let destination = dir.path().join(MILESTONES_DIR).join("M-02.md");
        fs::write(&destination, "---\nid: wrong\nstatus: proposed\n---\n").unwrap();
        let invalid = fs::read(&destination).unwrap();
        assert!(task_move(dir.path(), "M-01", "T-01", "M-02", "lead").is_err());
        assert_eq!(fs::read(source).unwrap(), before);
        assert_eq!(fs::read(destination).unwrap(), invalid);
    }

    #[test]
    fn broken_write_is_an_error_and_remains_inspectable() {
        let dir = workspace();
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let broken = "---\nid: M-01\ntitle: broken: title\n---\n";
        let error = write_milestone(dir.path(), &path, broken)
            .unwrap_err()
            .to_string();
        assert!(error.contains(&path.display().to_string()), "{error}");
        assert!(
            error.contains("Cannot parse") && error.contains("mapping values"),
            "{error}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), broken);
        let index = render_roadmap_index(dir.path()).unwrap();
        assert!(index.contains("**Malformed**"));
        assert!(index.contains("Cannot parse"));
        assert!(index.contains("milestones/M-01.md"));
        assert!(!index.contains("## M-01 — M-01"));
        assert!(!index.contains("0/0"));
    }

    #[test]
    fn every_milestone_mutation_refuses_malformed_state_with_path() {
        let dir = workspace();
        // The mutations resolve the workspace through PathGuard, so the path they
        // report is canonical. On Windows a temporary directory can reach us as an
        // 8.3 short name, which the raw tempdir path would keep and the error would not.
        let root = PathGuard::new(dir.path()).unwrap();
        let path = root.root().join(MILESTONES_DIR).join("M-01.md");
        fs::write(&path, "---\nid: wrong\ntitle: Broken\nstatus: proposed\npriority: 1\n---\n## Tasks\n- [ ] T-01 One\n").unwrap();
        let before = fs::read(&path).unwrap();
        let errors = [
            milestone_set_status(dir.path(), "M-01", "approved", "operator", None).unwrap_err(),
            milestones_reorder(dir.path(), &["M-01".into()], "lead").unwrap_err(),
            task_add(dir.path(), "M-01", "Two", "lead").unwrap_err(),
            task_set(dir.path(), "M-01", "T-01", TaskState::Done, None, "lead").unwrap_err(),
        ];
        for error in errors {
            assert!(error.to_string().contains(&path.display().to_string()));
            assert!(error.to_string().contains("does not match"));
        }
        assert_eq!(fs::read(path).unwrap(), before);
    }

    #[test]
    fn parallel_creates_are_complete_and_serialized() {
        let dir = workspace();
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|i| {
                    let dir = &dir;
                    scope.spawn(move || create(dir, &format!("Parallel: {i}"), &["One", "Two"]))
                })
                .collect();
            for handle in handles {
                let milestone = handle.join().unwrap();
                assert!(!milestone.malformed);
                assert_eq!(milestone.total, 2);
                assert!(milestone.title.starts_with("Parallel: "));
            }
        });
        let roadmap = read_roadmap(dir.path());
        assert_eq!(roadmap.milestones.len(), 8);
        assert!(roadmap.diagnostics.is_empty());
        for (index, milestone) in roadmap.milestones.iter().enumerate() {
            assert_eq!(milestone.priority, index as u32 + 1);
            assert_eq!(milestone.id, format_milestone_id(index as u32 + 1));
        }
    }

    #[test]
    fn parses_task_lines() {
        assert_eq!(
            parse_task_line("- [ ] T-01 Build it"),
            Some((
                TaskState::Open,
                "T-01".into(),
                None,
                "Build it".into(),
                None,
                Vec::new()
            ))
        );
        assert_eq!(
            parse_task_line("- [x] T-02 Ship it"),
            Some((
                TaskState::Done,
                "T-02".into(),
                None,
                "Ship it".into(),
                None,
                Vec::new()
            ))
        );
        assert_eq!(
            parse_task_line("- [!] T-03 Wait — needs API key"),
            Some((
                TaskState::Blocked,
                "T-03".into(),
                None,
                "Wait".into(),
                Some("needs API key".into()),
                Vec::new()
            ))
        );
        assert_eq!(parse_task_line("- [ ] no id here"), None);
        assert_eq!(parse_task_line("- [?] T-04 odd marker"), None);
        assert_eq!(parse_task_line("plain text"), None);
        let (_, _, kind, title, _, _) = parse_task_line("- [ ] T-03 [look] Roof detail").unwrap();
        assert_eq!(kind, Some(TaskKind::Look));
        assert_eq!(title, "Roof detail");
    }

    #[test]
    fn a_dropped_task_line_keeps_the_title_and_reason() {
        let line = "- [-] T-04 Old adapter — The new adapter replaces it.";
        let (state, id, kind, title, reason, waits_for) = parse_task_line(line).unwrap();
        assert!(waits_for.is_empty());
        assert_eq!(kind, None);
        assert_eq!(state, TaskState::Dropped);
        assert_eq!(id, "T-04");
        assert_eq!(title, "Old adapter");
        assert_eq!(reason.as_deref(), Some("The new adapter replaces it."));
        let mut task = Task {
            state,
            id,
            title,
            kind,
            reason,
            line: 0,
            waits_for: Vec::new(),
        };
        assert_eq!(render_task_line(&task), line);
        task.title = "Adapter — first version".into();
        task.reason = Some("Use R&D — see the note &#8212;.".into());
        assert_eq!(parse_tasks(&render_task_line(&task)), vec![task]);
    }

    #[test]
    fn free_text_titles_round_trip() {
        for title in [
            "Core: foundations",
            "# hash",
            "- dash",
            "[list]",
            "{map}",
            "*alias",
            "&anchor",
            "!tag",
            "%directive",
            "@name",
            "`code`",
            "'quote",
            "\"quote",
            "true",
            "false",
            "null",
            "~",
            "123",
            "2026-09-04",
            "a\\b",
            "two\nlines",
            " padded ",
            "ends\n",
        ] {
            let dir = workspace();
            let milestone = create(&dir, title, &["One", "Two"]);
            assert_eq!(milestone.title, title);
            assert!(!milestone.malformed);
            assert_eq!(milestone.priority, 1);
            assert_eq!(milestone.total, 2);
            assert!(read_roadmap(dir.path()).diagnostics.is_empty());
            let mut project = Document::parse("---\ntitle: Demo\n---\n").unwrap();
            project.set("title", title);
            fs::write(dir.path().join(ROADMAP_PATH), project.render()).unwrap();
            let index = render_roadmap_index(dir.path()).unwrap();
            assert_eq!(
                Document::parse(&index).unwrap().value("title").as_deref(),
                Some(title)
            );
        }
    }

    #[test]
    fn creates_milestone_and_regenerates_index() {
        let dir = workspace();
        let m = create(&dir, "First milestone", &["Do a", "Do b"]);
        assert_eq!(m.id, "M-01");
        assert_eq!(m.status, "proposed");
        assert_eq!(m.priority, 1);
        assert_eq!(m.total, 2);
        assert_eq!(m.tasks[1].id, "T-02");

        let second = create(&dir, "Second", &["x"]);
        assert_eq!(second.id, "M-02");
        assert_eq!(second.priority, 2);

        let index = fs::read_to_string(dir.path().join(ROADMAP_PATH)).unwrap();
        assert!(index.contains("| 1 | M-01 | First milestone | proposed | 0/2 | 0% |"));
        assert!(index.contains("## M-02 — Second"));

        let log = log_read(dir.path(), None);
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].target.as_deref(), Some("M-02"));
        assert_eq!(log[0].by, "lead");
    }

    #[test]
    fn parking_preserves_work_and_allows_parallel_active_milestones() {
        let dir = workspace();
        let root = dir.path();
        create(&dir, "First", &["One", "Two"]);
        create(&dir, "Second", &["Other"]);
        milestone_set_status(root, "M-01", "approved", "operator", None).unwrap();
        milestone_set_status(root, "M-02", "approved", "operator", None).unwrap();
        milestone_set_status(root, "M-01", "active", "lead", None).unwrap();
        task_set(root, "M-01", "T-01", TaskState::Done, None, "lead").unwrap();
        milestone_set_status(root, "M-02", "active", "lead", None).unwrap();
        let digest = build_digest(root);
        assert_eq!(digest.active_milestones.len(), 2);
        assert!(read_roadmap(root).diagnostics.is_empty());
        milestone_set_status(root, "M-02", "waiting", "lead", Some("Other wait")).unwrap();
        assert!(milestone_set_status(root, "M-01", "waiting", "lead", Some(" ")).is_err());
        let parked = milestone_set_status(
            root,
            "M-01",
            "waiting",
            "lead",
            Some("Market opens tomorrow"),
        )
        .unwrap();
        assert_eq!(
            parked.waiting_reason.as_deref(),
            Some("Market opens tomorrow")
        );
        assert_eq!(
            (
                parked.tasks[0].id.as_str(),
                parked.tasks[0].state,
                parked.done
            ),
            ("T-01", TaskState::Done, 1)
        );
        assert!(fs::read_to_string(root.join(ROADMAP_PATH))
            .unwrap()
            .contains("Market opens tomorrow"));
        milestone_set_status(root, "M-02", "active", "lead", None).unwrap();
        milestone_set_status(root, "M-01", "active", "lead", None).unwrap();
        milestone_set_status(root, "M-02", "waiting", "lead", Some("Other wait")).unwrap();
        let resumed = milestone_set_status(root, "M-01", "active", "lead", None).unwrap();
        assert_eq!(resumed.waiting_reason, None);
        assert_eq!(resumed.tasks, parked.tasks);
        let log = log_read(root, None);
        assert!(log.iter().any(|entry| entry
            .message
            .contains("active -> waiting: Market opens tomorrow")));
        assert!(log
            .iter()
            .any(|entry| entry.message.contains("waiting -> active")));
    }

    #[test]
    fn rejects_milestone_without_tasks() {
        let dir = workspace();
        let error = milestone_create(
            dir.path(),
            MilestoneCreate {
                title: "Empty".into(),
                outcome: String::new(),
                priority: None,
                tasks: vec!["   ".into()],
                by: "lead".into(),
            },
        )
        .unwrap_err();
        assert!(matches!(error, LiteError::Invalid(_)));
    }

    #[test]
    fn status_transitions_respect_authority() {
        let dir = workspace();
        create(&dir, "M", &["a"]);
        let error = milestone_set_status(dir.path(), "M-01", "approved", "lead", None).unwrap_err();
        assert!(matches!(error, LiteError::Authority(_)));

        let error = milestone_set_status(dir.path(), "M-01", "done", "lead", None).unwrap_err();
        assert!(matches!(error, LiteError::Illegal { .. }));

        let m = milestone_set_status(dir.path(), "M-01", "approved", "operator", None).unwrap();
        assert_eq!(m.status, "approved");
        let m =
            milestone_set_status(dir.path(), "M-1", "active", "lead", Some("starting")).unwrap();
        assert_eq!(m.status, "active");
        let m = milestone_set_status(dir.path(), "M-01", "done", "lead", None).unwrap();
        assert_eq!(m.status, "done");

        let log = log_read(dir.path(), None);
        assert!(log
            .iter()
            .any(|e| e.message == "approved -> active: starting"));
        assert!(milestone_set_status(dir.path(), "M-09", "done", "lead", None).is_err());
    }

    #[test]
    fn tasks_can_be_added_and_set() {
        let dir = workspace();
        create(&dir, "M", &["first"]);
        let task = task_add(dir.path(), "M-01", "second task", "lead").unwrap();
        assert_eq!(task.id, "T-02");

        let error =
            task_set(dir.path(), "M-01", "T-02", TaskState::Blocked, None, "lead").unwrap_err();
        assert!(matches!(error, LiteError::Invalid(_)));

        let task = task_set(
            dir.path(),
            "M-01",
            "T-02",
            TaskState::Blocked,
            Some("waiting on | credentials"),
            "sub:tests",
        )
        .unwrap();
        assert_eq!(task.state, TaskState::Blocked);
        assert_eq!(task.reason.as_deref(), Some("waiting on / credentials"));

        let task = task_set(dir.path(), "M-01", "T-01", TaskState::Done, None, "lead").unwrap();
        assert_eq!(task.state, TaskState::Done);

        let roadmap = read_roadmap(dir.path());
        let m = &roadmap.milestones[0];
        assert_eq!((m.total, m.done, m.blocked), (2, 1, 1));
        assert!((m.progress - 0.5).abs() < f64::EPSILON);

        let source = fs::read_to_string(dir.path().join(MILESTONES_DIR).join("M-01.md")).unwrap();
        assert!(source.contains("- [x] T-01 first\n"));
        assert!(source.contains("- [!] T-02 second task — waiting on / credentials\n"));

        // Unblocking drops the reason.
        let task = task_set(dir.path(), "M-01", "T-02", TaskState::Open, None, "lead").unwrap();
        assert_eq!(task.reason, None);
        let source = fs::read_to_string(dir.path().join(MILESTONES_DIR).join("M-01.md")).unwrap();
        assert!(source.contains("- [ ] T-02 second task\n"));

        assert!(matches!(
            task_set(dir.path(), "M-01", "T-07", TaskState::Done, None, "lead"),
            Err(LiteError::NotFound(_))
        ));
    }

    #[test]
    fn a_drop_keeps_the_id_and_changes_the_progress_until_the_task_reopens() {
        let dir = workspace();
        let root = dir.path();
        let milestone = create(&dir, "M", &["First", "Second", "Old adapter"]);
        milestone_set_status(root, "M-01", "approved", "operator", None).unwrap();
        milestone_set_status(root, "M-01", "active", "lead", None).unwrap();
        for id in ["T-01", "T-03"] {
            task_set(root, "M-01", id, TaskState::Done, None, "lead").unwrap();
        }

        let path = root.join(milestone.path);
        let state_files = [path.clone(), root.join(LOG_PATH), root.join(ROADMAP_PATH)];
        let before = state_files.each_ref().map(|path| fs::read(path).unwrap());
        for reason in [None, Some(" \n ")] {
            let error =
                task_set(root, "M-01", "T-03", TaskState::Dropped, reason, "lead").unwrap_err();
            assert!(error.to_string().contains("a dropped task needs a reason"));
            assert_eq!(
                state_files.each_ref().map(|path| fs::read(path).unwrap()),
                before
            );
        }

        let log_count = log_read(root, Some(usize::MAX)).len();
        let reason = "The new adapter replaces it.";
        let task = task_set(
            root,
            "M-01",
            "T-03",
            TaskState::Dropped,
            Some(reason),
            "lead",
        )
        .unwrap();
        assert_eq!(task.id, "T-03");
        assert_eq!(task.reason.as_deref(), Some(reason));
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("- [-] T-03 Old adapter — The new adapter replaces it."));
        let log = log_read(root, Some(usize::MAX));
        assert_eq!(log.len(), log_count + 1);
        assert_eq!(log[0].target.as_deref(), Some("M-01/T-03"));
        assert_eq!(log[0].kind, "task");
        assert_eq!(
            log[0].message,
            "dropped: The new adapter replaces it. — Old adapter"
        );

        let roadmap = fs::read_to_string(root.join(ROADMAP_PATH)).unwrap();
        assert!(roadmap.contains("| active | 1/2 | 50% |"));
        assert!(roadmap.contains("**Dropped** ~~T-03 Old adapter~~ — The new adapter replaces it."));
        let digest = build_digest(root);
        let active = digest.active_milestone.unwrap();
        assert_eq!((active.total, active.done, active.progress), (2, 1, 0.5));
        assert_eq!(active.tasks[2], task);
        assert_eq!(
            (digest.total_tasks, digest.done_tasks, digest.progress),
            (2, 1, 0.5)
        );
        assert_eq!(digest.open_tasks.len(), 1);
        assert_eq!(digest.open_tasks[0].task_id, "T-02");
        assert!(digest.blocked_tasks.is_empty());
        assert_eq!(digest.dropped_tasks[0].task_id, "T-03");
        assert_eq!(digest.dropped_tasks[0].state, TaskState::Dropped);

        assert_eq!(
            task_add(root, "M-01", "Check the new adapter", "lead")
                .unwrap()
                .id,
            "T-04"
        );
        let reopened = task_set(root, "M-01", "T-03", TaskState::Open, None, "lead").unwrap();
        assert_eq!(
            (reopened.id.as_str(), reopened.state, reopened.reason),
            ("T-03", TaskState::Open, None)
        );
        assert!(fs::read_to_string(path)
            .unwrap()
            .contains("- [ ] T-03 Old adapter"));
        let digest = build_digest(root);
        assert_eq!(
            (digest.total_tasks, digest.done_tasks, digest.progress),
            (4, 1, 0.25)
        );
        assert!(digest.open_tasks.iter().any(|task| task.task_id == "T-03"));
        assert!(digest.dropped_tasks.is_empty());
        assert!(!fs::read_to_string(root.join(ROADMAP_PATH))
            .unwrap()
            .contains("**Dropped**"));
    }

    #[test]
    fn a_dropped_line_without_a_reason_keeps_its_id_and_has_a_diagnostic() {
        let dir = workspace();
        let milestone = create(&dir, "M", &["Old adapter"]);
        let path = dir.path().join(milestone.path);
        let source = fs::read_to_string(&path).unwrap().replace("- [ ]", "- [-]");
        fs::write(path, source).unwrap();
        let roadmap = read_roadmap(dir.path());
        let milestone = &roadmap.milestones[0];
        assert_eq!(milestone.tasks[0].id, "T-01");
        assert_eq!(
            (milestone.total, milestone.done, milestone.progress),
            (0, 0, 0.0)
        );
        assert!(roadmap
            .diagnostics
            .iter()
            .any(|item| item.code == "task-drop-reason-missing"));
    }

    #[test]
    fn reorder_rewrites_priorities() {
        let dir = workspace();
        create(&dir, "A", &["a"]);
        create(&dir, "B", &["b"]);
        create(&dir, "C", &["c"]);
        let order =
            milestones_reorder(dir.path(), &["M-03".into(), "M-01".into()], "operator").unwrap();
        let ids: Vec<&str> = order.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["M-03", "M-01", "M-02"]);
        assert_eq!(order[0].priority, 1);
        assert_eq!(order[2].priority, 3);
    }

    #[test]
    fn note_round_trips_and_clears() {
        let dir = workspace();
        assert!(note_read(dir.path()).is_none());
        let note = note_set(dir.path(), "  Watch the flaky test.  ", "lead")
            .unwrap()
            .note
            .unwrap();
        assert_eq!(note.text, "Watch the flaky test.");
        assert_eq!(note.by.as_deref(), Some("lead"));
        assert!(note_set(dir.path(), "", "lead").unwrap().cleared);
    }

    #[test]
    fn digest_reports_active_work_and_diagnostics() {
        let dir = workspace();
        create(&dir, "A", &["a1", "a2"]);
        create(&dir, "B", &["b1"]);
        milestone_set_status(dir.path(), "M-01", "approved", "operator", None).unwrap();
        milestone_set_status(dir.path(), "M-01", "active", "lead", None).unwrap();
        task_set(dir.path(), "M-01", "T-01", TaskState::Done, None, "lead").unwrap();
        task_set(
            dir.path(),
            "M-02",
            "T-01",
            TaskState::Blocked,
            Some("later"),
            "lead",
        )
        .unwrap();
        note_set(dir.path(), "hello", "lead").unwrap();

        let digest = build_digest(dir.path());
        assert_eq!(digest.project, "Demo project");
        assert_eq!(digest.kit_version, "0.1.0");
        assert_eq!(
            digest.active_milestone.as_ref().map(|m| m.id.as_str()),
            Some("M-01")
        );
        assert_eq!(
            digest.next_milestone.as_ref().map(|m| m.id.as_str()),
            Some("M-02")
        );
        assert_eq!(digest.open_tasks.len(), 1);
        assert_eq!(digest.open_tasks[0].task_id, "T-02");
        assert_eq!(digest.blocked_tasks.len(), 1);
        assert_eq!(digest.blocked_tasks[0].milestone_id, "M-02");
        assert_eq!((digest.total_tasks, digest.done_tasks), (3, 1));
        assert_eq!(digest.note.as_ref().map(|n| n.text.as_str()), Some("hello"));
        assert!(!digest.recent_log.is_empty());
        assert!(digest
            .diagnostics
            .iter()
            .all(|d| d.severity != DiagnosticSeverity::Error));
    }

    #[test]
    fn malformed_and_duplicate_state_become_diagnostics() {
        let dir = workspace();
        fs::write(
            dir.path().join(MILESTONES_DIR).join("M-01.md"),
            "---\nid: M-02\ntitle: Wrong id\nstatus: active\n---\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(MILESTONES_DIR).join("M-03.md"),
            "---\nid: M-03\ntitle: Dup tasks\nstatus: weird\npriority: high\n---\n## Tasks\n- [ ] T-01 a\n- [ ] T-01 b\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(MILESTONES_DIR).join("M-04.md"),
            "---\nid: M-04\ntitle: Also active\nstatus: active\n---\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(MILESTONES_DIR).join("M-05.md"),
            "---\nid: M-05\ntitle: Active too\nstatus: active\n---\n",
        )
        .unwrap();
        let roadmap = read_roadmap(dir.path());
        let codes: Vec<&str> = roadmap
            .diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect();
        assert!(codes.contains(&"milestone-malformed"));
        assert!(codes.contains(&"milestone-status-invalid"));
        assert!(codes.contains(&"milestone-priority-invalid"));
        assert!(codes.contains(&"task-id-duplicate"));
        assert!(!codes.contains(&"milestone-multiple-active"));
        assert!(roadmap.milestones.iter().any(|m| m.malformed));
    }

    #[test]
    fn mixed_line_endings_warn_and_a_write_preserves_the_body() {
        let dir = workspace();
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let body = "## Outcome\r\nFirst line.\nSecond line.\r\n";
        fs::write(
            &path,
            format!("---\nid: M-01\ntitle: Mixed\nstatus: approved\n---\n{body}"),
        )
        .unwrap();

        let roadmap = read_roadmap(dir.path());
        let milestone = roadmap
            .milestones
            .iter()
            .find(|milestone| milestone.id == "M-01")
            .unwrap();
        assert_eq!(milestone.status, "approved");
        assert!(!milestone.malformed);
        assert!(roadmap
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "mixed-line-endings"
                && diagnostic.severity == DiagnosticSeverity::Warning
                && diagnostic.path.as_deref() == Some(".lmbrain-lite/milestones/M-01.md")));
        assert!(!roadmap
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "milestone-malformed"));

        milestone_set_status(dir.path(), "M-01", "active", "lead", None).unwrap();
        let written = fs::read_to_string(path).unwrap();
        assert!(written.ends_with(body));
    }

    #[test]
    fn log_read_returns_newest_first_with_limit() {
        let dir = workspace();
        for i in 0..5 {
            log_append(dir.path(), "lead", None, "note", &format!("entry {i}")).unwrap();
        }
        let entries = log_read(dir.path(), Some(2));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].message, "entry 4");
        assert_eq!(entries[0].target, None);
        assert_eq!(entries[0].kind, "note");
    }

    fn update(id: &str) -> MilestoneUpdate {
        MilestoneUpdate {
            id: id.into(),
            title: None,
            outcome: None,
            tasks: Vec::new(),
            by: "lead".into(),
        }
    }

    fn retitle(task_id: &str, title: &str) -> TaskRetitle {
        TaskRetitle {
            task_id: task_id.into(),
            title: title.into(),
        }
    }

    #[test]
    fn milestone_update_changes_text_and_keeps_ids_states_and_priority() {
        let dir = workspace();
        create(&dir, "First", &["Other"]);
        create(&dir, "Old title", &["One", "Two", "Three"]);
        task_set(dir.path(), "M-02", "T-01", TaskState::Done, None, "lead").unwrap();
        task_set(
            dir.path(),
            "M-02",
            "T-03",
            TaskState::Blocked,
            Some("waits for the key"),
            "lead",
        )
        .unwrap();
        let milestone = milestone_update(
            dir.path(),
            MilestoneUpdate {
                title: Some("New: title".into()),
                outcome: Some("The operator sees the new outcome.".into()),
                tasks: vec![retitle("T-01", "Uno"), retitle("T-03", "Tre")],
                ..update("M-02")
            },
        )
        .unwrap();
        assert_eq!(milestone.title, "New: title");
        assert_eq!(milestone.outcome, "The operator sees the new outcome.");
        assert_eq!(milestone.priority, 2);
        assert_eq!(milestone.status, "proposed");
        let tasks: Vec<_> = milestone
            .tasks
            .iter()
            .map(|t| {
                (
                    t.id.as_str(),
                    t.title.as_str(),
                    t.state,
                    t.reason.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            tasks,
            vec![
                ("T-01", "Uno", TaskState::Done, None),
                ("T-02", "Two", TaskState::Open, None),
                ("T-03", "Tre", TaskState::Blocked, Some("waits for the key")),
            ]
        );
        let file = fs::read_to_string(dir.path().join(MILESTONES_DIR).join("M-02.md")).unwrap();
        assert!(file.contains("# M-02 — New: title\n"), "{file}");
        assert!(!file.contains("Something useful"), "{file}");
        assert!(file.contains("## Notes"), "{file}");
        let index = fs::read_to_string(dir.path().join(ROADMAP_PATH)).unwrap();
        assert!(index.contains("New: title"));
        let log = log_read(dir.path(), Some(1));
        assert_eq!(log[0].kind, "edit");
        assert_eq!(log[0].target.as_deref(), Some("M-02"));
        assert_eq!(
            log[0].message,
            "changed the text of title, outcome, T-01, T-03 (proposed)"
        );
    }

    #[test]
    fn milestone_update_follows_the_status_rule() {
        let dir = workspace();
        create(&dir, "Work", &["One"]);
        milestone_set_status(dir.path(), "M-01", "approved", "operator", None).unwrap();
        let title = milestone_update(
            dir.path(),
            MilestoneUpdate {
                title: Some("Other".into()),
                ..update("M-01")
            },
        )
        .unwrap_err();
        assert!(
            title.to_string().contains("only while it is proposed"),
            "{title}"
        );
        let milestone = milestone_update(
            dir.path(),
            MilestoneUpdate {
                outcome: Some("A better outcome.".into()),
                tasks: vec![retitle("T-01", "Better task")],
                ..update("M-01")
            },
        )
        .unwrap();
        assert_eq!(milestone.outcome, "A better outcome.");
        assert_eq!(milestone.tasks[0].title, "Better task");
        assert!(log_read(dir.path(), Some(1))[0]
            .message
            .ends_with("(approved)"));

        milestone_set_status(dir.path(), "M-01", "active", "lead", None).unwrap();
        milestone_update(
            dir.path(),
            MilestoneUpdate {
                tasks: vec![retitle("T-01", "Active task")],
                ..update("M-01")
            },
        )
        .unwrap();
        milestone_set_status(dir.path(), "M-01", "done", "lead", None).unwrap();
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let before = fs::read(&path).unwrap();
        let done = milestone_update(
            dir.path(),
            MilestoneUpdate {
                outcome: Some("Too late.".into()),
                ..update("M-01")
            },
        )
        .unwrap_err();
        assert!(done.to_string().contains("is done"), "{done}");
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn milestone_update_refuses_bad_input_without_a_write() {
        let dir = workspace();
        create(&dir, "Work", &["One"]);
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let before = fs::read(&path).unwrap();
        let cases = [
            update("M-01"),
            MilestoneUpdate {
                title: Some("  ".into()),
                ..update("M-01")
            },
            MilestoneUpdate {
                outcome: Some("".into()),
                ..update("M-01")
            },
            MilestoneUpdate {
                tasks: vec![retitle("T-09", "Missing")],
                ..update("M-01")
            },
            MilestoneUpdate {
                tasks: vec![retitle("nine", "Bad id")],
                ..update("M-01")
            },
            MilestoneUpdate {
                outcome: Some("Fine.".into()),
                ..update("M-07")
            },
        ];
        for case in cases {
            assert!(milestone_update(dir.path(), case).is_err());
        }
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn milestone_update_adds_a_missing_outcome_section() {
        let dir = workspace();
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        fs::write(
            &path,
            "---\nid: M-01\ntitle: Hand made\nstatus: proposed\npriority: 1\n---\n# M-01 — Hand made\n\n## Tasks\n\n- [ ] T-01 One\n",
        )
        .unwrap();
        let milestone = milestone_update(
            dir.path(),
            MilestoneUpdate {
                outcome: Some("Now it has an outcome.".into()),
                ..update("M-01")
            },
        )
        .unwrap();
        assert_eq!(milestone.outcome, "Now it has an outcome.");
        assert_eq!(milestone.total, 1);
    }

    #[test]
    fn milestone_notes_preserve_sections_and_obey_status() {
        let dir = workspace();
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let original = "---\nid: M-01\ntitle: Work\nstatus: proposed\npriority: 1\n---\n# M-01 — Work\n\n## Outcome\n\nKeep outcome.\n\n## Notes\n\nExisting note.\n\n### Detail\n\nMore detail.\n\n## Tasks\n\n- [ ] T-01 One\n";
        fs::write(&path, original).unwrap();
        milestone_note_append(dir.path(), "M-01", "Mockup: first\nSecond line.", "lead").unwrap();
        let body = fs::read_to_string(&path).unwrap();
        assert!(body.contains("Existing note.\n\n### Detail\n\nMore detail.\n\nMockup: first\nSecond line.\n\n## Tasks"), "{body}");
        assert!(body.contains("## Outcome\n\nKeep outcome."));
        assert!(body.contains("- [ ] T-01 One"));
        assert!(log_read(dir.path(), None)[0]
            .message
            .contains("added a note"));
        let before = fs::read(&path).unwrap();
        for note in [" ", "## Tasks\nchanged", "- [ ] T-99 Fake", "```\nunclosed"] {
            assert!(milestone_note_append(dir.path(), "M-01", note, "lead").is_err());
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        fs::write(
            &path,
            original.replace("status: proposed", "status: waiting"),
        )
        .unwrap();
        let before = fs::read(&path).unwrap();
        assert!(milestone_note_append(dir.path(), "M-01", "No", "lead").is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn milestone_notes_create_missing_section() {
        let dir = workspace();
        create(&dir, "Work", &["One"]);
        let path = dir.path().join(MILESTONES_DIR).join("M-01.md");
        let before = fs::read_to_string(&path).unwrap();
        let without_notes = before.split("## Notes").next().unwrap();
        fs::write(&path, without_notes).unwrap();
        milestone_note_append(dir.path(), "M-01", "Mockup: checkout", "lead").unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert!(after.contains("## Notes\n\nMockup: checkout"));
        assert!(after.contains("T-01"));
    }

    /// #113: a gamedev milestone without sensory tasks has no visual review,
    /// and the operator can still accept it or return it.
    #[test]
    fn the_operator_gives_a_verdict_on_a_game_milestone_without_a_review() {
        let dir = workspace();
        fs::write(
            dir.path().join(KIT_DIR).join("PROFILE.json"),
            r#"{"profile":"gamedev","engine":"custom","focus":[]}"#,
        )
        .unwrap();
        create(&dir, "Save system", &["Save file"]);
        let set = |status: &str, by: &str| {
            milestone_set_status(dir.path(), "M-01", status, by, None).unwrap()
        };
        set("approved", "operator");
        set("active", "lead");
        task_set(dir.path(), "M-01", "T-01", TaskState::Done, None, "lead").unwrap();
        set("review", "lead");
        let returned = milestone_set_status_with_notes(
            dir.path(),
            "M-01",
            "active",
            "operator",
            None,
            &["Save on exit".to_string()],
        )
        .unwrap();
        assert_eq!(returned.tasks.last().unwrap().title, "Save on exit");
        task_set(dir.path(), "M-01", "T-02", TaskState::Done, None, "lead").unwrap();
        set("review", "lead");
        assert_eq!(set("done", "operator").status, "done");
    }

    #[test]
    fn log_lines_have_stable_numbers() {
        let dir = workspace();
        let first = log_append(dir.path(), "lead", None, "note", "one").unwrap();
        create(&dir, "Work", &["One"]);
        let last = log_append(dir.path(), "lead", None, "note", "three").unwrap();
        assert_eq!(first.seq, 1);
        assert_eq!(last.seq, 3);
        let seqs: Vec<u32> = log_read(dir.path(), None).iter().map(|e| e.seq).collect();
        assert_eq!(seqs, vec![3, 2, 1]);
    }

    /// The key of the entry with this number now.
    fn key_of(dir: &tempfile::TempDir, seq: u32) -> String {
        log_read(dir.path(), None)
            .into_iter()
            .find(|entry| entry.seq == seq)
            .unwrap()
            .key
    }

    #[test]
    fn log_correct_shows_the_newest_text_and_keeps_the_log_append_only() {
        let dir = workspace();
        log_append(
            dir.path(),
            "lead",
            Some("M-01"),
            "decision",
            "A very long first text",
        )
        .unwrap();
        log_append(dir.path(), "lead", None, "note", "Other line").unwrap();
        let before = fs::read_to_string(dir.path().join(LOG_PATH)).unwrap();

        let corrected = log_correct(dir.path(), "lead", &key_of(&dir, 1), "Short text.").unwrap();
        assert_eq!(corrected.seq, 1);
        assert_eq!(corrected.kind, "decision");
        assert_eq!(corrected.target.as_deref(), Some("M-01"));
        assert_eq!(corrected.message, "Short text.");
        assert_eq!(
            corrected.original.as_deref(),
            Some("A very long first text")
        );
        let again = log_correct(dir.path(), "lead", &key_of(&dir, 1), "Shorter.").unwrap();
        assert_eq!(again.message, "Shorter.");
        assert_eq!(again.original.as_deref(), Some("A very long first text"));

        let after = fs::read_to_string(dir.path().join(LOG_PATH)).unwrap();
        assert!(after.starts_with(&before), "the log is append-only");
        assert!(after.contains("| M-01 | correction | #"));
        assert!(after.contains("~lead~M-01~decision~"));
        assert!(after.contains(" Short text."));
        let entries = log_read(dir.path(), None);
        assert_eq!(entries.len(), 2, "correction lines do not show as entries");
        assert_eq!(entries[1].message, "Shorter.");
        assert_eq!(entries[0].message, "Other line");
        assert_eq!(entries[0].original, None);
        assert_eq!(build_digest(dir.path()).recent_log[1].message, "Shorter.");
    }

    #[test]
    fn a_keyed_correction_survives_a_merge_that_adds_lines() {
        let dir = workspace();
        log_append(dir.path(), "lead", Some("M-01"), "note", "First text").unwrap();
        log_append(dir.path(), "lead", None, "note", "Second line").unwrap();
        log_correct(dir.path(), "lead", &key_of(&dir, 1), "Corrected text.").unwrap();
        // A union merge puts the lines of a second checkout between the local lines.
        let path = dir.path().join(LOG_PATH);
        let source = fs::read_to_string(&path).unwrap();
        let mut lines: Vec<&str> = source.lines().collect();
        let first = lines
            .iter()
            .position(|line| line.contains("First text"))
            .unwrap();
        lines.insert(
            first,
            "2026-01-01T09:00 | by:lead@laptop | M-02 | note | From the laptop",
        );
        fs::write(&path, lines.join("\n") + "\n").unwrap();
        let entries = log_read(dir.path(), None);
        let corrected = entries
            .iter()
            .find(|entry| entry.original.as_deref() == Some("First text"))
            .unwrap();
        assert_eq!(corrected.message, "Corrected text.");
        assert!(log_correction_problems(dir.path()).is_empty());
        // A correction whose key matches no line is a problem, and does not apply.
        log_append(
            dir.path(),
            "lead",
            None,
            "correction",
            "#2026-01-01T00:00~nobody~-~note Text.",
        )
        .unwrap();
        assert_eq!(log_correction_problems(dir.path()).len(), 1);
    }

    #[test]
    fn a_correction_works_with_spaces_and_two_lines_in_one_minute() {
        let dir = workspace();
        log_append(
            dir.path(),
            "sub:asset review",
            Some("M-01"),
            "note",
            "First",
        )
        .unwrap();
        log_append(
            dir.path(),
            "sub:asset review",
            Some("M-01"),
            "note",
            "Second",
        )
        .unwrap();
        log_append(dir.path(), "lead", Some("free target"), "my kind", "Third").unwrap();
        let first = log_correct(dir.path(), "lead", &key_of(&dir, 1), "First, corrected.").unwrap();
        assert_eq!(first.message, "First, corrected.");
        let second =
            log_correct(dir.path(), "lead", &key_of(&dir, 2), "Second, corrected.").unwrap();
        assert_eq!(second.message, "Second, corrected.");
        let third = log_correct(dir.path(), "lead", &key_of(&dir, 3), "Third, corrected.").unwrap();
        assert_eq!(third.message, "Third, corrected.");
        // A second correction of one line still finds it.
        let again = log_correct(dir.path(), "lead", &key_of(&dir, 1), "First, again.").unwrap();
        assert_eq!(again.original.as_deref(), Some("First"));
        let messages: Vec<String> = log_read(dir.path(), None)
            .into_iter()
            .map(|entry| entry.message)
            .collect();
        assert_eq!(
            messages,
            vec!["Third, corrected.", "Second, corrected.", "First, again."]
        );
        assert!(log_correction_problems(dir.path()).is_empty());
    }

    #[test]
    fn log_correct_refuses_bad_targets() {
        let dir = workspace();
        log_append(
            dir.path(),
            "lead",
            Some("M-01"),
            "commit",
            "Made commit 9b45630 on main.",
        )
        .unwrap();
        log_correct(dir.path(), "lead", &key_of(&dir, 1), "Made commit 9b45630.").unwrap();
        let before = fs::read(dir.path().join(LOG_PATH)).unwrap();
        let line = key_of(&dir, 1);
        let correction = parse_log_line(
            fs::read_to_string(dir.path().join(LOG_PATH))
                .unwrap()
                .lines()
                .last()
                .unwrap(),
        )
        .unwrap()
        .key;
        for (key, message, expected) in [
            (
                "2026-01-01T00:00~lead~-~note~00000000",
                "Text.",
                "not found",
            ),
            ("text", "Text.", "not found"),
            ("#", "Text.", "not found"),
            (" ", "Text.", "corrects is required"),
            (correction.as_str(), "Text.", line.as_str()),
            (
                line.as_str(),
                "Made a commit.",
                "keep the commit hash 9b45630",
            ),
            (line.as_str(), "  ", "message is required"),
        ] {
            let error = log_correct(dir.path(), "lead", key, message).unwrap_err();
            assert!(error.to_string().contains(expected), "{error}");
        }
        assert_eq!(fs::read(dir.path().join(LOG_PATH)).unwrap(), before);
    }

    /// #109: the number that `lite_log` returned can be the number of a
    /// different line after a merge.
    #[test]
    fn a_correction_after_a_merge_uses_the_key_and_refuses_the_number() {
        let dir = workspace();
        log_append(dir.path(), "lead", None, "note", "Before").unwrap();
        let mine = log_append(
            dir.path(),
            "lead",
            Some("M-14/T-17"),
            "commit",
            "Made commit 9b45630 on main.",
        )
        .unwrap();
        assert_eq!(mine.key, key_of(&dir, 2), "a read gives the same key");

        // A pull puts a line of the peer before the line.
        let path = dir.path().join(LOG_PATH);
        let source = fs::read_to_string(&path).unwrap();
        let mut lines: Vec<&str> = source.lines().collect();
        let position = lines.len() - 1;
        lines.insert(
            position,
            "2026-12-21T19:55 | by:lead@studio | M-14/T-26 | finding | From the peer",
        );
        fs::write(&path, lines.join("\n") + "\n").unwrap();
        let before = fs::read(&path).unwrap();

        for number in [mine.seq.to_string(), format!("#{}", mine.seq)] {
            let error = log_correct(dir.path(), "lead", &number, "Wrong line.")
                .unwrap_err()
                .to_string();
            assert!(error.contains("Nothing was written"), "{error}");
            assert!(error.contains("From the peer"), "{error}");
            assert!(error.contains(&key_of(&dir, 2)), "{error}");
        }
        let missing = log_correct(dir.path(), "lead", "99", "Text.").unwrap_err();
        assert!(missing.to_string().contains("No entry has the number 99"));
        assert_eq!(fs::read(&path).unwrap(), before);

        let corrected = log_correct(dir.path(), "lead", &mine.key, "Made commit 9b45630.").unwrap();
        assert_eq!(corrected.seq, 3);
        assert_eq!(corrected.key, mine.key, "a correction keeps the key");
        let entries = log_read(dir.path(), None);
        assert_eq!(entries[0].message, "Made commit 9b45630.");
        assert_eq!(entries[1].message, "From the peer");
        assert_eq!(build_digest(dir.path()).recent_log[0].key, mine.key);
    }

    #[test]
    fn an_old_correction_with_a_number_still_applies() {
        let dir = workspace();
        log_append(dir.path(), "lead", None, "note", "First text").unwrap();
        log_append(dir.path(), "lead", None, "correction", "#1 New text.").unwrap();
        let entries = log_read(dir.path(), None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].message, "New text.");
    }

    #[test]
    fn two_equal_lines_cannot_be_corrected() {
        let dir = workspace();
        let line = "2026-12-21T10:00 | by:lead | - | note | Same\n";
        fs::write(dir.path().join(LOG_PATH), format!("# Log\n\n{line}{line}")).unwrap();
        let error = log_correct(dir.path(), "lead", &key_of(&dir, 1), "Text.").unwrap_err();
        assert!(error.to_string().contains("two log lines"), "{error}");
    }

    #[test]
    fn refuses_to_write_outside_a_kit() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            log_append(dir.path(), "lead", None, "note", "hi"),
            Err(LiteError::NotFound(_))
        ));
    }
}
