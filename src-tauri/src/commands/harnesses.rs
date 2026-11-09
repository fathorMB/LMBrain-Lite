use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::sessions::command_on_path;
use crate::models::harness::{HarnessProbeState, HarnessStatus, HarnessUpdateResult};
use crate::models::session::AgentHost;

const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const UPDATE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const MAX_CAPTURE_BYTES: usize = 64 * 1024;

/// Machine-local harness preferences, like the other settings: kept beside
/// them in the app data directory and never written into the kit.
///
/// `diorama_bin` exists because Diorama is installed into a virtual
/// environment and is frequently not on `PATH` (#20). It is a path the
/// operator sets once for the machine, not a field passed per session — the
/// 0.1.x `codex_bin` mistake #19 removed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
pub struct HarnessSettings {
    /// An absolute path to the Diorama executable. `None` means "resolve it
    /// on `PATH`", which is the fallback whenever it resolves there.
    #[serde(default)]
    pub diorama_bin: Option<String>,
}

#[derive(Clone)]
pub struct HarnessManager {
    updating: Arc<Mutex<Option<AgentHost>>>,
    settings: Arc<Mutex<HarnessSettings>>,
    path: Arc<PathBuf>,
}

impl HarnessManager {
    /// Reads the stored preferences. A missing or damaged file is ordinary:
    /// the defaults stand, and PATH is where Diorama is looked for.
    pub fn initialize(app_data_dir: &Path) -> Result<Self, String> {
        let directory = app_data_dir.join("lmbrain");
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("Cannot create settings directory: {error}"))?;
        let path = directory.join("harnesses.json");
        let settings = std::fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str::<HarnessSettings>(&content).ok())
            .unwrap_or_default();
        Ok(Self {
            updating: Arc::new(Mutex::new(None)),
            settings: Arc::new(Mutex::new(settings)),
            path: Arc::new(path),
        })
    }

    pub fn settings(&self) -> HarnessSettings {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Sets, or clears with an empty value, the configured Diorama path.
    ///
    /// A path is accepted only if it is absolute and is a file that exists
    /// now: a typo is worth saying at the moment it is made, where the
    /// operator can fix it. A path that stops resolving *later* is not an
    /// error here — the probe reports it, with the path it tried.
    pub fn set_diorama_bin(&self, value: Option<String>) -> Result<HarnessSettings, String> {
        let cleaned = value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned);
        if let Some(candidate) = cleaned.as_deref() {
            let path = Path::new(candidate);
            if !path.is_absolute() {
                return Err(format!(
                    "The Diorama path must be absolute; `{candidate}` is relative"
                ));
            }
            if !path.is_file() {
                return Err(format!("No file at `{candidate}`"));
            }
        }
        let mut settings = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.diorama_bin = cleaned;
        let snapshot = settings.clone();
        drop(settings);
        let serialized = serde_json::to_string_pretty(&snapshot)
            .map_err(|error| format!("Cannot serialize harness settings: {error}"))?;
        std::fs::write(self.path.as_path(), serialized)
            .map_err(|error| format!("Cannot write harness settings: {error}"))?;
        Ok(snapshot)
    }

    pub fn try_begin(&self, host: &AgentHost) -> Result<HarnessUpdateLease, String> {
        let mut updating = self
            .updating
            .lock()
            .map_err(|_| "Harness update state is unavailable".to_string())?;
        if let Some(active) = updating.as_ref() {
            return Err(format!(
                "Another harness update is already running for {}",
                harness_label(active)
            ));
        }
        *updating = Some(host.clone());
        Ok(HarnessUpdateLease {
            host: host.clone(),
            updating: self.updating.clone(),
        })
    }
}

pub struct HarnessUpdateLease {
    host: AgentHost,
    updating: Arc<Mutex<Option<AgentHost>>>,
}

impl Drop for HarnessUpdateLease {
    fn drop(&mut self) {
        if let Ok(mut updating) = self.updating.lock() {
            if updating.as_ref() == Some(&self.host) {
                *updating = None;
            }
        }
    }
}

