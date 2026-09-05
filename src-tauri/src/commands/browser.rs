//! The app-hosted browser (#16): LMBrain Lite launches and supervises the
//! Playwright-provisioned Chromium, hands its loopback CDP endpoint to the
//! session environment, and mirrors what the agent does in it through a
//! `Page.startScreencast` feed for the Browser page.
//!
//! Playwright stays the automation engine; the app only owns the process.
//! The browser is isolated in a throwaway profile under the app's data
//! directory, bound to loopback on an ephemeral port, started on demand, and
//! killed (profile removed) when the operator stops it, when the workspace is
//! left, or when the app exits. Nothing remote ever enters the app webview:
//! the frames are JPEG bytes painted on a canvas.
//!
//! Read-only in this release: no input is forwarded to the page.

use std::{
    fs,
    io::ErrorKind,
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use ts_rs::TS;
use tungstenite::{stream::MaybeTlsStream, Message, WebSocket};
use uuid::Uuid;

use crate::commands::process::hide_console;

pub const BROWSER_FRAME_EVENT: &str = "browser-frame";
pub const BROWSER_STATUS_EVENT: &str = "browser-status";
const START_TIMEOUT: Duration = Duration::from_secs(20);
const POLL_INTERVAL: Duration = Duration::from_millis(500);
const HISTORY_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserState {
    NotStarted,
    Starting,
    Running,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct NavigationEntry {
    pub at: String,
    pub url: String,
    pub title: String,
}

/// What the Browser page shows. The CDP endpoint and the profile path are
/// deliberately absent: they are the app's, not the page's.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct BrowserStatus {
    pub state: BrowserState,
    /// Why it is in that state, when that is worth saying.
    pub reason: Option<String>,
    pub url: Option<String>,
    pub title: Option<String>,
    pub history: Vec<NavigationEntry>,
    pub headed: bool,
    /// The workspace the browser belongs to, when running.
    pub workspace: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct BrowserFramePayload {
    /// Base64 JPEG, straight from CDP.
    pub data: String,
    pub width: u32,
    pub height: u32,
}

struct Inner {
    child: Option<Child>,
    port: Option<u16>,
    user_data_dir: Option<PathBuf>,
    workspace: Option<PathBuf>,
    headed: bool,
    state: BrowserState,
    reason: Option<String>,
    url: Option<String>,
    title: Option<String>,
    history: Vec<NavigationEntry>,
    /// Bumped on every start and stop so supervisor threads of an earlier
    /// browser notice and exit.
    generation: u64,
}

pub struct BrowserSupervisor {
    inner: Arc<Mutex<Inner>>,
    profiles_dir: PathBuf,
}

impl BrowserSupervisor {
    pub fn new(app_data_dir: &Path) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                port: None,
                user_data_dir: None,
                workspace: None,
                headed: true,
                state: BrowserState::NotStarted,
                reason: None,
                url: None,
                title: None,
                history: Vec::new(),
                generation: 0,
            })),
            profiles_dir: app_data_dir.join("browser"),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn status(&self) -> BrowserStatus {
        status_of(&self.lock())
    }

    /// The loopback endpoint of the running browser, for the session
    /// environment. Never for a file.
    pub fn endpoint(&self) -> Option<String> {
        let inner = self.lock();
        match (inner.state, inner.port) {
            (BrowserState::Running, Some(port)) => Some(endpoint_for(port)),
            _ => None,
        }
    }

    /// Start the browser for `workspace` if it is not already running there,
    /// and return its endpoint. A browser running for another workspace is
    /// stopped first: the browser belongs to one workspace at a time.
    pub fn ensure_started(
        &self,
        app: &AppHandle,
        workspace: &Path,
        executable: &Path,
        headed: bool,
    ) -> Result<String, String> {
        {
            let inner = self.lock();
            if inner.state == BrowserState::Running
                && inner.workspace.as_deref() == Some(workspace)
                && inner.child.is_some()
            {
                if let Some(port) = inner.port {
                    return Ok(endpoint_for(port));
                }
            }
        }
        self.stop_with_reason(None);
        self.start(app, workspace, executable, headed)
    }

    fn start(
        &self,
        app: &AppHandle,
        workspace: &Path,
        executable: &Path,
        headed: bool,
    ) -> Result<String, String> {
        if !executable.is_file() {
            let reason = format!(
                "the Playwright Chromium executable is missing at {}; run `npx playwright install chromium` in the workspace",
                executable.display()
            );
            self.set_stopped(&reason);
            return Err(reason);
        }
        fs::create_dir_all(&self.profiles_dir)
            .map_err(|error| format!("cannot create the browser profile directory: {error}"))?;
        let user_data_dir = self.profiles_dir.join(Uuid::new_v4().to_string());
        fs::create_dir_all(&user_data_dir)
            .map_err(|error| format!("cannot create the browser profile: {error}"))?;

        let generation = {
            let mut inner = self.lock();
            inner.generation = inner.generation.wrapping_add(1);
            inner.state = BrowserState::Starting;
            inner.reason = None;
            inner.workspace = Some(workspace.to_path_buf());
            inner.headed = headed;
            inner.user_data_dir = Some(user_data_dir.clone());
            inner.url = None;
            inner.title = None;
            inner.history.clear();
            inner.generation
        };
        emit_status(app, &self.lock());

        let mut command = Command::new(executable);
        command
            .args(launch_args(&user_data_dir, headed))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_console(&mut command);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let reason = format!("cannot start Chromium: {error}");
                let _ = fs::remove_dir_all(&user_data_dir);
                self.set_stopped(&reason);
                emit_status(app, &self.lock());
                return Err(reason);
            }
        };

        // Chromium chooses the ephemeral port and writes it to
        // DevToolsActivePort in the profile; wait for that rather than racing
        // for a port ourselves.
        let started = Instant::now();
        let port = loop {
            if let Some(port) = read_devtools_port(&user_data_dir) {
                if reachable(port) {
                    break port;
                }
            }
            if let Ok(Some(status)) = child.try_wait() {
                let reason = format!("Chromium exited during startup with {status}");
                let _ = fs::remove_dir_all(&user_data_dir);
                self.set_stopped(&reason);
                emit_status(app, &self.lock());
                return Err(reason);
            }
            if started.elapsed() > START_TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_dir_all(&user_data_dir);
                let reason = "Chromium did not expose its DevTools port in time".to_string();
                self.set_stopped(&reason);
                emit_status(app, &self.lock());
                return Err(reason);
            }
            thread::sleep(Duration::from_millis(100));
        };

        {
            let mut inner = self.lock();
            inner.child = Some(child);
            inner.port = Some(port);
            inner.state = BrowserState::Running;
            inner.reason = None;
        }
        emit_status(app, &self.lock());
        spawn_supervisor(self.inner.clone(), app.clone(), generation, port);
        Ok(endpoint_for(port))
    }

    /// Kill the browser and remove its profile. Idempotent.
    pub fn stop(&self, app: Option<&AppHandle>) {
        self.stop_with_reason(Some("stopped by the operator"));
        if let Some(app) = app {
            emit_status(app, &self.lock());
        }
    }

    fn stop_with_reason(&self, reason: Option<&str>) {
        let (child, user_data_dir) = {
            let mut inner = self.lock();
            inner.generation = inner.generation.wrapping_add(1);
            let child = inner.child.take();
            let dir = inner.user_data_dir.take();
            inner.port = None;
            if child.is_some() || inner.state == BrowserState::Running || inner.state == BrowserState::Starting {
                inner.state = BrowserState::Stopped;
                inner.reason = reason.map(str::to_string);
            }
            (child, dir)
        };
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(dir) = user_data_dir {
            // Chromium may still be releasing files; retry briefly so no
            // residual profile directory is left behind.
            for _ in 0..20 {
                if fs::remove_dir_all(&dir).is_ok() || !dir.exists() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    fn set_stopped(&self, reason: &str) {
        let mut inner = self.lock();
        inner.state = BrowserState::Stopped;
        inner.reason = Some(reason.to_string());
        inner.child = None;
        inner.port = None;
        inner.user_data_dir = None;
    }
}

impl Drop for BrowserSupervisor {
    fn drop(&mut self) {
        self.stop_with_reason(None);
    }
}

fn status_of(inner: &Inner) -> BrowserStatus {
    BrowserStatus {
        state: inner.state,
        reason: inner.reason.clone(),
        url: inner.url.clone(),
        title: inner.title.clone(),
        history: inner.history.clone(),
        headed: inner.headed,
        workspace: inner
            .workspace
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
    }
}

fn emit_status(app: &AppHandle, inner: &Inner) {
    let _ = app.emit(BROWSER_STATUS_EVENT, status_of(inner));
}

pub fn endpoint_for(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// The fixed launch profile: loopback DevTools on an ephemeral port, a
/// throwaway profile, no first-run or default-browser prompts, and a blank
/// start page. Headless only when the capability says so.
pub fn launch_args(user_data_dir: &Path, headed: bool) -> Vec<String> {
    let mut args = vec![
        "--remote-debugging-port=0".to_string(),
        "--remote-debugging-address=127.0.0.1".to_string(),
        format!("--user-data-dir={}", user_data_dir.display()),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-background-networking".to_string(),
        "--disable-sync".to_string(),
    ];
    if !headed {
        args.push("--headless=new".to_string());
    }
    args.push("about:blank".to_string());
    args
}

/// Chromium writes `<port>\n<ws path>` once its DevTools server is up.
pub fn parse_devtools_active_port(content: &str) -> Option<u16> {
    content.lines().next()?.trim().parse().ok()
}

fn read_devtools_port(user_data_dir: &Path) -> Option<u16> {
    let content = fs::read_to_string(user_data_dir.join("DevToolsActivePort")).ok()?;
    parse_devtools_active_port(&content)
}

fn reachable(port: u16) -> bool {
    ureq::get(&format!("{}/json/version", endpoint_for(port)))
        .timeout(Duration::from_secs(2))
        .call()
        .is_ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTarget {
    pub id: String,
    pub url: String,
    pub title: String,
    pub ws_url: String,
}

/// The page the operator should see: the first page target that is not a
/// blank tab (the launch tab stays blank while the agent works in the
/// context Playwright opened), else the first page.
pub fn choose_page(targets: &[Value]) -> Option<PageTarget> {
    let pages: Vec<PageTarget> = targets
        .iter()
        .filter(|target| target.get("type").and_then(Value::as_str) == Some("page"))
        .filter_map(|target| {
            Some(PageTarget {
                id: target.get("id")?.as_str()?.to_string(),
                url: target.get("url").and_then(Value::as_str).unwrap_or_default().to_string(),
                title: target.get("title").and_then(Value::as_str).unwrap_or_default().to_string(),
                ws_url: target.get("webSocketDebuggerUrl")?.as_str()?.to_string(),
            })
        })
        .collect();
    pages
        .iter()
        .find(|page| page.url != "about:blank" && !page.url.is_empty())
        .or_else(|| pages.first())
        .cloned()
}

/// Record a navigation when the URL changes; a title change on the same URL
/// only refreshes the last entry.
pub fn record_navigation(history: &mut Vec<NavigationEntry>, url: &str, title: &str, at: &str) -> bool {
    match history.last_mut() {
        Some(last) if last.url == url => {
            if last.title != title {
                last.title = title.to_string();
            }
            false
        }
        _ => {
            history.push(NavigationEntry {
                at: at.to_string(),
                url: url.to_string(),
                title: title.to_string(),
            });
            if history.len() > HISTORY_LIMIT {
                let excess = history.len() - HISTORY_LIMIT;
                history.drain(..excess);
            }
            true
        }
    }
}

fn spawn_supervisor(inner: Arc<Mutex<Inner>>, app: AppHandle, generation: u64, port: u16) {
    thread::spawn(move || {
        let mut current: Option<PageTarget> = None;
        let mut screencast: Option<Screencast> = None;
        loop {
            {
                let mut guard = inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                if guard.generation != generation {
                    break;
                }
                // The process is ours: notice when it dies.
                if let Some(child) = guard.child.as_mut() {
                    if let Ok(Some(status)) = child.try_wait() {
                        let dir = guard.user_data_dir.take();
                        guard.child = None;
                        guard.port = None;
                        guard.state = BrowserState::Stopped;
                        guard.reason = Some(format!("Chromium exited with {status}"));
                        guard.generation = guard.generation.wrapping_add(1);
                        emit_status(&app, &guard);
                        drop(guard);
                        if let Some(dir) = dir {
                            let _ = fs::remove_dir_all(dir);
                        }
                        break;
                    }
                }
            }

            let targets = ureq::get(&format!("{}/json/list", endpoint_for(port)))
                .timeout(Duration::from_secs(2))
                .call()
                .ok()
                .and_then(|response| response.into_json::<Vec<Value>>().ok())
                .unwrap_or_default();
            let chosen = choose_page(&targets);

            if let Some(page) = &chosen {
                let changed_target = current.as_ref().map(|c| c.id != page.id).unwrap_or(true);
                let mut guard = inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                let navigated = record_navigation(
                    &mut guard.history,
                    &page.url,
                    &page.title,
                    &chrono::Local::now().format("%H:%M:%S").to_string(),
                );
                let title_changed = guard.title.as_deref() != Some(page.title.as_str());
                guard.url = Some(page.url.clone());
                guard.title = Some(page.title.clone());
                if navigated || title_changed || changed_target {
                    emit_status(&app, &guard);
                }
                drop(guard);
                if changed_target {
                    screencast = Screencast::open(&page.ws_url).ok();
                    current = Some(page.clone());
                }
            } else if current.is_some() {
                current = None;
                screencast = None;
                let mut guard = inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                guard.url = None;
                guard.title = None;
                emit_status(&app, &guard);
            }

            // Pump frames for up to one poll interval, then re-check targets.
            let deadline = Instant::now() + POLL_INTERVAL;
            let mut lost = false;
            if let Some(feed) = screencast.as_mut() {
                while Instant::now() < deadline {
                    match feed.next_frame() {
                        Ok(Some(frame)) => {
                            let _ = app.emit(BROWSER_FRAME_EVENT, frame);
                        }
                        Ok(None) => {}
                        Err(_) => {
                            lost = true;
                            break;
                        }
                    }
                }
            } else {
                thread::sleep(POLL_INTERVAL);
            }
            if lost {
                // The page went away or the socket dropped: pick it up again
                // on the next poll.
                screencast = None;
                current = None;
            }
        }
    });
}

/// One CDP websocket to a page target with `Page.startScreencast` running.
struct Screencast {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    next_id: u64,
}

impl Screencast {
    fn open(ws_url: &str) -> Result<Self, String> {
        let (mut socket, _) = tungstenite::connect(ws_url).map_err(|error| error.to_string())?;
        if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
        }
        let mut feed = Self { socket, next_id: 1 };
        feed.call("Page.enable", json!({}))?;
        feed.call(
            "Page.startScreencast",
            json!({ "format": "jpeg", "quality": 60, "maxWidth": 1280, "maxHeight": 800, "everyNthFrame": 1 }),
        )?;
        Ok(feed)
    }

    fn call(&mut self, method: &str, params: Value) -> Result<(), String> {
        let id = self.next_id;
        self.next_id += 1;
        self.socket
            .send(Message::text(json!({ "id": id, "method": method, "params": params }).to_string()))
            .map_err(|error| error.to_string())
    }

    /// `Ok(None)` on a read timeout or a non-frame message; `Err` when the
    /// socket is gone.
    fn next_frame(&mut self) -> Result<Option<BrowserFramePayload>, String> {
        match self.socket.read() {
            Ok(Message::Text(text)) => {
                let message: Value = serde_json::from_str(text.as_str()).unwrap_or(Value::Null);
                if message.get("method").and_then(Value::as_str) != Some("Page.screencastFrame") {
                    return Ok(None);
                }
                let params = &message["params"];
                let session = params.get("sessionId").cloned().unwrap_or(Value::Null);
                let frame = BrowserFramePayload {
                    data: params.get("data").and_then(Value::as_str).unwrap_or_default().to_string(),
                    width: params["metadata"]["deviceWidth"].as_f64().unwrap_or(0.0) as u32,
                    height: params["metadata"]["deviceHeight"].as_f64().unwrap_or(0.0) as u32,
                };
                self.call("Page.screencastFrameAck", json!({ "sessionId": session }))?;
                Ok(Some(frame))
            }
            Ok(Message::Close(_)) => Err("closed".into()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                Ok(None)
            }
            Err(error) => Err(error.to_string()),
        }
    }
}

/// The approved app-hosted capability for `root`, if any: the manifest must
/// be approved on this machine and declare `browser_mcp` with mode
/// `app-hosted` under Claude Code.
pub fn app_hosted_capability(
    root: &Path,
    approvals: &crate::commands::harness_approval::HarnessApprovalStore,
) -> Option<lmbrain_core::BrowserMcpCapability> {
    let status = approvals.status(root).ok()?;
    if status.state != lmbrain_core::harness_environment::HarnessApprovalState::Approved {
        return None;
    }
    let manifest = lmbrain_core::load_harness_manifest(root).ok()?;
    let capability = manifest
        .hosts
        .get(&lmbrain_core::HarnessHost::ClaudeCode)?
        .browser_mcp
        .clone()?;
    (capability.mode == lmbrain_core::BrowserMcpMode::AppHosted).then_some(capability)
}

/// The environment a native Claude session needs for the app-hosted browser:
/// the loopback CDP endpoint under `LMBRAIN_BROWSER_CDP`, starting the
/// browser on demand. Empty when the capability is not approved. A failure
/// to start is an error, not a silent degrade: the operator approved the
/// capability, so a session without it would be lying about what it has.
pub fn session_env(
    app: &AppHandle,
    supervisor: &BrowserSupervisor,
    approvals: &crate::commands::harness_approval::HarnessApprovalStore,
    root: &Path,
) -> Result<Vec<(String, String)>, String> {
    let Some(capability) = app_hosted_capability(root, approvals) else {
        return Ok(Vec::new());
    };
    let executable = chromium_executable(root).ok_or_else(|| {
        "the app-hosted browser is approved but the Playwright Chromium runtime is not provisioned; run `npx playwright install chromium` in the workspace".to_string()
    })?;
    let endpoint = supervisor.ensure_started(app, root, &executable, capability.headed)?;
    Ok(vec![(lmbrain_core::BROWSER_CDP_ENV.to_string(), endpoint)])
}

pub fn chromium_executable(root: &Path) -> Option<PathBuf> {
    let browsers_path = std::env::var("PLAYWRIGHT_BROWSERS_PATH").ok();
    lmbrain_core::playwright_chromium_executable(root, browsers_path.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_profile_is_loopback_throwaway_and_headless_only_on_request() {
        let dir = Path::new("/tmp/profile-1");
        let headed = launch_args(dir, true);
        assert!(headed.contains(&"--remote-debugging-port=0".to_string()));
        assert!(headed.contains(&"--remote-debugging-address=127.0.0.1".to_string()));
        assert!(headed.iter().any(|arg| arg.starts_with("--user-data-dir=") && arg.contains("profile-1")));
        assert!(!headed.iter().any(|arg| arg.starts_with("--headless")));
        assert_eq!(headed.last().map(String::as_str), Some("about:blank"));
        let headless = launch_args(dir, false);
        assert!(headless.contains(&"--headless=new".to_string()));
    }

    #[test]
    fn devtools_port_file_and_endpoint_are_parsed() {
        assert_eq!(parse_devtools_active_port("41235\n/devtools/browser/abc\n"), Some(41235));
        assert_eq!(parse_devtools_active_port(""), None);
        assert_eq!(parse_devtools_active_port("nope\n"), None);
        assert_eq!(endpoint_for(41235), "http://127.0.0.1:41235");
    }

    #[test]
    fn the_shown_page_is_the_first_non_blank_page_target() {
        let targets = vec![
            json!({"type":"page","id":"blank","url":"about:blank","title":"","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/page/blank"}),
            json!({"type":"service_worker","id":"sw","url":"https://x/sw.js","title":"","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/page/sw"}),
            json!({"type":"page","id":"app","url":"https://example.test/login","title":"Login","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/page/app"}),
        ];
        let chosen = choose_page(&targets).unwrap();
        assert_eq!(chosen.id, "app");
        assert_eq!(chosen.title, "Login");
        let only_blank = vec![targets[0].clone()];
        assert_eq!(choose_page(&only_blank).unwrap().id, "blank");
        assert!(choose_page(&[]).is_none());
    }

    #[test]
    fn navigation_history_records_url_changes_and_refreshes_titles() {
        let mut history = Vec::new();
        assert!(record_navigation(&mut history, "https://a", "", "10:00:00"));
        assert!(!record_navigation(&mut history, "https://a", "A loaded", "10:00:01"));
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].title, "A loaded");
        assert!(record_navigation(&mut history, "https://b", "B", "10:00:02"));
        assert_eq!(history.len(), 2);
        for i in 0..HISTORY_LIMIT + 10 {
            record_navigation(&mut history, &format!("https://n/{i}"), "", "t");
        }
        assert_eq!(history.len(), HISTORY_LIMIT);
    }

    #[test]
    fn status_never_carries_the_endpoint_or_the_profile_path() {
        let supervisor = BrowserSupervisor::new(Path::new("/tmp/app-data"));
        let status = supervisor.status();
        assert_eq!(status.state, BrowserState::NotStarted);
        let rendered = serde_json::to_string(&status).unwrap();
        assert!(!rendered.contains("127.0.0.1"));
        assert!(!rendered.contains("app-data"));
        assert!(supervisor.endpoint().is_none());
    }
}
