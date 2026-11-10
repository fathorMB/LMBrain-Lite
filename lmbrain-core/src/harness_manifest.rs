use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const HARNESS_MANIFEST_PATH: &str = ".lmbrain-lite/HARNESSES.json";
pub const HARNESS_MANIFEST_SCHEMA_VERSION: u32 = 1;
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
const MAX_ENVIRONMENT_ENTRIES: usize = 64;
const MAX_VALUE_BYTES: usize = 4096;
const HARNESS_AUDIT_PATH: &str = ".lmbrain-lite/HARNESSES.audit.jsonl";
const HARNESS_LOCK_PATH: &str = ".lmbrain-lite/.harness-config.lock";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarnessManifest {
    pub schema_version: u32,
    #[serde(default)]
    pub hosts: BTreeMap<HarnessHost, HostConfiguration>,
}

/// The hosts LMBrain Lite configures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessHost {
    ClaudeCode,
    /// Back in 1.0.0 (#31) as a registered host: the app writes
    /// `.codex/config.toml` and probes the CLI, and starts nothing.
    Codex,
}

/// Hosts a previous LMBrain Lite release accepted in `HARNESSES.json` and a
/// later one dropped. A manifest still declaring one must fail with a named,
/// actionable error rather than a generic unknown-variant failure, because
/// validation stays strict and the operator has to know which section to
/// delete and why (#19).
pub const REMOVED_HARNESS_HOSTS: &[RemovedHarnessHost] = &[
    RemovedHarnessHost {
        key: "open-code",
        removed_in: "0.1.1",
        guidance: "LMBrain will not modify any existing opencode.json file.",
    },
    RemovedHarnessHost {
        key: "pi",
        removed_in: "0.2.0",
        guidance: "LMBrain Lite no longer writes .pi/mcp.json or installs the Pi MCP extension.",
    },
    RemovedHarnessHost {
        key: "diorama",
        removed_in: "1.0.0",
        guidance: "LMBrain Lite no longer starts agent sessions, so it has no diorama host to configure. The lmbrain-lite entry in .mcp.json stays.",
    },
];

/// The `browser_mcp` mode a previous release accepted and 1.0.0 dropped
/// together with the Browser page (#30). A manifest still declaring it fails
/// with a named, actionable error, as a removed host does.
pub const REMOVED_BROWSER_MCP_MODE: &str = "app-hosted";
const REMOVED_BROWSER_MCP_MODE_IN: &str = "1.0.0";

