//! The MCP page data that comes from the sources of truth (#34): the tools
//! of the sidecar, read from its registry, and the other MCP servers that
//! the registration files of the workspace declare.
//!
//! The app starts none of these servers. It reads the registry, which is
//! compiled in, and the two registration files.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use toml_edit::{DocumentMut, Item};
use ts_rs::TS;

use lmbrain_core::code_index;
use lmbrain_core::harness_environment::{BROWSER_MCP_SERVER_KEY, CODEX_PROJECT_CONFIG_PATH};

/// The key of the sidecar in the two registration files.
const SIDECAR_KEY: &str = "lmbrain-lite";
const CLAUDE_FILE: &str = ".mcp.json";

/// One tool of the sidecar, with the text that the agent sees in
/// `tools/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct McpToolEntry {
    pub name: String,
    pub category: String,
    pub description: String,
    /// The parameters of the input schema: the required ones first, then by name.
    pub parameters: Vec<McpToolParameter>,
    /// True when the tool writes: each tool that writes accepts `by`.
    pub writes: bool,
}

/// One parameter of a tool, from its JSON schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct McpToolParameter {
    pub name: String,
    /// A short form of the type, for example `string`, `integer 1–200`,
    /// `open | done | blocked` or `object[]`.
    pub kind: String,
    pub required: bool,
    pub description: Option<String>,
}

/// Who wrote a server entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum McpServerWriter {
    /// The app wrote the entry: the code index or the browser capability.
    App,
    Operator,
}

/// One MCP server of the workspace that is not the sidecar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct McpServerEntry {
    pub name: String,
    /// `claude-code` or `codex`: the host that reads `file`.
    pub host: String,
    /// The registration file, relative to the root of the workspace.
    pub file: String,
    /// The command, or the URL of a remote server. Empty when the entry has
    /// neither.
    pub command: String,
    pub args: Vec<String>,
    pub written_by: McpServerWriter,
    /// Why the app wrote the entry. `None` for an entry of the operator.
    pub purpose: Option<String>,
}

/// The tools of the sidecar, in registry order.
pub fn tool_catalog() -> Vec<McpToolEntry> {
    lmbrain_lite_mcp::TOOLS
        .iter()
        .map(|spec| {
            let schema = (spec.schema_fn)();
            let parameters = tool_parameters(&schema);
            McpToolEntry {
                name: spec.name.to_string(),
                category: spec.category.to_string(),
                description: spec.description.to_string(),
                writes: parameters.iter().any(|parameter| parameter.name == "by"),
                parameters,
            }
        })
        .collect()
}