pub fn probe_all(settings: &HarnessSettings) -> Vec<HarnessStatus> {
    [AgentHost::Claude, AgentHost::Diorama]
        .into_iter()
        .map(|host| probe_harness(&host, settings))
        .collect()
}

pub fn probe_harness(host: &AgentHost, settings: &HarnessSettings) -> HarnessStatus {
    let probed_at = chrono::Local::now().to_rfc3339();
    let (install_url, install_command) = install_guidance(host);
    let (executable, source) = match resolve_harness(host, settings) {
        Resolution::Found { executable, source } => (executable, source),
        // Not found is `missing`, never `error`, and it says where it looked:
        // a configured path that no longer resolves is the operator's to fix,
        // and they cannot fix what the app will not name (#20).
        Resolution::Missing { detail } => {
            return HarnessStatus {
                host: host.clone(),
                label: harness_label(host).into(),
                state: HarnessProbeState::Missing,
                executable: None,
                version: None,
                detail: Some(detail),
                probed_at,
                install_url: install_url.into(),
                install_command: install_command.into(),
                self_updatable: update_args(host).is_some(),
                binary_source: None,
            };
        }
    };

    match run_process(&executable, &["--version"], PROBE_TIMEOUT) {
        Ok(output) if output.exit_code == Some(0) && !output.timed_out => {
            let raw = if output.stdout.trim().is_empty() {
                output.stderr.trim()
            } else {
                output.stdout.trim()
            };
            match parse_version(raw) {
                Some(version) => HarnessStatus {
                    host: host.clone(),
                    label: harness_label(host).into(),
                    state: HarnessProbeState::Installed,
                    executable: Some(executable.to_string_lossy().into_owned()),
                    version: Some(version),
                    detail: None,
                    probed_at,
                    install_url: install_url.into(),
                    install_command: install_command.into(),
                    self_updatable: update_args(host).is_some(),
                    binary_source: Some(source),
                },
                None => error_status(
                    host,
                    executable,
                    source,
                    probed_at,
                    install_url,
                    install_command,
                    format!(
                        "Version output could not be parsed: {}",
                        truncate_text(raw, 512)
                    ),
                ),
            }
        }
        Ok(output) => error_status(
            host,
            executable,
            source,
            probed_at,
            install_url,
            install_command,
            if output.timed_out {
                "Version probe timed out".into()
            } else {
                format!(
                    "Version probe exited with {:?}: {}",
                    output.exit_code,
                    truncate_text(&output.stderr, 512)
                )
            },
        ),
        Err(error) => error_status(
            host,
            executable,
            source,
            probed_at,
            install_url,
            install_command,
            error,
        ),
    }
}

