//! The look board of a gamedev project: art direction, references, approved
//! looks and the defect checklist, read from `.lmbrain-lite/look/`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    frontmatter::atomic_write,
    lite::{read_roadmap, LiteError, KIT_DIR},
    look_review::{approved_capture_name, LookReview, LOOK_APPROVED_DIR, LOOK_REVIEWS_DIR},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const LOOK_DIR: &str = ".lmbrain-lite/look";
pub const ART_DIRECTION_PATH: &str = ".lmbrain-lite/look/ART-DIRECTION.md";
pub const LOOK_CHECKLIST_PATH: &str = ".lmbrain-lite/look/checklist.md";
pub const LOOK_REFERENCES_DIR: &str = ".lmbrain-lite/look/references";
/// The record of each reference picture: note, band, scene, source and the
/// obsolete mark of the operator.
pub const LOOK_REFERENCE_INDEX: &str = ".lmbrain-lite/look/references/references.json";
pub const LOOK_SHOTS_PATH: &str = ".lmbrain-lite/look/shots.json";
const ART_DIRECTION_TEMPLATE: &str = "profiles/gamedev/overlay/look/ART-DIRECTION.md";

const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookSection {
    pub title: String,
    /// The Markdown text under the heading.
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct PaletteSwatch {
    pub name: String,
    /// A `#rrggbb` colour.
    pub color: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ArtDirection {
    pub path: String,
    pub title: String,
    pub intro: String,
    pub sections: Vec<LookSection>,
    pub palette: Vec<PaletteSwatch>,
    /// The file is still the bundled template.
    pub template: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ObsoleteMark {
    pub reason: String,
    pub by: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookReference {
    /// The path relative to the workspace root.
    pub path: String,
    /// The path relative to `look/references/`, as in the record file.
    pub file: String,
    pub note: Option<String>,
    pub band: Option<String>,
    pub scene: Option<String>,
    pub source: Option<String>,
    /// Set when the operator marks the reference as not valid.
    pub obsolete: Option<ObsoleteMark>,
    /// The picture is on disk.
    pub exists: bool,
    /// The record file has an entry for the picture.
    pub recorded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ApprovedVersion {
    pub path: String,
    pub milestone_id: Option<String>,
    pub milestone_title: Option<String>,
    pub review_id: Option<String>,
    /// The date of approval: the last update of the done milestone.
    pub approved: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ApprovedShot {
    pub shot_id: String,
    pub scene: Option<String>,
    pub band: Option<String>,
    /// Oldest first. The last version is the current baseline.
    pub versions: Vec<ApprovedVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ChecklistClass {
    pub name: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct ChecklistGroup {
    pub title: String,
    /// The project learned these classes.
    pub learned: bool,
    pub classes: Vec<ChecklistClass>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookChecklist {
    pub path: String,
    pub groups: Vec<ChecklistGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookBoardData {
    pub art_direction: Option<ArtDirection>,
    pub references: Vec<LookReference>,
    pub approved: Vec<ApprovedShot>,
    pub checklist: Option<LookChecklist>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct ShotDefinition {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub scene: Option<String>,
    #[serde(default)]
    pub band: Option<String>,
    #[serde(default)]
    pub camera_pose: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ShotsFile {
    #[serde(default)]
    shots: Vec<ShotDefinition>,
}

/// The shot definitions of `look/shots.json`. A missing or bad file gives none.
pub(crate) fn read_shots(root: &Path) -> Vec<ShotDefinition> {
    fs::read_to_string(root.join(LOOK_SHOTS_PATH))
        .ok()
        .and_then(|content| serde_json::from_str::<ShotsFile>(&content).ok())
        .map(|file| file.shots)
        .unwrap_or_default()
        .into_iter()
        .filter(|shot| !shot.id.trim().is_empty())
        .collect()
}

/// All look reviews, newest first. A record that does not parse is skipped.
pub(crate) fn read_reviews(root: &Path) -> Vec<LookReview> {
    let mut reviews = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join(LOOK_REVIEWS_DIR)) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("json") {
                continue;
            }
            if let Some(review) = fs::read_to_string(&path)
                .ok()
                .and_then(|content| serde_json::from_str::<LookReview>(&content).ok())
            {
                reviews.push(review);
            }
        }
    }
    reviews.sort_by(|left, right| right.created.cmp(&left.created));
    reviews
}

/// The files that the Visual review page can show: pictures, sounds, videos.
/// The `lmbrain-look` protocol of the app has a type for each one (#114).
pub const LOOK_MEDIA_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "wav", "mp3", "ogg", "oga", "opus", "flac", "m4a",
    "mp4", "m4v", "webm",
];

pub(crate) fn is_look_media(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| LOOK_MEDIA_EXTENSIONS.contains(&value.to_ascii_lowercase().as_str()))
}

pub(crate) fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|value| IMAGE_EXTENSIONS.contains(&value.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn collect_images(directory: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            collect_images(&path, &relative, out);
        } else if path.is_file() && is_image(&path) {
            out.push(relative);
        }
    }
}

fn clean_text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn read_reference_index(root: &Path) -> Result<Value, LiteError> {
    let path = root.join(LOOK_REFERENCE_INDEX);
    if !path.is_file() {
        return Ok(json!({"references": []}));
    }
    let value: Value = serde_json::from_str(&fs::read_to_string(&path)?)
        .map_err(|error| LiteError::Invalid(format!("invalid {LOOK_REFERENCE_INDEX}: {error}")))?;
    if !value
        .get("references")
        .map(Value::is_array)
        .unwrap_or(false)
    {
        return Err(LiteError::Invalid(format!(
            "{LOOK_REFERENCE_INDEX} must have a references array"
        )));
    }
    Ok(value)
}

fn normalize_file(file: &str) -> String {
    file.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string()
}

fn reference_from_record(root: &Path, record: &Value) -> Option<LookReference> {
    let file = normalize_file(record.get("file").and_then(Value::as_str)?);
    if file.is_empty() {
        return None;
    }
    let obsolete = record
        .get("obsolete")
        .filter(|value| value.is_object())
        .map(|value| ObsoleteMark {
            reason: clean_text(value.get("reason")).unwrap_or_default(),
            by: clean_text(value.get("by")).unwrap_or_else(|| "operator".into()),
            date: clean_text(value.get("date")).unwrap_or_default(),
        });
    let path = format!("{LOOK_REFERENCES_DIR}/{file}");
    Some(LookReference {
        exists: root.join(&path).is_file(),
        path,
        file,
        note: clean_text(record.get("note")),
        band: clean_text(record.get("band")),
        scene: clean_text(record.get("scene")),
        source: clean_text(record.get("source")),
        obsolete,
        recorded: true,
    })
}

/// The reference pictures with their records. A record without a picture and
/// a picture without a record both appear.
pub fn list_look_references(root: &Path) -> Result<Vec<LookReference>, LiteError> {
    let index = read_reference_index(root)?;
    let mut references: Vec<LookReference> = index["references"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|record| reference_from_record(root, record))
        .collect();
    let known: BTreeSet<String> = references
        .iter()
        .map(|reference| reference.file.clone())
        .collect();
    let mut images = Vec::new();
    collect_images(&root.join(LOOK_REFERENCES_DIR), "", &mut images);
    for file in images {
        if known.contains(&file) {
            continue;
        }
        references.push(LookReference {
            path: format!("{LOOK_REFERENCES_DIR}/{file}"),
            file,
            note: None,
            band: None,
            scene: None,
            source: None,
            obsolete: None,
            exists: true,
            recorded: false,
        });
    }
    Ok(references)
}

/// The workspace paths of the references that the operator marked obsolete.
pub fn obsolete_reference_paths(root: &Path) -> Vec<String> {
    list_look_references(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|reference| reference.obsolete.is_some())
        .map(|reference| reference.path)
        .collect()
}

/// Mark a reference as obsolete, or valid again. Only the record of that
/// reference changes. The picture stays on the board.
pub fn look_reference_set_obsolete(
    root: impl AsRef<Path>,
    file: &str,
    obsolete: bool,
    reason: Option<&str>,
    by: &str,
) -> Result<LookReference, LiteError> {
    if by.trim().is_empty() {
        return Err(LiteError::Invalid("by must contain text".into()));
    }
    let file = normalize_file(file);
    if file.is_empty()
        || Path::new(&file).is_absolute()
        || file
            .split('/')
            .any(|segment| segment.is_empty() || segment == "..")
    {
        return Err(LiteError::Invalid(
            "file must be a path relative to look/references/".into(),
        ));
    }
    let reason = reason.map(str::trim).filter(|text| !text.is_empty());
    if obsolete && reason.is_none() {
        return Err(LiteError::Invalid(
            "give the reason why the reference is obsolete".into(),
        ));
    }
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let mut index = read_reference_index(root)?;
    let records = index["references"]
        .as_array_mut()
        .ok_or_else(|| LiteError::Invalid("references must be an array".into()))?;
    let position = records.iter().position(|record| {
        record
            .get("file")
            .and_then(Value::as_str)
            .map(normalize_file)
            .as_deref()
            == Some(file.as_str())
    });
    let picture = format!("{LOOK_REFERENCES_DIR}/{file}");
    if position.is_none() && !root.join(&picture).is_file() {
        return Err(LiteError::NotFound(format!("reference {file}")));
    }
    let index_of = match position {
        Some(index) => index,
        None => {
            records.push(json!({"file": file}));
            records.len() - 1
        }
    };
    let record = records[index_of]
        .as_object_mut()
        .ok_or_else(|| LiteError::Invalid(format!("the record of {file} must be an object")))?;
    if obsolete {
        record.insert(
            "obsolete".into(),
            json!({
                "reason": reason.unwrap_or_default(),
                "by": by.trim(),
                "date": Local::now().format("%Y-%m-%d").to_string(),
            }),
        );
    } else {
        record.remove("obsolete");
    }
    let updated = reference_from_record(root, &records[index_of])
        .ok_or_else(|| LiteError::Invalid(format!("the record of {file} is not valid")))?;
    atomic_write(
        &root.join(LOOK_REFERENCE_INDEX),
        &(serde_json::to_string_pretty(&index).map_err(|error| {
            LiteError::Invalid(format!("cannot encode the references: {error}"))
        })? + "\n"),
    )?;
    let message = match reason {
        Some(reason) if obsolete => format!("obsolete: {file} — {reason}"),
        _ => format!("valid again: {file}"),
    };
    crate::lite::append_log_line(root, by.trim(), None, "look-reference", &message)?;
    Ok(updated)
}

fn find_hex(line: &str) -> Option<(usize, usize, String)> {
    let bytes = line.as_bytes();
    for (start, &byte) in bytes.iter().enumerate() {
        if byte != b'#' {
            continue;
        }
        let digits = bytes[start + 1..]
            .iter()
            .take_while(|value| value.is_ascii_hexdigit())
            .count();
        if digits != 6 && digits != 3 {
            continue;
        }
        let hex = &line[start + 1..start + 1 + digits];
        let full = if digits == 3 {
            hex.chars().flat_map(|c| [c, c]).collect::<String>()
        } else {
            hex.to_string()
        };
        return Some((
            start,
            start + 1 + digits,
            format!("#{}", full.to_lowercase()),
        ));
    }
    None
}

fn strip_markup(text: &str) -> String {
    let text = text.trim();
    let text = text
        .strip_prefix("- ")
        .or_else(|| text.strip_prefix("* "))
        .or_else(|| text.strip_prefix("+ "))
        .unwrap_or(text);
    text.replace(['`', '*'], "")
        .trim()
        .trim_matches(|c: char| matches!(c, ':' | '-' | '—' | '|' | '(' | ')' | ','))
        .trim()
        .to_string()
}

fn palette_from(body: &str) -> Vec<PaletteSwatch> {
    let mut swatches = Vec::new();
    for line in body.lines() {
        // A table row gives the colour from its cells, a list item from its text.
        let Some((start, end, color)) = find_hex(line) else {
            continue;
        };
        let name = strip_markup(&line[..start]);
        let note = strip_markup(&line[end..]);
        swatches.push(PaletteSwatch {
            name: if name.is_empty() { color.clone() } else { name },
            color,
            note,
        });
    }
    swatches
}

/// Read the art direction: its sections, and the palette with its colours.
pub fn parse_art_direction(path: &str, content: &str) -> ArtDirection {
    let mut title = String::new();
    let mut intro = Vec::new();
    let mut sections: Vec<LookSection> = Vec::new();
    let mut fenced = false;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            fenced = !fenced;
        }
        if !fenced {
            if let Some(heading) = trimmed.strip_prefix("## ") {
                sections.push(LookSection {
                    title: heading.trim().to_string(),
                    body: String::new(),
                });
                continue;
            }
            if title.is_empty() && sections.is_empty() {
                if let Some(heading) = trimmed.strip_prefix("# ") {
                    title = heading.trim().to_string();
                    continue;
                }
            }
        }
        match sections.last_mut() {
            Some(section) => {
                section.body.push_str(line);
                section.body.push('\n');
            }
            None => intro.push(line),
        }
    }
    for section in &mut sections {
        section.body = section.body.trim().to_string();
    }
    let palette = sections
        .iter()
        .filter(|section| section.title.to_lowercase().contains("palette"))
        .flat_map(|section| palette_from(&section.body))
        .collect();
    ArtDirection {
        path: path.to_string(),
        title: if title.is_empty() {
            "Art direction".into()
        } else {
            title
        },
        intro: intro.join("\n").trim().to_string(),
        sections,
        palette,
        template: false,
    }
}

fn split_source(text: &str) -> (String, Option<String>) {
    let lower = text.to_lowercase();
    match lower.find("source:") {
        Some(index) => {
            let name = text[..index]
                .trim()
                .trim_end_matches(['(', '[', '—', '-', ',', ';'])
                .trim()
                .to_string();
            let source = text[index + "source:".len()..]
                .trim()
                .trim_end_matches([')', ']', '.'])
                .trim()
                .to_string();
            (
                name,
                if source.is_empty() {
                    None
                } else {
                    Some(source)
                },
            )
        }
        None => (text.trim().to_string(), None),
    }
}

/// Read the defect classes of the checklist, grouped by their headings.
pub fn parse_checklist(path: &str, content: &str) -> LookChecklist {
    let mut groups: Vec<ChecklistGroup> = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("## ") {
            let title = heading.trim().to_string();
            let lower = title.to_lowercase();
            groups.push(ChecklistGroup {
                learned: lower.contains("project") || lower.contains("learn"),
                title,
                classes: Vec::new(),
            });
            continue;
        }
        let item = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| {
                let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
                if digits > 0 {
                    trimmed[digits..].strip_prefix(". ")
                } else {
                    None
                }
            });
        let Some(item) = item else {
            continue;
        };
        let item = item
            .trim_start_matches("[ ] ")
            .trim_start_matches("[x] ")
            .replace('`', "");
        let (name, source) = split_source(&item);
        let name = name.trim_end_matches('.').trim().to_string();
        if name.is_empty() {
            continue;
        }
        if groups.is_empty() {
            groups.push(ChecklistGroup {
                title: "Classes".into(),
                learned: false,
                classes: Vec::new(),
            });
        }
        if let Some(group) = groups.last_mut() {
            group.classes.push(ChecklistClass { name, source });
        }
    }
    LookChecklist {
        path: path.to_string(),
        groups,
    }
}

fn approved_shots(root: &Path, reviews: &[LookReview]) -> Vec<ApprovedShot> {
    let roadmap = read_roadmap(root);
    let milestone = |id: &str| roadmap.milestones.iter().find(|item| item.id == id);
    let shots = read_shots(root);
    let mut by_shot: BTreeMap<String, Vec<ApprovedVersion>> = BTreeMap::new();
    let mut claimed = BTreeSet::new();
    // Reviews are newest first: the newest review of a milestone owns its shot.
    let mut seen = BTreeSet::new();
    for review in reviews {
        // The board compares pictures. Visual review plays a sound or a video.
        for shot in review
            .shots
            .iter()
            .filter(|shot| is_image(Path::new(&shot.path)))
        {
            let file_name = Path::new(&shot.path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let path = format!(
                "{LOOK_APPROVED_DIR}/{}/{}",
                review.milestone_id,
                approved_capture_name(&review.review_id, &shot.id, file_name)
            );
            if !root.join(&path).is_file()
                || !seen.insert((review.milestone_id.clone(), shot.id.clone()))
            {
                continue;
            }
            claimed.insert(path.clone());
            let owner = milestone(&review.milestone_id);
            by_shot
                .entry(shot.id.clone())
                .or_default()
                .push(ApprovedVersion {
                    path,
                    milestone_id: Some(review.milestone_id.clone()),
                    milestone_title: owner.map(|item| item.title.clone()),
                    review_id: Some(review.review_id.clone()),
                    approved: owner
                        .filter(|item| item.status == "done")
                        .map(|item| item.updated.clone()),
                });
        }
    }
    // Pictures that the operator or the lead put in approved/ without a review.
    let mut loose = Vec::new();
    collect_images(&root.join(LOOK_APPROVED_DIR), "", &mut loose);
    for file in loose {
        let path = format!("{LOOK_APPROVED_DIR}/{file}");
        if claimed.contains(&path) {
            continue;
        }
        let (folder, name) = match file.split_once('/') {
            Some((folder, name)) => (Some(folder.to_string()), name.to_string()),
            None => (None, file.clone()),
        };
        let stem = Path::new(&name)
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or(&name)
            .to_string();
        let owner = folder.as_deref().and_then(milestone);
        by_shot.entry(stem).or_default().push(ApprovedVersion {
            path,
            milestone_id: folder.clone(),
            milestone_title: owner.map(|item| item.title.clone()),
            review_id: None,
            approved: owner
                .filter(|item| item.status == "done")
                .map(|item| item.updated.clone()),
        });
    }
    let order = |id: &Option<String>| {
        id.as_deref()
            .and_then(milestone)
            .map(|item| item.priority)
            .unwrap_or(u32::MAX)
    };
    let mut result: Vec<ApprovedShot> = by_shot
        .into_iter()
        .map(|(shot_id, mut versions)| {
            versions.sort_by(|left, right| {
                left.approved
                    .is_none()
                    .cmp(&right.approved.is_none())
                    .then_with(|| left.approved.cmp(&right.approved))
                    .then_with(|| order(&left.milestone_id).cmp(&order(&right.milestone_id)))
                    .then_with(|| left.milestone_id.cmp(&right.milestone_id))
                    .then_with(|| left.path.cmp(&right.path))
            });
            let definition = shots.iter().find(|shot| shot.id == shot_id);
            ApprovedShot {
                scene: definition.and_then(|shot| shot.scene.clone()),
                band: definition.and_then(|shot| shot.band.clone()),
                shot_id,
                versions,
            }
        })
        .collect();
    result.sort_by(|left, right| {
        left.scene
            .is_none()
            .cmp(&right.scene.is_none())
            .then_with(|| left.scene.cmp(&right.scene))
            .then_with(|| left.shot_id.cmp(&right.shot_id))
    });
    result
}

/// Read the four parts of the look board. A missing file gives an empty part.
pub fn read_look_board(root: impl AsRef<Path>) -> Result<LookBoardData, LiteError> {
    let root = root.as_ref();
    let art_direction = fs::read_to_string(root.join(ART_DIRECTION_PATH))
        .ok()
        .filter(|content| !content.trim().is_empty())
        .map(|content| {
            let mut art = parse_art_direction(ART_DIRECTION_PATH, &content);
            art.template = fs::read_to_string(root.join(KIT_DIR).join(ART_DIRECTION_TEMPLATE))
                .map(|template| template.replace("\r\n", "\n") == content.replace("\r\n", "\n"))
                .unwrap_or(false);
            art
        });
    let checklist = fs::read_to_string(root.join(LOOK_CHECKLIST_PATH))
        .ok()
        .filter(|content| !content.trim().is_empty())
        .map(|content| parse_checklist(LOOK_CHECKLIST_PATH, &content));
    let reviews = read_reviews(root);
    Ok(LookBoardData {
        art_direction,
        references: list_look_references(root)?,
        approved: approved_shots(root, &reviews),
        checklist,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        fs::create_dir_all(kit.join("milestones")).unwrap();
        fs::create_dir_all(kit.join("look/references")).unwrap();
        fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
        dir
    }

    #[test]
    fn art_direction_gives_sections_and_palette_swatches() {
        let art = parse_art_direction(
            ART_DIRECTION_PATH,
            "# Art direction\n\nIntro text.\n\n## Palette\n\n- Sea foam `#7FD1C7`: water and glass\n| Rust | #a33 | roofs |\n- No colour here\n\n## Do not do\n\n- Cartoon outlines.\n",
        );
        assert_eq!(art.title, "Art direction");
        assert_eq!(art.intro, "Intro text.");
        assert_eq!(art.sections.len(), 2);
        assert_eq!(art.sections[1].body, "- Cartoon outlines.");
        assert_eq!(
            art.palette,
            vec![
                PaletteSwatch {
                    name: "Sea foam".into(),
                    color: "#7fd1c7".into(),
                    note: "water and glass".into()
                },
                PaletteSwatch {
                    name: "Rust".into(),
                    color: "#aa3333".into(),
                    note: "roofs".into()
                },
            ]
        );
    }

    #[test]
    fn checklist_gives_learned_classes_with_their_source() {
        let checklist = parse_checklist(
            LOOK_CHECKLIST_PATH,
            "# Visual checklist\n\n## General classes\n\n- Scale and orientation.\n\n## Project classes\n\n- Thin tree crowns after a LOD pass. Source: M-12 VR-20261218-120000.\n- Roof rims merge with the sky.\n",
        );
        assert_eq!(checklist.groups.len(), 2);
        assert!(!checklist.groups[0].learned);
        assert_eq!(checklist.groups[0].classes[0].name, "Scale and orientation");
        assert!(checklist.groups[1].learned);
        assert_eq!(
            checklist.groups[1].classes[0],
            ChecklistClass {
                name: "Thin tree crowns after a LOD pass".into(),
                source: Some("M-12 VR-20261218-120000".into())
            }
        );
        assert_eq!(checklist.groups[1].classes[1].source, None);
    }

    #[test]
    fn missing_files_give_an_empty_board() {
        let dir = workspace();
        let board = read_look_board(dir.path()).unwrap();
        assert!(board.art_direction.is_none());
        assert!(board.checklist.is_none());
        assert!(board.references.is_empty());
        assert!(board.approved.is_empty());
    }

    #[test]
    fn references_join_pictures_and_records() {
        let dir = workspace();
        let references = dir.path().join(LOOK_REFERENCES_DIR);
        fs::write(references.join("harbor.png"), "image").unwrap();
        fs::write(references.join("street.jpg"), "image").unwrap();
        fs::write(references.join("README.md"), "text").unwrap();
        fs::write(
            references.join("references.json"),
            r#"{"references":[{"file":"harbor.png","note":"Wet stone","band":"street","scene":"Scenes/Harbor"},{"file":"gone.png"}]}"#,
        )
        .unwrap();
        let list = list_look_references(dir.path()).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].note.as_deref(), Some("Wet stone"));
        assert!(list[0].exists && list[0].recorded);
        assert!(!list[1].exists);
        assert_eq!(list[2].file, "street.jpg");
        assert!(!list[2].recorded);
    }

    #[test]
    fn obsolete_mark_changes_only_its_record_and_reaches_the_digest() {
        let dir = workspace();
        let references = dir.path().join(LOOK_REFERENCES_DIR);
        fs::write(references.join("harbor.png"), "image").unwrap();
        fs::write(references.join("street.png"), "image").unwrap();
        fs::write(
            references.join("references.json"),
            r#"{"references":[{"file":"harbor.png","note":"Wet stone","extra":1},{"file":"street.png","note":"Kerbs"}]}"#,
        )
        .unwrap();
        let marked = look_reference_set_obsolete(
            dir.path(),
            "harbor.png",
            true,
            Some("The new target is dusk."),
            "operator",
        )
        .unwrap();
        assert_eq!(
            marked.obsolete.as_ref().unwrap().reason,
            "The new target is dusk."
        );
        let stored: Value =
            serde_json::from_str(&fs::read_to_string(references.join("references.json")).unwrap())
                .unwrap();
        assert_eq!(stored["references"][0]["extra"], 1);
        assert_eq!(stored["references"][0]["note"], "Wet stone");
        assert_eq!(
            stored["references"][1],
            json!({"file":"street.png","note":"Kerbs"})
        );
        assert_eq!(
            obsolete_reference_paths(dir.path()),
            vec![format!("{LOOK_REFERENCES_DIR}/harbor.png")]
        );
        let digest = crate::lite::build_digest(dir.path());
        assert_eq!(
            digest.obsolete_references,
            vec![format!("{LOOK_REFERENCES_DIR}/harbor.png")]
        );
        let log = fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap();
        assert!(log.contains("look-reference"));

        let valid =
            look_reference_set_obsolete(dir.path(), "harbor.png", false, None, "operator").unwrap();
        assert!(valid.obsolete.is_none());
        assert!(obsolete_reference_paths(dir.path()).is_empty());
    }

    #[test]
    fn obsolete_mark_rejects_bad_input() {
        let dir = workspace();
        fs::write(dir.path().join(LOOK_REFERENCES_DIR).join("a.png"), "image").unwrap();
        assert!(look_reference_set_obsolete(dir.path(), "a.png", true, None, "operator").is_err());
        assert!(
            look_reference_set_obsolete(dir.path(), "../x.png", true, Some("r"), "operator")
                .is_err()
        );
        assert!(look_reference_set_obsolete(
            dir.path(),
            "missing.png",
            true,
            Some("r"),
            "operator"
        )
        .is_err());
        // A picture without a record gets a new record.
        let marked =
            look_reference_set_obsolete(dir.path(), "a.png", true, Some("Old"), "operator")
                .unwrap();
        assert!(marked.recorded);
    }

    #[test]
    fn approved_history_is_in_order_with_scene_and_loose_files() {
        let dir = workspace();
        let kit = dir.path().join(KIT_DIR);
        for (id, priority, status, updated) in [
            ("M-01", 1, "done", "2026-10-01"),
            ("M-02", 2, "done", "2026-11-01"),
        ] {
            fs::write(
                kit.join(format!("milestones/{id}.md")),
                format!("---\nid: {id}\ntitle: Look {id}\nstatus: {status}\npriority: {priority}\ncreated: 2026-09-01\nupdated: {updated}\n---\n\n# {id} — Look\n\n## Tasks\n\n"),
            )
            .unwrap();
        }
        fs::write(
            kit.join("look/shots.json"),
            r#"{"shots":[{"id":"front","scene":"Scenes/Harbor","band":"street"}]}"#,
        )
        .unwrap();
        fs::create_dir_all(kit.join("look/reviews")).unwrap();
        for (review, milestone, created) in [
            ("VR-2", "M-02", "2026-10-30T10:00:00+01:00"),
            ("VR-1", "M-01", "2026-09-30T10:00:00+01:00"),
        ] {
            fs::write(
                kit.join(format!("look/reviews/{review}.json")),
                json!({
                    "review_id": review, "milestone_id": milestone, "task_id": "T-01",
                    "shots": [{"id":"front","path":".lmbrain-lite/look/captures/x/front.png"}],
                    "references": [], "checklist": {}, "defects": [], "motion": "verified",
                    "not_verified": [], "critic_verdict": "ok", "created": created,
                    "path": format!(".lmbrain-lite/look/reviews/{review}.json"), "annotations": []
                })
                .to_string(),
            )
            .unwrap();
            fs::create_dir_all(kit.join(format!("look/approved/{milestone}"))).unwrap();
            fs::write(
                kit.join(format!(
                    "look/approved/{milestone}/{review}-front-front.png"
                )),
                "image",
            )
            .unwrap();
        }
        fs::write(kit.join("look/approved/README.md"), "text").unwrap();
        fs::write(kit.join("look/approved/M-02/skyline.png"), "image").unwrap();
        let board = read_look_board(dir.path()).unwrap();
        assert_eq!(board.approved.len(), 2);
        let front = &board.approved[0];
        assert_eq!(front.shot_id, "front");
        assert_eq!(front.scene.as_deref(), Some("Scenes/Harbor"));
        let order: Vec<_> = front
            .versions
            .iter()
            .map(|version| version.milestone_id.clone().unwrap())
            .collect();
        assert_eq!(order, vec!["M-01", "M-02"]);
        assert_eq!(front.versions[1].approved.as_deref(), Some("2026-11-01"));
        assert_eq!(front.versions[1].review_id.as_deref(), Some("VR-2"));
        assert_eq!(board.approved[1].shot_id, "skyline");
        assert_eq!(
            board.approved[1].versions[0].milestone_id.as_deref(),
            Some("M-02")
        );
    }
}
