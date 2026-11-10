//! The presence file of a running sidecar (#32).
//!
//! Each sidecar writes `.lmbrain-lite/runtime/sidecar-<pid>.json` when it
//! starts and deletes it when its host closes stdin. The desktop app reads
//! the folder to show which hosts are connected. The file is a signal for
//! the app only: no tool reads it, and it is never versioned.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Value};

/// The folder of the presence files, relative to the workspace root.
pub const RUNTIME_DIR: &str = ".lmbrain-lite/runtime";

/// The shortest time between two writes caused by tool calls.
pub const LAST_CALL_INTERVAL: Duration = Duration::from_secs(5);

/// The name of the presence file for a process id.
pub fn presence_file_name(pid: u32) -> String {
    format!("sidecar-{pid}.json")
}

/// The presence of one sidecar process. Dropping it deletes the file.
pub struct Presence {
    /// `None` when the workspace has no `.lmbrain-lite/`: the sidecar does
    /// not create a kit folder only to report itself.
    path: Option<PathBuf>,
    pid: u32,
    started: u64,
    client: Option<(String, Option<String>)>,
    last_call: Option<(String, u64)>,
    last_write: Option<Instant>,
    interval: Duration,
}

impl Presence {
    /// Write the presence file of this process.
    pub fn start(root: &Path) -> Self {
        Self::start_with(root, std::process::id(), LAST_CALL_INTERVAL)
    }

    /// As [`Presence::start`], with the process id and the write interval
    /// given by the caller.
    pub fn start_with(root: &Path, pid: u32, interval: Duration) -> Self {
        let path = root
            .join(".lmbrain-lite")
            .is_dir()
            .then(|| root.join(RUNTIME_DIR).join(presence_file_name(pid)));
        let mut presence = Presence {
            path,
            pid,
            started: unix_now(),
            client: None,
            last_call: None,
            last_write: None,
            interval,
        };
        presence.write();
        presence
    }

