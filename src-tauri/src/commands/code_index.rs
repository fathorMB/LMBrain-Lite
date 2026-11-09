//! Code Index (0.2.3): the app finds the tokensave binary that is installed on
//! this machine, builds and syncs the index of the open workspace, adds the
//! brain documents to it, and registers the tokensave MCP server.
//!
//! The app never installs, upgrades or configures tokensave globally. It
//! never runs `tokensave install`, and it never deletes `.tokensave/`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use lmbrain_core::code_index::{self, EntryOwnership, IndexFacts};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use ts_rs::TS;

use crate::commands::harnesses::{
    configure_process_group, join_reader, parse_version, spawn_bounded_reader,
    terminate_process_tree,
};
use crate::commands::process::command_on_path;

/// The tokensave version that this release was verified against.
pub const MIN_TOKENSAVE_VERSION: &str = "7.16.0";
/// The event that carries a new [`CodeIndexStatus`].
pub const CODE_INDEX_STATUS_EVENT: &str = "code-index-status";

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const INIT_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const SYNC_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const ERROR_TAIL_LINES: usize = 40;

// ─── Settings ─────────────────────────────────────────────────────

/// Machine-local Code Index preferences, kept beside the other settings in
/// the app data directory. They are never written into the kit.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CodeIndexSettings {
    /// The Code Index is on by default for every workspace.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// An absolute path to the tokensave executable. `None` means: look on
    /// `PATH`, then in the usual install locations.
    #[serde(default)]
    pub tokensave_bin: Option<String>,
    /// Canonical roots of the workspaces where the operator turned the Code
    /// Index off.
    #[serde(default)]
    pub disabled_workspaces: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for CodeIndexSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            tokensave_bin: None,
            disabled_workspaces: Vec::new(),
        }
    }
}

impl CodeIndexSettings {
    pub fn enabled_for(&self, root: &Path) -> bool {
        self.enabled && !self.disabled_workspaces.contains(&root_key(root))
    }
}

// ─── Status ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum CodeIndexState {
    Disabled,
    BinaryMissing,
    BinaryOutdated,
    NotIndexed,
    Indexing,
    Syncing,
    Ready,
    Failed,
}

/// Where the tokensave executable was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum TokensaveSource {
    Configured,
    Path,
    WellKnown,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct TokensaveProbe {
    pub found: bool,
    pub executable: Option<String>,
    pub source: Option<TokensaveSource>,
    pub version: Option<String>,
    pub outdated: bool,
    pub min_version: String,
    /// Why the binary is missing or bad, with the path that the app tried.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct CodeIndexStatus {
    pub state: CodeIndexState,
    pub workspace: Option<String>,
    pub enabled_globally: bool,
    pub enabled_for_workspace: bool,
    pub binary: TokensaveProbe,
    pub index: IndexFacts,
    /// The ownership of the `tokensave` entry in the workspace `.mcp.json`.
    pub entry: EntryOwnership,
    pub last_sync: Option<String>,
    pub last_error: Option<String>,
    pub job_started: Option<String>,
}

// ─── `.mcp.json` entry registry ──────────────────────────────────

/// What every `.mcp.json` writer does with the `tokensave` entry for one
/// main-tree root. A root that is not in the map is left untouched.
fn entries() -> &'static Mutex<HashMap<String, Option<Value>>> {
    static ENTRIES: OnceLock<Mutex<HashMap<String, Option<Value>>>> = OnceLock::new();
    ENTRIES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The decision for `root`: `None` leaves the entry untouched, `Some(None)`
/// removes an owned entry, `Some(Some(def))` writes it.
pub fn entry_decision(root: &Path) -> Option<Option<Value>> {
    entries()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&root_key(root))
        .cloned()
}

fn set_entry_decision(root: &Path, definition: Option<Value>) {
    entries()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(root_key(root), definition);
}

fn root_key(root: &Path) -> String {
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    lmbrain_core::path::clean_path(&canonical)
        .to_string_lossy()
        .into_owned()
}

// ─── Binary discovery ─────────────────────────────────────────────

