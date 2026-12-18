//! Records of independent reviews of game look, feel and audio tasks.

use std::{collections::BTreeMap, fs, path::Path};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::{
    frontmatter::atomic_write,
    lite::{read_roadmap, LiteError},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const LOOK_REVIEWS_DIR: &str = ".lmbrain-lite/look/reviews";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct LookShot {
    pub id: String,
    pub path: String,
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
    pub references: Vec<String>,
    /// A result for each checklist class: defects or `no defect found`.
    pub checklist: BTreeMap<String, String>,
    pub defects: Vec<LookDefect>,
    /// `verified` or `operator must judge`, with supporting detail.
    pub motion: String,
    pub not_verified: Vec<String>,
    pub critic_verdict: String,
    pub by: String,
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
    /// Approved capture paths by milestone.
    pub approved: BTreeMap<String, Vec<String>>,
}

pub fn list_visual_reviews(root: impl AsRef<Path>) -> Result<VisualReviewData, LiteError> {
    let root = root.as_ref();
    let directory = root.join(LOOK_REVIEWS_DIR);
    let mut reviews = Vec::new();
    if directory.is_dir() {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.extension().and_then(|value| value.to_str()) == Some("json") {
                reviews.push(
                    serde_json::from_str::<LookReview>(&fs::read_to_string(path)?).map_err(
                        |error| LiteError::Invalid(format!("invalid look review: {error}")),
                    )?,
                );
            }
        }
    }
    reviews.sort_by(|left, right| right.created.cmp(&left.created));
    let roadmap = read_roadmap(root);
    let approved_root = root.join(LOOK_APPROVED_DIR);
    let mut approved = BTreeMap::new();
    if approved_root.is_dir() {
        for entry in fs::read_dir(approved_root)? {
            let path = entry?.path();
            if !path.is_dir() {
                continue;
            }
            let Some(id) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let mut captures = Vec::new();
            for capture in fs::read_dir(&path)? {
                let capture = capture?.path();
                if capture.is_file() {
                    captures.push(format!(
                        "{LOOK_APPROVED_DIR}/{id}/{}",
                        capture
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or_default()
                    ));
                }
            }
            captures.sort();
            approved.insert(id.to_string(), captures);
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
    let data = list_visual_reviews(root)?;
    let notes: Vec<String> = data
        .reviews
        .iter()
        .filter(|review| review.milestone_id == milestone_id)
        .flat_map(|review| {
            review
                .annotations
                .iter()
                .map(move |annotation| (review, annotation))
        })
        .map(|(review, annotation)| {
            let path = review
                .shots
                .iter()
                .find(|shot| shot.id == annotation.shot_id)
                .map(|shot| shot.path.as_str())
                .unwrap_or("unknown shot");
            format!(
                "{} {} at {}.{:03}%, {}.{:03}%: {}",
                annotation.id,
                path,
                annotation.x / 10,
                annotation.x % 10,
                annotation.y / 10,
                annotation.y % 10,
                annotation.note
            )
        })
        .collect();
    crate::lite::milestone_set_status_with_notes(
        root,
        milestone_id,
        "active",
        "operator",
        None,
        &notes,
    )
}

fn required(value: &str, name: &str) -> Result<(), LiteError> {
    if value.trim().is_empty() {
        Err(LiteError::Invalid(format!("{name} must contain text")))
    } else {
        Ok(())
    }
}

fn validate_file(guard: &PathGuard, path: &str, name: &str) -> Result<(), LiteError> {
    required(path, name)?;
    let candidate = Path::new(path);
    if candidate.is_absolute()
        || path
            .split(['/', '\\'])
            .any(|segment| segment == ".." || segment.is_empty())
    {
        return Err(LiteError::Invalid(format!(
            "{name} must be a relative path without parent traversal"
        )));
    }
    guard.resolve_existing(candidate)?;
    Ok(())
}

/// Store a complete critic record and append one line to the project log.
pub fn look_review(
    root: impl AsRef<Path>,
    input: LookReviewInput,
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
    if task.kind.is_none() {
        return Err(LiteError::Invalid(
            "a review needs a task of kind look, feel or audio".into(),
        ));
    }
    if input.shots.is_empty() || input.references.is_empty() || input.checklist.is_empty() {
        return Err(LiteError::Invalid(
            "shots, references and checklist must not be empty".into(),
        ));
    }
    let mut shot_ids = std::collections::BTreeSet::new();
    for shot in &input.shots {
        required(&shot.id, "shot id")?;
        if !shot_ids.insert(shot.id.trim()) {
            return Err(LiteError::Invalid("shot ids must be unique".into()));
        }
        validate_file(&guard, &shot.path, "shot path")?;
    }
    for reference in &input.references {
        validate_file(&guard, reference, "reference path")?;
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

/// Preserve the captures of a milestone when the operator accepts its review.
pub(crate) fn approve_captures(root: &Path, milestone_id: &str) -> Result<Vec<String>, LiteError> {
    let reviews_path = root.join(LOOK_REVIEWS_DIR);
    let mut reviews = Vec::new();
    if reviews_path.is_dir() {
        for entry in fs::read_dir(&reviews_path)? {
            let path = entry?.path();
            if path.extension().and_then(|value| value.to_str()) != Some("json") {
                continue;
            }
            let review: LookReview = serde_json::from_str(&fs::read_to_string(path)?)
                .map_err(|error| LiteError::Invalid(format!("invalid look review: {error}")))?;
            if review.milestone_id == milestone_id {
                reviews.push(review);
            }
        }
    }
    reviews.sort_by(|a, b| a.review_id.cmp(&b.review_id));
    let guard = PathGuard::new(root)?;
    let destination = root.join(LOOK_APPROVED_DIR).join(milestone_id);
    let mut copies = Vec::new();
    for review in reviews {
        for shot in review.shots {
            validate_file(&guard, &shot.path, "shot path")?;
            let source = guard.resolve_existing(Path::new(&shot.path))?;
            let file_name = source
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| LiteError::Invalid("shot path must have a file name".into()))?;
            let safe_shot: String = shot
                .id
                .chars()
                .map(|character| {
                    if character.is_ascii_alphanumeric() || character == '-' {
                        character
                    } else {
                        '-'
                    }
                })
                .collect();
            let name = format!("{}-{safe_shot}-{file_name}", review.review_id);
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
            .contains("front.png at 25.000%, 75.000%"));
        assert!(milestone.tasks[1].title.contains("Keep the roof detail"));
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
        assert_eq!(captures.len(), 2);
        assert!(captures
            .iter()
            .all(|name| name.ends_with("-front-front.png")));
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
    }
}
