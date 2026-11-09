//! Sub-agent dispatch requests (#17).
//!
//! The lead asks, the app dispatches, the operator approves. A request is one
//! Markdown file under `.lmbrain-lite/subagents/SA-NN.md` in the same
//! frontmatter-plus-body shape as a milestone, so the sidecar can write it
//! with no channel to the running app and the workspace watcher sees it like
//! any other kit file. The lead may only create requests and read them back;
//! every state transition is written by the app.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::{
    frontmatter::{atomic_write, yaml_scalar, Document},
    lite::{log_append, read_roadmap, LiteError},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const SUBAGENTS_DIR: &str = ".lmbrain-lite/subagents";
const BRIEF_MAX_CHARS: usize = 20_000;
const FILES_MAX: usize = 64;
const TITLE_MAX_CHARS: usize = 120;

/// The kind of work, not a model. The agent states the tier; the app decides
/// which model that costs, and no tier may ever resolve to the expensive one.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum SubagentTier {
    Implementation,
    Mechanical,
    Research,
}

impl SubagentTier {
    pub const ALL: &'static [&'static str] = &["implementation", "mechanical", "research"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Implementation => "implementation",
            Self::Mechanical => "mechanical",
            Self::Research => "research",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "implementation" => Some(Self::Implementation),
            "mechanical" => Some(Self::Mechanical),
            "research" => Some(Self::Research),
            _ => None,
        }
    }
}

/// Only the app writes transitions: `pending -> dispatched | declined | closed`
/// and `dispatched -> closed`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum SubagentState {
    Pending,
    Dispatched,
    Declined,
    Closed,
}

impl SubagentState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Dispatched => "dispatched",
            Self::Declined => "declined",
            Self::Closed => "closed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "dispatched" => Some(Self::Dispatched),
            "declined" => Some(Self::Declined),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct SubagentRequest {
    pub id: String,
    /// `M-NN` or `M-NN/T-NN`.
    pub task: String,
    pub title: String,
    /// The `sub:<name>` the session is labelled with and the sub-agent logs as.
    pub name: String,
    pub tier: SubagentTier,
    pub state: SubagentState,
    pub created: String,
    pub updated: String,
    pub by: String,
    /// Workspace-relative paths the sub-agent may touch.
    pub files: Vec<String>,
    pub brief: String,
    pub done_when: String,
    /// The operator confirmed the dispatch while every slot was taken; the app
    /// opens the session on its own once one frees.
    pub queued: bool,
    /// LMBrain session id that served the request, once dispatched.
    pub session_id: Option<String>,
    pub host: Option<String>,
    /// The model the tier resolved to (or the operator chose), once dispatched
    /// or queued. Informational for the lead; never a string it supplied.
    pub model: Option<String>,
    pub declined_reason: Option<String>,
    pub closed_reason: Option<String>,
    /// The host's own session id, assigned by the app at launch (#22). Route 2
    /// of a rework resumes it after the LMBrain session is gone.
    pub host_session_id: Option<String>,
    /// The earlier request this one reworks (#22). Rework goes back to the
    /// sub-agent that did the work.
    pub rework_of: Option<String>,
    /// How a rework reached its sub-agent: `live` (into the running session),
    /// `resumed` (the host reopened its own session), or `fresh` (a new
    /// session that had to be told everything).
    pub route: Option<ReworkRoute>,
    /// Set on every dispatched rework: `false` means the sub-agent does not
    /// remember the previous attempt and the lead must restate what matters.
    pub context_reused: Option<bool>,
    /// The sub-agent logged a `report`; the session stays open for review.
    pub awaiting_review: bool,
    /// The git worktree the sub-agent was given (#18), by the name git
    /// registers; `None` when it works in the main tree. A rework goes back
    /// into the same worktree.
    pub worktree: Option<String>,
    /// The operator asked for a dedicated worktree while the request queued.
    pub worktree_requested: bool,
    pub path: String,
    pub malformed: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum ReworkRoute {
    Live,
    Resumed,
    Fresh,
}

impl ReworkRoute {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Resumed => "resumed",
            Self::Fresh => "fresh",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "live" => Some(Self::Live),
            "resumed" => Some(Self::Resumed),
            "fresh" => Some(Self::Fresh),
            _ => None,
        }
    }

    pub fn context_reused(self) -> bool {
        !matches!(self, Self::Fresh)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubagentRequestInput {
    pub task: String,
    pub title: String,
    pub brief: String,
    #[serde(default)]
    pub files: Vec<String>,
    pub done_when: String,
    pub tier: SubagentTier,
    pub by: String,
    /// An earlier request this one reworks (#22). `task`, `files`, `tier`,
    /// `done_when` and the name are inherited from it when left empty; the
    /// brief is the feedback, not a restatement.
    #[serde(default)]
    pub rework_of: Option<String>,
}

/// What the app records when it opens (or queues) a session for a request.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubagentDispatch {
    pub session_id: String,
    pub host: String,
    pub model: String,
    pub host_session_id: Option<String>,
    /// `None` for a first dispatch; the route taken for a rework.
    pub route: Option<ReworkRoute>,
    /// The worktree the session runs in, if not the main tree (#18).
    pub worktree: Option<String>,
}

// ─── Reading ──────────────────────────────────────────────────────

fn now_minute() -> String {
    Local::now().format("%Y-%m-%dT%H:%M").to_string()
}

