//! Registers the repository-scoped `lmbrain-lite-mcp` server with Codex
//! (#31): a project `.codex/config.toml`, plus a trust entry in the user
//! Codex configuration, because Codex reads a project configuration only in
//! a project that it trusts.

use std::path::{Path, PathBuf};

use toml_edit::{value, DocumentMut, Item, Table};

use lmbrain_core::harness_environment::{build_codex_project_config, CODEX_PROJECT_CONFIG_PATH};

use crate::commands::filesystem::clean_path;
use crate::errors::AppError;

/// Write/refresh `.codex/config.toml` at the workspace root. Idempotent: it
/// rewrites only when the resulting content differs from what is on disk.
pub fn register_codex_mcp_server(root: &Path, command: &str) -> Result<PathBuf, AppError> {
    register_codex_mcp_server_in(root, command, root)
}

/// Write `.codex/config.toml` into `dir` with the sidecar's `--root` pinned
/// to `root`. A linked worktree gets its own file, but every `lite_*` call
/// lands in the `.lmbrain-lite/` of the main tree.
pub fn register_codex_mcp_server_in(
    dir: &Path,
    command: &str,
    root: &Path,
) -> Result<PathBuf, AppError> {
    let config_path = dir.join(CODEX_PROJECT_CONFIG_PATH);
    let existing = std::fs::read_to_string(&config_path).ok();
    let content = build_codex_project_config(existing.as_deref(), command, &root.to_string_lossy())
        .map_err(AppError::Serialization)?;
    write_if_changed(&config_path, existing.as_deref(), &content)?;
    Ok(config_path)
}

/// Ensure the user Codex configuration trusts `dir`. Returns the path when
/// the file was written. Nothing is written when the entry is already there,
/// or when this machine has no Codex home: the app does not create one for
/// a host that is not installed.
pub fn ensure_codex_workspace_trusted(dir: &Path) -> Result<Option<PathBuf>, AppError> {
    ensure_codex_workspace_trusted_in(&codex_user_config_path()?, dir)
}

fn ensure_codex_workspace_trusted_in(
    config_path: &Path,
    dir: &Path,
) -> Result<Option<PathBuf>, AppError> {
    if !config_path.parent().is_some_and(Path::is_dir) {
        return Ok(None);
    }
    let existing = std::fs::read_to_string(config_path).ok();
    let (content, changed) = build_codex_user_config(existing.as_deref(), dir)?;
    if !changed {
        return Ok(None);
    }
    write_if_changed(config_path, existing.as_deref(), &content)?;
    Ok(Some(config_path.to_path_buf()))
}

/// Build the user-level Codex config with a trusted project entry if one is
/// not already present. The boolean says whether a write is needed. An
/// existing entry is matched case-insensitively on Windows and is never
/// rewritten.
pub fn build_codex_user_config(
    existing: Option<&str>,
    dir: &Path,
) -> Result<(String, bool), AppError> {
    let mut doc = match existing {
        Some(text) if !text.trim().is_empty() => text
            .parse::<DocumentMut>()
            .map_err(|error| AppError::ParseError(error.to_string()))?,
        _ => DocumentMut::new(),
    };
    let project_key = codex_project_key(dir);

    if has_trusted_project(&doc, &project_key) {
        return Ok((existing.unwrap_or_default().to_string(), false));
    }

    match doc.get("projects") {
        None => {
            let mut projects = Table::new();
            projects.set_implicit(true);
            doc["projects"] = Item::Table(projects);
        }
        Some(item) if item.is_table() => {}
        Some(_) => {
            return Err(AppError::ParseError(
                "the Codex configuration has a `projects` key that is not a table".into(),
            ))
        }
    }
    let projects = doc["projects"].as_table_mut().expect("checked above");
    // An untrusted entry for the same directory in another letter case
    // keeps its key, so the file never gets two entries for one directory.
    let key = projects
        .iter()
        .map(|(key, _)| key.to_string())
        .find(|key| path_keys_equal(key, &project_key))
        .unwrap_or(project_key);
    match projects.get_mut(&key).and_then(Item::as_table_mut) {
        Some(project) => project["trust_level"] = value("trusted"),
        None => {
            let mut project = Table::new();
            project["trust_level"] = value("trusted");
            projects.insert(&key, Item::Table(project));
        }
    }

    Ok((doc.to_string(), true))
}

