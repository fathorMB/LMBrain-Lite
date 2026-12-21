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

/// The alerts that this session already got (#96, #100). The sidecar is one
/// process for each session, so a cursor in memory gives each alert one
/// time to each session.
#[derive(Debug, Default)]
pub struct AlertCursor {
    delivered: std::collections::HashSet<String>,
}

impl AlertCursor {
    /// Add the new alerts to the result of a tool call as one more text
    /// item: `{"peer_alerts": [...]}`. `lite_digest` shows all open alerts,
    /// so after it the cursor marks them as given and adds nothing.
    pub fn attach(&mut self, root: &Path, tool: &str, result: &mut Value) {
        let alerts = lmbrain_core::peering::compute_alerts(root, Some(std::process::id()));
        let fresh: Vec<_> = alerts
            .into_iter()
            .filter(|alert| self.delivered.insert(alert.id.clone()))
            .collect();
        if fresh.is_empty() || tool == "lite_digest" {
            return;
        }
        if let Some(content) = result.get_mut("content").and_then(Value::as_array_mut) {
            content.push(json!({
                "type": "text",
                "text": json!({ "peer_alerts": fresh }).to_string()
            }));
        }
    }
}

/// [`handle`], with the new alerts added to each successful tool call.
pub fn handle_with_alerts(
    root: &Path,
    request: &Value,
    cursor: &mut AlertCursor,
) -> Result<Value, String> {
    let mut result = handle(root, request)?;
    if request.get("method").and_then(Value::as_str) == Some("tools/call") {
        let tool = request
            .get("params")
            .and_then(|params| params.get("name"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        cursor.attach(root, tool, &mut result);
    }
    Ok(result)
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

        for expected in [
            "lite_claim",
            "lite_release",
            "lite_notice",
            "lite_task_renumber",
            "lite_roadmap_regenerate",
            "lite_perf_reference_set",
        ] {
            assert!(names.contains(&expected), "missing {expected}");
        }

        let unknown = handle(dir.path(), &json!({"method":"nope"}));
        assert_eq!(unknown, Err("method not found".into()));
        let missing: Result<Value, String> = handle(
            dir.path(),
            &json!({"method":"tools/call","params":{"name":"nope"}}),
        );
        assert_eq!(missing, Err("unknown tool".into()));
    }

    fn call(
        root: &std::path::Path,
        cursor: &mut super::AlertCursor,
        name: &str,
        arguments: Value,
    ) -> Value {
        super::handle_with_alerts(
            root,
            &json!({"method":"tools/call","params":{"name":name,"arguments":arguments}}),
            cursor,
        )
        .unwrap()
    }

    fn alerts_of(result: &Value) -> Vec<Value> {
        result["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| serde_json::from_str::<Value>(item["text"].as_str()?).ok())
            .filter_map(|value| value.get("peer_alerts").cloned())
            .flat_map(|alerts| alerts.as_array().cloned().unwrap_or_default())
            .collect()
    }

    #[test]
    fn each_session_gets_each_peer_alert_one_time() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".lmbrain-lite/milestones")).unwrap();
        let mut cursor = super::AlertCursor::default();
        call(
            root,
            &mut cursor,
            "lite_milestone_create",
            json!({"title":"Arena","outcome":"It works.","tasks":["Add the arena.","Add the camera."]}),
        );
        call(
            root,
            &mut cursor,
            "lite_task_set",
            json!({"milestone_id":"M-01","task_id":"T-02","state":"blocked","reason":"needs the arena","waits_for":["M-01/T-01"]}),
        );
        // A peer on the same project reports a broken main.
        let dir_peering = root.join(".lmbrain-lite/runtime/peering");
        std::fs::create_dir_all(dir_peering.join("peers")).unwrap();
        let now = lmbrain_core::peering::now_secs();
        std::fs::write(
            dir_peering.join("state.json"),
            json!({"mode":"peered","machine":"studio","peers":["laptop"],"updated":now})
                .to_string(),
        )
        .unwrap();
        std::fs::write(dir_peering.join("peers/laptop.json"), json!({"received": now, "snapshot": {
            "machine":"laptop","app":"1.4.0","project":"p","taken":now,
            "git":{"head":"abc","ahead":0,"behind":0,"dirty":[]},
            "sessions":[],"active":[],"task_states":{"M-01/T-01":"done"},"claims":[],
            "notices":[{"id":"N-1","kind":"main-broken","text":"main does not compile.","by":"lead@laptop","at":now}],
            "log":[],"max_ids":{"milestone":1,"tasks":{}},"main_health":{"state":"broken"}
        }}).to_string()).unwrap();

        let first = call(root, &mut cursor, "lite_roadmap", json!({"brief": true}));
        let kinds: Vec<String> = alerts_of(&first)
            .iter()
            .map(|a| a["kind"].as_str().unwrap().to_string())
            .collect();
        assert!(kinds.contains(&"main-broken".to_string()), "{kinds:?}");
        assert!(
            kinds.contains(&"dependency-done-local".to_string()),
            "{kinds:?}"
        );
        let second = call(root, &mut cursor, "lite_roadmap", json!({"brief": true}));
        assert!(alerts_of(&second).is_empty(), "one time only");
        // A new session gets them again; the digest shows them in peering.alerts.
        let mut other = super::AlertCursor::default();
        let digest = call(root, &mut other, "lite_digest", json!({}));
        assert!(alerts_of(&digest).is_empty());
        let text: Value =
            serde_json::from_str(digest["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text["peering"]["mode"], "peered");
        assert_eq!(text["peering"]["alerts"].as_array().unwrap().len(), 2);

        // The claim and notice tools.
        let claim = call(
            root,
            &mut cursor,
            "lite_claim",
            json!({"target":"M-01/T-01","paths":["Assets/Arena.unity"]}),
        );
        assert!(claim["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"recorded\":true"));
        let notice = call(
            root,
            &mut cursor,
            "lite_notice",
            json!({"kind":"heads-up","text":"Renamed the arena prefab."}),
        );
        assert!(notice["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("heads-up"));
        let regenerated = call(root, &mut cursor, "lite_roadmap_regenerate", json!({}));
        assert!(regenerated["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("regenerated"));
    }
}
