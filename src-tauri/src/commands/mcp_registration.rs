//! Registers the repository-scoped `lmbrain-lite-mcp` server with the agent host by
//! writing a host-readable `.mcp.json` at the workspace root, so agents receive
//! the controlled-mutation tools instead of editing Markdown by hand.

use std::path::{Path, PathBuf};

use serde_json::Value;

pub use lmbrain_core::harness_environment::{BrowserEntry, BROWSER_MCP_SERVER_KEY};

use crate::errors::AppError;

/// Build the `.mcp.json` content that registers the `lmbrain` server, merging into
/// any existing configuration and preserving unrelated keys and other servers.
/// The governed browser entry is left untouched here: it belongs to the
/// approved harness manifest (#86), not to workspace auto-registration.
pub fn build_mcp_config(
    existing: Option<&str>,
    command: &str,
    root: &str,
) -> Result<String, AppError> {
    lmbrain_core::harness_environment::build_claude_mcp_config(
        existing,
        command,
        root,
        BrowserEntry::Untouched,
    )
    .map_err(AppError::Serialization)
}

/// Build only the definitions managed for this workspace, for manual host setup.
pub fn manual_mcp_toml(
    root: &Path,
    command: &str,
    tokensave: Option<&Value>,
) -> Result<String, AppError> {
    use toml_edit::{value, Array, DocumentMut};
    let mut doc = lmbrain_core::harness_environment::build_codex_project_config(
        None,
        command,
        &root.to_string_lossy(),
    )
    .map_err(AppError::Serialization)?
    .parse::<DocumentMut>()
    .map_err(|error| AppError::Serialization(error.to_string()))?;
    if let Some(entry) = tokensave.filter(|entry| lmbrain_core::code_index::is_owned_entry(entry)) {
        let mut args = Array::new();
        for arg in entry["args"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            args.push(arg);
        }
        doc["mcp_servers"]["tokensave"]["command"] =
            value(entry["command"].as_str().unwrap_or_default());
        doc["mcp_servers"]["tokensave"]["args"] = value(args);
        doc["mcp_servers"]["tokensave"]["env"][lmbrain_core::code_index::UPDATE_CHECK_ENV] =
            value("off");
    }
    Ok(doc.to_string())
}

/// Write/refresh `.mcp.json` at the workspace root. Idempotent: it rewrites only
/// when the resulting content differs from what is already on disk.
pub fn register_mcp_server(root: &Path, command: &str) -> Result<PathBuf, AppError> {
    register_mcp_server_in(root, command, root)
}

/// Write `.mcp.json` into `dir` with the sidecar's `--root` pinned to `root`
/// (#18). An agent started in a git worktree reads the worktree's `.mcp.json`,
/// but every `lite_*` call lands in the main tree's `.lmbrain-lite/`: the
/// checked-out copy inside the worktree is a decoy the tools never write.
pub fn register_mcp_server_in(dir: &Path, command: &str, root: &Path) -> Result<PathBuf, AppError> {
    let config_path = dir.join(".mcp.json");
    let existing = std::fs::read_to_string(&config_path).ok();
    let mut content = build_mcp_config(existing.as_deref(), command, &root.to_string_lossy())?;
    // The tokensave entry (0.2.3) follows the Code Index of the main tree,
    // also in a worktree: its `--path` is the main tree's root.
    if let Some(definition) = crate::commands::code_index::entry_decision(root) {
        content = lmbrain_core::code_index::apply_mcp_entry(Some(&content), definition)
            .map_err(AppError::Serialization)?
            .0;
    }
    if existing.as_deref() != Some(content.as_str()) {
        let temp = dir.join(".mcp.json.tmp");
        std::fs::write(&temp, &content)?;
        std::fs::rename(&temp, &config_path)?;
    }
    Ok(config_path)
}

/// Resolve the command to register for a concrete workspace. If automatic
/// discovery only finds the bare fallback, preserve an existing generated
/// absolute command that still points to a real binary.
pub fn resolve_mcp_command_for_root(root: &Path) -> String {
    let resolved = resolve_mcp_command();
    resolve_mcp_command_for_root_from(root, resolved)
}

fn resolve_mcp_command_for_root_from(root: &Path, resolved: String) -> String {
    if resolved != "lmbrain-lite-mcp" {
        return resolved;
    }

    existing_registered_mcp_command(root)
        .filter(|command| concrete_command_exists(command))
        .unwrap_or(resolved)
}

/// Resolve the value to place in `.mcp.json`'s `command`: an explicit
/// `LMBRAIN_MCP_BIN` override first, then the binary sitting next to the running
/// executable (the dev/workspace build and, if bundled, the installed app), then
/// Cargo workspace build outputs, then the bare name resolved through `PATH`.
pub fn resolve_mcp_command() -> String {
    resolve_mcp_command_from(
        std::env::var("LMBRAIN_MCP_BIN").ok(),
        std::env::current_exe().ok(),
        cargo_workspace_mcp_candidates(),
    )
}

