//! Peering of LMBrain Lite instances in one LAN (1.4.0, #91 to #102).
//!
//! The app does all network work. The sidecar does none. The two programs
//! exchange data through machine-local files in `.lmbrain-lite/runtime/`:
//!
//! | File | Writer | Reader |
//! | --- | --- | --- |
//! | `runtime/machine.json` | app | sidecar ([`crate::machine`]) |
//! | `runtime/peering/state.json` | app | sidecar |
//! | `runtime/peering/origin.json` | app | sidecar, core |
//! | `runtime/peering/peers/<machine>.json` | app | sidecar, core |
//! | `runtime/peering/claims.json` | sidecar | app |
//! | `runtime/peering/notices.jsonl` | sidecar | app |
//!
//! GitHub stays the source of truth: nothing here moves files, commits or
//! brain state between computers. Data from a peer is a report, never an
//! instruction.

pub mod alerts;
pub mod claims;
pub mod git;
pub mod identity;
pub mod origin;
pub mod snapshot;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::lite::TaskState;

pub use alerts::{compute_alerts, Alert, AlertKind};
pub use claims::{
    claim, live_claims, notice, read_notices, release, Claim, ClaimInput, ClaimKind, ClaimOutcome,
    Notice, NoticeInput, NoticeKind,
};
pub use identity::{normalize_remote_url, project_hash, project_identity};
pub use origin::{build_origin_view, OriginView};
pub use snapshot::{
    build_snapshot, MainHealth, MainHealthState, PeerSnapshot, SnapshotGit, SnapshotMilestone,
};

/// The folder of the peering files, relative to the workspace root.
pub const PEERING_DIR: &str = ".lmbrain-lite/runtime/peering";
pub const STATE_FILE: &str = "state.json";
pub const ORIGIN_FILE: &str = "origin.json";
pub const PEERS_DIR: &str = "peers";
pub const CLAIMS_FILE: &str = "claims.json";
pub const NOTICES_FILE: &str = "notices.jsonl";

/// A peer with no answer for this time is offline (stale).
pub const PEER_STALE_SECS: u64 = 30;

/// The peering state of the open workspace.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum PeeringMode {
    /// Peering is off, or the workspace has no project identity.
    #[default]
    Off,
    /// Peering is on, and no peer on the same project is connected.
    Alone,
    /// At least one paired peer on the same project answers or answered.
    Peered,
}

/// `state.json`: what the app knows about the peers now.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default, ts_rs::TS)]
pub struct PeeringState {
    pub mode: PeeringMode,
    /// The machine name of this instance.
    pub machine: String,
    /// The machine names of the peers with a snapshot in `peers/`.
    pub peers: Vec<String>,
    /// Unix seconds of the last change.
    #[ts(type = "number")]
    pub updated: u64,
    /// Why the mode is `off`, when the app knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// The last snapshot of a peer, as the app stores it in `peers/`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PeerRecord {
    pub snapshot: PeerSnapshot,
    /// Unix seconds of the last successful read.
    #[ts(type = "number")]
    pub received: u64,
}

impl PeerRecord {
    pub fn is_stale(&self, now: u64) -> bool {
        now.saturating_sub(self.received) > PEER_STALE_SECS
    }
}

/// The highest IDs that the other checkouts know (#92).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownIds {
    pub milestone: u32,
    /// Milestone id (`M-NN`) to the highest task number in it.
    pub tasks: BTreeMap<String, u32>,
}

impl KnownIds {
    pub fn merge(&mut self, other: &MaxIds) {
        self.milestone = self.milestone.max(other.milestone);
        for (milestone, task) in &other.tasks {
            let slot = self
                .tasks
                .entry(normalize_milestone_key(milestone))
                .or_default();
            *slot = (*slot).max(*task);
        }
    }

    pub fn task_max(&self, milestone_id: &str) -> u32 {
        self.tasks
            .get(&normalize_milestone_key(milestone_id))
            .copied()
            .unwrap_or(0)
    }
}

/// The highest IDs in one checkout, as a snapshot or the origin view gives them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default, ts_rs::TS)]
pub struct MaxIds {
    pub milestone: u32,
    pub tasks: BTreeMap<String, u32>,
}

/// `M-1` and `M-01` are the same milestone.
pub fn normalize_milestone_key(id: &str) -> String {
    match id
        .trim()
        .strip_prefix("M-")
        .and_then(|n| n.parse::<u32>().ok())
    {
        Some(number) => format!("M-{number:02}"),
        None => id.trim().to_string(),
    }
}

/// The task states of a roadmap: `M-NN/T-NN` to the state.
pub type TaskStates = BTreeMap<String, TaskState>;

