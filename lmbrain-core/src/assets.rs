//! The asset manifest of a game project (#80): source, prompt, preview,
//! triangles, licence, cost and status of each asset.
//!
//! The agent adds and changes entries with `lite_asset_set`. Only the
//! operator approves an asset, or rejects an asset in review, on the Assets
//! page. Each change writes one log line.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use chrono::{Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    frontmatter::atomic_write,
    lite::{append_log_line, ensure_kit, LiteError},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
    perf::{check_id, triangle_budgets},
};

pub const ASSET_MANIFEST_PATH: &str = ".lmbrain-lite/assets/manifest.json";
pub const ASSET_STATUSES: [&str; 6] = [
    "proposed",
    "generated",
    "imported",
    "in-review",
    "approved",
    "rejected",
];
pub const ASSET_SOURCES: [&str; 4] = ["generator", "store", "procedural", "operator"];
const PREVIEW_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// One entry of `assets/manifest.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct AssetEntry {
    pub id: String,
    pub name: String,
    /// The asset class: a key of `triangles_by_asset_class` in `budgets.json`.
    pub class: String,
    /// `generator`, `store`, `procedural` or `operator`.
    pub source: String,
    /// The tool or store, for example `meshy`.
    pub generator: Option<String>,
    pub prompt: String,
    /// A picture of the asset, relative to the workspace root.
    pub preview: Option<String>,
    /// The asset file, relative to the workspace root.
    pub path: Option<String>,
    pub triangles: Option<u32>,
    pub licence: String,
    /// Generator credits, or the price of a store asset.
    pub cost: f64,
    pub status: String,
    /// The last note of the operator or the agent.
    pub note: Option<String>,
    pub updated: String,
    pub by: String,
}

/// What the Assets page shows.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct AssetBoardData {
    pub manifest_found: bool,
    pub assets: Vec<AssetEntry>,
    pub triangle_budgets: BTreeMap<String, f64>,
    /// The asset classes with no mesh: no triangle budget, no warning (#103).
    #[serde(default)]
    pub classes_without_mesh: Vec<String>,
    /// Entries that the app cannot read or that break a rule.
    pub problems: Vec<String>,
}

/// The input of `lite_asset_set`. Only the given fields change.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct AssetSetInput {
    pub id: String,
    pub name: Option<String>,
    pub class: Option<String>,
    pub source: Option<String>,
    pub generator: Option<String>,
    pub prompt: Option<String>,
    pub preview: Option<String>,
    pub path: Option<String>,
    pub triangles: Option<u32>,
    pub licence: Option<String>,
    pub cost: Option<f64>,
    pub status: Option<String>,
    pub note: Option<String>,
    pub by: String,
}

fn invalid(message: impl Into<String>) -> LiteError {
    LiteError::Invalid(message.into())
}

fn now_second() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn text(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim)
}

/// The status changes that the agent can make. `approved` and the
/// rejection of an asset in review belong to the operator.
fn transition_allowed(from: &str, to: &str) -> bool {
    from == to
        || matches!(
            (from, to),
            ("proposed", "generated" | "imported" | "rejected")
                | (
                    "generated",
                    "proposed" | "imported" | "in-review" | "rejected"
                )
                | ("imported", "in-review" | "rejected")
                | (
                    "in-review",
                    "generated" | "imported" | "approved" | "rejected"
                )
                | ("approved", "in-review")
                | ("rejected", "proposed" | "generated" | "imported")
        )
}

fn operator_only(from: Option<&str>, to: &str) -> bool {
    to == "approved" || (from == Some("in-review") && to == "rejected")
}

