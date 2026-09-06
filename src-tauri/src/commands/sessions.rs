use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use portable_pty::{native_pty_system, Child, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::Deserialize;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::commands::harnesses::{resolve_harness, run_process_in, HarnessSettings, Resolution};
use crate::commands::mcp_registration::resolve_mcp_command_for_root;
use crate::commands::process::hide_console;
use crate::errors::AppError;
use crate::models::session::{
    AgentHost, ModelRoute, OllamaModel, SessionExitPayload, SessionInfo, SessionOutputPayload,
    SessionStartRequest, SessionStatus,
};

/// Environment variable carried by every session dispatched for a sub-agent
/// request. The sidecar inherits it from the host and refuses nested dispatch.
pub const SUBAGENT_SESSION_ENV: &str = "LMBRAIN_SUBAGENT";

/// Everything about a start that is not the request itself: the sub-agent
/// request it serves, if any; the host session it reopens rather than
/// starting fresh; the environment it carries; and where this machine keeps
/// its harness binaries.
///
/// A sub-agent session is labelled for its request, carries
/// `LMBRAIN_SUBAGENT` so the sidecar refuses nested dispatch, and records the
/// request so the app can reap it with the session.
#[derive(Clone, Copy)]
pub struct SessionLaunch<'a> {
    pub subagent_request: Option<&'a str>,
    pub resume: Option<&'a str>,
    pub env: &'a [(String, String)],
    pub settings: &'a HarnessSettings,
}

/// How a native session gets its host-side identity (#22). Claude Code takes
/// `--session-id <uuid>` to start under an id the app chose, or
/// `--resume <session-id>` to reopen a stored one; the two never travel
/// together. The Ollama route launches through `ollama launch`, which owns
/// its own arguments, so it assigns nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostSession {
    pub assign: Option<String>,
    pub resume: Option<String>,
}

const DEFAULT_COLS: u16 = 120;
const DEFAULT_ROWS: u16 = 32;
const SESSION_OUTPUT_EVENT: &str = "session-output";
const SESSION_EXIT_EVENT: &str = "session-exit";

pub struct SessionManager {
    inner: Arc<Mutex<SessionManagerInner>>,
}

struct SessionManagerInner {
    sessions: HashMap<String, ManagedSession>,
}

