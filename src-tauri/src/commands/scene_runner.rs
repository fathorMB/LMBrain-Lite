//! Launch the test scenes of a gamedev project (#82).
//!
//! The app runs only the launch command that `scenes.md` gives for the scene.
//! The page sends the scene name, never a command. A second instance starts
//! only after the operator confirms it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use serde::Serialize;
use ts_rs::TS;

use crate::commands::harnesses::{configure_process_group, terminate_process_tree};

/// The tail of the output that the app keeps for each run.
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SceneRun {
    pub id: u32,
    pub scene: String,
    pub command: String,
    pub pid: u32,
    pub started: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    /// The newest output of the process, stdout and stderr together.
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SceneLaunchResult {
    /// The started run. `None` when the launch needs a confirmation.
    pub run: Option<SceneRun>,
    /// Why a confirmation is necessary: the editor or the game is open.
    pub warnings: Vec<String>,
}

struct RunSlot {
    id: u32,
    root: PathBuf,
    scene: String,
    command: String,
    pid: u32,
    started: String,
    child: Option<Child>,
    exit_code: Option<i32>,
    output: Arc<Mutex<Vec<u8>>>,
}

impl RunSlot {
    fn refresh(&mut self) {
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.exit_code = status.code();
                    self.child = None;
                }
                Ok(None) => {}
                Err(_) => self.child = None,
            }
        }
    }

    fn view(&self) -> SceneRun {
        let output = self
            .output
            .lock()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default();
        SceneRun {
            id: self.id,
            scene: self.scene.clone(),
            command: self.command.clone(),
            pid: self.pid,
            started: self.started.clone(),
            running: self.child.is_some(),
            exit_code: self.exit_code,
            output,
        }
    }
}

#[derive(Default)]
struct RunnerState {
    next_id: u32,
    runs: Vec<RunSlot>,
}

#[derive(Clone, Default)]
pub struct SceneRunner {
    state: Arc<Mutex<RunnerState>>,
}

fn append_output(buffer: &Arc<Mutex<Vec<u8>>>, bytes: &[u8]) {
    if let Ok(mut output) = buffer.lock() {
        output.extend_from_slice(bytes);
        if output.len() > MAX_OUTPUT_BYTES {
            let excess = output.len() - MAX_OUTPUT_BYTES;
            output.drain(..excess);
        }
    }
}

fn pump<R: Read + Send + 'static>(mut reader: R, buffer: Arc<Mutex<Vec<u8>>>) {
    thread::spawn(move || {
        let mut chunk = [0_u8; 4096];
        loop {
            match reader.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(read) => append_output(&buffer, &chunk[..read]),
            }
        }
    });
}

/// The shell command line for a `scenes.md` command.
#[cfg(windows)]
fn shell_command(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut shell = Command::new("cmd");
    // `/S` keeps the quotes of the command as `scenes.md` writes them.
    shell.raw_arg(format!("/D /S /C \"{command}\""));
    shell
}

/// The shell command line for a `scenes.md` command.
#[cfg(not(windows))]
fn shell_command(command: &str) -> Command {
    let mut shell = Command::new("sh");
    shell.args(["-c", command]);
    shell
}

/// Signs that the engine editor is open on this project outside the app.
fn editor_warnings(root: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut candidates = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root) {
        candidates.extend(
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir()),
        );
    }
    for directory in candidates {
        if directory.join("Temp").join("UnityLockfile").is_file() {
            let shown = directory
                .strip_prefix(root)
                .ok()
                .filter(|relative| !relative.as_os_str().is_empty())
                .map(|relative| relative.display().to_string())
                .unwrap_or_else(|| ".".into());
            warnings.push(format!(
                "The Unity editor can be open on this project: {shown}/Temp/UnityLockfile exists."
            ));
        }
    }
    warnings
}