fn parse_request_id(value: &str) -> Option<u32> {
    let rest = value.strip_prefix("SA-")?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

fn format_request_id(number: u32) -> String {
    format!("SA-{number:02}")
}

fn request_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join(SUBAGENTS_DIR)) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_md = path.extension().and_then(|ext| ext.to_str()) == Some("md");
            let is_request = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| parse_request_id(stem).is_some());
            if path.is_file() && is_md && is_request {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Split the body into the `## Brief` and `## Done when` sections.
fn parse_sections(body: &str) -> (String, String) {
    let mut brief = String::new();
    let mut done_when = String::new();
    let mut current: Option<&mut String> = None;
    for line in body.lines() {
        let heading = line.trim();
        if heading.eq_ignore_ascii_case("## Brief") {
            current = Some(&mut brief);
            continue;
        }
        if heading.eq_ignore_ascii_case("## Done when") {
            current = Some(&mut done_when);
            continue;
        }
        if heading.starts_with("## ") {
            current = None;
            continue;
        }
        if let Some(section) = current.as_deref_mut() {
            section.push_str(line);
            section.push('\n');
        }
    }
    (brief.trim().to_string(), done_when.trim().to_string())
}

fn parse_request(root: &Path, path: &Path) -> SubagentRequest {
    let id = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_string();
    let rel = relative(root, path);
    let malformed = |id: &str| SubagentRequest {
        id: id.to_string(),
        task: String::new(),
        title: String::new(),
        name: String::new(),
        tier: SubagentTier::Implementation,
        state: SubagentState::Closed,
        created: String::new(),
        updated: String::new(),
        by: String::new(),
        files: Vec::new(),
        brief: String::new(),
        done_when: String::new(),
        queued: false,
        session_id: None,
        host: None,
        model: None,
        declined_reason: None,
        closed_reason: None,
        host_session_id: None,
        rework_of: None,
        route: None,
        context_reused: None,
        awaiting_review: false,
        worktree: None,
        worktree_requested: false,
        path: rel.clone(),
        malformed: true,
    };
    let Ok(source) = fs::read_to_string(path) else {
        return malformed(&id);
    };
    let Ok(document) = Document::parse(&source) else {
        return malformed(&id);
    };
    let (Some(tier), Some(state)) = (
        document.value("tier").and_then(|v| SubagentTier::parse(&v)),
        document.value("state").and_then(|v| SubagentState::parse(&v)),
    ) else {
        return malformed(&id);
    };
    let (brief, done_when) = parse_sections(&document.body);
    let opt = |key: &str| document.value(key).filter(|v| !v.trim().is_empty());
    SubagentRequest {
        id: document.value("id").unwrap_or(id),
        task: document.value("task").unwrap_or_default(),
        title: document.value("title").unwrap_or_default(),
        name: document.value("name").unwrap_or_default(),
        tier,
        state,
        created: document.value("created").unwrap_or_default(),
        updated: document.value("updated").unwrap_or_default(),
        by: document.value("by").unwrap_or_else(|| "lead".into()),
        files: document.string_array("files"),
        brief,
        done_when,
        queued: document.bool("queued").unwrap_or(false),
        session_id: opt("session_id"),
        host: opt("host"),
        model: opt("model"),
        declined_reason: opt("declined_reason"),
        closed_reason: opt("closed_reason"),
        host_session_id: opt("host_session_id"),
        rework_of: opt("rework_of"),
        route: opt("route").and_then(|v| ReworkRoute::parse(&v)),
        context_reused: document.bool("context_reused"),
        awaiting_review: document.bool("awaiting_review").unwrap_or(false),
        worktree: opt("worktree"),
        worktree_requested: document.bool("worktree_requested").unwrap_or(false),
        path: rel,
        malformed: false,
    }
}

/// Every request, oldest first.
pub fn subagent_list(root: &Path) -> Vec<SubagentRequest> {
    request_files(root)
        .iter()
        .map(|path| parse_request(root, path))
        .collect()
}

pub fn subagent_read(root: &Path, id: &str) -> Result<SubagentRequest, LiteError> {
    let path = request_path(root, id)?;
    if !path.is_file() {
        return Err(LiteError::NotFound(format!("sub-agent request {id}")));
    }
    let request = parse_request(root, &path);
    if request.malformed {
        return Err(LiteError::Invalid(format!(
            "{}: malformed sub-agent request",
            path.display()
        )));
    }
    Ok(request)
}

fn request_path(root: &Path, id: &str) -> Result<PathBuf, LiteError> {
    let number = parse_request_id(id.trim())
        .ok_or_else(|| LiteError::Invalid(format!("'{id}' is not a sub-agent request id (SA-NN)")))?;
    Ok(root
        .join(SUBAGENTS_DIR)
        .join(format!("{}.md", format_request_id(number))))
}

// ─── Validation ───────────────────────────────────────────────────

fn single_line(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "/")
}

/// `login-form` from `Login form validation`: lowercase, ASCII, hyphenated,
/// at most 32 characters, never empty.
pub fn derive_name(title: &str, id: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = true;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
        if slug.len() >= 32 {
            break;
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        id.to_ascii_lowercase()
    } else {
        slug
    }
}

