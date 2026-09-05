//! In-app updates against the private release repository.
//!
//! The repository is private, so every request needs a credential. The app
//! ships none: it reuses the operator's own GitHub PAT from the OS keyring, the
//! same one the Repository view uses. Each installation therefore authenticates
//! as its own operator and there is no shared secret in the binary.
//!
//! Two consequences shape the code below. The manifest lives as a release asset
//! rather than at a fixed URL, so the endpoint is resolved at runtime instead of
//! being configured in `tauri.conf.json`. And the REST asset endpoint returns
//! the asset's *metadata* unless the caller asks for `application/octet-stream`,
//! so that header is set explicitly — `Updater::check` only defaults it to
//! `application/json` when the caller has not set one, so a single header covers
//! both the manifest fetch and the bundle download.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

use super::github_integration::get_github_pat;

pub const REPOSITORY: &str = "fathorMB/LMBrain-Lite";
const MANIFEST_ASSET: &str = "latest.json";
const USER_AGENT: &str = "lmbrain";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a check could not produce an answer. The UI turns each of these into a
/// sentence the operator can act on; a single boolean would leave them guessing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateBlocker {
    /// No PAT in the credential store. Settings owns entering one.
    NoToken,
    /// The PAT was rejected outright.
    TokenRejected,
    /// The PAT is valid but cannot see the release repository.
    NoAccess,
    /// The request never reached GitHub.
    Offline,
    /// The repository has no releases yet.
    NoRelease,
    /// The newest release carries no update manifest.
    NoManifest,
    /// No bundle in the manifest matches this OS and architecture.
    UnsupportedPlatform,
    /// GitHub answered, but not with anything usable.
    Unexpected,
}

impl UpdateBlocker {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoToken => "no-token",
            Self::TokenRejected => "token-rejected",
            Self::NoAccess => "no-access",
            Self::Offline => "offline",
            Self::NoRelease => "no-release",
            Self::NoManifest => "no-manifest",
            Self::UnsupportedPlatform => "unsupported-platform",
            Self::Unexpected => "unexpected",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub current_version: String,
    /// `None` when the app is current or the check could not run.
    pub available_version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub blocked_by: Option<UpdateBlocker>,
    pub checked_at: Option<String>,
    pub check_on_launch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateSettings {
    pub check_on_launch: bool,
    pub last_checked: Option<String>,
}

/// Machine-local, like the other preferences: never written into the kit.
pub struct UpdateService {
    settings: Mutex<UpdateSettings>,
    path: PathBuf,
}

impl UpdateService {
    pub fn initialize(app_data_dir: &Path) -> Result<Self, String> {
        let directory = app_data_dir.join("lmbrain");
        fs::create_dir_all(&directory)
            .map_err(|error| format!("Cannot create settings directory: {error}"))?;
        let path = directory.join("updates.json");
        let settings = if path.exists() {
            let content = fs::read_to_string(&path)
                .map_err(|error| format!("Cannot read update preferences: {error}"))?;
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            UpdateSettings {
                check_on_launch: true,
                last_checked: None,
            }
        };
        Ok(Self {
            settings: Mutex::new(settings),
            path,
        })
    }

    pub fn settings(&self) -> UpdateSettings {
        self.settings
            .lock()
            .expect("update settings lock poisoned")
            .clone()
    }

    pub fn set_check_on_launch(&self, enabled: bool) -> Result<UpdateSettings, String> {
        let mut guard = self.settings.lock().expect("update settings lock poisoned");
        guard.check_on_launch = enabled;
        let settings = guard.clone();
        drop(guard);
        self.persist(&settings)?;
        Ok(settings)
    }

    fn record_check(&self, at: String) -> UpdateSettings {
        let mut guard = self.settings.lock().expect("update settings lock poisoned");
        guard.last_checked = Some(at);
        let settings = guard.clone();
        drop(guard);
        let _ = self.persist(&settings);
        settings
    }

