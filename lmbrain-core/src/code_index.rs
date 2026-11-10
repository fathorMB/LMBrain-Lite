//! Code Index (tokensave) support that needs no process: the scope that admits
//! the brain documents into the index, the `.mcp.json` server entry and its
//! ownership rule, and the facts the app reads from `.tokensave/`.
//!
//! The app runs the tokensave binary. This module only reads and writes JSON.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Map, Value};

/// Key of the tokensave server in `.mcp.json`. It is the key a tokensave
/// install of its own uses, so a host resolves to one server.
pub const SERVER_KEY: &str = "tokensave";

/// The environment variable that stops the tokensave version check.
pub const UPDATE_CHECK_ENV: &str = "TOKENSAVE_UPDATE_CHECK";

/// The directory tokensave writes in the project root.
pub const INDEX_DIR: &str = ".tokensave";

/// The file that tells that a project has an index.
pub const INDEX_DB: &str = ".tokensave/tokensave.db";

/// The tokensave project configuration.
pub const CONFIG_PATH: &str = ".tokensave/config.json";

/// The tokensave branch metadata.
pub const BRANCH_META_PATH: &str = ".tokensave/branch-meta.json";

/// Brain documents that go into the index. `force_include` also admits a
/// hidden directory and a path that `.gitignore` covers.
pub const BRAIN_FORCE_INCLUDE: &[&str] = &[
    ".lmbrain-lite/PROJECT.md",
    ".lmbrain-lite/knowledge/**",
    ".lmbrain-lite/milestones/**",
    ".lmbrain-lite/memory/**",
    ".lmbrain-lite/skills/**",
    ".lmbrain-lite/design/**",
];

/// Brain files that stay out of the index. An `exclude` glob wins over a
/// `force_include` glob.
pub const BRAIN_EXCLUDE: &[&str] = &[
    ".lmbrain-lite/LOG.md",
    ".lmbrain-lite/ROADMAP.md",
    ".lmbrain-lite/NOTE.md",
    ".lmbrain-lite/sessions/**",
    ".lmbrain-lite/subagents/**",
    ".lmbrain-lite/approvals/**",
    ".lmbrain-lite/dreams/**",
    ".lmbrain-lite/reports/**",
    ".lmbrain-lite/templates/**",
    ".lmbrain-lite/**/*.audit.jsonl",
    ".lmbrain-lite/*-stage-*/**",
    ".lmbrain-lite/*-backup-*/**",
];

/// Who owns the `tokensave` entry in one `.mcp.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
pub enum EntryOwnership {
    /// There is no entry.
    Absent,
    /// LMBrain Lite wrote the entry and manages it.
    Owned,
    /// The operator or another tool wrote the entry. LMBrain Lite does not touch it.
    Foreign,
}

/// The server definition that LMBrain Lite writes. `--path` is always
/// given: without it, tokensave can serve a different registered project.
pub fn server_definition(command: &str, root: &Path) -> Value {
    json!({
        "command": command,
        "args": ["serve", "--path", root.to_string_lossy()],
        "env": { UPDATE_CHECK_ENV: "off" },
    })
}

/// An entry is LMBrain-owned when it has the exact shape of
/// [`server_definition`]: `serve --path <root>` and only the update-check
/// variable in `env`. A tokensave install writes `serve` without `--path`
/// and without that `env`, so it is foreign.
pub fn is_owned_entry(entry: &Value) -> bool {
    let Some(object) = entry.as_object() else {
        return false;
    };
    let args_match = object
        .get("args")
        .and_then(Value::as_array)
        .is_some_and(|args| {
            args.len() == 3
                && args[0] == "serve"
                && args[1] == "--path"
                && args[2].as_str().is_some_and(|path| !path.is_empty())
        });
    let env_match = object
        .get("env")
        .and_then(Value::as_object)
        .is_some_and(|env| {
            env.len() == 1 && env.get(UPDATE_CHECK_ENV).and_then(Value::as_str) == Some("off")
        });
    let command_match = object
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|command| !command.is_empty());
    let only_known_keys = object
        .keys()
        .all(|key| matches!(key.as_str(), "command" | "args" | "env"));
    args_match && env_match && command_match && only_known_keys
}

