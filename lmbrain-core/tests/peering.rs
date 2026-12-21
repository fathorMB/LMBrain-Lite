//! Peering and the prerequisites for two agents on one branch (1.4.0).

use std::fs;

use lmbrain_core::peering::{
    self, compute_alerts, AlertKind, ClaimInput, ClaimKind, MaxIds, NoticeInput, NoticeKind,
    PeerRecord, PeeringMode, PeeringState, PEERS_DIR, STATE_FILE,
};
use lmbrain_core::{
    build_diagnostics, log_append, log_read, milestone_create, read_roadmap, roadmap_is_stale,
    roadmap_regenerate, task_add, task_renumber, task_set, task_set_full, MilestoneCreate,
    TaskState, LOG_PATH, MILESTONES_DIR,
};

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".lmbrain-lite/milestones")).unwrap();
    for title in ["Arena", "Camera"] {
        milestone_create(
            dir.path(),
            MilestoneCreate {
                title: title.into(),
                outcome: "It works.".into(),
                priority: None,
                tasks: vec!["Add the first part.".into(), "Add the second part.".into()],
                by: "lead".into(),
            },
        )
        .unwrap();
    }
    dir
}

fn codes(root: &std::path::Path) -> Vec<String> {
    build_diagnostics(root)
        .into_iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn a_blocked_task_keeps_what_it_waits_for() {
    let dir = workspace();
    let root = dir.path();
    let task = task_set_full(
        root,
        "M-02",
        "T-01",
        TaskState::Blocked,
        Some("needs the arena"),
        "lead",
        None,
        Some(&["M-1/T-2".to_string()]),
    )
    .unwrap();
    assert_eq!(task.waits_for, vec!["M-01/T-02".to_string()]);
    let file = fs::read_to_string(root.join(MILESTONES_DIR).join("M-02.md")).unwrap();
    assert!(
        file.contains("— needs the arena [waits: M-01/T-02]"),
        "{file}"
    );
    let roadmap = read_roadmap(root);
    let read = &roadmap.milestones[1].tasks[0];
    assert_eq!(read.reason.as_deref(), Some("needs the arena"));
    assert_eq!(read.waits_for, vec!["M-01/T-02".to_string()]);
    let digest = lmbrain_core::build_digest(root);
    assert_eq!(
        digest.blocked_tasks[0].waits_for,
        vec!["M-01/T-02".to_string()]
    );

    // A new reason without waits_for keeps the list; open clears it.
    let task = task_set(
        root,
        "M-02",
        "T-01",
        TaskState::Blocked,
        Some("still"),
        "lead",
    )
    .unwrap();
    assert_eq!(task.waits_for.len(), 1);
    let task = task_set(root, "M-02", "T-01", TaskState::Open, None, "lead").unwrap();
    assert!(task.waits_for.is_empty());

    // Errors write nothing.
    let before = fs::read_to_string(root.join(MILESTONES_DIR).join("M-02.md")).unwrap();
    for (list, state) in [
        (vec!["M-09/T-01".to_string()], TaskState::Blocked),
        (vec!["M-02/T-01".to_string()], TaskState::Blocked),
        (vec!["arena".to_string()], TaskState::Blocked),
        (vec!["M-01/T-01".to_string()], TaskState::Done),
    ] {
        assert!(task_set_full(
            root,
            "M-02",
            "T-01",
            state,
            Some("x"),
            "lead",
            None,
            Some(&list)
        )
        .is_err());
    }
    assert_eq!(
        fs::read_to_string(root.join(MILESTONES_DIR).join("M-02.md")).unwrap(),
        before
    );
}

#[test]
fn duplicate_ids_are_found_and_repaired() {
    let dir = workspace();
    let root = dir.path();
    let path = root.join(MILESTONES_DIR).join("M-01.md");
    let source = fs::read_to_string(&path).unwrap();
    // A merge from a second checkout kept two T-02 lines.
    let merged = source.replace(
        "- [ ] T-02 Add the second part.",
        "- [ ] T-02 Add the second part.\n- [ ] T-02 Add the laptop part.",
    );
    fs::write(&path, merged).unwrap();
    assert!(codes(root).contains(&"task-id-duplicate".to_string()));
    let task = task_renumber(root, "M-01", "T-02", None, "lead").unwrap();
    assert_eq!(task.id, "T-03");
    assert_eq!(task.title, "Add the laptop part.");
    assert!(!codes(root).contains(&"task-id-duplicate".to_string()));
    assert!(
        task_renumber(root, "M-01", "T-02", None, "lead").is_err(),
        "no duplicate"
    );

    // Two files with one milestone number.
    let copy = fs::read_to_string(&path).unwrap();
    fs::write(
        root.join(MILESTONES_DIR).join("M-1.md"),
        copy.replace("id: M-01", "id: M-1"),
    )
    .unwrap();
    assert!(codes(root).contains(&"milestone-id-duplicate".to_string()));
}

#[test]
fn a_stale_roadmap_is_found_and_written_again() {
    let dir = workspace();
    let root = dir.path();
    assert!(!roadmap_is_stale(root));
    assert!(!codes(root).contains(&"roadmap-stale".to_string()));
    // A merge kept the local ROADMAP.md, but the milestone file changed.
    let path = root.join(MILESTONES_DIR).join("M-01.md");
    let source = fs::read_to_string(&path).unwrap();
    fs::write(&path, source.replace("- [ ] T-01", "- [x] T-01")).unwrap();
    assert!(roadmap_is_stale(root));
    assert!(codes(root).contains(&"roadmap-stale".to_string()));
    roadmap_regenerate(root).unwrap();
    assert!(!roadmap_is_stale(root));
}

#[test]
fn the_machine_part_goes_to_the_log() {
    let dir = workspace();
    let root = dir.path();
    lmbrain_core::machine::write_machine_name(root, "Studio PC").unwrap();
    log_append(root, "lead", None, "note", "From the studio.").unwrap();
    log_append(root, "operator@laptop", None, "note", "From the laptop.").unwrap();
    let log = fs::read_to_string(root.join(LOG_PATH)).unwrap();
    assert!(log.contains("by:lead@studio-pc | - | note | From the studio."));
    assert!(log.contains("by:operator@laptop | - | note | From the laptop."));
    assert_eq!(log_read(root, Some(1))[0].by, "operator@laptop");
    let insights = lmbrain_core::build_insights(root, chrono::Local::now().naive_local());
    let machines: Vec<&str> = insights
        .actors
        .machines
        .iter()
        .map(|m| m.machine.as_str())
        .collect();
    assert!(machines.contains(&"studio-pc") && machines.contains(&"laptop"));
}

/// Write a peer snapshot as the app does.
fn add_peer(root: &std::path::Path, snapshot: serde_json::Value) {
    let dir = root.join(".lmbrain-lite/runtime/peering");
    let machine = snapshot["machine"].as_str().unwrap().to_string();
    let record = serde_json::json!({ "snapshot": snapshot, "received": peering::now_secs() });
    fs::create_dir_all(dir.join(PEERS_DIR)).unwrap();
    fs::write(
        dir.join(PEERS_DIR).join(format!("{machine}.json")),
        record.to_string(),
    )
    .unwrap();
    let state = PeeringState {
        mode: PeeringMode::Peered,
        machine: "studio".into(),
        peers: vec![machine],
        updated: peering::now_secs(),
        reason: None,
    };
    fs::write(dir.join(STATE_FILE), serde_json::to_string(&state).unwrap()).unwrap();
}

fn snapshot(machine: &str) -> serde_json::Value {
    serde_json::json!({
        "machine": machine, "app": "1.4.0", "project": "p", "taken": peering::now_secs(),
        "git": { "head": "abc", "ahead": 0, "behind": 0, "dirty": [] },
        "sessions": [], "active": [], "task_states": {}, "claims": [], "notices": [],
        "log": [], "max_ids": { "milestone": 0, "tasks": {} }, "main_health": { "state": "unknown" }
    })
}

#[test]
fn new_ids_go_above_the_ids_of_the_peers() {
    let dir = workspace();
    let root = dir.path();
    let mut peer = snapshot("laptop");
    peer["max_ids"] = serde_json::to_value(MaxIds {
        milestone: 7,
        tasks: [("M-01".to_string(), 5)].into_iter().collect(),
    })
    .unwrap();
    add_peer(root, peer);
    let task = task_add(root, "M-01", "Add a third part.", "lead").unwrap();
    assert_eq!(task.id, "T-06");
    let milestone = milestone_create(
        root,
        MilestoneCreate {
            title: "Menu".into(),
            outcome: "It works.".into(),
            priority: None,
            tasks: vec!["Add the menu.".into()],
            by: "lead".into(),
        },
    )
    .unwrap();
    assert_eq!(milestone.id, "M-08");
}

#[test]
fn peer_data_gives_alerts_and_claim_conflicts() {
    let dir = workspace();
    let root = dir.path();
    task_set_full(
        root,
        "M-02",
        "T-01",
        TaskState::Blocked,
        Some("needs the arena"),
        "lead",
        None,
        Some(&["M-01/T-02".to_string()]),
    )
    .unwrap();
    let pid = std::process::id();
    let local = ClaimInput {
        target: "M-02/T-02".into(),
        kind: ClaimKind::Working,
        paths: vec!["Assets/Scenes/Arena.unity".into()],
        note: None,
        override_conflict: false,
    };
    peering::claim(root, &local, "lead", pid).unwrap();

    let mut peer = snapshot("laptop");
    peer["task_states"] = serde_json::json!({ "M-01/T-02": "done" });
    peer["git"]["dirty"] = serde_json::json!(["Assets/Scenes/Arena.unity"]);
    peer["claims"] = serde_json::json!([{ "target": "M-02/T-02", "kind": "working", "by": "lead@laptop", "pid": 9, "since": 1 }]);
    peer["notices"] = serde_json::json!([
        { "id": "N-1", "kind": "heads-up", "text": "Renamed the arena prefab.", "paths": ["Assets/Scenes/**"], "by": "lead@laptop", "at": 1 },
        { "id": "N-2", "kind": "heads-up", "text": "Changed the docs.", "paths": ["docs/**"], "by": "lead@laptop", "at": 1 },
        { "id": "N-3", "kind": "main-broken", "text": "main does not compile.", "by": "lead@laptop", "at": 2 }
    ]);
    add_peer(root, peer);

    let kinds: Vec<AlertKind> = compute_alerts(root, Some(pid))
        .into_iter()
        .map(|a| a.kind)
        .collect();
    for expected in [
        AlertKind::DependencyDoneLocal,
        AlertKind::ClaimConflict,
        AlertKind::HeadsUp,
        AlertKind::MainBroken,
        AlertKind::PeerDirtyOverlap,
    ] {
        assert!(kinds.contains(&expected), "{expected:?} in {kinds:?}");
    }
    // The notice about docs/ has no effect on this work.
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == AlertKind::HeadsUp)
            .count(),
        1
    );

    let digest = peering::peering_digest(root, Some(pid));
    assert_eq!(digest.mode, PeeringMode::Peered);
    assert_eq!(digest.peers[0].working[0].target, "M-02/T-02");
    assert_eq!(digest.claims.len(), 1);

    // A claim on the task of the peer is a conflict; override records it.
    peering::release(root, "M-02/T-02").unwrap();
    let outcome = peering::claim(root, &local, "lead", pid).unwrap();
    assert!(!outcome.recorded);
    let mut forced = local.clone();
    forced.override_conflict = true;
    assert!(peering::claim(root, &forced, "lead", pid).unwrap().recorded);
    // Done releases the claim.
    task_set(root, "M-02", "T-02", TaskState::Done, None, "lead").unwrap();
    assert!(peering::live_claims(root, Some(pid)).is_empty());

    // A stale peer gives no alert.
    let file = root
        .join(".lmbrain-lite/runtime/peering")
        .join(PEERS_DIR)
        .join("laptop.json");
    let mut record: PeerRecord = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    record.received = 1;
    fs::write(&file, serde_json::to_string(&record).unwrap()).unwrap();
    assert!(compute_alerts(root, Some(pid)).is_empty());
}

#[test]
fn notices_give_the_health_of_main() {
    let dir = workspace();
    let root = dir.path();
    let broken = NoticeInput {
        kind: NoticeKind::MainBroken,
        text: "main does not compile at abc1234.".into(),
        paths: vec![],
        commit: Some("abc1234".into()),
    };
    peering::notice(root, &broken, "lead").unwrap();
    let notices = peering::read_notices(root, None);
    assert_eq!(
        peering::snapshot::main_health(&notices).state,
        peering::MainHealthState::Broken
    );
    let fixed = NoticeInput {
        kind: NoticeKind::MainFixed,
        text: "The repair is pushed.".into(),
        paths: vec![],
        commit: None,
    };
    peering::notice(root, &fixed, "lead").unwrap();
    let notices = peering::read_notices(root, None);
    assert_eq!(
        peering::snapshot::main_health(&notices).state,
        peering::MainHealthState::Ok
    );
    let bad = NoticeInput {
        kind: NoticeKind::HeadsUp,
        text: "Text.".into(),
        paths: vec![],
        commit: Some("not a hash".into()),
    };
    assert!(peering::notice(root, &bad, "lead").is_err());
}
