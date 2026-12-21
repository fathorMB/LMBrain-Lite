//! LAN peering of LMBrain Lite instances (1.4.0, #96, #97, #98).
//!
//! The app does all network work: the view of `origin`, the discovery of the
//! other instances with mDNS, the pairing, the HTTP server and the reads of
//! the peer snapshots. It exchanges data with the sidecar through the files
//! of `.lmbrain-lite/runtime/peering/` (see `lmbrain_core::peering`).
//!
//! Two instances exchange project data only when both have the same project
//! open (the same `origin`) and the operator paired them. Peering is off by
//! default. The view of `origin` does not need peering: it has its own
//! switch, on by default.

mod crypto;
mod server;

use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use lmbrain_core::peering::{
    self, now_secs, peering_dir, OriginView, PeerRecord, PeerSnapshot, PeeringMode, PeeringState,
    ORIGIN_FILE, PEERS_DIR, STATE_FILE,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use server::is_private_address;

/// The mDNS service type of LMBrain Lite instances.
pub const SERVICE_TYPE: &str = "_lmbrain-lite._tcp.local.";
pub const DEFAULT_PORT: u16 = 47821;
pub const DEFAULT_FETCH_INTERVAL_SECS: u64 = 120;
pub const MIN_FETCH_INTERVAL_SECS: u64 = 30;
/// The view of origin is made again at this interval, without a fetch.
const ORIGIN_REFRESH: Duration = Duration::from_secs(15);
/// The snapshot of each peer is read at this interval.
const POLL_INTERVAL: Duration = Duration::from_secs(10);
/// A PIN is valid for this time.
const PIN_LIFETIME_SECS: u64 = 120;
const PIN_ATTEMPTS: u32 = 3;
/// A request with no reveal waits only this time: a real initiator sends the
/// reveal at once, and the operator does not see a request before it.
const REVEAL_SECS: u64 = 10;
/// After this number of wrong PINs, from any computer, this instance refuses
/// each new pairing for [`LOCKOUT_SECS`].
const LOCKOUT_FAILURES: u32 = 5;
const LOCKOUT_SECS: u64 = 300;
/// The server remembers each request nonce for this time.
const NONCE_MEMORY_SECS: u64 = 2 * crypto::MAX_CLOCK_SKEW_SECS + 10;
/// At most this number of pairing starts from one address in [`START_WINDOW_SECS`].
const STARTS_PER_ADDRESS: usize = 5;
const START_WINDOW_SECS: u64 = 600;
const KEYRING_SERVICE: &str = "lmbrain-lite-peering";
/// The event that tells the page to read the peering status again.
pub const STATUS_EVENT: &str = "peering-changed";

// ─── Settings ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct PairedPeer {
    pub machine: String,
    /// Unix seconds.
    #[ts(type = "number")]
    pub paired_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct PeeringSettings {
    /// LAN peering (off by default).
    #[serde(default)]
    pub enabled: bool,
    /// The machine name of this computer in the log and on the LAN.
    #[serde(default)]
    pub machine_name: String,
    #[serde(default = "default_port")]
    pub port: u16,
    /// The view of origin (on by default).
    #[serde(default = "default_true")]
    pub fetch_enabled: bool,
    #[serde(default = "default_fetch_interval")]
    #[ts(type = "number")]
    pub fetch_interval_secs: u64,
    #[serde(default)]
    pub paired: Vec<PairedPeer>,
}

fn default_port() -> u16 {
    DEFAULT_PORT
}
fn default_true() -> bool {
    true
}
fn default_fetch_interval() -> u64 {
    DEFAULT_FETCH_INTERVAL_SECS
}

impl Default for PeeringSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            machine_name: default_machine_name(),
            port: DEFAULT_PORT,
            fetch_enabled: true,
            fetch_interval_secs: DEFAULT_FETCH_INTERVAL_SECS,
            paired: Vec::new(),
        }
    }
}

/// The host name of the computer, as a machine name.
pub fn default_machine_name() -> String {
    let raw = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| fs::read_to_string("/etc/hostname").ok())
        .unwrap_or_default();
    lmbrain_core::machine::normalize_machine_name(&raw).unwrap_or_else(|| "computer".into())
}

/// The changes that the Settings page sends. A `None` field keeps its value.
#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct PeeringSettingsPatch {
    #[ts(optional)]
    pub enabled: Option<bool>,
    #[ts(optional)]
    pub machine_name: Option<String>,
    #[ts(optional)]
    pub port: Option<u16>,
    #[ts(optional)]
    pub fetch_enabled: Option<bool>,
    #[ts(optional, type = "number")]
    pub fetch_interval_secs: Option<u64>,
}

// ─── Keys ─────────────────────────────────────────────────────────

/// Where the shared keys of the pairings are kept.
pub trait KeyStore: Send + Sync {
    fn get(&self, machine: &str) -> Option<[u8; 32]>;
    fn set(&self, machine: &str, key: &[u8; 32]) -> Result<(), String>;
    fn delete(&self, machine: &str);
}

/// The keyring of the operating system.
pub struct SystemKeyStore;

