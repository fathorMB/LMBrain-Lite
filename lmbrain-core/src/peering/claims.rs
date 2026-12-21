//! Claims, the plan and notices of the agents (#99, #100).
//!
//! The sidecar writes the local claims to `claims.json` and the local
//! notices to `notices.jsonl`. The app reads the two files and puts them in
//! the snapshot that the peers read. Claims are advisory: a claim never
//! locks a file or a task.

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

use serde::{Deserialize, Serialize};

use super::{
    now_secs, paths_overlap, peering_dir, read_json, read_peers, write_json, CLAIMS_FILE,
    NOTICES_FILE,
};
use crate::{lite::normalize_task_ref, WorkspaceLock};

/// A claim expires after this time with no `lite_*` call from its sidecar.
pub const CLAIM_EXPIRY_SECS: u64 = 30 * 60;
/// The snapshot carries the notices of this period.
pub const NOTICE_WINDOW_SECS: u64 = 24 * 60 * 60;
static NOTICE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The longest text of a notice or of a claim note.
pub const TEXT_MAX_CHARS: usize = 600;
/// The most paths in a claim or a notice.
pub const PATHS_MAX: usize = 50;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum ClaimKind {
    /// The agent works on the task now.
    #[default]
    Working,
    /// The agent will work on the task next: its plan.
    Next,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct Claim {
    /// `M-NN/T-NN`.
    pub target: String,
    pub kind: ClaimKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
    /// The actor, with the machine part.
    pub by: String,
    /// The process id of the sidecar that recorded the claim.
    pub pid: u32,
    /// Unix seconds.
    #[ts(type = "number")]
    pub since: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
struct ClaimsFile {
    #[serde(default)]
    claims: Vec<Claim>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClaimInput {
    pub target: String,
    #[serde(default)]
    pub kind: ClaimKind,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Record the claim when a peer claims the same task as `working`.
    #[serde(default, rename = "override")]
    pub override_conflict: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClaimConflict {
    pub machine: String,
    pub claim: Claim,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClaimOutcome {
    /// False when a conflict stopped the claim.
    pub recorded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claim>,
    /// The peer claims on the same task.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<ClaimConflict>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

fn claims_path(root: &Path) -> std::path::PathBuf {
    peering_dir(root).join(CLAIMS_FILE)
}

fn read_claims_file(root: &Path) -> ClaimsFile {
    read_json(&claims_path(root)).unwrap_or_default()
}

fn clean_paths(paths: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for path in paths {
        let path = path.trim().trim_start_matches("./").replace('\\', "/");
        if path.is_empty() {
            continue;
        }
        if path.starts_with('/') || path.contains(':') || path.split('/').any(|part| part == "..") {
            return Err(format!(
                "path '{path}' must be relative to the project root"
            ));
        }
        if !out.contains(&path) {
            out.push(path);
        }
    }
    if out.len() > PATHS_MAX {
        return Err(format!("give at most {PATHS_MAX} paths"));
    }
    Ok(out)
}

fn clean_text(value: Option<&str>, name: &str) -> Result<Option<String>, String> {
    let Some(value) = value else { return Ok(None) };
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if value.chars().count() > TEXT_MAX_CHARS {
        return Err(format!("{name} is longer than {TEXT_MAX_CHARS} characters"));
    }
    Ok((!value.is_empty()).then_some(value))
}

/// The presence of a sidecar: its start and its last tool call.
fn presence_times(root: &Path) -> BTreeMap<u32, u64> {
    let mut out = BTreeMap::new();
    let Ok(entries) = fs::read_dir(root.join(".lmbrain-lite/runtime")) else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(pid) = name
            .strip_prefix("sidecar-")
            .and_then(|rest| rest.strip_suffix(".json"))
            .and_then(|pid| pid.parse::<u32>().ok())
        else {
            continue;
        };
        let Some(record) = read_json::<serde_json::Value>(&entry.path()) else {
            continue;
        };
        let started = record.get("started").and_then(|v| v.as_u64()).unwrap_or(0);
        let last = record
            .get("last_call")
            .and_then(|call| call.get("at"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        out.insert(pid, started.max(last));
    }
    out
}

/// The local claims that still have an effect: the sidecar that recorded
/// the claim runs, and it made a call in the last 30 minutes. `current_pid`
/// is the sidecar that asks: its own claims are live while it runs, also
/// before its presence file shows the last call.
pub fn live_claims(root: &Path, current_pid: Option<u32>) -> Vec<Claim> {
    let presence = presence_times(root);
    let now = now_secs();
    read_claims_file(root)
        .claims
        .into_iter()
        .filter(|claim| {
            if Some(claim.pid) == current_pid {
                return true;
            }
            presence
                .get(&claim.pid)
                .is_some_and(|last| now.saturating_sub(*last) <= CLAIM_EXPIRY_SECS)
        })
        .collect()
}

/// Record a claim for the sidecar `pid`.
pub fn claim(root: &Path, input: &ClaimInput, by: &str, pid: u32) -> Result<ClaimOutcome, String> {
    let target = normalize_task_ref(&input.target)
        .ok_or_else(|| format!("'{}' is not M-NN/T-NN", input.target))?;
    let roadmap = crate::lite::read_roadmap(root);
    let (milestone, task) = target.split_once('/').unwrap_or_default();
    let task_state = roadmap
        .milestones
        .iter()
        .find(|m| super::normalize_milestone_key(&m.id) == milestone)
        .and_then(|m| m.tasks.iter().find(|t| t.id == task))
        .map(|t| t.state)
        .ok_or_else(|| format!("task {target} does not exist"))?;
    if matches!(
        task_state,
        crate::lite::TaskState::Done | crate::lite::TaskState::Dropped
    ) {
        return Err(format!("task {target} is {}", task_state.as_str()));
    }
    let paths = clean_paths(&input.paths)?;
    let note = clean_text(input.note.as_deref(), "note")?;
    let by = crate::machine::with_machine(root, by);

    let now = now_secs();
    let mut conflicts = Vec::new();
    let mut warnings = Vec::new();
    for peer in read_peers(root) {
        if peer.is_stale(now) {
            continue;
        }
        for other in &peer.snapshot.claims {
            if other.target == target
                && other.kind == ClaimKind::Working
                && input.kind == ClaimKind::Working
            {
                conflicts.push(ClaimConflict {
                    machine: peer.snapshot.machine.clone(),
                    claim: other.clone(),
                });
            } else if !paths.is_empty() && paths_overlap(&other.paths, &paths) {
                warnings.push(format!(
                    "{} claims {} with paths that overlap your paths: {}",
                    peer.snapshot.machine,
                    other.target,
                    other.paths.join(", ")
                ));
            }
        }
    }
    if !conflicts.is_empty() && !input.override_conflict {
        return Ok(ClaimOutcome {
            recorded: false,
            claim: None,
            conflicts,
            warnings,
        });
    }

    let record = Claim {
        target: target.clone(),
        kind: input.kind,
        paths,
        note,
        by,
        pid,
        since: now,
    };
    let _lock = WorkspaceLock::acquire(root).map_err(|error| error.to_string())?;
    let mut file = read_claims_file(root);
    let live: Vec<u32> = live_claims(root, Some(pid)).iter().map(|c| c.pid).collect();
    // Drop expired claims, and the earlier claim of this sidecar on the task.
    file.claims
        .retain(|c| live.contains(&c.pid) && !(c.pid == pid && c.target == target));
    file.claims.push(record.clone());
    write_json(&claims_path(root), &file).map_err(|error| error.to_string())?;
    Ok(ClaimOutcome {
        recorded: true,
        claim: Some(record),
        conflicts,
        warnings,
    })
}

/// Release the local claims on a task. Returns the number of released claims.
pub fn release(root: &Path, target: &str) -> Result<usize, String> {
    let target =
        normalize_task_ref(target).ok_or_else(|| format!("'{target}' is not M-NN/T-NN"))?;
    let _lock = WorkspaceLock::acquire(root).map_err(|error| error.to_string())?;
    Ok(release_target_unlocked(root, &target))
}

/// Release the local claims on `target` (already normalized). The caller
/// holds the workspace lock.
pub fn release_target_unlocked(root: &Path, target: &str) -> usize {
    let path = claims_path(root);
    if !path.exists() {
        return 0;
    }
    let mut file = read_claims_file(root);
    let before = file.claims.len();
    file.claims.retain(|claim| claim.target != target);
    let released = before - file.claims.len();
    if released > 0 {
        let _ = write_json(&path, &file);
    }
    released
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeKind {
    /// A change that has an effect on the work of the peer.
    HeadsUp,
    /// `main` does not compile or its tests fail at a commit.
    MainBroken,
    /// The repair of `main` is pushed.
    MainFixed,
}

impl NoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HeadsUp => "heads-up",
            Self::MainBroken => "main-broken",
            Self::MainFixed => "main-fixed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct Notice {
    pub id: String,
    pub kind: NoticeKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    pub by: String,
    /// Unix seconds.
    #[ts(type = "number")]
    pub at: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NoticeInput {
    pub kind: NoticeKind,
    pub text: String,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub commit: Option<String>,
}

/// Append a notice to `notices.jsonl`.
pub fn notice(root: &Path, input: &NoticeInput, by: &str) -> Result<Notice, String> {
    let text =
        clean_text(Some(&input.text), "text")?.ok_or_else(|| "text is required".to_string())?;
    let paths = clean_paths(&input.paths)?;
    let commit = input
        .commit
        .as_deref()
        .map(str::trim)
        .filter(|commit| !commit.is_empty())
        .map(str::to_string);
    if let Some(commit) = &commit {
        if commit.len() > 64 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("commit must be a commit hash".into());
        }
    }
    let at = now_secs();
    let notice = Notice {
        // The counter separates two notices of one session in one second.
        id: format!(
            "N-{at}-{}-{}",
            std::process::id(),
            NOTICE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ),
        kind: input.kind,
        text,
        paths,
        commit,
        by: crate::machine::with_machine(root, by),
        at,
    };
    let _lock = WorkspaceLock::acquire(root).map_err(|error| error.to_string())?;
    let path = peering_dir(root).join(NOTICES_FILE);
    fs::create_dir_all(peering_dir(root)).map_err(|error| error.to_string())?;
    // Keep only the notices of the window, so the file stays small.
    let kept: Vec<Notice> = read_notices(root, Some(at.saturating_sub(NOTICE_WINDOW_SECS)));
    if kept.len() > 200 {
        let content: String = kept
            .iter()
            .skip(kept.len() - 200)
            .filter_map(|n| serde_json::to_string(n).ok())
            .map(|line| line + "\n")
            .collect();
        super::write_text(&path, &content).map_err(|error| error.to_string())?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| error.to_string())?;
    let line = serde_json::to_string(&notice).map_err(|error| error.to_string())?;
    writeln!(file, "{line}").map_err(|error| error.to_string())?;
    Ok(notice)
}

/// The local notices, oldest first. `since`: only the notices at or after
/// this time.
pub fn read_notices(root: &Path, since: Option<u64>) -> Vec<Notice> {
    let Ok(source) = fs::read_to_string(peering_dir(root).join(NOTICES_FILE)) else {
        return Vec::new();
    };
    source
        .lines()
        .filter_map(|line| serde_json::from_str::<Notice>(line).ok())
        .filter(|notice| since.map_or(true, |since| notice.at >= since))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lite::{milestone_create, MilestoneCreate};

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".lmbrain-lite/milestones")).unwrap();
        milestone_create(
            dir.path(),
            MilestoneCreate {
                title: "Arena".into(),
                outcome: "The arena works.".into(),
                priority: None,
                tasks: vec!["Add the arena.".into(), "Add the camera.".into()],
                by: "lead".into(),
            },
        )
        .unwrap();
        dir
    }

    fn input(target: &str) -> ClaimInput {
        ClaimInput {
            target: target.into(),
            kind: ClaimKind::Working,
            paths: vec!["Assets/Scenes/Arena.unity".into()],
            note: None,
            override_conflict: false,
        }
    }

    #[test]
    fn a_claim_is_recorded_and_released() {
        let dir = workspace();
        let root = dir.path();
        let outcome = claim(root, &input("M-1/T-1"), "lead", 42).unwrap();
        assert!(outcome.recorded);
        assert_eq!(outcome.claim.unwrap().target, "M-01/T-01");
        // The sidecar that asks sees its own claim.
        assert_eq!(live_claims(root, Some(42)).len(), 1);
        // With no presence file, a claim of a different sidecar has no effect.
        assert!(live_claims(root, Some(7)).is_empty());
        assert_eq!(release(root, "M-01/T-01").unwrap(), 1);
        assert!(live_claims(root, Some(42)).is_empty());
    }

    #[test]
    fn a_claim_needs_an_open_task() {
        let dir = workspace();
        assert!(claim(dir.path(), &input("M-01/T-09"), "lead", 1).is_err());
        assert!(claim(dir.path(), &input("arena"), "lead", 1).is_err());
        let mut bad = input("M-01/T-01");
        bad.paths = vec!["../outside".into()];
        assert!(claim(dir.path(), &bad, "lead", 1).is_err());
    }

    #[test]
    fn notices_are_appended_and_read() {
        let dir = workspace();
        let root = dir.path();
        let first = notice(
            root,
            &NoticeInput {
                kind: NoticeKind::HeadsUp,
                text: "Renamed the Health type to Vitality.".into(),
                paths: vec!["Assets/Scripts/Health.cs".into()],
                commit: Some("abc1234".into()),
            },
            "lead",
        )
        .unwrap();
        assert_eq!(read_notices(root, None), vec![first]);
        assert!(notice(
            root,
            &NoticeInput {
                kind: NoticeKind::MainBroken,
                text: " ".into(),
                paths: vec![],
                commit: None,
            },
            "lead",
        )
        .is_err());
    }
}
