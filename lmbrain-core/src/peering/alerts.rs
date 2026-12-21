//! The alerts for the agent (#96, #100).
//!
//! An alert tells what is observed. It gives no instruction. Each alert has
//! a stable id, so the sidecar gives each alert one time to each session.
//! The alerts of `origin` need only `origin.json`. The other alerts need a
//! peer on the same project.

use std::{collections::BTreeSet, path::Path};

use serde::{Deserialize, Serialize};

use super::{
    claims::{live_claims, Claim, ClaimKind, NoticeKind},
    now_secs, paths_overlap, read_origin, read_peers, roadmap_task_states,
};
use crate::lite::TaskState;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
pub enum AlertKind {
    /// A task in a local `waits_for` is done on `origin`, and this checkout
    /// does not have that commit.
    DependencyReady,
    /// A peer set a task in a local `waits_for` to done, but did not push it.
    DependencyDoneLocal,
    /// This checkout is behind `origin`, and the missing commits change a
    /// local dirty path or a path of a local claim.
    BehindOrigin,
    /// A peer claims a local task, or a path of a local claim.
    ClaimConflict,
    /// A peer notice about a change that has an effect on this work.
    HeadsUp,
    /// A peer says that `main` is broken.
    MainBroken,
    /// A peer says that `main` is repaired.
    MainFixed,
    /// A peer has a dirty path that a local claim covers.
    PeerDirtyOverlap,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct Alert {
    /// Stable: the same observation gives the same id.
    pub id: String,
    pub kind: AlertKind,
    pub text: String,
    /// The machine of the peer, when a peer is the source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub machine: Option<String>,
    /// The task that the alert is about (`M-NN/T-NN`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub paths: Vec<String>,
}

/// The paths that the local work covers: the dirty paths and the paths of
/// the local claims.
fn local_paths(dirty: &[String], claims: &[Claim]) -> Vec<String> {
    let mut paths: Vec<String> = dirty.to_vec();
    for claim in claims {
        paths.extend(claim.paths.iter().cloned());
    }
    paths
}

fn overlapping(globs: &[String], paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| paths_overlap(globs, std::slice::from_ref(path)))
        .take(10)
        .cloned()
        .collect()
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(9)]
}