fn validate_task(root: &Path, task: &str) -> Result<String, LiteError> {
    let task = task.trim();
    let (milestone_id, task_id) = match task.split_once('/') {
        Some((m, t)) => (m, Some(t)),
        None => (task, None),
    };
    let valid_milestone = milestone_id.strip_prefix("M-").is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
    });
    let valid_task = task_id.map_or(true, |t| {
        t.strip_prefix("T-")
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
    });
    if !valid_milestone || !valid_task {
        return Err(LiteError::Invalid(format!(
            "task must be M-NN or M-NN/T-NN, got '{task}'"
        )));
    }
    let roadmap = read_roadmap(root);
    let Some(milestone) = roadmap.milestones.iter().find(|m| m.id == milestone_id) else {
        return Err(LiteError::NotFound(format!("milestone {milestone_id}")));
    };
    if let Some(task_id) = task_id {
        if !milestone.tasks.iter().any(|t| t.id == task_id) {
            return Err(LiteError::NotFound(format!("task {milestone_id}/{task_id}")));
        }
    }
    Ok(task.to_string())
}

/// Workspace-relative, forward-slash, no traversal, no absolute path, no NUL.
fn validate_file(value: &str) -> Result<String, LiteError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.len() > 512 {
        return Err(LiteError::Invalid(format!("invalid file path '{value}'")));
    }
    let normalized = trimmed.replace('\\', "/");
    let candidate = Path::new(&normalized);
    if candidate.is_absolute()
        || normalized.starts_with('/')
        || normalized.chars().nth(1) == Some(':')
        || candidate
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(LiteError::Invalid(format!(
            "file paths must stay inside the workspace, got '{value}'"
        )));
    }
    Ok(normalized.trim_start_matches("./").to_string())
}

// ─── Writing ──────────────────────────────────────────────────────

fn render_request(request: &SubagentRequest) -> String {
    let mut fm = String::new();
    fm.push_str(&format!("id: {}\n", request.id));
    fm.push_str(&format!("task: {}\n", yaml_scalar(&request.task)));
    fm.push_str(&format!("title: {}\n", yaml_scalar(&request.title)));
    fm.push_str(&format!("name: {}\n", yaml_scalar(&request.name)));
    fm.push_str(&format!("tier: {}\n", request.tier.as_str()));
    fm.push_str(&format!("state: {}\n", request.state.as_str()));
    fm.push_str(&format!("created: {}\n", request.created));
    fm.push_str(&format!("updated: {}\n", request.updated));
    fm.push_str(&format!("by: {}\n", yaml_scalar(&request.by)));
    if request.files.is_empty() {
        fm.push_str("files: []\n");
    } else {
        fm.push_str("files:\n");
        for file in &request.files {
            fm.push_str(&format!("  - {}\n", yaml_scalar(file)));
        }
    }
    if request.queued {
        fm.push_str("queued: true\n");
    }
    if request.awaiting_review {
        fm.push_str("awaiting_review: true\n");
    }
    if request.worktree_requested {
        fm.push_str("worktree_requested: true\n");
    }
    let route = request.route.map(|route| route.as_str().to_string());
    for (key, value) in [
        ("session_id", &request.session_id),
        ("host", &request.host),
        ("model", &request.model),
        ("host_session_id", &request.host_session_id),
        ("rework_of", &request.rework_of),
        ("route", &route),
        ("worktree", &request.worktree),
        ("declined_reason", &request.declined_reason),
        ("closed_reason", &request.closed_reason),
    ] {
        if let Some(value) = value {
            fm.push_str(&format!("{key}: {}\n", yaml_scalar(value)));
        }
    }
    if let Some(context_reused) = request.context_reused {
        fm.push_str(&format!("context_reused: {context_reused}\n"));
    }
    format!(
        "---\n{fm}---\n# {} — {}\n\n## Brief\n\n{}\n\n## Done when\n\n{}\n",
        request.id,
        request.title,
        request.brief.trim(),
        request.done_when.trim()
    )
}