pub fn update_harness(
    host: &AgentHost,
    settings: &HarnessSettings,
) -> Result<HarnessUpdateResult, String> {
    let Some(args) = update_args(host) else {
        return Err(format!(
            "{} is not updated by LMBrain Lite; update it where it was installed",
            harness_label(host)
        ));
    };
    let before = probe_harness(host, settings);
    if before.state != HarnessProbeState::Installed {
        return Err(format!(
            "{} cannot be updated because its installation is not ready",
            before.label
        ));
    }
    let executable = PathBuf::from(
        before
            .executable
            .as_ref()
            .ok_or_else(|| "Installed harness has no executable path".to_string())?,
    );
    let output = run_process(&executable, args, UPDATE_TIMEOUT)?;
    let after = probe_harness(host, settings);
    let (success, already_current) =
        update_outcome(output.exit_code, output.timed_out, &before, &after);
    Ok(HarnessUpdateResult {
        host: host.clone(),
        success,
        already_current,
        before,
        after,
        exit_code: output.exit_code,
        timed_out: output.timed_out,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn update_outcome(
    exit_code: Option<i32>,
    timed_out: bool,
    before: &HarnessStatus,
    after: &HarnessStatus,
) -> (bool, bool) {
    let success = exit_code == Some(0) && !timed_out && after.state == HarnessProbeState::Installed;
    (success, success && before.version == after.version)
}

pub fn active_session_error(host: &AgentHost, running: &[String]) -> Option<String> {
    if running.is_empty() {
        return None;
    }
    Some(format!(
        "Close the running {} session(s) before updating: {}",
        harness_label(host),
        running.join(", ")
    ))
}

#[derive(Debug)]
pub(crate) struct ProcessOutput {
    pub(crate) exit_code: Option<i32>,
    pub(crate) timed_out: bool,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// Harness self-updates run outside the workspace, deliberately: nothing an
/// updater does belongs to a project.
fn run_process(program: &Path, args: &[&str], timeout: Duration) -> Result<ProcessOutput, String> {
    run_process_in(program, args, timeout, user_home().as_deref())
}

/// The same bounded, captured run, in a directory the caller chooses. A
/// preflight is about a workspace, so it runs in that workspace (#20).
pub(crate) fn run_process_in(
    program: &Path,
    args: &[&str],
    timeout: Duration,
    cwd: Option<&Path>,
) -> Result<ProcessOutput, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(directory) = cwd {
        command.current_dir(directory);
    }
    configure_process_group(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("Unable to start {}: {error}", program.display()))?;
    let stdout = child.stdout.take().map(spawn_bounded_reader);
    let stderr = child.stderr.take().map(spawn_bounded_reader);
    let started = Instant::now();
    let (exit_code, timed_out) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status.code(), false),
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                terminate_process_tree(&mut child);
                let status = child.wait().ok().and_then(|status| status.code());
                break (status, true);
            }
            Err(error) => return Err(format!("Unable to wait for updater: {error}")),
        }
    };
    Ok(ProcessOutput {
        exit_code,
        timed_out,
        stdout: join_reader(stdout),
        stderr: join_reader(stderr),
    })
}

pub(crate) fn spawn_bounded_reader<R: Read + Send + 'static>(mut reader: R) -> mpsc::Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut captured = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    let remaining = MAX_CAPTURE_BYTES.saturating_sub(captured.len());
                    captured.extend_from_slice(&buffer[..read.min(remaining)]);
                }
            }
        }
        let _ = sender.send(captured);
    });
    receiver
}

pub(crate) fn join_reader(reader: Option<mpsc::Receiver<Vec<u8>>>) -> String {
    let bytes = reader
        .and_then(|receiver| receiver.recv_timeout(Duration::from_secs(2)).ok())
        .unwrap_or_default();
    let mut output = String::from_utf8_lossy(&bytes).into_owned();
    if bytes.len() == MAX_CAPTURE_BYTES {
        output.push_str("\n[output truncated by LMBrain]");
    }
    output
}

#[cfg(unix)]
pub(crate) fn configure_process_group(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
pub(crate) fn configure_process_group(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
}

#[cfg(all(not(unix), not(windows)))]
pub(crate) fn configure_process_group(_command: &mut Command) {}

#[cfg(windows)]
pub(crate) fn terminate_process_tree(child: &mut std::process::Child) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new("taskkill.exe");
    command
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let _ = command.status();
    let _ = child.kill();
}

#[cfg(unix)]
pub(crate) fn terminate_process_tree(child: &mut std::process::Child) {
    let pgid = child.id() as libc::pid_t;
    unsafe {
        libc::kill(-pgid, libc::SIGTERM);
    }
    thread::sleep(Duration::from_millis(250));
    if child.try_wait().ok().flatten().is_none() {
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }
    let _ = child.kill();
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn terminate_process_tree(child: &mut std::process::Child) {
    let _ = child.kill();
}

/// Where a harness executable was found, or why it was not. `Missing` carries
/// the sentence the operator reads, so the reason is decided once, here, by
/// the code that did the looking.
pub enum Resolution {
    Found {
        executable: PathBuf,
        source: BinarySource,
    },
    Missing {
        detail: String,
    },
}

/// Which of the two resolution routes produced the executable. It is reported,
/// not merely used: an operator whose configured venv path is ignored in
/// favour of an older install on `PATH` has to be able to see that (#20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum BinarySource {
    /// Resolved from `PATH`.
    Path,
    /// The path the operator configured for this machine.
    Configured,
}

