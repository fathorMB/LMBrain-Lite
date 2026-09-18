//! Read-only project memory about external, locally cloned Git repositories.
//!
//! Memory lives in the current workspace's `.lmbrain-lite/memory/projects`.
//! The external checkout is inspected only through fixed `git -C` commands;
//! this module never writes outside the current workspace.

use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::{
    frontmatter::{atomic_write, Document, FrontmatterError},
    log_append,
    mutation_lock::WorkspaceLock,
    path::{clean_path, PathError, PathGuard},
    KIT_DIR,
};

pub const MEMORY_DIR: &str = ".lmbrain-lite/memory/projects";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum MemoryStatus {
    Active,
    Archived,
}
impl MemoryStatus {
    fn parse(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum MemoryTrigger {
    Explicit,
    Autonomous,
}
impl MemoryTrigger {
    fn parse(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "explicit" => Some(Self::Explicit),
            "autonomous" => Some(Self::Autonomous),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum MemoryRelationship {
    Dependency,
    Consumer,
    Integration,
    Upstream,
    Sibling,
    Tooling,
    Reference,
    Other,
}
impl MemoryRelationship {
    fn parse(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "dependency" => Some(Self::Dependency),
            "consumer" => Some(Self::Consumer),
            "integration" => Some(Self::Integration),
            "upstream" => Some(Self::Upstream),
            "sibling" => Some(Self::Sibling),
            "tooling" => Some(Self::Tooling),
            "reference" => Some(Self::Reference),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct MemoryEvidence {
    pub path: String,
    pub note: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct MemoryEncounter {
    pub timestamp: String,
    pub trigger: MemoryTrigger,
    pub actor: String,
    pub context: Option<String>,
    pub commit: Option<String>,
    pub branch: Option<String>,
    pub dirty: bool,
    pub observation: String,
    pub evidence: Vec<MemoryEvidence>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ProjectMemory {
    pub id: String,
    pub schema_version: u32,
    pub name: String,
    pub status: MemoryStatus,
    pub relationship: MemoryRelationship,
    pub repository_path: String,
    pub remote_url: Option<String>,
    pub created: String,
    pub updated: String,
    pub last_seen: String,
    pub encounter_count: usize,
    pub tags: Vec<String>,
    pub encounters: Vec<MemoryEncounter>,
    pub summary: String,
    pub relevance: String,
    pub body: String,
    pub path: String,
    pub available: bool,
    pub malformed: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ProjectMemorySummary {
    pub id: String,
    pub name: String,
    pub relationship: MemoryRelationship,
    pub status: MemoryStatus,
    pub last_seen: String,
    pub summary: String,
    pub relevance: String,
    pub tags: Vec<String>,
    pub encounter_count: usize,
    pub available: bool,
    pub malformed: bool,
}
impl From<&ProjectMemory> for ProjectMemorySummary {
    fn from(m: &ProjectMemory) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            relationship: m.relationship,
            status: m.status,
            last_seen: m.last_seen.clone(),
            summary: m.summary.clone(),
            relevance: m.relevance.clone(),
            tags: m.tags.clone(),
            encounter_count: m.encounter_count,
            available: m.available,
            malformed: m.malformed,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct MemoryDigest {
    pub total: usize,
    pub active: usize,
    pub recent: Vec<ProjectMemorySummary>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct MemoryRememberInput {
    pub repository_path: String,
    pub memory_id: Option<String>,
    pub relationship: Option<MemoryRelationship>,
    pub summary: Option<String>,
    pub relevance: Option<String>,
    pub observation: String,
    pub evidence: Vec<MemoryEvidence>,
    pub tags: Vec<String>,
    pub context: Option<String>,
    pub trigger: MemoryTrigger,
    pub by: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryMutation {
    pub action: String,
    pub id: String,
    pub path: String,
    pub memory: ProjectMemory,
}

#[derive(Debug, Error)]
pub enum MemoryError {
    #[error(transparent)]
    Path(#[from] PathError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Frontmatter(#[from] FrontmatterError),
    #[error("invalid memory: {0}")]
    Invalid(String),
    #[error("memory not found: {0}")]
    NotFound(String),
    #[error("duplicate repository identity: {0}")]
    Duplicate(String),
    #[error("external repository error: {0}")]
    External(String),
}

pub fn list_memories(root: &Path) -> Vec<ProjectMemory> {
    let mut values = memory_files(root)
        .into_iter()
        .map(|p| parse_memory(root, &p))
        .collect::<Vec<_>>();
    values.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then_with(|| a.id.cmp(&b.id)));
    values
}
pub fn read_memory(root: &Path, id: &str) -> Result<ProjectMemory, MemoryError> {
    canonical_id(id)?;
    list_memories(root)
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| MemoryError::NotFound(id.into()))
}
pub fn memory_digest(root: &Path) -> MemoryDigest {
    let all = list_memories(root);
    let mut recent = all
        .iter()
        .filter(|m| m.status == MemoryStatus::Active && !m.malformed)
        .map(ProjectMemorySummary::from)
        .collect::<Vec<_>>();
    recent.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    recent.truncate(5);
    MemoryDigest {
        total: all.len(),
        active: all
            .iter()
            .filter(|m| m.status == MemoryStatus::Active)
            .count(),
        recent,
    }
}

pub fn remember_project(
    root: impl AsRef<Path>,
    input: MemoryRememberInput,
) -> Result<MemoryMutation, MemoryError> {
    validate_remember(&input)?;
    let guard = PathGuard::new(root)?;
    if !guard.root().join(KIT_DIR).is_dir() {
        return Err(MemoryError::Invalid(".lmbrain-lite does not exist".into()));
    }
    let repo = resolve_external(guard.root(), &input.repository_path)?;
    for evidence in &input.evidence {
        validate_evidence(&repo.root, &evidence.path)?;
    }
    let now = Local::now().to_rfc3339();
    let mut action = "created".to_string();
    let (id, path, content) = {
        let _lock = WorkspaceLock::acquire(guard.root())?;
        let existing = list_memories(guard.root());
        if let Some(id) = input.memory_id.as_deref() {
            canonical_id(id)?;
        }
        let by_id = input.memory_id.as_deref();
        let matches = existing
            .iter()
            .filter(|m| identity_matches(m, &repo))
            .collect::<Vec<_>>();
        let selected = if let Some(id) = by_id {
            let selected = existing
                .iter()
                .find(|m| m.id == id)
                .ok_or_else(|| MemoryError::NotFound(id.into()))?;
            if selected.malformed {
                return Err(MemoryError::Invalid(format!(
                    "{id} is malformed and cannot be updated"
                )));
            }
            let collisions = matches
                .iter()
                .filter(|memory| memory.id != id)
                .map(|memory| memory.id.as_str())
                .collect::<Vec<_>>();
            if !collisions.is_empty() {
                return Err(MemoryError::Duplicate(format!(
                    "{id} conflicts with {}",
                    collisions.join(", ")
                )));
            }
            Some(selected)
        } else {
            if matches.len() > 1 {
                return Err(MemoryError::Duplicate(
                    matches
                        .iter()
                        .map(|m| m.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
            }
            matches.first().copied()
        };
        if let Some(old) = selected {
            if old.status == MemoryStatus::Archived {
                return Err(MemoryError::Invalid(
                    "archived memories are never reactivated implicitly".into(),
                ));
            }
            action = "updated".into();
            let mut updated = old.clone();
            updated.repository_path = repo.root.to_string_lossy().replace('\\', "/");
            updated.remote_url = repo.remote.clone();
            updated.updated = now.clone();
            updated.last_seen = now.clone();
            updated.encounter_count += 1;
            if let Some(v) = input.relationship {
                updated.relationship = v;
            }
            if let Some(v) = nonblank(input.summary.as_deref()) {
                updated.summary = v.into();
            }
            if let Some(v) = nonblank(input.relevance.as_deref()) {
                updated.relevance = v.into();
            }
            if !input.tags.is_empty() {
                updated.tags = clean_tags(&input.tags);
            }
            updated.encounters.push(encounter(&input, &repo, &now));
            let path = guard.root().join(&old.path);
            let text = render_memory(&updated);
            atomic_write(&path, &text)?;
            (updated.id.clone(), path, text)
        } else {
            let relationship = input.relationship.ok_or_else(|| {
                MemoryError::Invalid("relationship is required when creating".into())
            })?;
            let summary = nonblank(input.summary.as_deref())
                .ok_or_else(|| MemoryError::Invalid("summary is required when creating".into()))?
                .to_string();
            let relevance = nonblank(input.relevance.as_deref())
                .ok_or_else(|| MemoryError::Invalid("relevance is required when creating".into()))?
                .to_string();
            let id = next_id(&existing);
            let name = repo
                .root
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or("Repository")
                .to_string();
            let memory = ProjectMemory {
                id: id.clone(),
                schema_version: 1,
                name: name.clone(),
                status: MemoryStatus::Active,
                relationship,
                repository_path: repo.root.to_string_lossy().replace('\\', "/"),
                remote_url: repo.remote.clone(),
                created: now.clone(),
                updated: now.clone(),
                last_seen: now.clone(),
                encounter_count: 1,
                tags: clean_tags(&input.tags),
                encounters: vec![encounter(&input, &repo, &now)],
                summary,
                relevance,
                body: String::new(),
                path: format!(".lmbrain-lite/memory/projects/{id}-{}.md", slug(&name)),
                available: true,
                malformed: false,
            };
            let path = guard.root().join(&memory.path);
            let text = render_memory(&memory);
            atomic_write(&path, &text)?;
            (id, path, text)
        }
    };
    log_append(
        guard.root(),
        &input.by,
        Some(&id),
        "memory",
        &format!("{action} project memory"),
    )
    .map_err(|e| MemoryError::Invalid(e.to_string()))?;
    let memory = parse_memory(guard.root(), &path);
    let _ = content;
    Ok(MemoryMutation {
        action,
        id,
        path: relative(guard.root(), &path),
        memory,
    })
}

pub fn archive_memory(
    root: impl AsRef<Path>,
    id: &str,
    reason: &str,
    actor: &str,
) -> Result<MemoryMutation, MemoryError> {
    canonical_id(id)?;
    if reason.trim().is_empty() || actor.trim().is_empty() {
        return Err(MemoryError::Invalid("reason and actor are required".into()));
    }
    let guard = PathGuard::new(root)?;
    let (path, changed);
    {
        let _lock = WorkspaceLock::acquire(guard.root())?;
        let current = read_memory(guard.root(), id)?;
        if current.malformed {
            return Err(MemoryError::Invalid(format!(
                "{id} is malformed and cannot be archived"
            )));
        }
        path = guard.root().join(&current.path);
        changed = current.status == MemoryStatus::Active;
        if changed {
            let mut updated = current;
            updated.status = MemoryStatus::Archived;
            updated.updated = Local::now().to_rfc3339();
            updated.encounters.push(MemoryEncounter {
                timestamp: updated.updated.clone(),
                trigger: MemoryTrigger::Explicit,
                actor: actor.trim().into(),
                context: Some(format!("Archived: {}", reason.trim())),
                commit: None,
                branch: None,
                dirty: false,
                observation: format!("Archived: {}", reason.trim()),
                evidence: vec![],
            });
            atomic_write(&path, &render_memory(&updated))?;
        }
    }
    if changed {
        log_append(
            guard.root(),
            actor,
            Some(id),
            "memory",
            "archived project memory",
        )
        .map_err(|e| MemoryError::Invalid(e.to_string()))?;
    }
    let memory = parse_memory(guard.root(), &path);
    Ok(MemoryMutation {
        action: if changed {
            "archived".into()
        } else {
            "unchanged".into()
        },
        id: id.into(),
        path: memory.path.clone(),
        memory,
    })
}

#[derive(Debug)]
struct ExternalRepo {
    root: PathBuf,
    remote: Option<String>,
    commit: Option<String>,
    branch: Option<String>,
    dirty: bool,
}
fn resolve_external(workspace: &Path, supplied: &str) -> Result<ExternalRepo, MemoryError> {
    let p = Path::new(supplied.trim());
    if supplied.trim().is_empty() || !p.is_absolute() || !p.is_dir() {
        return Err(MemoryError::External(
            "repository_path must be an existing absolute directory".into(),
        ));
    }
    let top = git(p, ["rev-parse", "--show-toplevel"])?;
    let root = clean_path(&PathBuf::from(top.trim()).canonicalize()?);
    if root == clean_path(&workspace.canonicalize()?) {
        return Err(MemoryError::External(
            "the current workspace cannot be remembered".into(),
        ));
    }
    let remote = git_optional(&root, ["remote", "get-url", "origin"])?
        .map(|v| normalize_remote(&v))
        .transpose()?;
    let commit = git_optional(&root, ["rev-parse", "HEAD"])?;
    let branch = git_optional(&root, ["symbolic-ref", "--short", "-q", "HEAD"])?;
    let dirty = !git(&root, ["status", "--porcelain"])?.trim().is_empty();
    Ok(ExternalRepo {
        root,
        remote,
        commit,
        branch,
        dirty,
    })
}
fn git(path: &Path, args: impl IntoIterator<Item = &'static str>) -> Result<String, MemoryError> {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .map_err(|e| MemoryError::External(format!("git unavailable: {e}")))?;
    if !out.status.success() {
        return Err(MemoryError::External("path is not a Git repository".into()));
    }
    let value = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if value.len() > 8192 {
        return Err(MemoryError::External("git metadata exceeds limit".into()));
    }
    Ok(value)
}
fn git_optional(
    path: &Path,
    args: impl IntoIterator<Item = &'static str>,
) -> Result<Option<String>, MemoryError> {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .map_err(|e| MemoryError::External(format!("git unavailable: {e}")))?;
    if !out.status.success() {
        return Ok(None);
    }
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok((!v.is_empty()).then_some(v))
}
fn normalize_remote(raw: &str) -> Result<String, MemoryError> {
    let v = raw.trim();
    if v.len() > 2048 || v.contains('?') || v.contains('#') || v.contains(char::is_whitespace) {
        return Err(MemoryError::Invalid("unsafe remote URL".into()));
    }
    let lower = v
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase();
    let identity = if let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        if rest.contains('@') {
            return Err(MemoryError::Invalid(
                "remote credentials are not allowed".into(),
            ));
        }
        rest.to_string()
    } else if let Some(rest) = lower.strip_prefix("ssh://") {
        let (user_host, path) = rest
            .split_once('/')
            .ok_or_else(|| MemoryError::Invalid("remote URL is incomplete".into()))?;
        let host = if let Some((user, host)) = user_host.split_once('@') {
            if user != "git" {
                return Err(MemoryError::Invalid(
                    "remote credentials are not allowed".into(),
                ));
            }
            host
        } else {
            user_host
        };
        format!("{}/{}", host.trim_end_matches(':'), path)
    } else if let Some((user, rest)) = lower.split_once('@') {
        if user != "git" {
            return Err(MemoryError::Invalid(
                "remote credentials are not allowed".into(),
            ));
        }
        let (host, path) = rest
            .split_once(':')
            .ok_or_else(|| MemoryError::Invalid("remote URL is incomplete".into()))?;
        format!("{host}/{path}")
    } else {
        lower
    };
    if identity.is_empty() || !identity.contains('/') {
        return Err(MemoryError::Invalid("remote URL is incomplete".into()));
    }
    Ok(identity.trim_end_matches('/').to_string())
}
fn validate_evidence(root: &Path, value: &str) -> Result<(), MemoryError> {
    let raw = value.trim();
    if raw.is_empty() {
        return Err(MemoryError::Invalid("evidence path is required".into()));
    }
    if raw.split(['/', '\\']).any(|s| s == "..") {
        return Err(MemoryError::Invalid(
            "evidence path must not traverse parents".into(),
        ));
    }
    let p = Path::new(raw);
    if p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::Prefix(_) | Component::RootDir | Component::ParentDir
            )
        })
    {
        return Err(MemoryError::Invalid(
            "evidence path must be relative".into(),
        ));
    }
    let canonical = clean_path(
        &root
            .join(p)
            .canonicalize()
            .map_err(|_| MemoryError::Invalid("evidence path does not exist".into()))?,
    );
    if !canonical.starts_with(root) || !canonical.is_file() {
        return Err(MemoryError::Invalid(
            "evidence path escapes repository".into(),
        ));
    }
    Ok(())
}
fn identity_matches(m: &ProjectMemory, repo: &ExternalRepo) -> bool {
    if let (Some(a), Some(b)) = (m.remote_url.as_deref(), repo.remote.as_deref()) {
        return a == b;
    }
    Path::new(&m.repository_path)
        .canonicalize()
        .ok()
        .map(|path| clean_path(&path))
        .as_ref()
        == Some(&repo.root)
}
fn encounter(input: &MemoryRememberInput, repo: &ExternalRepo, now: &str) -> MemoryEncounter {
    MemoryEncounter {
        timestamp: now.into(),
        trigger: input.trigger,
        actor: input.by.trim().into(),
        context: input
            .context
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .map(str::to_string),
        commit: repo.commit.clone(),
        branch: repo.branch.clone(),
        dirty: repo.dirty,
        observation: input.observation.trim().into(),
        evidence: input
            .evidence
            .iter()
            .map(|x| MemoryEvidence {
                path: x.path.trim().replace('\\', "/"),
                note: x.note.trim().into(),
            })
            .collect(),
    }
}
fn validate_remember(i: &MemoryRememberInput) -> Result<(), MemoryError> {
    if i.repository_path.trim().is_empty()
        || i.observation.trim().is_empty()
        || i.evidence.is_empty()
        || i.by.trim().is_empty()
    {
        return Err(MemoryError::Invalid(
            "repository_path, observation, evidence, and by are required".into(),
        ));
    }
    if i.evidence.iter().any(|e| e.note.trim().is_empty()) {
        return Err(MemoryError::Invalid("evidence notes are required".into()));
    }
    Ok(())
}
fn parse_memory(root: &Path, path: &Path) -> ProjectMemory {
    let fallback = path
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("MALFORMED")
        .split('-')
        .take(2)
        .collect::<Vec<_>>()
        .join("-");
    let rel = relative(root, path);
    let bad = || ProjectMemory {
        id: fallback.clone(),
        schema_version: 1,
        name: "Malformed memory".into(),
        status: MemoryStatus::Active,
        relationship: MemoryRelationship::Other,
        repository_path: String::new(),
        remote_url: None,
        created: String::new(),
        updated: String::new(),
        last_seen: String::new(),
        encounter_count: 0,
        tags: vec![],
        encounters: vec![],
        summary: String::new(),
        relevance: String::new(),
        body: String::new(),
        path: rel.clone(),
        available: false,
        malformed: true,
    };
    let Ok(source) = fs::read_to_string(path) else {
        return bad();
    };
    let Ok(doc) = Document::parse(&source) else {
        return bad();
    };
    let id = doc.value("id").unwrap_or_default();
    let status = doc.value("status").as_deref().and_then(MemoryStatus::parse);
    let relationship = doc
        .value("relationship")
        .as_deref()
        .and_then(MemoryRelationship::parse);
    let repo = doc.value("repository_path").unwrap_or_default();
    let name = doc.value("name").unwrap_or_default();
    if canonical_id(&id).is_err()
        || status.is_none()
        || relationship.is_none()
        || repo.trim().is_empty()
        || name.trim().is_empty()
    {
        return bad();
    };
    let (encounters, encounters_valid) = parse_encounters(&doc);
    let evidence_ok = encounters
        .iter()
        .all(|e| e.evidence.iter().all(|x| valid_stored_evidence(&x.path)));
    let count = doc
        .value("encounter_count")
        .and_then(|v| v.parse().ok())
        .unwrap_or(encounters.len());
    ProjectMemory {
        id,
        schema_version: doc
            .value("schema_version")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1),
        name,
        status: status.unwrap(),
        relationship: relationship.unwrap(),
        repository_path: repo.clone(),
        remote_url: doc
            .value("remote_url")
            .and_then(|v| normalize_remote(&v).ok()),
        created: doc.value("created").unwrap_or_default(),
        updated: doc.value("updated").unwrap_or_default(),
        last_seen: doc.value("last_seen").unwrap_or_default(),
        encounter_count: count,
        tags: doc.string_array("tags"),
        encounters,
        summary: section(&doc.body, "Summary"),
        relevance: section(&doc.body, "Relevance"),
        body: doc.body,
        path: rel,
        available: Path::new(&repo).is_dir(),
        malformed: !encounters_valid || !evidence_ok,
    }
}
fn parse_encounters(doc: &Document) -> (Vec<MemoryEncounter>, bool) {
    let fields = doc.fields();
    let Some(items) = fields.get("encounters").and_then(Value::as_array) else {
        return (Vec::new(), false);
    };
    let mut parsed = Vec::with_capacity(items.len());
    let mut valid = true;
    for item in items {
        let Some(object) = item.as_object() else {
            valid = false;
            continue;
        };
        let get = |key: &str| object.get(key).and_then(Value::as_str).map(str::to_string);
        let Some(timestamp) = get("timestamp") else {
            valid = false;
            continue;
        };
        let Some(trigger) = get("trigger").as_deref().and_then(MemoryTrigger::parse) else {
            valid = false;
            continue;
        };
        let Some(actor) = get("actor") else {
            valid = false;
            continue;
        };
        let Some(observation) = get("observation") else {
            valid = false;
            continue;
        };
        let Some(dirty) = object.get("dirty").and_then(Value::as_bool) else {
            valid = false;
            continue;
        };
        let Some(evidence_items) = object.get("evidence").and_then(Value::as_array) else {
            valid = false;
            continue;
        };
        let mut evidence = Vec::with_capacity(evidence_items.len());
        for item in evidence_items {
            let Some(evidence_object) = item.as_object() else {
                valid = false;
                continue;
            };
            let Some(path) = evidence_object.get("path").and_then(Value::as_str) else {
                valid = false;
                continue;
            };
            let Some(note) = evidence_object.get("note").and_then(Value::as_str) else {
                valid = false;
                continue;
            };
            if path.trim().is_empty() || note.trim().is_empty() {
                valid = false;
                continue;
            }
            evidence.push(MemoryEvidence {
                path: path.into(),
                note: note.into(),
            });
        }
        parsed.push(MemoryEncounter {
            timestamp,
            trigger,
            actor,
            context: get("context"),
            commit: get("commit"),
            branch: get("branch"),
            dirty,
            observation,
            evidence,
        });
    }
    (parsed, valid)
}
fn render_memory(m: &ProjectMemory) -> String {
    let remote = m
        .remote_url
        .as_ref()
        .map(|s| format!("remote_url: {}\n", q(s)))
        .unwrap_or_default();
    let tags = format!(
        "[{}]",
        m.tags.iter().map(|x| q(x)).collect::<Vec<_>>().join(", ")
    );
    let encounters = m
        .encounters
        .iter()
        .map(render_encounter)
        .collect::<String>();
    format!("---\nid: {}\nschema_version: {}\nname: {}\nstatus: {}\nrelationship: {}\nrepository_path: {}\n{}created: {}\nupdated: {}\nlast_seen: {}\nencounter_count: {}\ntags: {}\nencounters:\n{}---\n# {}\n\n## Summary\n\n{}\n\n## Relevance\n\n{}\n",m.id,m.schema_version,q(&m.name),serde_json::to_string(&m.status).unwrap().trim_matches('"'),serde_json::to_string(&m.relationship).unwrap().trim_matches('"'),q(&m.repository_path),remote,q(&m.created),q(&m.updated),q(&m.last_seen),m.encounter_count,tags,encounters,m.name,m.summary,m.relevance)
}
fn render_encounter(e: &MemoryEncounter) -> String {
    let mut s = format!(
        "  - timestamp: {}\n    trigger: {}\n    actor: {}\n",
        q(&e.timestamp),
        serde_json::to_string(&e.trigger).unwrap().trim_matches('"'),
        q(&e.actor)
    );
    for (k, v) in [
        ("context", e.context.as_deref()),
        ("commit", e.commit.as_deref()),
        ("branch", e.branch.as_deref()),
    ] {
        if let Some(v) = v {
            s.push_str(&format!("    {k}: {}\n", q(v)));
        }
    }
    s.push_str(&format!(
        "    dirty: {}\n    observation: {}\n",
        e.dirty,
        q(&e.observation)
    ));
    if e.evidence.is_empty() {
        s.push_str("    evidence: []\n");
    } else {
        s.push_str("    evidence:\n");
    }
    for x in &e.evidence {
        s.push_str(&format!(
            "      - path: {}\n        note: {}\n",
            q(&x.path),
            q(&x.note)
        ));
    }
    s
}
fn memory_files(root: &Path) -> Vec<PathBuf> {
    let dir = root.join(MEMORY_DIR);
    let Ok(items) = fs::read_dir(dir) else {
        return vec![];
    };
    items
        .flatten()
        .map(|x| x.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("md"))
        .collect()
}
fn canonical_id(id: &str) -> Result<(), MemoryError> {
    let rest = id
        .strip_prefix("MEM-")
        .ok_or_else(|| MemoryError::Invalid("memory_id must be MEM-NNN".into()))?;
    if rest.len() < 3 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return Err(MemoryError::Invalid("memory_id must be MEM-NNN".into()));
    }
    Ok(())
}
fn next_id(items: &[ProjectMemory]) -> String {
    format!(
        "MEM-{:03}",
        items
            .iter()
            .filter_map(|m| m.id.strip_prefix("MEM-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1
    )
}
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
fn section(body: &str, name: &str) -> String {
    let marker = format!("## {name}");
    body.split(&marker)
        .nth(1)
        .and_then(|s| s.split("\n## ").next())
        .unwrap_or("")
        .trim()
        .to_string()
}
fn q(s: &str) -> String {
    serde_json::to_string(s.trim()).unwrap()
}
fn slug(s: &str) -> String {
    let x: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    x.trim_matches('-').chars().take(72).collect()
}
fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for t in tags {
        let x = t.trim();
        if !x.is_empty() {
            out.insert(x.to_string());
        }
    }
    out.into_iter().collect()
}
fn nonblank(s: Option<&str>) -> Option<&str> {
    s.filter(|x| !x.trim().is_empty())
}
pub(crate) fn valid_stored_evidence(p: &str) -> bool {
    !p.trim().is_empty() && !Path::new(p).is_absolute() && !p.split(['/', '\\']).any(|s| s == "..")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn git_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        Command::new("git")
            .arg("init")
            .arg(dir.path())
            .output()
            .unwrap();
        fs::write(dir.path().join("README.md"), "evidence\n").unwrap();
        dir
    }
    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".lmbrain-lite")).unwrap();
        fs::write(dir.path().join(".lmbrain-lite/VERSION"), "0.2.2\n").unwrap();
        dir
    }
    fn input(repo: &Path) -> MemoryRememberInput {
        MemoryRememberInput {
            repository_path: repo.to_string_lossy().into(),
            memory_id: None,
            relationship: Some(MemoryRelationship::Integration),
            summary: Some("External host.".into()),
            relevance: Some("It integrates with this project.".into()),
            observation: "It documents discovery.".into(),
            evidence: vec![MemoryEvidence {
                path: "README.md".into(),
                note: "documents discovery".into(),
            }],
            tags: vec!["host".into()],
            context: Some("M-01/T-01".into()),
            trigger: MemoryTrigger::Explicit,
            by: "lead".into(),
        }
    }
    #[test]
    fn creates_updates_and_rejects_workspace_or_evidence_escapes() {
        let ws = workspace();
        let repo = git_repo();
        let first = remember_project(ws.path(), input(repo.path())).unwrap();
        assert_eq!(first.id, "MEM-001");
        assert_eq!(first.memory.encounter_count, 1);
        let second = remember_project(ws.path(), input(repo.path())).unwrap();
        assert_eq!(second.action, "updated");
        assert_eq!(second.memory.encounter_count, 2);
        let mut bad = input(repo.path());
        bad.evidence[0].path = "../README.md".into();
        assert!(matches!(
            remember_project(ws.path(), bad),
            Err(MemoryError::Invalid(_))
        ));
        let mut own = input(ws.path());
        own.evidence[0].path = ".lmbrain-lite/VERSION".into();
        assert!(matches!(
            remember_project(ws.path(), own),
            Err(MemoryError::External(_))
        ));
    }
    #[test]
    fn normalizes_https_and_scp_remote_identity() {
        assert_eq!(
            normalize_remote("https://github.com/Example/Repo.git").unwrap(),
            "github.com/example/repo"
        );
        assert_eq!(
            normalize_remote("git@github.com:example/repo.git").unwrap(),
            "github.com/example/repo"
        );
        assert!(normalize_remote("https://user:token@github.com/example/repo.git").is_err());
    }

    #[test]
    fn malformed_encounters_and_explicit_collisions_refuse_without_rewrite() {
        let ws = workspace();
        let repo = git_repo();
        let first = remember_project(ws.path(), input(repo.path())).unwrap();
        let path = ws.path().join(&first.path);
        let original = fs::read_to_string(&path).unwrap();
        let malformed = original.replace("    observation:", "    missing_observation:");
        fs::write(&path, malformed).unwrap();
        let listed = list_memories(ws.path());
        assert!(
            listed[0].malformed,
            "malformed encounter must remain visible"
        );
        let mut update = input(repo.path());
        update.memory_id = Some("MEM-001".into());
        assert!(matches!(
            remember_project(ws.path(), update),
            Err(MemoryError::Invalid(_))
        ));
        assert!(matches!(
            archive_memory(ws.path(), "MEM-001", "stale", "lead"),
            Err(MemoryError::Invalid(_))
        ));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            original.replace("    observation:", "    missing_observation:")
        );

        fs::write(&path, original).unwrap();
        let original = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            original.replace("path: \"README.md\"", "path: \"../README.md\""),
        )
        .unwrap();
        let invalid_codes = crate::build_diagnostics(ws.path())
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();
        assert!(invalid_codes.contains(&"memory-evidence-invalid".into()));
        fs::write(&path, original).unwrap();
        let duplicate_path = path.with_file_name("MEM-002-copy.md");
        fs::write(
            &duplicate_path,
            fs::read_to_string(&path)
                .unwrap()
                .replace("MEM-001", "MEM-002"),
        )
        .unwrap();
        let mut explicit = input(repo.path());
        explicit.memory_id = Some("MEM-001".into());
        assert!(matches!(
            remember_project(ws.path(), explicit),
            Err(MemoryError::Duplicate(_))
        ));
        let codes = crate::build_diagnostics(ws.path())
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();
        assert!(codes.contains(&"memory-identity-duplicate".into()));
    }

    #[test]
    fn archive_is_idempotent_and_logs_only_the_transition() {
        let ws = workspace();
        let repo = git_repo();
        let created = remember_project(ws.path(), input(repo.path())).unwrap();
        let archived =
            archive_memory(ws.path(), &created.id, "no longer relevant", "lead").unwrap();
        assert_eq!(archived.action, "archived");
        let log_count = crate::log_read(ws.path(), None).len();
        let retry = archive_memory(ws.path(), &created.id, "no longer relevant", "lead").unwrap();
        assert_eq!(retry.action, "unchanged");
        assert_eq!(crate::log_read(ws.path(), None).len(), log_count);
    }
}