fn write_request(root: &Path, request: &SubagentRequest) -> Result<SubagentRequest, LiteError> {
    let path = root.join(&request.path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    atomic_write(&path, &render_request(request))?;
    let written = parse_request(root, &path);
    if written.malformed {
        return Err(LiteError::Invalid(format!(
            "{}: the written request did not parse back (file retained for inspection)",
            path.display()
        )));
    }
    Ok(written)
}

fn require_non_empty(name: &str, value: &str) -> Result<(), LiteError> {
    if value.trim().is_empty() {
        return Err(LiteError::Invalid(format!("{name} is required")));
    }
    Ok(())
}

/// The lead asks for a sub-agent. Writes `SA-NN.md` as `pending` and logs it.
/// A sub-agent may not ask: `by` must be the lead.
pub fn subagent_request(
    root: impl AsRef<Path>,
    mut input: SubagentRequestInput,
) -> Result<SubagentRequest, LiteError> {
    require_non_empty("brief", &input.brief)?;
    require_non_empty("by", &input.by)?;
    // A rework inherits the shape of the work it reworks: the lead states
    // only what changed.
    let original = match input.rework_of.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(rework_of) => {
            let guard = PathGuard::new(root.as_ref())?;
            let original = subagent_read(guard.root(), rework_of)?;
            if original.session_id.is_none() {
                return Err(LiteError::Invalid(format!(
                    "{} was never dispatched, so there is no work to rework; request it normally",
                    original.id
                )));
            }
            if input.task.trim().is_empty() {
                input.task = original.task.clone();
            }
            if input.title.trim().is_empty() {
                input.title = format!("Rework: {}", original.title);
            }
            if input.files.is_empty() {
                input.files = original.files.clone();
            }
            if input.done_when.trim().is_empty() {
                input.done_when = original.done_when.clone();
            }
            Some(original)
        }
        None => None,
    };
    require_non_empty("title", &input.title)?;
    require_non_empty("done_when", &input.done_when)?;
    if input.by.trim().starts_with("sub:") {
        return Err(LiteError::Authority(
            "a sub-agent cannot request a sub-agent; only the lead dispatches, one level deep".into(),
        ));
    }
    if input.title.chars().count() > TITLE_MAX_CHARS {
        return Err(LiteError::Invalid(format!(
            "title is longer than {TITLE_MAX_CHARS} characters"
        )));
    }
    if input.brief.chars().count() > BRIEF_MAX_CHARS {
        return Err(LiteError::Invalid(format!(
            "brief is longer than {BRIEF_MAX_CHARS} characters"
        )));
    }
    if input.files.len() > FILES_MAX {
        return Err(LiteError::Invalid(format!("at most {FILES_MAX} files")));
    }
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    if !root.join(crate::lite::KIT_DIR).is_dir() {
        return Err(LiteError::NotFound(format!(
            "{} does not exist under {}",
            crate::lite::KIT_DIR,
            root.display()
        )));
    }
    let _lock = WorkspaceLock::acquire(root)?;
    let task = validate_task(root, &input.task)?;
    let files = input
        .files
        .iter()
        .map(|file| validate_file(file))
        .collect::<Result<Vec<_>, _>>()?;

    let next = request_files(root)
        .iter()
        .filter_map(|path| path.file_stem().and_then(|s| s.to_str()).and_then(parse_request_id))
        .max()
        .unwrap_or(0)
        + 1;
    let id = format_request_id(next);
    let now = now_minute();
    let title = single_line(&input.title);
    let request = SubagentRequest {
        // Same name as the original: the rework is the same sub-agent's job.
        name: original
            .as_ref()
            .map(|original| original.name.clone())
            .unwrap_or_else(|| derive_name(&title, &id)),
        id: id.clone(),
        task: task.clone(),
        title: title.clone(),
        tier: input.tier,
        state: SubagentState::Pending,
        created: now.clone(),
        updated: now,
        by: single_line(&input.by),
        files,
        brief: input.brief.trim().to_string(),
        done_when: input.done_when.trim().to_string(),
        queued: false,
        session_id: None,
        host: None,
        model: None,
        declined_reason: None,
        closed_reason: None,
        host_session_id: None,
        rework_of: original.as_ref().map(|original| original.id.clone()),
        route: None,
        context_reused: None,
        awaiting_review: false,
        // The worktree follows the work: a rework lands where the original ran.
        worktree: original.as_ref().and_then(|original| original.worktree.clone()),
        worktree_requested: false,
        path: format!("{SUBAGENTS_DIR}/{id}.md"),
        malformed: false,
    };
    let written = write_request(root, &request)?;
    drop(_lock);
    log_append(
        root,
        &input.by,
        Some(&task),
        "subagent",
        &match &original {
            Some(original) => format!("requested {id} as rework of {} — {title}", original.id),
            None => format!("requested {id} ({}) — {title}", input.tier.as_str()),
        },
    )?;
    Ok(written)
}

fn transition(
    root: &Path,
    id: &str,
    allowed_from: &[SubagentState],
    mutate: impl FnOnce(&mut SubagentRequest),
) -> Result<SubagentRequest, LiteError> {
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let mut request = subagent_read(root, id)?;
    if !allowed_from.contains(&request.state) {
        return Err(LiteError::Illegal {
            from: request.state.as_str().into(),
            to: "requested transition".into(),
        });
    }
    mutate(&mut request);
    request.updated = now_minute();
    write_request(root, &request)
}

/// App only. The operator confirmed the dispatch but every slot is taken:
/// keep the request pending, remember the choice, and let the app open the
/// session once a slot frees.
pub fn subagent_queue(
    root: &Path,
    id: &str,
    host: &str,
    model: &str,
    worktree_requested: bool,
) -> Result<SubagentRequest, LiteError> {
    let request = transition(root, id, &[SubagentState::Pending], |request| {
        request.queued = true;
        request.host = Some(single_line(host));
        request.model = Some(single_line(model));
        request.worktree_requested = worktree_requested;
    })?;
    Ok(request)
}

/// App only. A queued request whose slot never came (the app was restarted,
/// or the workspace reopened) goes back to plain pending: nothing opens on
/// its own at workspace open.
pub fn subagent_unqueue(root: &Path, id: &str) -> Result<SubagentRequest, LiteError> {
    transition(root, id, &[SubagentState::Pending], |request| {
        request.queued = false;
        request.worktree_requested = false;
    })
}

