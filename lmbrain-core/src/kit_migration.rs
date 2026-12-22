//! Realign a project's `.lmbrain-lite/` with the kit the app bundles.
//!
//! The rules are the ones `UPGRADING.md` already states, because that file is
//! the kit's own contract with the operator: a short list of kit-owned files
//! that may be replaced wholesale, and a shorter list that must never be
//! touched. Everything here follows from those two lists.
//!
//! A baseline of digests, recorded when the kit was installed, is what makes
//! the difference between "this file is simply older than the bundled one" and
//! "the operator edited this on purpose". Without it every difference would look
//! the same and a migration would quietly discard work.

use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{lite::KIT_DIR, mutation_lock::WorkspaceLock, path::PathGuard};

#[derive(Debug, Error)]
pub enum KitMigrationError {
    #[error("preflight failed: {0}")]
    Preflight(String),
    #[error("the migration changed since the preview: expected {expected}, current {current}")]
    Stale { expected: String, current: String },
    #[error("a kit migration requires explicit operator confirmation")]
    ConfirmationRequired,
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Files the kit owns. `UPGRADING.md` lists exactly these; `VERSION` is written
/// last, once every other write has succeeded.
const KIT_OWNED_FILES: &[&str] = &[
    "AGENT.md",
    "WRITING.md",
    "OPERATOR.md",
    "README.md",
    "UPGRADING.md",
    "CHANGELOG.md",
    ".gitignore",
    ".gitattributes",
];

/// Directories whose README the kit owns. The pages beside them belong to the
/// project and are never touched.
const KIT_OWNED_READMES: &[&str] = &[
    "mcp/README.md",
    "milestones/README.md",
    "knowledge/README.md",
    "skills/README.md",
    "design/README.md",
    "reports/README.md",
    "memory/README.md",
];

/// Everything the project owns. A path here must never appear in a plan, no
/// matter what the bundled kit contains. `ROADMAP.md` is generated from the
/// milestones, so replacing it would discard real state.
const PROTECTED: &[&str] = &[
    "PROJECT.md",
    "ROADMAP.md",
    "LOG.md",
    "NOTE.md",
    "HARNESSES.json",
    "reports/lmbrain-kit-feedback.md",
    "look/shots.json",
    "look/checklist.md",
    "look/ART-DIRECTION.md",
];

const BASELINE_FILE: &str = ".kit-baseline.json";

/// Kit-owned files that an earlier kit shipped and 1.0.0 retired together with
/// the app-side sub-agent dispatch (#29). A migration deletes the project copy
/// when the bundled kit no longer ships the file.
const RETIRED_FILES: &[&str] = &[
    "templates/subagent-brief.md",
    "templates/carve-out-prompt.md",
];

/// The folder of the request files of the app-side sub-agent dispatch, which
/// 1.0.0 removed (#29). A migration deletes it, unless a request is still in
/// flight: then the operator closes that request first.
const RETIRED_REQUESTS_DIR: &str = "subagents";

/// The front matter value of `source` that marks a skill that the kit ships.
/// The kit owns these skills. The project owns each other skill.
pub const KIT_SKILL_SOURCE: &str = "kit";

/// The plan removes this path instead of writing it.
pub const ACTION_DELETE: &str = "delete";

/// The workspace copy still matches what the kit shipped; realignment is lossless.
pub const CLASS_KIT_OWNED: &str = "kit-owned";
/// The workspace copy was edited after installation; realignment discards it.
pub const CLASS_KIT_OWNED_MODIFIED: &str = "kit-owned-modified";
/// No baseline covers this file, so a local edit cannot be ruled out.
pub const CLASS_KIT_OWNED_UNVERIFIED: &str = "kit-owned-unverified";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct KitMigrationItem {
    pub path: String,
    /// `add` when the project does not have the file, `update` when it differs,
    /// `delete` when the kit retired the path.
    pub action: String,
    pub classification: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct KitMigrationPreview {
    pub from_version: String,
    pub to_version: String,
    /// Identifies this exact plan. `kit_migrate` refuses a digest it did not
    /// produce, so a plan the operator never saw cannot be applied.
    pub digest: String,
    pub items: Vec<KitMigrationItem>,
    /// Kit-owned files whose content no longer matches what the kit shipped.
    /// Realigning them discards a local edit.
    pub locally_modified: Vec<String>,
    pub can_migrate: bool,
    pub blocker_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct KitMigrationResult {
    pub previous_version: String,
    pub current_version: String,
    pub updated_items: Vec<String>,
    /// Workspace-relative path of the kit as it was before the migration.
    pub backed_up_to: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct KitBaseline {
    version: String,
    files: BTreeMap<String, String>,
}

/// The area map of the code analysis, relative to the kit folder.
const CODE_AREAS_FILE: &str = "codebase/areas.json";

struct PlannedWrite {
    item: KitMigrationItem,
    relative: PathBuf,
    content: Vec<u8>,
}

struct PlannedRemoval {
    item: KitMigrationItem,
    relative: PathBuf,
}

struct MigrationPlan {
    preview: KitMigrationPreview,
    writes: Vec<PlannedWrite>,
    removals: Vec<PlannedRemoval>,
    /// Log lines to append once the migration is live, one per deletion that
    /// removes project history from the working tree.
    log: Vec<String>,
}

// ─── Helpers ──────────────────────────────────────────────────────

/// The bytes with CRLF line endings changed to LF. Git can check the kit out
/// with CRLF (`core.autocrlf`), and that is not a local edit.
fn normalized(bytes: &[u8]) -> Cow<'_, [u8]> {
    if !bytes.windows(2).any(|pair| pair == b"\r\n") {
        return Cow::Borrowed(bytes);
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' && bytes.get(index + 1) == Some(&b'\n') {
            index += 1;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    Cow::Owned(out)
}

/// The SHA-256 of a kit file, independent of its line endings.
fn digest(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalized(bytes));
    format!("{:x}", hasher.finalize())
}

/// The digests of each file of each released kit, from the git tags of
/// LMBrain Lite, and of the kit that this build bundles. `scripts/kit-history.mjs`
/// writes the file.
#[derive(Debug, Deserialize)]
struct KitHistory {
    versions: BTreeMap<String, BTreeMap<String, String>>,
}

fn kit_history() -> &'static KitHistory {
    static HISTORY: OnceLock<KitHistory> = OnceLock::new();
    HISTORY.get_or_init(|| {
        serde_json::from_str(include_str!("kit_history.json")).unwrap_or(KitHistory {
            versions: BTreeMap::new(),
        })
    })
}

/// The answer of the kit history for one file: `Some(true)` when the digest
/// is the one of a release, `Some(false)` when releases ship the file with
/// other digests only, `None` when no release ships the file.
fn released_copy(relative: &str, file_digest: &str) -> Option<bool> {
    let mut shipped = false;
    for files in kit_history().versions.values() {
        if let Some(known) = files.get(relative) {
            if known == file_digest {
                return Some(true);
            }
            shipped = true;
        }
    }
    shipped.then_some(false)
}

fn clean_version(raw: String) -> String {
    raw.trim_start_matches('\u{feff}').trim().to_string()
}

fn read_version(kit: &Path) -> Option<String> {
    fs::read_to_string(kit.join("VERSION"))
        .ok()
        .map(clean_version)
}

/// Resolve a bundled kit path that may or may not already point inside
/// `.lmbrain-lite/`.
fn bundled_kit_dir(bundled_kit_root: &Path) -> PathBuf {
    if bundled_kit_root.join(KIT_DIR).exists() {
        bundled_kit_root.join(KIT_DIR)
    } else {
        bundled_kit_root.to_path_buf()
    }
}

/// Every relative path the kit owns, as the bundled kit actually ships them.
/// Templates are enumerated rather than listed, so a template added in a later
/// kit is picked up without touching this file.
fn kit_owned_paths(bundled: &Path) -> Vec<String> {
    let mut paths: Vec<String> = KIT_OWNED_FILES
        .iter()
        .chain(KIT_OWNED_READMES.iter())
        .filter(|name| bundled.join(name).is_file())
        .map(|name| (*name).to_string())
        .collect();

    if let Ok(entries) = fs::read_dir(bundled.join("templates")) {
        let mut templates: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_file())
            .map(|entry| format!("templates/{}", entry.file_name().to_string_lossy()))
            .collect();
        templates.sort();
        paths.extend(templates);
    }
    let mut profile_templates = Vec::new();
    collect_tree(bundled, "profiles", &mut profile_templates);
    paths.extend(profile_templates);
    paths.retain(|path| !is_protected(path));
    paths
}

fn collect_tree(root: &Path, relative: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let path = format!("{relative}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            collect_tree(root, &path, out);
        } else if entry.path().is_file() {
            out.push(path);
        }
    }
    out.sort();
}

