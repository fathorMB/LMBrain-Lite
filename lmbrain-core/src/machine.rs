//! The machine part of an actor (#91).
//!
//! When the operator works with two computers on one project, each log line
//! must tell which computer wrote it. The app writes the machine name to
//! `.lmbrain-lite/runtime/machine.json` when it opens the workspace. Each log
//! write then adds `@<machine>` to a `by` value that has no machine part:
//! `lead@studio`, `sub:tests@laptop`, `operator@studio`. Without the file, the
//! `by` value does not change.

use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::{frontmatter::atomic_write, lite::KIT_DIR};

/// The file with the machine name, relative to the workspace root.
pub const MACHINE_FILE: &str = ".lmbrain-lite/runtime/machine.json";

/// The longest machine name.
pub const MACHINE_NAME_MAX: usize = 32;

/// The machine name of a line that has no machine part.
pub const UNKNOWN_MACHINE: &str = "unknown";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MachineFile {
    pub name: String,
}

/// Make a machine name from free text: lower case, letters, digits and `-`.
/// Returns `None` when nothing is left.
pub fn normalize_machine_name(raw: &str) -> Option<String> {
    let mut name = String::new();
    for character in raw.trim().chars() {
        let lower = character.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            name.push(lower);
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    let name: String = name
        .trim_matches('-')
        .chars()
        .take(MACHINE_NAME_MAX)
        .collect();
    let name = name.trim_end_matches('-').to_string();
    (!name.is_empty()).then_some(name)
}

/// The machine name that the app wrote for this workspace, if any.
pub fn read_machine_name(root: &Path) -> Option<String> {
    let source = fs::read_to_string(root.join(MACHINE_FILE)).ok()?;
    let file: MachineFile = serde_json::from_str(&source).ok()?;
    normalize_machine_name(&file.name)
}

/// Write the machine name for this workspace. Does nothing when the workspace
/// has no kit: the app does not make a kit folder only for this file.
pub fn write_machine_name(root: &Path, name: &str) -> std::io::Result<()> {
    if !root.join(KIT_DIR).is_dir() {
        return Ok(());
    }
    let Some(name) = normalize_machine_name(name) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the machine name has no letter or digit",
        ));
    };
    let path = root.join(MACHINE_FILE);
    if read_machine_name(root).as_deref() == Some(name.as_str()) {
        return Ok(());
    }
    let content = serde_json::to_string_pretty(&MachineFile { name })
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    atomic_write(&path, &format!("{content}\n"))
        .map_err(|error| std::io::Error::other(error.to_string()))
}

/// Split an actor into its role and its machine: `lead@studio` gives
/// (`lead`, `Some("studio")`). A value with no valid machine part gives
/// (the whole value, `None`).
pub fn split_actor(by: &str) -> (&str, Option<&str>) {
    let by = by.trim();
    match by.rsplit_once('@') {
        Some((role, machine))
            if !role.is_empty()
                && !machine.is_empty()
                && machine
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') =>
        {
            (role, Some(machine))
        }
        _ => (by, None),
    }
}

/// The role of an actor, without its machine part.
pub fn actor_role(by: &str) -> &str {
    split_actor(by).0
}

/// The actor with the machine part of this workspace. A value that already
/// has a machine part does not change.
pub fn with_machine(root: &Path, by: &str) -> String {
    let by = by.trim();
    if split_actor(by).1.is_some() {
        return by.to_string();
    }
    match read_machine_name(root) {
        Some(machine) => format!("{by}@{machine}"),
        None => by.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_normalized() {
        assert_eq!(
            normalize_machine_name("Studio PC").as_deref(),
            Some("studio-pc")
        );
        assert_eq!(
            normalize_machine_name("  --Laptop_2--").as_deref(),
            Some("laptop-2")
        );
        assert_eq!(normalize_machine_name("@@@"), None);
        let long = "a".repeat(80);
        assert_eq!(
            normalize_machine_name(&long).unwrap().len(),
            MACHINE_NAME_MAX
        );
    }

    #[test]
    fn actors_split_into_role_and_machine() {
        assert_eq!(split_actor("lead@studio"), ("lead", Some("studio")));
        assert_eq!(
            split_actor("sub:tests@laptop-2"),
            ("sub:tests", Some("laptop-2"))
        );
        assert_eq!(split_actor("operator"), ("operator", None));
        assert_eq!(split_actor("lead@"), ("lead@", None));
        assert_eq!(split_actor("lead@Studio PC"), ("lead@Studio PC", None));
        assert_eq!(actor_role("sub:x@m"), "sub:x");
    }

    #[test]
    fn the_machine_part_comes_from_the_runtime_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert_eq!(with_machine(root, "lead"), "lead");
        fs::create_dir_all(root.join(KIT_DIR)).unwrap();
        write_machine_name(root, "Studio").unwrap();
        assert_eq!(read_machine_name(root).as_deref(), Some("studio"));
        assert_eq!(with_machine(root, "lead"), "lead@studio");
        assert_eq!(with_machine(root, "operator@laptop"), "operator@laptop");
    }

    #[test]
    fn no_kit_means_no_file() {
        let dir = tempfile::tempdir().unwrap();
        write_machine_name(dir.path(), "studio").unwrap();
        assert!(!dir.path().join(MACHINE_FILE).exists());
    }
}
