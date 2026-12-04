pub mod presence;
pub mod registry;

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

pub use registry::{call, tools, ToolSpec, TOOLS};

/// Resolve the workspace root: explicit `--root <path>`/`--root=<path>` wins, then
/// `LMBRAIN_ROOT`, then the launch directory.
pub fn resolve_root(
    args: impl Iterator<Item = String>,
    env: Option<String>,
    cwd: Option<PathBuf>,
) -> PathBuf {
    let mut args = args;
    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--root=") {
            return PathBuf::from(value);
        }
        if arg == "--root" {
            if let Some(value) = args.next() {
                return PathBuf::from(value);
            }
        }
    }

    if let Some(value) = env.filter(|value| !value.trim().is_empty()) {
        return PathBuf::from(value);
    }

    cwd.unwrap_or_else(|| PathBuf::from("."))
}

pub fn reply(id: Value, result: Result<Value, String>) {
    let response = match result {
        Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
        Err(message) => {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":message}})
        }
    };
    println!("{response}");
    let _ = io::stdout().flush();
}

/// What the host shows to the agent for the whole session: where to start,
/// the writing rules, and when to record kit feedback (#45).
pub fn instructions() -> String {
    format!(
        "LMBrain Lite keeps the project brain in .lmbrain-lite/. Start each session with lite_digest, and follow .lmbrain-lite/AGENT.md. {} {}",
        lmbrain_core::writing::WRITING_RULES,
        lmbrain_core::KIT_FEEDBACK_RULE
    )
}

pub fn handle(root: &Path, request: &Value) -> Result<Value, String> {
    match request.get("method").and_then(Value::as_str) {
        Some("initialize") => Ok(json!({
            "protocolVersion":"2024-11-05",
            "capabilities":{"tools":{}},
            "serverInfo":{"name":"lmbrain-lite-mcp","version":env!("CARGO_PKG_VERSION")},
            "instructions": instructions()
        })),
        Some("tools/list") => Ok(json!({ "tools": tools() })),
        Some("tools/call") => call(root, request.get("params").unwrap_or(&Value::Null)),
        _ => Err("method not found".into()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{json, Value};

    use super::{handle, resolve_root};

    fn args(items: &[&str]) -> std::vec::IntoIter<String> {
        items
            .iter()
            .map(|item| item.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn flag_space_form_wins() {
        let root = resolve_root(
            args(&["--root", "/ws"]),
            Some("/env".into()),
            Some(PathBuf::from("/cwd")),
        );
        assert_eq!(root, PathBuf::from("/ws"));
    }

    #[test]
    fn flag_equals_form_wins() {
        let root = resolve_root(
            args(&["--root=/ws"]),
            Some("/env".into()),
            Some(PathBuf::from("/cwd")),
        );
        assert_eq!(root, PathBuf::from("/ws"));
    }

    #[test]
    fn env_used_when_no_flag() {
        let root = resolve_root(args(&[]), Some("/env".into()), Some(PathBuf::from("/cwd")));
        assert_eq!(root, PathBuf::from("/env"));
    }

    #[test]
    fn cwd_is_last_resort() {
        let root = resolve_root(args(&[]), Some("  ".into()), Some(PathBuf::from("/cwd")));
        assert_eq!(root, PathBuf::from("/cwd"));
    }

    #[test]
    fn initialize_and_list_expose_lite_tools() {
        let dir = tempfile::tempdir().unwrap();
        let init = handle(dir.path(), &json!({"method":"initialize"})).unwrap();
        assert_eq!(init["serverInfo"]["name"], "lmbrain-lite-mcp");
        // The host shows the instructions to the agent for the whole session (#45).
        let instructions = init["instructions"].as_str().unwrap();
        assert!(instructions.contains("lite_digest"));
        assert!(instructions.contains("ASD-STE100"));
        assert!(instructions.contains("lmbrain_feedback_record"));

        let list = handle(dir.path(), &json!({"method":"tools/list"})).unwrap();
        let names: Vec<&str> = list["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        for expected in [
            "lite_digest",
            "lite_memory_list",
            "lite_memory_get",
            "lite_memory_remember",
            "lite_memory_archive",
            "lite_roadmap",
            "lite_milestone_create",
            "lite_milestone_status",
            "lite_milestone_update",
            "lite_milestone_note_append",
            "lite_milestones_reorder",
            "lite_task_add",
            "lite_task_set",
            "lite_log",
            "lite_log_read",
            "lite_note_set",
            "dream_capture",
            "lmbrain_feedback_record",
            "harness_config_get",
        ] {
            assert!(names.contains(&expected), "missing {expected}");
        }
        assert!(!names
            .iter()
            .any(|name| name.starts_with("spec_") || name.starts_with("review_")));
        // The app-side sub-agent dispatch went in 1.0.0 (#29).
        assert!(!names.iter().any(|name| name.contains("subagent")));

        let unknown = handle(dir.path(), &json!({"method":"nope"}));
        assert_eq!(unknown, Err("method not found".into()));
        let missing: Result<Value, String> = handle(
            dir.path(),
            &json!({"method":"tools/call","params":{"name":"nope"}}),
        );
        assert_eq!(missing, Err("unknown tool".into()));
    }
}