/// Source and destination pairs for the active profile. Profile templates stay
/// available in every kit; their operational copies exist only in gamedev kits.
fn profile_owned_paths(
    bundled: &Path,
    profile: &crate::profile::KitProfile,
) -> Vec<(String, String)> {
    if profile.profile != "gamedev" {
        return Vec::new();
    }
    let mut pairs = vec![(
        "profiles/gamedev/GAMEDEV.md".to_string(),
        "GAMEDEV.md".to_string(),
    )];
    let mut overlay = Vec::new();
    collect_tree(bundled, "profiles/gamedev/overlay", &mut overlay);
    pairs.extend(overlay.into_iter().map(|source| {
        let destination = source
            .trim_start_matches("profiles/gamedev/overlay/")
            .to_string();
        (source, destination)
    }));
    let engine_root = format!("profiles/gamedev/engines/{}", profile.engine);
    let mut engine = Vec::new();
    collect_tree(bundled, &engine_root, &mut engine);
    pairs.extend(engine.into_iter().map(|source| {
        let destination = source
            .trim_start_matches(&format!("{engine_root}/"))
            .to_string();
        (source, destination)
    }));
    pairs
}

pub fn is_protected(relative: &str) -> bool {
    let normalized = relative.replace('\\', "/");
    PROTECTED.contains(&normalized.as_str())
        || normalized.starts_with("milestones/M-")
        // Only the READMEs under these directories are kit-owned; the pages and
        // runbooks beside them are the project's.
        || (normalized.starts_with("knowledge/") && !normalized.ends_with("/README.md"))
        || (normalized.starts_with("skills/") && !normalized.ends_with("/README.md"))
        || (normalized.starts_with("reports/") && !normalized.ends_with("/README.md"))
        || (normalized.starts_with("design/") && !normalized.ends_with("/README.md"))
        || (normalized.starts_with("memory/") && normalized != "memory/README.md")
        // Profile selection and project-owned game material.
        || normalized == "PROFILE.json"
        || normalized == "scenes.md"
        || normalized == "budgets.json"
        || normalized.starts_with("assets/")
        || normalized.starts_with("look/references/")
        || normalized.starts_with("look/approved/")
        || normalized.starts_with("look/captures/")
        || normalized.starts_with("look/reviews/")
        // The area map, the snapshots, the notes and the metrics.
        || normalized.starts_with("codebase/")
}

/// True when the text starts with front matter that has `source: kit`.
pub fn has_kit_skill_marker(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut lines = text.lines();
    if lines
        .next()
        .map(|line| line.trim_start_matches('\u{feff}').trim())
        != Some("---")
    {
        return false;
    }
    for line in lines {
        if line.trim_end() == "---" {
            return false;
        }
        if front_matter_value(line, "source").as_deref() == Some(KIT_SKILL_SOURCE) {
            return true;
        }
    }
    false
}

/// True for a skill that the kit ships: a file in `skills/`, not the README,
/// whose kit copy has the marker. A migration treats it as a kit-owned file.
fn is_kit_skill(relative: &str, kit_copy: &[u8]) -> bool {
    let normalized = relative.replace('\\', "/");
    normalized.starts_with("skills/")
        && !normalized.ends_with("/README.md")
        && has_kit_skill_marker(kit_copy)
}

/// `is_protected`, except for a skill that the kit ships.
fn is_project_owned(relative: &str, kit_copy: &[u8]) -> bool {
    is_protected(relative) && !is_kit_skill(relative, kit_copy)
}

fn load_baseline(kit: &Path) -> Option<KitBaseline> {
    serde_json::from_slice(&fs::read(kit.join(BASELINE_FILE)).ok()?).ok()
}

fn build_baseline(
    bundled: &Path,
    version: &str,
    profile: &crate::profile::KitProfile,
) -> KitBaseline {
    let mut files = BTreeMap::new();
    let base = kit_owned_paths(bundled)
        .into_iter()
        .map(|path| (path.clone(), path));
    for (source, relative) in base.chain(profile_owned_paths(bundled, profile)) {
        let Ok(bytes) = fs::read(bundled.join(&source)) else {
            continue;
        };
        if !is_project_owned(&relative, &bytes) {
            files.insert(relative, digest(&bytes));
        }
    }
    KitBaseline {
        version: version.to_string(),
        files,
    }
}

fn plan_digest(from: &str, to: &str, items: &[KitMigrationItem]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(from.as_bytes());
    hasher.update(b"->");
    hasher.update(to.as_bytes());
    for item in items {
        hasher.update(item.path.as_bytes());
        hasher.update(item.action.as_bytes());
        hasher.update(item.classification.as_bytes());
    }
    format!("{:x}", hasher.finalize())
}

/// Decide whether replacing this file is lossless, destructive, or unknowable.
///
/// A file is a pristine kit copy when it matches the baseline of the project,
/// or the copy of any released kit. The second test keeps the plan right
/// after a manual or agent migration, which does not write the baseline.
///
/// `source` is the path of the file in the kit. For a profile file, the kit
/// history has the file at this path, not at the path in the project.
fn classify(
    project_file: &Path,
    relative: &str,
    source: &str,
    baseline: Option<&KitBaseline>,
) -> &'static str {
    let Ok(bytes) = fs::read(project_file) else {
        return CLASS_KIT_OWNED_UNVERIFIED;
    };
    let file_digest = digest(&bytes);
    let baseline_digest = baseline.and_then(|baseline| baseline.files.get(relative));
    if baseline_digest == Some(&file_digest) {
        return CLASS_KIT_OWNED;
    }
    let released = match (
        released_copy(relative, &file_digest),
        released_copy(source, &file_digest),
    ) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), _) | (_, Some(false)) => Some(false),
        (None, None) => None,
    };
    match released {
        Some(true) => CLASS_KIT_OWNED,
        Some(false) => CLASS_KIT_OWNED_MODIFIED,
        None if baseline_digest.is_some() => CLASS_KIT_OWNED_MODIFIED,
        None => CLASS_KIT_OWNED_UNVERIFIED,
    }
}

fn copy_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// The value of a one-line front matter field, without quotes.
fn front_matter_value(line: &str, key: &str) -> Option<String> {
    let value = line.strip_prefix(key)?.strip_prefix(':')?;
    Some(value.trim().trim_matches(['"', '\'']).to_string())
}

/// The request files in the retired `subagents/` folder: how many there are,
/// and which of them are still in flight. A request is in flight while its
/// state is `dispatched`, which includes one that is `awaiting_review`. The
/// module that owned this format is gone, so the migration reads the front
/// matter itself.
fn retired_requests(dir: &Path) -> (usize, Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, Vec::new());
    };
    let mut total = 0;
    let mut active = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if !id.starts_with("SA-") || path.extension().and_then(|ext| ext.to_str()) != Some("md") {
            continue;
        }
        total += 1;
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut lines = text.lines();
        if lines
            .next()
            .map(|line| line.trim_start_matches('\u{feff}').trim())
            != Some("---")
        {
            continue;
        }
        let mut dispatched = false;
        let mut awaiting_review = false;
        for line in lines {
            if line.trim_end() == "---" {
                break;
            }
            if let Some(state) = front_matter_value(line, "state") {
                dispatched = state == "dispatched";
            }
            if let Some(flag) = front_matter_value(line, "awaiting_review") {
                awaiting_review = flag == "true";
            }
        }
        if dispatched {
            let state = if awaiting_review {
                "awaiting_review"
            } else {
                "dispatched"
            };
            active.push(format!("{id} ({state})"));
        }
    }
    active.sort();
    (total, active)
}

// ─── Planning ─────────────────────────────────────────────────────