/// The open alerts of the workspace now. `current_pid` is the sidecar that
/// asks (see [`live_claims`]).
pub fn compute_alerts(root: &Path, current_pid: Option<u32>) -> Vec<Alert> {
    let roadmap = crate::lite::read_roadmap(root);
    let local_states = roadmap_task_states(&roadmap);
    let origin = read_origin(root);
    let claims = live_claims(root, current_pid);
    let dirty = origin
        .as_ref()
        .map(|view| view.dirty.clone())
        .unwrap_or_default();
    let mut alerts = Vec::new();

    // The local blocked tasks and what they wait for.
    let mut waits: Vec<(String, String)> = Vec::new();
    for milestone in &roadmap.milestones {
        let key = super::normalize_milestone_key(&milestone.id);
        for task in &milestone.tasks {
            if task.state == TaskState::Blocked {
                for dependency in &task.waits_for {
                    waits.push((format!("{key}/{}", task.id), dependency.clone()));
                }
            }
        }
    }

    if let Some(view) = &origin {
        for (local, dependency) in &waits {
            let done_on_origin = view.task_states.get(dependency) == Some(&TaskState::Done);
            let done_here = local_states.get(dependency) == Some(&TaskState::Done);
            if done_on_origin && !done_here {
                alerts.push(Alert {
                    id: format!("dependency-ready:{local}:{dependency}"),
                    kind: AlertKind::DependencyReady,
                    text: format!(
                        "{dependency} is done on {} at {}. Your task {local} waits for it. This checkout does not have that commit.",
                        view.upstream,
                        short(&view.commit)
                    ),
                    machine: None,
                    task: Some(local.clone()),
                    commit: Some(view.commit.clone()),
                    paths: Vec::new(),
                });
            }
        }
        if view.behind > 0 {
            let touched = overlapping(&view.behind_paths, &local_paths(&dirty, &claims));
            let touched = if touched.is_empty() {
                overlapping(&local_paths(&dirty, &claims), &view.behind_paths)
            } else {
                touched
            };
            if !touched.is_empty() {
                alerts.push(Alert {
                    id: format!("behind-origin:{}", view.commit),
                    kind: AlertKind::BehindOrigin,
                    text: format!(
                        "This checkout is {} commit(s) behind {}. The missing commits change paths of your work.",
                        view.behind, view.upstream
                    ),
                    machine: None,
                    task: None,
                    commit: Some(view.commit.clone()),
                    paths: touched,
                });
            }
        }
    }

    let now = now_secs();
    let mine: BTreeSet<&str> = claims.iter().map(|claim| claim.target.as_str()).collect();
    let my_paths = local_paths(&dirty, &claims);
    for peer in read_peers(root) {
        if peer.is_stale(now) {
            continue;
        }
        let snapshot = &peer.snapshot;
        let machine = snapshot.machine.clone();

        for (local, dependency) in &waits {
            let done_by_peer = snapshot.task_states.get(dependency) == Some(&TaskState::Done);
            let done_on_origin = origin
                .as_ref()
                .is_some_and(|view| view.task_states.get(dependency) == Some(&TaskState::Done));
            let done_here = local_states.get(dependency) == Some(&TaskState::Done);
            if done_by_peer && !done_on_origin && !done_here {
                alerts.push(Alert {
                    id: format!("dependency-done-local:{machine}:{local}:{dependency}"),
                    kind: AlertKind::DependencyDoneLocal,
                    text: format!(
                        "{machine} set {dependency} to done, but the commit is not on origin yet. Your task {local} waits for it."
                    ),
                    machine: Some(machine.clone()),
                    task: Some(local.clone()),
                    commit: None,
                    paths: Vec::new(),
                });
            }
        }

        for other in &snapshot.claims {
            let same_task =
                other.kind == ClaimKind::Working && mine.contains(other.target.as_str());
            let own_paths: Vec<String> = claims.iter().flat_map(|c| c.paths.clone()).collect();
            let shared = if other.paths.is_empty() || own_paths.is_empty() {
                Vec::new()
            } else {
                overlapping(&other.paths, &own_paths)
            };
            if same_task || !shared.is_empty() {
                alerts.push(Alert {
                    id: format!("claim-conflict:{machine}:{}:{}", other.target, other.since),
                    kind: AlertKind::ClaimConflict,
                    text: if same_task {
                        format!("{machine} also works on {}.", other.target)
                    } else {
                        format!(
                            "{machine} works on {} with paths that overlap your claims.",
                            other.target
                        )
                    },
                    machine: Some(machine.clone()),
                    task: Some(other.target.clone()),
                    commit: None,
                    paths: shared,
                });
            }
        }

        for notice in &snapshot.notices {
            let (kind, relevant, paths) = match notice.kind {
                NoticeKind::HeadsUp => {
                    if notice.paths.is_empty() {
                        (AlertKind::HeadsUp, true, Vec::new())
                    } else {
                        let touched = overlapping(&notice.paths, &my_paths);
                        let touched = if touched.is_empty() {
                            overlapping(&my_paths, &notice.paths)
                        } else {
                            touched
                        };
                        (AlertKind::HeadsUp, !touched.is_empty(), touched)
                    }
                }
                NoticeKind::MainBroken => (AlertKind::MainBroken, true, Vec::new()),
                NoticeKind::MainFixed => (AlertKind::MainFixed, true, Vec::new()),
            };
            if relevant {
                alerts.push(Alert {
                    id: format!("notice:{machine}:{}", notice.id),
                    kind,
                    text: format!("{machine} ({}): {}", notice.kind.as_str(), notice.text),
                    machine: Some(machine.clone()),
                    task: None,
                    commit: notice.commit.clone(),
                    paths,
                });
            }
        }

        let claim_paths: Vec<String> = claims.iter().flat_map(|c| c.paths.clone()).collect();
        if !claim_paths.is_empty() {
            let touched = overlapping(&claim_paths, &snapshot.git.dirty);
            if !touched.is_empty() {
                alerts.push(Alert {
                    id: format!("peer-dirty-overlap:{machine}:{}", touched.join(",")),
                    kind: AlertKind::PeerDirtyOverlap,
                    text: format!(
                        "{machine} has changes that are not committed in paths of your claims."
                    ),
                    machine: Some(machine.clone()),
                    task: None,
                    commit: None,
                    paths: touched,
                });
            }
        }
    }
    alerts.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.id.cmp(&b.id)));
    alerts.dedup_by(|a, b| a.id == b.id);
    alerts
}