fn safe_relative(path: &str, name: &str) -> Result<String, LiteError> {
    let normalized = path.trim().replace('\\', "/");
    if normalized.is_empty()
        || Path::new(&normalized).is_absolute()
        || normalized.starts_with('/')
        || normalized
            .split('/')
            .any(|segment| segment == ".." || segment.is_empty())
    {
        return Err(invalid(format!(
            "{name} must be a relative path without parent traversal"
        )));
    }
    Ok(normalized)
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|extension| PREVIEW_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn read_manifest(root: &Path) -> Result<Option<Map<String, Value>>, LiteError> {
    let text = match fs::read_to_string(root.join(ASSET_MANIFEST_PATH)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(map)) => Ok(Some(map)),
        Ok(_) => Err(invalid("assets/manifest.json must contain a JSON object")),
        Err(error) => Err(invalid(format!(
            "assets/manifest.json is not valid JSON: {error}"
        ))),
    }
}

/// Read the manifest and the triangle budgets. Problems do not stop the read.
pub fn read_asset_board(root: impl AsRef<Path>) -> Result<AssetBoardData, LiteError> {
    let root = root.as_ref();
    let mut data = AssetBoardData {
        triangle_budgets: triangle_budgets(root),
        classes_without_mesh: crate::perf::classes_without_mesh(root),
        ..AssetBoardData::default()
    };
    let map = match read_manifest(root) {
        Ok(Some(map)) => map,
        Ok(None) => return Ok(data),
        Err(error) => {
            data.manifest_found = true;
            data.problems.push(error.to_string());
            return Ok(data);
        }
    };
    data.manifest_found = true;
    let entries = match map.get("assets") {
        None => Vec::new(),
        Some(Value::Array(entries)) => entries.clone(),
        Some(_) => {
            data.problems
                .push("assets of the manifest must be an array".into());
            Vec::new()
        }
    };
    let mut seen = BTreeSet::new();
    for (index, entry) in entries.into_iter().enumerate() {
        let asset: AssetEntry = match serde_json::from_value(entry) {
            Ok(asset) => asset,
            Err(error) => {
                data.problems
                    .push(format!("asset {} is not valid: {error}", index + 1));
                continue;
            }
        };
        if asset.id.trim().is_empty() {
            data.problems.push(format!("asset {} has no id", index + 1));
            continue;
        }
        if !seen.insert(asset.id.clone()) {
            data.problems
                .push(format!("asset id {} occurs more than once", asset.id));
        }
        if !ASSET_STATUSES.contains(&asset.status.as_str()) {
            data.problems.push(format!(
                "asset {} has the unknown status {}",
                asset.id, asset.status
            ));
        }
        if !ASSET_SOURCES.contains(&asset.source.as_str()) {
            data.problems.push(format!(
                "asset {} has the unknown source {}",
                asset.id, asset.source
            ));
        }
        data.assets.push(asset);
    }
    Ok(data)
}

/// Add or change one manifest entry and append a log line.
pub fn asset_set(root: impl AsRef<Path>, input: AssetSetInput) -> Result<AssetEntry, LiteError> {
    write_asset(root.as_ref(), input, false)
}

/// The verdict of the operator on an asset in review. The note goes to the
/// manifest and to the log, where the agent reads it.
pub fn asset_review(
    root: impl AsRef<Path>,
    id: &str,
    approve: bool,
    note: &str,
) -> Result<AssetEntry, LiteError> {
    let note = note.trim();
    if !approve && note.is_empty() {
        return Err(invalid("a rejection needs a note"));
    }
    let root = root.as_ref();
    let current = read_asset_board(root)?
        .assets
        .into_iter()
        .find(|asset| asset.id == id)
        .ok_or_else(|| LiteError::NotFound(format!("asset {id}")))?;
    if current.status != "in-review" {
        return Err(invalid(format!(
            "asset {id} is {}; the operator approves or rejects only an asset in review",
            current.status
        )));
    }
    write_asset(
        root,
        AssetSetInput {
            id: id.to_string(),
            status: Some(if approve { "approved" } else { "rejected" }.into()),
            note: Some(note.to_string()),
            by: "operator".into(),
            ..AssetSetInput::default()
        },
        true,
    )
}

