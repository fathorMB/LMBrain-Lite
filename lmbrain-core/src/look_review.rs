//! Records of independent reviews of game look, feel and audio tasks.

use std::{collections::BTreeMap, fs, path::Path};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::{
    frontmatter::atomic_write,
    lite::{read_roadmap, LiteError, TaskKind},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const LOOK_REVIEWS_DIR: &str = ".lmbrain-lite/look/reviews";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookShot {
    pub id: String,
    pub path: String,
    /// The reference that belongs to this shot, not to a list position.
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookDefect {
    pub description: String,
    /// `fix`, a new task reference, or an acceptance reason.
    pub triage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookReviewInput {
    pub milestone_id: String,
    pub task_id: String,
    pub shots: Vec<LookShot>,
    /// Optional for an audio task only (#114).
    #[serde(default)]
    pub references: Vec<String>,
    /// A result for each checklist class: defects or `no defect found`.
    pub checklist: BTreeMap<String, String>,
    pub defects: Vec<LookDefect>,
    /// `verified` or `operator must judge`, with supporting detail.
    pub motion: String,
    pub not_verified: Vec<String>,
    pub critic_verdict: String,
    #[serde(default = "default_review_author")]
    pub by: String,
}

fn default_review_author() -> String {
    "lead".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookAnnotation {
    pub id: String,
    pub shot_id: String,
    /// Horizontal position in thousandths of the picture width.
    pub x: u16,
    /// Vertical position in thousandths of the picture height.
    pub y: u16,
    pub note: String,
    pub created: String,
    /// The task made from this note. A used note never makes a second task.
    #[serde(default)]
    pub task_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookReview {
    pub review_id: String,
    pub milestone_id: String,
    pub task_id: String,
    pub shots: Vec<LookShot>,
    pub references: Vec<String>,
    pub checklist: BTreeMap<String, String>,
    pub defects: Vec<LookDefect>,
    pub motion: String,
    pub not_verified: Vec<String>,
    pub critic_verdict: String,
    pub created: String,
    pub path: String,
    #[serde(default)]
    pub annotations: Vec<LookAnnotation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct VisualReviewData {
    pub reviews: Vec<LookReview>,
    pub milestones: Vec<crate::lite::MilestoneSummary>,
    /// Approved capture paths by milestone and shot id.
    pub approved: BTreeMap<String, BTreeMap<String, String>>,
    /// The review files that cannot be read.
    pub unreadable: Vec<String>,
}

/// The review records, and the paths of the files that cannot be read. One
/// bad file, for example after a merge conflict, must not hide the others.
pub(crate) fn read_review_files(root: &Path) -> (Vec<LookReview>, Vec<String>) {
    let mut reviews = Vec::new();
    let mut unreadable = Vec::new();
    let Ok(entries) = fs::read_dir(root.join(LOOK_REVIEWS_DIR)) else {
        return (reviews, unreadable);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        match fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<LookReview>(&text).ok())
        {
            Some(review) => reviews.push(review),
            None => unreadable.push(format!(
                "{LOOK_REVIEWS_DIR}/{}",
                entry.file_name().to_string_lossy()
            )),
        }
    }
    unreadable.sort();
    (reviews, unreadable)
}

pub fn list_visual_reviews(root: impl AsRef<Path>) -> Result<VisualReviewData, LiteError> {
    let root = root.as_ref();
    let (mut reviews, unreadable) = read_review_files(root);
    reviews.sort_by(|left, right| right.created.cmp(&left.created));
    let roadmap = read_roadmap(root);
    let mut approved: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    // Reviews are newest first: an older round must not replace its shot.
    for review in &reviews {
        for shot in &review.shots {
            let file_name = Path::new(&shot.path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let path = format!(
                "{LOOK_APPROVED_DIR}/{}/{}",
                review.milestone_id,
                approved_capture_name(&review.review_id, &shot.id, file_name)
            );
            if root.join(&path).is_file() {
                approved
                    .entry(review.milestone_id.clone())
                    .or_default()
                    .entry(shot.id.clone())
                    .or_insert(path);
            }
        }
    }
    Ok(VisualReviewData {
        reviews,
        milestones: roadmap
            .milestones
            .iter()
            .map(crate::lite::MilestoneSummary::from)
            .collect(),
        approved,
        unreadable,
    })
}

pub fn add_look_annotation(
    root: impl AsRef<Path>,
    review_id: &str,
    shot_id: &str,
    x: u16,
    y: u16,
    note: &str,
) -> Result<LookReview, LiteError> {
    required(note, "annotation note")?;
    if x > 1000 || y > 1000 {
        return Err(LiteError::Invalid(
            "annotation coordinates must not exceed 1000".into(),
        ));
    }
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let path = root
        .join(LOOK_REVIEWS_DIR)
        .join(format!("{review_id}.json"));
    let mut review: LookReview = serde_json::from_str(&fs::read_to_string(&path)?)
        .map_err(|error| LiteError::Invalid(format!("invalid look review: {error}")))?;
    if !review.shots.iter().any(|shot| shot.id == shot_id) {
        return Err(LiteError::NotFound(format!("shot {shot_id}")));
    }
    let next = review.annotations.len() + 1;
    review.annotations.push(LookAnnotation {
        id: format!("A-{next:02}"),
        shot_id: shot_id.to_string(),
        x,
        y,
        note: note.trim().to_string(),
        created: Local::now().to_rfc3339(),
        task_id: None,
    });
    atomic_write(
        &path,
        &(serde_json::to_string_pretty(&review)
            .map_err(|error| LiteError::Invalid(format!("cannot encode review: {error}")))?
            + "\n"),
    )?;
    Ok(review)
}

/// Make one task for each operator pin and return the milestone to the lead.
pub fn request_look_changes(
    root: impl AsRef<Path>,
    milestone_id: &str,
) -> Result<crate::lite::Milestone, LiteError> {
    let root = root.as_ref();
    let mut data = list_visual_reviews(root)?;
    let mut pending = Vec::new();
    for review in &data.reviews {
        if review.milestone_id != milestone_id {
            continue;
        }
        for (index, annotation) in review.annotations.iter().enumerate() {
            if annotation.task_id.is_some() {
                continue;
            }
            let path = review
                .shots
                .iter()
                .find(|shot| shot.id == annotation.shot_id)
                .map(|shot| shot.path.as_str())
                .unwrap_or("unknown shot");
            // A place on the picture has no meaning for a sound or a video.
            let place = if crate::look_board::is_image(Path::new(path)) {
                format!(
                    " at {:.1}%, {:.1}%",
                    f64::from(annotation.x) / 10.0,
                    f64::from(annotation.y) / 10.0
                )
            } else {
                String::new()
            };
            let note = format!("{} {path}{place}: {}", annotation.id, annotation.note);
            pending.push((review.review_id.clone(), index, note));
        }
    }
    let notes: Vec<String> = pending.iter().map(|(_, _, note)| note.clone()).collect();
    let milestone = crate::lite::milestone_set_status_with_notes(
        root,
        milestone_id,
        "active",
        "operator",
        None,
        &notes,
    )?;
    let new_tasks = &milestone.tasks[milestone.tasks.len() - pending.len()..];
    for ((review_id, index, _), task) in pending.into_iter().zip(new_tasks) {
        let review = data
            .reviews
            .iter_mut()
            .find(|review| review.review_id == review_id)
            .ok_or_else(|| LiteError::NotFound(format!("look review {review_id}")))?;
        review.annotations[index].task_id = Some(task.id.clone());
        let path = root.join(&review.path);
        atomic_write(
            &path,
            &(serde_json::to_string_pretty(review)
                .map_err(|error| LiteError::Invalid(format!("cannot encode review: {error}")))?
                + "\n"),
        )?;
    }
    Ok(milestone)
}

fn required(value: &str, name: &str) -> Result<(), LiteError> {
    if value.trim().is_empty() {
        Err(LiteError::Invalid(format!("{name} must contain text")))
    } else {
        Ok(())
    }
}

/// Check a picture path and give it from the project root (#106). The kit
/// tells the paths from `.lmbrain-lite/` (`look/captures/M-NN/...`), and a
/// lead can also give them from the project root: the two forms are valid.
fn validate_file(guard: &PathGuard, path: &str, name: &str) -> Result<String, LiteError> {
    required(path, name)?;
    let path = path.trim().replace('\\', "/");
    let path = path.trim_start_matches("./").to_string();
    let candidate = Path::new(&path);
    if candidate.is_absolute()
        || path
            .split('/')
            .any(|segment| segment == ".." || segment.is_empty())
    {
        return Err(LiteError::Invalid(format!(
            "{name} must be a relative path without parent traversal"
        )));
    }
    if guard.resolve_existing(candidate).is_ok() {
        return Ok(path);
    }
    if !path.starts_with(".lmbrain-lite/") {
        let in_kit = format!(".lmbrain-lite/{path}");
        if guard.resolve_existing(Path::new(&in_kit)).is_ok() {
            return Ok(in_kit);
        }
        return Err(LiteError::Invalid(format!(
            "{name} does not exist: the tool tried {path} and {in_kit}"
        )));
    }
    Err(LiteError::Invalid(format!("{name} does not exist: {path}")))
}

/// Store a complete critic record and append one line to the project log.
pub fn look_review(
    root: impl AsRef<Path>,
    mut input: LookReviewInput,
) -> Result<LookReview, LiteError> {
    required(&input.by, "by")?;
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let roadmap = read_roadmap(root);
    let milestone = roadmap
        .milestones
        .iter()
        .find(|milestone| milestone.id == input.milestone_id)
        .ok_or_else(|| LiteError::NotFound(format!("milestone {}", input.milestone_id)))?;
    let task = milestone
        .tasks
        .iter()
        .find(|task| task.id == input.task_id)
        .ok_or_else(|| LiteError::NotFound(format!("task {}", input.task_id)))?;
    let Some(kind) = task.kind else {
        return Err(LiteError::Invalid(
            "a review needs a task of kind look, feel or audio".into(),
        ));
    };
    if input.shots.is_empty() || input.checklist.is_empty() {
        return Err(LiteError::Invalid(
            "shots and checklist must not be empty".into(),
        ));
    }
    // A new sound can have no earlier sound to compare with (#114).
    if input.references.is_empty() && kind != TaskKind::Audio {
        return Err(LiteError::Invalid(format!(
            "references must not be empty for a {} task",
            kind.as_str()
        )));
    }
    let mut shot_ids = std::collections::BTreeSet::new();
    for shot in &input.shots {
        required(&shot.id, "shot id")?;
        if !shot_ids.insert(shot.id.trim()) {
            return Err(LiteError::Invalid("shot ids must be unique".into()));
        }
    }
    // Keep each path in one form: from the project root.
    for shot in &mut input.shots {
        shot.path = validate_file(&guard, &shot.path, "shot path")?;
        if let Some(reference) = shot.reference.take() {
            shot.reference = Some(validate_file(&guard, &reference, "shot reference")?);
        }
    }
    for reference in &mut input.references {
        *reference = validate_file(&guard, reference, "reference path")?;
    }
    if let Some(path) = input
        .shots
        .iter()
        .flat_map(|shot| std::iter::once(&shot.path).chain(&shot.reference))
        .chain(&input.references)
        .find(|path| !crate::look_board::is_look_media(Path::new(path)))
    {
        return Err(LiteError::Invalid(format!(
            "the Visual review page cannot show {path}; use one of these formats: {}",
            crate::look_board::LOOK_MEDIA_EXTENSIONS.join(", ")
        )));
    }
    let obsolete = crate::look_board::obsolete_reference_paths(root);
    let normalize = |path: &str| path.trim().replace('\\', "/");
    if let Some(reference) = input
        .references
        .iter()
        .map(String::as_str)
        .chain(
            input
                .shots
                .iter()
                .filter_map(|shot| shot.reference.as_deref()),
        )
        .find(|path| obsolete.contains(&normalize(path)))
    {
        return Err(LiteError::Invalid(format!(
            "reference {reference} is obsolete: the operator marked it as not valid on the Look board"
        )));
    }
    for (class, result) in &input.checklist {
        required(class, "checklist class")?;
        required(result, "checklist result")?;
    }
    for defect in &input.defects {
        required(&defect.description, "defect description")?;
        required(&defect.triage, "defect triage")?;
    }
    required(&input.motion, "motion")?;
    required(&input.critic_verdict, "critic verdict")?;
    if input.not_verified.iter().any(|item| item.trim().is_empty()) {
        return Err(LiteError::Invalid(
            "not_verified items must contain text".into(),
        ));
    }

    let directory = root.join(LOOK_REVIEWS_DIR);
    fs::create_dir_all(&directory)?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut sequence = 1;
    let review_id = loop {
        let candidate = if sequence == 1 {
            format!("VR-{stamp}")
        } else {
            format!("VR-{stamp}-{sequence}")
        };
        if !directory.join(format!("{candidate}.json")).exists() {
            break candidate;
        }
        sequence += 1;
    };
    let path = directory.join(format!("{review_id}.json"));
    let relative_path = format!("{LOOK_REVIEWS_DIR}/{review_id}.json");
    let review = LookReview {
        review_id,
        milestone_id: input.milestone_id,
        task_id: input.task_id,
        shots: input.shots,
        references: input.references,
        checklist: input.checklist,
        defects: input.defects,
        motion: input.motion,
        not_verified: input.not_verified,
        critic_verdict: input.critic_verdict,
        created: Local::now().to_rfc3339(),
        path: relative_path,
        annotations: Vec::new(),
    };
    let content = serde_json::to_string_pretty(&review)
        .map_err(|error| LiteError::Invalid(format!("cannot encode review: {error}")))?
        + "\n";
    atomic_write(&path, &content)?;
    crate::lite::append_log_line(
        root,
        &input.by,
        Some(&format!("{}/{}", review.milestone_id, review.task_id)),
        "look-review",
        &format!("{}: {}", review.review_id, review.critic_verdict),
    )?;
    Ok(review)
}

pub const LOOK_APPROVED_DIR: &str = ".lmbrain-lite/look/approved";

pub(crate) fn approved_capture_name(review_id: &str, shot_id: &str, file_name: &str) -> String {
    let safe_shot: String = shot_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '-'
            }
        })
        .collect();
    format!("{review_id}-{safe_shot}-{file_name}")
}

/// Preserve the captures of a milestone when the operator accepts its review.
pub(crate) fn approve_captures(root: &Path, milestone_id: &str) -> Result<Vec<String>, LiteError> {
    let (mut reviews, unreadable) = read_review_files(root);
    // Do not lose the captures of this milestone without a word. A record of
    // a different milestone does not stop the verdict.
    if let Some(path) = unreadable.iter().find(|path| {
        fs::read_to_string(root.join(path))
            .map_or(true, |text| text.contains(&format!("\"{milestone_id}\"")))
    }) {
        return Err(LiteError::Invalid(format!(
            "{path} is a review of {milestone_id} that cannot be read: correct the file first"
        )));
    }
    reviews.retain(|review| review.milestone_id == milestone_id);
    reviews.sort_by(|a, b| a.review_id.cmp(&b.review_id));
    let mut latest_by_task = BTreeMap::new();
    for review in reviews {
        latest_by_task.insert(review.task_id.clone(), review);
    }
    let guard = PathGuard::new(root)?;
    let destination = root.join(LOOK_APPROVED_DIR).join(milestone_id);
    let mut copies = Vec::new();
    for review in latest_by_task.into_values() {
        for shot in review.shots {
            validate_file(&guard, &shot.path, "shot path")?;
            let source = guard.resolve_existing(Path::new(&shot.path))?;
            let file_name = source
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| LiteError::Invalid("shot path must have a file name".into()))?;
            let name = approved_capture_name(&review.review_id, &shot.id, file_name);
            let target = destination.join(&name);
            if target.exists() && fs::read(&target)? != fs::read(&source)? {
                return Err(LiteError::Invalid(format!(
                    "approved capture already exists with different content: {name}"
                )));
            }
            copies.push((
                source,
                target,
                format!("{LOOK_APPROVED_DIR}/{milestone_id}/{name}"),
            ));
        }
    }
    if !copies.is_empty() {
        fs::create_dir_all(&destination)?;
    }
    for (source, target, _) in &copies {
        if !target.exists() {
            fs::copy(source, target)?;
        }
    }
    Ok(copies.into_iter().map(|(_, _, path)| path).collect())
}

/// Check that a review belongs to the task and its milestone.
pub(crate) fn valid_review(
    root: &Path,
    milestone_id: &str,
    task_id: &str,
    review_id: &str,
) -> bool {
    if review_id.is_empty()
        || !review_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        return false;
    }
    let path = root
        .join(LOOK_REVIEWS_DIR)
        .join(format!("{review_id}.json"));
    fs::read_to_string(path)
        .ok()
        .and_then(|content| serde_json::from_str::<LookReview>(&content).ok())
        .map(|review| review.milestone_id == milestone_id && review.task_id == task_id)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, fs};

    use tempfile::TempDir;

    use super::{
        add_look_annotation, look_review, request_look_changes, LookReviewInput, LookShot,
    };
    use crate::lite::{task_add_with_kind, task_set_with_review, TaskKind, TaskState};

    fn workspace() -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(".lmbrain-lite");
        fs::create_dir_all(kit.join("milestones")).unwrap();
        fs::create_dir_all(kit.join("look/captures/M-01")).unwrap();
        fs::create_dir_all(kit.join("look/references")).unwrap();
        fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
        fs::write(
            kit.join("milestones/M-01.md"),
            "---\nid: M-01\ntitle: Look\nstatus: active\npriority: 1\ncreated: 2026-12-18\nupdated: 2026-12-18\n---\n\n# M-01 — Look\n\n## Tasks\n\n",
        )
        .unwrap();
        fs::write(kit.join("look/captures/M-01/front.png"), "image").unwrap();
        fs::write(kit.join("look/references/target.png"), "image").unwrap();
        dir
    }

    fn input() -> LookReviewInput {
        LookReviewInput {
            milestone_id: "M-01".into(),
            task_id: "T-01".into(),
            shots: vec![LookShot {
                id: "front".into(),
                path: ".lmbrain-lite/look/captures/M-01/front.png".into(),
                reference: Some(".lmbrain-lite/look/references/target.png".into()),
            }],
            references: vec![".lmbrain-lite/look/references/target.png".into()],
            checklist: BTreeMap::from([("scale".into(), "no defect found".into())]),
            defects: vec![],
            motion: "operator must judge the camera pan".into(),
            not_verified: vec!["motion".into()],
            critic_verdict: "no defect found in the still pictures".into(),
            by: "lead".into(),
        }
    }

    #[test]
    fn review_is_stored_and_logged() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        let review = look_review(dir.path(), input()).unwrap();
        assert!(review.review_id.starts_with("VR-"));
        let stored = fs::read_to_string(dir.path().join(&review.path)).unwrap();
        assert!(stored.contains("\"milestone_id\": \"M-01\""));
        let log = fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap();
        assert!(log.contains("look-review"));
    }

    /// #114: a sound is evidence without a picture and without a reference.
    #[test]
    fn an_audio_review_needs_no_picture_and_no_reference() {
        for (kind, accepted) in [
            (TaskKind::Audio, true),
            (TaskKind::Look, false),
            (TaskKind::Feel, false),
        ] {
            let dir = workspace();
            task_add_with_kind(dir.path(), "M-01", "Waves", Some(kind), "lead").unwrap();
            fs::write(
                dir.path()
                    .join(".lmbrain-lite/look/captures/M-01/waves.wav"),
                "sound",
            )
            .unwrap();
            let input: LookReviewInput = serde_json::from_value(serde_json::json!({
                "milestone_id": "M-01", "task_id": "T-01",
                "shots": [{"id": "waves", "path": "look/captures/M-01/waves.wav"}],
                "checklist": {"Level and clipping": "no defect found"}, "defects": [],
                "motion": "operator must judge", "not_verified": ["The critic cannot hear"],
                "critic_verdict": "The level is correct."
            }))
            .unwrap();
            let result = look_review(dir.path(), input);
            if !accepted {
                let error = result.unwrap_err().to_string();
                assert!(error.contains("references must not be empty"), "{error}");
                continue;
            }
            let review = result.unwrap();
            assert!(review.references.is_empty());

            // A note on a sound has no coordinates in its task.
            add_look_annotation(
                dir.path(),
                &review.review_id,
                "waves",
                500,
                500,
                "Too loud at the loop",
            )
            .unwrap();
            task_set_with_review(
                dir.path(),
                "M-01",
                "T-01",
                TaskState::Done,
                None,
                "lead",
                Some(&review.review_id),
            )
            .unwrap();
            crate::lite::milestone_set_status(dir.path(), "M-01", "review", "lead", None).unwrap();
            let milestone = request_look_changes(dir.path(), "M-01").unwrap();
            let title = &milestone.tasks.last().unwrap().title;
            assert!(
                title.ends_with("waves.wav: Too loud at the loop"),
                "{title}"
            );
        }
    }

    #[test]
    fn a_review_refuses_a_format_that_the_page_cannot_show() {
        let dir = workspace();
        task_add_with_kind(dir.path(), "M-01", "Roof", Some(TaskKind::Look), "lead").unwrap();
        let captures = dir.path().join(".lmbrain-lite/look/captures/M-01");
        fs::write(captures.join("pan.mov"), "video").unwrap();
        fs::write(captures.join("pan.MP4"), "video").unwrap();
        let mut input = input();
        input.shots[0].path = "look/captures/M-01/pan.mov".into();
        let error = look_review(dir.path(), input).unwrap_err().to_string();
        assert!(
            error.contains("pan.mov") && error.contains("webm"),
            "{error}"
        );
        let mut input = self::input();
        input.shots[0].path = "look/captures/M-01/pan.MP4".into();
        look_review(dir.path(), input).unwrap();
    }

    /// A merge conflict in one record must not hide the other records, and
    /// must not stop the verdict of a different milestone.
    #[test]
    fn one_unreadable_record_does_not_hide_the_others() {
        let dir = workspace();
        task_add_with_kind(dir.path(), "M-01", "Roof", Some(TaskKind::Look), "lead").unwrap();
        let review = look_review(dir.path(), input()).unwrap();
        let bad = dir.path().join(".lmbrain-lite/look/reviews/VR-bad.json");
        fs::write(&bad, "<<<<<<< HEAD\n{\"milestone_id\": \"M-02\"").unwrap();
        let data = super::list_visual_reviews(dir.path()).unwrap();
        assert_eq!(data.reviews.len(), 1);
        assert_eq!(
            data.unreadable,
            vec![".lmbrain-lite/look/reviews/VR-bad.json"]
        );
        assert!(crate::diagnostics::build_diagnostics(dir.path())
            .iter()
            .any(|entry| entry.code == "look-review-unreadable"));

        let copies = super::approve_captures(dir.path(), "M-01").unwrap();
        assert!(copies[0].contains(&review.review_id));
        fs::write(&bad, "<<<<<<< HEAD\n{\"milestone_id\": \"M-01\"").unwrap();
        let error = super::approve_captures(dir.path(), "M-01")
            .unwrap_err()
            .to_string();
        assert!(error.contains("VR-bad.json"), "{error}");
    }

    #[test]
    fn review_input_defaults_the_author_to_lead() {
        let input: LookReviewInput = serde_json::from_value(serde_json::json!({
            "milestone_id": "M-01", "task_id": "T-01", "shots": [],
            "references": [], "checklist": {}, "defects": [],
            "motion": "verified", "not_verified": [], "critic_verdict": "none"
        }))
        .unwrap();
        assert_eq!(input.by, "lead");
    }

    #[test]
    fn annotations_stay_with_the_review_and_become_change_tasks() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        let review = look_review(dir.path(), input()).unwrap();
        let annotated = add_look_annotation(
            dir.path(),
            &review.review_id,
            "front",
            250,
            750,
            "Keep the roof detail",
        )
        .unwrap();
        assert_eq!(annotated.annotations[0].id, "A-01");
        task_set_with_review(
            dir.path(),
            "M-01",
            "T-01",
            TaskState::Done,
            None,
            "lead",
            Some(&review.review_id),
        )
        .unwrap();
        crate::lite::milestone_set_status(dir.path(), "M-01", "review", "lead", None).unwrap();
        let milestone = request_look_changes(dir.path(), "M-01").unwrap();
        assert_eq!(milestone.status, "active");
        assert_eq!(milestone.tasks.len(), 2);
        assert!(milestone.tasks[1]
            .title
            .contains("front.png at 25.0%, 75.0%"));
        assert!(milestone.tasks[1].title.contains("Keep the roof detail"));
        let second = look_review(dir.path(), input()).unwrap();
        add_look_annotation(dir.path(), &second.review_id, "front", 255, 755, "New note").unwrap();
        crate::lite::task_set(dir.path(), "M-01", "T-02", TaskState::Done, None, "lead").unwrap();
        crate::lite::milestone_set_status(dir.path(), "M-01", "review", "lead", None).unwrap();
        let second_round = request_look_changes(dir.path(), "M-01").unwrap();
        assert_eq!(second_round.tasks.len(), 3);
        assert!(second_round.tasks[2].title.contains("25.5%, 75.5%"));
        assert!(!second_round.tasks[2].title.contains("Keep the roof detail"));
    }

    #[test]
    fn gate_rejects_missing_review_and_subagent_without_writes() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        let path = dir.path().join(".lmbrain-lite/milestones/M-01.md");
        let before = fs::read(&path).unwrap();
        let missing = task_set_with_review(
            dir.path(),
            "M-01",
            "T-01",
            TaskState::Done,
            None,
            "lead",
            None,
        )
        .unwrap_err();
        assert!(missing.to_string().contains("review_id"));
        let review = look_review(dir.path(), input()).unwrap();
        let delegated = task_set_with_review(
            dir.path(),
            "M-01",
            "T-01",
            TaskState::Done,
            None,
            "sub:critic",
            Some(&review.review_id),
        )
        .unwrap_err();
        assert!(delegated.to_string().contains("only the lead"));
        assert_eq!(fs::read(&path).unwrap(), before);
        let done = task_set_with_review(
            dir.path(),
            "M-01",
            "T-01",
            TaskState::Done,
            None,
            "lead",
            Some(&review.review_id),
        )
        .unwrap();
        assert_eq!(done.state, TaskState::Done);
    }

    #[test]
    fn acceptance_preserves_review_captures() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        look_review(dir.path(), input()).unwrap();
        task_set_with_review(
            dir.path(),
            "M-01",
            "T-01",
            TaskState::Done,
            None,
            "lead",
            Some(&look_review(dir.path(), input()).unwrap().review_id),
        )
        .unwrap();
        crate::lite::milestone_set_status(dir.path(), "M-01", "review", "lead", None).unwrap();
        fs::write(
            dir.path().join(".lmbrain-lite/PROFILE.json"),
            r#"{"profile":"gamedev"}"#,
        )
        .unwrap();
        crate::lite::milestone_set_status(dir.path(), "M-01", "done", "operator", None).unwrap();
        let directory = dir.path().join(".lmbrain-lite/look/approved/M-01");
        let captures: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(captures.len(), 1);
        assert!(captures
            .iter()
            .all(|name| name.ends_with("-front-front.png")));
    }

    #[test]
    fn review_rejects_an_obsolete_reference() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        crate::look_board::look_reference_set_obsolete(
            dir.path(),
            "target.png",
            true,
            Some("The target changed."),
            "operator",
        )
        .unwrap();
        let error = look_review(dir.path(), input()).unwrap_err();
        assert!(error.to_string().contains("obsolete"));
        assert!(!dir.path().join(".lmbrain-lite/look/reviews").exists());
    }

    #[test]
    fn review_rejects_missing_capture() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        let mut input = input();
        input.shots[0].path = ".lmbrain-lite/look/captures/M-01/missing.png".into();
        assert!(look_review(dir.path(), input).is_err());
        assert!(!dir.path().join(".lmbrain-lite/look/reviews").exists());
        // A path from .lmbrain-lite/ that does not exist names the two tries.
        let mut input = self::input();
        input.shots[0].path = "look/captures/M-01/missing.png".into();
        let error = look_review(dir.path(), input).unwrap_err().to_string();
        assert!(
            error.contains(
                "look/captures/M-01/missing.png and .lmbrain-lite/look/captures/M-01/missing.png"
            ),
            "{error}"
        );
    }

    #[test]
    fn review_accepts_paths_from_the_kit_folder() {
        let dir = workspace();
        task_add_with_kind(
            dir.path(),
            "M-01",
            "Roof detail",
            Some(TaskKind::Look),
            "lead",
        )
        .unwrap();
        let mut input = input();
        // The kit tells the paths from .lmbrain-lite/ (#106).
        input.shots[0].path = "look/captures/M-01/front.png".into();
        input.shots[0].reference = Some("look/references/target.png".into());
        input.references = vec!["./look/references/target.png".into()];
        let review = look_review(dir.path(), input).unwrap();
        // The record keeps one form: from the project root.
        assert_eq!(
            review.shots[0].path,
            ".lmbrain-lite/look/captures/M-01/front.png"
        );
        assert_eq!(
            review.references[0],
            ".lmbrain-lite/look/references/target.png"
        );
    }
}