/// The ownership of the entry in `.mcp.json` text.
pub fn entry_ownership(mcp_json: Option<&str>) -> EntryOwnership {
    let Some(text) = mcp_json.filter(|text| !text.trim().is_empty()) else {
        return EntryOwnership::Absent;
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return EntryOwnership::Absent;
    };
    match value
        .get("mcpServers")
        .and_then(|servers| servers.get(SERVER_KEY))
    {
        None => EntryOwnership::Absent,
        Some(entry) if is_owned_entry(entry) => EntryOwnership::Owned,
        Some(_) => EntryOwnership::Foreign,
    }
}

/// Write or remove the LMBrain-owned entry in `.mcp.json` text.
///
/// `definition` is `Some` to write the entry and `None` to remove it. A
/// foreign entry is never changed or removed. All other keys and servers
/// stay as they are. The result is the new text and the ownership after the
/// change.
pub fn apply_mcp_entry(
    existing: Option<&str>,
    definition: Option<Value>,
) -> Result<(String, EntryOwnership), String> {
    let mut value: Value = match existing {
        Some(text) if !text.trim().is_empty() => {
            serde_json::from_str(text).map_err(|error| error.to_string())?
        }
        _ => json!({}),
    };
    if !value.is_object() {
        value = json!({});
    }
    let object = value.as_object_mut().expect("value is an object");
    let servers = object.entry("mcpServers").or_insert_with(|| json!({}));
    if !servers.is_object() {
        *servers = json!({});
    }
    let servers = servers.as_object_mut().expect("mcpServers is an object");
    let ownership = match (servers.get(SERVER_KEY), definition) {
        (Some(entry), _) if !is_owned_entry(entry) => EntryOwnership::Foreign,
        (_, Some(definition)) => {
            servers.insert(SERVER_KEY.to_string(), definition);
            EntryOwnership::Owned
        }
        (_, None) => {
            servers.remove(SERVER_KEY);
            EntryOwnership::Absent
        }
    };
    let text = serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?;
    Ok((text, ownership))
}

/// Add the brain scope to the text of `.tokensave/config.json`.
///
/// The merge only appends. It keeps every other key and every value that is
/// already in `force_include` and `exclude`. It returns `None` when the text
/// already contains the full scope, so a second run writes nothing. A file
/// that is not a JSON object is refused: tokensave owns the file, and a
/// partial file can stop tokensave.
pub fn merge_brain_scope(config: &str) -> Result<Option<String>, String> {
    let mut value: Value = serde_json::from_str(config)
        .map_err(|error| format!("{CONFIG_PATH} is not valid JSON: {error}"))?;
    let Some(object) = value.as_object_mut() else {
        return Err(format!("{CONFIG_PATH} is not a JSON object"));
    };
    let mut changed = false;
    changed |= append_globs(object, "force_include", BRAIN_FORCE_INCLUDE)?;
    changed |= append_globs(object, "exclude", BRAIN_EXCLUDE)?;
    if !changed {
        return Ok(None);
    }
    serde_json::to_string_pretty(&value)
        .map(Some)
        .map_err(|error| error.to_string())
}

fn append_globs(
    object: &mut Map<String, Value>,
    key: &str,
    globs: &[&str],
) -> Result<bool, String> {
    let list = object.entry(key).or_insert_with(|| json!([]));
    let Some(list) = list.as_array_mut() else {
        return Err(format!("{CONFIG_PATH}: `{key}` is not a list"));
    };
    let mut changed = false;
    for glob in globs {
        if !list.iter().any(|item| item.as_str() == Some(glob)) {
            list.push(Value::String((*glob).to_string()));
            changed = true;
        }
    }
    Ok(changed)
}