fn removed_browser_mode_issue(host: &str) -> HarnessValidationIssue {
    HarnessValidationIssue {
        path: format!("hosts.{host}.browser_mcp.mode"),
        message: format!(
            "browser_mcp mode '{REMOVED_BROWSER_MCP_MODE}' is no longer supported by LMBrain Lite (removed in {REMOVED_BROWSER_MCP_MODE_IN}). In .lmbrain-lite/HARNESSES.json, set `hosts.{host}.browser_mcp.mode` to \"isolated\" or delete the `hosts.{host}.browser_mcp` section; LMBrain Lite no longer starts a Chromium for the agent to attach to."
        ),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemovedHarnessHost {
    /// The manifest key under `hosts`.
    pub key: &'static str,
    /// The LMBrain Lite version that dropped the host.
    pub removed_in: &'static str,
    /// What the app stopped doing for the host, so the operator knows what is left on disk.
    pub guidance: &'static str,
}

impl RemovedHarnessHost {
    pub fn issue(&self) -> HarnessValidationIssue {
        HarnessValidationIssue {
            path: format!("hosts.{}", self.key),
            message: format!(
                "host '{}' is no longer supported by LMBrain Lite (removed in {}). Delete the `hosts.{}` section from .lmbrain-lite/HARNESSES.json; {}",
                self.key, self.removed_in, self.key, self.guidance
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct HostConfiguration {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub required_tools: BTreeSet<String>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lsp: Option<LspRequirement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser_mcp: Option<BrowserMcpCapability>,
}

/// Typed, allow-listed browser-tool capability (#86). The provider and mode
/// enums plus `deny_unknown_fields` are the schema boundary: no arbitrary
/// provider IDs, commands, arguments, URLs, environment variables, or
/// browser-profile paths can enter through this capability. Host adapters
/// derive the fixed command from the profile; they never serialize
/// agent-supplied strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrowserMcpCapability {
    pub provider: BrowserMcpProvider,
    pub mode: BrowserMcpMode,
    #[serde(default = "default_headed")]
    pub headed: bool,
}

fn default_headed() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserMcpProvider {
    Playwright,
}

/// `isolated`: the provider spawns its own throwaway Chromium. It is the only
/// mode; `app-hosted` went in 1.0.0 with the Browser page (#30).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserMcpMode {
    Isolated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LspRequirement {
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CapabilityState {
    Configured,
    PrerequisiteReady,
    Active,
    InactiveLazy,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HarnessValidationIssue {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkspaceIdentity {
    pub canonical_root: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HarnessManifestMutation {
    pub path: String,
    pub digest: String,
    pub workspace_fingerprint: String,
}

#[derive(Debug, Error)]
pub enum HarnessManifestError {
    #[error("harness manifest does not exist: {0}")]
    Missing(String),
    #[error("harness manifest path escapes the workspace: {0}")]
    UnsafePath(String),
    #[error("cannot read harness manifest: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid harness manifest JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid harness manifest: {0:?}")]
    Validation(Vec<HarnessValidationIssue>),
}

pub fn load_harness_manifest(root: &Path) -> Result<HarnessManifest, HarnessManifestError> {
    let canonical_root = root.canonicalize()?;
    let path = root.join(HARNESS_MANIFEST_PATH);
    let canonical_path = path
        .canonicalize()
        .map_err(|_| HarnessManifestError::Missing(path.display().to_string()))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(HarnessManifestError::UnsafePath(path.display().to_string()));
    }
    let metadata = fs::symlink_metadata(&path)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(HarnessManifestError::UnsafePath(path.display().to_string()));
    }
    if metadata.len() > MAX_MANIFEST_BYTES {
        return Err(HarnessManifestError::Validation(vec![
            HarnessValidationIssue {
                path: "$".into(),
                message: format!("manifest exceeds {MAX_MANIFEST_BYTES} bytes"),
            },
        ]));
    }
    let source = fs::read_to_string(canonical_path)?;
    let manifest = deserialize_harness_manifest(&source)?;
    let issues = validate_harness_manifest(&manifest);
    if issues.is_empty() {
        Ok(manifest)
    } else {
        Err(HarnessManifestError::Validation(issues))
    }
}

pub fn parse_harness_manifest(source: &str) -> Result<HarnessManifest, HarnessManifestError> {
    if source.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(HarnessManifestError::Validation(vec![
            HarnessValidationIssue {
                path: "$".into(),
                message: format!("manifest exceeds {MAX_MANIFEST_BYTES} bytes"),
            },
        ]));
    }
    let manifest = deserialize_harness_manifest(source)?;
    let issues = validate_harness_manifest(&manifest);
    if issues.is_empty() {
        Ok(manifest)
    } else {
        Err(HarnessManifestError::Validation(issues))
    }
}

pub fn set_harness_manifest(
    root: &Path,
    manifest: &HarnessManifest,
) -> Result<HarnessManifestMutation, HarnessManifestError> {
    let issues = validate_harness_manifest(manifest);
    if !issues.is_empty() {
        return Err(HarnessManifestError::Validation(issues));
    }
    let canonical_root = root.canonicalize()?;
    let brain = canonical_root.join(".lmbrain-lite");
    let metadata = fs::symlink_metadata(&brain)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(HarnessManifestError::UnsafePath(
            brain.display().to_string(),
        ));
    }
    let _lock = ManifestLock::acquire(&canonical_root.join(HARNESS_LOCK_PATH))?;
    let path = brain.join("HARNESSES.json");
    if path.exists() && fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(HarnessManifestError::UnsafePath(path.display().to_string()));
    }
    let rendered = format!("{}\n", serde_json::to_string_pretty(manifest)?);
    crate::frontmatter::atomic_write(&path, &rendered)
        .map_err(|error| HarnessManifestError::Io(std::io::Error::other(error.to_string())))?;
    let identity = workspace_identity(&canonical_root)?;
    let digest = canonical_manifest_digest(manifest)?;
    append_audit(&brain, &digest)?;
    Ok(HarnessManifestMutation {
        path: HARNESS_MANIFEST_PATH.into(),
        digest,
        workspace_fingerprint: identity.fingerprint,
    })
}

pub fn validate_harness_manifest(manifest: &HarnessManifest) -> Vec<HarnessValidationIssue> {
    let mut issues = Vec::new();
    if manifest.schema_version != HARNESS_MANIFEST_SCHEMA_VERSION {
        issue(
            &mut issues,
            "schema_version",
            format!("expected schema version {HARNESS_MANIFEST_SCHEMA_VERSION}"),
        );
    }
    for (host, config) in &manifest.hosts {
        let base = format!("hosts.{}", host_name(*host));
        if config.lsp.is_some() && !matches!(host, HarnessHost::ClaudeCode) {
            issue(
                &mut issues,
                format!("{base}.lsp"),
                "LSP policy is not supported by this host",
            );
        }
        if config.browser_mcp.is_some() && !matches!(host, HarnessHost::ClaudeCode) {
            issue(
                &mut issues,
                format!("{base}.browser_mcp"),
                "browser-mcp capability phase 1 supports only claude-code",
            );
        }
        for tool in &config.required_tools {
            if !valid_identifier(tool) {
                issue(
                    &mut issues,
                    format!("{base}.required_tools"),
                    format!("'{tool}' must be a portable tool identifier, not a path or command"),
                );
            }
        }
        for (key, value) in &config.environment {
            if !valid_environment_key(key) {
                issue(
                    &mut issues,
                    format!("{base}.environment.{key}"),
                    "invalid environment variable name",
                );
            }
            if secret_like(key) {
                issue(
                    &mut issues,
                    format!("{base}.environment.{key}"),
                    "secret-like environment keys are forbidden",
                );
            }
            if value.contains('\0') || Path::new(value).is_absolute() || has_parent_component(value)
            {
                issue(
                    &mut issues,
                    format!("{base}.environment.{key}"),
                    "values cannot contain NUL, absolute machine paths, or parent traversal",
                );
            }
            if value.len() > MAX_VALUE_BYTES {
                issue(
                    &mut issues,
                    format!("{base}.environment.{key}"),
                    format!("value exceeds {MAX_VALUE_BYTES} bytes"),
                );
            }
        }
        if config.environment.len() > MAX_ENVIRONMENT_ENTRIES {
            issue(
                &mut issues,
                format!("{base}.environment"),
                format!("at most {MAX_ENVIRONMENT_ENTRIES} entries are allowed"),
            );
        }
    }
    issues
}

pub fn canonical_manifest_digest(
    manifest: &HarnessManifest,
) -> Result<String, HarnessManifestError> {
    let issues = validate_harness_manifest(manifest);
    if !issues.is_empty() {
        return Err(HarnessManifestError::Validation(issues));
    }
    let canonical = serde_json::to_vec(manifest)?;
    Ok(hex_digest(&canonical))
}

pub fn workspace_identity(root: &Path) -> Result<WorkspaceIdentity, HarnessManifestError> {
    let canonical = root.canonicalize()?;
    let canonical_root = canonical.to_string_lossy().replace('\\', "/");
    Ok(WorkspaceIdentity {
        fingerprint: hex_digest(canonical_root.as_bytes()),
        canonical_root,
    })
}

fn issue(
    issues: &mut Vec<HarnessValidationIssue>,
    path: impl Into<String>,
    message: impl Into<String>,
) {
    issues.push(HarnessValidationIssue {
        path: path.into(),
        message: message.into(),
    });
}

fn host_name(host: HarnessHost) -> &'static str {
    match host {
        HarnessHost::ClaudeCode => "claude-code",
        HarnessHost::Codex => "codex",
    }
}

fn deserialize_harness_manifest(source: &str) -> Result<HarnessManifest, HarnessManifestError> {
    let value: serde_json::Value = serde_json::from_str(source)?;
    if let Some(hosts) = value.get("hosts").and_then(serde_json::Value::as_object) {
        let mut removed: Vec<HarnessValidationIssue> = REMOVED_HARNESS_HOSTS
            .iter()
            .filter(|host| hosts.contains_key(host.key))
            .map(RemovedHarnessHost::issue)
            .collect();
        for (key, host) in hosts {
            let mode = host
                .pointer("/browser_mcp/mode")
                .and_then(serde_json::Value::as_str);
            if mode == Some(REMOVED_BROWSER_MCP_MODE) {
                removed.push(removed_browser_mode_issue(key));
            }
        }
        if !removed.is_empty() {
            return Err(HarnessManifestError::Validation(removed));
        }
    }
    serde_json::from_value(value).map_err(HarnessManifestError::Json)
}

fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn valid_environment_key(value: &str) -> bool {
    let mut bytes = value.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn secret_like(value: &str) -> bool {
    let upper = value.to_ascii_uppercase();
    [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "PRIVATE_KEY",
        "API_KEY",
    ]
    .iter()
    .any(|marker| upper.contains(marker))
}

fn has_parent_component(value: &str) -> bool {
    Path::new(value)
        .components()
        .any(|component| component == Component::ParentDir)
}

fn hex_digest(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn content_digest(bytes: &[u8]) -> String {
    hex_digest(bytes)
}

fn append_audit(brain: &Path, digest: &str) -> Result<(), HarnessManifestError> {
    let path = brain
        .parent()
        .expect(".lmbrain-lite has a workspace parent")
        .join(HARNESS_AUDIT_PATH);
    if path.exists() && fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(HarnessManifestError::UnsafePath(path.display().to_string()));
    }
    let entry = serde_json::json!({
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "action": "harness_config_set",
        "manifest_digest": digest,
    });
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{entry}")?;
    file.sync_data()?;
    Ok(())
}

struct ManifestLock(std::path::PathBuf);

impl ManifestLock {
    fn acquire(path: &Path) -> Result<Self, HarnessManifestError> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    HarnessManifestError::Io(std::io::Error::new(
                        error.kind(),
                        "harness manifest mutation already in progress",
                    ))
                } else {
                    HarnessManifestError::Io(error)
                }
            })?;
        Ok(Self(path.to_path_buf()))
    }
}

