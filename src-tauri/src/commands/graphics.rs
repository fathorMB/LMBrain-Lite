//! The "Reduce GPU use" setting (#89).
//!
//! The page applies its part of the setting immediately. The web view reads
//! its arguments only when it starts, thus the app must know the setting
//! before it makes the window. For this reason the value is in a file of the
//! app data directory and not in the storage of the page.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{App, Manager, Runtime, WebviewWindow, WebviewWindowBuilder};

/// The arguments of WebView2 without GPU. Tauri replaces the default arguments
/// of wry with these, so the first two are the defaults of wry 0.55. Compare
/// them with `webview2/mod.rs` of wry after an update.
const NO_GPU_ARGUMENTS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --disable-gpu";

/// A browser process keeps this file of the web view profile open while it
/// runs. WebView2 does not open a second window of the profile with other
/// arguments: the start of the app then stops without a window.
const PROFILE_LOCK: &str = "EBWebView/lockfile";
/// After a restart, the earlier browser process needs a moment to stop.
const LOCK_ATTEMPTS: u32 = 20;
const LOCK_RETRY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
struct StoredGraphics {
    #[serde(default)]
    reduce_gpu: bool,
    /// How the last web view started. A second instance of the app must start
    /// in the same way while the first one runs.
    #[serde(default)]
    web_view_without_gpu: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct GraphicsSettings {
    pub reduce_gpu: bool,
    /// The web view of this platform can start without the GPU.
    pub web_view_supported: bool,
    /// The web view runs with other arguments than the setting asks for.
    pub restart_required: bool,
}

/// Machine-local, like the other preferences: never written into the kit.
pub struct GraphicsService {
    stored: Mutex<StoredGraphics>,
    path: PathBuf,
}

impl GraphicsService {
    /// A missing or damaged file gives the default and never stops the start.
    pub fn initialize(app_data_dir: &Path) -> Self {
        let path = app_data_dir.join("lmbrain").join("graphics.json");
        let stored = fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default();
        Self {
            stored: Mutex::new(stored),
            path,
        }
    }

    fn stored(&self) -> StoredGraphics {
        *self.stored.lock().expect("graphics settings lock poisoned")
    }

    pub fn settings(&self) -> GraphicsSettings {
        let stored = self.stored();
        let web_view_supported = cfg!(windows);
        GraphicsSettings {
            reduce_gpu: stored.reduce_gpu,
            web_view_supported,
            restart_required: web_view_supported
                && stored.reduce_gpu != stored.web_view_without_gpu,
        }
    }

    pub fn set_reduce_gpu(&self, enabled: bool) -> Result<GraphicsSettings, String> {
        self.store(StoredGraphics {
            reduce_gpu: enabled,
            ..self.stored()
        })?;
        Ok(self.settings())
    }

    /// Select how the web view of this run starts, and record it. `in_use`
    /// tells if a browser process has the profile of the web view open.
    fn select_web_view(&self, in_use: impl Fn() -> bool, wait: impl Fn()) -> bool {
        let stored = self.stored();
        let wanted = cfg!(windows) && stored.reduce_gpu;
        if wanted == stored.web_view_without_gpu {
            return wanted;
        }
        for _ in 0..LOCK_ATTEMPTS {
            if !in_use() {
                let next = StoredGraphics {
                    web_view_without_gpu: wanted,
                    ..stored
                };
                if let Err(error) = self.store(next) {
                    log::warn!("{error}");
                    *self.stored.lock().expect("graphics settings lock poisoned") = next;
                }
                return wanted;
            }
            wait();
        }
        // A second instance of the app runs: start like that one.
        stored.web_view_without_gpu
    }

    fn store(&self, next: StoredGraphics) -> Result<(), String> {
        let content = serde_json::to_string_pretty(&next)
            .map_err(|error| format!("Cannot serialize graphics preferences: {error}"))?;
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)
                .map_err(|error| format!("Cannot create settings directory: {error}"))?;
        }
        fs::write(&self.path, content)
            .map_err(|error| format!("Cannot write graphics preferences: {error}"))?;
        *self.stored.lock().expect("graphics settings lock poisoned") = next;
        Ok(())
    }
}