    /// The path of the presence file, when the workspace has a kit.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Record what a request says about the connection. `initialize` gives
    /// the client and is written immediately. A tool call is written at most
    /// once in each interval, so a busy agent does not cause a write for
    /// each call.
    pub fn observe(&mut self, request: &Value) {
        match request.get("method").and_then(Value::as_str) {
            Some("initialize") => {
                let info = request
                    .get("params")
                    .and_then(|params| params.get("clientInfo"));
                let name = info
                    .and_then(|info| info.get("name"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if let Some(name) = name {
                    let version = info
                        .and_then(|info| info.get("version"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    self.client = Some((name, version));
                }
                self.write();
            }
            Some("tools/call") => {
                let tool = request
                    .get("params")
                    .and_then(|params| params.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string();
                self.last_call = Some((tool, unix_now()));
                if self.write_is_due() {
                    self.write();
                }
            }
            _ => {
                // A kit migration replaces `.lmbrain-lite/` completely. Put
                // the file back when it is gone.
                if self.path.as_deref().is_some_and(|path| !path.exists()) {
                    self.write();
                }
            }
        }
    }

    fn write_is_due(&self) -> bool {
        let file_is_gone = self.path.as_deref().is_some_and(|path| !path.exists());
        let interval_is_over = match self.last_write {
            Some(last) => last.elapsed() >= self.interval,
            None => true,
        };
        file_is_gone || interval_is_over
    }

    fn record(&self) -> Value {
        json!({
            "pid": self.pid,
            "started": self.started,
            "client": self.client.as_ref().map(|(name, version)| json!({
                "name": name,
                "version": version,
            })),
            "last_call": self.last_call.as_ref().map(|(tool, at)| json!({
                "tool": tool,
                "at": at,
            })),
        })
    }

    /// Best-effort: a presence file that cannot be written never stops a
    /// tool call.
    fn write(&mut self) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let Some(dir) = path.parent() else {
            return;
        };
        if fs::create_dir_all(dir).is_err() {
            return;
        }
        // The folder ignores itself, so a project with an older kit
        // `.gitignore` does not commit a presence file.
        let ignore = dir.join(".gitignore");
        if !ignore.exists() {
            let _ = fs::write(&ignore, "*\n");
        }
        // Write and rename: the app never reads half a file.
        let temp = path.with_extension("json.tmp");
        if fs::write(&temp, self.record().to_string()).is_ok() && fs::rename(&temp, path).is_ok() {
            self.last_write = Some(Instant::now());
        } else {
            let _ = fs::remove_file(&temp);
        }
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        if let Some(path) = self.path.as_deref() {
            let _ = fs::remove_file(path);
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, time::Duration};

    use serde_json::{json, Value};

    use super::{presence_file_name, Presence, RUNTIME_DIR};

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".lmbrain-lite")).unwrap();
        dir
    }

    fn read(path: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    fn call(tool: &str) -> Value {
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":tool,"arguments":{}}})
    }

    #[test]
    fn start_writes_the_file_and_drop_deletes_it() {
        let dir = workspace();
        let presence = Presence::start_with(dir.path(), 4242, Duration::ZERO);
        let path = dir.path().join(RUNTIME_DIR).join(presence_file_name(4242));
        assert_eq!(presence.path(), Some(path.as_path()));

        let record = read(&path);
        assert_eq!(record["pid"], 4242);
        assert!(record["started"].as_u64().unwrap() > 0);
        assert!(record["client"].is_null());
        assert!(record["last_call"].is_null());
        // The folder keeps itself out of git.
        assert_eq!(
            fs::read_to_string(dir.path().join(RUNTIME_DIR).join(".gitignore")).unwrap(),
            "*\n"
        );

        drop(presence);
        assert!(!path.exists());
    }

    #[test]
    fn initialize_records_the_client() {
        let dir = workspace();
        let mut presence = Presence::start_with(dir.path(), 7, Duration::from_secs(3600));
        presence.observe(&json!({
            "jsonrpc":"2.0","id":1,"method":"initialize",
            "params":{"clientInfo":{"name":"claude-code","version":"2.1.0"}}
        }));

        let record = read(presence.path().unwrap());
        assert_eq!(record["client"]["name"], "claude-code");
        assert_eq!(record["client"]["version"], "2.1.0");
    }

    #[test]
    fn tool_calls_are_written_at_most_once_in_each_interval() {
        let dir = workspace();
        let mut presence = Presence::start_with(dir.path(), 7, Duration::from_secs(3600));
        // The write at the start opened the interval: the call stays in memory.
        presence.observe(&call("lite_context"));
        assert!(read(presence.path().unwrap())["last_call"].is_null());

        let mut eager = Presence::start_with(dir.path(), 8, Duration::ZERO);
        eager.observe(&call("lite_context"));
        eager.observe(&call("lite_log"));
        let record = read(eager.path().unwrap());
        assert_eq!(record["last_call"]["tool"], "lite_log");
        assert!(record["last_call"]["at"].as_u64().unwrap() > 0);
    }

    #[test]
    fn a_deleted_file_comes_back_at_the_next_request() {
        let dir = workspace();
        let mut presence = Presence::start_with(dir.path(), 7, Duration::from_secs(3600));
        let path = presence.path().unwrap().to_path_buf();
        fs::remove_dir_all(dir.path().join(RUNTIME_DIR)).unwrap();

        presence.observe(&json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}));
        assert_eq!(read(&path)["pid"], 7);

        fs::remove_file(&path).unwrap();
        presence.observe(&call("lite_next"));
        assert_eq!(read(&path)["last_call"]["tool"], "lite_next");
    }

    #[test]
    fn a_workspace_without_a_kit_gets_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut presence = Presence::start_with(dir.path(), 7, Duration::ZERO);
        presence.observe(&call("lite_context"));
        assert!(presence.path().is_none());
        assert!(!dir.path().join(".lmbrain-lite").exists());
    }
}