fn resolve_mcp_command_from(
    env_override: Option<String>,
    current_exe: Option<PathBuf>,
    extra_candidates: Vec<PathBuf>,
) -> String {
    if let Some(value) = env_override.map(|value| value.trim().to_string()) {
        if !value.is_empty() {
            return value;
        }
    }

    for candidate in current_exe
        .as_deref()
        .and_then(Path::parent)
        .map(sibling_mcp_candidates)
        .unwrap_or_default()
    {
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
    }

    for candidate in extra_candidates {
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
    }

    "lmbrain-lite-mcp".to_string()
}

fn sibling_mcp_candidates(dir: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![dir.join(mcp_binary_name())];
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut sidecars = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(is_mcp_sidecar_name)
                    .unwrap_or(false)
            })
            .collect::<Vec<_>>();
        sidecars.sort();
        candidates.extend(sidecars);
    }
    candidates
}

fn is_mcp_sidecar_name(name: &str) -> bool {
    let expected = if cfg!(windows) {
        name.strip_suffix(".exe").unwrap_or(name)
    } else {
        name
    };
    expected.starts_with("lmbrain-lite-mcp-")
}

fn cargo_workspace_mcp_candidates() -> Vec<PathBuf> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.to_path_buf());
    let binary = mcp_binary_name();

    ["debug", "release"]
        .into_iter()
        .map(|profile| workspace_root.join("target").join(profile).join(binary))
        .collect()
}

fn mcp_binary_name() -> &'static str {
    if cfg!(windows) {
        "lmbrain-lite-mcp.exe"
    } else {
        "lmbrain-lite-mcp"
    }
}

fn existing_registered_mcp_command(root: &Path) -> Option<String> {
    let config = std::fs::read_to_string(root.join(".mcp.json")).ok()?;
    let value: Value = serde_json::from_str(&config).ok()?;
    value
        .get("mcpServers")?
        .get("lmbrain-lite")?
        .get("command")?
        .as_str()
        .map(str::to_string)
}

fn concrete_command_exists(command: &str) -> bool {
    let trimmed = command.trim();
    !trimmed.is_empty() && Path::new(trimmed).is_file()
}

#[cfg(test)]
mod tests {
    use super::{
        build_mcp_config, concrete_command_exists, is_mcp_sidecar_name, mcp_binary_name,
        register_mcp_server_in, resolve_mcp_command_for_root_from, resolve_mcp_command_from,
    };
    use serde_json::Value;

    #[test]
    fn manual_toml_round_trips_windows_paths_and_only_managed_entries() {
        let root = std::path::Path::new(r"C:\Work Space\project");
        let entry =
            lmbrain_core::code_index::server_definition(r"C:\Program Files\tokensave.exe", root);
        let text =
            super::manual_mcp_toml(root, r"C:\Program Files\lite.exe", Some(&entry)).unwrap();
        let doc = text.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(
            doc["mcp_servers"]["lmbrain-lite"]["args"][1].as_str(),
            Some(root.to_str().unwrap())
        );
        assert_eq!(
            doc["mcp_servers"]["tokensave"]["args"][2].as_str(),
            Some(root.to_str().unwrap())
        );
        assert_eq!(
            doc["mcp_servers"]["tokensave"]["env"]["TOKENSAVE_UPDATE_CHECK"].as_str(),
            Some("off")
        );
        assert_eq!(doc["mcp_servers"].as_table_like().unwrap().len(), 2);
        let without = super::manual_mcp_toml(root, "lite", None)
            .unwrap()
            .parse::<toml_edit::DocumentMut>()
            .unwrap();
        assert!(without["mcp_servers"].get("tokensave").is_none());
    }