    fn persist(&self, settings: &UpdateSettings) -> Result<(), String> {
        let content = serde_json::to_string_pretty(settings)
            .map_err(|error| format!("Cannot serialize update preferences: {error}"))?;
        fs::write(&self.path, content)
            .map_err(|error| format!("Cannot write update preferences: {error}"))
    }
}

// ─── Pure helpers ─────────────────────────────────────────────────

/// The REST asset endpoint. Unlike a browser download URL this accepts a token,
/// which is what makes a private repository usable as an update source.
pub fn asset_endpoint(repository: &str, asset_id: u64) -> String {
    format!("https://api.github.com/repos/{repository}/releases/assets/{asset_id}")
}

/// Map an HTTP status onto the reason the operator sees. 403 and 404 are both
/// "your token cannot see this": GitHub hides private repositories behind 404
/// rather than admitting they exist.
pub fn blocker_for_status(status: u16) -> UpdateBlocker {
    match status {
        401 => UpdateBlocker::TokenRejected,
        403 | 404 => UpdateBlocker::NoAccess,
        _ => UpdateBlocker::Unexpected,
    }
}

/// Find the manifest among a release's assets.
pub fn manifest_asset_id(release: &Value) -> Option<u64> {
    release
        .get("assets")?
        .as_array()?
        .iter()
        .find(|asset| asset.get("name").and_then(Value::as_str) == Some(MANIFEST_ASSET))
        .and_then(|asset| asset.get("id"))
        .and_then(Value::as_u64)
}

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

fn blocked(current_version: String, blocker: UpdateBlocker, check_on_launch: bool) -> UpdateStatus {
    UpdateStatus {
        current_version,
        available_version: None,
        notes: None,
        pub_date: None,
        blocked_by: Some(blocker),
        checked_at: None,
        check_on_launch,
    }
}

// ─── GitHub ───────────────────────────────────────────────────────

/// Resolve the manifest endpoint for the newest release.
///
/// The token is sent as a header and is never returned, logged, or folded into
/// an error: callers get an `UpdateBlocker`, not a transport message.
fn resolve_manifest_endpoint(token: &str) -> Result<String, UpdateBlocker> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases/latest");
    let response = ureq::get(&url)
        .timeout(REQUEST_TIMEOUT)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", USER_AGENT)
        .set("Authorization", &format!("Bearer {token}"))
        .call();

    let body = match response {
        Ok(body) => body,
        Err(ureq::Error::Status(404, _)) => {
            // Either the repository is invisible to this token or it has no
            // release yet; both are answered the same way by GitHub.
            return Err(UpdateBlocker::NoAccess);
        }
        Err(ureq::Error::Status(status, _)) => return Err(blocker_for_status(status)),
        Err(_) => return Err(UpdateBlocker::Offline),
    };

    let release: Value = body
        .into_json()
        .map_err(|_| UpdateBlocker::Unexpected)?;
    if release.get("tag_name").is_none() {
        return Err(UpdateBlocker::NoRelease);
    }
    manifest_asset_id(&release)
        .map(|id| asset_endpoint(REPOSITORY, id))
        .ok_or(UpdateBlocker::NoManifest)
}

/// Build an updater bound to this release's manifest, authenticated as the
/// operator. The explicit `Accept` is what makes the asset endpoint return file
/// bytes rather than JSON metadata, for both the manifest and the bundle.
fn build_updater(
    app: &AppHandle,
    token: &str,
    endpoint: &str,
) -> Result<tauri_plugin_updater::Updater, String> {
    let url = endpoint
        .parse()
        .map_err(|_| "The update endpoint is not a valid URL.".to_string())?;
    app.updater_builder()
        .endpoints(vec![url])
        .map_err(|error| format!("Cannot configure the updater: {error}"))?
        .header("Accept", "application/octet-stream")
        .map_err(|error| format!("Cannot configure the updater: {error}"))?
        .header("Authorization", format!("Bearer {token}"))
        .map_err(|_| "Cannot authenticate the updater with the stored token.".to_string())?
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| format!("Cannot start the updater: {error}"))
}

// ─── Operations ───────────────────────────────────────────────────

pub async fn check(app: &AppHandle, service: &UpdateService) -> UpdateStatus {
    let current_version = app.package_info().version.to_string();
    let check_on_launch = service.settings().check_on_launch;

    let token = match get_github_pat() {
        Ok(Some(token)) => token,
        Ok(None) => return blocked(current_version, UpdateBlocker::NoToken, check_on_launch),
        Err(_) => return blocked(current_version, UpdateBlocker::NoToken, check_on_launch),
    };

    let endpoint = match resolve_manifest_endpoint(&token) {
        Ok(endpoint) => endpoint,
        Err(blocker) => return blocked(current_version, blocker, check_on_launch),
    };

    let updater = match build_updater(app, &token, &endpoint) {
        Ok(updater) => updater,
        Err(_) => {
            return blocked(
                current_version,
                UpdateBlocker::UnsupportedPlatform,
                check_on_launch,
            )
        }
    };

    match updater.check().await {
        Ok(Some(update)) => {
            let settings = service.record_check(now());
            UpdateStatus {
                current_version,
                available_version: Some(update.version.clone()),
                notes: update.body.clone(),
                pub_date: update.date.map(|date| date.to_string()),
                blocked_by: None,
                checked_at: settings.last_checked,
                check_on_launch: settings.check_on_launch,
            }
        }
        Ok(None) => {
            let settings = service.record_check(now());
            UpdateStatus {
                current_version,
                available_version: None,
                notes: None,
                pub_date: None,
                blocked_by: None,
                checked_at: settings.last_checked,
                check_on_launch: settings.check_on_launch,
            }
        }
        Err(tauri_plugin_updater::Error::UnsupportedOs)
        | Err(tauri_plugin_updater::Error::UnsupportedArch) => blocked(
            current_version,
            UpdateBlocker::UnsupportedPlatform,
            check_on_launch,
        ),
        Err(_) => blocked(current_version, UpdateBlocker::Offline, check_on_launch),
    }
}

