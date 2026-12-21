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
    service
        .start_server(service.current_generation(), ("127.0.0.1", 0))
        .unwrap()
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

    // The laptop shows the request, but no PIN until its operator accepts.
    let started = studio.start_pairing("laptop").unwrap();
    let request = laptop
        .status()
        .pin_request
        .expect("the laptop shows the request");
    assert!(!request.accepted && request.pin.is_none());
    // The two screens show the same verification code.
    assert_eq!(started.pairing.unwrap().check, request.check);
    assert!(studio
        .confirm_pairing("123456")
        .unwrap_err()
        .contains("Accept"));
    assert!(studio.status().pairing.is_some(), "the pairing waits");

    // A wrong PIN, then the PIN that the laptop shows.
    laptop.accept_pin_request().unwrap();
    let pin = laptop.status().pin_request.unwrap().pin.unwrap();
    let wrong = if pin == "000000" { "111111" } else { "000000" };
    assert!(studio.confirm_pairing(wrong).is_err());
    assert!(
        studio.status().pairing.is_some(),
        "a wrong PIN can be typed again"
    );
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

/// Send a raw request to a server, as an attacker on the LAN can.
fn raw(address: SocketAddr, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> u16 {
    let mut request = ureq::request(method, &format!("http://{address}{path}"));
    for (name, value) in headers {
        request = request.set(name, value);
    }
    match request.send_string(body) {
        Ok(response) => response.status(),
        Err(ureq::Error::Status(code, _)) => code,
        Err(error) => panic!("{error}"),
    }
}

/// Start and reveal a pairing as a different computer, with raw requests.
fn begin(address: SocketAddr, machine: &str) -> u16 {
    let (_, public) = crypto::new_key_pair();
    let start =
        serde_json::json!({ "machine": machine, "commitment": crypto::commitment(&public) })
            .to_string();
    let code = raw(address, "POST", "/v1/pair/start", &[], &start);
    if code != 200 {
        return code;
    }
    let reveal = serde_json::json!({ "machine": machine, "public": public }).to_string();
    raw(address, "POST", "/v1/pair/reveal", &[], &reveal)
}

fn workspace_service(machine: &str) -> (tempfile::TempDir, PeeringService, SocketAddr) {
    let (dir, _a, b) = repositories();
    let service = service(machine);
    service.inner.settings.lock().unwrap().enabled = false;
    service.open_workspace(None, &b);
    service.inner.settings.lock().unwrap().enabled = true;
    let address = listen(&service);
    (dir, service, address)
}

#[test]
fn the_pairing_resists_a_computer_that_guesses_pins() {
    let (_dir, laptop, address) = workspace_service("laptop");
    let confirm = serde_json::json!({ "machine": "mallory", "proof": "00" }).to_string();

    // Without the acceptance of the operator, no PIN can be tried.
    assert_eq!(begin(address, "mallory"), 200);
    assert!(laptop.status().pin_request.is_some());
    assert_eq!(raw(address, "POST", "/v1/pair/confirm", &[], &confirm), 428);
    // A request that waits is never replaced, also by the same name.
    assert_eq!(begin(address, "mallory"), 409);
    // The operator accepts by mistake. Wrong PINs then stop the request.
    laptop.accept_pin_request().unwrap();
    for _ in 0..3 {
        assert_eq!(raw(address, "POST", "/v1/pair/confirm", &[], &confirm), 403);
    }
    assert!(laptop.status().pin_request.is_none());
    assert_eq!(begin(address, "mallory"), 200);
    laptop.accept_pin_request().unwrap();
    for _ in 0..2 {
        assert_eq!(raw(address, "POST", "/v1/pair/confirm", &[], &confirm), 403);
    }
    // Five wrong PINs from any computer: no new pairing for some minutes.
    assert_eq!(begin(address, "mallory"), 429);

    // A paired name cannot pair again, so its key stays.
    laptop.inner.lockout.lock().unwrap().1 = 0;
    laptop.store_pairing("studio", &[1u8; 32]).unwrap();
    assert_eq!(
        laptop.inner.lockout.lock().unwrap().0,
        0,
        "a success clears the count"
    );
    assert_eq!(begin(address, "studio"), 409);
    assert_eq!(laptop.inner.keys.get("studio"), Some([1u8; 32]));
}

#[test]
fn a_key_must_agree_with_its_commitment_and_starts_are_limited() {
    let (_dir, laptop, address) = workspace_service("laptop");
    // The initiator cannot change its key after it saw the key of this side.
    let (_, public) = crypto::new_key_pair();
    let (_, other) = crypto::new_key_pair();
    let start =
        serde_json::json!({ "machine": "mallory", "commitment": crypto::commitment(&public) })
            .to_string();
    assert_eq!(raw(address, "POST", "/v1/pair/start", &[], &start), 200);
    // The operator sees nothing before the reveal.
    assert!(laptop.status().pin_request.is_none());
    let reveal = serde_json::json!({ "machine": "mallory", "public": other }).to_string();
    assert_eq!(raw(address, "POST", "/v1/pair/reveal", &[], &reveal), 403);
    // A false reveal does not cancel the request: the real reveal still works.
    let real = serde_json::json!({ "machine": "mallory", "public": public }).to_string();
    assert_eq!(raw(address, "POST", "/v1/pair/reveal", &[], &real), 200);
    assert!(laptop.status().pin_request.is_some());
    laptop.decline_pin_request();

    // A start with no reveal holds the slot for a few seconds only.
    let (_, hidden) = crypto::new_key_pair();
    let start =
        serde_json::json!({ "machine": "mallory", "commitment": crypto::commitment(&hidden) })
            .to_string();
    assert_eq!(raw(address, "POST", "/v1/pair/start", &[], &start), 200);
    let expires = laptop
        .inner
        .responder
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .expires;
    assert!(expires <= now_secs() + REVEAL_SECS);
    laptop
        .inner
        .responder
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .expires = now_secs() - 1;

    // Decline clears the request, but not a pairing that this computer started.
    assert_eq!(begin(address, "mallory"), 200);
    laptop.decline_pin_request();
    assert!(laptop.status().pin_request.is_none());

    // One address can start at most five pairings in ten minutes.
    // Three starts so far; two more reach the limit.
    for _ in 0..2 {
        assert_eq!(begin(address, "mallory"), 200);
        laptop.decline_pin_request();
    }
    assert_eq!(begin(address, "mallory"), 429);
}

#[test]
fn web_pages_and_replays_are_refused() {
    let (_dir, laptop, address) = workspace_service("laptop");
    assert_eq!(raw(address, "GET", "/v1/hello", &[], ""), 200);
    assert_eq!(
        raw(
            address,
            "GET",
            "/v1/hello",
            &[("Origin", "http://evil.example")],
            ""
        ),
        403
    );
    assert_eq!(
        raw(address, "GET", "/v1/hello", &[("Host", "evil.example")], ""),
        403
    );
    assert_eq!(
        raw(
            address,
            "GET",
            "/v1/hello",
            &[("Host", "laptop-lmbrain.local:47821")],
            ""
        ),
        200
    );
    assert!(server::host_is_allowed("[fe80::1]:47821"));

    // A signed snapshot request works one time only.
    let key = [9u8; 32];
    laptop.store_pairing("studio", &key).unwrap();
    let project = laptop.inner.own_project().unwrap();
    let time = now_secs().to_string();
    let nonce = crypto::new_nonce();
    let signature = crypto::mac(
        &key,
        &crypto::request_message("GET", "/v1/snapshot", time.parse().unwrap(), &nonce, b""),
    );
    let headers = [
        ("X-LMB-Machine", "studio"),
        ("X-LMB-Project", project.as_str()),
        ("X-LMB-Time", time.as_str()),
        ("X-LMB-Nonce", nonce.as_str()),
        ("X-LMB-Signature", signature.as_str()),
    ];
    assert_eq!(raw(address, "GET", "/v1/snapshot", &headers, ""), 200);
    assert_eq!(raw(address, "GET", "/v1/snapshot", &headers, ""), 401);
}

#[test]
fn a_restart_frees_the_port_for_the_new_server() {
    let laptop = service("laptop");
    let first = laptop
        .start_server(laptop.current_generation(), ("127.0.0.1", 0))
        .unwrap();
    // A restart stops the server, and a new server binds the same port at once.
    laptop.restart();
    let second = laptop
        .start_server(laptop.current_generation(), ("127.0.0.1", first.port()))
        .unwrap();
    assert_eq!(first.port(), second.port());
    laptop.restart();
    laptop
        .start_server(laptop.current_generation(), ("127.0.0.1", first.port()))
        .unwrap();
}