/// Resolves a harness executable. Claude Code lives on `PATH`. Diorama is
/// installed into a virtual environment and frequently is not, so an explicit
/// configured path wins when it is set, and `PATH` is the fallback — never
/// `PATH` faith alone (#20).
pub fn resolve_harness(host: &AgentHost, settings: &HarnessSettings) -> Resolution {
    match host {
        AgentHost::Claude => match command_on_path("claude") {
            Some(executable) => Resolution::Found {
                executable,
                source: BinarySource::Path,
            },
            None => Resolution::Missing {
                detail: "`claude` was not found on PATH".into(),
            },
        },
        AgentHost::Diorama => match settings.diorama_bin.as_deref() {
            Some(configured) => {
                let path = PathBuf::from(configured);
                if path.is_file() {
                    Resolution::Found {
                        executable: path,
                        source: BinarySource::Configured,
                    }
                } else {
                    Resolution::Missing {
                        detail: format!(
                            "The configured Diorama path no longer resolves: `{configured}`"
                        ),
                    }
                }
            }
            None => match command_on_path("diorama") {
                Some(executable) => Resolution::Found {
                    executable,
                    source: BinarySource::Path,
                },
                None => Resolution::Missing {
                    detail: "`diorama` was not found on PATH. Diorama usually lives in a virtual environment: set its path in Settings.".into(),
                },
            },
        },
    }
}

/// The harness's own updater, when the app is allowed to run it. `None` means
/// the app never updates this harness: Diorama ships as a wheel `pip` owns, so
/// LMBrain Lite probes and reports it and leaves updating to whoever installed
/// it (#20).
fn update_args(host: &AgentHost) -> Option<&'static [&'static str]> {
    match host {
        AgentHost::Claude => Some(&["update"]),
        AgentHost::Diorama => None,
    }
}

fn harness_label(host: &AgentHost) -> &'static str {
    match host {
        AgentHost::Claude => "Claude Code",
        AgentHost::Diorama => "Diorama",
    }
}

fn install_guidance(host: &AgentHost) -> (&'static str, &'static str) {
    match host {
        AgentHost::Claude => (
            "https://docs.anthropic.com/en/docs/claude-code/getting-started",
            "npm install -g @anthropic-ai/claude-code",
        ),
        AgentHost::Diorama => (
            "https://github.com/fathorMB/Diorama",
            "pip install --upgrade diorama",
        ),
    }
}

fn error_status(
    host: &AgentHost,
    executable: PathBuf,
    source: BinarySource,
    probed_at: String,
    install_url: &str,
    install_command: &str,
    detail: String,
) -> HarnessStatus {
    HarnessStatus {
        host: host.clone(),
        label: harness_label(host).into(),
        state: HarnessProbeState::Error,
        executable: Some(executable.to_string_lossy().into_owned()),
        version: None,
        detail: Some(detail),
        probed_at,
        install_url: install_url.into(),
        install_command: install_command.into(),
        self_updatable: update_args(host).is_some(),
        binary_source: Some(source),
    }
}

pub(crate) fn parse_version(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .map(|token| {
            token.trim_matches(|character: char| {
                !character.is_ascii_alphanumeric()
                    && character != '.'
                    && character != '-'
                    && character != '+'
            })
        })
        .find(|token| {
            !token.is_empty()
                && token
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_digit())
                && token.contains('.')
        })
        .map(ToOwned::to_owned)
}

