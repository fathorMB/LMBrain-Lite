//! The snapshot that an instance publishes to its peers (#98).

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{
    claims::{live_claims, read_notices, Claim, Notice, NoticeKind, NOTICE_WINDOW_SECS},
    git, now_secs, roadmap_max_ids, roadmap_task_states, MaxIds, TaskStates,
};
use crate::lite::{TaskState, KIT_DIR};

/// The most dirty paths in a snapshot.
pub const DIRTY_LIMIT: usize = 200;
/// The log lines in a snapshot.
pub const LOG_LINES: usize = 10;
/// The longest note in a snapshot.
pub const NOTE_MAX_CHARS: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default, ts_rs::TS)]
pub struct SnapshotGit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub branch: Option<String>,
    pub head: String,
    /// The upstream ref, for example `origin/main`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub upstream: Option<String>,
    /// The commit of the upstream ref in this checkout. After a push, it is
    /// the pushed commit. A peer that sees a new value fetches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub upstream_commit: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub dirty: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct SnapshotTask {
    pub id: String,
    pub title: String,
    pub state: TaskState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub waits_for: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct SnapshotMilestone {
    pub id: String,
    pub title: String,
    /// The open and blocked tasks.
    pub tasks: Vec<SnapshotTask>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct SnapshotSession {
    pub client: Option<String>,
    pub last_tool: Option<String>,
    /// Unix seconds of the last tool call or of the start.
    #[ts(type = "number")]
    pub last_seen: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum MainHealthState {
    Ok,
    Broken,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default, ts_rs::TS)]
pub struct MainHealth {
    pub state: MainHealthState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PeerSnapshot {
    pub machine: String,
    pub app: String,
    /// The project hash (see [`super::project_hash`]).
    pub project: String,
    /// Unix seconds.
    #[ts(type = "number")]
    pub taken: u64,
    pub git: SnapshotGit,
    pub sessions: Vec<SnapshotSession>,
    /// The `active` milestones, with their open and blocked tasks.
    pub active: Vec<SnapshotMilestone>,
    /// `M-NN/T-NN` to the state of each task in this checkout.
    #[ts(type = "Record<string, string>")]
    pub task_states: TaskStates,
    pub claims: Vec<Claim>,
    pub notices: Vec<Notice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
    /// The last log lines, newest first.
    pub log: Vec<String>,
    pub max_ids: MaxIds,
    pub main_health: MainHealth,
}

/// The health of `main` from the local notices: the newest `main-broken` or
/// `main-fixed` notice decides.
pub fn main_health(notices: &[Notice]) -> MainHealth {
    notices
        .iter()
        .rev()
        .find(|notice| matches!(notice.kind, NoticeKind::MainBroken | NoticeKind::MainFixed))
        .map(|notice| MainHealth {
            state: if notice.kind == NoticeKind::MainBroken {
                MainHealthState::Broken
            } else {
                MainHealthState::Ok
            },
            commit: notice.commit.clone(),
            reason: Some(notice.text.clone()),
        })
        .unwrap_or_default()
}

/// The sessions of this checkout, from the presence files of the sidecars.
fn sessions(root: &Path) -> Vec<SnapshotSession> {
    let Ok(entries) = std::fs::read_dir(root.join(KIT_DIR).join("runtime")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.starts_with("sidecar-") && name.ends_with(".json")) {
            continue;
        }
        let Some(record) = super::read_json::<serde_json::Value>(&entry.path()) else {
            continue;
        };
        let started = record.get("started").and_then(|v| v.as_u64()).unwrap_or(0);
        let last_call = record.get("last_call");
        let at = last_call
            .and_then(|call| call.get("at"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        out.push(SnapshotSession {
            client: record
                .get("client")
                .and_then(|client| client.get("name"))
                .and_then(|v| v.as_str())
                .map(str::to_string),
            last_tool: last_call
                .and_then(|call| call.get("tool"))
                .and_then(|v| v.as_str())
                .map(str::to_string),
            last_seen: started.max(at),
        });
    }
    out.sort_by_key(|session| std::cmp::Reverse(session.last_seen));
    out
}

/// Build the snapshot of this checkout.
pub fn build_snapshot(root: &Path, machine: &str, app: &str, project: &str) -> PeerSnapshot {
    let roadmap = crate::lite::read_roadmap(root);
    let upstream = git::upstream(root);
    let (ahead, behind) = upstream
        .as_deref()
        .and_then(|upstream| git::ahead_behind(root, upstream))
        .unwrap_or((0, 0));
    let upstream_commit = upstream
        .as_deref()
        .and_then(|upstream| git::text(root, &["rev-parse", "--verify", "--quiet", upstream]));
    let now = now_secs();
    let notices = read_notices(root, Some(now.saturating_sub(NOTICE_WINDOW_SECS)));
    let active = roadmap
        .milestones
        .iter()
        .filter(|milestone| milestone.status == "active")
        .map(|milestone| SnapshotMilestone {
            id: milestone.id.clone(),
            title: milestone.title.clone(),
            tasks: milestone
                .tasks
                .iter()
                .filter(|task| matches!(task.state, TaskState::Open | TaskState::Blocked))
                .map(|task| SnapshotTask {
                    id: task.id.clone(),
                    title: task.title.clone(),
                    state: task.state,
                    waits_for: task.waits_for.clone(),
                })
                .collect(),
        })
        .collect();
    let log = crate::lite::log_read(root, Some(LOG_LINES))
        .into_iter()
        .map(|entry| {
            format!(
                "{} | by:{} | {} | {} | {}",
                entry.timestamp,
                entry.by,
                entry.target.as_deref().unwrap_or("-"),
                entry.kind,
                entry.message
            )
        })
        .collect();
    PeerSnapshot {
        machine: machine.to_string(),
        app: app.to_string(),
        project: project.to_string(),
        taken: now,
        git: SnapshotGit {
            branch: git::branch(root),
            head: git::head(root).unwrap_or_default(),
            upstream,
            upstream_commit,
            ahead,
            behind,
            dirty: git::dirty_paths(root, DIRTY_LIMIT),
        },
        sessions: sessions(root),
        active,
        task_states: roadmap_task_states(&roadmap),
        claims: live_claims(root, None),
        main_health: main_health(&notices),
        notices,
        note: crate::lite::note_read(root)
            .map(|note| note.text.chars().take(NOTE_MAX_CHARS).collect()),
        log,
        max_ids: roadmap_max_ids(&roadmap),
    }
}

fn cut(text: &mut String, max: usize) {
    if text.chars().count() > max {
        *text = text.chars().take(max).collect();
    }
}

fn cut_list(list: &mut Vec<String>, count: usize, length: usize) {
    list.truncate(count);
    for item in list.iter_mut() {
        cut(item, length);
    }
}

impl PeerSnapshot {
    /// Keep each field of a received snapshot inside the limits of the
    /// sender. The receiver does not trust the other computer to keep them.
    pub fn limit(&mut self) {
        use super::claims::{PATHS_MAX, TEXT_MAX_CHARS};
        const PATH_CHARS: usize = 300;
        cut(&mut self.machine, 64);
        cut(&mut self.app, 32);
        cut_list(&mut self.git.dirty, DIRTY_LIMIT, PATH_CHARS);
        self.sessions.truncate(20);
        self.active.truncate(20);
        for milestone in &mut self.active {
            cut(&mut milestone.title, PATH_CHARS);
            milestone.tasks.truncate(100);
            for task in &mut milestone.tasks {
                cut(&mut task.title, PATH_CHARS);
                cut_list(&mut task.waits_for, 20, 32);
            }
        }
        while self.task_states.len() > 5000 {
            self.task_states.pop_last();
        }
        self.claims.truncate(50);
        for claim in &mut self.claims {
            cut(&mut claim.target, 32);
            cut(&mut claim.by, 64);
            cut_list(&mut claim.paths, PATHS_MAX, PATH_CHARS);
            if let Some(note) = &mut claim.note {
                cut(note, TEXT_MAX_CHARS);
            }
        }
        self.notices.truncate(50);
        for notice in &mut self.notices {
            cut(&mut notice.id, 64);
            cut(&mut notice.text, TEXT_MAX_CHARS);
            cut(&mut notice.by, 64);
            cut_list(&mut notice.paths, PATHS_MAX, PATH_CHARS);
        }
        if let Some(note) = &mut self.note {
            cut(note, NOTE_MAX_CHARS);
        }
        cut_list(&mut self.log, LOG_LINES, 500);
        if let Some(reason) = &mut self.main_health.reason {
            cut(reason, TEXT_MAX_CHARS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_received_snapshot_is_kept_inside_the_limits() {
        let mut snapshot: PeerSnapshot = serde_json::from_value(serde_json::json!({
            "machine": "laptop", "app": "1.4.0", "project": "p", "taken": 1,
            "git": { "head": "abc", "ahead": 0, "behind": 0, "dirty": vec!["a"; 900] },
            "sessions": [], "active": [], "task_states": {}, "claims": [],
            "notices": [{ "id": "N-1", "kind": "heads-up", "text": "x".repeat(10_000), "by": "lead", "at": 1 }],
            "note": "y".repeat(10_000),
            "log": vec!["z"; 100], "max_ids": { "milestone": 0, "tasks": {} },
            "main_health": { "state": "unknown" }
        }))
        .unwrap();
        snapshot.limit();
        assert_eq!(snapshot.git.dirty.len(), DIRTY_LIMIT);
        assert_eq!(
            snapshot.notices[0].text.chars().count(),
            super::super::claims::TEXT_MAX_CHARS
        );
        assert_eq!(
            snapshot.note.as_ref().unwrap().chars().count(),
            NOTE_MAX_CHARS
        );
        assert_eq!(snapshot.log.len(), LOG_LINES);
    }
}
