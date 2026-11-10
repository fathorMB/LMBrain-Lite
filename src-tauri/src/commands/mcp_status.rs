//! The state of the `lmbrain-lite-mcp` sidecar for the open workspace (#32).
//!
//! Two layers. The registration layer says whether the two host files carry
//! the entry that the app wrote at open, and whether the command resolves to
//! an executable. The presence layer lists the sidecars that are running
//! now: each one writes `.lmbrain-lite/runtime/sidecar-<pid>.json`, and an
//! entry whose process is gone is dropped here.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use toml_edit::{DocumentMut, Item};
use ts_rs::TS;

use lmbrain_core::harness_environment::CODEX_PROJECT_CONFIG_PATH;

use crate::commands::process::command_on_path;
use crate::commands::{codex_registration, mcp_registration};

/// The folder of the presence files, relative to the workspace root.
pub const RUNTIME_DIR: &str = ".lmbrain-lite/runtime";

const CLAUDE_FILE: &str = ".mcp.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum McpRegistrationState {
    /// The two files carry the entry and the command resolves.
    Registered,
    /// One host failed at open, or its file changed after the app wrote it.
    Degraded,
    /// The command does not resolve, or no file carries the entry.
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum McpHostFileState {
    Written,
    Failed,
    Drifted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct McpHostRegistration {
    /// `claude-code` or `codex`.
    pub host: String,
    /// The registration file, relative to the workspace root.
    pub file: String,
    pub state: McpHostFileState,
    /// Why the state is not `written`.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct McpConnection {
    pub pid: u32,
    /// `claude-code`, `codex`, or `unknown`.
    pub host: String,
    /// The name and version that the client gave in `initialize`.
    pub client_name: Option<String>,
    pub client_version: Option<String>,
    /// Start of the sidecar, in seconds since the Unix epoch.
    #[ts(type = "number")]
    pub started: u64,
    pub last_tool: Option<String>,
    /// Time of the last recorded tool call, in seconds since the Unix epoch.
    #[ts(type = "number | null")]
    pub last_call: Option<u64>,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct McpStatus {
    pub registration: McpRegistrationState,
    /// The command in the two registration files.
    pub command: String,
    pub command_resolves: bool,
    pub hosts: Vec<McpHostRegistration>,
    /// Each registration problem as one sentence, for the tooltip.
    pub problems: Vec<String>,
    pub connections: Vec<McpConnection>,
}

// ─── Registration at open ────────────────────────────────────────

/// What happened to one host when the app registered the server.
#[derive(Debug, Clone)]
pub struct HostOutcome {
    pub host: &'static str,
    pub error: Option<String>,
}

/// The result of the registration at open, kept for the status command.
#[derive(Debug, Clone)]
pub struct RegistrationRecord {
    pub root: PathBuf,
    pub command: String,
    pub hosts: Vec<HostOutcome>,
}

/// The record of the last workspace that the app opened.
#[derive(Default)]
pub struct McpRegistrationStore(Mutex<Option<RegistrationRecord>>);

impl McpRegistrationStore {
    pub fn set(&self, record: RegistrationRecord) {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(record);
    }

    /// The record, when it is the record of `root`.
    pub fn for_root(&self, root: &Path) -> Option<RegistrationRecord> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .filter(|record| same_directory(&record.root, root))
    }
}

fn same_directory(left: &Path, right: &Path) -> bool {
    left == right
        || match (left.canonicalize(), right.canonicalize()) {
            (Ok(left), Ok(right)) => left == right,
            _ => false,
        }
}

/// Write the two registration files of the supported hosts (#31) into `dir`
/// with `--root` at `root`: `.mcp.json` for Claude Code, `.codex/config.toml`
/// plus the Codex trust entry for Codex. Best-effort: a failure is reported
/// in the outcome and never stops the open of a workspace.
pub fn register_host_files(dir: &Path, root: &Path, mcp_command: &str) -> Vec<HostOutcome> {
    let claude = mcp_registration::register_mcp_server_in(dir, mcp_command, root)
        .err()
        .map(|error| error.to_string());
    let codex = codex_registration::register_codex_mcp_server_in(dir, mcp_command, root)
        .err()
        .map(|error| error.to_string())
        .or_else(|| {
            codex_registration::ensure_codex_workspace_trusted(dir)
                .err()
                .map(|error| format!("the Codex trust entry was not written: {error}"))
        });
    vec![
        HostOutcome {
            host: "claude-code",
            error: claude,
        },
        HostOutcome {
            host: "codex",
            error: codex,
        },
    ]
}

// ─── Status ──────────────────────────────────────────────────────

/// Compute the status of `root`. `alive` says whether a process id is a
/// running process; a test gives its own answer.
pub fn status(
    root: &Path,
    record: Option<&RegistrationRecord>,
    alive: impl Fn(u32) -> bool,
) -> McpStatus {
    let command = record
        .map(|record| record.command.clone())
        .unwrap_or_else(|| mcp_registration::resolve_mcp_command_for_root(root));
    // The `--root` argument is compared as the app wrote it.
    let root_arg = record
        .map(|record| record.root.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.to_string_lossy().into_owned());
    let command_resolves = command_resolves(&command);

    let hosts: Vec<McpHostRegistration> = [
        ("claude-code", CLAUDE_FILE),
        ("codex", CODEX_PROJECT_CONFIG_PATH),
    ]
    .into_iter()
    .map(|(host, file)| {
        let failure = record
            .and_then(|record| record.hosts.iter().find(|outcome| outcome.host == host))
            .and_then(|outcome| outcome.error.clone());
        let (state, detail) = match failure {
            Some(error) => (McpHostFileState::Failed, Some(error)),
            None => match drift(root, host, &command, &root_arg) {
                Some(detail) => (McpHostFileState::Drifted, Some(detail)),
                None => (McpHostFileState::Written, None),
            },
        };
        McpHostRegistration {
            host: host.into(),
            file: file.into(),
            state,
            detail,
        }
    })
    .collect();

    let mut problems = Vec::new();
    if !command_resolves {
        problems.push(format!(
            "The command `{command}` does not resolve to an executable."
        ));
    }
    for host in &hosts {
        if let Some(detail) = &host.detail {
            let verb = match host.state {
                McpHostFileState::Failed => "was not written",
                _ => "changed after the app wrote it",
            };
            problems.push(format!("{} {verb}: {detail}", host.file));
        }
    }

    let written = hosts
        .iter()
        .filter(|host| host.state == McpHostFileState::Written)
        .count();
    let registration = if !command_resolves || written == 0 {
        McpRegistrationState::Missing
    } else if written < hosts.len() {
        McpRegistrationState::Degraded
    } else {
        McpRegistrationState::Registered
    };

    McpStatus {
        registration,
        command,
        command_resolves,
        hosts,
        problems,
        connections: read_connections(root, alive),
    }
}

/// An absolute command must be a file. A bare name must be on `PATH`.
fn command_resolves(command: &str) -> bool {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return false;
    }
    if Path::new(trimmed).is_file() {
        return true;
    }
    let is_bare_name = !trimmed.contains(['/', '\\']);
    is_bare_name && command_on_path(trimmed).is_some()
}