fn truncate_text(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::{
        active_session_error, install_guidance, parse_version, resolve_harness, run_process,
        truncate_text, update_args, update_outcome, BinarySource, HarnessManager, HarnessProbeState,
        HarnessSettings, HarnessStatus, Resolution, MAX_CAPTURE_BYTES,
    };
    use crate::models::session::AgentHost;
    use std::time::Duration;

    #[test]
    fn parses_supported_harness_version_output() {
        assert_eq!(
            parse_version("2.1.206 (Claude Code)"),
            Some("2.1.206".into())
        );
        assert_eq!(parse_version("some-cli 0.144.1"), Some("0.144.1".into()));
        assert_eq!(parse_version("0.79.10"), Some("0.79.10".into()));
        assert_eq!(parse_version("not a version"), None);
    }

    #[test]
    fn updater_arguments_are_fixed_and_host_specific() {
        assert_eq!(update_args(&AgentHost::Claude), Some(&["update"][..]));
    }

    #[test]
    fn diorama_is_probed_but_never_updated_by_the_app() {
        assert_eq!(update_args(&AgentHost::Diorama), None);
        let error =
            super::update_harness(&AgentHost::Diorama, &HarnessSettings::default()).unwrap_err();
        assert!(
            error.contains("not updated by LMBrain Lite"),
            "unexpected refusal: {error}"
        );
    }

    #[test]
    fn the_configured_diorama_path_wins_and_a_stale_one_is_reported_with_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join(if cfg!(windows) {
            "diorama.exe"
        } else {
            "diorama"
        });
        std::fs::write(&binary, "").unwrap();
        let configured = HarnessSettings {
            diorama_bin: Some(binary.to_string_lossy().into_owned()),
        };
        let Resolution::Found { executable, source } =
            resolve_harness(&AgentHost::Diorama, &configured)
        else {
            panic!("a configured path that exists must resolve");
        };
        assert_eq!(executable, binary);
        assert_eq!(source, BinarySource::Configured);

        // A path that stops resolving is missing, and says which path: the
        // operator cannot fix what the app will not name.
        std::fs::remove_file(&binary).unwrap();
        let status = super::probe_harness(&AgentHost::Diorama, &configured);
        assert_eq!(status.state, HarnessProbeState::Missing);
        assert!(status.executable.is_none());
        let detail = status.detail.unwrap();
        assert!(
            detail.contains(&binary.to_string_lossy().into_owned()),
            "the tried path must be named: {detail}"
        );

        // Unset, the harness is looked for on PATH and says so when it is not
        // there, rather than blaming a path nobody configured.
        if let Resolution::Missing { detail } =
            resolve_harness(&AgentHost::Diorama, &HarnessSettings::default())
        {
            assert!(detail.contains("PATH"), "{detail}");
        }
    }

    #[test]
    fn a_configured_path_must_be_absolute_and_exist_and_an_empty_value_clears_it() {
        let dir = tempfile::tempdir().unwrap();
        let manager = HarnessManager::initialize(dir.path()).unwrap();
        assert!(manager.settings().diorama_bin.is_none());

        let relative = manager.set_diorama_bin(Some("diorama".into())).unwrap_err();
        assert!(relative.contains("absolute"), "{relative}");
        let absent = dir.path().join("nowhere.exe");
        let missing = manager
            .set_diorama_bin(Some(absent.to_string_lossy().into_owned()))
            .unwrap_err();
        assert!(
            missing.contains(&absent.to_string_lossy().into_owned()),
            "{missing}"
        );

        let binary = dir.path().join("diorama.exe");
        std::fs::write(&binary, "").unwrap();
        let saved = manager
            .set_diorama_bin(Some(format!("  {}  ", binary.display())))
            .unwrap();
        assert_eq!(
            saved.diorama_bin.as_deref(),
            Some(binary.to_string_lossy().as_ref())
        );
        // The preference is machine-local and survives a restart.
        let reopened = HarnessManager::initialize(dir.path()).unwrap();
        assert_eq!(reopened.settings().diorama_bin, saved.diorama_bin);

        assert!(manager
            .set_diorama_bin(Some("   ".into()))
            .unwrap()
            .diorama_bin
            .is_none());
    }

    #[test]
    fn update_manager_serializes_mutations_and_releases_lease() {
        let dir = tempfile::tempdir().unwrap();
        let manager = HarnessManager::initialize(dir.path()).unwrap();
        let lease = manager.try_begin(&AgentHost::Claude).unwrap();
        assert!(manager.try_begin(&AgentHost::Claude).is_err());
        drop(lease);
        assert!(manager.try_begin(&AgentHost::Claude).is_ok());
    }

    #[test]
    fn install_guidance_never_uses_elevation() {
        let (_, command) = install_guidance(&AgentHost::Claude);
        assert!(!command.contains("sudo"));
    }

    #[test]
    fn diagnostic_text_is_bounded() {
        assert_eq!(truncate_text("abcdef", 3), "abc");
    }

    #[test]
    fn post_probe_is_authoritative_for_update_outcomes() {
        let before = installed_status("1.0.0");
        let updated = installed_status("1.1.0");
        let unchanged = installed_status("1.0.0");
        let mut failed_probe = installed_status("1.1.0");
        failed_probe.state = HarnessProbeState::Error;

        assert_eq!(
            update_outcome(Some(0), false, &before, &updated),
            (true, false)
        );
        assert_eq!(
            update_outcome(Some(0), false, &before, &unchanged),
            (true, true)
        );
        assert_eq!(
            update_outcome(Some(1), false, &before, &updated),
            (false, false)
        );
        assert_eq!(
            update_outcome(Some(0), true, &before, &updated),
            (false, false)
        );
        assert_eq!(
            update_outcome(Some(0), false, &before, &failed_probe),
            (false, false)
        );
    }

    #[test]
    fn active_session_gate_is_host_specific_and_actionable() {
        assert!(active_session_error(&AgentHost::Claude, &[]).is_none());
        let error =
            active_session_error(&AgentHost::Claude, &["Review work".into(), "Debug".into()])
                .unwrap();
        assert!(error.contains("Claude Code"));
        assert!(error.contains("Review work, Debug"));
    }

    #[test]
    fn process_runner_terminates_on_timeout() {
        let (program, args) = if cfg!(unix) {
            (std::path::PathBuf::from("sleep"), vec!["2".to_string()])
        } else {
            (
                std::env::current_exe().unwrap(),
                vec![
                    "--exact".to_string(),
                    "commands::harnesses::tests::long_running_child".to_string(),
                    "--ignored".to_string(),
                ],
            )
        };
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let output = run_process(&program, &args_ref, Duration::from_millis(100)).unwrap();
        assert!(output.timed_out);
    }

    #[test]
    fn process_runner_bounds_captured_output() {
        let (program, args) = if cfg!(unix) {
            (
                std::path::PathBuf::from("sh"),
                vec![
                    "-c".to_string(),
                    format!("yes x | head -c {}", MAX_CAPTURE_BYTES + 1024),
                ],
            )
        } else {
            (
                std::env::current_exe().unwrap(),
                vec![
                    "--exact".to_string(),
                    "commands::harnesses::tests::large_output_child".to_string(),
                    "--ignored".to_string(),
                    "--nocapture".to_string(),
                ],
            )
        };
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let output = run_process(&program, &args_ref, Duration::from_secs(5)).unwrap();
        assert_eq!(output.exit_code, Some(0));
        assert!(output.stdout.len() <= MAX_CAPTURE_BYTES + 40);
        assert!(output.stdout.contains("[output truncated by LMBrain]"));
    }

    #[test]
    #[ignore]
    fn long_running_child() {
        std::thread::sleep(Duration::from_secs(2));
    }

    #[test]
    #[ignore]
    fn large_output_child() {
        print!("{}", "x".repeat(MAX_CAPTURE_BYTES + 1024));
    }

    #[test]
    #[ignore = "manual read-only smoke test for operator-installed harnesses"]
    fn probes_operator_installed_harnesses() {
        let statuses = super::probe_all(&HarnessSettings::default());
        assert_eq!(statuses.len(), 2);
        for status in statuses {
            eprintln!(
                "{}: {:?} {:?} {:?}",
                status.label, status.state, status.version, status.executable
            );
            assert_ne!(status.state, HarnessProbeState::Error);
        }
    }

    fn installed_status(version: &str) -> HarnessStatus {
        HarnessStatus {
            host: AgentHost::Claude,
            label: "Claude Code".into(),
            state: HarnessProbeState::Installed,
            executable: Some("claude".into()),
            version: Some(version.into()),
            detail: None,
            probed_at: "now".into(),
            install_url: "https://example.com".into(),
            install_command: "install".into(),
            self_updatable: true,
            binary_source: Some(BinarySource::Path),
        }
    }
}