fn build_plan(
    workspace_root: &Path,
    bundled_kit_root: &Path,
) -> Result<MigrationPlan, KitMigrationError> {
    let guard =
        PathGuard::new(workspace_root).map_err(|e| KitMigrationError::Preflight(e.to_string()))?;
    let project_kit = guard.root().join(KIT_DIR);
    if !project_kit.is_dir() {
        return Err(KitMigrationError::Preflight(format!(
            "{KIT_DIR} does not exist in this workspace"
        )));
    }
    let bundled = bundled_kit_dir(bundled_kit_root);
    if !bundled.is_dir() {
        return Err(KitMigrationError::Preflight(
            "the bundled kit directory does not exist".into(),
        ));
    }

    let from_version = read_version(&project_kit).unwrap_or_else(|| "unknown".into());
    let to_version = read_version(&bundled).ok_or_else(|| {
        KitMigrationError::Preflight("the bundled kit has no readable VERSION".into())
    })?;

    let blocked = |reason: &str| MigrationPlan {
        preview: KitMigrationPreview {
            from_version: from_version.clone(),
            to_version: to_version.clone(),
            digest: plan_digest(&from_version, &to_version, &[]),
            items: Vec::new(),
            locally_modified: Vec::new(),
            can_migrate: false,
            blocker_reason: Some(reason.to_string()),
        },
        writes: Vec::new(),
        removals: Vec::new(),
        log: Vec::new(),
    };

    if project_kit.canonicalize()? == bundled.canonicalize()? {
        return Ok(blocked(
            "the bundled kit resolves to this workspace's own kit",
        ));
    }
    if from_version == to_version {
        return Ok(blocked(
            "this workspace is already on the bundled kit version",
        ));
    }
    // A project kit ahead of the bundled one means the app is behind, not the
    // project. Planning here would overwrite newer kit files with older ones and
    // stamp the older version onto VERSION.
    if let (Ok(from), Ok(to)) = (
        semver::Version::parse(&from_version),
        semver::Version::parse(&to_version),
    ) {
        if from > to {
            return Ok(blocked(
                "this workspace's kit is newer than the bundled one; update the app instead",
            ));
        }
    }

    // The requests of the retired dispatch are project history. One that is
    // still in flight is work in progress, and the operator closes it first.
    let requests_dir = project_kit.join(RETIRED_REQUESTS_DIR);
    let retire_requests = requests_dir.is_dir() && !bundled.join(RETIRED_REQUESTS_DIR).exists();
    let (request_count, active_requests) = if retire_requests {
        retired_requests(&requests_dir)
    } else {
        (0, Vec::new())
    };
    if !active_requests.is_empty() {
        return Ok(blocked(&format!(
            "the sub-agent request {} is still active, and this kit removes the app-side sub-agent dispatch. Close it first: finish its review, then set `state: closed` in its file under {KIT_DIR}/{RETIRED_REQUESTS_DIR}/, or close it in the app version that dispatched it. Then migrate again",
            active_requests.join(", ")
        )));
    }

    let baseline = load_baseline(&project_kit);
    let mut items = Vec::new();
    let mut writes = Vec::new();
    let mut removals = Vec::new();
    let mut log = Vec::new();
    let mut locally_modified = Vec::new();

    let profile = crate::profile::read_profile(guard.root());
    let base = kit_owned_paths(&bundled)
        .into_iter()
        .map(|path| (path.clone(), path));
    for (source, relative) in base.chain(profile_owned_paths(&bundled, &profile)) {
        let bundled_file = bundled.join(&source);
        let project_file = project_kit.join(&relative);
        let Ok(content) = fs::read(&bundled_file) else {
            continue;
        };
        let existing = fs::read(&project_file).ok();
        // Project-owned profile templates fill missing files only. A skill
        // that the kit ships is kit-owned, and the plan can replace it.
        let kit_skill = is_kit_skill(&relative, &content);
        if existing.is_some() && is_protected(&relative) && !kit_skill {
            continue;
        }
        // Only the line endings differ: the file is already the bundled one.
        if existing.as_deref().map(normalized) == Some(normalized(&content)) {
            continue;
        }

        let (action, classification) = match existing {
            None => ("add", CLASS_KIT_OWNED),
            Some(_) => (
                "update",
                classify(&project_file, &relative, &source, baseline.as_ref()),
            ),
        };
        if classification == CLASS_KIT_OWNED_MODIFIED {
            locally_modified.push(relative.clone());
        }

        let description = match (action, classification) {
            ("add", _) => format!("Add {relative}, which this kit does not have yet"),
            (_, CLASS_KIT_OWNED_MODIFIED) if kit_skill => format!(
                "Replace {relative} — the project changed this kit skill and the change would be lost. Merge it with the operator, or keep it as a project skill with a different name"
            ),
            (_, CLASS_KIT_OWNED_MODIFIED) => {
                format!("Replace {relative} — the local copy was edited and the edit would be lost")
            }
            (_, CLASS_KIT_OWNED_UNVERIFIED) => {
                format!("Replace {relative} — no baseline covers it, so a local edit cannot be ruled out")
            }
            _ => format!("Replace {relative} with the bundled copy"),
        };

        let item = KitMigrationItem {
            path: format!("{KIT_DIR}/{relative}"),
            action: action.to_string(),
            classification: classification.to_string(),
            description,
        };
        writes.push(PlannedWrite {
            item: item.clone(),
            relative: PathBuf::from(&relative),
            content,
        });
        items.push(item);
    }

    // The code analysis data is the project's. The kit only gives the empty
    // area map to a workspace that has none.
    if !project_kit.join(CODE_AREAS_FILE).exists() {
        let item = KitMigrationItem {
            path: format!("{KIT_DIR}/{CODE_AREAS_FILE}"),
            action: "add".to_string(),
            classification: CLASS_KIT_OWNED.to_string(),
            description: format!(
                "Add {CODE_AREAS_FILE}, the empty area map of the code analysis. The lead fills it"
            ),
        };
        writes.push(PlannedWrite {
            item: item.clone(),
            relative: PathBuf::from(CODE_AREAS_FILE),
            content: crate::codebase::CodeAreasConfig::empty_text().into_bytes(),
        });
        items.push(item);
    }

    for relative in RETIRED_FILES {
        let project_file = project_kit.join(relative);
        if !project_file.is_file() || bundled.join(relative).exists() {
            continue;
        }
        let classification = classify(&project_file, relative, relative, baseline.as_ref());
        if classification == CLASS_KIT_OWNED_MODIFIED {
            locally_modified.push((*relative).to_string());
        }
        let item = KitMigrationItem {
            path: format!("{KIT_DIR}/{relative}"),
            action: ACTION_DELETE.to_string(),
            classification: classification.to_string(),
            description: format!("Delete {relative}, which the kit no longer ships"),
        };
        removals.push(PlannedRemoval {
            item: item.clone(),
            relative: PathBuf::from(relative),
        });
        items.push(item);
    }

    if retire_requests {
        let plural = if request_count == 1 { "" } else { "s" };
        let item = KitMigrationItem {
            path: format!("{KIT_DIR}/{RETIRED_REQUESTS_DIR}"),
            action: ACTION_DELETE.to_string(),
            classification: CLASS_KIT_OWNED.to_string(),
            description: format!(
                "Delete {RETIRED_REQUESTS_DIR}/ ({request_count} request file{plural}, none active) — the app-side sub-agent dispatch is gone, and git keeps the history"
            ),
        };
        removals.push(PlannedRemoval {
            item: item.clone(),
            relative: PathBuf::from(RETIRED_REQUESTS_DIR),
        });
        items.push(item);
        log.push(format!(
            "kit migration {from_version} -> {to_version} deleted {KIT_DIR}/{RETIRED_REQUESTS_DIR}/ ({request_count} request file{plural}, none active): the app-side sub-agent dispatch was removed; git keeps the history"
        ));
    }

    // VERSION is written last so a partially applied kit never claims to be
    // the new one. It is not offered as an item: it is the consequence, not a
    // choice the operator makes.
    writes.push(PlannedWrite {
        item: KitMigrationItem {
            path: format!("{KIT_DIR}/VERSION"),
            action: "update".into(),
            classification: CLASS_KIT_OWNED.into(),
            description: format!("Set VERSION to {to_version} once every other write succeeded"),
        },
        relative: PathBuf::from("VERSION"),
        content: format!("{to_version}\n").into_bytes(),
    });

    let digest = plan_digest(&from_version, &to_version, &items);
    let can_migrate = !items.is_empty();
    let blocker_reason = if can_migrate {
        None
    } else {
        Some("the kit files already match the bundled kit; only VERSION differs".to_string())
    };

    Ok(MigrationPlan {
        preview: KitMigrationPreview {
            from_version,
            to_version,
            digest,
            items,
            locally_modified,
            can_migrate,
            blocker_reason,
        },
        writes,
        removals,
        log,
    })
}

// ─── Public API ───────────────────────────────────────────────────

/// Record what the kit shipped, so a later migration can tell a local edit from
/// a stale file. Called when the kit is installed and after every migration.
/// Add only files copied by profile selection to the existing baseline.
/// Other project files keep their original release digests.
pub(crate) fn record_profile_baseline(
    workspace_root: &Path,
    added: &[String],
) -> Result<(), KitMigrationError> {
    let guard =
        PathGuard::new(workspace_root).map_err(|e| KitMigrationError::Preflight(e.to_string()))?;
    let root = guard.root();
    let project_kit = root.join(KIT_DIR);
    let mut baseline = load_baseline(&project_kit).unwrap_or_else(|| KitBaseline {
        version: read_version(&project_kit).unwrap_or_default(),
        files: BTreeMap::new(),
    });
    for path in added {
        let path = Path::new(path);
        let relative = path.strip_prefix(root).unwrap_or(path);
        let Ok(relative) = relative.strip_prefix(KIT_DIR) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        // The profile selection copied the file from the kit just now, so a
        // kit skill still has its marker.
        let Ok(bytes) = fs::read(project_kit.join(&relative)) else {
            continue;
        };
        if !is_project_owned(&relative, &bytes) {
            baseline.files.insert(relative, digest(&bytes));
        }
    }
    let content = serde_json::to_vec_pretty(&baseline)
        .map_err(|error| KitMigrationError::Preflight(error.to_string()))?;
    fs::write(project_kit.join(BASELINE_FILE), content)?;
    Ok(())
}