/// App only. A session was opened for the request.
pub fn subagent_mark_dispatched(
    root: &Path,
    id: &str,
    dispatch: &SubagentDispatch,
) -> Result<SubagentRequest, LiteError> {
    let request = transition(root, id, &[SubagentState::Pending], |request| {
        request.state = SubagentState::Dispatched;
        request.queued = false;
        request.awaiting_review = false;
        request.session_id = Some(dispatch.session_id.clone());
        request.host = Some(single_line(&dispatch.host));
        request.model = Some(single_line(&dispatch.model));
        request.host_session_id = dispatch.host_session_id.clone();
        request.route = dispatch.route;
        request.context_reused = dispatch.route.map(ReworkRoute::context_reused);
        request.worktree = dispatch.worktree.clone();
        request.worktree_requested = false;
    })?;
    let route_note = match dispatch.route {
        Some(ReworkRoute::Live) => " — rework sent into the running session, context reused",
        Some(ReworkRoute::Resumed) => " — rework resumed the host session, context reused",
        Some(ReworkRoute::Fresh) => " — rework in a fresh session, CONTEXT NOT REUSED",
        None => "",
    };
    let worktree_note = request
        .worktree
        .as_deref()
        .map(|worktree| format!(" in worktree {worktree}"))
        .unwrap_or_default();
    log_append(
        root,
        "operator",
        Some(&request.task),
        "subagent",
        &format!(
            "dispatched {id} as sub:{} on {} ({}){worktree_note}{route_note}",
            request.name,
            request.host.as_deref().unwrap_or("?"),
            request.model.as_deref().unwrap_or("?")
        ),
    )?;
    Ok(request)
}

/// App only. The sub-agent logged a `report`: the session stays open, marked
/// awaiting review, until the operator closes it or the request is closed.
pub fn subagent_mark_awaiting_review(root: &Path, id: &str) -> Result<SubagentRequest, LiteError> {
    transition(root, id, &[SubagentState::Dispatched], |request| {
        request.awaiting_review = true;
    })
}

/// Dispatched requests whose sub-agent has logged a `report` line since the
/// dispatch, and that are not yet marked. Read-only; the app marks them.
pub fn subagent_reported(root: &Path) -> Vec<String> {
    let entries = crate::lite::log_read(root, Some(usize::MAX));
    subagent_list(root)
        .into_iter()
        .filter(|request| {
            !request.malformed
                && request.state == SubagentState::Dispatched
                && !request.awaiting_review
                && entries.iter().any(|entry| {
                    entry.kind == "report"
                        && entry.by == format!("sub:{}", request.name)
                        && entry.timestamp.as_str() >= request.updated.as_str()
                })
        })
        .map(|request| request.id)
        .collect()
}

/// The lines the sub-agent logged for a request, oldest first: what the
/// previous attempt did, for a fresh session that has to be told.
pub fn subagent_log_entries(root: &Path, request: &SubagentRequest) -> Vec<crate::lite::LogEntry> {
    let by = format!("sub:{}", request.name);
    let mut entries: Vec<_> = crate::lite::log_read(root, Some(usize::MAX))
        .into_iter()
        .filter(|entry| entry.by == by && entry.timestamp.as_str() >= request.created.as_str())
        .collect();
    entries.reverse();
    entries
}

/// App only. The operator declined; the reason is written back for the lead.
pub fn subagent_decline(root: &Path, id: &str, reason: &str) -> Result<SubagentRequest, LiteError> {
    require_non_empty("reason", reason)?;
    let request = transition(root, id, &[SubagentState::Pending], |request| {
        request.state = SubagentState::Declined;
        request.queued = false;
        request.declined_reason = Some(single_line(reason));
    })?;
    log_append(
        root,
        "operator",
        Some(&request.task),
        "subagent",
        &format!("declined {id} — {}", single_line(reason)),
    )?;
    Ok(request)
}

/// App only. The work is over: the session ended, the workspace was left, or
/// the operator closed it. A pending request may also be closed (withdrawn).
pub fn subagent_close(root: &Path, id: &str, reason: Option<&str>) -> Result<SubagentRequest, LiteError> {
    let request = transition(
        root,
        id,
        &[SubagentState::Pending, SubagentState::Dispatched],
        |request| {
            request.state = SubagentState::Closed;
            request.queued = false;
            request.closed_reason = reason.map(single_line).filter(|r| !r.is_empty());
        },
    )?;
    log_append(
        root,
        "operator",
        Some(&request.task),
        "subagent",
        &match &request.closed_reason {
            Some(reason) => format!("closed {id} — {reason}"),
            None => format!("closed {id}"),
        },
    )?;
    Ok(request)
}

/// The text the app seeds into a freshly dispatched session. Everything the
/// sub-agent needs is here: the rules, the scope, the brief, the exit
/// criterion. Project state is reached through the `lite_*` tools only.
pub fn subagent_seed_text(request: &SubagentRequest) -> String {
    let mut text = String::new();
    text.push_str(&format!(
        "You are sub-agent `sub:{}` dispatched by the lead agent for {} ({}) in this repository.\n\n",
        request.name, request.task, request.id
    ));
    text.push_str("Rules:\n");
    text.push_str(&format!("- Language (mandatory): {}\n", crate::writing::WRITING_RULES));
    text.push_str(&format!(
        "- Log with `lite_log` and `by: sub:{}` when you finish, and when you make a decision the lead must know about.\n",
        request.name
    ));
    text.push_str("- Do not set tasks or milestone statuses, do not touch the note or the roadmap: the lead owns project state. Do not request sub-agents.\n");
    text.push_str("- Read and change project state only through the `lite_*` tools, never by editing files under `.lmbrain-lite/`.\n");
    if let Some(worktree) = &request.worktree {
        text.push_str(&format!(
            "- You are in the git worktree `{worktree}`, on its own branch. The `.lmbrain-lite/` directory checked out here is a STALE COPY: the `lite_*` tools write to the main tree's project state, so never read or edit those files directly. Commit on this branch; do not merge or rebase.\n"
        ));
        text.push_str("- Code navigation: when the `tokensave` tools are present, they answer from the main tree's index, not from this worktree. For files that you change here, read them directly.\n");
    }
    if request.files.is_empty() {
        text.push_str("- Stay inside the scope the brief describes.\n");
    } else {
        text.push_str("- Touch only these files:\n");
        for file in &request.files {
            text.push_str(&format!("  - {file}\n"));
        }
    }
    text.push_str(&format!("\n## Brief — {}\n\n{}\n\n## Done when\n\n{}\n\n", request.title, request.brief.trim(), request.done_when.trim()));
    text.push_str(&report_instruction(request));
    text
}