fn has_trusted_project(doc: &DocumentMut, project_key: &str) -> bool {
    let Some(projects) = doc.get("projects").and_then(Item::as_table) else {
        return false;
    };

    projects.iter().any(|(key, item)| {
        path_keys_equal(key, project_key)
            && item
                .get("trust_level")
                .and_then(Item::as_value)
                .and_then(|value| value.as_str())
                == Some("trusted")
    })
}

/// `$CODEX_HOME/config.toml`, or `~/.codex/config.toml` by default.
fn codex_user_config_path() -> Result<PathBuf, AppError> {
    if let Ok(home) = std::env::var("CODEX_HOME") {
        if !home.trim().is_empty() {
            return Ok(PathBuf::from(home).join("config.toml"));
        }
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map_err(|_| AppError::WorkspaceNotFound("Could not resolve home directory".into()))?;
    Ok(PathBuf::from(home).join(".codex").join("config.toml"))
}

fn codex_project_key(dir: &Path) -> String {
    let clean = dir
        .canonicalize()
        .map(|path| clean_path(&path))
        .unwrap_or_else(|_| clean_path(dir));
    let key = clean.to_string_lossy().to_string();
    if cfg!(windows) || is_windows_path_key(&key) {
        key.to_ascii_lowercase()
    } else {
        key
    }
}

fn path_keys_equal(left: &str, right: &str) -> bool {
    let normalize = |value: &str| {
        if cfg!(windows) || is_windows_path_key(value) {
            value.replace('/', "\\").to_ascii_lowercase()
        } else {
            value.to_string()
        }
    };
    normalize(left) == normalize(right)
}

fn is_windows_path_key(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2 && bytes[1] == b':' || value.contains('\\')
}

fn write_if_changed(path: &Path, existing: Option<&str>, content: &str) -> Result<(), AppError> {
    if existing == Some(content) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, content)?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        build_codex_user_config, codex_project_key, ensure_codex_workspace_trusted_in,
        has_trusted_project, path_keys_equal, register_codex_mcp_server,
        register_codex_mcp_server_in,
    };
    use toml_edit::DocumentMut;

    fn read_doc(path: &std::path::Path) -> DocumentMut {
        std::fs::read_to_string(path).unwrap().parse().unwrap()
    }

    fn args(doc: &DocumentMut) -> Vec<String> {
        doc["mcp_servers"]["lmbrain-lite"]["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arg| arg.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn registers_the_server_at_the_workspace_root_and_keeps_other_settings() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(ws.path().join(".codex")).unwrap();
        std::fs::write(
            ws.path().join(".codex/config.toml"),
            "model = \"gpt-5.4\"\n\n[mcp_servers.other]\ncommand = \"other-mcp\"\n",
        )
        .unwrap();

        let path = register_codex_mcp_server(ws.path(), "/bin/lmbrain-lite-mcp").unwrap();

        let doc = read_doc(&path);
        assert_eq!(doc["model"].as_str(), Some("gpt-5.4"));
        assert_eq!(
            doc["mcp_servers"]["other"]["command"].as_str(),
            Some("other-mcp")
        );
        assert_eq!(
            doc["mcp_servers"]["lmbrain-lite"]["command"].as_str(),
            Some("/bin/lmbrain-lite-mcp")
        );
        assert_eq!(
            args(&doc),
            vec![
                "--root".to_string(),
                ws.path().to_string_lossy().into_owned()
            ]
        );
    }

    #[test]
    fn a_second_registration_does_not_touch_the_file() {
        let ws = tempfile::tempdir().unwrap();
        let path = register_codex_mcp_server(ws.path(), "lmbrain-lite-mcp").unwrap();
        let first = std::fs::read_to_string(&path).unwrap();
        let stamp = std::fs::metadata(&path).unwrap().modified().unwrap();

        register_codex_mcp_server(ws.path(), "lmbrain-lite-mcp").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), stamp);
        assert!(!ws.path().join(".codex/config.toml.tmp").exists());
    }

    #[test]
    fn a_worktree_gets_a_config_whose_root_is_the_main_tree() {
        let main = tempfile::tempdir().unwrap();
        let worktree = tempfile::tempdir().unwrap();

        let path =
            register_codex_mcp_server_in(worktree.path(), "lmbrain-lite-mcp", main.path()).unwrap();

        assert!(path.starts_with(worktree.path()));
        assert_eq!(
            args(&read_doc(&path)),
            vec![
                "--root".to_string(),
                main.path().to_string_lossy().into_owned()
            ]
        );
    }

    #[test]
    fn trust_lookup_matches_existing_windows_casing() {
        let doc = r#"
[projects.'E:\Git\LMBrain']
trust_level = "trusted"
"#
        .parse::<DocumentMut>()
        .unwrap();

        assert!(has_trusted_project(&doc, r"e:\git\lmbrain"));
        assert!(path_keys_equal(r"E:\Git\LMBrain", r"e:/git/lmbrain"));
    }

    #[test]
    fn user_config_trust_adds_entry_and_preserves_other_tables() {
        let existing = r#"
model = "gpt-5.4"

[mcp_servers.node_repl]
command = "node"
"#;
        let (out, changed) =
            build_codex_user_config(Some(existing), std::path::Path::new(r"E:\Fresh\Repo"))
                .unwrap();
        let doc = out.parse::<DocumentMut>().unwrap();
        assert!(changed);
        assert!(out.starts_with(existing));
        assert_eq!(doc["model"].as_str(), Some("gpt-5.4"));
        assert_eq!(
            doc["mcp_servers"]["node_repl"]["command"].as_str(),
            Some("node")
        );
        assert!(has_trusted_project(&doc, r"e:\fresh\repo"));
    }

    #[test]
    fn user_config_trust_is_noop_when_existing_trusted_entry_matches() {
        let existing = r#"
[projects.'e:\fresh\repo']
trust_level = "trusted"
"#;
        let (out, changed) =
            build_codex_user_config(Some(existing), std::path::Path::new(r"E:\Fresh\Repo"))
                .unwrap();
        assert!(!changed);
        assert_eq!(out, existing);
    }

    #[test]
    fn user_config_trust_upgrades_an_untrusted_entry_in_place() {
        let existing = r#"
[projects.'E:\Fresh\Repo']
trust_level = "untrusted"
"#;
        let (out, changed) =
            build_codex_user_config(Some(existing), std::path::Path::new(r"E:\Fresh\Repo"))
                .unwrap();
        let doc = out.parse::<DocumentMut>().unwrap();
        assert!(changed);
        assert_eq!(doc["projects"].as_table().unwrap().len(), 1);
        assert!(has_trusted_project(&doc, r"e:\fresh\repo"));
    }

    #[test]
    fn trust_is_written_once_and_only_into_an_existing_codex_home() {
        let home = tempfile::tempdir().unwrap();
        let ws = tempfile::tempdir().unwrap();

        let missing = home.path().join("absent").join("config.toml");
        assert_eq!(
            ensure_codex_workspace_trusted_in(&missing, ws.path()).unwrap(),
            None
        );
        assert!(!home.path().join("absent").exists());

        let config = home.path().join("config.toml");
        assert_eq!(
            ensure_codex_workspace_trusted_in(&config, ws.path()).unwrap(),
            Some(config.clone())
        );
        let doc = read_doc(&config);
        assert!(has_trusted_project(&doc, &codex_project_key(ws.path())));
        assert_eq!(
            ensure_codex_workspace_trusted_in(&config, ws.path()).unwrap(),
            None
        );
    }

    #[test]
    fn codex_project_key_lowercases_windows_paths() {
        let key = codex_project_key(std::path::Path::new(r"E:\Git\LMBrain"));
        if cfg!(windows) {
            assert_eq!(key, r"e:\git\lmbrain");
        }
    }
}