fn executable_name() -> &'static str {
    if cfg!(windows) {
        "tokensave.exe"
    } else {
        "tokensave"
    }
}

/// The usual install locations, because the desktop app's `PATH` often does
/// not contain them.
fn well_known_locations(home: Option<&Path>) -> Vec<PathBuf> {
    let name = executable_name();
    let mut out = Vec::new();
    if let Some(home) = home {
        out.push(home.join(".cargo").join("bin").join(name));
        if cfg!(windows) {
            out.push(home.join("scoop").join("shims").join(name));
        }
    }
    if cfg!(target_os = "macos") {
        out.push(PathBuf::from("/opt/homebrew/bin/tokensave"));
        out.push(PathBuf::from("/usr/local/bin/tokensave"));
    }
    if cfg!(target_os = "linux") {
        out.push(PathBuf::from("/usr/local/bin/tokensave"));
        if let Some(home) = home {
            out.push(home.join(".local").join("bin").join(name));
        }
    }
    out
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Find the executable: the configured path, then `PATH`, then the usual
/// install locations. A configured path that does not resolve is reported
/// with the path; the app does not silently use another copy.
pub fn resolve_tokensave(
    configured: Option<&str>,
    on_path: Option<PathBuf>,
    well_known: &[PathBuf],
) -> Result<(PathBuf, TokensaveSource), String> {
    if let Some(configured) = configured.map(str::trim).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(configured);
        return if path.is_file() {
            Ok((path, TokensaveSource::Configured))
        } else {
            Err(format!(
                "The configured tokensave path does not resolve: {configured}"
            ))
        };
    }
    if let Some(path) = on_path {
        return Ok((path, TokensaveSource::Path));
    }
    if let Some(path) = well_known.iter().find(|path| path.is_file()) {
        return Ok((path.clone(), TokensaveSource::WellKnown));
    }
    Err(format!(
        "tokensave is not on PATH or in the usual install locations ({})",
        well_known
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

/// True when `version` is older than [`MIN_TOKENSAVE_VERSION`]. A version
/// that does not parse is not outdated: the probe reports it as it is.
pub fn is_outdated(version: &str) -> bool {
    let wanted = semver::Version::parse(MIN_TOKENSAVE_VERSION).expect("valid minimum");
    let cleaned = version.trim().trim_start_matches('v');
    semver::Version::parse(cleaned)
        .map(|found| found < wanted)
        .unwrap_or(false)
}

pub fn probe_tokensave(settings: &CodeIndexSettings) -> TokensaveProbe {
    let home = home_dir();
    let resolution = resolve_tokensave(
        settings.tokensave_bin.as_deref(),
        command_on_path("tokensave"),
        &well_known_locations(home.as_deref()),
    );
    let (executable, source) = match resolution {
        Ok(found) => found,
        Err(detail) => {
            return TokensaveProbe {
                found: false,
                executable: None,
                source: None,
                version: None,
                outdated: false,
                min_version: MIN_TOKENSAVE_VERSION.into(),
                detail: Some(detail),
            }
        }
    };
    let output = run(&executable, &["--version"], None, PROBE_TIMEOUT, None);
    let version = output
        .as_ref()
        .ok()
        .filter(|output| output.exit_code == Some(0))
        .and_then(|output| parse_version(&output.stdout).or_else(|| parse_version(&output.stderr)));
    let detail = match (&output, &version) {
        (Err(error), _) => Some(error.clone()),
        (Ok(_), None) => Some(format!(
            "`{} --version` gave no version",
            executable.display()
        )),
        _ => None,
    };
    TokensaveProbe {
        found: version.is_some(),
        executable: Some(executable.to_string_lossy().into_owned()),
        source: Some(source),
        outdated: version.as_deref().is_some_and(is_outdated),
        version,
        min_version: MIN_TOKENSAVE_VERSION.into(),
        detail,
    }
}

// ─── Processes ────────────────────────────────────────────────────

struct RunOutput {
    exit_code: Option<i32>,
    timed_out: bool,
    cancelled: bool,
    stdout: String,
    stderr: String,
}

/// Run tokensave with no stdin (no TTY: no prompt and no git-hook offer)
/// and with the version check off.
fn run(
    program: &Path,
    args: &[&str],
    cwd: Option<&Path>,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<RunOutput, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .env(code_index::UPDATE_CHECK_ENV, "off")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    configure_process_group(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("Unable to start {}: {error}", program.display()))?;
    let stdout = child.stdout.take().map(spawn_bounded_reader);
    let stderr = child.stderr.take().map(spawn_bounded_reader);
    let started = Instant::now();
    let (exit_code, timed_out, cancelled) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status.code(), false, false),
            Ok(None) => {
                let cancelled = cancel.is_some_and(|flag| flag.load(Ordering::SeqCst));
                if cancelled || started.elapsed() >= timeout {
                    terminate_process_tree(&mut child);
                    let code = child.wait().ok().and_then(|status| status.code());
                    break (code, !cancelled, cancelled);
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err(error) => return Err(format!("Unable to wait for tokensave: {error}")),
        }
    };
    Ok(RunOutput {
        exit_code,
        timed_out,
        cancelled,
        stdout: join_reader(stdout),
        stderr: join_reader(stderr),
    })
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let start = lines.len().saturating_sub(ERROR_TAIL_LINES);
    strip_ansi(&lines[start..].join("\n"))
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

// ─── Scope merge ──────────────────────────────────────────────────

/// Merge the brain scope into `.tokensave/config.json`. Writes only when the
/// content changes, through a temporary file and a rename.
pub fn merge_scope_file(root: &Path) -> Result<bool, String> {
    let path = root.join(code_index::CONFIG_PATH);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("Cannot read {}: {error}", code_index::CONFIG_PATH))?;
    match code_index::merge_brain_scope(&text)? {
        None => Ok(false),
        Some(merged) => {
            let temp = path.with_extension("json.lmbrain-tmp");
            std::fs::write(&temp, merged)
                .map_err(|error| format!("Cannot write {}: {error}", code_index::CONFIG_PATH))?;
            std::fs::rename(&temp, &path)
                .map_err(|error| format!("Cannot write {}: {error}", code_index::CONFIG_PATH))?;
            Ok(true)
        }
    }
}

// ─── Service ──────────────────────────────────────────────────────

#[derive(Default)]
struct Runtime {
    state: Option<CodeIndexState>,
    last_sync: Option<String>,
    last_error: Option<String>,
    job_started: Option<String>,
}

struct Job {
    root: String,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct CodeIndexService {
    settings: Arc<Mutex<CodeIndexSettings>>,
    path: Arc<PathBuf>,
    probe: Arc<Mutex<Option<TokensaveProbe>>>,
    runtime: Arc<Mutex<HashMap<String, Runtime>>>,
    job: Arc<Mutex<Option<Job>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    /// Init when there is no index, sync when there is one.
    Ensure,
    /// A full re-index of an index that exists.
    Rebuild,
}

impl CodeIndexService {
    /// Reads the stored preferences. A missing or damaged file is ordinary:
    /// the defaults stand, and the Code Index is on.
    pub fn initialize(app_data_dir: &Path) -> Result<Self, String> {
        let directory = app_data_dir.join("lmbrain");
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("Cannot create settings directory: {error}"))?;
        let path = directory.join("code-index.json");
        let settings = std::fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str::<CodeIndexSettings>(&content).ok())
            .unwrap_or_default();
        Ok(Self {
            settings: Arc::new(Mutex::new(settings)),
            path: Arc::new(path),
            probe: Arc::new(Mutex::new(None)),
            runtime: Arc::new(Mutex::new(HashMap::new())),
            job: Arc::new(Mutex::new(None)),
        })
    }

    pub fn settings(&self) -> CodeIndexSettings {
        lock(&self.settings).clone()
    }

    fn save(&self, settings: CodeIndexSettings) -> Result<CodeIndexSettings, String> {
        let serialized = serde_json::to_string_pretty(&settings)
            .map_err(|error| format!("Cannot serialize Code Index settings: {error}"))?;
        std::fs::write(self.path.as_path(), serialized)
            .map_err(|error| format!("Cannot write Code Index settings: {error}"))?;
        *lock(&self.settings) = settings.clone();
        Ok(settings)
    }

    /// Sets, or clears with an empty value, the configured tokensave path. A
    /// path must be absolute and must exist when the operator saves it.
    pub fn set_tokensave_bin(&self, value: Option<String>) -> Result<CodeIndexSettings, String> {
        let cleaned = value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned);
        if let Some(candidate) = cleaned.as_deref() {
            let path = Path::new(candidate);
            if !path.is_absolute() {
                return Err(format!(
                    "The tokensave path must be absolute; `{candidate}` is relative"
                ));
            }
            if !path.is_file() {
                return Err(format!("No file at `{candidate}`"));
            }
        }
        let mut settings = self.settings();
        settings.tokensave_bin = cleaned;
        *lock(&self.probe) = None;
        self.save(settings)
    }

    pub fn set_enabled_globally(&self, enabled: bool) -> Result<CodeIndexSettings, String> {
        let mut settings = self.settings();
        settings.enabled = enabled;
        self.save(settings)
    }

    pub fn set_enabled_for(&self, root: &Path, enabled: bool) -> Result<CodeIndexSettings, String> {
        let key = root_key(root);
        let mut settings = self.settings();
        settings.disabled_workspaces.retain(|value| *value != key);
        if !enabled {
            settings.disabled_workspaces.push(key);
        }
        self.save(settings)
    }

    /// Probe the binary again, for example after the operator installed it.
    pub fn reprobe(&self) -> TokensaveProbe {
        let probe = probe_tokensave(&self.settings());
        *lock(&self.probe) = Some(probe.clone());
        probe
    }

    fn cached_probe(&self) -> TokensaveProbe {
        if let Some(probe) = lock(&self.probe).clone() {
            return probe;
        }
        self.reprobe()
    }

    pub fn status(&self, root: Option<&Path>) -> CodeIndexStatus {
        let settings = self.settings();
        let binary = self.cached_probe();
        let Some(root) = root else {
            return CodeIndexStatus {
                state: CodeIndexState::NotIndexed,
                workspace: None,
                enabled_globally: settings.enabled,
                enabled_for_workspace: settings.enabled,
                binary,
                index: IndexFacts::default(),
                entry: EntryOwnership::Absent,
                last_sync: None,
                last_error: None,
                job_started: None,
            };
        };
        let key = root_key(root);
        let runtime = lock(&self.runtime);
        let current = runtime.get(&key);
        let index = code_index::read_index_facts(root);
        let enabled = settings.enabled_for(root);
        let state = if !enabled {
            CodeIndexState::Disabled
        } else if let Some(state) = current.and_then(|runtime| runtime.state) {
            state
        } else if !binary.found {
            CodeIndexState::BinaryMissing
        } else if binary.outdated {
            CodeIndexState::BinaryOutdated
        } else if index.present {
            CodeIndexState::Ready
        } else {
            CodeIndexState::NotIndexed
        };
        let mcp = std::fs::read_to_string(root.join(".mcp.json")).ok();
        CodeIndexStatus {
            state,
            workspace: Some(root.to_string_lossy().into_owned()),
            enabled_globally: settings.enabled,
            enabled_for_workspace: !settings.disabled_workspaces.contains(&key),
            binary,
            index,
            entry: code_index::entry_ownership(mcp.as_deref()),
            last_sync: current.and_then(|runtime| runtime.last_sync.clone()),
            last_error: current.and_then(|runtime| runtime.last_error.clone()),
            job_started: current.and_then(|runtime| runtime.job_started.clone()),
        }
    }

    fn set_runtime(&self, root: &Path, update: impl FnOnce(&mut Runtime)) {
        let mut runtime = lock(&self.runtime);
        update(runtime.entry(root_key(root)).or_default());
    }

    fn emit(&self, app: Option<&AppHandle>, root: &Path) {
        if let Some(app) = app {
            let _ = app.emit(CODE_INDEX_STATUS_EVENT, self.status(Some(root)));
        }
    }

    /// Stop the job of another workspace, for example when the operator
    /// opens a different one. A killed init leaves an index that the next
    /// sync completes, or that Rebuild replaces.
    pub fn stop_other_jobs(&self, root: &Path) {
        let key = root_key(root);
        if let Some(job) = lock(&self.job).as_ref() {
            if job.root != key {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Bring the workspace to its correct state in the background: on
    /// workspace open, after Check again, after the operator turns it on.
    pub fn ensure(&self, app: Option<AppHandle>, root: PathBuf) {
        self.start(app, root, JobKind::Ensure);
    }

    /// Run a full re-index (`sync --force`), or init when there is no index.
    pub fn rebuild(&self, app: Option<AppHandle>, root: PathBuf) {
        self.start(app, root, JobKind::Rebuild);
    }

    fn start(&self, app: Option<AppHandle>, root: PathBuf, kind: JobKind) {
        self.stop_other_jobs(&root);
        let key = root_key(&root);
        let cancel = {
            let mut job = lock(&self.job);
            if job.as_ref().is_some_and(|job| job.root == key) {
                // One job for each workspace: a second request joins the first.
                return;
            }
            let cancel = Arc::new(AtomicBool::new(false));
            *job = Some(Job {
                root: key.clone(),
                cancel: cancel.clone(),
            });
            cancel
        };
        let service = self.clone();
        thread::spawn(move || {
            service.run_job(app.as_ref(), &root, kind, &cancel);
            let mut job = lock(&service.job);
            if job.as_ref().is_some_and(|job| job.root == key) {
                *job = None;
            }
        });
    }

    fn run_job(&self, app: Option<&AppHandle>, root: &Path, kind: JobKind, cancel: &AtomicBool) {
        let settings = self.settings();
        if !settings.enabled_for(root) {
            self.set_runtime(root, |runtime| {
                runtime.state = Some(CodeIndexState::Disabled)
            });
            self.apply_entry(root, None);
            self.emit(app, root);
            return;
        }
        let probe = self.reprobe();
        let executable = match (&probe.found, &probe.executable) {
            (true, Some(executable)) => PathBuf::from(executable),
            _ => {
                self.set_runtime(root, |runtime| {
                    runtime.state = Some(CodeIndexState::BinaryMissing);
                    runtime.last_error = probe.detail.clone();
                });
                self.apply_entry(root, None);
                self.emit(app, root);
                return;
            }
        };
        let present = code_index::index_present(root);
        if probe.outdated {
            self.set_runtime(root, |runtime| {
                runtime.state = Some(CodeIndexState::BinaryOutdated);
                runtime.last_error = None;
            });
            self.apply_entry(root, present.then(|| self.definition(&executable, root)));
            self.emit(app, root);
            return;
        }

        let initializing = !present;
        self.set_runtime(root, |runtime| {
            runtime.state = Some(if initializing {
                CodeIndexState::Indexing
            } else {
                CodeIndexState::Syncing
            });
            runtime.last_error = None;
            runtime.job_started = Some(chrono::Local::now().to_rfc3339());
        });
        if present {
            self.apply_entry(root, Some(self.definition(&executable, root)));
        }
        self.emit(app, root);

        let result = self.index(&executable, root, initializing, kind, cancel);
        let present = code_index::index_present(root);
        match result {
            Ok(()) => {
                self.set_runtime(root, |runtime| {
                    runtime.state = Some(CodeIndexState::Ready);
                    runtime.last_sync = Some(chrono::Local::now().to_rfc3339());
                    runtime.job_started = None;
                });
                self.apply_entry(root, Some(self.definition(&executable, root)));
            }
            Err(error) => {
                let cancelled = cancel.load(Ordering::SeqCst);
                self.set_runtime(root, |runtime| {
                    runtime.state = Some(if cancelled && !present {
                        CodeIndexState::NotIndexed
                    } else if cancelled {
                        CodeIndexState::Ready
                    } else {
                        CodeIndexState::Failed
                    });
                    runtime.last_error = (!cancelled).then_some(error);
                    runtime.job_started = None;
                });
                if !cancelled {
                    self.apply_entry(root, present.then(|| self.definition(&executable, root)));
                }
            }
        }
        self.emit(app, root);
    }

    /// Init (when there is no index), then the scope merge, then sync. The
    /// order is mandatory: init does not have to keep a config.json that
    /// exists before it.
    fn index(
        &self,
        executable: &Path,
        root: &Path,
        initializing: bool,
        kind: JobKind,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        if initializing {
            step(
                run(
                    executable,
                    &["init", "--no-git-hook"],
                    Some(root),
                    INIT_TIMEOUT,
                    Some(cancel),
                ),
                "tokensave init",
            )?;
        }
        merge_scope_file(root)?;
        let args: &[&str] = if kind == JobKind::Rebuild && !initializing {
            &["sync", "--force"]
        } else {
            &["sync"]
        };
        let timeout = if args.len() > 1 {
            INIT_TIMEOUT
        } else {
            SYNC_TIMEOUT
        };
        step(
            run(executable, args, Some(root), timeout, Some(cancel)),
            "tokensave sync",
        )
    }

    fn definition(&self, executable: &Path, root: &Path) -> Value {
        code_index::server_definition(&executable.to_string_lossy(), root)
    }

    /// Record the decision and refresh the main tree's `.mcp.json`. Running
    /// sessions see the change when they start again.
    fn apply_entry(&self, root: &Path, definition: Option<Value>) {
        set_entry_decision(root, definition);
        let command = crate::commands::mcp_registration::resolve_mcp_command_for_root(root);
        let _ = crate::commands::mcp_registration::register_mcp_server(root, &command);
    }
}

fn step(output: Result<RunOutput, String>, what: &str) -> Result<(), String> {
    let output = output?;
    if output.cancelled {
        return Err(format!("{what} stopped: the workspace closed"));
    }
    if output.timed_out {
        return Err(format!("{what} timed out"));
    }
    if output.exit_code != Some(0) {
        let detail = tail(if output.stderr.trim().is_empty() {
            &output.stdout
        } else {
            &output.stderr
        });
        return Err(format!(
            "{what} exited with {:?}\n{detail}",
            output.exit_code
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configured_path_wins_and_a_stale_one_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join(executable_name());
        std::fs::write(&binary, b"").unwrap();
        let other = dir.path().join("other").join(executable_name());

        let (found, source) =
            resolve_tokensave(Some(&binary.to_string_lossy()), Some(other.clone()), &[]).unwrap();
        assert_eq!(found, binary);
        assert_eq!(source, TokensaveSource::Configured);

        let stale = dir.path().join("gone.exe");
        let error =
            resolve_tokensave(Some(&stale.to_string_lossy()), Some(other), &[]).unwrap_err();
        assert!(error.contains(&*stale.to_string_lossy()), "{error}");
    }

    #[test]
    fn path_comes_before_the_well_known_locations() {
        let dir = tempfile::tempdir().unwrap();
        let known = dir.path().join(executable_name());
        std::fs::write(&known, b"").unwrap();
        let on_path = dir.path().join("path-copy");
        let (found, source) =
            resolve_tokensave(None, Some(on_path.clone()), std::slice::from_ref(&known)).unwrap();
        assert_eq!((found, source), (on_path, TokensaveSource::Path));
        let (found, source) = resolve_tokensave(None, None, std::slice::from_ref(&known)).unwrap();
        assert_eq!((found, source), (known, TokensaveSource::WellKnown));
        let missing = resolve_tokensave(None, None, &[dir.path().join("none")]).unwrap_err();
        assert!(missing.contains("none"), "{missing}");
    }

    #[test]
    fn versions_below_the_minimum_are_outdated() {
        assert!(is_outdated("7.15.9"));
        assert!(is_outdated("v6.2.0"));
        assert!(!is_outdated("7.16.0"));
        assert!(!is_outdated("8.0.1"));
        assert!(!is_outdated("not-a-version"));
    }

    #[test]
    fn settings_default_to_on_and_disable_per_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let service = CodeIndexService::initialize(dir.path()).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        assert!(service.settings().enabled_for(workspace.path()));
        service.set_enabled_for(workspace.path(), false).unwrap();
        assert!(!service.settings().enabled_for(workspace.path()));
        let reloaded = CodeIndexService::initialize(dir.path()).unwrap();
        assert!(!reloaded.settings().enabled_for(workspace.path()));
        reloaded.set_enabled_for(workspace.path(), true).unwrap();
        assert!(reloaded.settings().enabled_for(workspace.path()));
        reloaded.set_enabled_globally(false).unwrap();
        assert!(!reloaded.settings().enabled_for(workspace.path()));
    }

    #[test]
    fn a_relative_or_missing_tokensave_path_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let service = CodeIndexService::initialize(dir.path()).unwrap();
        assert!(service.set_tokensave_bin(Some("tokensave".into())).is_err());
        let missing = dir.path().join("missing.exe");
        assert!(service
            .set_tokensave_bin(Some(missing.to_string_lossy().into_owned()))
            .is_err());
        assert!(service
            .set_tokensave_bin(Some("  ".into()))
            .unwrap()
            .tokensave_bin
            .is_none());
    }

    #[test]
    fn the_scope_merge_needs_an_initialized_index() {
        let root = tempfile::tempdir().unwrap();
        assert!(merge_scope_file(root.path()).is_err());
        std::fs::create_dir_all(root.path().join(code_index::INDEX_DIR)).unwrap();
        std::fs::write(
            root.path().join(code_index::CONFIG_PATH),
            r#"{"version":2}"#,
        )
        .unwrap();
        assert!(merge_scope_file(root.path()).unwrap());
        assert!(
            !merge_scope_file(root.path()).unwrap(),
            "the second merge writes nothing"
        );
        std::fs::write(root.path().join(code_index::CONFIG_PATH), "{broken").unwrap();
        assert!(merge_scope_file(root.path()).is_err());
        assert_eq!(
            std::fs::read_to_string(root.path().join(code_index::CONFIG_PATH)).unwrap(),
            "{broken",
            "a bad file stays untouched"
        );
    }

    #[test]
    fn the_entry_decision_is_keyed_by_the_canonical_root() {
        let root = tempfile::tempdir().unwrap();
        assert!(entry_decision(root.path()).is_none());
        set_entry_decision(root.path(), Some(serde_json::json!({"command":"x"})));
        assert!(entry_decision(&root.path().join(".")).is_some());
        set_entry_decision(root.path(), None);
        assert_eq!(entry_decision(root.path()), Some(None));
    }

    /// A fake tokensave: `--version`, `init` (writes the index files) and
    /// `sync`, which fails when `fail_sync` is true.
    fn fake_tokensave(dir: &Path, fail_sync: bool) -> PathBuf {
        if cfg!(windows) {
            let path = dir.join("tokensave.cmd");
            let sync = if fail_sync {
                "if \"%1\"==\"sync\" (echo sync broke 1>&2 & exit /b 1)"
            } else {
                "if \"%1\"==\"sync\" exit /b 0"
            };
            let lines = [
                "@echo off",
                r#"if "%1"=="--version" (echo tokensave 7.16.0& exit /b 0)"#,
                r#"if "%1"=="init" (mkdir .tokensave 2>nul& echo db> .tokensave\tokensave.db& echo {"version":2}> .tokensave\config.json& exit /b 0)"#,
                sync,
                "exit /b 3",
                "",
            ];
            let script = lines.join("\r\n");
            std::fs::write(&path, script).unwrap();
            path
        } else {
            let path = dir.join("tokensave");
            let sync = if fail_sync {
                "echo sync broke >&2; exit 1"
            } else {
                "exit 0"
            };
            let script = format!(
                "#!/bin/sh
case \"$1\" in
--version) echo tokensave 7.16.0;;
init) mkdir -p .tokensave && echo db > .tokensave/tokensave.db && echo '{{\"version\":2}}' > .tokensave/config.json;;
sync) {sync};;
*) exit 3;;
esac
"
            );
            std::fs::write(&path, script).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        }
    }

    fn service_with(binary: &Path) -> (tempfile::TempDir, CodeIndexService) {
        let data = tempfile::tempdir().unwrap();
        let service = CodeIndexService::initialize(data.path()).unwrap();
        service
            .set_tokensave_bin(Some(binary.to_string_lossy().into_owned()))
            .unwrap();
        (data, service)
    }

    #[test]
    fn a_new_workspace_is_indexed_scoped_and_registered() {
        let bin = tempfile::tempdir().unwrap();
        let binary = fake_tokensave(bin.path(), false);
        let (_data, service) = service_with(&binary);
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(".lmbrain-lite")).unwrap();

        service.run_job(None, root.path(), JobKind::Ensure, &AtomicBool::new(false));

        let status = service.status(Some(root.path()));
        assert_eq!(
            status.state,
            CodeIndexState::Ready,
            "{:?}",
            status.last_error
        );
        assert!(status.index.present);
        assert!(status.last_sync.is_some());
        let config = std::fs::read_to_string(root.path().join(code_index::CONFIG_PATH)).unwrap();
        assert!(config.contains(".lmbrain-lite/knowledge/**"));
        assert!(config.contains(".lmbrain-lite/LOG.md"));
        let mcp = std::fs::read_to_string(root.path().join(".mcp.json")).unwrap();
        assert_eq!(
            code_index::entry_ownership(Some(&mcp)),
            EntryOwnership::Owned
        );
        assert!(mcp.contains("lmbrain-lite"), "the sidecar entry stays");

        // Off removes the owned entry and keeps the index.
        service.set_enabled_for(root.path(), false).unwrap();
        service.run_job(None, root.path(), JobKind::Ensure, &AtomicBool::new(false));
        let mcp = std::fs::read_to_string(root.path().join(".mcp.json")).unwrap();
        assert_eq!(
            code_index::entry_ownership(Some(&mcp)),
            EntryOwnership::Absent
        );
        assert!(code_index::index_present(root.path()));
        assert_eq!(
            service.status(Some(root.path())).state,
            CodeIndexState::Disabled
        );
    }

    #[test]
    fn a_failed_sync_keeps_the_error_and_the_foreign_entry() {
        let bin = tempfile::tempdir().unwrap();
        let binary = fake_tokensave(bin.path(), true);
        let (_data, service) = service_with(&binary);
        let root = tempfile::tempdir().unwrap();
        let foreign = r#"{"mcpServers":{"tokensave":{"command":"tokensave","args":["serve"]}}}"#;
        std::fs::write(root.path().join(".mcp.json"), foreign).unwrap();

        service.run_job(None, root.path(), JobKind::Ensure, &AtomicBool::new(false));

        let status = service.status(Some(root.path()));
        assert_eq!(status.state, CodeIndexState::Failed);
        assert!(status.last_error.unwrap().contains("sync broke"));
        assert_eq!(status.entry, EntryOwnership::Foreign);
        let mcp: Value =
            serde_json::from_str(&std::fs::read_to_string(root.path().join(".mcp.json")).unwrap())
                .unwrap();
        assert_eq!(
            mcp["mcpServers"]["tokensave"]["args"],
            serde_json::json!(["serve"])
        );
    }

    #[test]
    fn a_missing_binary_runs_nothing() {
        let data = tempfile::tempdir().unwrap();
        let service = CodeIndexService::initialize(data.path()).unwrap();
        {
            let mut settings = lock(&service.settings);
            settings.tokensave_bin = Some(data.path().join("gone").to_string_lossy().into_owned());
        }
        let root = tempfile::tempdir().unwrap();
        service.run_job(None, root.path(), JobKind::Ensure, &AtomicBool::new(false));
        let status = service.status(Some(root.path()));
        assert_eq!(status.state, CodeIndexState::BinaryMissing);
        assert!(!root.path().join(code_index::INDEX_DIR).exists());
    }

    #[test]
    fn the_error_tail_drops_colour_codes() {
        let text = "\u{1b}[31merror\u{1b}[0m: bad\n\n";
        assert_eq!(tail(text), "error: bad");
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    use std::path::Path;

    use serde_json::Value;

    pub(crate) fn set_entry(root: &Path, definition: Option<Value>) {
        super::set_entry_decision(root, definition);
    }
}
