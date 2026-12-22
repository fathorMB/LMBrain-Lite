//! The test scenes and labs of a gamedev project, read from `scenes.md`, and
//! the "state of the art" marker that the lead sets.

use std::{collections::BTreeSet, fs, path::Path};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::{
    frontmatter::atomic_write,
    lite::{read_roadmap, LiteError},
    look_board::{read_reviews, read_shots},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const SCENES_PATH: &str = ".lmbrain-lite/scenes.md";
/// The scene that shows the state of the art, as the lead set it.
pub const SCENE_MARKER_PATH: &str = ".lmbrain-lite/scene-marker.json";
/// The captures that the Scenes page shows for each scene.
const CAPTURES_PER_SCENE: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct SceneMarker {
    pub scene: String,
    pub reason: String,
    #[serde(default)]
    pub milestone_id: Option<String>,
    pub by: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct SceneShot {
    pub id: String,
    pub band: Option<String>,
    pub camera_pose: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct SceneCapture {
    pub path: String,
    pub shot_id: String,
    pub review_id: String,
    pub milestone_id: String,
    pub created: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct SceneEntry {
    pub name: String,
    pub purpose: String,
    /// The launch command of `scenes.md`. `None` when the row has no command
    /// or still has the template text.
    pub command: Option<String>,
    /// The milestones that changed the scene: a review of its shots, or a
    /// title, outcome or task that names it. In roadmap order.
    pub milestones: Vec<String>,
    pub last_capture: Option<String>,
    pub shots: Vec<SceneShot>,
    /// Newest first.
    pub captures: Vec<SceneCapture>,
    pub state_of_the_art: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ScenesData {
    /// `scenes.md` is present.
    pub file_found: bool,
    pub scenes: Vec<SceneEntry>,
    pub marker: Option<SceneMarker>,
}

/// One row of the `scenes.md` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneRow {
    pub name: String,
    pub purpose: String,
    pub command: Option<String>,
}

fn split_row(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\\' && chars.peek() == Some(&'|') {
            current.push('|');
            chars.next();
        } else if character == '|' {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(character);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

fn unquote(cell: &str) -> String {
    let cell = cell.trim();
    let ticks = cell.chars().take_while(|c| *c == '`').count();
    if ticks > 0 && cell.len() > ticks * 2 {
        let fence = &cell[..ticks];
        if let Some(inner) = cell[ticks..].strip_suffix(fence) {
            return inner.trim().to_string();
        }
    }
    cell.to_string()
}

fn is_separator(cells: &[String]) -> bool {
    cells.iter().all(|cell| {
        !cell.is_empty()
            && cell
                .chars()
                .all(|character| matches!(character, '-' | ':' | ' '))
    })
}

fn usable_command(command: &str) -> Option<String> {
    let command = command.trim();
    let lower = command.to_lowercase();
    if command.is_empty()
        || matches!(command, "-" | "—" | "n/a")
        || lower.starts_with("replace-with")
    {
        None
    } else {
        Some(command.to_string())
    }
}

/// Read the table of `scenes.md`. The columns are found by their headers:
/// `Scene`, `Purpose` and `Launch command`.
pub fn parse_scenes(content: &str) -> Vec<SceneRow> {
    let mut rows = Vec::new();
    let mut columns: Option<(usize, Option<usize>, Option<usize>)> = None;
    for line in content.lines() {
        if !line.trim_start().starts_with('|') {
            columns = None;
            continue;
        }
        let cells = split_row(line);
        if is_separator(&cells) {
            continue;
        }
        let Some((scene, purpose, launch)) = columns else {
            let header: Vec<String> = cells.iter().map(|cell| cell.to_lowercase()).collect();
            let find = |words: &[&str]| {
                header
                    .iter()
                    .position(|cell| words.iter().any(|word| cell.contains(word)))
            };
            if let Some(scene) = find(&["scene", "lab"]) {
                columns = Some((scene, find(&["purpose"]), find(&["launch", "command"])));
            }
            continue;
        };
        let cell = |index: Option<usize>| {
            index
                .and_then(|index| cells.get(index))
                .map(|cell| unquote(cell))
                .unwrap_or_default()
        };
        let name = cell(Some(scene));
        if name.is_empty() {
            continue;
        }
        rows.push(SceneRow {
            name,
            purpose: cell(purpose),
            command: usable_command(&cell(launch)),
        });
    }
    rows
}

/// Read the rows of the `scenes.md` of the workspace.
pub fn read_scene_rows(root: &Path) -> Option<Vec<SceneRow>> {
    fs::read_to_string(root.join(SCENES_PATH))
        .ok()
        .map(|content| parse_scenes(&content))
}

/// The launch command of one scene, from `scenes.md` only.
pub fn scene_launch_command(root: impl AsRef<Path>, scene: &str) -> Result<String, LiteError> {
    let rows = read_scene_rows(root.as_ref())
        .ok_or_else(|| LiteError::NotFound(SCENES_PATH.to_string()))?;
    let row = rows
        .into_iter()
        .find(|row| row.name == scene)
        .ok_or_else(|| LiteError::NotFound(format!("scene {scene} in {SCENES_PATH}")))?;
    row.command.ok_or_else(|| {
        LiteError::Invalid(format!(
            "scene {scene} has no launch command in {SCENES_PATH}"
        ))
    })
}

/// A scene path in a form that compares across engines and separators.
pub(crate) fn scene_key(name: &str) -> String {
    let mut key = name.trim().replace('\\', "/").to_lowercase();
    for prefix in ["res://", "assets/", "./"] {
        if let Some(rest) = key.strip_prefix(prefix) {
            key = rest.to_string();
        }
    }
    for extension in [".unity", ".tscn", ".scn", ".tres"] {
        if let Some(rest) = key.strip_suffix(extension) {
            key = rest.to_string();
        }
    }
    key
}

fn short_name(name: &str) -> String {
    let key = name.trim().replace('\\', "/");
    let last = key.rsplit('/').next().unwrap_or(&key);
    last.split('.').next().unwrap_or(last).to_string()
}

fn names_scene(text: &str, short: &str) -> bool {
    if short.chars().count() < 3 {
        return false;
    }
    let text = text.to_lowercase();
    let short = short.to_lowercase();
    let mut start = 0;
    while let Some(found) = text[start..].find(&short) {
        let begin = start + found;
        let end = begin + short.len();
        let before = text[..begin].chars().next_back();
        let after = text[end..].chars().next();
        let boundary =
            |c: Option<char>| c.map(|c| !c.is_alphanumeric() && c != '_').unwrap_or(true);
        if boundary(before) && boundary(after) {
            return true;
        }
        start = end;
    }
    false
}

pub fn read_scene_marker(root: &Path) -> Option<SceneMarker> {
    fs::read_to_string(root.join(SCENE_MARKER_PATH))
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
}

/// The scenes of `scenes.md` with their shots, captures, milestones and the
/// state-of-the-art marker.
pub fn list_scenes(root: impl AsRef<Path>) -> Result<ScenesData, LiteError> {
    let root = root.as_ref();
    let rows = read_scene_rows(root);
    let file_found = rows.is_some();
    let marker = read_scene_marker(root);
    let shots = read_shots(root);
    let reviews = read_reviews(root);
    let roadmap = read_roadmap(root);
    let scenes = rows
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            let key = scene_key(&row.name);
            let scene_shots: Vec<SceneShot> = shots
                .iter()
                .filter(|shot| {
                    shot.scene
                        .as_deref()
                        .map(|scene| scene_key(scene) == key)
                        .unwrap_or(false)
                })
                .map(|shot| SceneShot {
                    id: shot.id.clone(),
                    band: shot.band.clone(),
                    camera_pose: shot.camera_pose.clone(),
                })
                .collect();
            let shot_ids: BTreeSet<&str> =
                scene_shots.iter().map(|shot| shot.id.as_str()).collect();
            let mut captures = Vec::new();
            let mut changed: BTreeSet<String> = BTreeSet::new();
            for review in &reviews {
                for shot in review
                    .shots
                    .iter()
                    .filter(|shot| shot_ids.contains(shot.id.as_str()))
                {
                    changed.insert(review.milestone_id.clone());
                    // The page shows pictures only (#114).
                    if !crate::look_board::is_image(std::path::Path::new(&shot.path)) {
                        continue;
                    }
                    captures.push(SceneCapture {
                        path: shot.path.clone(),
                        shot_id: shot.id.clone(),
                        review_id: review.review_id.clone(),
                        milestone_id: review.milestone_id.clone(),
                        created: review.created.clone(),
                    });
                }
            }
            let short = short_name(&row.name);
            for milestone in &roadmap.milestones {
                let named = names_scene(&milestone.title, &short)
                    || names_scene(&milestone.outcome, &short)
                    || milestone
                        .tasks
                        .iter()
                        .any(|task| names_scene(&task.title, &short));
                if named {
                    changed.insert(milestone.id.clone());
                }
            }
            let mut milestones: Vec<String> = changed.into_iter().collect();
            milestones.sort_by_key(|id| {
                roadmap
                    .milestones
                    .iter()
                    .find(|milestone| &milestone.id == id)
                    .map(|milestone| milestone.priority)
                    .unwrap_or(u32::MAX)
            });
            let last_capture = captures.first().map(|capture| capture.created.clone());
            captures.truncate(CAPTURES_PER_SCENE);
            SceneEntry {
                state_of_the_art: marker
                    .as_ref()
                    .map(|marker| marker.scene == row.name)
                    .unwrap_or(false),
                name: row.name,
                purpose: row.purpose,
                command: row.command,
                milestones,
                last_capture,
                shots: scene_shots,
                captures,
            }
        })
        .collect();
    Ok(ScenesData {
        file_found,
        scenes,
        marker,
    })
}

/// Set the scene that shows the state of the art. Only the lead sets it.
pub fn scene_mark(
    root: impl AsRef<Path>,
    scene: &str,
    reason: &str,
    milestone_id: Option<&str>,
    by: &str,
) -> Result<SceneMarker, LiteError> {
    let by = by.trim();
    if by != "lead" {
        return Err(LiteError::Invalid(
            "only the lead sets the state-of-the-art scene".into(),
        ));
    }
    if reason.trim().is_empty() {
        return Err(LiteError::Invalid("reason must contain text".into()));
    }
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let rows = read_scene_rows(root).ok_or_else(|| LiteError::NotFound(SCENES_PATH.to_string()))?;
    let row = rows
        .iter()
        .find(|row| row.name == scene.trim())
        .ok_or_else(|| LiteError::NotFound(format!("scene {scene} in {SCENES_PATH}")))?;
    let milestone_id = milestone_id.map(str::trim).filter(|id| !id.is_empty());
    if let Some(id) = milestone_id {
        if !read_roadmap(root)
            .milestones
            .iter()
            .any(|milestone| milestone.id == id)
        {
            return Err(LiteError::NotFound(format!("milestone {id}")));
        }
    }
    let marker = SceneMarker {
        scene: row.name.clone(),
        reason: reason.trim().to_string(),
        milestone_id: milestone_id.map(str::to_string),
        by: by.to_string(),
        date: Local::now().format("%Y-%m-%d").to_string(),
    };
    atomic_write(
        &root.join(SCENE_MARKER_PATH),
        &(serde_json::to_string_pretty(&marker)
            .map_err(|error| LiteError::Invalid(format!("cannot encode the marker: {error}")))?
            + "\n"),
    )?;
    crate::lite::append_log_line(
        root,
        by,
        milestone_id,
        "scene-mark",
        &format!("state of the art: {} — {}", marker.scene, marker.reason),
    )?;
    Ok(marker)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;

    const SCENES: &str = "# Test scenes\n\nIntro.\n\n| Scene | Purpose | Launch command |\n| --- | --- | --- |\n| `Assets/Scenes/TestLot.unity` | Lot layout | `Unity.exe -projectPath . -executeScene TestLot` |\n| `Scenes/LookLab` | Look checks | `replace-with-launch-command` |\n| MapLab | Map | `game.exe --scene a\\|b` |\n";

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(".lmbrain-lite");
        fs::create_dir_all(kit.join("milestones")).unwrap();
        fs::create_dir_all(kit.join("look/reviews")).unwrap();
        fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
        fs::write(kit.join("scenes.md"), SCENES).unwrap();
        dir
    }

    #[test]
    fn table_rows_give_name_purpose_and_command() {
        let rows = parse_scenes(SCENES);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "Assets/Scenes/TestLot.unity");
        assert_eq!(
            rows[0].command.as_deref(),
            Some("Unity.exe -projectPath . -executeScene TestLot")
        );
        assert_eq!(rows[1].command, None);
        assert_eq!(rows[2].command.as_deref(), Some("game.exe --scene a|b"));
    }

    #[test]
    fn launch_command_comes_only_from_the_file() {
        let dir = workspace();
        assert_eq!(
            scene_launch_command(dir.path(), "MapLab").unwrap(),
            "game.exe --scene a|b"
        );
        assert!(scene_launch_command(dir.path(), "Scenes/LookLab").is_err());
        assert!(scene_launch_command(dir.path(), "calc.exe").is_err());
    }

    #[test]
    fn scenes_join_shots_captures_and_milestones() {
        let dir = workspace();
        let kit = dir.path().join(".lmbrain-lite");
        fs::write(
            kit.join("look/shots.json"),
            r#"{"shots":[{"id":"lot-top","scene":"Scenes/TestLot","band":"street","camera_pose":"top"}]}"#,
        )
        .unwrap();
        fs::write(
            kit.join("milestones/M-03.md"),
            "---\nid: M-03\ntitle: Lot fences\nstatus: active\npriority: 3\ncreated: 2026-12-01\nupdated: 2026-12-02\n---\n\n# M-03 — Lot fences\n\n## Tasks\n\n- [ ] T-01 Check the fences in TestLot\n",
        )
        .unwrap();
        fs::write(
            kit.join("look/reviews/VR-1.json"),
            json!({
                "review_id": "VR-1", "milestone_id": "M-02", "task_id": "T-01",
                "shots": [{"id":"lot-top","path":".lmbrain-lite/look/captures/M-02/top.png"}],
                "references": [], "checklist": {}, "defects": [], "motion": "verified",
                "not_verified": [], "critic_verdict": "ok", "created": "2026-12-10T10:00:00+01:00",
                "path": ".lmbrain-lite/look/reviews/VR-1.json", "annotations": []
            })
            .to_string(),
        )
        .unwrap();
        let data = list_scenes(dir.path()).unwrap();
        assert!(data.file_found);
        let lot = &data.scenes[0];
        assert_eq!(lot.shots.len(), 1);
        assert_eq!(lot.captures.len(), 1);
        assert_eq!(
            lot.last_capture.as_deref(),
            Some("2026-12-10T10:00:00+01:00")
        );
        assert_eq!(lot.milestones, vec!["M-03", "M-02"]);
        assert!(data.scenes[1].shots.is_empty());
    }

    #[test]
    fn missing_file_gives_no_scenes() {
        let dir = tempfile::tempdir().unwrap();
        let data = list_scenes(dir.path()).unwrap();
        assert!(!data.file_found);
        assert!(data.scenes.is_empty());
    }

    #[test]
    fn marker_is_set_by_the_lead_and_reaches_the_digest() {
        let dir = workspace();
        assert!(scene_mark(dir.path(), "MapLab", "Newest roads", None, "sub:critic").is_err());
        assert!(scene_mark(dir.path(), "Unknown", "Newest roads", None, "lead").is_err());
        assert!(scene_mark(dir.path(), "MapLab", " ", None, "lead").is_err());
        let marker = scene_mark(dir.path(), "MapLab", "Newest roads", None, "lead").unwrap();
        assert_eq!(marker.scene, "MapLab");
        let data = list_scenes(dir.path()).unwrap();
        assert!(data.scenes[2].state_of_the_art);
        assert!(!data.scenes[0].state_of_the_art);
        let digest = crate::lite::build_digest(dir.path());
        assert_eq!(digest.state_of_the_art.unwrap().scene, "MapLab");
        let log = fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap();
        assert!(log.contains("scene-mark"));
    }
}