impl KeyStore for SystemKeyStore {
    fn get(&self, machine: &str) -> Option<[u8; 32]> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, machine).ok()?;
        let hex = entry.get_password().ok()?;
        crypto::from_hex(&hex)?.try_into().ok()
    }

    fn set(&self, machine: &str, key: &[u8; 32]) -> Result<(), String> {
        keyring::Entry::new(KEYRING_SERVICE, machine)
            .and_then(|entry| entry.set_password(&crypto::to_hex(key)))
            .map_err(|error| format!("The keyring refused the key: {error}"))
    }

    fn delete(&self, machine: &str) {
        if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, machine) {
            let _ = entry.delete_credential();
        }
    }
}

/// Keys in memory, for tests.
#[derive(Default)]
pub struct MemoryKeyStore(Mutex<BTreeMap<String, [u8; 32]>>);

impl KeyStore for MemoryKeyStore {
    fn get(&self, machine: &str) -> Option<[u8; 32]> {
        self.0.lock().unwrap().get(machine).copied()
    }
    fn set(&self, machine: &str, key: &[u8; 32]) -> Result<(), String> {
        self.0.lock().unwrap().insert(machine.to_string(), *key);
        Ok(())
    }
    fn delete(&self, machine: &str) {
        self.0.lock().unwrap().remove(machine);
    }
}

// ─── Status ───────────────────────────────────────────────────────

/// An LMBrain Lite instance that mDNS found in the LAN.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub struct LanInstance {
    pub machine: String,
    pub address: String,
    pub port: u16,
    pub app: String,
    /// The instance has the same project open.
    pub same_project: bool,
    pub paired: bool,
    /// Unix seconds of the last snapshot from this instance, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub last_snapshot: Option<u64>,
    /// The last error of a read, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

/// A PIN that this instance shows, because a different instance asked to pair.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub struct PinRequest {
    pub machine: String,
    /// The verification code. The other computer shows the same code.
    pub check: String,
    /// The operator accepted the request on this computer. Only then does
    /// the PIN show, and only then can the other computer finish.
    pub accepted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pin: Option<String>,
    #[ts(type = "number")]
    pub expires_in_secs: u64,
}

/// A pairing that this instance started: it waits for the PIN.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub struct PairingInProgress {
    pub machine: String,
    /// The verification code. The other computer shows the same code.
    pub check: String,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct PeeringStatus {
    pub settings: PeeringSettings,
    pub mode: PeeringMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
    /// The normalized `origin` of the open workspace. It stays on this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_identity: Option<String>,
    /// The HTTP server listens.
    pub listening: bool,
    pub instances: Vec<LanInstance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pin_request: Option<PinRequest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pairing: Option<PairingInProgress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<lmbrain_core::peering::OriginSummary>,
    /// The last error of the network part, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

// ─── Service ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Workspace {
    root: PathBuf,
    identity: Option<String>,
    project: Option<String>,
}

#[derive(Debug, Clone)]
struct Discovered {
    machine: String,
    address: IpAddr,
    port: u16,
    project: String,
    app: String,
}

struct PendingResponder {
    machine: String,
    pin: String,
    /// The hash of the public key of the initiator, from `pair/start`.
    commitment: String,
    /// The key of this side, until `pair/reveal` uses it.
    secret: Option<x25519_dalek::EphemeralSecret>,
    /// The initiator sent its public key, and it agrees with the commitment.
    revealed: bool,
    check: String,
    accepted: bool,
    expires: u64,
    attempts: u32,
    shared: [u8; 32],
    initiator_public: String,
    responder_public: String,
}

struct PendingInitiator {
    machine: String,
    check: String,
    address: SocketAddr,
    shared: [u8; 32],
    initiator_public: String,
    responder_public: String,
}

pub(crate) struct Inner {
    settings_path: Option<PathBuf>,
    settings: Mutex<PeeringSettings>,
    keys: Box<dyn KeyStore>,
    workspace: Mutex<Option<Workspace>>,
    generation: AtomicU64,
    discovered: Mutex<BTreeMap<String, Discovered>>,
    peer_errors: Mutex<BTreeMap<String, String>>,
    peer_upstreams: Mutex<BTreeMap<String, String>>,
    responder: Mutex<Option<PendingResponder>>,
    initiator: Mutex<Option<PendingInitiator>>,
    listening: Mutex<bool>,
    error: Mutex<Option<String>>,
    mdns: Mutex<Option<(mdns_sd::ServiceDaemon, String)>>,
    server: Mutex<Option<Arc<tiny_http::Server>>>,
    /// Wrong PINs since the last lockout, and the end of the lockout.
    lockout: Mutex<(u32, u64)>,
    /// The nonces of the recent requests, with their time.
    nonces: Mutex<BTreeMap<String, u64>>,
    /// One `git fetch` at a time.
    fetch_lock: Mutex<()>,
    /// The times of the recent pairing starts, for each address.
    starts: Mutex<BTreeMap<IpAddr, Vec<u64>>>,
    wake: (Mutex<bool>, Condvar),
    notify: Mutex<Option<Notifier>>,
    app_version: String,
}

