//! Kit profile selection and the pointers exposed to agents.

use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    frontmatter::atomic_write,
    lite::{append_log_line, LiteError, KIT_DIR},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const PROFILE_FILE: &str = "PROFILE.json";
pub const GAMEDEV_PROFILE_DIR: &str = "profiles/gamedev";
/// The engines of the gamedev profile. Each one has a folder in
/// `profiles/gamedev/engines/`.
pub const GAMEDEV_ENGINES: &[&str] = &["unity", "godot", "unreal", "custom"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KitProfile {
    #[serde(default = "standard")]
    pub profile: String,
    #[serde(default = "custom")]
    pub engine: String,
    #[serde(default)]
    pub focus: Vec<String>,
}

fn standard() -> String {
    "standard".into()
}

fn custom() -> String {
    "custom".into()
}

impl Default for KitProfile {
    fn default() -> Self {
        Self {
            profile: standard(),
            engine: custom(),
            focus: Vec::new(),
        }
    }
}

pub fn read_profile(root: &Path) -> KitProfile {
    fs::read(root.join(KIT_DIR).join(PROFILE_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn profile_files(profile: &KitProfile) -> Vec<String> {
    if profile.profile != "gamedev" {
        return Vec::new();
    }
    let mut files = vec![
        "GAMEDEV.md".to_string(),
        "look/ART-DIRECTION.md".to_string(),
        "look/shots.json".to_string(),
        "look/checklist.md".to_string(),
        "scenes.md".to_string(),
        "budgets.json".to_string(),
        "assets/manifest.json".to_string(),
    ];
    for skill in [
        format!("capture-{}", profile.engine),
        "game-harness".to_string(),
        "engine-hygiene".to_string(),
        "asset-intake".to_string(),
        "perf-measure".to_string(),
        "spatial-sanity".to_string(),
    ] {
        files.push(format!("skills/{skill}.md"));
    }
    files
        .into_iter()
        .map(|path| format!("{KIT_DIR}/{path}"))
        .collect()
}

fn copy_missing(
    source: &Path,
    destination: &Path,
    added: &mut Vec<String>,
) -> Result<(), LiteError> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if from.is_dir() {
            copy_missing(&from, &to, added)?;
        } else if from.is_file() && !to.exists() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&from, &to)?;
            added.push(to.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

/// Make sure that the kit has each gamedev template before the first write
/// (#87). A kit that was migrated by hand can be without `profiles/`.
fn require_templates(kit: &Path, engine: &str) -> Result<(), LiteError> {
    let gamedev = kit.join(GAMEDEV_PROFILE_DIR);
    let mut missing = Vec::new();
    if !gamedev.join("GAMEDEV.md").is_file() {
        missing.push(format!("{GAMEDEV_PROFILE_DIR}/GAMEDEV.md"));
    }
    for folder in ["overlay".to_string(), format!("engines/{engine}")] {
        if !gamedev.join(&folder).is_dir() {
            missing.push(format!("{GAMEDEV_PROFILE_DIR}/{folder}/"));
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(LiteError::Invalid(format!(
        "the kit does not have the gamedev templates {}. Nothing was changed. Ask the operator to complete the kit migration, or copy {KIT_DIR}/profiles/ from the kit of the app, then call the tool again",
        missing.join(", ")
    )))
}

/// Enable gamedev without replacing project material. The bundled profile
/// templates are already present in the kit after initialization or migration.
pub fn profile_set_gamedev(
    root: impl AsRef<Path>,
    engine: &str,
    focus: Vec<String>,
    by: &str,
) -> Result<(KitProfile, Vec<String>), LiteError> {
    if by.trim().is_empty() {
        return Err(LiteError::Invalid("by must contain text".into()));
    }
    if !GAMEDEV_ENGINES.contains(&engine) {
        return Err(LiteError::Invalid(
            "engine must be unity, godot, unreal or custom".into(),
        ));
    }
    let guard = PathGuard::new(root)?;
    let root = guard.root();
    let kit = root.join(KIT_DIR);
    if !kit.is_dir() {
        return Err(LiteError::NotFound(KIT_DIR.into()));
    }
    let _lock = WorkspaceLock::acquire(root)?;
    let current = read_profile(root);
    if current.profile != "standard" && current.profile != "gamedev" {
        return Err(LiteError::Invalid(format!(
            "cannot change profile {} to gamedev",
            current.profile
        )));
    }
    if current.profile == "gamedev" && (current.engine != engine || current.focus != focus) {
        return Err(LiteError::Invalid(
            "an enabled gamedev profile cannot change engine or focus".into(),
        ));
    }
    require_templates(&kit, engine)?;
    let profile = KitProfile {
        profile: "gamedev".into(),
        engine: engine.into(),
        focus,
    };
    let mut added = Vec::new();
    let gamedev = kit.join(GAMEDEV_PROFILE_DIR);
    let document = gamedev.join("GAMEDEV.md");
    if !kit.join("GAMEDEV.md").exists() {
        fs::copy(&document, kit.join("GAMEDEV.md"))?;
        added.push(format!("{KIT_DIR}/GAMEDEV.md"));
    }
    copy_missing(&gamedev.join("overlay"), &kit, &mut added)?;
    // The engine folder mirrors the kit: `skills/` and, for some engines,
    // `templates/`. The kit migration copies the same tree.
    copy_missing(&gamedev.join("engines").join(engine), &kit, &mut added)?;
    let content = serde_json::to_string_pretty(&profile)
        .map_err(|error| LiteError::Invalid(format!("cannot encode profile: {error}")))?
        + "\n";
    atomic_write(&kit.join(PROFILE_FILE), &content)?;
    crate::kit_migration::record_profile_baseline(root, &added).map_err(|error| {
        LiteError::Invalid(format!("cannot record the profile baseline: {error}"))
    })?;
    append_log_line(
        root,
        by,
        None,
        "profile",
        &format!("gamedev engine {engine}; added {} files", added.len()),
    )?;
    Ok((profile, added))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kit_without_a_profile_is_standard() {
        let dir = tempfile::tempdir().unwrap();
        let profile = read_profile(dir.path());
        assert_eq!(profile, KitProfile::default());
        assert!(profile_files(&profile).is_empty());
    }

    #[test]
    fn gamedev_selection_preserves_project_files_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        fs::create_dir_all(kit.join(GAMEDEV_PROFILE_DIR).join("overlay/look")).unwrap();
        fs::create_dir_all(kit.join(GAMEDEV_PROFILE_DIR).join("engines/unity/skills")).unwrap();
        fs::create_dir_all(kit.join("look")).unwrap();
        fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
        fs::write(kit.join("AGENT.md"), "operator edit\n").unwrap();
        fs::write(kit.join("VERSION"), "1.2.0\n").unwrap();
        fs::write(
            kit.join(".kit-baseline.json"),
            r#"{"version":"1.2.0","files":{"AGENT.md":"release-digest"}}"#,
        )
        .unwrap();
        fs::write(kit.join(GAMEDEV_PROFILE_DIR).join("GAMEDEV.md"), "game\n").unwrap();
        fs::write(
            kit.join(GAMEDEV_PROFILE_DIR)
                .join("overlay/look/shots.json"),
            "{}\n",
        )
        .unwrap();
        fs::write(
            kit.join(GAMEDEV_PROFILE_DIR)
                .join("engines/unity/skills/capture-unity.md"),
            "capture\n",
        )
        .unwrap();
        fs::write(kit.join("look/shots.json"), "project\n").unwrap();
        let first = profile_set_gamedev(dir.path(), "unity", vec!["look".into()], "lead").unwrap();
        assert!(first
            .1
            .iter()
            .any(|path| path.ends_with("capture-unity.md")));
        let second = profile_set_gamedev(dir.path(), "unity", vec!["look".into()], "lead").unwrap();
        assert!(second.1.is_empty());
        assert_eq!(
            fs::read_to_string(kit.join("look/shots.json")).unwrap(),
            "project\n"
        );
        assert!(fs::read_to_string(kit.join("LOG.md"))
            .unwrap()
            .contains("gamedev engine unity"));
        assert_eq!(read_profile(dir.path()).engine, "unity");
        let baseline: serde_json::Value =
            serde_json::from_slice(&fs::read(kit.join(".kit-baseline.json")).unwrap()).unwrap();
        assert_eq!(baseline["files"]["AGENT.md"], "release-digest");
        assert!(baseline["files"]["GAMEDEV.md"].is_string());
        assert!(baseline["files"].get("skills/capture-unity.md").is_none());
        assert!(baseline["files"].get("LOG.md").is_none());
    }

    /// #85: the profile selection records the digests of the kit skills that
    /// it copies, and never of a project skill.
    #[test]
    fn gamedev_selection_records_the_kit_skills_that_it_copies() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        let engine = kit.join(GAMEDEV_PROFILE_DIR).join("engines/unreal");
        fs::create_dir_all(engine.join("skills")).unwrap();
        fs::create_dir_all(engine.join("templates")).unwrap();
        fs::create_dir_all(kit.join(GAMEDEV_PROFILE_DIR).join("overlay")).unwrap();
        fs::write(kit.join(GAMEDEV_PROFILE_DIR).join("GAMEDEV.md"), "game\n").unwrap();
        fs::create_dir_all(kit.join("skills")).unwrap();
        fs::write(kit.join("VERSION"), "1.3.0\n").unwrap();
        fs::write(
            engine.join("skills/capture-unreal.md"),
            "---\nid: SKILL-UNREAL-CAPTURE\nsource: kit\n---\ncapture\n",
        )
        .unwrap();
        fs::write(engine.join("skills/game-harness.md"), "no marker\n").unwrap();
        fs::write(engine.join("templates/unreal.gitignore"), "Binaries/\n").unwrap();
        fs::write(kit.join("skills/deploy.md"), "---\nsource: kit\n---\n").unwrap();
        let (profile, added) = profile_set_gamedev(dir.path(), "unreal", vec![], "lead").unwrap();
        assert_eq!(profile.engine, "unreal");
        assert!(added.iter().any(|path| path.ends_with("unreal.gitignore")));
        assert!(kit.join("templates/unreal.gitignore").is_file());
        let baseline: serde_json::Value =
            serde_json::from_slice(&fs::read(kit.join(".kit-baseline.json")).unwrap()).unwrap();
        assert!(baseline["files"]["skills/capture-unreal.md"].is_string());
        assert!(baseline["files"]["templates/unreal.gitignore"].is_string());
        assert!(baseline["files"].get("skills/game-harness.md").is_none());
        assert!(baseline["files"].get("skills/deploy.md").is_none());
    }

    /// #87: each missing template stops the tool before the first write.
    #[test]
    fn a_missing_template_stops_the_selection_before_the_first_write() {
        for missing in ["", "GAMEDEV.md", "overlay", "engines/unity"] {
            let dir = tempfile::tempdir().unwrap();
            let kit = dir.path().join(KIT_DIR);
            let gamedev = kit.join(GAMEDEV_PROFILE_DIR);
            fs::create_dir_all(gamedev.join("overlay/look")).unwrap();
            fs::create_dir_all(gamedev.join("engines/unity/skills")).unwrap();
            fs::write(gamedev.join("GAMEDEV.md"), "game\n").unwrap();
            fs::write(gamedev.join("overlay/look/shots.json"), "{}\n").unwrap();
            fs::write(gamedev.join("engines/unity/skills/a.md"), "a\n").unwrap();
            fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
            let target = gamedev.join(missing);
            if target.is_dir() {
                fs::remove_dir_all(&target).unwrap();
            } else {
                fs::remove_file(&target).unwrap();
            }

            let error = profile_set_gamedev(dir.path(), "unity", vec![], "lead")
                .unwrap_err()
                .to_string();

            assert!(error.contains(missing), "{missing}: {error}");
            assert!(error.contains("kit migration"), "{error}");
            for path in [PROFILE_FILE, "GAMEDEV.md", "look", "skills"] {
                assert!(!kit.join(path).exists(), "{missing}: wrote {path}");
            }
            assert_eq!(fs::read_to_string(kit.join("LOG.md")).unwrap(), "# Log\n");
        }
    }

    #[test]
    fn the_engine_must_be_a_known_engine() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(KIT_DIR)).unwrap();
        let error = profile_set_gamedev(dir.path(), "cryengine", vec![], "lead").unwrap_err();
        assert!(error.to_string().contains("unreal"), "{error}");
    }

    #[test]
    fn a_gamedev_profile_has_engine_and_pointers() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        fs::create_dir_all(&kit).unwrap();
        fs::write(
            kit.join(PROFILE_FILE),
            r#"{"profile":"gamedev","engine":"unity","focus":["look"]}"#,
        )
        .unwrap();
        let profile = read_profile(dir.path());
        assert_eq!(profile.profile, "gamedev");
        assert_eq!(profile.engine, "unity");
        assert_eq!(profile.focus, vec!["look"]);
        assert!(profile_files(&profile)
            .iter()
            .any(|path| path.ends_with("look/shots.json")));
        let digest = crate::build_digest(dir.path());
        assert_eq!(digest.profile, "gamedev");
        assert_eq!(digest.engine, "unity");
        assert_eq!(digest.focus, vec!["look"]);
        assert!(!digest.profile_files.is_empty());
    }
}