    #[test]
    fn creates_config_when_absent() {
        let out = build_mcp_config(None, "/bin/lmbrain-lite-mcp", "/ws").unwrap();
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            value["mcpServers"]["lmbrain-lite"]["command"],
            "/bin/lmbrain-lite-mcp"
        );
        assert_eq!(value["mcpServers"]["lmbrain-lite"]["args"][0], "--root");
        assert_eq!(value["mcpServers"]["lmbrain-lite"]["args"][1], "/ws");
    }

    /// 0.2.3: a worktree gets the tokensave entry of the main tree, with
    /// `--path` pinned to the main tree's root.
    #[test]
    fn a_worktree_gets_the_main_tree_tokensave_entry() {
        let root = tempfile::tempdir().unwrap();
        let worktree = tempfile::tempdir().unwrap();
        let definition = lmbrain_core::code_index::server_definition("/bin/tokensave", root.path());
        crate::commands::code_index::tests_support::set_entry(root.path(), Some(definition));
        let path =
            register_mcp_server_in(worktree.path(), "lmbrain-lite-mcp", root.path()).unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let entry = &value["mcpServers"]["tokensave"];
        assert!(lmbrain_core::code_index::is_owned_entry(entry));
        assert_eq!(entry["args"][2], root.path().to_string_lossy().as_ref());
    }

    #[test]
    fn preserves_other_servers_and_keys() {
        let existing = r#"{"otherKey":1,"mcpServers":{"github":{"command":"gh-mcp"}}}"#;
        let out = build_mcp_config(Some(existing), "lmbrain-lite-mcp", "/ws").unwrap();
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["otherKey"], 1);
        assert_eq!(value["mcpServers"]["github"]["command"], "gh-mcp");
        assert_eq!(
            value["mcpServers"]["lmbrain-lite"]["command"],
            "lmbrain-lite-mcp"
        );
    }

    #[test]
    fn is_idempotent() {
        let first = build_mcp_config(None, "lmbrain-lite-mcp", "/ws").unwrap();
        let second = build_mcp_config(Some(&first), "lmbrain-lite-mcp", "/ws").unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn replaces_a_non_object_root() {
        let out = build_mcp_config(Some("[]"), "lmbrain-lite-mcp", "/ws").unwrap();
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            value["mcpServers"]["lmbrain-lite"]["command"],
            "lmbrain-lite-mcp"
        );
    }

    #[test]
    fn resolver_honors_env_override_first() {
        let dir = tempfile::tempdir().unwrap();
        let sibling = dir.path().join(mcp_binary_name());
        std::fs::write(&sibling, "").unwrap();

        let resolved = resolve_mcp_command_from(
            Some("/custom/lmbrain-lite-mcp".into()),
            Some(dir.path().join("lmbrain")),
            Vec::new(),
        );

        assert_eq!(resolved, "/custom/lmbrain-lite-mcp");
    }

    #[test]
    fn resolver_prefers_sibling_binary_before_extra_candidates() {
        let dir = tempfile::tempdir().unwrap();
        let sibling = dir.path().join(mcp_binary_name());
        let target_dir = tempfile::tempdir().unwrap();
        let target = target_dir.path().join(mcp_binary_name());
        std::fs::write(&sibling, "").unwrap();
        std::fs::write(&target, "").unwrap();

        let resolved =
            resolve_mcp_command_from(None, Some(dir.path().join("lmbrain")), vec![target]);

        assert_eq!(resolved, sibling.to_string_lossy());
    }

    #[test]
    fn resolver_finds_suffixed_sidecar_next_to_app() {
        let dir = tempfile::tempdir().unwrap();
        let sidecar = dir.path().join(if cfg!(windows) {
            "lmbrain-lite-mcp-x86_64-pc-windows-msvc.exe"
        } else {
            "lmbrain-lite-mcp-x86_64-unknown-linux-gnu"
        });
        std::fs::write(&sidecar, "").unwrap();

        let resolved = resolve_mcp_command_from(None, Some(dir.path().join("lmbrain")), Vec::new());

        assert_eq!(resolved, sidecar.to_string_lossy());
    }

    #[test]
    fn resolver_uses_extra_candidate_when_not_next_to_app() {
        let app_dir = tempfile::tempdir().unwrap();
        let target_dir = tempfile::tempdir().unwrap();
        let target = target_dir.path().join(mcp_binary_name());
        std::fs::write(&target, "").unwrap();

        let resolved = resolve_mcp_command_from(
            None,
            Some(app_dir.path().join("lmbrain")),
            vec![target.clone()],
        );

        assert_eq!(resolved, target.to_string_lossy());
    }

    #[test]
    fn resolver_falls_back_to_bare_command_when_no_candidate_exists() {
        let dir = tempfile::tempdir().unwrap();

        let resolved = resolve_mcp_command_from(
            Some("   ".into()),
            Some(dir.path().join("lmbrain")),
            vec![dir.path().join("missing").join(mcp_binary_name())],
        );

        assert_eq!(resolved, "lmbrain-lite-mcp");
    }

    #[test]
    fn workspace_resolver_preserves_existing_concrete_command_when_auto_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join(mcp_binary_name());
        std::fs::write(&binary, "").unwrap();
        let config = build_mcp_config(None, &binary.to_string_lossy(), "/ws").unwrap();
        std::fs::write(dir.path().join(".mcp.json"), config).unwrap();

        let resolved =
            resolve_mcp_command_for_root_from(dir.path(), "lmbrain-lite-mcp".to_string());

        assert_eq!(resolved, binary.to_string_lossy());
    }

    #[test]
    fn concrete_command_requires_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join(mcp_binary_name());

        assert!(!concrete_command_exists(&binary.to_string_lossy()));
        std::fs::write(&binary, "").unwrap();
        assert!(concrete_command_exists(&binary.to_string_lossy()));
        assert!(!concrete_command_exists("lmbrain-lite-mcp"));
    }

    #[test]
    fn sidecar_name_detection_accepts_tauri_target_suffix() {
        assert!(is_mcp_sidecar_name(if cfg!(windows) {
            "lmbrain-lite-mcp-x86_64-pc-windows-msvc.exe"
        } else {
            "lmbrain-lite-mcp-x86_64-unknown-linux-gnu"
        }));
        assert!(!is_mcp_sidecar_name("lmbrain-lite-mcp"));
        assert!(!is_mcp_sidecar_name("other-lmbrain-lite-mcp-x86_64"));
    }
}