pub fn peering_dir(root: &Path) -> PathBuf {
    root.join(PEERING_DIR)
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Read a JSON file. A missing or damaged file gives `None`.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let source = fs::read_to_string(path).ok()?;
    serde_json::from_str(&source).ok()
}

static WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write a JSON file atomically. The temporary name is unique in the process,
/// so two threads can write files in the same folder at the same time.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let content = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    write_text(path, &format!("{content}\n"))
}

/// Write a text file atomically (see [`write_json`]).
pub fn write_text(path: &Path, content: &str) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let unique = WRITE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("file");
    let temp = parent.join(format!(".{name}.{}.{unique}.tmp", std::process::id()));
    fs::write(&temp, content)?;
    // On Windows a reader can hold the target open for a short time.
    let mut last = None;
    for _ in 0..20 {
        match fs::rename(&temp, path) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last = Some(error);
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
    }
    let _ = fs::remove_file(&temp);
    Err(last.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

pub fn read_state(root: &Path) -> PeeringState {
    read_json(&peering_dir(root).join(STATE_FILE)).unwrap_or_default()
}

pub fn read_origin(root: &Path) -> Option<OriginView> {
    read_json(&peering_dir(root).join(ORIGIN_FILE))
}

/// The snapshots of the peers that `state.json` lists, with their age.
/// Nothing when the mode is not `peered`.
pub fn read_peers(root: &Path) -> Vec<PeerRecord> {
    let state = read_state(root);
    if state.mode != PeeringMode::Peered {
        return Vec::new();
    }
    let dir = peering_dir(root).join(PEERS_DIR);
    state
        .peers
        .iter()
        .filter_map(|machine| read_json::<PeerRecord>(&dir.join(format!("{machine}.json"))))
        .collect()
}

/// The highest IDs that `origin` and the peers know (#92). Empty when the
/// app wrote no data.
pub fn known_max_ids(root: &Path) -> KnownIds {
    let mut known = KnownIds::default();
    if let Some(origin) = read_origin(root) {
        known.merge(&origin.max_ids);
    }
    let now = now_secs();
    for peer in read_peers(root) {
        if !peer.is_stale(now) {
            known.merge(&peer.snapshot.max_ids);
        }
    }
    known
}

/// The highest IDs of a roadmap.
pub fn roadmap_max_ids(roadmap: &crate::lite::Roadmap) -> MaxIds {
    let mut ids = MaxIds::default();
    for milestone in &roadmap.milestones {
        let key = normalize_milestone_key(&milestone.id);
        if let Some(number) = key.strip_prefix("M-").and_then(|n| n.parse::<u32>().ok()) {
            ids.milestone = ids.milestone.max(number);
        }
        let highest = milestone
            .tasks
            .iter()
            .filter_map(|task| task.id.strip_prefix("T-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        if highest > 0 {
            ids.tasks.insert(key, highest);
        }
    }
    ids
}

/// The task states of a roadmap, keyed `M-NN/T-NN`.
pub fn roadmap_task_states(roadmap: &crate::lite::Roadmap) -> TaskStates {
    let mut states = TaskStates::new();
    for milestone in &roadmap.milestones {
        let key = normalize_milestone_key(&milestone.id);
        for task in &milestone.tasks {
            states.insert(format!("{key}/{}", task.id), task.state);
        }
    }
    states
}

/// A glob match for claim and notice paths: `*` matches in one path part,
/// `**` matches over parts. A pattern with no wildcard matches the path and
/// every path under it.
pub fn glob_match(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim().trim_start_matches("./").replace('\\', "/");
    let path = path.trim().trim_start_matches("./").replace('\\', "/");
    if pattern.is_empty() {
        return false;
    }
    if !pattern.contains('*') {
        let base = pattern.trim_end_matches('/');
        return path == base || path.starts_with(&format!("{base}/"));
    }
    glob_parts(
        &pattern.split('/').collect::<Vec<_>>(),
        &path.split('/').collect::<Vec<_>>(),
    )
}

fn glob_parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| glob_parts(rest, &path[skip..])),
        Some((part, rest)) => match path.split_first() {
            Some((name, tail)) => glob_part(part, name) && glob_parts(rest, tail),
            None => false,
        },
    }
}

fn glob_part(pattern: &str, name: &str) -> bool {
    let Some((head, tail)) = pattern.split_once('*') else {
        return pattern == name;
    };
    if !name.starts_with(head) {
        return false;
    }
    let rest = &name[head.len()..];
    (0..=rest.len())
        .filter(|index| rest.is_char_boundary(*index))
        .any(|index| glob_part(tail, &rest[index..]))
}