struct ManagedSession {
    info: SessionInfo,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    /// Output produced before the frontend terminal attached. The PTY emits its
    /// first frame (e.g. a TUI entering the alternate screen) before xterm has
    /// registered its `session-output` listener; without this buffer that frame is
    /// lost and the terminal stays blank. Replayed verbatim on attach.
    pre_attach: String,
    attached: bool,
    full_transcript: String,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(SessionManagerInner {
                sessions: HashMap::new(),
            })),
        }
    }

    pub fn start(
        &self,
        cwd: &Path,
        app: AppHandle,
        request: SessionStartRequest,
        launch: SessionLaunch<'_>,
    ) -> Result<String, AppError> {
        let SessionLaunch {
            subagent_request,
            resume,
            env,
            settings,
        } = launch;
        let id = Uuid::new_v4().to_string();
        let label = default_label(&request);
        // The LMBrain id doubles as the host's session id: assigned at launch,
        // not discovered afterwards, so a rework can find the session again.
        let host_session = host_session_for(&request, &id, resume);
        let host_session_id = host_session.resume.clone().or(host_session.assign.clone());
        let mut cmd = build_command(&request, cwd, &host_session, settings)?;
        if let Some(subagent_request) = subagent_request {
            cmd.env(SUBAGENT_SESSION_ENV, subagent_request);
        }
        for (key, value) in env {
            cmd.env(key, value);
        }

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: DEFAULT_ROWS,
                cols: DEFAULT_COLS,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| AppError::Session(err.to_string()))?;

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| AppError::Session(err.to_string()))?;

        let killer = child.clone_killer();
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| AppError::Session(err.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| AppError::Session(err.to_string()))?;

        {
            let mut inner = self.lock_inner();
            inner.sessions.insert(
                id.clone(),
                ManagedSession {
                    info: SessionInfo {
                        id: id.clone(),
                        label,
                        host: request.host.clone(),
                        route: request.route.clone(),
                        model: display_model(&request),
                        status: SessionStatus::Running,
                        exit_code: None,
                        subagent_request: subagent_request.map(str::to_string),
                        host_session_id,
                        worktree: request.worktree.clone(),
                    },
                    master: pair.master,
                    writer,
                    killer,
                    pre_attach: String::new(),
                    attached: false,
                    full_transcript: String::new(),
                },
            );
        }

        spawn_output_reader(self.inner.clone(), app.clone(), id.clone(), reader);
        spawn_exit_watcher(self.inner.clone(), app, id.clone(), child);

        Ok(id)
    }

    pub fn write(&self, id: &str, data: &str) -> Result<(), AppError> {
        let mut inner = self.lock_inner();
        let session = inner
            .sessions
            .get_mut(id)
            .ok_or_else(|| AppError::Session(format!("Unknown session: {id}")))?;

        session
            .writer
            .write_all(data.as_bytes())
            .and_then(|_| session.writer.flush())
            .map_err(|err| AppError::Session(err.to_string()))
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), AppError> {
        let mut inner = self.lock_inner();
        let session = inner
            .sessions
            .get_mut(id)
            .ok_or_else(|| AppError::Session(format!("Unknown session: {id}")))?;

        session
            .master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| AppError::Session(err.to_string()))
    }

    pub fn kill(&self, id: &str) -> Result<(), AppError> {
        let mut inner = self.lock_inner();
        let result = {
            let Some(session) = inner.sessions.get_mut(id) else {
                // Killing means ensuring the process is no longer managed. An
                // already-removed session satisfies that postcondition.
                return Ok(());
            };
            if session.info.status == SessionStatus::Exited {
                Ok(())
            } else {
                session.killer.kill()
            }
        };

        match result {
            Ok(()) => {
                inner.sessions.remove(id);
                Ok(())
            }
            Err(error) if kill_error_means_process_absent(&error) => {
                inner.sessions.remove(id);
                Ok(())
            }
            Err(error) => Err(AppError::Session(error.to_string())),
        }
    }

    /// Mark a session attached and return the output buffered before attach. From
    /// this point the reader emits live `session-output` events. Atomic under the
    /// lock so no chunk is lost or duplicated across the handoff.
    pub fn attach(&self, id: &str) -> Result<String, AppError> {
        let mut inner = self.lock_inner();
        let session = inner
            .sessions
            .get_mut(id)
            .ok_or_else(|| AppError::Session(format!("Unknown session: {id}")))?;
        session.attached = true;
        Ok(std::mem::take(&mut session.pre_attach))
    }

    pub fn list(&self) -> Vec<SessionInfo> {
        let inner = self.lock_inner();
        let mut sessions: Vec<_> = inner
            .sessions
            .values()
            .map(|session| session.info.clone())
            .collect();
        sessions.sort_by(|left, right| {
            left.label
                .cmp(&right.label)
                .then_with(|| left.id.cmp(&right.id))
        });
        sessions
    }

    pub fn kill_all(&self) {
        let mut inner = self.lock_inner();
        for session in inner.sessions.values_mut() {
            let _ = session.killer.kill();
        }
        inner.sessions.clear();
    }

    pub fn running_labels_for_host(&self, host: &AgentHost) -> Vec<String> {
        let inner = self.lock_inner();
        inner
            .sessions
            .values()
            .filter(|session| {
                session.info.host == *host && session.info.status == SessionStatus::Running
            })
            .map(|session| session.info.label.clone())
            .collect()
    }

    /// A rework sent into a running session (#22): the session now serves the
    /// rework request, so exits and kills reap that one.
    pub fn reassign_subagent(&self, id: &str, subagent_request: &str) -> Result<(), AppError> {
        let mut inner = self.lock_inner();
        let session = inner
            .sessions
            .get_mut(id)
            .ok_or_else(|| AppError::Session(format!("Unknown session: {id}")))?;
        session.info.subagent_request = Some(subagent_request.to_string());
        Ok(())
    }

    pub fn info(&self, id: &str) -> Option<SessionInfo> {
        let inner = self.lock_inner();
        inner.sessions.get(id).map(|session| session.info.clone())
    }

    /// Sessions currently serving a sub-agent request, still running.
    pub fn running_subagent_count(&self) -> usize {
        let inner = self.lock_inner();
        inner
            .sessions
            .values()
            .filter(|session| {
                session.info.subagent_request.is_some()
                    && session.info.status == SessionStatus::Running
            })
            .count()
    }

    pub fn get_transcript(&self, id: &str) -> Result<String, AppError> {
        let inner = self.lock_inner();
        let session = inner
            .sessions
            .get(id)
            .ok_or_else(|| AppError::Session(format!("Unknown session: {id}")))?;
        Ok(session.full_transcript.clone())
    }

    fn lock_inner(&self) -> MutexGuard<'_, SessionManagerInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn kill_error_means_process_absent(error: &std::io::Error) -> bool {
    #[cfg(windows)]
    {
        // portable-pty can surface ERROR_SUCCESS after the ConPTY process has
        // already terminated, or ERROR_INVALID_HANDLE after its handle closed.
        // Both mean there is no remaining managed process to terminate.
        matches!(error.raw_os_error(), Some(0) | Some(6))
    }
    #[cfg(not(windows))]
    {
        let _ = error;
        false
    }
}