fn tool_parameters(schema: &Value) -> Vec<McpToolParameter> {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut parameters: Vec<McpToolParameter> = properties
        .iter()
        .map(|(name, property)| McpToolParameter {
            name: name.clone(),
            kind: schema_kind(property),
            required: required.contains(&name.as_str()),
            description: property
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
        .collect();
    parameters.sort_by(|a, b| {
        b.required
            .cmp(&a.required)
            .then_with(|| a.name.cmp(&b.name))
    });
    parameters
}

/// A short, readable form of a JSON schema type.
fn schema_kind(property: &Value) -> String {
    if let Some(values) = property.get("enum").and_then(Value::as_array) {
        return values
            .iter()
            .map(|value| match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" | ");
    }
    let kind = match property.get("type") {
        Some(Value::String(kind)) => kind.clone(),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" | "),
        _ if property.get("oneOf").is_some() || property.get("anyOf").is_some() => {
            "one of several".into()
        }
        _ => "any".into(),
    };
    match kind.as_str() {
        "array" => {
            let item = property
                .get("items")
                .map(schema_kind)
                .unwrap_or_else(|| "any".into());
            if item.contains(' ') {
                format!("({item})[]")
            } else {
                format!("{item}[]")
            }
        }
        "integer" | "number" => {
            match (
                property.get("minimum").and_then(Value::as_i64),
                property.get("maximum").and_then(Value::as_i64),
            ) {
                (Some(min), Some(max)) => format!("{kind} {min}–{max}"),
                (Some(min), None) => format!("{kind} ≥ {min}"),
                (None, Some(max)) => format!("{kind} ≤ {max}"),
                (None, None) => kind,
            }
        }
        _ => kind,
    }
}

/// The servers of `.mcp.json` and `.codex/config.toml`, without the
/// sidecar. A file that is missing or that does not parse gives no entry.
pub fn other_servers(root: &Path) -> Vec<McpServerEntry> {
    let mut servers = Vec::new();
    if let Ok(text) = std::fs::read_to_string(root.join(CLAUDE_FILE)) {
        servers.extend(claude_servers(&text));
    }
    if let Ok(text) = std::fs::read_to_string(root.join(CODEX_PROJECT_CONFIG_PATH)) {
        servers.extend(codex_servers(&text));
    }
    servers
}

fn claude_servers(text: &str) -> Vec<McpServerEntry> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(servers) = value.get("mcpServers").and_then(Value::as_object) else {
        return Vec::new();
    };
    servers
        .iter()
        .filter(|(name, _)| name.as_str() != SIDECAR_KEY)
        .map(|(name, entry)| {
            let purpose = if name == code_index::SERVER_KEY && code_index::is_owned_entry(entry) {
                Some("Code Index")
            } else if name == BROWSER_MCP_SERVER_KEY {
                // The key is reserved: the app writes it and removes it.
                Some("Browser capability")
            } else {
                None
            };
            McpServerEntry {
                name: name.clone(),
                host: "claude-code".into(),
                file: CLAUDE_FILE.into(),
                command: entry
                    .get("command")
                    .or_else(|| entry.get("url"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                args: entry
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|args| {
                        args.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
                written_by: if purpose.is_some() {
                    McpServerWriter::App
                } else {
                    McpServerWriter::Operator
                },
                purpose: purpose.map(str::to_string),
            }
        })
        .collect()
}

/// The app writes only the sidecar in the Codex file, thus each other
/// entry is of the operator.
fn codex_servers(text: &str) -> Vec<McpServerEntry> {
    let Ok(doc) = text.parse::<DocumentMut>() else {
        return Vec::new();
    };
    let Some(servers) = doc.get("mcp_servers").and_then(Item::as_table_like) else {
        return Vec::new();
    };
    servers
        .iter()
        .filter(|(name, _)| *name != SIDECAR_KEY)
        .map(|(name, entry)| McpServerEntry {
            name: name.to_string(),
            host: "codex".into(),
            file: CODEX_PROJECT_CONFIG_PATH.into(),
            command: entry
                .get("command")
                .or_else(|| entry.get("url"))
                .and_then(Item::as_str)
                .unwrap_or_default()
                .to_string(),
            args: entry
                .get("args")
                .and_then(Item::as_array)
                .map(|args| {
                    args.iter()
                        .filter_map(|arg| arg.as_str())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            written_by: McpServerWriter::Operator,
            purpose: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::{other_servers, schema_kind, tool_catalog, tool_parameters, McpServerWriter};

    #[test]
    fn the_catalog_is_the_registry_of_the_sidecar() {
        let catalog = tool_catalog();
        // `tools()` is the answer to `tools/list`: what the agent sees.
        let listed = lmbrain_lite_mcp::tools();
        assert!(!catalog.is_empty());
        assert_eq!(catalog.len(), listed.len());
        for (entry, tool) in catalog.iter().zip(&listed) {
            assert_eq!(tool["name"], entry.name.as_str());
            assert_eq!(tool["description"], entry.description.as_str());
        }
        for (entry, spec) in catalog.iter().zip(lmbrain_lite_mcp::TOOLS) {
            assert_eq!(entry.category, spec.category);
        }
        let digest = catalog
            .iter()
            .find(|tool| tool.name == "lite_digest")
            .unwrap();
        assert!(digest.parameters.is_empty());
        assert!(!digest.writes);
        let task_set = catalog
            .iter()
            .find(|tool| tool.name == "lite_task_set")
            .unwrap();
        assert!(task_set.writes);
        assert!(task_set
            .parameters
            .iter()
            .any(|p| p.name == "state" && p.required));
    }

    #[test]
    fn the_parameters_have_a_short_kind() {
        let schema = json!({
            "type": "object",
            "required": ["id"],
            "properties": {
                "id": {"type": "string", "description": "The id."},
                "state": {"enum": ["open", "done"]},
                "limit": {"type": "integer", "minimum": 1, "maximum": 200},
                "tags": {"type": "array", "items": {"type": "string"}},
                "steps": {"type": "array", "items": {"enum": ["a", "b"]}},
                "free": {}
            }
        });

        let parameters = tool_parameters(&schema);
        let kinds: Vec<(&str, &str, bool)> = parameters
            .iter()
            .map(|p| (p.name.as_str(), p.kind.as_str(), p.required))
            .collect();

        assert!(kinds.contains(&("id", "string", true)));
        assert!(kinds.contains(&("state", "open | done", false)));
        assert!(kinds.contains(&("limit", "integer 1–200", false)));
        assert!(kinds.contains(&("tags", "string[]", false)));
        assert!(kinds.contains(&("steps", "(a | b)[]", false)));
        assert!(kinds.contains(&("free", "any", false)));
        assert_eq!(parameters[0].description.as_deref(), Some("The id."));
        assert_eq!(
            schema_kind(&json!({"type": ["string", "null"]})),
            "string | null"
        );
    }

    #[test]
    fn the_other_servers_are_listed_and_the_ones_of_the_app_are_marked() {
        let dir = tempfile::tempdir().unwrap();
        let owned = lmbrain_core::code_index::server_definition("C:/bin/tokensave.exe", dir.path());
        let config = json!({
            "mcpServers": {
                "lmbrain-lite": { "command": "lmbrain-lite-mcp", "args": ["--root", "."] },
                "tokensave": owned,
                "lmbrain-browser": { "command": "node", "args": ["node_modules/@playwright/mcp/cli.js", "--isolated"] },
                "github": { "command": "npx", "args": ["-y", "github-mcp"] },
                "docs": { "type": "http", "url": "https://example.test/mcp" }
            }
        });
        fs::write(dir.path().join(".mcp.json"), config.to_string()).unwrap();
        fs::create_dir_all(dir.path().join(".codex")).unwrap();
        fs::write(
            dir.path().join(".codex/config.toml"),
            "[mcp_servers.lmbrain-lite]\ncommand = \"lmbrain-lite-mcp\"\n\n[mcp_servers.tokensave]\ncommand = \"tokensave\"\nargs = [\"serve\"]\n",
        )
        .unwrap();

        let servers = other_servers(dir.path());
        let find = |host: &str, name: &str| {
            servers
                .iter()
                .find(|server| server.host == host && server.name == name)
                .unwrap_or_else(|| panic!("{host}/{name} is missing"))
        };

        assert_eq!(servers.len(), 5);
        assert!(servers.iter().all(|server| server.name != "lmbrain-lite"));

        let tokensave = find("claude-code", "tokensave");
        assert_eq!(tokensave.written_by, McpServerWriter::App);
        assert_eq!(tokensave.purpose.as_deref(), Some("Code Index"));
        assert_eq!(tokensave.command, "C:/bin/tokensave.exe");
        assert_eq!(tokensave.args[0], "serve");

        assert_eq!(
            find("claude-code", "lmbrain-browser").written_by,
            McpServerWriter::App
        );
        assert_eq!(
            find("claude-code", "github").written_by,
            McpServerWriter::Operator
        );
        assert_eq!(
            find("claude-code", "docs").command,
            "https://example.test/mcp"
        );

        let codex = find("codex", "tokensave");
        assert_eq!(codex.written_by, McpServerWriter::Operator);
        assert_eq!(codex.file, ".codex/config.toml");
        assert_eq!(codex.args, ["serve"]);
    }

    #[test]
    fn a_tokensave_entry_of_a_different_form_is_of_the_operator() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(".mcp.json"),
            r#"{"mcpServers":{"tokensave":{"command":"tokensave","args":["serve"]}}}"#,
        )
        .unwrap();
        let servers = other_servers(dir.path());
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].written_by, McpServerWriter::Operator);
        assert_eq!(servers[0].purpose, None);
    }

    #[test]
    fn missing_or_broken_files_give_no_server() {
        let dir = tempfile::tempdir().unwrap();
        assert!(other_servers(dir.path()).is_empty());
        fs::write(dir.path().join(".mcp.json"), "{ not json").unwrap();
        fs::create_dir_all(dir.path().join(".codex")).unwrap();
        fs::write(dir.path().join(".codex/config.toml"), "= broken").unwrap();
        assert!(other_servers(dir.path()).is_empty());
    }
}
