//! Kit profile selection and the pointers exposed to agents.

use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::lite::KIT_DIR;

pub const PROFILE_FILE: &str = "PROFILE.json";
pub const GAMEDEV_PROFILE_DIR: &str = "profiles/gamedev";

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