pub fn record_kit_baseline(
    workspace_root: &Path,
    bundled_kit_root: &Path,
) -> Result<(), KitMigrationError> {
    let guard =
        PathGuard::new(workspace_root).map_err(|e| KitMigrationError::Preflight(e.to_string()))?;
    let project_kit = guard.root().join(KIT_DIR);
    if !project_kit.is_dir() {
        return Err(KitMigrationError::Preflight(format!(
            "{KIT_DIR} does not exist in this workspace"
        )));
    }
    let bundled = bundled_kit_dir(bundled_kit_root);
    let version = read_version(&bundled).ok_or_else(|| {
        KitMigrationError::Preflight("the bundled kit has no readable VERSION".into())
    })?;
    let baseline = build_baseline(
        &bundled,
        &version,
        &crate::profile::read_profile(guard.root()),
    );
    let content = serde_json::to_vec_pretty(&baseline)
        .map_err(|error| KitMigrationError::Preflight(error.to_string()))?;
    fs::write(project_kit.join(BASELINE_FILE), content)?;
    Ok(())
}

pub fn kit_migration_preview(
    workspace_root: &Path,
    bundled_kit_root: &Path,
) -> Result<KitMigrationPreview, KitMigrationError> {
    Ok(build_plan(workspace_root, bundled_kit_root)?.preview)
}