/// True when a process has the lock file open. Windows then refuses the open.
/// A file that is not there has no process.
fn lock_in_use(lock: &Path) -> bool {
    match fs::OpenOptions::new().write(true).open(lock) {
        Ok(_) => false,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Make the main window of `tauri.conf.json`, which has `create: false`, with
/// the arguments of the setting.
pub fn create_main_window<R: Runtime>(
    app: &App<R>,
    graphics: &GraphicsService,
) -> tauri::Result<WebviewWindow<R>> {
    let config = app
        .config()
        .app
        .windows
        .first()
        .expect("tauri.conf.json declares the main window");
    let lock = app.path().app_local_data_dir()?.join(PROFILE_LOCK);
    let without_gpu =
        graphics.select_web_view(|| lock_in_use(&lock), || std::thread::sleep(LOCK_RETRY));
    let mut builder = WebviewWindowBuilder::from_config(app, config)?;
    if without_gpu {
        builder = builder.additional_browser_args(NO_GPU_ARGUMENTS);
    }
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_off_by_default_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let service = GraphicsService::initialize(dir.path());
        assert!(!service.settings().reduce_gpu);
        assert!(!service.select_web_view(|| false, || ()));
        assert!(!service.settings().restart_required);

        let changed = service.set_reduce_gpu(true).unwrap();
        assert!(changed.reduce_gpu);
        assert_eq!(changed.restart_required, cfg!(windows));

        let next = GraphicsService::initialize(dir.path());
        assert!(next.settings().reduce_gpu);
        assert_eq!(next.select_web_view(|| false, || ()), cfg!(windows));
        assert!(!next.settings().restart_required);
        let off = next.set_reduce_gpu(false).unwrap();
        assert_eq!(off.restart_required, cfg!(windows));
    }

    #[cfg(windows)]
    #[test]
    fn the_web_view_waits_for_the_profile_of_the_earlier_run() {
        use std::cell::Cell;

        let dir = tempfile::tempdir().unwrap();
        let service = GraphicsService::initialize(dir.path());
        service.set_reduce_gpu(true).unwrap();
        let left = Cell::new(3);
        let selected = service.select_web_view(|| left.get() > 0, || left.set(left.get() - 1));
        assert!(selected);
        assert_eq!(left.get(), 0);
    }

    #[cfg(windows)]
    #[test]
    fn a_second_instance_starts_like_the_first_one() {
        let dir = tempfile::tempdir().unwrap();
        let service = GraphicsService::initialize(dir.path());
        service.set_reduce_gpu(true).unwrap();
        assert!(!service.select_web_view(|| true, || ()));
        assert!(service.settings().restart_required);
    }

    #[cfg(windows)]
    #[test]
    fn an_open_lock_file_is_in_use() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("lockfile");
        assert!(!lock_in_use(&lock));
        let held = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(&lock)
            .unwrap();
        assert!(lock_in_use(&lock));
        drop(held);
        assert!(!lock_in_use(&lock));
    }

    #[test]
    fn a_damaged_file_gives_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("lmbrain").join("graphics.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        for content in ["", "{", "[]", r#"{"reduce_gpu":"yes"}"#] {
            fs::write(&file, content).unwrap();
            assert!(
                !GraphicsService::initialize(dir.path())
                    .settings()
                    .reduce_gpu
            );
        }
    }

    #[test]
    fn the_arguments_keep_the_defaults_of_wry() {
        for argument in [
            "--disable-gpu",
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
            "--autoplay-policy=no-user-gesture-required",
        ] {
            assert!(NO_GPU_ARGUMENTS.split(' ').any(|part| part == argument));
        }
    }

    /// The setup makes the window. A window that Tauri makes first has no
    /// arguments, and a second one with the same label fails.
    #[test]
    fn tauri_does_not_make_the_window_itself() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let windows = config["app"]["windows"].as_array().unwrap();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0]["create"], false);
    }
}