fn write_asset(root: &Path, input: AssetSetInput, operator: bool) -> Result<AssetEntry, LiteError> {
    let by = input.by.trim();
    if by.is_empty() {
        return Err(invalid("by must contain text"));
    }
    let id = input.id.trim();
    check_id(id, "id")?;
    if let Some(status) = text(&input.status) {
        if !ASSET_STATUSES.contains(&status) {
            return Err(invalid(format!(
                "status must be one of {}",
                ASSET_STATUSES.join(", ")
            )));
        }
    }
    if let Some(source) = text(&input.source) {
        if !ASSET_SOURCES.contains(&source) {
            return Err(invalid(format!(
                "source must be one of {}",
                ASSET_SOURCES.join(", ")
            )));
        }
    }
    if let Some(cost) = input.cost {
        if !cost.is_finite() || cost < 0.0 {
            return Err(invalid("cost must be a finite number of 0 or more"));
        }
    }
    for (value, name) in [(&input.name, "name"), (&input.licence, "licence")] {
        if value
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
        {
            return Err(invalid(format!("{name} must contain text")));
        }
    }

    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let preview = match text(&input.preview) {
        Some(preview) => {
            let preview = safe_relative(preview, "preview")?;
            let resolved = guard.resolve_existing(Path::new(&preview))?;
            if !resolved.is_file() || !is_picture(&resolved) {
                return Err(invalid(format!(
                    "preview must be a picture file: {}",
                    PREVIEW_EXTENSIONS.join(", ")
                )));
            }
            Some(preview)
        }
        None => None,
    };
    let path = text(&input.path)
        .map(|path| safe_relative(path, "path"))
        .transpose()?;
    if let Some(class) = text(&input.class) {
        check_id(class, "class")?;
        let budgets = triangle_budgets(root);
        let without_mesh = crate::perf::classes_without_mesh(root);
        if !budgets.contains_key(class) && !without_mesh.iter().any(|c| c == class) {
            let mut known: Vec<String> = budgets.keys().cloned().collect();
            known.extend(without_mesh.iter().map(|c| format!("{c} (no mesh)")));
            return Err(invalid(format!(
                "class {class} has no triangle budget in budgets.json; known classes: {}. Set a triangle budget with lite_perf_budget_set (key triangles, asset_class {class}), or declare a class with no mesh (key triangles, asset_class {class}, mesh false)",
                if known.is_empty() {
                    "none".to_string()
                } else {
                    known.join(", ")
                }
            )));
        }
    }

    let _lock = WorkspaceLock::acquire(root)?;
    let mut manifest = read_manifest(root)?.unwrap_or_default();
    let entries = manifest
        .entry("assets")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(|| invalid("assets of the manifest must be an array"))?;
    let position = entries
        .iter()
        .position(|entry| entry.get("id").and_then(Value::as_str) == Some(id));
    let previous: Option<AssetEntry> = match position {
        Some(index) => Some(
            serde_json::from_value(entries[index].clone())
                .map_err(|error| invalid(format!("asset {id} is not valid: {error}")))?,
        ),
        None => None,
    };
    let from = previous.as_ref().map(|asset| asset.status.as_str());
    let to = text(&input.status)
        .map(str::to_string)
        .or_else(|| from.map(str::to_string))
        .unwrap_or_else(|| "proposed".into());
    match from {
        None => {
            if text(&input.source).is_none() || text(&input.class).is_none() {
                return Err(invalid("a new asset needs source and class"));
            }
            if to == "approved" || to == "rejected" {
                return Err(invalid(
                    "a new asset starts as proposed, generated, imported or in-review",
                ));
            }
        }
        Some(from) => {
            // An entry with an unknown status can change to each known status.
            if ASSET_STATUSES.contains(&from) && !transition_allowed(from, &to) {
                return Err(invalid(format!(
                    "asset {id} cannot change from {from} to {to}"
                )));
            }
        }
    }
    if from != Some(to.as_str()) && operator_only(from, &to) && !operator {
        return Err(LiteError::Authority(format!(
            "only the operator can set asset {id} to {to}, on the Assets page"
        )));
    }

    let mut object = match position {
        Some(index) => entries[index].as_object().cloned().unwrap_or_default(),
        None => Map::new(),
    };
    let mut set = |key: &str, value: Value| {
        object.insert(key.to_string(), value);
    };
    set("id", Value::from(id));
    if let Some(name) = text(&input.name) {
        set("name", Value::from(name));
    } else if previous.is_none() {
        set("name", Value::from(id));
    }
    if let Some(class) = text(&input.class) {
        set("class", Value::from(class));
    }
    if let Some(source) = text(&input.source) {
        set("source", Value::from(source));
    }
    if let Some(generator) = text(&input.generator) {
        set("generator", Value::from(generator));
    }
    if let Some(prompt) = input.prompt.as_deref() {
        set("prompt", Value::from(prompt.trim()));
    }
    if let Some(preview) = preview {
        set("preview", Value::from(preview));
    }
    if let Some(path) = path {
        set("path", Value::from(path));
    }
    if let Some(triangles) = input.triangles {
        set("triangles", Value::from(triangles));
    }
    if let Some(licence) = text(&input.licence) {
        set("licence", Value::from(licence));
    }
    if let Some(cost) = input.cost {
        set("cost", Value::from(cost));
    } else if previous.is_none() {
        set("cost", Value::from(0));
    }
    set("status", Value::from(to.as_str()));
    if let Some(note) = text(&input.note).filter(|note| !note.is_empty()) {
        set("note", Value::from(note));
    }
    set("updated", Value::from(now_second()));
    set("by", Value::from(by));
    let entry: AssetEntry = serde_json::from_value(Value::Object(object.clone()))
        .map_err(|error| invalid(format!("asset {id} is not valid: {error}")))?;
    match position {
        Some(index) => entries[index] = Value::Object(object),
        None => entries.push(Value::Object(object)),
    }
    let path = root.join(ASSET_MANIFEST_PATH);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(&Value::Object(manifest))
        .map_err(|error| invalid(format!("cannot encode the manifest: {error}")))?
        + "\n";
    atomic_write(&path, &content)?;

    let note = entry
        .note
        .as_deref()
        .filter(|_| text(&input.note).is_some_and(|note| !note.is_empty()));
    let (kind, message) = if operator {
        (
            "asset-review",
            format!(
                "{id} {to} by the operator{}",
                note.map(|note| format!(": {note}")).unwrap_or_default()
            ),
        )
    } else {
        let change = match from {
            None => format!("added {id} ({}, {}) as {to}", entry.class, entry.source),
            Some(from) if from != to => format!("{id} from {from} to {to}"),
            Some(_) => format!("{id} updated as {to}"),
        };
        (
            "asset",
            format!(
                "{change}{}",
                note.map(|note| format!(": {note}")).unwrap_or_default()
            ),
        )
    };
    append_log_line(root, by, Some(id), kind, &message)?;
    Ok(entry)
}

