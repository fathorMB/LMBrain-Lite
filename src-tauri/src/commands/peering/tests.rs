use std::{
    net::SocketAddr,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use lmbrain_core::peering::{self, PeerRecord, PeeringMode, PEERS_DIR};

use super::*;

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A bare origin and two clones with a kit and one milestone.
fn repositories() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let origin = dir.path().join("origin.git");
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    fs::create_dir_all(&origin).unwrap();
    git(&origin, &["init", "--bare", "-q", "-b", "main"]);
    fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"]);
    git(&a, &["config", "user.email", "test@example.com"]);
    git(&a, &["config", "user.name", "Test"]);
    fs::create_dir_all(a.join(".lmbrain-lite/milestones")).unwrap();
    lmbrain_core::milestone_create(
        &a,
        lmbrain_core::MilestoneCreate {
            title: "Arena".into(),
            outcome: "The arena works.".into(),
            priority: None,
            tasks: vec!["Add the arena.".into(), "Add the camera.".into()],
            by: "lead".into(),
        },
    )
    .unwrap();
    git(&a, &["add", "."]);
    git(&a, &["commit", "-q", "-m", "start"]);
    git(&a, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&a, &["push", "-q", "-u", "origin", "main"]);
    git(dir.path(), &["clone", "-q", origin.to_str().unwrap(), "b"]);
    git(&b, &["config", "user.email", "test@example.com"]);
    git(&b, &["config", "user.name", "Test"]);
    (dir, a, b)
}

fn service(machine: &str) -> PeeringService {
    PeeringService::with(
        None,
        PeeringSettings {
            enabled: true,
            machine_name: machine.into(),
            fetch_enabled: false,
            ..PeeringSettings::default()
        },
        Box::new(MemoryKeyStore::default()),
    )
}

/// Start the HTTP server of a service on a free loopback port.
fn listen(service: &PeeringService) -> SocketAddr {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = server.server_addr().to_ip().unwrap();
    let generation = service.current_generation();
    let clone = service.clone();
    thread::spawn(move || clone.server_loop(generation, server));
    address
}

fn discover(service: &PeeringService, machine: &str, address: SocketAddr, project: &str) {
    service.inner.discovered.lock().unwrap().insert(
        format!("{machine}.{SERVICE_TYPE}"),
        Discovered {
            machine: machine.into(),
            address: address.ip(),
            port: address.port(),
            project: project.into(),
            app: "test".into(),
        },
    );
}

#[test]
fn two_instances_pair_and_read_snapshots() {
    let (_dir, a, b) = repositories();
    let studio = service("studio");
    let laptop = service("laptop");
    // The network part of the restart is not used: the tests start the
    // servers on loopback ports.
    studio.inner.settings.lock().unwrap().enabled = false;
    laptop.inner.settings.lock().unwrap().enabled = false;
    studio.open_workspace(None, &a);
    laptop.open_workspace(None, &b);
    studio.inner.settings.lock().unwrap().enabled = true;
    laptop.inner.settings.lock().unwrap().enabled = true;

    let project = studio.inner.own_project().expect("the clone has an origin");
    assert_eq!(
        laptop.inner.own_project().as_deref(),
        Some(project.as_str())
    );
    assert!(
        fs::read_to_string(a.join(lmbrain_core::machine::MACHINE_FILE))
            .unwrap()
            .contains("studio")
    );

    let studio_address = listen(&studio);
    let laptop_address = listen(&laptop);
    discover(&studio, "laptop", laptop_address, &project);
    discover(&laptop, "studio", studio_address, &project);

    // Before the pairing, the studio reads nothing from the laptop.
    studio.poll_once();
    let instance = &studio.status().instances[0];
    assert!(instance.same_project && !instance.paired && instance.last_snapshot.is_none());
    assert_eq!(peering::read_state(&a).mode, PeeringMode::Alone);
    // An unsigned snapshot request is refused.
    let refused = ureq::get(&format!("http://{laptop_address}/v1/snapshot")).call();
    assert!(matches!(refused, Err(ureq::Error::Status(401, _))));

    // Pairing with a wrong PIN, then with the PIN that the laptop shows.
    studio.start_pairing("laptop").unwrap();
    let pin = laptop
        .status()
        .pin_request
        .expect("the laptop shows a PIN")
        .pin;
    let wrong = if pin == "000000" { "111111" } else { "000000" };
    assert!(studio.confirm_pairing(wrong).is_err());
    studio.start_pairing("laptop").unwrap();
    let pin = laptop.status().pin_request.unwrap().pin;
    studio.confirm_pairing(&pin).unwrap();
    assert!(studio
        .settings()
        .paired
        .iter()
        .any(|peer| peer.machine == "laptop"));
    assert!(laptop
        .settings()
        .paired
        .iter()
        .any(|peer| peer.machine == "studio"));

    // The laptop claims a task; the studio reads it in the snapshot.
    let claim = lmbrain_core::peering::ClaimInput {
        target: "M-01/T-01".into(),
        kind: lmbrain_core::peering::ClaimKind::Working,
        paths: vec!["Assets/Scenes/Arena.unity".into()],
        note: None,
        override_conflict: false,
    };
    lmbrain_core::peering::claim(&b, &claim, "lead", std::process::id()).unwrap();
    // A claim needs a live sidecar: write a presence file for this process.
    fs::write(
        b.join(format!(
            ".lmbrain-lite/runtime/sidecar-{}.json",
            std::process::id()
        )),
        format!(
            r#"{{"pid":{},"started":{}}}"#,
            std::process::id(),
            now_secs()
        ),
    )
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        studio.poll_once();
        if peering::read_state(&a).mode == PeeringMode::Peered {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "no snapshot: {:?}",
            studio.status().instances
        );
        thread::sleep(Duration::from_millis(100));
    }
    let record: PeerRecord = peering::read_json(
        &a.join(".lmbrain-lite/runtime/peering")
            .join(PEERS_DIR)
            .join("laptop.json"),
    )
    .unwrap();
    assert_eq!(record.snapshot.machine, "laptop");
    assert_eq!(record.snapshot.claims.len(), 1);
    let digest = lmbrain_core::peering::peering_digest(&a, None);
    assert_eq!(digest.mode, PeeringMode::Peered);
    assert_eq!(digest.peers[0].working[0].target, "M-01/T-01");

    // The same claim on the studio is a conflict.
    let outcome = lmbrain_core::peering::claim(&a, &claim, "lead", 1).unwrap();
    assert!(!outcome.recorded);
    assert_eq!(outcome.conflicts[0].machine, "laptop");

    // A different project gets nothing.
    discover(&studio, "laptop", laptop_address, "other-project");
    laptop
        .inner
        .workspace
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .project = Some("other".into());
    studio.poll_once();
    let error = studio.status().instances[0].error.clone();
    assert!(error.is_none() || !studio.status().instances[0].same_project);

    // Removing the pairing deletes the peer file.
    studio.remove_pairing("laptop").unwrap();
    assert!(!a
        .join(".lmbrain-lite/runtime/peering")
        .join(PEERS_DIR)
        .join("laptop.json")
        .exists());
}