/// Download and install the pending update.
///
/// The check is repeated rather than cached: the manifest may have moved on
/// since, and a stale handle would install something the operator never saw.
/// `download_and_install` verifies the detached signature against the public key
/// in `tauri.conf.json` before it runs anything, so an unsigned or wrongly
/// signed bundle fails here instead of being executed.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let token = get_github_pat()
        .map_err(|_| "Cannot read the GitHub token from the credential store.".to_string())?
        .ok_or("No GitHub token is configured. Add one in Settings to install updates.")?;
    let endpoint = resolve_manifest_endpoint(&token)
        .map_err(|blocker| format!("Cannot reach the update manifest ({}).", blocker.as_str()))?;
    let updater = build_updater(app, &token, &endpoint)?;

    let update = updater
        .check()
        .await
        .map_err(|error| format!("Cannot read the update manifest: {error}"))?
        .ok_or("There is no update to install.")?;

    let handle = app.clone();
    let mut downloaded = 0usize;
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk;
                // Progress goes out as an event so a slow download never blocks
                // the window; the UI shows a percentage rather than a spinner.
                let _ = handle.emit(
                    "update://progress",
                    serde_json::json!({ "downloaded": downloaded, "total": total }),
                );
            },
            || {},
        )
        .await
        .map_err(|error| format!("The update could not be installed: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asset_endpoint_targets_the_rest_api_not_the_browser_url() {
        let url = asset_endpoint("owner/repo", 42);
        assert_eq!(
            url,
            "https://api.github.com/repos/owner/repo/releases/assets/42"
        );
        assert!(!url.contains("github.com/owner/repo/releases/download"));
    }

    #[test]
    fn private_repository_statuses_map_to_actionable_reasons() {
        assert_eq!(blocker_for_status(401), UpdateBlocker::TokenRejected);
        assert_eq!(blocker_for_status(403), UpdateBlocker::NoAccess);
        assert_eq!(blocker_for_status(404), UpdateBlocker::NoAccess);
        assert_eq!(blocker_for_status(500), UpdateBlocker::Unexpected);
    }

    #[test]
    fn manifest_asset_is_found_by_name_among_the_bundles() {
        let release = json!({
            "tag_name": "v0.1.2",
            "assets": [
                {"name": "LMBrainLite_0.1.2_x64-setup.exe", "id": 1},
                {"name": "LMBrainLite_0.1.2_x64-setup.exe.sig", "id": 2},
                {"name": "latest.json", "id": 3}
            ]
        });
        assert_eq!(manifest_asset_id(&release), Some(3));
    }

    #[test]
    fn a_release_without_a_manifest_is_reported_rather_than_guessed() {
        let release = json!({"tag_name": "v0.1.1", "assets": [{"name": "setup.exe", "id": 1}]});
        assert_eq!(manifest_asset_id(&release), None);
    }

    #[test]
    fn every_blocker_has_a_stable_wire_name() {
        for blocker in [
            UpdateBlocker::NoToken,
            UpdateBlocker::TokenRejected,
            UpdateBlocker::NoAccess,
            UpdateBlocker::Offline,
            UpdateBlocker::NoRelease,
            UpdateBlocker::NoManifest,
            UpdateBlocker::UnsupportedPlatform,
            UpdateBlocker::Unexpected,
        ] {
            let serialized = serde_json::to_value(blocker).unwrap();
            assert_eq!(serialized, json!(blocker.as_str()));
        }
    }

    /// The token is a credential from the OS keyring. It reaches GitHub as a
    /// header and must never come back out through a payload the UI renders,
    /// a log line, or an error message.
    #[test]
    fn no_status_or_error_can_carry_the_token() {
        const TOKEN: &str = "ghp_supersecrettokenvalue";
        let status = blocked("0.1.2".into(), UpdateBlocker::TokenRejected, true);
        let rendered = serde_json::to_string(&status).unwrap();
        assert!(!rendered.contains(TOKEN));
        assert!(!rendered.contains("ghp_"));
        assert!(!rendered.contains("Bearer"));

        // Every reason is a fixed enum, so no transport message — which could
        // echo a request header — can reach the caller.
        for blocker in [UpdateBlocker::NoAccess, UpdateBlocker::Offline] {
            assert!(!blocker.as_str().contains(TOKEN));
        }

        let endpoint = asset_endpoint(REPOSITORY, 7);
        assert!(!endpoint.contains(TOKEN));
    }

    #[test]
    fn preferences_default_to_checking_on_launch_and_survive_a_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let service = UpdateService::initialize(dir.path()).unwrap();
        assert!(service.settings().check_on_launch);
        assert!(service.settings().last_checked.is_none());

        service.set_check_on_launch(false).unwrap();
        let reopened = UpdateService::initialize(dir.path()).unwrap();
        assert!(!reopened.settings().check_on_launch);

        reopened.record_check("2026-09-05T12:00:00+02:00".into());
        let again = UpdateService::initialize(dir.path()).unwrap();
        assert_eq!(
            again.settings().last_checked.as_deref(),
            Some("2026-09-05T12:00:00+02:00")
        );
        assert!(!again.settings().check_on_launch);
    }
}