/// Facts about the index that the files on disk give.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct IndexFacts {
    /// `.tokensave/tokensave.db` exists.
    pub present: bool,
    /// The default branch from `branch-meta.json`, when it is there.
    pub default_branch: Option<String>,
    /// The number of tracked branches in `branch-meta.json`.
    pub tracked_branches: u32,
    /// The size of the main index database in bytes.
    #[ts(type = "number | null")]
    pub db_bytes: Option<u64>,
    /// The last change of the main index database, RFC 3339.
    pub db_modified: Option<String>,
    /// The number of symbols in the index. `None` when the index cannot be read.
    pub nodes: Option<u32>,
    /// The number of relations between the symbols.
    pub edges: Option<u32>,
    /// The number of indexed files.
    pub files: Option<u32>,
    /// The last change in the working tree, RFC 3339: the newest of the HEAD
    /// commit and the files that git reports as changed. The index is fresh
    /// when it is newer than this time.
    pub tree_modified: Option<String>,
}

/// The path of the index database.
pub fn index_db_path(root: &Path) -> PathBuf {
    root.join(INDEX_DB)
}

/// True when the project has an index.
pub fn index_present(root: &Path) -> bool {
    index_db_path(root).is_file()
}

/// Read the facts about the index. This function never fails: a missing or
/// bad file gives empty facts.
pub fn read_index_facts(root: &Path) -> IndexFacts {
    let db = index_db_path(root);
    let metadata = std::fs::metadata(&db).ok().filter(|meta| meta.is_file());
    let mut facts = IndexFacts {
        present: metadata.is_some(),
        db_bytes: metadata.as_ref().map(|meta| meta.len()),
        db_modified: metadata
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .map(|time| chrono::DateTime::<chrono::Local>::from(time).to_rfc3339()),
        ..IndexFacts::default()
    };
    if let Some(meta) = std::fs::read_to_string(root.join(BRANCH_META_PATH))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    {
        facts.default_branch = meta
            .get("default_branch")
            .and_then(Value::as_str)
            .map(str::to_string);
        facts.tracked_branches = meta
            .get("branches")
            .and_then(Value::as_object)
            .map_or(0, |branches| branches.len() as u32);
    }
    if facts.present {
        if let Ok(connection) = crate::codebase::quality::open(&db) {
            let count = |table: &str| {
                connection
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                        row.get::<_, i64>(0)
                    })
                    .ok()
                    .and_then(|value| u32::try_from(value).ok())
            };
            facts.nodes = count("nodes");
            facts.edges = count("edges");
            facts.files = count("files");
        }
    }
    facts.tree_modified = tree_modified(root);
    facts
}