fn report_instruction(request: &SubagentRequest) -> String {
    format!(
        "When done, report in one message what you changed, what you verified, and what you left open, and log it with `lite_log` using `by: sub:{}`, `kind: report`, `target: {}`. Then wait: the lead may send rework into this session.\n",
        request.name, request.task
    )
}

/// Route 1 (#22): the rework, written into the running session that did the
/// work. It already holds the brief, so only the feedback travels.
pub fn subagent_rework_message(rework: &SubagentRequest, original: &SubagentRequest) -> String {
    format!(
        "Rework requested by the lead for your work on {} ({}, now tracked as {}).\n\n## Review feedback\n\n{}\n\n## Done when\n\n{}\n\n{}",
        original.id,
        original.title,
        rework.id,
        rework.brief.trim(),
        rework.done_when.trim(),
        report_instruction(rework)
    )
}

/// Route 3 (#22): a fresh session that has to be told everything: the
/// original brief, the feedback, and what the previous attempt logged. The
/// text says plainly that the context was not reused.
pub fn subagent_rework_seed_text(
    rework: &SubagentRequest,
    original: &SubagentRequest,
    prior_log: &[crate::lite::LogEntry],
) -> String {
    let mut text = subagent_seed_text(original);
    // The rules and scope come from the original; retitle the job.
    text = text.replacen(
        &format!("dispatched by the lead agent for {} ({})", original.task, original.id),
        &format!(
            "dispatched by the lead agent for {} (rework {} of {})",
            rework.task, rework.id, original.id
        ),
        1,
    );
    text.push_str("\n## This is a rework and you do not remember the previous attempt\n\n");
    text.push_str("A previous session did this work and is gone; its context was NOT reused. Read the files it touched before changing them.\n\n");
    text.push_str("## Review feedback\n\n");
    text.push_str(rework.brief.trim());
    text.push_str("\n\n## What the previous attempt logged\n\n");
    if prior_log.is_empty() {
        text.push_str("(nothing was logged)\n");
    } else {
        for entry in prior_log {
            text.push_str(&format!("- {} · {} · {}\n", entry.timestamp, entry.kind, entry.message));
        }
    }
    text.push('\n');
    text.push_str(&report_instruction(rework));
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lite::{milestone_create, log_read, MilestoneCreate};

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".lmbrain-lite/milestones")).unwrap();
        milestone_create(
            dir.path(),
            MilestoneCreate {
                title: "Login".into(),
                outcome: "Users log in".into(),
                priority: None,
                tasks: vec!["Form".into(), "Validation".into()],
                by: "lead".into(),
            },
        )
        .unwrap();
        dir
    }

    fn input() -> SubagentRequestInput {
        SubagentRequestInput {
            task: "M-01/T-02".into(),
            title: "Validation: email & password".into(),
            brief: "Validate the login form fields.\n\nReject empty values.".into(),
            files: vec!["src/login/validate.ts".into(), "./src/login/validate.test.ts".into()],
            done_when: "Tests pass.".into(),
            tier: SubagentTier::Mechanical,
            by: "lead".into(),
            rework_of: None,
        }
    }

    fn dispatch(session: &str, route: Option<ReworkRoute>) -> SubagentDispatch {
        SubagentDispatch {
            session_id: session.into(),
            host: "claude".into(),
            model: "haiku".into(),
            host_session_id: Some(session.into()),
            route,
            worktree: None,
        }
    }

    #[test]
    fn request_round_trips_through_the_file_and_logs() {
        let dir = workspace();
        let request = subagent_request(dir.path(), input()).unwrap();
        assert_eq!(request.id, "SA-01");
        assert_eq!(request.state, SubagentState::Pending);
        assert_eq!(request.tier, SubagentTier::Mechanical);
        assert_eq!(request.name, "validation-email-password");
        assert_eq!(request.files, vec!["src/login/validate.ts", "src/login/validate.test.ts"]);
        assert_eq!(request.brief, "Validate the login form fields.\n\nReject empty values.");
        assert_eq!(request.done_when, "Tests pass.");
        assert!(dir.path().join(".lmbrain-lite/subagents/SA-01.md").is_file());

        let listed = subagent_list(dir.path());
        assert_eq!(listed, vec![request.clone()]);
        assert_eq!(subagent_read(dir.path(), "SA-01").unwrap(), request);

        let log = log_read(dir.path(), Some(1));
        assert_eq!(log[0].kind, "subagent");
        assert_eq!(log[0].by, "lead");
        assert_eq!(log[0].target.as_deref(), Some("M-01/T-02"));
        assert!(log[0].message.contains("SA-01"));

        let second = subagent_request(dir.path(), input()).unwrap();
        assert_eq!(second.id, "SA-02");
    }

    #[test]
    fn rejects_sub_agents_unknown_tasks_and_paths_outside_the_workspace() {
        let dir = workspace();
        let mut from_sub = input();
        from_sub.by = "sub:tests".into();
        assert!(matches!(subagent_request(dir.path(), from_sub), Err(LiteError::Authority(_))));

        let mut bad_task = input();
        bad_task.task = "M-09".into();
        assert!(matches!(subagent_request(dir.path(), bad_task), Err(LiteError::NotFound(_))));
        let mut bad_shape = input();
        bad_shape.task = "task 2".into();
        assert!(matches!(subagent_request(dir.path(), bad_shape), Err(LiteError::Invalid(_))));
        let mut missing_task = input();
        missing_task.task = "M-01/T-09".into();
        assert!(matches!(subagent_request(dir.path(), missing_task), Err(LiteError::NotFound(_))));

        for path in ["../outside.ts", "/etc/passwd", r"C:\Windows\x", "src/../../x"] {
            let mut escaping = input();
            escaping.files = vec![path.into()];
            assert!(
                matches!(subagent_request(dir.path(), escaping), Err(LiteError::Invalid(_))),
                "{path}"
            );
        }
        assert!(subagent_list(dir.path()).is_empty());
    }

    #[test]
    fn only_the_app_transitions_and_transitions_are_ordered() {
        let dir = workspace();
        subagent_request(dir.path(), input()).unwrap();
        let queued = subagent_queue(dir.path(), "SA-01", "claude", "haiku", true).unwrap();
        assert!(queued.queued);
        assert!(queued.worktree_requested);
        assert_eq!(queued.state, SubagentState::Pending);
        // The host is remembered with the model: a queued request opens on
        // the target the operator confirmed, not on a default (#20).
        assert_eq!(queued.host.as_deref(), Some("claude"));
        assert_eq!(queued.model.as_deref(), Some("haiku"));
        let unqueued = subagent_unqueue(dir.path(), "SA-01").unwrap();
        assert!(!unqueued.queued && !unqueued.worktree_requested);
        subagent_queue(dir.path(), "SA-01", "claude", "haiku", false).unwrap();

        let dispatched = subagent_mark_dispatched(dir.path(), "SA-01", &dispatch("sess-1", None)).unwrap();
        assert_eq!(dispatched.state, SubagentState::Dispatched);
        assert!(!dispatched.queued);
        assert_eq!(dispatched.session_id.as_deref(), Some("sess-1"));
        assert_eq!(dispatched.host_session_id.as_deref(), Some("sess-1"));
        assert_eq!(dispatched.route, None);
        assert_eq!(dispatched.context_reused, None);
        // Dispatching twice, or declining after dispatch, is illegal.
        assert!(matches!(
            subagent_mark_dispatched(dir.path(), "SA-01", &dispatch("x", None)),
            Err(LiteError::Illegal { .. })
        ));
        assert!(matches!(subagent_decline(dir.path(), "SA-01", "no"), Err(LiteError::Illegal { .. })));

        let closed = subagent_close(dir.path(), "SA-01", Some("session exited (code 0)")).unwrap();
        assert_eq!(closed.state, SubagentState::Closed);
        assert_eq!(closed.closed_reason.as_deref(), Some("session exited (code 0)"));
        assert!(matches!(subagent_close(dir.path(), "SA-01", None), Err(LiteError::Illegal { .. })));

        subagent_request(dir.path(), input()).unwrap();
        let declined = subagent_decline(dir.path(), "SA-02", "Not now: the milestone is parked").unwrap();
        assert_eq!(declined.state, SubagentState::Declined);
        assert_eq!(declined.declined_reason.as_deref(), Some("Not now: the milestone is parked"));
        let log = log_read(dir.path(), Some(1));
        assert_eq!(log[0].by, "operator");
        assert!(log[0].message.contains("declined SA-02"));
        assert!(matches!(subagent_decline(dir.path(), "SA-02", "   "), Err(LiteError::Invalid(_))));
    }

    #[test]
    fn seed_text_carries_scope_rules_and_the_brief() {
        let dir = workspace();
        let request = subagent_request(dir.path(), input()).unwrap();
        let seed = subagent_seed_text(&request);
        assert!(seed.contains("sub:validation-email-password"));
        assert!(seed.contains("by: sub:validation-email-password"));
        assert!(seed.contains("  - src/login/validate.ts"));
        assert!(seed.contains("Validate the login form fields."));
        assert!(seed.contains("## Done when"));
        assert!(seed.contains("never by editing files under `.lmbrain-lite/`"));
        assert!(seed.contains("Language (mandatory)"));
        assert!(seed.contains("ASD-STE100"));
        assert!(!seed.contains("Code navigation"), "the worktree line needs a worktree");

        let mut in_worktree = request.clone();
        in_worktree.worktree = Some("../repo-worktrees/login".into());
        assert!(subagent_seed_text(&in_worktree).contains("main tree's index"));
    }

    #[test]
    fn malformed_files_are_reported_not_hidden() {
        let dir = workspace();
        fs::create_dir_all(dir.path().join(SUBAGENTS_DIR)).unwrap();
        fs::write(dir.path().join(SUBAGENTS_DIR).join("SA-07.md"), "no frontmatter").unwrap();
        let listed = subagent_list(dir.path());
        assert_eq!(listed.len(), 1);
        assert!(listed[0].malformed);
        assert_eq!(listed[0].id, "SA-07");
        assert!(subagent_read(dir.path(), "SA-07").is_err());
        // The next request skips the occupied number.
        let request = subagent_request(dir.path(), input()).unwrap();
        assert_eq!(request.id, "SA-08");
    }

    /// #22: a rework names the earlier request, inherits its shape and name,
    /// and records the route the app took, including "context not reused".
    #[test]
    fn rework_requests_inherit_the_original_and_record_the_route() {
        let dir = workspace();
        subagent_request(dir.path(), input()).unwrap();
        // Not yet dispatched: nothing to rework.
        let mut early = SubagentRequestInput { rework_of: Some("SA-01".into()), ..input() };
        early.brief = "Reject whitespace-only values too.".into();
        assert!(matches!(subagent_request(dir.path(), early.clone()), Err(LiteError::Invalid(_))));

        subagent_mark_dispatched(dir.path(), "SA-01", &dispatch("sess-1", None)).unwrap();
        log_append(dir.path(), "sub:validation-email-password", Some("M-01/T-02"), "report", "validation done").unwrap();
        assert_eq!(subagent_reported(dir.path()), vec!["SA-01".to_string()]);
        let reviewed = subagent_mark_awaiting_review(dir.path(), "SA-01").unwrap();
        assert!(reviewed.awaiting_review);
        assert!(subagent_reported(dir.path()).is_empty());

        let rework = subagent_request(
            dir.path(),
            SubagentRequestInput {
                task: String::new(),
                title: String::new(),
                brief: "Reject whitespace-only values too.".into(),
                files: Vec::new(),
                done_when: String::new(),
                tier: SubagentTier::Mechanical,
                by: "lead".into(),
                rework_of: Some("SA-01".into()),
            },
        )
        .unwrap();
        assert_eq!(rework.id, "SA-02");
        assert_eq!(rework.rework_of.as_deref(), Some("SA-01"));
        assert_eq!(rework.task, "M-01/T-02");
        assert_eq!(rework.name, "validation-email-password");
        assert_eq!(rework.title, "Rework: Validation: email & password");
        assert_eq!(rework.files, vec!["src/login/validate.ts", "src/login/validate.test.ts"]);
        assert_eq!(rework.done_when, "Tests pass.");
        assert_eq!(rework.brief, "Reject whitespace-only values too.");
        assert!(log_read(dir.path(), Some(1))[0].message.contains("rework of SA-01"));

        let original = subagent_read(dir.path(), "SA-01").unwrap();
        let message = subagent_rework_message(&rework, &original);
        assert!(message.contains("Review feedback"));
        assert!(message.contains("Reject whitespace-only values too."));
        assert!(!message.contains("Validate the login form fields."), "route 1 does not restate the brief");

        let prior = subagent_log_entries(dir.path(), &original);
        assert_eq!(prior.len(), 1);
        let fresh = subagent_rework_seed_text(&rework, &original, &prior);
        assert!(fresh.contains("context was NOT reused"));
        assert!(fresh.contains("Validate the login form fields."), "route 3 restates the brief");
        assert!(fresh.contains("validation done"));
        assert!(fresh.contains("rework SA-02 of SA-01"));

        let fresh_dispatch = subagent_mark_dispatched(dir.path(), "SA-02", &dispatch("sess-2", Some(ReworkRoute::Fresh))).unwrap();
        assert_eq!(fresh_dispatch.route, Some(ReworkRoute::Fresh));
        assert_eq!(fresh_dispatch.context_reused, Some(false));
        let reread = subagent_read(dir.path(), "SA-02").unwrap();
        assert_eq!(reread.context_reused, Some(false));
        assert!(log_read(dir.path(), Some(1))[0].message.contains("CONTEXT NOT REUSED"));
        assert!(subagent_seed_text(&original).contains("`kind: report`"));
    }

    /// #18: the worktree is recorded on dispatch, warned about in the seed,
    /// and followed by a rework.
    #[test]
    fn worktrees_are_recorded_warned_about_and_followed_by_rework() {
        let dir = workspace();
        subagent_request(dir.path(), input()).unwrap();
        let mut in_worktree = dispatch("sess-1", None);
        in_worktree.worktree = Some("agent-m-01-t-02-validation".into());
        let dispatched = subagent_mark_dispatched(dir.path(), "SA-01", &in_worktree).unwrap();
        assert_eq!(dispatched.worktree.as_deref(), Some("agent-m-01-t-02-validation"));
        assert!(log_read(dir.path(), Some(1))[0].message.contains("in worktree agent-m-01-t-02-validation"));
        let seed = subagent_seed_text(&dispatched);
        assert!(seed.contains("STALE COPY"));
        assert!(seed.contains("`agent-m-01-t-02-validation`"));
        assert!(!subagent_seed_text(&subagent_read(dir.path(), "SA-01").map(|mut r| { r.worktree = None; r }).unwrap()).contains("STALE COPY"));

        let rework = subagent_request(
            dir.path(),
            SubagentRequestInput { rework_of: Some("SA-01".into()), brief: "Again.".into(), ..input() },
        )
        .unwrap();
        assert_eq!(rework.worktree.as_deref(), Some("agent-m-01-t-02-validation"));
    }

    #[test]
    fn names_are_derived_slugs_with_a_fallback() {
        assert_eq!(derive_name("Login form validation", "SA-01"), "login-form-validation");
        assert_eq!(derive_name("  ---  ", "SA-03"), "sa-03");
        assert!(derive_name(&"x".repeat(100), "SA-01").len() <= 32);
    }
}