impl Drop for SessionManager {
    fn drop(&mut self) {
        self.kill_all();
    }
}

pub fn list_ollama_models() -> Result<Vec<OllamaModel>, AppError> {
    fetch_ollama_models_from_api().or_else(|_| list_ollama_models_from_cli())
}

#[derive(Debug, PartialEq, Eq)]
struct LaunchSpec {
    program: String,
    args: Vec<String>,
}

/// How long `diorama doctor` is given to answer. Its engine check can wait on
/// a model that is still loading, so the bound is generous — but it is a
/// bound: a preflight that never returns is a tab that never opens and an
/// operator with nothing to read.
const DOCTOR_TIMEOUT: Duration = Duration::from_secs(120);

pub fn preflight_session(
    request: &SessionStartRequest,
    cwd: &Path,
    settings: &HarnessSettings,
) -> Result<(), AppError> {
    validate_route(request)?;

    if matches!(request.host, AgentHost::Diorama) {
        diorama_doctor(cwd, settings)?;
    }

    if matches!(request.route, ModelRoute::Ollama) {
        require_command_on_path("ollama")?;
        let model = required_ollama_model(request)?;
        let available = fetch_ollama_models_from_api().map_err(|_| {
            AppError::Session(
                "Ollama is not reachable at http://localhost:11434. Start it outside LMBrain and retry."
                    .into(),
            )
        })?;
        if !available.iter().any(|entry| entry.name == model) {
            return Err(AppError::Session(format!(
                "Ollama model `{model}` is unavailable or does not advertise tool support"
            )));
        }
    }

    Ok(())
}

/// Diorama's own preflight, run before a tab exists. An unreachable engine,
/// an unset model or an `.mcp.json` its budget refuses are the operator's to
/// fix, and they must read it here rather than inside a session that is
/// already open (#20).
///
/// The refusal carries what doctor said, not a summary of our own: its
/// failing and not-checked lines, and the verdict it ends with. Nothing is
/// interpreted — the lines that passed are dropped because they are noise in
/// a refusal, and everything else is passed through, bounded.
fn diorama_doctor(cwd: &Path, settings: &HarnessSettings) -> Result<(), AppError> {
    let executable = match resolve_harness(&AgentHost::Diorama, settings) {
        Resolution::Found { executable, .. } => executable,
        Resolution::Missing { detail } => {
            return Err(AppError::Session(format!(
                "{detail}. Set the Diorama path in Settings → Harnesses."
            )))
        }
    };
    let workspace = cwd.to_string_lossy().into_owned();
    let output = run_process_in(
        &executable,
        &["doctor", "--workspace", &workspace],
        DOCTOR_TIMEOUT,
        Some(cwd),
    )
    .map_err(|error| AppError::Session(format!("`diorama doctor` could not be run: {error}")))?;
    if output.timed_out {
        return Err(AppError::Session(format!(
            "`diorama doctor` did not answer within {} seconds. The engine it probes may be busy or unreachable.",
            DOCTOR_TIMEOUT.as_secs()
        )));
    }
    if output.exit_code == Some(0) {
        // A zero exit is not the whole answer. Doctor reports an `.mcp.json`
        // it could not use as a warning and still exits zero, and a Diorama
        // session that cannot reach the sidecar has no `lite_*` tools at all
        // — it would open, look healthy, and be unable to do the work. That
        // is worth refusing before the tab exists, with doctor's own line.
        if let Some(line) = unusable_mcp(&output.stdout, &output.stderr) {
            return Err(AppError::Session(format!(
                "Diorama cannot reach the LMBrain sidecar in this workspace, so the session would have none of the `lite_*` tools:\n{line}"
            )));
        }
        return Ok(());
    }
    Err(AppError::Session(format!(
        "Diorama's own doctor refuses this workspace:\n{}",
        doctor_complaints(&output.stdout, &output.stderr)
    )))
}

/// The doctor line saying the workspace's MCP configuration is unusable, if
/// there is one. This reads another project's report text, so it is
/// deliberately narrow: only a warning or failure whose check is `mcp`
/// counts, and a workspace with no `.mcp.json` at all passes and is not one.
/// If Diorama ever changes the shape of these lines this stops noticing them
/// rather than inventing a refusal.
fn unusable_mcp<'a>(stdout: &'a str, stderr: &'a str) -> Option<&'a str> {
    stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim_end)
        .find(|line| {
            (line.starts_with("[WARN] mcp") || line.starts_with("[FAIL] mcp"))
                && !line.starts_with("[WARN] mcp: detail")
                && !line.starts_with("[FAIL] mcp: detail")
        })
}