impl SceneRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start the launch command of `scene`. Without `confirmed`, an open
    /// instance gives warnings and nothing starts.
    pub fn launch(
        &self,
        root: &Path,
        scene: &str,
        confirmed: bool,
    ) -> Result<SceneLaunchResult, String> {
        let command =
            lmbrain_core::scene_launch_command(root, scene).map_err(|error| error.to_string())?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| "The scene runner is not available".to_string())?;
        for slot in &mut state.runs {
            slot.refresh();
        }
        if !confirmed {
            let mut warnings: Vec<String> = state
                .runs
                .iter()
                .filter(|slot| slot.child.is_some() && slot.root == root)
                .map(|slot| {
                    format!(
                        "{} is still running from the app (process {}).",
                        slot.scene, slot.pid
                    )
                })
                .collect();
            warnings.extend(editor_warnings(root));
            if !warnings.is_empty() {
                return Ok(SceneLaunchResult {
                    run: None,
                    warnings,
                });
            }
        }
        let mut process = shell_command(&command);
        process
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_process_group(&mut process);
        let mut child = process
            .spawn()
            .map_err(|error| format!("Unable to start the launch command of {scene}: {error}"))?;
        let output = Arc::new(Mutex::new(Vec::new()));
        if let Some(stdout) = child.stdout.take() {
            pump(stdout, output.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            pump(stderr, output.clone());
        }
        state.next_id += 1;
        let slot = RunSlot {
            id: state.next_id,
            root: root.to_path_buf(),
            scene: scene.to_string(),
            command,
            pid: child.id(),
            started: chrono::Local::now().to_rfc3339(),
            child: Some(child),
            exit_code: None,
            output,
        };
        let view = slot.view();
        // Keep the running instances and the newest finished run of each scene.
        state
            .runs
            .retain(|other| other.child.is_some() || other.scene != scene || other.root != root);
        state.runs.push(slot);
        Ok(SceneLaunchResult {
            run: Some(view),
            warnings: Vec::new(),
        })
    }

    /// The runs that the app started in this workspace.
    pub fn runs(&self, root: &Path) -> Result<Vec<SceneRun>, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "The scene runner is not available".to_string())?;
        for slot in &mut state.runs {
            slot.refresh();
        }
        Ok(state
            .runs
            .iter()
            .filter(|slot| slot.root == root)
            .map(RunSlot::view)
            .collect())
    }

    pub fn stop(&self, root: &Path, id: u32) -> Result<SceneRun, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "The scene runner is not available".to_string())?;
        let slot = state
            .runs
            .iter_mut()
            .find(|slot| slot.id == id && slot.root == root)
            .ok_or_else(|| format!("No scene run {id}"))?;
        if let Some(mut child) = slot.child.take() {
            terminate_process_tree(&mut child);
            slot.exit_code = child.wait().ok().and_then(|status| status.code());
        }
        Ok(slot.view())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use super::*;

    fn workspace(command: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".lmbrain-lite")).unwrap();
        fs::write(
            dir.path().join(".lmbrain-lite/scenes.md"),
            format!(
                "| Scene | Purpose | Launch command |\n| --- | --- | --- |\n| Lab | Test | `{command}` |\n| Empty | Test | `replace-with-launch-command` |\n"
            ),
        )
        .unwrap();
        dir
    }

    fn wait_finished(runner: &SceneRunner, dir: &Path) -> SceneRun {
        let started = Instant::now();
        loop {
            let run = runner.runs(dir).unwrap().pop().unwrap();
            if !run.running || started.elapsed() > Duration::from_secs(20) {
                // The reader threads can lag behind the exit.
                thread::sleep(Duration::from_millis(200));
                return runner.runs(dir).unwrap().pop().unwrap();
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn launch_runs_the_scene_command_and_keeps_its_output() {
        let dir = workspace("echo scene-ready");
        let runner = SceneRunner::new();
        let result = runner.launch(dir.path(), "Lab", false).unwrap();
        assert!(result.warnings.is_empty());
        assert_eq!(result.run.unwrap().command, "echo scene-ready");
        let run = wait_finished(&runner, dir.path());
        assert!(!run.running);
        assert_eq!(run.exit_code, Some(0));
        assert!(run.output.contains("scene-ready"), "{}", run.output);
    }

    #[test]
    fn launch_refuses_a_scene_without_a_command_or_not_in_the_file() {
        let dir = workspace("echo x");
        let runner = SceneRunner::new();
        assert!(runner.launch(dir.path(), "Empty", false).is_err());
        assert!(runner.launch(dir.path(), "echo pwned", false).is_err());
        assert!(runner.runs(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn second_instance_needs_a_confirmation() {
        let command = if cfg!(windows) {
            "ping -n 30 127.0.0.1"
        } else {
            "sleep 30"
        };
        let dir = workspace(command);
        let runner = SceneRunner::new();
        let first = runner
            .launch(dir.path(), "Lab", false)
            .unwrap()
            .run
            .unwrap();
        let second = runner.launch(dir.path(), "Lab", false).unwrap();
        assert!(second.run.is_none());
        assert!(second.warnings[0].contains("still running"));
        assert_eq!(runner.runs(dir.path()).unwrap().len(), 1);
        let confirmed = runner.launch(dir.path(), "Lab", true).unwrap();
        assert!(confirmed.run.is_some());
        assert_eq!(runner.runs(dir.path()).unwrap().len(), 2);
        for run in runner.runs(dir.path()).unwrap() {
            let stopped = runner.stop(dir.path(), run.id).unwrap();
            assert!(!stopped.running);
        }
        assert_eq!(first.scene, "Lab");
    }

    #[test]
    fn an_open_unity_editor_gives_a_warning() {
        let dir = workspace("echo x");
        fs::create_dir_all(dir.path().join("game/Temp")).unwrap();
        fs::write(dir.path().join("game/Temp/UnityLockfile"), "").unwrap();
        let runner = SceneRunner::new();
        let result = runner.launch(dir.path(), "Lab", false).unwrap();
        assert!(result.run.is_none());
        assert!(result.warnings[0].contains("UnityLockfile"));
    }
}