/// The last change in the working tree: the newest of the HEAD commit and
/// the changed files. The index and the runtime files of the app do not count.
pub fn tree_modified(root: &Path) -> Option<String> {
    use crate::codebase::git;
    let mut newest: Option<chrono::DateTime<chrono::FixedOffset>> = git::commit_date(root, "HEAD")
        .and_then(|date| chrono::DateTime::parse_from_rfc3339(&date).ok());
    for path in git::changed_files(root).unwrap_or_default() {
        if path.starts_with(".tokensave/") || path.starts_with(".lmbrain-lite/runtime/") {
            continue;
        }
        let Some(changed) = std::fs::metadata(root.join(path.trim_matches('"')))
            .ok()
            .and_then(|meta| meta.modified().ok())
        else {
            continue;
        };
        let changed = chrono::DateTime::<chrono::Local>::from(changed).fixed_offset();
        // `Option::is_none_or` needs Rust 1.82; the MSRV is lower.
        if newest.map_or(true, |current| changed > current) {
            newest = Some(changed);
        }
    }
    newest.map(|time| time.with_timezone(&chrono::Local).to_rfc3339())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition() -> Value {
        server_definition("C:/bin/tokensave.exe", Path::new("E:/work/project"))
    }

    #[test]
    fn the_definition_is_owned_and_pins_the_path() {
        let entry = definition();
        assert!(is_owned_entry(&entry));
        assert_eq!(entry["args"][0], "serve");
        assert_eq!(entry["args"][1], "--path");
        assert_eq!(entry["env"][UPDATE_CHECK_ENV], "off");
    }

    #[test]
    fn an_install_entry_is_foreign() {
        let install = json!({ "command": "tokensave", "args": ["serve"] });
        assert!(!is_owned_entry(&install));
        let extra_env = json!({
            "command": "tokensave",
            "args": ["serve", "--path", "/p"],
            "env": { UPDATE_CHECK_ENV: "off", "OTHER": "1" }
        });
        assert!(!is_owned_entry(&extra_env));
        let extra_key = json!({
            "command": "tokensave",
            "args": ["serve", "--path", "/p"],
            "env": { UPDATE_CHECK_ENV: "off" },
            "type": "stdio"
        });
        assert!(!is_owned_entry(&extra_key));
    }

    #[test]
    fn apply_writes_the_entry_and_keeps_other_servers() {
        let existing = r#"{"mcpServers":{"lmbrain-lite":{"command":"x","args":[]},"other":{"command":"y"}},"keep":1}"#;
        let (text, ownership) = apply_mcp_entry(Some(existing), Some(definition())).unwrap();
        assert_eq!(ownership, EntryOwnership::Owned);
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["keep"], 1);
        assert_eq!(value["mcpServers"]["other"]["command"], "y");
        assert_eq!(value["mcpServers"]["lmbrain-lite"]["command"], "x");
        assert!(is_owned_entry(&value["mcpServers"][SERVER_KEY]));
        assert_eq!(entry_ownership(Some(&text)), EntryOwnership::Owned);
    }

    #[test]
    fn apply_removes_only_an_owned_entry() {
        let (owned, _) = apply_mcp_entry(None, Some(definition())).unwrap();
        let (removed, ownership) = apply_mcp_entry(Some(&owned), None).unwrap();
        assert_eq!(ownership, EntryOwnership::Absent);
        assert_eq!(entry_ownership(Some(&removed)), EntryOwnership::Absent);

        let foreign = r#"{"mcpServers":{"tokensave":{"command":"tokensave","args":["serve"]}}}"#;
        let (kept, ownership) = apply_mcp_entry(Some(foreign), None).unwrap();
        assert_eq!(ownership, EntryOwnership::Foreign);
        let value: Value = serde_json::from_str(&kept).unwrap();
        assert_eq!(value["mcpServers"][SERVER_KEY]["args"], json!(["serve"]));
    }

    #[test]
    fn apply_never_replaces_a_foreign_entry() {
        let foreign = r#"{"mcpServers":{"tokensave":{"command":"tokensave","args":["serve"]}}}"#;
        let (text, ownership) = apply_mcp_entry(Some(foreign), Some(definition())).unwrap();
        assert_eq!(ownership, EntryOwnership::Foreign);
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["mcpServers"][SERVER_KEY]["command"], "tokensave");
    }

    #[test]
    fn apply_rejects_invalid_json() {
        assert!(apply_mcp_entry(Some("{nope"), Some(definition())).is_err());
    }

    #[test]
    fn merge_appends_the_scope_and_keeps_operator_values() {
        let config = r#"{"version":1,"root_dir":"/p","exclude":["**/target"],"force_include":[".github/**"],"max_file_size":1000}"#;
        let merged = merge_brain_scope(config)
            .unwrap()
            .expect("first merge writes");
        let value: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["max_file_size"], 1000);
        let exclude = value["exclude"].as_array().unwrap();
        assert_eq!(exclude[0], "**/target");
        assert!(exclude.iter().any(|item| item == ".lmbrain-lite/LOG.md"));
        let include = value["force_include"].as_array().unwrap();
        assert_eq!(include[0], ".github/**");
        assert!(include
            .iter()
            .any(|item| item == ".lmbrain-lite/knowledge/**"));
        assert_eq!(
            merge_brain_scope(&merged).unwrap(),
            None,
            "second merge writes nothing"
        );
    }

    #[test]
    fn merge_adds_missing_lists() {
        let merged = merge_brain_scope(r#"{"version":1}"#).unwrap().unwrap();
        let value: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(
            value["force_include"].as_array().unwrap().len(),
            BRAIN_FORCE_INCLUDE.len()
        );
        assert_eq!(
            value["exclude"].as_array().unwrap().len(),
            BRAIN_EXCLUDE.len()
        );
    }

    #[test]
    fn merge_refuses_a_bad_file() {
        assert!(merge_brain_scope("not json").is_err());
        assert!(merge_brain_scope("[1,2]").is_err());
        assert!(merge_brain_scope(r#"{"exclude":"x"}"#).is_err());
    }

    #[test]
    fn index_facts_count_the_graph() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(INDEX_DIR)).unwrap();
        let connection = rusqlite::Connection::open(dir.path().join(INDEX_DB)).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE nodes (id TEXT); CREATE TABLE edges (id INTEGER); CREATE TABLE files (path TEXT);
                 INSERT INTO nodes VALUES ('a'), ('b'), ('c'); INSERT INTO edges VALUES (1), (2);
                 INSERT INTO files VALUES ('x.rs');",
            )
            .unwrap();
        drop(connection);

        let facts = read_index_facts(dir.path());

        assert_eq!(
            (facts.nodes, facts.edges, facts.files),
            (Some(3), Some(2), Some(1))
        );
        // Not a repository: no tree time.
        assert_eq!(facts.tree_modified, None);
    }

    #[test]
    fn the_tree_time_follows_the_changed_files() {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .current_dir(dir.path())
                .args(args)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "tests@example.com"]);
        git(&["config", "user.name", "Tests"]);
        std::fs::write(dir.path().join("a.txt"), "a").unwrap();
        git(&["add", "-A"]);
        git(&[
            "commit",
            "-q",
            "-m",
            "one",
            "--date",
            "2020-01-01T00:00:00Z",
        ]);
        let committed = tree_modified(dir.path()).unwrap();
        assert!(chrono::DateTime::parse_from_rfc3339(&committed).is_ok());

        std::fs::write(dir.path().join("b.txt"), "b").unwrap();
        let changed = tree_modified(dir.path()).unwrap();
        assert!(
            chrono::DateTime::parse_from_rfc3339(&changed).unwrap()
                >= chrono::DateTime::parse_from_rfc3339(&committed).unwrap()
        );
        assert_eq!(
            crate::codebase::git::changed_files(dir.path()),
            Some(vec!["b.txt".to_string()])
        );
        assert!(crate::codebase::git::version().is_some());
    }

    #[test]
    fn index_facts_read_the_branch_meta() {
        let dir =
            std::env::temp_dir().join(format!("lmbrain-code-index-facts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!read_index_facts(&dir).present);
        std::fs::create_dir_all(dir.join(INDEX_DIR)).unwrap();
        std::fs::write(dir.join(INDEX_DB), b"db").unwrap();
        std::fs::write(
            dir.join(BRANCH_META_PATH),
            r#"{"default_branch":"main","branches":{"main":{"db_file":"tokensave.db"}}}"#,
        )
        .unwrap();
        let facts = read_index_facts(&dir);
        assert!(facts.present);
        assert!(index_present(&dir));
        assert_eq!(facts.default_branch.as_deref(), Some("main"));
        assert_eq!(facts.tracked_branches, 1);
        assert_eq!(facts.db_bytes, Some(2));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