/// The lines of a doctor run worth putting in a refusal: everything that is
/// not a `[PASS]`, bounded so a pathological run cannot fill the dialog. An
/// empty result means doctor failed without saying why, and the caller is
/// told exactly that rather than shown nothing.
fn doctor_complaints(stdout: &str, stderr: &str) -> String {
    const MAX_COMPLAINT_BYTES: usize = 2000;
    let complaints: Vec<&str> = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.starts_with("[PASS]"))
        .collect();
    if complaints.is_empty() {
        return "doctor exited non-zero without reporting a failing check.".into();
    }
    let joined = complaints.join("\n");
    if joined.len() <= MAX_COMPLAINT_BYTES {
        return joined;
    }
    let mut cut = MAX_COMPLAINT_BYTES;
    while cut > 0 && !joined.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &joined[..cut])
}

fn host_session_for(request: &SessionStartRequest, id: &str, resume: Option<&str>) -> HostSession {
    match (&request.host, &request.route) {
        // Both native hosts take an id the app assigns and can reopen one it
        // assigned before: `--session-id` / `--resume` for Claude Code,
        // `--session-id` / `--resume-id` for Diorama (#20, #22).
        (AgentHost::Claude, ModelRoute::Native) | (AgentHost::Diorama, ModelRoute::Native) => {
            match resume {
                Some(resume) => HostSession {
                    assign: None,
                    resume: Some(resume.to_string()),
                },
                None => HostSession {
                    assign: Some(id.to_string()),
                    resume: None,
                },
            }
        }
        _ => HostSession::default(),
    }
}

fn build_command(
    request: &SessionStartRequest,
    cwd: &Path,
    host_session: &HostSession,
    settings: &HarnessSettings,
) -> Result<CommandBuilder, AppError> {
    let spec = launch_spec(request, cwd, host_session, settings)?;
    let mut builder = CommandBuilder::new(spec.program);
    for arg in spec.args {
        builder.arg(arg);
    }
    // Both native hosts spawn the sidecar themselves from `.mcp.json`, so
    // both need it resolvable from the session's own environment.
    if matches!(request.route, ModelRoute::Native) {
        configure_lmbrain_mcp_environment(&mut builder, cwd);
    }
    builder.cwd(cwd);
    Ok(builder)
}

/// The Diorama executable this machine resolved, as the program to run. The
/// configured path is used verbatim — resolving it again inside the PTY
/// would be `PATH` faith by another name (#20).
fn diorama_program(settings: &HarnessSettings) -> Result<String, AppError> {
    match resolve_harness(&AgentHost::Diorama, settings) {
        Resolution::Found { executable, .. } => Ok(executable.to_string_lossy().into_owned()),
        Resolution::Missing { detail } => Err(AppError::Session(format!(
            "{detail}. Set the Diorama path in Settings → Harnesses."
        ))),
    }
}

fn launch_spec(
    request: &SessionStartRequest,
    cwd: &Path,
    host_session: &HostSession,
    settings: &HarnessSettings,
) -> Result<LaunchSpec, AppError> {
    validate_route(request)?;
    let spec = match (&request.host, &request.route) {
        (AgentHost::Claude, ModelRoute::Native) => {
            // The alias comes from the closed `ClaudeModel` set, never from a
            // free string; the session ids are UUIDs the app minted.
            let mut args = request
                .claude_model
                .map(|model| vec!["--model".to_string(), model.alias().to_string()])
                .unwrap_or_default();
            match (&host_session.resume, &host_session.assign) {
                (Some(resume), _) => {
                    args.push("--resume".into());
                    args.push(resume.clone());
                }
                (None, Some(assign)) => {
                    args.push("--session-id".into());
                    args.push(assign.clone());
                }
                (None, None) => {}
            }
            LaunchSpec {
                program: "claude".into(),
                args,
            }
        }
        (AgentHost::Claude, ModelRoute::Ollama) => LaunchSpec {
            program: "ollama".into(),
            args: vec![
                "launch".into(),
                "claude".into(),
                "--model".into(),
                required_ollama_model(request)?.to_string(),
            ],
        },
        (AgentHost::Diorama, ModelRoute::Native) => {
            // The workspace is passed explicitly rather than left to the
            // process's directory: a session in a worktree (#18) must be
            // that tree, and Diorama reads its `.mcp.json` from the
            // workspace root it is given.
            let mut args = vec![
                "tui".to_string(),
                "--workspace".to_string(),
                cwd.to_string_lossy().into_owned(),
            ];
            match (&host_session.resume, &host_session.assign) {
                (Some(resume), _) => {
                    args.push("--resume-id".into());
                    args.push(resume.clone());
                }
                (None, Some(assign)) => {
                    args.push("--session-id".into());
                    args.push(assign.clone());
                }
                (None, None) => {}
            }
            LaunchSpec {
                program: diorama_program(settings)?,
                args,
            }
        }
        // Unreachable: `validate_route` above refuses this pair.
        (AgentHost::Diorama, ModelRoute::Ollama) => return Err(validate_route(request).unwrap_err()),
    };
    Ok(spec)
}