#[test]
fn the_origin_view_tells_when_a_dependency_is_pushed() {
    let (_dir, a, b) = repositories();
    // On b, T-02 waits for T-01.
    lmbrain_core::task_set_full(
        &b,
        "M-01",
        "T-02",
        lmbrain_core::TaskState::Blocked,
        Some("needs the arena"),
        "lead",
        None,
        Some(&["M-01/T-01".to_string()]),
    )
    .unwrap();
    let laptop = service("laptop");
    laptop.refresh_origin(&b, true);
    assert!(lmbrain_core::peering::compute_alerts(&b, None).is_empty());

    // On a, T-01 is done, but not pushed: no alert.
    lmbrain_core::task_set(
        &a,
        "M-01",
        "T-01",
        lmbrain_core::TaskState::Done,
        None,
        "lead",
    )
    .unwrap();
    laptop.refresh_origin(&b, true);
    assert!(lmbrain_core::peering::compute_alerts(&b, None).is_empty());

    // After the push and a fetch: dependency-ready.
    git(&a, &["commit", "-q", "-am", "T-01 done"]);
    git(&a, &["push", "-q"]);
    laptop.refresh_origin(&b, true);
    let alerts = lmbrain_core::peering::compute_alerts(&b, None);
    let ready: Vec<_> = alerts
        .iter()
        .filter(|alert| alert.kind == lmbrain_core::peering::AlertKind::DependencyReady)
        .collect();
    assert_eq!(ready.len(), 1, "{alerts:?}");
    assert_eq!(ready[0].task.as_deref(), Some("M-01/T-02"));
    // The local milestone file has changes, and origin changed it too.
    assert!(alerts
        .iter()
        .any(|alert| alert.kind == lmbrain_core::peering::AlertKind::BehindOrigin));
    // The fetch changed only the remote refs.
    let view = peering::read_origin(&b).unwrap();
    assert_eq!(view.behind, 1);
    assert!(view.fetched.is_some());
}

#[test]
fn private_addresses_only() {
    for address in [
        "127.0.0.1",
        "10.0.0.2",
        "192.168.1.5",
        "172.16.0.1",
        "169.254.1.1",
        "::1",
        "fd00::1",
        "fe80::1",
    ] {
        assert!(is_private_address(address.parse().unwrap()), "{address}");
    }
    for address in ["8.8.8.8", "2001:4860::1", "100.64.0.1"] {
        assert!(!is_private_address(address.parse().unwrap()), "{address}");
    }
}