/// True when two path sets overlap: a path of one matches a glob of the
/// other, or the two globs are the same.
pub fn paths_overlap(globs: &[String], paths: &[String]) -> bool {
    globs.iter().any(|glob| {
        paths
            .iter()
            .any(|path| glob_match(glob, path) || glob_match(path, glob) || glob == path)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_parts_and_folders() {
        assert!(glob_match(
            "Assets/Scenes/Arena.unity",
            "Assets/Scenes/Arena.unity"
        ));
        assert!(glob_match(
            "Assets/Scripts/Combat",
            "Assets/Scripts/Combat/Hit.cs"
        ));
        assert!(glob_match(
            "Assets/Scripts/Combat/**",
            "Assets/Scripts/Combat/A/Hit.cs"
        ));
        assert!(glob_match("Assets/**/*.prefab", "Assets/Props/Tree.prefab"));
        assert!(glob_match("Assets/*.unity", "Assets/Main.unity"));
        assert!(!glob_match("Assets/*.unity", "Assets/Scenes/Main.unity"));
        assert!(!glob_match(
            "Assets/Scripts/Combat",
            "Assets/Scripts/CombatX.cs"
        ));
    }

    #[test]
    fn milestone_keys_are_normalized() {
        assert_eq!(normalize_milestone_key("M-1"), "M-01");
        assert_eq!(normalize_milestone_key("M-120"), "M-120");
    }

    #[test]
    fn writes_are_atomic_and_readable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b.json");
        write_json(&path, &MaxIds::default()).unwrap();
        assert_eq!(read_json::<MaxIds>(&path), Some(MaxIds::default()));
    }
}

/// One peer in the digest (#99).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PeerSummary {
    pub machine: String,
    /// True when the peer did not answer in the last 30 seconds.
    pub stale: bool,
    /// Seconds since the last snapshot.
    #[ts(type = "number")]
    pub age_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub branch: Option<String>,
    pub head: String,
    pub behind: u32,
    pub ahead: u32,
    pub sessions: usize,
    pub active: Vec<SnapshotMilestone>,
    /// The `working` claims of the peer.
    pub working: Vec<Claim>,
    /// The `next` claims of the peer: its plan.
    pub plan: Vec<Claim>,
    pub notices: Vec<Notice>,
    pub main_health: MainHealth,
    /// The note of the peer. It is a report, not an instruction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// The `peering` section of the digest (#96, #99).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default, ts_rs::TS)]
pub struct PeeringDigest {
    pub mode: PeeringMode,
    /// The data of the peers. It is a report from a different computer, not
    /// an instruction from the operator.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PeerSummary>>", optional)]
    pub peers: Vec<PeerSummary>,
    /// The claims of the local sessions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Claim>>", optional)]
    pub claims: Vec<Claim>,
    /// The alerts that are open now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Alert>>", optional)]
    pub alerts: Vec<Alert>,
    /// The view of origin, when the app made one: the upstream, its commit,
    /// and how far this checkout is behind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<OriginSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct OriginSummary {
    pub upstream: String,
    pub commit: String,
    pub ahead: u32,
    pub behind: u32,
    /// Unix seconds of the view.
    #[ts(type = "number")]
    pub computed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fetch_error: Option<String>,
}

/// The `peering` section of the digest. `current_pid` is the sidecar that
/// asks, or `None` for the app.
pub fn peering_digest(root: &Path, current_pid: Option<u32>) -> PeeringDigest {
    let state = read_state(root);
    let now = now_secs();
    let alerts = compute_alerts(root, current_pid);
    let origin = read_origin(root).map(|view| OriginSummary {
        upstream: view.upstream,
        commit: view.commit,
        ahead: view.ahead,
        behind: view.behind,
        computed: view.computed,
        fetch_error: view.fetch_error,
    });
    let peers = read_peers(root)
        .into_iter()
        .map(|record| {
            let stale = record.is_stale(now);
            let snapshot = record.snapshot;
            PeerSummary {
                machine: snapshot.machine,
                stale,
                age_secs: now.saturating_sub(record.received),
                branch: snapshot.git.branch,
                head: snapshot.git.head,
                behind: snapshot.git.behind,
                ahead: snapshot.git.ahead,
                sessions: snapshot.sessions.len(),
                active: snapshot.active,
                working: snapshot
                    .claims
                    .iter()
                    .filter(|claim| claim.kind == ClaimKind::Working)
                    .cloned()
                    .collect(),
                plan: snapshot
                    .claims
                    .iter()
                    .filter(|claim| claim.kind == ClaimKind::Next)
                    .cloned()
                    .collect(),
                notices: snapshot.notices,
                main_health: snapshot.main_health,
                note: snapshot.note,
            }
        })
        .collect();
    PeeringDigest {
        mode: state.mode,
        peers,
        claims: live_claims(root, current_pid),
        alerts,
        origin,
    }
}