fn required_ollama_model(request: &SessionStartRequest) -> Result<&str, AppError> {
    request
        .model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Session("An Ollama model is required".into()))
}

fn require_command_on_path(command: &str) -> Result<PathBuf, AppError> {
    command_on_path(command).ok_or_else(|| {
        AppError::Session(format!(
            "Required executable `{command}` was not found on PATH. Install it outside LMBrain and retry."
        ))
    })
}

pub(crate) fn command_on_path(command: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let names: Vec<String> = if cfg!(windows) {
        vec![
            format!("{command}.exe"),
            format!("{command}.cmd"),
            format!("{command}.bat"),
            command.to_string(),
        ]
    } else {
        vec![command.to_string()]
    };
    std::env::split_paths(&path)
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

/// The one gate on host and route. Diorama is native-only: the engine it
/// talks to is its own configuration, so there is nothing for the Ollama
/// route to choose (#20).
fn validate_route(request: &SessionStartRequest) -> Result<(), AppError> {
    match (&request.host, &request.route) {
        (AgentHost::Claude, ModelRoute::Native)
        | (AgentHost::Claude, ModelRoute::Ollama)
        | (AgentHost::Diorama, ModelRoute::Native) => Ok(()),
        (AgentHost::Diorama, ModelRoute::Ollama) => Err(AppError::Session(
            "Diorama does not run on the Ollama route: the engine it talks to is Diorama's own configuration".into(),
        )),
    }
}

fn configure_lmbrain_mcp_environment(command: &mut CommandBuilder, cwd: &Path) {
    let mcp_command = resolve_mcp_command_for_root(cwd);
    let mcp_path = Path::new(&mcp_command);
    if !mcp_path.is_file() {
        return;
    }

    command.env("LMBRAIN_MCP_BIN", &mcp_command);
    if let Some(parent) = mcp_path.parent().and_then(prepend_to_path) {
        command.env("PATH", parent);
    }
}

fn prepend_to_path(dir: &Path) -> Option<OsString> {
    let mut paths = vec![dir.to_path_buf()];
    if let Some(existing) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(paths).ok()
}

fn display_model(request: &SessionStartRequest) -> Option<String> {
    match request.route {
        ModelRoute::Ollama => request.model.clone(),
        ModelRoute::Native => request.claude_model.map(|model| model.alias().to_string()),
    }
}

fn default_label(request: &SessionStartRequest) -> String {
    request
        .label
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| match (&request.host, &request.route) {
            (AgentHost::Claude, ModelRoute::Native) => "Claude".to_string(),
            (AgentHost::Claude, ModelRoute::Ollama) => request
                .model
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|model| format!("Claude via {model}"))
                .unwrap_or_else(|| "Claude via Ollama".to_string()),
            (AgentHost::Diorama, _) => "Diorama".to_string(),
        })
}

fn spawn_output_reader(
    sessions: Arc<Mutex<SessionManagerInner>>,
    app: AppHandle,
    id: String,
    mut reader: Box<dyn Read + Send>,
) {
    thread::spawn(move || {
        let mut buffer = [0_u8; 4096];
        // Carries any trailing bytes of a multi-byte UTF-8 sequence that was split
        // across reads, so wide/box-drawing TUI glyphs are not corrupted at chunk
        // boundaries.
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(len) => {
                    pending.extend_from_slice(&buffer[..len]);
                    let valid_len = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(err) if err.valid_up_to() > 0 => err.valid_up_to(),
                        // No valid prefix: if we already hold >= 4 bytes the leading
                        // byte cannot be the start of a longer incomplete sequence, so
                        // flush lossily rather than stalling; otherwise wait for more.
                        Err(_) if pending.len() >= 4 => pending.len(),
                        Err(_) => 0,
                    };
                    if valid_len == 0 {
                        continue;
                    }

                    let data = String::from_utf8_lossy(&pending[..valid_len]).to_string();
                    pending.drain(..valid_len);

                    // Under the lock: if the terminal has attached, emit live;
                    // otherwise buffer until attach replays it. If the session is
                    // gone, stop reading. Accrue to full_transcript in both cases.
                    let emit = {
                        let mut inner = sessions
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        match inner.sessions.get_mut(&id) {
                            Some(session) => {
                                session.full_transcript.push_str(&data);
                                if session.attached {
                                    true
                                } else {
                                    session.pre_attach.push_str(&data);
                                    false
                                }
                            }
                            None => break,
                        }
                    };
                    if emit {
                        let _ = app.emit(
                            SESSION_OUTPUT_EVENT,
                            SessionOutputPayload {
                                id: id.clone(),
                                data,
                            },
                        );
                    }
                }
                Err(_) => break,
            }
        }
    });
}