impl Drop for ManifestLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn manifest() -> HarnessManifest {
        HarnessManifest {
            schema_version: 1,
            hosts: BTreeMap::from([(
                HarnessHost::ClaudeCode,
                HostConfiguration {
                    enabled: true,
                    required_tools: BTreeSet::from(["rust-analyzer".into()]),
                    environment: BTreeMap::from([("RUST_LOG".into(), "info".into())]),
                    lsp: Some(LspRequirement { required: true }),
                    browser_mcp: None,
                },
            )]),
        }
    }

    #[test]
    fn canonical_digest_is_stable_across_json_formatting() {
        let expected = canonical_manifest_digest(&manifest()).unwrap();
        let compact = serde_json::to_string(&manifest()).unwrap();
        let parsed: HarnessManifest = serde_json::from_str(&compact).unwrap();
        assert_eq!(expected, canonical_manifest_digest(&parsed).unwrap());
        assert_eq!(expected.len(), 64);
    }

    #[test]
    fn rejects_unknown_fields_and_unknown_hosts() {
        let unknown = r#"{"schema_version":1,"hosts":{},"command":"pwsh"}"#;
        assert!(serde_json::from_str::<HarnessManifest>(unknown).is_err());
        let unknown_host = r#"{"schema_version":1,"hosts":{"future-host":{"enabled":true}}}"#;
        assert!(matches!(
            parse_harness_manifest(unknown_host),
            Err(HarnessManifestError::Json(_))
        ));
    }

    #[test]
    fn reports_actionable_guidance_for_removed_open_code_host() {
        let error = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"open-code":{"enabled":true}}}"#,
        )
        .unwrap_err();
        match error {
            HarnessManifestError::Validation(issues) => {
                assert_eq!(issues[0].path, "hosts.open-code");
                assert!(issues[0].message.contains("no longer supported"));
                assert!(issues[0].message.contains("opencode.json"));
            }
            other => panic!("expected migration diagnostic, got {other:?}"),
        }
    }

    /// A manifest written for 0.1.x that still declares `pi` must name the
    /// host, the section to delete and the version that dropped it, not fail
    /// as an unknown enum variant (#19). `codex` is a host again (#31), so the
    /// same manifest no longer reports it.
    #[test]
    fn reports_a_named_actionable_error_for_the_pi_host_and_accepts_codex() {
        let error = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"claude-code":{"enabled":true},"codex":{"enabled":true},"pi":{"enabled":false}}}"#,
        )
        .unwrap_err();
        let HarnessManifestError::Validation(issues) = error else {
            panic!("expected a validation error, got {error:?}");
        };
        assert_eq!(issues.len(), 1, "{issues:?}");
        let issue = &issues[0];
        assert_eq!(issue.path, "hosts.pi");
        assert!(
            issue.message.contains("host 'pi' is no longer supported"),
            "{}",
            issue.message
        );
        assert!(
            issue.message.contains("Delete the `hosts.pi` section"),
            "{}",
            issue.message
        );
        assert!(
            issue.message.contains("removed in 0.2.0"),
            "{}",
            issue.message
        );

        let both = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"claude-code":{"enabled":true},"codex":{"enabled":true}}}"#,
        )
        .unwrap();
        assert!(both.hosts.contains_key(&HarnessHost::Codex));

        // A manifest without a removed host is untouched by the check.
        let clean = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"claude-code":{"enabled":true}}}"#,
        )
        .unwrap();
        assert!(clean.hosts.contains_key(&HarnessHost::ClaudeCode));
    }

    #[test]
    fn rejects_secrets_paths_commands_and_traversal() {
        let mut candidate = manifest();
        let host = candidate.hosts.get_mut(&HarnessHost::ClaudeCode).unwrap();
        host.required_tools.insert("cargo test".into());
        host.environment.insert("API_TOKEN".into(), "hidden".into());
        host.environment
            .insert("CONFIG".into(), "../outside".into());
        let issues = validate_harness_manifest(&candidate);
        assert!(issues.len() >= 3, "{issues:?}");
    }

    #[test]
    fn loader_rejects_missing_and_accepts_confined_regular_file() {
        let dir = tempdir().unwrap();
        fs::create_dir(dir.path().join(".lmbrain-lite")).unwrap();
        assert!(matches!(
            load_harness_manifest(dir.path()),
            Err(HarnessManifestError::Missing(_))
        ));
        fs::write(
            dir.path().join(HARNESS_MANIFEST_PATH),
            serde_json::to_vec_pretty(&manifest()).unwrap(),
        )
        .unwrap();
        assert_eq!(load_harness_manifest(dir.path()).unwrap(), manifest());
    }

    #[test]
    fn workspace_identity_is_normalized_and_stable() {
        let dir = tempdir().unwrap();
        let first = workspace_identity(dir.path()).unwrap();
        let second = workspace_identity(&dir.path().join(".")).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.fingerprint.len(), 64);
    }

    #[test]
    fn setter_writes_canonical_content_and_secret_free_audit() {
        let dir = tempdir().unwrap();
        fs::create_dir(dir.path().join(".lmbrain-lite")).unwrap();
        let result = set_harness_manifest(dir.path(), &manifest()).unwrap();
        assert_eq!(result.digest.len(), 64);
        assert_eq!(load_harness_manifest(dir.path()).unwrap(), manifest());
        let audit = fs::read_to_string(dir.path().join(HARNESS_AUDIT_PATH)).unwrap();
        assert!(audit.contains("harness_config_set"));
        assert!(!audit.contains("RUST_LOG"));
        assert!(!dir.path().join(HARNESS_LOCK_PATH).exists());
    }

    #[test]
    fn browser_mcp_capability_is_typed_allow_listed_and_claude_code_only() {
        // The typed capability parses with allow-listed values only.
        let valid = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"claude-code":{"enabled":true,"browser_mcp":{"provider":"playwright","mode":"isolated"}}}}"#,
        )
        .unwrap();
        let capability = valid.hosts[&HarnessHost::ClaudeCode]
            .browser_mcp
            .as_ref()
            .unwrap();
        assert_eq!(capability.provider, BrowserMcpProvider::Playwright);
        assert_eq!(capability.mode, BrowserMcpMode::Isolated);
        assert!(capability.headed, "headed defaults to true");
        // Arbitrary providers, commands, and unknown fields are schema errors.
        for rejected in [
            r#"{"schema_version":1,"hosts":{"claude-code":{"browser_mcp":{"provider":"chrome-devtools","mode":"isolated"}}}}"#,
            r#"{"schema_version":1,"hosts":{"claude-code":{"browser_mcp":{"provider":"playwright","mode":"attached"}}}}"#,
            r#"{"schema_version":1,"hosts":{"claude-code":{"browser_mcp":{"provider":"playwright","mode":"isolated","command":"evil"}}}}"#,
            r#"{"schema_version":1,"hosts":{"claude-code":{"browser_mcp":{"provider":"playwright","mode":"isolated","args":["--x"]}}}}"#,
            r#"{"schema_version":1,"hosts":{"claude-code":{"browser_mcp":{"provider":"playwright","mode":"isolated","url":"http://x"}}}}"#,
        ] {
            assert!(parse_harness_manifest(rejected).is_err(), "{rejected}");
        }

        // Phase 1 restricts the capability to the Claude Code host: under
        // codex it is refused by name, not ignored.
        let misplaced = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"codex":{"enabled":true,"browser_mcp":{"provider":"playwright","mode":"isolated"}}}}"#,
        );
        assert!(matches!(
            misplaced,
            Err(HarnessManifestError::Validation(issues))
                if issues.iter().any(|issue| issue.path == "hosts.codex.browser_mcp")
        ));
    }

    /// #30: the diorama host and the app-hosted browser mode went in 1.0.0. A manifest
    /// that still declares either is refused with the path to edit, the
    /// version that dropped it, and what to do.
    #[test]
    fn diorama_and_the_app_hosted_mode_are_refused_by_name() {
        let diorama = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"claude-code":{"enabled":true},"diorama":{"enabled":true}}}"#,
        );
        let Err(HarnessManifestError::Validation(issues)) = diorama else {
            panic!("a diorama host must be refused with a validation issue");
        };
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].path, "hosts.diorama");
        assert!(issues[0].message.contains("removed in 1.0.0"), "{issues:?}");
        assert!(issues[0]
            .message
            .contains("Delete the `hosts.diorama` section"));

        let hosted = parse_harness_manifest(
            r#"{"schema_version":1,"hosts":{"claude-code":{"enabled":true,"browser_mcp":{"provider":"playwright","mode":"app-hosted","headed":false}}}}"#,
        );
        let Err(HarnessManifestError::Validation(issues)) = hosted else {
            panic!("the app-hosted mode must be refused with a validation issue");
        };
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].path, "hosts.claude-code.browser_mcp.mode");
        assert!(issues[0]
            .message
            .contains("'app-hosted' is no longer supported"));
        assert!(issues[0].message.contains("removed in 1.0.0"));
        assert!(issues[0].message.contains("\"isolated\""));
    }

    #[test]
    fn rejects_oversized_manifest_and_environment_values() {
        let oversized = "x".repeat(MAX_MANIFEST_BYTES as usize + 1);
        assert!(matches!(
            parse_harness_manifest(&oversized),
            Err(HarnessManifestError::Validation(_))
        ));
        let mut candidate = manifest();
        candidate
            .hosts
            .get_mut(&HarnessHost::ClaudeCode)
            .unwrap()
            .environment
            .insert("VALUE".into(), "x".repeat(MAX_VALUE_BYTES + 1));
        assert!(validate_harness_manifest(&candidate)
            .iter()
            .any(|issue| issue.message.contains("exceeds")));
    }
}