/// The file of a preview picture. Only a `preview` of the manifest, inside
/// the workspace, is served.
pub fn asset_preview_file(root: impl AsRef<Path>, requested: &str) -> Result<PathBuf, LiteError> {
    let requested = safe_relative(requested, "preview")?;
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let listed = read_asset_board(root)?.assets.into_iter().any(|asset| {
        asset
            .preview
            .as_deref()
            .map(|preview| preview.replace('\\', "/"))
            .as_deref()
            == Some(requested.as_str())
    });
    if !listed {
        return Err(invalid(
            "the picture is not a preview of the asset manifest",
        ));
    }
    let resolved = guard.resolve_existing(Path::new(&requested))?;
    if !resolved.is_file() || !is_picture(&resolved) {
        return Err(invalid("the preview is not a supported picture"));
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn workspace() -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(".lmbrain-lite");
        fs::create_dir_all(kit.join("assets")).unwrap();
        fs::create_dir_all(dir.path().join("art/review")).unwrap();
        fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
        fs::write(
            kit.join("budgets.json"),
            r#"{"triangles_by_asset_class":{"prop":10000,"hero":50000}}"#,
        )
        .unwrap();
        fs::write(
            kit.join("assets/manifest.json"),
            r#"{"assets":[],"comment":"keep this field"}"#,
        )
        .unwrap();
        fs::write(dir.path().join("art/review/crate.png"), "image").unwrap();
        fs::write(dir.path().join("art/review/crate.glb"), "mesh").unwrap();
        dir
    }

    fn add(root: &Path, id: &str, status: &str) -> Result<AssetEntry, LiteError> {
        asset_set(
            root,
            AssetSetInput {
                id: id.into(),
                class: Some("prop".into()),
                source: Some("generator".into()),
                generator: Some("meshy".into()),
                prompt: Some("A wooden crate".into()),
                status: Some(status.into()),
                cost: Some(20.0),
                by: "lead".into(),
                ..AssetSetInput::default()
            },
        )
    }

    fn status(root: &Path, id: &str, status: &str) -> Result<AssetEntry, LiteError> {
        asset_set(
            root,
            AssetSetInput {
                id: id.into(),
                status: Some(status.into()),
                by: "lead".into(),
                ..AssetSetInput::default()
            },
        )
    }

    fn log(dir: &TempDir) -> String {
        fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap()
    }

    #[test]
    fn a_new_asset_is_validated_stored_and_logged() {
        let dir = workspace();
        let entry = asset_set(
            dir.path(),
            AssetSetInput {
                id: "crate".into(),
                name: Some("Wooden crate".into()),
                class: Some("prop".into()),
                source: Some("generator".into()),
                prompt: Some("A wooden crate".into()),
                preview: Some("art\\review\\crate.png".into()),
                path: Some("art/review/crate.glb".into()),
                triangles: Some(12000),
                status: Some("generated".into()),
                by: "lead".into(),
                ..AssetSetInput::default()
            },
        )
        .unwrap();
        assert_eq!(entry.preview.as_deref(), Some("art/review/crate.png"));
        let manifest = fs::read_to_string(dir.path().join(ASSET_MANIFEST_PATH)).unwrap();
        assert!(manifest.contains("keep this field"));
        assert!(log(&dir).contains("| asset | added crate (prop, generator) as generated"));
        let board = read_asset_board(dir.path()).unwrap();
        assert_eq!(board.assets.len(), 1);
        assert_eq!(board.triangle_budgets["prop"], 10000.0);
        assert!(board.problems.is_empty());
        assert_eq!(
            asset_preview_file(dir.path(), "art/review/crate.png")
                .unwrap()
                .file_name()
                .unwrap(),
            "crate.png"
        );
        assert!(asset_preview_file(dir.path(), "art/review/crate.glb").is_err());
        assert!(asset_preview_file(dir.path(), "../secret.png").is_err());
    }

    #[test]
    fn invalid_input_writes_nothing() {
        let dir = workspace();
        let before = fs::read(dir.path().join(ASSET_MANIFEST_PATH)).unwrap();
        let bad = |change: fn(&mut AssetSetInput)| {
            let mut input = AssetSetInput {
                id: "crate".into(),
                class: Some("prop".into()),
                source: Some("generator".into()),
                status: Some("proposed".into()),
                by: "lead".into(),
                ..AssetSetInput::default()
            };
            change(&mut input);
            asset_set(dir.path(), input).unwrap_err()
        };
        assert!(bad(|input| input.status = Some("done".into()))
            .to_string()
            .contains("status must be one of"));
        assert!(bad(|input| input.source = Some("ai".into()))
            .to_string()
            .contains("source must be one of"));
        assert!(bad(|input| input.class = Some("vehicle".into()))
            .to_string()
            .contains("no triangle budget"));
        assert!(bad(|input| input.class = None)
            .to_string()
            .contains("needs source and class"));
        assert!(bad(|input| input.status = Some("approved".into()))
            .to_string()
            .contains("starts as"));
        assert!(bad(|input| input.preview = Some("../x.png".into()))
            .to_string()
            .contains("parent traversal"));
        assert!(
            bad(|input| input.preview = Some("art/review/crate.glb".into()))
                .to_string()
                .contains("picture")
        );
        assert!(bad(|input| input.cost = Some(-1.0))
            .to_string()
            .contains("cost"));
        assert!(bad(|input| input.id = "Crate One".into())
            .to_string()
            .contains("id must use"));
        assert_eq!(
            fs::read(dir.path().join(ASSET_MANIFEST_PATH)).unwrap(),
            before
        );
        assert_eq!(log(&dir), "# Log\n");
    }

    #[test]
    fn each_status_change_follows_the_rules() {
        let dir = workspace();
        let root = dir.path();
        // proposed -> generated -> proposed -> imported -> in-review
        add(root, "a", "proposed").unwrap();
        assert_eq!(status(root, "a", "generated").unwrap().status, "generated");
        assert_eq!(status(root, "a", "proposed").unwrap().status, "proposed");
        assert!(status(root, "a", "in-review").is_err());
        assert_eq!(status(root, "a", "imported").unwrap().status, "imported");
        assert!(status(root, "a", "generated").is_err());
        assert_eq!(status(root, "a", "in-review").unwrap().status, "in-review");
        // in-review -> generated, imported by the agent; approved, rejected by the operator.
        assert_eq!(status(root, "a", "generated").unwrap().status, "generated");
        assert_eq!(status(root, "a", "in-review").unwrap().status, "in-review");
        assert_eq!(status(root, "a", "imported").unwrap().status, "imported");
        status(root, "a", "in-review").unwrap();
        assert!(matches!(
            status(root, "a", "approved").unwrap_err(),
            LiteError::Authority(_)
        ));
        assert!(matches!(
            status(root, "a", "rejected").unwrap_err(),
            LiteError::Authority(_)
        ));
        let approved = asset_review(root, "a", true, "Good silhouette").unwrap();
        assert_eq!(approved.status, "approved");
        assert!(asset_review(root, "a", true, "").is_err());
        // approved -> in-review only.
        assert!(status(root, "a", "imported").is_err());
        assert_eq!(status(root, "a", "in-review").unwrap().status, "in-review");
        assert!(asset_review(root, "a", false, " ").is_err());
        let rejected = asset_review(root, "a", false, "The scale is wrong").unwrap();
        assert_eq!(rejected.status, "rejected");
        assert_eq!(rejected.note.as_deref(), Some("The scale is wrong"));
        // rejected -> proposed, generated, imported; never approved or in-review.
        assert!(status(root, "a", "in-review").is_err());
        assert_eq!(status(root, "a", "generated").unwrap().status, "generated");
        // The agent can reject its own work before review.
        assert_eq!(status(root, "a", "rejected").unwrap().status, "rejected");
        assert_eq!(status(root, "a", "imported").unwrap().status, "imported");
        assert_eq!(status(root, "a", "rejected").unwrap().status, "rejected");
        assert_eq!(status(root, "a", "proposed").unwrap().status, "proposed");
        assert_eq!(status(root, "a", "rejected").unwrap().status, "rejected");

        let log = log(&dir);
        assert!(log.contains("| asset | a from proposed to generated"));
        assert!(log.contains("| asset-review | a approved by the operator: Good silhouette"));
        assert!(log.contains("| asset-review | a rejected by the operator: The scale is wrong"));
        assert!(log.contains("by:operator"));
    }

    #[test]
    fn the_board_reports_problems_without_failing() {
        let dir = workspace();
        fs::write(
            dir.path().join(ASSET_MANIFEST_PATH),
            r#"{"assets":[{"id":"example-asset","source":"replace-with-source","status":"done"},{"id":"example-asset","source":"store","status":"approved"}]}"#,
        )
        .unwrap();
        let board = read_asset_board(dir.path()).unwrap();
        assert_eq!(board.assets.len(), 2);
        assert_eq!(board.problems.len(), 3, "{:?}", board.problems);
    }
}