fn spawn_exit_watcher(
    sessions: Arc<Mutex<SessionManagerInner>>,
    app: AppHandle,
    id: String,
    mut child: Box<dyn Child + Send + Sync>,
) {
    thread::spawn(move || {
        let code = child
            .wait()
            .ok()
            .and_then(|status| i32::try_from(status.exit_code()).ok());

        {
            let mut inner = sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(session) = inner.sessions.get_mut(&id) {
                session.info.status = SessionStatus::Exited;
                session.info.exit_code = code;
            }
        }

        let _ = app.emit(
            SESSION_EXIT_EVENT,
            SessionExitPayload {
                id: id.clone(),
                code,
            },
        );
    });
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    #[serde(default)]
    models: Vec<OllamaApiModel>,
}

#[derive(Debug, Deserialize)]
struct OllamaApiModel {
    name: String,
    #[serde(default)]
    capabilities: Vec<String>,
    #[serde(default)]
    remote_host: Option<String>,
}

fn fetch_ollama_models_from_api() -> Result<Vec<OllamaModel>, AppError> {
    let response = ureq::get("http://localhost:11434/api/tags")
        .call()
        .map_err(|err| AppError::Session(err.to_string()))?;
    let body = response
        .into_string()
        .map_err(|err| AppError::Session(err.to_string()))?;
    let parsed: OllamaTagsResponse =
        serde_json::from_str(&body).map_err(|err| AppError::Session(err.to_string()))?;

    let mut models: Vec<_> = parsed
        .models
        .into_iter()
        .filter_map(|model| {
            if !model
                .capabilities
                .iter()
                .any(|capability| capability == "tools")
            {
                return None;
            }

            Some(OllamaModel {
                cloud: is_cloud_model(&model.name, model.remote_host.as_deref()),
                name: model.name,
                capabilities: model.capabilities,
            })
        })
        .collect();

    models.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(models)
}

fn list_ollama_models_from_cli() -> Result<Vec<OllamaModel>, AppError> {
    let mut command = Command::new("ollama");
    command.arg("list");
    hide_console(&mut command);
    let output = command
        .output()
        .map_err(|err| AppError::Session(err.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::Session(if stderr.is_empty() {
            "Failed to run `ollama list`".into()
        } else {
            stderr
        }));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut models = parse_ollama_list_output(&stdout)
        .into_iter()
        .map(|name| OllamaModel {
            cloud: is_cloud_model(&name, None),
            name,
            capabilities: Vec::new(),
        })
        .collect::<Vec<_>>();
    models.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(models)
}

fn parse_ollama_list_output(output: &str) -> Vec<String> {
    output
        .lines()
        .skip(1)
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            trimmed.split_whitespace().next().map(ToOwned::to_owned)
        })
        .collect()
}