/// Tells the page that the status changed. The app gives a closure that
/// sends [`STATUS_EVENT`]; the tests give none. Thus this module does not
/// use the Tauri runtime.
pub type Notifier = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
pub struct PeeringService {
    inner: Arc<Inner>,
}

impl PeeringService {
    /// Read the settings from the app data folder. A missing or damaged file
    /// gives the defaults.
    pub fn initialize(app_data_dir: &Path) -> Self {
        let path = app_data_dir.join("lmbrain").join("peering.json");
        let mut settings: PeeringSettings = fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default();
        settings.machine_name =
            lmbrain_core::machine::normalize_machine_name(&settings.machine_name)
                .unwrap_or_else(default_machine_name);
        Self::with(Some(path), settings, Box::new(SystemKeyStore))
    }

    /// A service with given settings and keys, for tests.
    pub fn with(
        settings_path: Option<PathBuf>,
        settings: PeeringSettings,
        keys: Box<dyn KeyStore>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                settings_path,
                settings: Mutex::new(settings),
                keys,
                workspace: Mutex::new(None),
                generation: AtomicU64::new(0),
                discovered: Mutex::new(BTreeMap::new()),
                peer_errors: Mutex::new(BTreeMap::new()),
                peer_upstreams: Mutex::new(BTreeMap::new()),
                responder: Mutex::new(None),
                initiator: Mutex::new(None),
                listening: Mutex::new(false),
                error: Mutex::new(None),
                mdns: Mutex::new(None),
                server: Mutex::new(None),
                lockout: Mutex::new((0, 0)),
                nonces: Mutex::new(BTreeMap::new()),
                fetch_lock: Mutex::new(()),
                starts: Mutex::new(BTreeMap::new()),
                wake: (Mutex::new(false), Condvar::new()),
                notify: Mutex::new(None),
                app_version: env!("CARGO_PKG_VERSION").to_string(),
            }),
        }
    }

    pub fn settings(&self) -> PeeringSettings {
        self.inner.settings.lock().unwrap().clone()
    }

    fn save_settings(&self) -> Result<(), String> {
        let Some(path) = &self.inner.settings_path else {
            return Ok(());
        };
        let content = serde_json::to_string_pretty(&self.settings()).map_err(|e| e.to_string())?;
        peering::write_text(path, &format!("{content}\n")).map_err(|e| e.to_string())
    }

    /// Change the settings, then start the loops again with them.
    pub fn update_settings(&self, patch: PeeringSettingsPatch) -> Result<PeeringStatus, String> {
        {
            let mut settings = self.inner.settings.lock().unwrap();
            if let Some(enabled) = patch.enabled {
                settings.enabled = enabled;
            }
            if let Some(name) = patch.machine_name {
                settings.machine_name = lmbrain_core::machine::normalize_machine_name(&name)
                    .ok_or("The machine name needs a letter or a digit.")?;
            }
            if let Some(port) = patch.port {
                if port < 1024 {
                    return Err("Use a port from 1024 to 65535.".into());
                }
                settings.port = port;
            }
            if let Some(enabled) = patch.fetch_enabled {
                settings.fetch_enabled = enabled;
            }
            if let Some(interval) = patch.fetch_interval_secs {
                settings.fetch_interval_secs = interval.max(MIN_FETCH_INTERVAL_SECS);
            }
        }
        self.save_settings()?;
        self.restart();
        Ok(self.status())
    }

    /// The app opened a workspace. Write the machine name and the merge
    /// driver, then start the loops for it.
    pub fn open_workspace(&self, notify: Option<Notifier>, root: &Path) {
        if let Some(notify) = notify {
            *self.inner.notify.lock().unwrap() = Some(notify);
        }
        let identity = peering::project_identity(root);
        let project = identity.as_deref().map(peering::project_hash);
        let machine = self.settings().machine_name;
        let _ = lmbrain_core::machine::write_machine_name(root, &machine);
        let _ = peering::git::ensure_roadmap_merge_driver(root);
        let previous = self.inner.workspace.lock().unwrap().replace(Workspace {
            root: root.to_path_buf(),
            identity,
            project,
        });
        if let Some(previous) = previous.filter(|previous| previous.root != root) {
            clear_peer_files(&previous.root, PeeringMode::Off, &machine, None);
        }
        self.restart();
    }

    fn workspace(&self) -> Option<Workspace> {
        self.inner.workspace.lock().unwrap().clone()
    }

    fn current_generation(&self) -> u64 {
        self.inner.generation.load(Ordering::SeqCst)
    }

    fn emit(&self) {
        let notify = self.inner.notify.lock().unwrap().clone();
        if let Some(notify) = notify {
            notify();
        }
    }

    fn set_error(&self, error: Option<String>) {
        *self.inner.error.lock().unwrap() = error;
    }

    /// Stop the loops of the earlier generation and start new ones.
    pub fn restart(&self) {
        let generation = self.inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.stop_network();
        self.inner.discovered.lock().unwrap().clear();
        self.inner.peer_errors.lock().unwrap().clear();
        self.inner.peer_upstreams.lock().unwrap().clear();
        self.set_error(None);
        self.wake();
        let Some(workspace) = self.workspace() else {
            return;
        };
        let settings = self.settings();
        let reason = if !settings.enabled {
            Some("Peering is off in Settings.".to_string())
        } else if workspace.project.is_none() {
            Some("The repository has no origin remote.".to_string())
        } else {
            None
        };
        let mode = if reason.is_some() {
            PeeringMode::Off
        } else {
            PeeringMode::Alone
        };
        clear_peer_files(&workspace.root, mode, &settings.machine_name, reason);

        if settings.fetch_enabled {
            let service = self.clone();
            thread::spawn(move || service.origin_loop(generation));
        } else {
            let _ = fs::remove_file(peering_dir(&workspace.root).join(ORIGIN_FILE));
        }
        if mode == PeeringMode::Alone {
            self.start_network(generation, &workspace, &settings);
        }
        self.emit();
    }

    fn stop_network(&self) {
        if let Some((daemon, fullname)) = self.inner.mdns.lock().unwrap().take() {
            let _ = daemon.unregister(&fullname);
            let _ = daemon.stop_browse(SERVICE_TYPE);
            let _ = daemon.shutdown();
        }
        self.stop_server();
        *self.inner.listening.lock().unwrap() = false;
    }

    /// Stop the HTTP server at once, so a new server can use the port.
    fn stop_server(&self) {
        if let Some(server) = self.inner.server.lock().unwrap().take() {
            server.unblock();
        }
    }

    /// Start the HTTP server on `port`. The server of the earlier generation
    /// can still hold the port for a short time, so try again for 3 seconds.
    pub(crate) fn start_server(
        &self,
        generation: u64,
        address: (&str, u16),
    ) -> Result<SocketAddr, String> {
        let deadline = Instant::now() + Duration::from_secs(3);
        let server = loop {
            match tiny_http::Server::http(address) {
                Ok(server) => break Arc::new(server),
                Err(error) if Instant::now() >= deadline => {
                    return Err(format!(
                        "The app cannot listen on port {}: {error}",
                        address.1
                    ))
                }
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
        };
        let bound = server
            .server_addr()
            .to_ip()
            .ok_or("The server has no IP address.")?;
        *self.inner.server.lock().unwrap() = Some(Arc::clone(&server));
        let service = self.clone();
        thread::spawn(move || service.server_loop(generation, server));
        Ok(bound)
    }

    fn start_network(&self, generation: u64, workspace: &Workspace, settings: &PeeringSettings) {
        match self.start_server(generation, ("0.0.0.0", settings.port)) {
            Ok(_) => *self.inner.listening.lock().unwrap() = true,
            Err(error) => {
                self.set_error(Some(error));
                return;
            }
        }
        match self.start_mdns(workspace, settings) {
            Ok(receiver) => {
                let service = self.clone();
                thread::spawn(move || service.browse_loop(generation, receiver));
            }
            Err(error) => self.set_error(Some(format!("mDNS does not start: {error}"))),
        }
        let service = self.clone();
        thread::spawn(move || service.poll_loop(generation));
    }

    fn start_mdns(
        &self,
        workspace: &Workspace,
        settings: &PeeringSettings,
    ) -> Result<mdns_sd::Receiver<mdns_sd::ServiceEvent>, String> {
        let daemon = mdns_sd::ServiceDaemon::new().map_err(|e| e.to_string())?;
        let machine = settings.machine_name.clone();
        let port = settings.port.to_string();
        let properties = [
            ("v", "1"),
            ("machine", machine.as_str()),
            ("project", workspace.project.as_deref().unwrap_or("none")),
            ("port", port.as_str()),
            ("app", self.inner.app_version.as_str()),
        ];
        let info = mdns_sd::ServiceInfo::new(
            SERVICE_TYPE,
            &machine,
            &format!("{machine}-lmbrain.local."),
            "",
            settings.port,
            &properties[..],
        )
        .map_err(|e| e.to_string())?
        .enable_addr_auto();
        let fullname = info.get_fullname().to_string();
        daemon.register(info).map_err(|e| e.to_string())?;
        let receiver = daemon.browse(SERVICE_TYPE).map_err(|e| e.to_string())?;
        *self.inner.mdns.lock().unwrap() = Some((daemon, fullname));
        Ok(receiver)
    }

    fn browse_loop(&self, generation: u64, receiver: mdns_sd::Receiver<mdns_sd::ServiceEvent>) {
        let own = self.settings().machine_name;
        while self.current_generation() == generation {
            if receiver.is_disconnected() {
                break;
            }
            let Ok(event) = receiver.recv_timeout(Duration::from_secs(1)) else {
                continue;
            };
            match event {
                mdns_sd::ServiceEvent::ServiceResolved(info) => {
                    let machine = info
                        .get_property_val_str("machine")
                        .and_then(lmbrain_core::machine::normalize_machine_name);
                    let Some(machine) = machine.filter(|machine| *machine != own) else {
                        continue;
                    };
                    let mut addresses: Vec<IpAddr> = info
                        .get_addresses()
                        .iter()
                        .copied()
                        .filter(|address| is_private_address(*address))
                        .collect();
                    addresses.sort_by_key(|address| !address.is_ipv4());
                    let Some(address) = addresses.first().copied() else {
                        continue;
                    };
                    let found = Discovered {
                        machine,
                        address,
                        port: info.get_port(),
                        project: info
                            .get_property_val_str("project")
                            .unwrap_or("none")
                            .to_string(),
                        app: info.get_property_val_str("app").unwrap_or("").to_string(),
                    };
                    self.inner
                        .discovered
                        .lock()
                        .unwrap()
                        .insert(info.get_fullname().to_string(), found);
                    self.emit();
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, fullname) => {
                    self.inner.discovered.lock().unwrap().remove(&fullname);
                    self.emit();
                }
                _ => {}
            }
        }
    }

    fn server_loop(&self, generation: u64, server: Arc<tiny_http::Server>) {
        while self.current_generation() == generation {
            match server.recv_timeout(Duration::from_millis(500)) {
                Ok(Some(request)) => server::respond(self, request),
                Ok(None) => {}
                Err(_) => break,
            }
        }
    }

    /// Read the snapshot of each paired peer on the same project.
    fn poll_loop(&self, generation: u64) {
        while self.current_generation() == generation {
            self.poll_generation(generation);
            let deadline = Instant::now() + POLL_INTERVAL;
            while Instant::now() < deadline && self.current_generation() == generation {
                thread::sleep(Duration::from_millis(250));
            }
        }
    }

    pub(crate) fn poll_once(&self) {
        self.poll_generation(self.current_generation());
    }

    /// Read the snapshots for `generation`. A loop of an earlier generation
    /// writes nothing: the workspace or the settings can be different now.
    fn poll_generation(&self, generation: u64) {
        let Some(workspace) = self.workspace() else {
            return;
        };
        let Some(project) = workspace.project.clone() else {
            return;
        };
        let settings = self.settings();
        let targets: Vec<Discovered> = self
            .inner
            .discovered
            .lock()
            .unwrap()
            .values()
            .filter(|found| found.project == project)
            .filter(|found| {
                settings
                    .paired
                    .iter()
                    .any(|peer| peer.machine == found.machine)
            })
            .cloned()
            .collect();
        let dir = peering_dir(&workspace.root).join(PEERS_DIR);
        let mut changed = false;
        for target in targets {
            let address = SocketAddr::new(target.address, target.port);
            match self.read_snapshot(&target.machine, address, &project) {
                Ok(snapshot) => {
                    self.inner
                        .peer_errors
                        .lock()
                        .unwrap()
                        .remove(&target.machine);
                    if let Some(upstream) = snapshot.git.upstream_commit.clone() {
                        let before = self
                            .inner
                            .peer_upstreams
                            .lock()
                            .unwrap()
                            .insert(target.machine.clone(), upstream.clone());
                        // A new upstream commit of the peer: it pushed.
                        if before.is_some_and(|before| before != upstream) {
                            self.wake();
                        }
                    }
                    let path = dir.join(format!("{}.json", target.machine));
                    // Tell the page only when the content changed, not each 10 seconds.
                    let previous: Option<PeerRecord> = peering::read_json(&path);
                    let same = previous.is_some_and(|previous| {
                        PeerSnapshot {
                            taken: snapshot.taken,
                            ..previous.snapshot
                        } == snapshot
                    });
                    let record = PeerRecord {
                        snapshot,
                        received: now_secs(),
                    };
                    if self.current_generation() != generation {
                        return;
                    }
                    let _ = peering::write_json(&path, &record);
                    changed |= !same;
                }
                Err(error) => {
                    self.inner
                        .peer_errors
                        .lock()
                        .unwrap()
                        .insert(target.machine.clone(), error);
                }
            }
        }
        if self.current_generation() != generation {
            return;
        }
        self.write_state(&workspace, &settings);
        if changed {
            self.emit();
        }
    }

    /// `state.json`: `peered` when a paired peer on this project has a
    /// snapshot in `peers/`.
    fn write_state(&self, workspace: &Workspace, settings: &PeeringSettings) {
        let dir = peering_dir(&workspace.root).join(PEERS_DIR);
        let mut peers: Vec<String> = settings
            .paired
            .iter()
            .map(|peer| peer.machine.clone())
            .filter(|machine| {
                peering::read_json::<PeerRecord>(&dir.join(format!("{machine}.json"))).is_some_and(
                    |record| workspace.project.as_deref() == Some(record.snapshot.project.as_str()),
                )
            })
            .collect();
        peers.sort();
        let state = PeeringState {
            mode: if peers.is_empty() {
                PeeringMode::Alone
            } else {
                PeeringMode::Peered
            },
            machine: settings.machine_name.clone(),
            peers,
            updated: now_secs(),
            reason: None,
        };
        let previous = peering::read_state(&workspace.root);
        if previous.mode != state.mode || previous.peers != state.peers {
            let _ = peering::write_json(&peering_dir(&workspace.root).join(STATE_FILE), &state);
            self.emit();
        }
    }

    fn read_snapshot(
        &self,
        machine: &str,
        address: SocketAddr,
        project: &str,
    ) -> Result<PeerSnapshot, String> {
        let key = self
            .inner
            .keys
            .get(machine)
            .ok_or("The pairing key is missing. Pair the computers again.")?;
        let own = self.settings().machine_name;
        let path = "/v1/snapshot";
        let time = now_secs();
        let nonce = crypto::new_nonce();
        let signature = crypto::mac(
            &key,
            &crypto::request_message("GET", path, time, &nonce, b""),
        );
        let response = ureq::get(&format!("http://{address}{path}"))
            .timeout(Duration::from_secs(5))
            .set("X-LMB-Machine", &own)
            .set("X-LMB-Project", project)
            .set("X-LMB-Time", &time.to_string())
            .set("X-LMB-Nonce", &nonce)
            .set("X-LMB-Signature", &signature)
            .call()
            .map_err(|error| match error {
                ureq::Error::Status(code, response) => {
                    format!("{code}: {}", response.into_string().unwrap_or_default())
                }
                other => other.to_string(),
            })?;
        let time: u64 = response
            .header("X-LMB-Time")
            .and_then(|value| value.parse().ok())
            .ok_or("The answer has no time.")?;
        let signature = response
            .header("X-LMB-Signature")
            .ok_or("The answer has no signature.")?
            .to_string();
        let mut body = Vec::new();
        response
            .into_reader()
            .take(4 * 1024 * 1024)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        if !crypto::time_is_fresh(time, now_secs()) {
            return Err("The clock of the peer is not correct.".into());
        }
        if !crypto::verify_mac(
            &key,
            &crypto::response_message(path, time, &body),
            &signature,
        ) {
            return Err("The signature of the answer is not correct.".into());
        }
        let mut snapshot: PeerSnapshot = serde_json::from_slice(&body)
            .map_err(|error| format!("The snapshot is not valid: {error}"))?;
        if snapshot.project != project || snapshot.machine != machine {
            return Err("The peer has a different project open.".into());
        }
        // The sender keeps the limits, but the receiver does not trust it.
        snapshot.limit();
        Ok(snapshot)
    }

    /// Make the view of origin again each 15 seconds, and fetch each interval
    /// or when a peer pushed.
    fn origin_loop(&self, generation: u64) {
        let mut last_fetch: Option<Instant> = None;
        while self.current_generation() == generation {
            let Some(workspace) = self.workspace() else {
                return;
            };
            let settings = self.settings();
            let woken = std::mem::take(&mut *self.inner.wake.0.lock().unwrap());
            let due = last_fetch.map_or(true, |last| {
                last.elapsed() >= Duration::from_secs(settings.fetch_interval_secs)
            });
            self.refresh_origin(&workspace.root, due || woken);
            if due || woken {
                last_fetch = Some(Instant::now());
            }
            let (lock, condvar) = &self.inner.wake;
            let guard = lock.lock().unwrap();
            let _ = condvar.wait_timeout_while(guard, ORIGIN_REFRESH, |woken| {
                !*woken && self.current_generation() == generation
            });
        }
    }

    /// Fetch when `fetch` is true, then write `origin.json`.
    pub fn refresh_origin(&self, root: &Path, fetch: bool) {
        // The loop and the Fetch now button never run git at the same time.
        let _fetch = self
            .inner
            .fetch_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let path = peering_dir(root).join(ORIGIN_FILE);
        let previous: Option<OriginView> = peering::read_json(&path);
        let fetch_result = if fetch {
            Some(peering::origin::fetch(root))
        } else {
            None
        };
        let Some(mut view) = peering::build_origin_view(root, previous.as_ref()) else {
            return;
        };
        match fetch_result {
            Some(Ok(())) => view.fetched = Some(now_secs()),
            Some(Err(error)) => {
                view.fetch_error = Some(error.lines().next().unwrap_or("").to_string())
            }
            None => view.fetch_error = previous.and_then(|previous| previous.fetch_error),
        }
        let _ = peering::write_json(&path, &view);
    }

    fn wake(&self) {
        let (lock, condvar) = &self.inner.wake;
        *lock.lock().unwrap() = true;
        condvar.notify_all();
    }

    // ─── Pairing ──────────────────────────────────────────────────

    /// Start a pairing with an instance in the LAN. The other computer then
    /// shows a PIN; the operator types it in [`Self::confirm_pairing`].
    pub fn start_pairing(&self, machine: &str) -> Result<PeeringStatus, String> {
        if self
            .settings()
            .paired
            .iter()
            .any(|peer| peer.machine == machine)
        {
            return Err(format!(
                "{machine} is already paired. Remove the pairing first."
            ));
        }
        let candidates: Vec<Discovered> = self
            .inner
            .discovered
            .lock()
            .unwrap()
            .values()
            .filter(|found| found.machine == machine)
            .cloned()
            .collect();
        // Two announcements with one name: one of them can be false.
        if candidates.len() > 1 {
            return Err(format!(
                "Two computers in the LAN announce the name {machine}. Give each computer a different name."
            ));
        }
        let found = candidates
            .into_iter()
            .next()
            .ok_or_else(|| format!("{machine} is not in the LAN now."))?;
        let address = SocketAddr::new(found.address, found.port);
        let own = self.settings().machine_name;
        let (secret, public) = crypto::new_key_pair();
        // First the hash of the key, then the key (see `crypto::commitment`).
        let body = serde_json::json!({ "machine": own, "commitment": crypto::commitment(&public) })
            .to_string();
        let response: serde_json::Value = ureq::post(&format!("http://{address}/v1/pair/start"))
            .timeout(Duration::from_secs(5))
            .set("Content-Type", "application/json")
            .send_string(&body)
            .map_err(|error| match error {
                ureq::Error::Status(_, response) => format!(
                    "{machine} refused the pairing: {}",
                    response.into_string().unwrap_or_default()
                ),
                other => format!("{machine} does not answer: {other}"),
            })?
            .into_json()
            .map_err(|error| error.to_string())?;
        let responder_public = response
            .get("public")
            .and_then(|value| value.as_str())
            .ok_or("The answer has no public key.")?
            .to_string();
        let shared = crypto::agree(secret, &responder_public)?;
        let reveal = serde_json::json!({ "machine": own, "public": public }).to_string();
        ureq::post(&format!("http://{address}/v1/pair/reveal"))
            .timeout(Duration::from_secs(5))
            .set("Content-Type", "application/json")
            .send_string(&reveal)
            .map_err(|error| match error {
                ureq::Error::Status(_, response) => format!(
                    "{machine} refused the pairing: {}",
                    response.into_string().unwrap_or_default()
                ),
                other => format!("{machine} does not answer: {other}"),
            })?;
        *self.inner.initiator.lock().unwrap() = Some(PendingInitiator {
            machine: machine.to_string(),
            check: crypto::check_code(&shared, &public, &responder_public),
            address,
            shared,
            initiator_public: public,
            responder_public,
        });
        self.emit();
        Ok(self.status())
    }

    /// Finish a pairing with the PIN that the other computer shows.
    pub fn confirm_pairing(&self, pin: &str) -> Result<PeeringStatus, String> {
        let pending = self
            .inner
            .initiator
            .lock()
            .unwrap()
            .take()
            .ok_or("No pairing waits for a PIN.")?;
        let pin = pin.trim();
        if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
            *self.inner.initiator.lock().unwrap() = Some(pending);
            return Err("The PIN has 6 digits.".into());
        }
        let own = self.settings().machine_name;
        let key = crypto::pairing_key(
            &pending.shared,
            pin,
            &pending.initiator_public,
            &pending.responder_public,
        );
        let proof = crypto::pairing_proof(&key, "initiator", &own, &pending.machine);
        let body = serde_json::json!({ "machine": own, "proof": proof }).to_string();
        let response = match ureq::post(&format!("http://{}/v1/pair/confirm", pending.address))
            .timeout(Duration::from_secs(5))
            .set("Content-Type", "application/json")
            .send_string(&body)
        {
            Ok(response) => response,
            Err(ureq::Error::Status(code, response)) => {
                let text = response
                    .into_string()
                    .unwrap_or_else(|_| "The pairing failed.".into());
                // A wrong PIN, or no acceptance yet: the operator can try again.
                if code == 403 || code == 428 {
                    *self.inner.initiator.lock().unwrap() = Some(pending);
                }
                self.emit();
                return Err(text);
            }
            Err(other) => return Err(other.to_string()),
        };
        let answer: serde_json::Value = response.into_json().map_err(|e| e.to_string())?;
        let their_proof = answer
            .get("proof")
            .and_then(|value| value.as_str())
            .ok_or("The answer has no proof.")?;
        let expected = format!("pair-proof\nresponder\n{own}\n{}", pending.machine);
        if !crypto::verify_mac(&key, &expected, their_proof) {
            return Err("The other computer did not prove the key.".into());
        }
        self.store_pairing(&pending.machine, &key)?;
        Ok(self.status())
    }

    /// The operator accepts the pairing request on this computer: the PIN
    /// shows only now.
    pub fn accept_pin_request(&self) -> Result<PeeringStatus, String> {
        {
            let mut slot = self.inner.responder.lock().unwrap();
            let pending = slot
                .as_mut()
                .filter(|pending| pending.revealed && pending.expires > now_secs())
                .ok_or("No pairing request waits on this computer.")?;
            pending.accepted = true;
            // The PIN is valid for its full time from the acceptance.
            pending.expires = now_secs() + PIN_LIFETIME_SECS;
        }
        self.emit();
        Ok(self.status())
    }

    /// The operator declines the request of a different computer. A pairing
    /// that this computer started stays.
    pub fn decline_pin_request(&self) -> PeeringStatus {
        *self.inner.responder.lock().unwrap() = None;
        self.emit();
        self.status()
    }

    pub fn cancel_pairing(&self) -> PeeringStatus {
        *self.inner.initiator.lock().unwrap() = None;
        *self.inner.responder.lock().unwrap() = None;
        self.emit();
        self.status()
    }

    fn store_pairing(&self, machine: &str, key: &[u8; 32]) -> Result<(), String> {
        self.inner.keys.set(machine, key)?;
        // A successful pairing clears the count of wrong PINs.
        self.inner.lockout.lock().unwrap().0 = 0;
        {
            let mut settings = self.inner.settings.lock().unwrap();
            settings.paired.retain(|peer| peer.machine != machine);
            settings.paired.push(PairedPeer {
                machine: machine.to_string(),
                paired_at: now_secs(),
            });
            settings.paired.sort_by(|a, b| a.machine.cmp(&b.machine));
        }
        self.save_settings()?;
        self.emit();
        let service = self.clone();
        thread::spawn(move || service.poll_once());
        Ok(())
    }

    /// Remove a pairing and the key.
    pub fn remove_pairing(&self, machine: &str) -> Result<PeeringStatus, String> {
        self.inner.keys.delete(machine);
        self.inner
            .settings
            .lock()
            .unwrap()
            .paired
            .retain(|peer| peer.machine != machine);
        self.save_settings()?;
        if let Some(workspace) = self.workspace() {
            let _ = fs::remove_file(
                peering_dir(&workspace.root)
                    .join(PEERS_DIR)
                    .join(format!("{machine}.json")),
            );
            self.write_state(&workspace, &self.settings());
        }
        self.emit();
        Ok(self.status())
    }

    pub fn status(&self) -> PeeringStatus {
        let settings = self.settings();
        let workspace = self.workspace();
        let state = workspace
            .as_ref()
            .map(|workspace| peering::read_state(&workspace.root))
            .unwrap_or_default();
        let project = workspace.as_ref().and_then(|w| w.project.clone());
        let errors = self.inner.peer_errors.lock().unwrap().clone();
        let mut instances: Vec<LanInstance> = self
            .inner
            .discovered
            .lock()
            .unwrap()
            .values()
            .map(|found| {
                let last_snapshot = workspace.as_ref().and_then(|workspace| {
                    peering::read_json::<PeerRecord>(
                        &peering_dir(&workspace.root)
                            .join(PEERS_DIR)
                            .join(format!("{}.json", found.machine)),
                    )
                    .map(|record| record.received)
                });
                LanInstance {
                    machine: found.machine.clone(),
                    address: found.address.to_string(),
                    port: found.port,
                    app: found.app.clone(),
                    same_project: project.as_deref() == Some(found.project.as_str()),
                    paired: settings
                        .paired
                        .iter()
                        .any(|peer| peer.machine == found.machine),
                    last_snapshot,
                    error: errors.get(&found.machine).cloned(),
                }
            })
            .collect();
        instances.sort_by(|a, b| a.machine.cmp(&b.machine));
        let now = now_secs();
        let pin_request = self
            .inner
            .responder
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|pending| {
                (pending.revealed && pending.expires > now).then(|| PinRequest {
                    machine: pending.machine.clone(),
                    check: pending.check.clone(),
                    accepted: pending.accepted,
                    pin: pending.accepted.then(|| pending.pin.clone()),
                    expires_in_secs: pending.expires - now,
                })
            });
        let pairing = self
            .inner
            .initiator
            .lock()
            .unwrap()
            .as_ref()
            .map(|pending| PairingInProgress {
                machine: pending.machine.clone(),
                check: pending.check.clone(),
            });
        let origin = workspace.as_ref().and_then(|workspace| {
            peering::read_origin(&workspace.root).map(|view| lmbrain_core::peering::OriginSummary {
                upstream: view.upstream,
                commit: view.commit,
                ahead: view.ahead,
                behind: view.behind,
                computed: view.computed,
                fetch_error: view.fetch_error,
            })
        });
        PeeringStatus {
            mode: state.mode,
            reason: state.reason,
            project_identity: workspace.and_then(|workspace| workspace.identity),
            listening: *self.inner.listening.lock().unwrap(),
            instances,
            pin_request,
            pairing,
            origin,
            error: self.inner.error.lock().unwrap().clone(),
            settings,
        }
    }
}

/// Delete the peer files of a workspace and write `state.json` for `mode`.
fn clear_peer_files(root: &Path, mode: PeeringMode, machine: &str, reason: Option<String>) {
    if !root.join(lmbrain_core::KIT_DIR).is_dir() {
        return;
    }
    let dir = peering_dir(root);
    let _ = fs::remove_dir_all(dir.join(PEERS_DIR));
    let _ = peering::write_json(
        &dir.join(STATE_FILE),
        &PeeringState {
            mode,
            machine: machine.to_string(),
            peers: Vec::new(),
            updated: now_secs(),
            reason,
        },
    );
}

impl Inner {
    fn own_project(&self) -> Option<String> {
        self.workspace
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|workspace| workspace.project.clone())
    }
}

#[cfg(test)]
mod tests;
