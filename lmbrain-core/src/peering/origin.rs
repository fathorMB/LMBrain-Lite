//! The view of the brain on `origin` (#96).
//!
//! The app runs `git fetch origin` and then calls [`build_origin_view`]. The
//! view tells which tasks are done on the upstream branch, how far the local
//! checkout is behind, and which paths the missing commits change. `git
//! fetch` changes only the remote refs: never the working tree or the local
//! branch.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{git, MaxIds, TaskStates};
use crate::lite::MILESTONES_DIR;

/// The most paths that the view keeps for `behind_paths` and `dirty`.
pub const PATH_LIMIT: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default, ts_rs::TS)]
pub struct OriginView {
    /// The upstream ref, for example `origin/main`.
    pub upstream: String,
    /// The commit of the upstream ref.
    pub commit: String,
    /// The local `HEAD`.
    pub head: String,
    pub ahead: u32,
    pub behind: u32,
    /// The paths that the commits of `behind` change.
    pub behind_paths: Vec<String>,
    /// The paths with local changes when the view was made.
    pub dirty: Vec<String>,
    /// `M-NN/T-NN` to the state of the task on the upstream branch.
    #[ts(type = "Record<string, string>")]
    pub task_states: TaskStates,
    pub max_ids: MaxIds,
    /// Unix seconds of the view.
    #[ts(type = "number")]
    pub computed: u64,
    /// Unix seconds of the last successful fetch, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub fetched: Option<u64>,
    /// The error of the last fetch, if it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fetch_error: Option<String>,
}

/// Run `git fetch` for the remote of the upstream. Returns the error text on
/// a failure.
pub fn fetch(root: &Path) -> Result<(), String> {
    let remote = git::upstream(root)
        .and_then(|upstream| {
            upstream
                .split_once('/')
                .map(|(remote, _)| remote.to_string())
        })
        .unwrap_or_else(|| "origin".to_string());
    git::run(root, &["fetch", "--quiet", "--no-tags", &remote]).map(|_| ())
}

/// Make the view from the refs that the checkout has now. `previous` is the
/// last view: when the upstream commit did not change, its task states are
/// kept, and git reads no milestone file again.
pub fn build_origin_view(root: &Path, previous: Option<&OriginView>) -> Option<OriginView> {
    let upstream = git::upstream(root)?;
    let commit = git::text(root, &["rev-parse", "--verify", "--quiet", &upstream])?;
    let head = git::head(root).unwrap_or_default();
    let (ahead, behind) = git::ahead_behind(root, &upstream).unwrap_or((0, 0));
    let behind_paths = if behind == 0 {
        Vec::new()
    } else {
        let range = format!("HEAD...{upstream}");
        git::run(root, &["diff", "--name-only", &range])
            .map(|out| {
                out.lines()
                    .map(|line| line.trim().replace('\\', "/"))
                    .filter(|line| !line.is_empty())
                    .take(PATH_LIMIT)
                    .collect()
            })
            .unwrap_or_default()
    };
    let (task_states, max_ids) = match previous.filter(|view| view.commit == commit) {
        Some(view) => (view.task_states.clone(), view.max_ids.clone()),
        None => read_upstream_roadmap(root, &commit),
    };
    Some(OriginView {
        upstream,
        commit,
        head,
        ahead,
        behind,
        behind_paths,
        dirty: git::dirty_paths(root, PATH_LIMIT),
        task_states,
        max_ids,
        computed: super::now_secs(),
        fetched: previous.and_then(|view| view.fetched),
        fetch_error: None,
    })
}

/// The task states and the highest IDs of the milestone files at `commit`.
fn read_upstream_roadmap(root: &Path, commit: &str) -> (TaskStates, MaxIds) {
    let mut states = TaskStates::new();
    let mut ids = MaxIds::default();
    let Ok(list) = git::run(
        root,
        &[
            "ls-tree",
            "--full-name",
            "--name-only",
            commit,
            &format!("{MILESTONES_DIR}/"),
        ],
    ) else {
        return (states, ids);
    };
    for path in list.lines().map(str::trim).filter(|p| p.ends_with(".md")) {
        let Ok(source) = git::run(root, &["show", &format!("{commit}:{path}")]) else {
            continue;
        };
        let Some((id, tasks)) = crate::lite::parse_milestone_tasks(&source) else {
            continue;
        };
        let key = super::normalize_milestone_key(&id);
        if let Some(number) = key.strip_prefix("M-").and_then(|n| n.parse::<u32>().ok()) {
            ids.milestone = ids.milestone.max(number);
        }
        let mut highest = 0;
        for task in tasks {
            if let Some(number) = task
                .id
                .strip_prefix("T-")
                .and_then(|n| n.parse::<u32>().ok())
            {
                highest = highest.max(number);
            }
            states.insert(format!("{key}/{}", task.id), task.state);
        }
        if highest > 0 {
            ids.tasks.insert(key, highest);
        }
    }
    (states, ids)
}