fn is_cloud_model(name: &str, host: Option<&str>) -> bool {
    name.ends_with(":cloud")
        || host
            .map(|value| {
                let normalized = value.trim().to_ascii_lowercase();
                !normalized.is_empty()
                    && !normalized.contains("localhost")
                    && !normalized.contains("127.0.0.1")
            })
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use std::io;
    use std::path::Path;

    #[cfg(windows)]
    use super::kill_error_means_process_absent;
    use super::{
        default_label, display_model, doctor_complaints, host_session_for, is_cloud_model,
        launch_spec, parse_ollama_list_output, validate_route, HarnessSettings, HostSession,
        LaunchSpec,
    };
    use crate::models::session::{AgentHost, ClaudeModel, ModelRoute, SessionStartRequest};

    fn request(route: ModelRoute, model: Option<&str>) -> SessionStartRequest {
        SessionStartRequest {
            host: AgentHost::Claude,
            route,
            model: model.map(str::to_string),
            claude_model: None,
            label: None,
            worktree: None,
        }
    }

    #[cfg(windows)]
    #[test]
    fn treats_closed_conpty_handle_results_as_already_stopped() {
        assert!(kill_error_means_process_absent(
            &io::Error::from_raw_os_error(0)
        ));
        assert!(kill_error_means_process_absent(
            &io::Error::from_raw_os_error(6)
        ));
        assert!(!kill_error_means_process_absent(
            &io::Error::from_raw_os_error(5)
        ));
    }

    #[test]
    fn parses_ollama_list_rows() {
        let output = "NAME                ID              SIZE      MODIFIED
glm-5.1:cloud       abcdef          4.2 GB    2 hours ago
qwen3:32b           987654          19 GB     4 days ago
";
        let parsed = parse_ollama_list_output(output);
        assert_eq!(
            parsed,
            vec!["glm-5.1:cloud".to_string(), "qwen3:32b".to_string()]
        );
    }

    #[test]
    fn derives_default_labels_from_mode() {
        let native = request(ModelRoute::Native, None);
        let ollama = request(ModelRoute::Ollama, Some("glm-5.1:cloud"));
        let mut labelled = request(ModelRoute::Native, None);
        labelled.label = Some("  Lead · login flow ".into());

        assert_eq!(default_label(&native), "Claude");
        assert_eq!(default_label(&ollama), "Claude via glm-5.1:cloud");
        assert_eq!(default_label(&labelled), "Lead · login flow");
    }

    #[test]
    fn builds_native_and_ollama_launch_specs_with_discrete_arguments() {
        assert_eq!(
            launch_spec(
                &request(ModelRoute::Native, None),
                Path::new("/workspace"),
                &HostSession::default(),
                &HarnessSettings::default()
            )
            .unwrap(),
            LaunchSpec {
                program: "claude".into(),
                args: Vec::new(),
            }
        );
        assert_eq!(
            launch_spec(
                &request(ModelRoute::Ollama, Some(" qwen3.5:cloud ")),
                Path::new("/workspace"),
                &HostSession::default(),
                &HarnessSettings::default()
            )
            .unwrap(),
            LaunchSpec {
                program: "ollama".into(),
                args: vec![
                    "launch".into(),
                    "claude".into(),
                    "--model".into(),
                    "qwen3.5:cloud".into(),
                ],
            }
        );
    }

    /// Diorama runs `tui` in the workspace it is given — the worktree, when
    /// there is one — under the id the app assigned, and reopens one with
    /// `--resume-id`. The program is the resolved executable, not the bare
    /// name: resolving again inside the PTY would be PATH faith (#20).
    #[test]
    fn diorama_launches_the_tui_in_the_given_workspace_under_an_assigned_id() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("diorama.exe");
        std::fs::write(&binary, "").unwrap();
        let settings = HarnessSettings {
            diorama_bin: Some(binary.to_string_lossy().into_owned()),
        };
        let mut start = request(ModelRoute::Native, None);
        start.host = AgentHost::Diorama;
        let worktree = Path::new("/workspace/agent-42");

        let assigned = host_session_for(&start, "session-1", None);
        let spec = launch_spec(&start, worktree, &assigned, &settings).unwrap();
        assert_eq!(spec.program, binary.to_string_lossy());
        assert_eq!(
            spec.args,
            vec![
                "tui".to_string(),
                "--workspace".to_string(),
                worktree.to_string_lossy().into_owned(),
                "--session-id".to_string(),
                "session-1".to_string(),
            ]
        );

        let resumed = host_session_for(&start, "session-2", Some("session-1"));
        let spec = launch_spec(&start, worktree, &resumed, &settings).unwrap();
        assert_eq!(spec.args[3], "--resume-id");
        assert_eq!(spec.args[4], "session-1");

        // Without a resolvable binary the start is an error, and the error
        // says where to fix it.
        let unresolvable = launch_spec(&start, worktree, &assigned, &HarnessSettings::default());
        if let Err(error) = unresolvable {
            assert!(error.to_string().contains("Settings"), "{error}");
        }

        // The engine is Diorama's own configuration, so there is nothing for
        // the Ollama route to choose.
        let mut ollama = start.clone();
        ollama.route = ModelRoute::Ollama;
        assert!(validate_route(&ollama).is_err());
        assert_eq!(default_label(&start), "Diorama");
    }

    /// A refusal repeats what doctor said, minus the lines that passed: an
    /// operator fixes an unreachable engine from doctor's own words.
    #[test]
    fn a_doctor_refusal_keeps_the_failing_lines_and_drops_the_passing_ones() {
        let complaints = doctor_complaints(
            "[PASS] python version: Python 3.12.11\n[FAIL] engine reachable: nothing answered at http://127.0.0.1:1919/\n\nOverall: this machine cannot run a session as configured\n",
            "",
        );
        assert!(!complaints.contains("[PASS]"));
        assert!(complaints.contains("[FAIL] engine reachable"));
        assert!(complaints.contains("Overall:"));

        // A silent non-zero exit is said to be exactly that, never shown as
        // an empty refusal.
        assert!(doctor_complaints("[PASS] everything\n", "").contains("without reporting"));

        // A pathological run cannot fill the dialog.
        let flood = "[FAIL] x\n".repeat(1000);
        let bounded = doctor_complaints(&flood, "");
        // 2000 bytes of complaint plus the ellipsis that says it was cut.
        assert!(bounded.len() <= 2000 + '…'.len_utf8(), "{}", bounded.len());
        assert!(bounded.ends_with('…'));
    }

    /// Doctor exits zero on an `.mcp.json` it could not use. A session with
    /// no `lite_*` tools is not a session LMBrain can use, so that line is
    /// found and refused rather than passed over (#20).
    #[test]
    fn an_mcp_configuration_doctor_could_not_use_is_found_in_a_passing_run() {
        let unusable = super::unusable_mcp(
            "[PASS] workspace: resolved workspace: C:\\repo\n[WARN] mcp: .mcp.json unusable: .mcp.json is not valid JSON (mcp.enabled=True)\n[WARN] mcp: detail: read C:\\repo\\.mcp.json, but it could not be used\n",
            "",
        );
        assert_eq!(
            unusable,
            Some("[WARN] mcp: .mcp.json unusable: .mcp.json is not valid JSON (mcp.enabled=True)")
        );

        // A workspace with no `.mcp.json`, and a resolved one, both pass.
        assert!(super::unusable_mcp(
            "[PASS] mcp: no .mcp.json; six built-in tools only (mcp.enabled=True)\n",
            ""
        )
        .is_none());
        assert!(super::unusable_mcp(
            "[PASS] mcp: 1 server(s) answered; 25 tool(s); 4105 of 20000 estimated schema tokens\n",
            ""
        )
        .is_none());
    }

    /// `--model` is threaded for every native session (#17), from the closed
    /// alias set; the Ollama route keeps its own model argument.
    #[test]
    fn native_launch_pins_the_claude_model_from_the_closed_set() {
        let mut pinned = request(ModelRoute::Native, None);
        pinned.claude_model = Some(ClaudeModel::Haiku);
        assert_eq!(
            launch_spec(
                &pinned,
                Path::new("/workspace"),
                &HostSession::default(),
                &HarnessSettings::default()
            )
            .unwrap(),
            LaunchSpec {
                program: "claude".into(),
                args: vec!["--model".into(), "haiku".into()],
            }
        );
        assert_eq!(display_model(&pinned).as_deref(), Some("haiku"));
        assert_eq!(display_model(&request(ModelRoute::Native, None)), None);
        assert_eq!(
            display_model(&request(ModelRoute::Ollama, Some("qwen3:32b"))).as_deref(),
            Some("qwen3:32b")
        );
        assert_eq!(ClaudeModel::parse("Sonnet"), Some(ClaudeModel::Sonnet));
        assert_eq!(ClaudeModel::parse("gpt-5"), None);
    }

    /// #22: the app assigns the host's session id at launch (`--session-id`)
    /// and resumes by it (`--resume`); never both, and never on the Ollama
    /// route, which owns its own arguments.
    #[test]
    fn native_sessions_get_an_assigned_or_resumed_host_id() {
        let native = request(ModelRoute::Native, None);
        let assigned = host_session_for(&native, "11111111-2222-4333-8444-555555555555", None);
        assert_eq!(assigned.assign.as_deref(), Some("11111111-2222-4333-8444-555555555555"));
        assert_eq!(assigned.resume, None);
        assert_eq!(
            launch_spec(&native, Path::new("/workspace"), &assigned, &HarnessSettings::default())
                .unwrap()
                .args,
            vec!["--session-id", "11111111-2222-4333-8444-555555555555"]
        );

        let mut pinned = request(ModelRoute::Native, None);
        pinned.claude_model = Some(ClaudeModel::Sonnet);
        let resumed = host_session_for(&pinned, "new-id", Some("old-id"));
        assert_eq!(resumed, HostSession { assign: None, resume: Some("old-id".into()) });
        assert_eq!(
            launch_spec(&pinned, Path::new("/workspace"), &resumed, &HarnessSettings::default())
                .unwrap()
                .args,
            vec!["--model", "sonnet", "--resume", "old-id"]
        );

        let ollama = request(ModelRoute::Ollama, Some("qwen3:32b"));
        assert_eq!(host_session_for(&ollama, "id", Some("old")), HostSession::default());
    }

    #[test]
    fn rejects_missing_ollama_models() {
        let without_model = request(ModelRoute::Ollama, Some("  "));
        assert!(validate_route(&without_model).is_ok());
        assert!(launch_spec(
            &without_model,
            Path::new("/workspace"),
            &HostSession::default(),
            &HarnessSettings::default()
        )
        .is_err());
    }

    #[test]
    fn detects_cloud_models() {
        assert!(is_cloud_model("glm-5.1:cloud", None));
        assert!(is_cloud_model("qwen3:32b", Some("api.ollama.ai")));
        assert!(!is_cloud_model("qwen3:32b", Some("localhost")));
    }
}