/// Why the entry on disk is not the entry that the app wrote, or `None`
/// when it is. Only the `lmbrain-lite` entry is compared: the other keys of
/// the two files belong to the operator.
fn drift(root: &Path, host: &str, command: &str, root_arg: &str) -> Option<String> {
    let file = if host == "codex" {
        CODEX_PROJECT_CONFIG_PATH
    } else {
        CLAUDE_FILE
    };
    let Ok(text) = std::fs::read_to_string(root.join(file)) else {
        return Some("the file is not there".into());
    };
    let entry = if host == "codex" {
        codex_entry(&text)
    } else {
        claude_entry(&text)
    };
    let Some((found_command, found_args)) = entry else {
        return Some("the lmbrain-lite entry is not there".into());
    };
    if found_command != command {
        return Some(format!("the command is `{found_command}`"));
    }
    if found_args != ["--root", root_arg] {
        return Some("the --root argument is different".into());
    }
    None
}

fn claude_entry(text: &str) -> Option<(String, Vec<String>)> {
    let value: Value = serde_json::from_str(text).ok()?;
    let entry = value.get("mcpServers")?.get("lmbrain-lite")?;
    let command = entry.get("command")?.as_str()?.to_string();
    let args = entry
        .get("args")
        .and_then(Value::as_array)
        .map(|args| {
            args.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some((command, args))
}

fn codex_entry(text: &str) -> Option<(String, Vec<String>)> {
    let doc = text.parse::<DocumentMut>().ok()?;
    let entry = doc.get("mcp_servers")?.get("lmbrain-lite")?;
    let command = entry.get("command").and_then(Item::as_str)?.to_string();
    let args = entry
        .get("args")
        .and_then(Item::as_array)
        .map(|args| {
            args.iter()
                .filter_map(|arg| arg.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some((command, args))
}

// ─── Live presence ───────────────────────────────────────────────

/// Read the presence files of `root`. A file whose process is not alive is
/// deleted and left out: a sidecar that was killed cannot remove its own
/// file.
pub fn read_connections(root: &Path, alive: impl Fn(u32) -> bool) -> Vec<McpConnection> {
    let Ok(entries) = std::fs::read_dir(root.join(RUNTIME_DIR)) else {
        return Vec::new();
    };
    let mut connections = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        let is_presence_file = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("sidecar-") && name.ends_with(".json"));
        if !is_presence_file {
            continue;
        }
        // A file that does not parse is left alone: it is not ours to judge.
        let Some(connection) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| parse_connection(&text))
        else {
            continue;
        };
        if alive(connection.pid) {
            connections.push(connection);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
    connections.sort_by_key(|connection| (connection.started, connection.pid));
    connections
}

fn parse_connection(text: &str) -> Option<McpConnection> {
    let value: Value = serde_json::from_str(text).ok()?;
    let pid = u32::try_from(value.get("pid")?.as_u64()?).ok()?;
    let client = value.get("client");
    let text_of = |parent: Option<&Value>, key: &str| {
        parent
            .and_then(|parent| parent.get(key))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let client_name = text_of(client, "name");
    let last_call = value.get("last_call");
    Some(McpConnection {
        pid,
        host: host_of_client(client_name.as_deref()).into(),
        client_name,
        client_version: text_of(client, "version"),
        started: value.get("started").and_then(Value::as_u64).unwrap_or(0),
        last_tool: text_of(last_call, "tool"),
        last_call: last_call
            .and_then(|call| call.get("at"))
            .and_then(Value::as_u64),
    })
}

/// The host behind an MCP client name. Claude Code gives `claude-code`,
/// Codex gives `codex-mcp-client`.
fn host_of_client(name: Option<&str>) -> &'static str {
    let name = name.unwrap_or_default().to_ascii_lowercase();
    if name.contains("claude") {
        "claude-code"
    } else if name.contains("codex") {
        "codex"
    } else {
        "unknown"
    }
}

/// Whether a process with this id runs now.
#[cfg(windows)]
pub fn pid_alive(pid: u32) -> bool {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit_handle: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, exit_code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;

    // SAFETY: the three calls take plain values and one pointer to a local
    // `u32`. The handle is closed before the function returns.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut exit_code = 0u32;
        let known = GetExitCodeProcess(process, &mut exit_code) != 0;
        CloseHandle(process);
        known && exit_code == STILL_ACTIVE
    }
}

/// Whether a process with this id runs now.
#[cfg(unix)]
pub fn pid_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // SAFETY: signal 0 sends nothing; it only checks the process.
    let result = unsafe { libc::kill(pid, 0) };
    // EPERM: the process is there, but it belongs to a different user.
    result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{
        codex_entry, codex_registration, host_of_client, mcp_registration, pid_alive,
        read_connections, status, HostOutcome, McpHostFileState, McpRegistrationState,
        McpRegistrationStore, RegistrationRecord, RUNTIME_DIR,
    };

    /// A workspace with the two files written for a command that is a file.
    fn registered() -> (tempfile::TempDir, RegistrationRecord) {
        let dir = tempfile::tempdir().unwrap();
        let command = dir.path().join("lmbrain-lite-mcp-test");
        fs::write(&command, "binary").unwrap();
        let command = command.to_string_lossy().into_owned();
        write_files(dir.path(), &command);
        let record = RegistrationRecord {
            root: dir.path().to_path_buf(),
            hosts: vec![
                HostOutcome {
                    host: "claude-code",
                    error: None,
                },
                HostOutcome {
                    host: "codex",
                    error: None,
                },
            ],
            command,
        };
        (dir, record)
    }

    /// The two project files only. `register_host_files` also writes the
    /// Codex trust entry of this machine, which a test must not touch.
    fn write_files(dir: &Path, command: &str) {
        mcp_registration::register_mcp_server_in(dir, command, dir).unwrap();
        codex_registration::register_codex_mcp_server_in(dir, command, dir).unwrap();
    }

    fn presence(root: &Path, pid: u32, body: &str) {
        let dir = root.join(RUNTIME_DIR);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("sidecar-{pid}.json")), body).unwrap();
    }

    #[test]
    fn two_written_files_and_a_real_command_are_registered() {
        let (dir, record) = registered();
        let status = status(dir.path(), Some(&record), |_| true);
        assert_eq!(status.registration, McpRegistrationState::Registered);
        assert!(status.command_resolves);
        assert!(status.problems.is_empty(), "{:?}", status.problems);
        assert_eq!(
            status
                .hosts
                .iter()
                .map(|host| host.host.as_str())
                .collect::<Vec<_>>(),
            ["claude-code", "codex"]
        );
        assert!(status.connections.is_empty());
    }

    #[test]
    fn a_failed_host_is_degraded_with_its_reason() {
        let (dir, mut record) = registered();
        record.hosts[1] = HostOutcome {
            host: "codex",
            error: Some("access denied".into()),
        };
        let status = status(dir.path(), Some(&record), |_| true);
        assert_eq!(status.registration, McpRegistrationState::Degraded);
        assert_eq!(status.hosts[1].state, McpHostFileState::Failed);
        assert_eq!(
            status.problems,
            [".codex/config.toml was not written: access denied"]
        );
    }

    #[test]
    fn a_file_that_changed_after_the_write_is_degraded() {
        let (dir, record) = registered();
        fs::write(
            dir.path().join(".mcp.json"),
            r#"{"mcpServers":{"lmbrain-lite":{"command":"other","args":[]}}}"#,
        )
        .unwrap();
        let drifted = status(dir.path(), Some(&record), |_| true);
        assert_eq!(drifted.registration, McpRegistrationState::Degraded);
        assert_eq!(drifted.hosts[0].state, McpHostFileState::Drifted);
        assert_eq!(
            drifted.hosts[0].detail.as_deref(),
            Some("the command is `other`")
        );

        fs::remove_file(dir.path().join(".codex/config.toml")).unwrap();
        fs::remove_file(dir.path().join(".mcp.json")).unwrap();
        let gone = status(dir.path(), Some(&record), |_| true);
        assert_eq!(gone.registration, McpRegistrationState::Missing);
    }

    #[test]
    fn a_command_that_does_not_resolve_is_missing() {
        let (dir, mut record) = registered();
        record.command = dir.path().join("not-there").to_string_lossy().into_owned();
        write_files(dir.path(), &record.command);
        let status = status(dir.path(), Some(&record), |_| true);
        assert_eq!(status.registration, McpRegistrationState::Missing);
        assert!(!status.command_resolves);
        assert!(status.problems[0].contains("does not resolve"));
    }

    #[test]
    fn the_store_gives_the_record_only_for_its_workspace() {
        let (dir, record) = registered();
        let other = tempfile::tempdir().unwrap();
        let store = McpRegistrationStore::default();
        store.set(record);
        assert!(store.for_root(dir.path()).is_some());
        assert!(store.for_root(other.path()).is_none());
    }

    #[test]
    fn connections_carry_the_host_and_the_last_call() {
        let dir = tempfile::tempdir().unwrap();
        presence(
            dir.path(),
            20,
            r#"{"pid":20,"started":200,"client":{"name":"codex-mcp-client","version":"0.144.1"},"last_call":null}"#,
        );
        presence(
            dir.path(),
            10,
            r#"{"pid":10,"started":100,"client":{"name":"claude-code","version":"2.1.0"},"last_call":{"tool":"lite_context","at":150}}"#,
        );
        let connections = read_connections(dir.path(), |_| true);
        assert_eq!(connections.len(), 2);
        assert_eq!(connections[0].pid, 10);
        assert_eq!(connections[0].host, "claude-code");
        assert_eq!(connections[0].last_tool.as_deref(), Some("lite_context"));
        assert_eq!(connections[0].last_call, Some(150));
        assert_eq!(connections[1].host, "codex");
        assert_eq!(connections[1].client_version.as_deref(), Some("0.144.1"));
        assert_eq!(connections[1].last_tool, None);
    }

    #[test]
    fn a_stale_pid_is_dropped_and_its_file_deleted() {
        let dir = tempfile::tempdir().unwrap();
        presence(
            dir.path(),
            10,
            r#"{"pid":10,"started":100,"client":null,"last_call":null}"#,
        );
        presence(
            dir.path(),
            11,
            r#"{"pid":11,"started":101,"client":null,"last_call":null}"#,
        );
        presence(dir.path(), 12, "{ half a file");
        fs::write(dir.path().join(RUNTIME_DIR).join(".gitignore"), "*\n").unwrap();

        let connections = read_connections(dir.path(), |pid| pid == 11);
        assert_eq!(connections.iter().map(|c| c.pid).collect::<Vec<_>>(), [11]);
        assert_eq!(connections[0].host, "unknown");
        let runtime = dir.path().join(RUNTIME_DIR);
        assert!(!runtime.join("sidecar-10.json").exists());
        assert!(runtime.join("sidecar-11.json").exists());
        // A file that does not parse and a file with a different name stay.
        assert!(runtime.join("sidecar-12.json").exists());
        assert!(runtime.join(".gitignore").exists());
    }

    #[test]
    fn no_runtime_folder_means_no_connection() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read_connections(dir.path(), |_| true).is_empty());
    }

    #[test]
    fn client_names_map_to_hosts() {
        assert_eq!(host_of_client(Some("claude-code")), "claude-code");
        assert_eq!(host_of_client(Some("Claude Code")), "claude-code");
        assert_eq!(host_of_client(Some("codex-mcp-client")), "codex");
        assert_eq!(host_of_client(Some("inspector")), "unknown");
        assert_eq!(host_of_client(None), "unknown");
    }

    #[test]
    fn codex_entry_reads_the_command_and_the_arguments() {
        let entry = codex_entry(
            "[mcp_servers.lmbrain-lite]\ncommand = \"bin\"\nargs = [\"--root\", \"/ws\"]\n",
        );
        assert_eq!(
            entry,
            Some(("bin".into(), vec!["--root".into(), "/ws".into()]))
        );
        assert_eq!(codex_entry("[mcp_servers.other]\ncommand = \"x\"\n"), None);
    }

    #[test]
    fn this_process_is_alive_and_a_finished_child_is_not() {
        assert!(pid_alive(std::process::id()));

        let mut child = if cfg!(windows) {
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", "exit 0"]);
            command
        } else {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", "exit 0"]);
            command
        }
        .spawn()
        .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert!(!pid_alive(pid));
    }
}