/// Apply the previewed migration.
///
/// The whole kit is staged, written and validated before anything replaces the
/// live directory, so a failure part-way leaves the workspace exactly as it was.
/// The previous kit is kept as a sibling directory rather than deleted.
pub fn kit_migrate(
    workspace_root: &Path,
    bundled_kit_root: &Path,
    expected_digest: &str,
    confirmed: bool,
) -> Result<KitMigrationResult, KitMigrationError> {
    if !confirmed {
        return Err(KitMigrationError::ConfirmationRequired);
    }
    let guard =
        PathGuard::new(workspace_root).map_err(|e| KitMigrationError::Preflight(e.to_string()))?;
    let _lock = WorkspaceLock::acquire(guard.root())?;
    let plan = build_plan(guard.root(), bundled_kit_root)?;
    if !plan.preview.can_migrate {
        return Err(KitMigrationError::Preflight(
            plan.preview
                .blocker_reason
                .unwrap_or_else(|| "the migration is blocked".into()),
        ));
    }
    if plan.preview.digest != expected_digest {
        return Err(KitMigrationError::Stale {
            expected: expected_digest.to_string(),
            current: plan.preview.digest,
        });
    }

    let live = guard.root().join(KIT_DIR);
    let stage = guard
        .root()
        .join(format!("{KIT_DIR}-migration-stage-{}", std::process::id()));
    let backup = guard.root().join(format!(
        "{KIT_DIR}-backup-{}",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    if stage.exists() || backup.exists() {
        return Err(KitMigrationError::Preflight(
            "a previous migration left a staging or backup directory behind".into(),
        ));
    }

    copy_tree(&live, &stage).inspect_err(|_| {
        let _ = fs::remove_dir_all(&stage);
    })?;

    let mut updated_items = Vec::new();
    let staged = (|| -> Result<(), KitMigrationError> {
        for write in &plan.writes {
            let relative = write.relative.to_string_lossy().replace('\\', "/");
            // Defence in depth: the planner never emits a protected path, and
            // the writer refuses one anyway.
            let target = stage.join(&write.relative);
            // Project-owned templates and the empty area map can fill a missing
            // file. The planner never emits a replacement of project content.
            // A skill that the kit ships is not project content.
            if is_project_owned(&relative, &write.content) && target.exists() {
                return Err(KitMigrationError::Preflight(format!(
                    "refusing to write the project-owned file {relative}"
                )));
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&target, &write.content)?;
            updated_items.push(write.item.path.clone());
        }
        for removal in &plan.removals {
            let relative = removal.relative.to_string_lossy().replace('\\', "/");
            if is_protected(&relative) {
                return Err(KitMigrationError::Preflight(format!(
                    "refusing to delete the project-owned path {relative}"
                )));
            }
            let target = stage.join(&removal.relative);
            if target.is_dir() {
                fs::remove_dir_all(&target)?;
            } else if target.exists() {
                fs::remove_file(&target)?;
            }
            updated_items.push(removal.item.path.clone());
        }
        Ok(())
    })();
    if let Err(error) = staged {
        let _ = fs::remove_dir_all(&stage);
        return Err(error);
    }

    if read_version(&stage).as_deref() != Some(plan.preview.to_version.as_str()) {
        let _ = fs::remove_dir_all(&stage);
        return Err(KitMigrationError::Preflight(
            "the staged kit does not carry the target version".into(),
        ));
    }

    fs::rename(&live, &backup).inspect_err(|_| {
        let _ = fs::remove_dir_all(&stage);
    })?;
    if let Err(error) = fs::rename(&stage, &live) {
        let _ = fs::rename(&backup, &live);
        let _ = fs::remove_dir_all(&stage);
        return Err(error.into());
    }

    // The kit is now the bundled one, so the baseline describes it.
    let _ = record_kit_baseline(guard.root(), bundled_kit_root);

    // The operator confirmed the migration, so the deletions are logged as theirs.
    for message in &plan.log {
        let _ = crate::lite::append_log_line(guard.root(), "operator", None, "kit", message);
    }

    Ok(KitMigrationResult {
        previous_version: plan.preview.from_version,
        current_version: plan.preview.to_version,
        updated_items,
        backed_up_to: backup
            .strip_prefix(guard.root())
            .unwrap_or(&backup)
            .to_string_lossy()
            .into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// A bundled kit at `version`, with one template per name given.
    fn bundled_kit(version: &str, templates: &[&str]) -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        write(&kit.join("VERSION"), &format!("{version}\n"));
        write(&kit.join("AGENT.md"), &format!("# Agent {version}\n"));
        write(&kit.join("OPERATOR.md"), "# Operator\n");
        write(&kit.join("README.md"), "# Kit\n");
        write(&kit.join("UPGRADING.md"), "# Upgrading\n");
        write(&kit.join("CHANGELOG.md"), &format!("# {version}\n"));
        write(&kit.join("milestones/README.md"), "# Milestones\n");
        write(&kit.join("knowledge/README.md"), "# Knowledge\n");
        for template in templates {
            write(
                &kit.join("templates").join(template),
                &format!("# {template}\n"),
            );
        }
        dir
    }

    /// A project on the older kit, carrying real project state.
    fn project(version: &str) -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        write(&kit.join("VERSION"), &format!("{version}\n"));
        write(&kit.join("AGENT.md"), &format!("# Agent {version}\n"));
        write(&kit.join("OPERATOR.md"), "# Operator\n");
        write(&kit.join("README.md"), "# Kit\n");
        write(&kit.join("UPGRADING.md"), "# Upgrading\n");
        write(&kit.join("CHANGELOG.md"), &format!("# {version}\n"));
        write(&kit.join("milestones/README.md"), "# Milestones\n");
        write(&kit.join("knowledge/README.md"), "# Knowledge\n");
        write(&kit.join("templates/milestone.md"), "# milestone.md\n");
        // Project-owned state that must survive untouched.
        write(&kit.join("PROJECT.md"), "---\ntitle: Real project\n---\n");
        write(&kit.join("ROADMAP.md"), "generated roadmap\n");
        write(
            &kit.join("LOG.md"),
            "2026-09-05 | lead | - | note | started\n",
        );
        write(&kit.join("NOTE.md"), "---\nby: lead\n---\nhand-off\n");
        write(&kit.join("HARNESSES.json"), "{}\n");
        write(&kit.join("milestones/M-01.md"), "---\nid: M-01\n---\n");
        write(&kit.join("knowledge/architecture.md"), "domain notes\n");
        write(&kit.join("skills/deploy.md"), "runbook\n");
        write(&kit.join("reports/lmbrain-kit-feedback.md"), "feedback\n");
        dir
    }

    fn preview_of(project: &TempDir, bundled: &TempDir) -> KitMigrationPreview {
        kit_migration_preview(project.path(), bundled.path()).unwrap()
    }

    #[test]
    fn the_area_map_of_the_project_is_never_replaced() {
        let project = project("0.1.1");
        let areas = project.path().join(KIT_DIR).join(CODE_AREAS_FILE);
        fs::create_dir_all(areas.parent().unwrap()).unwrap();
        fs::write(&areas, "{\"areas\": []}").unwrap();
        let bundled = bundled_kit("0.1.2", &["milestone.md"]);
        let preview = preview_of(&project, &bundled);
        assert!(!preview.items.iter().any(|i| i.path.contains("codebase/")));
        assert!(
            is_protected("codebase/areas.json") && is_protected("codebase/snapshots/M-01.json")
        );
    }

    #[test]
    fn gamedev_files_follow_the_profile_and_preserve_project_material() {
        let bundled = bundled_kit("1.2.0", &[]);
        let bundled = bundled.path().join(KIT_DIR);
        write(&bundled.join("profiles/gamedev/GAMEDEV.md"), "# Gamedev\n");
        write(
            &bundled.join("profiles/gamedev/overlay/look/shots.json"),
            "{\"shots\":[]}\n",
        );
        write(
            &bundled.join("profiles/gamedev/overlay/scenes.md"),
            "template scenes\n",
        );
        write(
            &bundled.join("profiles/gamedev/overlay/budgets.json"),
            "{}\n",
        );

        let standard = project("1.1.0");
        let preview = kit_migration_preview(standard.path(), bundled.parent().unwrap()).unwrap();
        assert!(!preview
            .items
            .iter()
            .any(|item| item.path == ".lmbrain-lite/GAMEDEV.md"));

        let game = project("1.1.0");
        write(
            &game.path().join(KIT_DIR).join("PROFILE.json"),
            "{\"profile\":\"gamedev\",\"engine\":\"unity\",\"focus\":[]}",
        );
        write(
            &game.path().join(KIT_DIR).join("scenes.md"),
            "project scenes\n",
        );
        let preview = kit_migration_preview(game.path(), bundled.parent().unwrap()).unwrap();
        assert!(preview
            .items
            .iter()
            .any(|item| item.path == ".lmbrain-lite/GAMEDEV.md"));
        assert!(preview
            .items
            .iter()
            .any(|item| item.path == ".lmbrain-lite/look/shots.json"));
        assert!(!preview
            .items
            .iter()
            .any(|item| item.path == ".lmbrain-lite/scenes.md"));
        kit_migrate(
            game.path(),
            bundled.parent().unwrap(),
            &preview.digest,
            true,
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(game.path().join(KIT_DIR).join("scenes.md")).unwrap(),
            "project scenes\n"
        );
        assert!(game.path().join(KIT_DIR).join("GAMEDEV.md").is_file());
        assert!(game.path().join(KIT_DIR).join("look/shots.json").is_file());
    }

    #[test]
    fn engine_skills_are_materialized_only_for_the_selected_engine() {
        let bundled = bundled_kit("1.2.0", &[]);
        let bundled = bundled.path().join(KIT_DIR);
        write(&bundled.join("profiles/gamedev/GAMEDEV.md"), "# Gamedev\n");
        write(
            &bundled.join("profiles/gamedev/engines/unity/skills/capture-unity.md"),
            "unity\n",
        );
        write(
            &bundled.join("profiles/gamedev/engines/godot/skills/capture-godot.md"),
            "godot\n",
        );
        let game = project("1.1.0");
        write(
            &game.path().join(KIT_DIR).join("PROFILE.json"),
            "{\"profile\":\"gamedev\",\"engine\":\"godot\",\"focus\":[]}",
        );
        let preview = kit_migration_preview(game.path(), bundled.parent().unwrap()).unwrap();
        assert!(preview
            .items
            .iter()
            .any(|item| item.path == ".lmbrain-lite/skills/capture-godot.md"));
        assert!(!preview
            .items
            .iter()
            .any(|item| item.path == ".lmbrain-lite/skills/capture-unity.md"));
    }

    /// A skill text with the kit marker, as the kit ships it.
    fn kit_skill(body: &str) -> String {
        format!("---\nid: SKILL-UNITY-CAPTURE\nsource: kit\n---\n{body}\n")
    }

    /// A gamedev kit at `version` that ships `skills/capture-unity.md` with
    /// `body`, and a gamedev project on `from` with the skill copy `copy`.
    fn gamedev_kit_and_project(version: &str, body: &str) -> (TempDir, PathBuf) {
        let bundled = bundled_kit(version, &[]);
        let kit = bundled.path().join(KIT_DIR);
        write(&kit.join("profiles/gamedev/GAMEDEV.md"), "# Gamedev\n");
        write(
            &kit.join("profiles/gamedev/engines/unity/skills/capture-unity.md"),
            &kit_skill(body),
        );
        (bundled, kit)
    }

    fn gamedev_project(from: &str, copy: &str) -> TempDir {
        let game = project(from);
        let kit = game.path().join(KIT_DIR);
        write(
            &kit.join("PROFILE.json"),
            "{\"profile\":\"gamedev\",\"engine\":\"unity\",\"focus\":[]}",
        );
        write(&kit.join("GAMEDEV.md"), "# Gamedev\n");
        write(&kit.join("skills/capture-unity.md"), copy);
        game
    }

    fn item<'a>(preview: &'a KitMigrationPreview, path: &str) -> Option<&'a KitMigrationItem> {
        preview.items.iter().find(|item| item.path == path)
    }

    #[test]
    fn the_kit_skill_marker_is_read_from_the_front_matter_only() {
        assert!(has_kit_skill_marker(
            b"---\nid: X\nsource: kit\n---\nbody\n"
        ));
        assert!(has_kit_skill_marker(b"---\r\nsource: \"kit\"\r\n---\r\n"));
        assert!(!has_kit_skill_marker(b"---\nid: X\n---\nsource: kit\n"));
        assert!(!has_kit_skill_marker(b"source: kit\n"));
        assert!(!has_kit_skill_marker(b"---\nsource: project\n---\n"));
        assert!(is_kit_skill(
            "skills/capture-unity.md",
            b"---\nsource: kit\n---\n"
        ));
        assert!(!is_kit_skill(
            "skills/README.md",
            b"---\nsource: kit\n---\n"
        ));
        assert!(!is_kit_skill(
            "knowledge/page.md",
            b"---\nsource: kit\n---\n"
        ));
        assert!(!is_kit_skill("skills/deploy.md", b"runbook\n"));
    }

    /// #85: the baseline of the earlier kit records the kit skill, so an
    /// unchanged copy is a lossless update.
    #[test]
    fn an_unchanged_kit_skill_gets_the_new_version() {
        let (old, _) = gamedev_kit_and_project("1.3.0", "old procedure");
        let game = gamedev_project("1.3.0", &kit_skill("old procedure"));
        record_kit_baseline(game.path(), old.path()).unwrap();
        let baseline = load_baseline(&game.path().join(KIT_DIR)).unwrap();
        assert!(baseline.files.contains_key("skills/capture-unity.md"));
        assert!(!baseline.files.contains_key("skills/deploy.md"));

        let (new, _) = gamedev_kit_and_project("1.4.0", "new procedure");
        let preview = preview_of(&game, &new);
        let skill = item(&preview, ".lmbrain-lite/skills/capture-unity.md")
            .expect("the kit skill is planned");
        assert_eq!(skill.action, "update");
        assert_eq!(skill.classification, CLASS_KIT_OWNED);
        assert!(preview.locally_modified.is_empty());
        assert!(item(&preview, ".lmbrain-lite/skills/deploy.md").is_none());

        kit_migrate(game.path(), new.path(), &preview.digest, true).unwrap();
        let kit = game.path().join(KIT_DIR);
        assert_eq!(
            fs::read_to_string(kit.join("skills/capture-unity.md")).unwrap(),
            kit_skill("new procedure")
        );
        assert_eq!(
            fs::read_to_string(kit.join("skills/deploy.md")).unwrap(),
            "runbook\n"
        );
        let baseline = load_baseline(&kit).unwrap();
        assert_eq!(
            baseline.files.get("skills/capture-unity.md"),
            Some(&digest(kit_skill("new procedure").as_bytes()))
        );
    }

    #[test]
    fn a_changed_kit_skill_is_a_local_change() {
        let (old, _) = gamedev_kit_and_project("1.3.0", "old procedure");
        let game = gamedev_project("1.3.0", &kit_skill("old procedure"));
        record_kit_baseline(game.path(), old.path()).unwrap();
        write(
            &game.path().join(KIT_DIR).join("skills/capture-unity.md"),
            &kit_skill("old procedure, with a project step"),
        );

        let (new, _) = gamedev_kit_and_project("1.4.0", "new procedure");
        let preview = preview_of(&game, &new);
        let skill = item(&preview, ".lmbrain-lite/skills/capture-unity.md")
            .expect("the kit skill is planned");
        assert_eq!(skill.classification, CLASS_KIT_OWNED_MODIFIED);
        assert!(skill
            .description
            .contains("project skill with a different name"));
        assert_eq!(preview.locally_modified, vec!["skills/capture-unity.md"]);
    }

    /// A skill without the marker in the kit copy stays a project skill, also
    /// when the kit ships a file with the same name.
    #[test]
    fn a_project_skill_is_never_planned_or_recorded() {
        let bundled = bundled_kit("1.4.0", &[]);
        let kit = bundled.path().join(KIT_DIR);
        write(&kit.join("profiles/gamedev/GAMEDEV.md"), "# Gamedev\n");
        write(
            &kit.join("profiles/gamedev/engines/unity/skills/deploy.md"),
            "kit text without the marker\n",
        );
        let game = gamedev_project("1.3.0", &kit_skill("procedure"));
        write(
            &game.path().join(KIT_DIR).join("skills/notes.md"),
            "---\nsource: kit\n---\nthe project wrote the marker\n",
        );
        let preview = preview_of(&game, &bundled);
        assert!(
            preview
                .items
                .iter()
                .all(|item| !item.path.starts_with(".lmbrain-lite/skills/")),
            "{:?}",
            preview.items
        );
        kit_migrate(game.path(), bundled.path(), &preview.digest, true).unwrap();
        let project_kit = game.path().join(KIT_DIR);
        assert_eq!(
            fs::read_to_string(project_kit.join("skills/deploy.md")).unwrap(),
            "runbook\n"
        );
        let baseline = load_baseline(&project_kit).unwrap();
        assert!(baseline
            .files
            .keys()
            .all(|path| !path.starts_with("skills/")));
    }

    /// #85: a 1.2.0 project has no baseline digest for its kit skills. The kit
    /// history of the skill path in the kit tells a release copy from a
    /// change.
    #[test]
    fn a_120_project_adopts_unchanged_kit_skills_and_reports_changed_ones() {
        let released = include_str!(
            "../../kit/.lmbrain-lite/profiles/gamedev/engines/unity/skills/capture-unity.md"
        );
        let (bundled, _) = gamedev_kit_and_project("9.0.0", "a later procedure");

        let unchanged = gamedev_project("1.2.0", &released.replace('\n', "\r\n"));
        let preview = preview_of(&unchanged, &bundled);
        let skill = item(&preview, ".lmbrain-lite/skills/capture-unity.md").unwrap();
        assert_eq!(skill.classification, CLASS_KIT_OWNED);
        assert!(!preview
            .locally_modified
            .contains(&"skills/capture-unity.md".to_string()));
        kit_migrate(unchanged.path(), bundled.path(), &preview.digest, true).unwrap();
        let baseline = load_baseline(&unchanged.path().join(KIT_DIR)).unwrap();
        assert!(baseline.files.contains_key("skills/capture-unity.md"));

        let changed = gamedev_project("1.2.0", &format!("{released}\nA project step.\n"));
        let preview = preview_of(&changed, &bundled);
        let skill = item(&preview, ".lmbrain-lite/skills/capture-unity.md").unwrap();
        assert_eq!(skill.classification, CLASS_KIT_OWNED_MODIFIED);
        assert!(preview
            .locally_modified
            .contains(&"skills/capture-unity.md".to_string()));
    }

    fn real_kit() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../kit/.lmbrain-lite")
    }

    fn gamedev(engine: &str) -> crate::profile::KitProfile {
        crate::profile::KitProfile {
            profile: "gamedev".into(),
            engine: engine.into(),
            focus: Vec::new(),
        }
    }

    /// #87: the migration, its prompt and the manual procedure name the same
    /// kit-owned files.
    #[test]
    fn the_prompt_and_the_manual_procedure_list_each_kit_owned_file() {
        use std::collections::BTreeSet;

        fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
            let rest = text.split_once(start).expect(start).1;
            rest.split_once(end).expect(end).0
        }
        fn quoted(text: &str, quote: char) -> BTreeSet<String> {
            text.split(quote)
                .skip(1)
                .step_by(2)
                .map(|path| path.trim_end_matches('*').to_string())
                .collect()
        }
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let read = |path: &str| {
            fs::read_to_string(repository.join(path))
                .unwrap()
                .replace("\r\n", "\n")
        };

        let owned: BTreeSet<String> = kit_owned_paths(&real_kit())
            .into_iter()
            .map(|path| {
                ["templates/", "profiles/"]
                    .into_iter()
                    .find(|tree| path.starts_with(tree))
                    .map(str::to_string)
                    .unwrap_or(path)
            })
            .collect();
        let prompt = read("src/lib/migrationPrompt.ts");
        let upgrading = read("kit/.lmbrain-lite/UPGRADING.md");

        assert_eq!(
            quoted(between(&prompt, "const KIT_OWNED_PATHS = [", "];"), '"'),
            owned
        );
        assert_eq!(
            quoted(
                between(&upgrading, "over the copies in your project:", "\n\n"),
                '`'
            ),
            owned
        );
    }

    /// #108: each file of the bundled kit is owned by the kit, owned by the
    /// project, or a named exception. The lists of #87 agree with each other
    /// also when all of them omit a file; this test finds that file.
    #[test]
    fn each_file_of_the_bundled_kit_has_an_owner() {
        // The planner writes VERSION itself, after every other file.
        const WRITTEN_LAST: &[&str] = &["VERSION"];

        let kit = real_kit();
        let mut files = Vec::new();
        for entry in fs::read_dir(&kit).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() {
                collect_tree(&kit, &name, &mut files);
            } else {
                files.push(name);
            }
        }
        assert!(files.len() > 20, "the bundled kit is not complete");

        let owned = kit_owned_paths(&kit);
        let without_owner: Vec<&String> = files
            .iter()
            .filter(|path| {
                !owned.contains(path)
                    && !is_protected(path)
                    && !WRITTEN_LAST.contains(&path.as_str())
            })
            .collect();
        assert!(
            without_owner.is_empty(),
            "add these kit files to KIT_OWNED_FILES or to PROTECTED: {without_owner:?}"
        );
    }

    /// #108: the merge rules of 1.4.0 get to a project that has the
    /// `.gitattributes` of an earlier kit.
    #[test]
    fn the_migration_replaces_the_git_attributes_of_the_kit() {
        const PATH: &str = ".lmbrain-lite/.gitattributes";
        const BEFORE_1_4_0: &str =
            "# Enforce LF line endings for all text files inside .lmbrain-lite\n* text=auto eol=lf\n";
        let bundled_copy = fs::read(real_kit().join(".gitattributes")).unwrap();

        // 1.4.0: the app migration set the version, but kept the old file.
        for version in ["1.3.1", "1.4.0"] {
            let project = project(version);
            write(&project.path().join(PATH), BEFORE_1_4_0);
            let preview = kit_migration_preview(project.path(), &real_kit()).unwrap();
            let planned = item(&preview, PATH).expect("the file is planned");
            assert_eq!(planned.action, "update", "{version}");
            assert_eq!(planned.classification, CLASS_KIT_OWNED, "{version}");

            kit_migrate(project.path(), &real_kit(), &preview.digest, true).unwrap();
            assert_eq!(
                normalized(&fs::read(project.path().join(PATH)).unwrap()),
                normalized(&bundled_copy),
                "{version}"
            );
        }

        let edited = project("1.4.0");
        write(
            &edited.path().join(PATH),
            &format!("{BEFORE_1_4_0}*.png binary\n"),
        );
        let preview = kit_migration_preview(edited.path(), &real_kit()).unwrap();
        assert_eq!(
            item(&preview, PATH).unwrap().classification,
            CLASS_KIT_OWNED_MODIFIED
        );
        assert!(preview
            .locally_modified
            .contains(&".gitattributes".to_string()));
    }

    /// #83: the bundled kit has a full Unreal profile, and a project gets its
    /// files only with `engine: unreal`.
    #[test]
    fn the_bundled_unreal_profile_is_complete_and_only_for_unreal() {
        let destinations = |engine: &str| -> Vec<String> {
            profile_owned_paths(&real_kit(), &gamedev(engine))
                .into_iter()
                .map(|(_, destination)| destination)
                .collect()
        };
        let unreal = destinations("unreal");
        for expected in [
            "skills/capture-unreal.md",
            "skills/game-harness.md",
            "skills/engine-hygiene.md",
            "skills/asset-intake.md",
            "skills/perf-measure.md",
            "skills/spatial-sanity.md",
            "skills/visual-review.md",
            "templates/unreal.gitignore",
            "templates/unreal.gitattributes",
        ] {
            assert!(unreal.contains(&expected.to_string()), "{expected}");
        }
        assert!(!unreal.contains(&"skills/capture-unity.md".to_string()));
        for engine in crate::profile::GAMEDEV_ENGINES {
            if *engine != "unreal" {
                let other = destinations(engine);
                assert!(
                    other.iter().all(|path| !path.contains("unreal")),
                    "{engine}: {other:?}"
                );
            }
        }
        let ignore = fs::read_to_string(
            real_kit().join("profiles/gamedev/engines/unreal/templates/unreal.gitignore"),
        )
        .unwrap();
        for folder in ["Binaries/", "Intermediate/", "Saved/", "DerivedDataCache/"] {
            assert!(ignore.lines().any(|line| line == folder), "{folder}");
        }
        let attributes = fs::read_to_string(
            real_kit().join("profiles/gamedev/engines/unreal/templates/unreal.gitattributes"),
        )
        .unwrap();
        assert!(attributes.contains("*.uasset filter=lfs"));
        assert!(attributes.contains("*.umap filter=lfs"));
    }

    /// #85: each skill that the bundled gamedev profile copies has the marker.
    #[test]
    fn every_bundled_gamedev_skill_is_a_kit_skill() {
        for engine in crate::profile::GAMEDEV_ENGINES {
            for (source, destination) in profile_owned_paths(&real_kit(), &gamedev(engine)) {
                if destination.starts_with("skills/") {
                    let bytes = fs::read(real_kit().join(&source)).unwrap();
                    assert!(is_kit_skill(&destination, &bytes), "{source}");
                }
            }
        }
    }

    #[test]
    fn protected_paths_are_never_planned() {
        let project = project("0.1.1");
        let bundled = bundled_kit("0.1.2", &["milestone.md", "carve-out-prompt.md"]);
        let preview = preview_of(&project, &bundled);
        let areas = format!("{KIT_DIR}/{CODE_AREAS_FILE}");
        assert!(preview
            .items
            .iter()
            .any(|i| i.path == areas && i.action == "add"));
        for item in preview.items.iter().filter(|i| i.path != areas) {
            assert!(
                !is_protected(item.path.trim_start_matches(&format!("{KIT_DIR}/"))),
                "planned a protected path: {}",
                item.path
            );
        }
        assert!(!preview.items.iter().any(|i| i.path.contains("PROJECT.md")));
        assert!(!preview.items.iter().any(|i| i.path.contains("ROADMAP.md")));
    }

    #[test]
    fn a_new_template_is_an_addition() {
        let project = project("0.1.1");
        let bundled = bundled_kit("0.1.2", &["milestone.md", "carve-out-prompt.md"]);
        let preview = preview_of(&project, &bundled);
        let added = preview
            .items
            .iter()
            .find(|item| item.path.ends_with("carve-out-prompt.md"))
            .expect("the new template is planned");
        assert_eq!(added.action, "add");
        assert_eq!(added.classification, CLASS_KIT_OWNED);
    }

    /// 0.2.3: a 0.2.2 project gets the writing rules as a kit-owned file,
    /// and its memory records stay byte-identical.
    #[test]
    fn a_022_project_receives_writing_md_and_keeps_its_memory() {
        let project = project("0.2.2");
        let record = project
            .path()
            .join(KIT_DIR)
            .join("memory/projects/MEM-001-diorama.md");
        write(&record, "---\nid: MEM-001\n---\nevidence\n");
        let bundled = bundled_kit("0.2.3", &["milestone.md"]);
        write(
            &bundled.path().join(KIT_DIR).join("WRITING.md"),
            "# Writing rules\n",
        );
        write(
            &bundled.path().join(KIT_DIR).join("memory/README.md"),
            "# Project Memory\n",
        );

        let preview = preview_of(&project, &bundled);
        let writing = preview
            .items
            .iter()
            .find(|item| item.path.ends_with("WRITING.md"))
            .expect("WRITING.md is planned");
        assert_eq!(writing.action, "add");
        assert!(preview
            .items
            .iter()
            .all(|item| !item.path.contains("memory/projects")));

        kit_migrate(project.path(), bundled.path(), &preview.digest, true).unwrap();
        assert_eq!(
            fs::read_to_string(project.path().join(KIT_DIR).join("WRITING.md")).unwrap(),
            "# Writing rules\n"
        );
        assert_eq!(
            fs::read_to_string(&record).unwrap(),
            "---\nid: MEM-001\n---\nevidence\n"
        );
    }

    #[test]
    fn a_locally_edited_kit_file_is_reported_not_silently_replaced() {
        let project = project("0.1.1");
        let bundled_old = bundled_kit("0.1.1", &["milestone.md"]);
        record_kit_baseline(project.path(), bundled_old.path()).unwrap();
        write(
            &project.path().join(KIT_DIR).join("OPERATOR.md"),
            "# Operator\n\nOur own house rules.\n",
        );

        let bundled = bundled_kit("0.1.2", &["milestone.md"]);
        let preview = preview_of(&project, &bundled);
        let edited = preview
            .items
            .iter()
            .find(|item| item.path.ends_with("OPERATOR.md"))
            .expect("the edited file is planned");
        assert_eq!(edited.classification, CLASS_KIT_OWNED_MODIFIED);
        assert!(preview.locally_modified.iter().any(|p| p == "OPERATOR.md"));
        assert!(edited.description.contains("would be lost"));
    }

    #[test]
    fn without_a_baseline_a_file_that_no_release_ships_is_unverified() {
        let project = project("0.1.1");
        write(
            &project
                .path()
                .join(KIT_DIR)
                .join("templates/custom-note.md"),
            "# an older custom note\n",
        );
        let bundled = bundled_kit("0.1.2", &["custom-note.md"]);
        let preview = preview_of(&project, &bundled);
        let updated = preview
            .items
            .iter()
            .find(|item| item.path.ends_with("templates/custom-note.md"))
            .expect("the template differs between the kits");
        assert_eq!(updated.classification, CLASS_KIT_OWNED_UNVERIFIED);
    }

    #[test]
    fn without_a_baseline_the_kit_history_tells_a_release_copy_from_an_edit() {
        // The kit of this build, checked out with CRLF line endings: a copy
        // of a release, so a manual migration left it pristine.
        let released = include_str!("../../kit/.lmbrain-lite/AGENT.md").replace('\n', "\r\n");
        let project = project("0.2.3");
        write(&project.path().join(KIT_DIR).join("AGENT.md"), &released);
        // A kit file that no release ever shipped with this text.
        write(
            &project.path().join(KIT_DIR).join("OPERATOR.md"),
            "# Operator, edited by hand\n",
        );
        let bundled = bundled_kit("9.0.0", &[]);
        let preview = preview_of(&project, &bundled);
        let class_of = |name: &str| {
            preview
                .items
                .iter()
                .find(|item| item.path.ends_with(name))
                .map(|item| item.classification.clone())
        };
        assert_eq!(class_of("/AGENT.md").as_deref(), Some(CLASS_KIT_OWNED));
        assert_eq!(
            class_of("/OPERATOR.md").as_deref(),
            Some(CLASS_KIT_OWNED_MODIFIED)
        );
        assert!(preview
            .locally_modified
            .contains(&"OPERATOR.md".to_string()));
        assert!(!preview.locally_modified.contains(&"AGENT.md".to_string()));
    }

    #[test]
    fn a_file_that_differs_only_in_its_line_endings_is_not_planned() {
        let project = project("0.1.1");
        write(
            &project.path().join(KIT_DIR).join("OPERATOR.md"),
            "# Operator\r\n",
        );
        let bundled = bundled_kit("0.1.2", &[]);
        let preview = preview_of(&project, &bundled);
        assert!(preview
            .items
            .iter()
            .all(|item| !item.path.ends_with("/OPERATOR.md")));
        assert_eq!(digest(b"a\r\nb\r\n"), digest(b"a\nb\n"));
    }

    #[test]
    fn the_kit_history_has_the_digests_of_the_bundled_kit() {
        fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                if entry.path().is_dir() {
                    walk(&entry.path(), files);
                } else {
                    files.push(entry.path());
                }
            }
        }
        let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../kit/.lmbrain-lite");
        let version = read_version(&kit).expect("the kit has a VERSION");
        let history = kit_history().versions.get(&version).unwrap_or_else(|| {
            panic!("kit_history.json has no {version}: run node scripts/kit-history.mjs")
        });
        let mut files = Vec::new();
        walk(&kit, &mut files);
        for file in files {
            let relative = file
                .strip_prefix(&kit)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            assert_eq!(
                history.get(&relative),
                Some(&digest(&fs::read(&file).unwrap())),
                "kit_history.json is old for {relative}: run node scripts/kit-history.mjs"
            );
        }
        assert!(kit_history().versions.contains_key("0.2.3"));
    }

    #[test]
    fn migrating_refuses_without_confirmation_and_on_a_stale_digest() {
        let project = project("0.1.1");
        let bundled = bundled_kit("0.1.2", &["milestone.md"]);
        let preview = preview_of(&project, &bundled);

        assert!(matches!(
            kit_migrate(project.path(), bundled.path(), &preview.digest, false),
            Err(KitMigrationError::ConfirmationRequired)
        ));
        assert!(matches!(
            kit_migrate(project.path(), bundled.path(), "not-the-digest", true),
            Err(KitMigrationError::Stale { .. })
        ));
        // Both refusals left the workspace alone.
        assert_eq!(
            read_version(&project.path().join(KIT_DIR)).as_deref(),
            Some("0.1.1")
        );
    }

    #[test]
    fn migrating_an_already_current_kit_is_refused_with_a_reason() {
        let project = project("0.1.2");
        let bundled = bundled_kit("0.1.2", &["milestone.md"]);
        let preview = preview_of(&project, &bundled);
        assert!(!preview.can_migrate);
        assert!(preview.blocker_reason.unwrap().contains("already"));
    }

    #[test]
    fn a_migration_realigns_the_kit_and_leaves_project_state_byte_identical() {
        let project = project("0.1.1");
        let bundled = bundled_kit("0.1.2", &["milestone.md", "carve-out-prompt.md"]);
        let kit = project.path().join(KIT_DIR);

        let protected: Vec<(PathBuf, Vec<u8>)> = [
            "PROJECT.md",
            "ROADMAP.md",
            "LOG.md",
            "NOTE.md",
            "HARNESSES.json",
            "milestones/M-01.md",
            "knowledge/architecture.md",
            "skills/deploy.md",
            "reports/lmbrain-kit-feedback.md",
        ]
        .iter()
        .map(|relative| {
            let path = kit.join(relative);
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        })
        .collect();

        let preview = preview_of(&project, &bundled);
        let result = kit_migrate(project.path(), bundled.path(), &preview.digest, true).unwrap();

        assert_eq!(result.previous_version, "0.1.1");
        assert_eq!(result.current_version, "0.1.2");
        assert_eq!(read_version(&kit).as_deref(), Some("0.1.2"));
        assert!(kit.join("templates/carve-out-prompt.md").is_file());
        assert_eq!(
            fs::read_to_string(kit.join("AGENT.md")).unwrap(),
            "# Agent 0.1.2\n"
        );

        for (path, bytes) in protected {
            assert_eq!(
                fs::read(&path).unwrap(),
                bytes,
                "{} was modified",
                path.display()
            );
        }

        // The previous kit is kept, not discarded.
        let backup = project.path().join(&result.backed_up_to);
        assert!(backup.is_dir());
        assert_eq!(read_version(&backup).as_deref(), Some("0.1.1"));
    }

    #[test]
    fn a_migration_refreshes_the_baseline_so_the_next_one_is_verified() {
        let project = project("0.1.1");
        let bundled = bundled_kit("0.1.2", &["milestone.md"]);
        let preview = preview_of(&project, &bundled);
        kit_migrate(project.path(), bundled.path(), &preview.digest, true).unwrap();

        let baseline = load_baseline(&project.path().join(KIT_DIR)).expect("baseline written");
        assert_eq!(baseline.version, "0.1.2");
        assert!(baseline.files.contains_key("AGENT.md"));

        // A later edit is now detectable rather than unverified.
        write(
            &project.path().join(KIT_DIR).join("AGENT.md"),
            "# Agent 0.1.2\n\nlocal\n",
        );
        let next = bundled_kit("0.1.3", &["milestone.md"]);
        let preview = preview_of(&project, &next);
        let agent = preview
            .items
            .iter()
            .find(|item| item.path.ends_with("AGENT.md"))
            .unwrap();
        assert_eq!(agent.classification, CLASS_KIT_OWNED_MODIFIED);
    }

    fn request(project: &TempDir, id: &str, front_matter: &str) {
        write(
            &project
                .path()
                .join(KIT_DIR)
                .join("subagents")
                .join(format!("{id}.md")),
            &format!("---\nid: {id}\n{front_matter}---\n\nThe brief.\n"),
        );
    }

    /// #29: 1.0.0 removed the app-side dispatch. Its request folder and its two
    /// templates go with the migration, and the log says so.
    #[test]
    fn a_migration_deletes_an_inactive_request_folder_and_logs_it() {
        let project = project("0.2.3");
        let kit = project.path().join(KIT_DIR);
        request(&project, "SA-01", "state: pending\n");
        request(&project, "SA-02", "state: closed\nawaiting_review: true\n");
        write(&kit.join("templates/subagent-brief.md"), "# brief\n");
        let bundled = bundled_kit("1.0.0", &["milestone.md"]);

        let preview = preview_of(&project, &bundled);
        assert!(preview.can_migrate, "{:?}", preview.blocker_reason);
        let deleted: Vec<&str> = preview
            .items
            .iter()
            .filter(|item| item.action == ACTION_DELETE)
            .map(|item| item.path.as_str())
            .collect();
        assert_eq!(
            deleted,
            vec![
                ".lmbrain-lite/templates/subagent-brief.md",
                ".lmbrain-lite/subagents"
            ]
        );

        let result = kit_migrate(project.path(), bundled.path(), &preview.digest, true).unwrap();
        assert!(!kit.join("subagents").exists());
        assert!(!kit.join("templates/subagent-brief.md").exists());
        assert!(result
            .updated_items
            .contains(&".lmbrain-lite/subagents".to_string()));

        let log = fs::read_to_string(kit.join("LOG.md")).unwrap();
        assert!(
            log.starts_with("2026-09-05 | lead | - | note | started\n"),
            "{log}"
        );
        let line = log.lines().last().unwrap();
        assert!(line.contains("by:operator"), "{line}");
        assert!(
            line.contains("deleted .lmbrain-lite/subagents/ (2 request files"),
            "{line}"
        );

        // The backup still holds the requests.
        assert!(project
            .path()
            .join(&result.backed_up_to)
            .join("subagents/SA-01.md")
            .is_file());
    }

    #[test]
    fn a_migration_stops_on_an_active_request_and_names_it() {
        let project = project("0.2.3");
        let kit = project.path().join(KIT_DIR);
        request(&project, "SA-01", "state: closed\n");
        request(&project, "SA-02", "state: dispatched\n");
        request(
            &project,
            "SA-03",
            "state: \"dispatched\"\nawaiting_review: true\n",
        );
        let bundled = bundled_kit("1.0.0", &["milestone.md"]);

        let preview = preview_of(&project, &bundled);
        assert!(!preview.can_migrate);
        assert!(preview.items.is_empty());
        let reason = preview.blocker_reason.unwrap();
        assert!(
            reason.contains("SA-02 (dispatched), SA-03 (awaiting_review)"),
            "{reason}"
        );
        assert!(!reason.contains("SA-01"), "{reason}");

        let refused = kit_migrate(project.path(), bundled.path(), &preview.digest, true);
        let Err(KitMigrationError::Preflight(message)) = refused else {
            panic!("an active request must stop the migration");
        };
        assert!(message.contains("SA-02"), "{message}");
        assert!(kit.join("subagents/SA-02.md").is_file());
        assert_eq!(read_version(&kit).as_deref(), Some("0.2.3"));
    }

    #[test]
    fn a_project_kit_newer_than_the_bundled_one_is_refused() {
        // The app is behind, not the project. Planning here would quietly
        // downgrade the kit and stamp the older version onto VERSION.
        let project = project("0.2.0");
        let bundled = bundled_kit("0.1.2", &["milestone.md"]);
        let preview = preview_of(&project, &bundled);
        assert!(!preview.can_migrate, "a downgrade must not be offered");
        assert!(preview.items.is_empty());
        assert!(preview.blocker_reason.unwrap().contains("newer"));
    }

    #[test]
    fn the_bundled_kit_resolving_to_the_workspace_is_refused() {
        let project = project("0.1.1");
        let preview = kit_migration_preview(project.path(), project.path()).unwrap();
        assert!(!preview.can_migrate);
        assert!(preview.blocker_reason.unwrap().contains("resolves"));
    }

    #[test]
    fn knowledge_and_skill_pages_are_protected_but_their_readmes_are_not() {
        assert!(is_protected("knowledge/architecture.md"));
        assert!(is_protected("skills/deploy.md"));
        assert!(is_protected("reports/lmbrain-kit-feedback.md"));
        assert!(is_protected("milestones/M-01.md"));
        assert!(!is_protected("knowledge/README.md"));
        assert!(!is_protected("skills/README.md"));
        assert!(!is_protected("milestones/README.md"));
        assert!(!is_protected("memory/README.md"));
        assert!(is_protected("memory/projects/README.md"));
        assert!(!is_protected("templates/milestone.md"));
        assert!(!is_protected("AGENT.md"));
    }
}
