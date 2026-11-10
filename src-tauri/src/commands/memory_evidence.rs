//! Opens an evidence file of a Project Memory record (#42). The file is in
//! another repository, outside the path guard of the workspace, so the rule
//! is narrow: only a path that the record lists as evidence, and only when it
//! resolves inside the local copy of that repository.

use std::path::{Path, PathBuf};

/// The file of `path` inside `repository`, when `listed` has it and it does not leave the repository.
pub fn resolve_evidence(repository: &Path, listed: &[&str], path: &str) -> Result<PathBuf, String> {
    let wanted = path.trim();
    if !listed.iter().any(|item| item.trim() == wanted) {
        return Err(format!("{wanted} is not evidence of this memory"));
    }
    let root = repository
        .canonicalize()
        .map_err(|_| format!("The local copy {} is not available", repository.display()))?;
    let target = root
        .join(wanted)
        .canonicalize()
        .map_err(|_| format!("{wanted} does not exist in the local copy"))?;
    if !target.starts_with(&root) {
        return Err(format!("{wanted} is outside the repository"));
    }
    if !target.is_file() {
        return Err(format!("{wanted} is not a file"));
    }
    Ok(target)
}

/// The evidence file of the memory `memory_id` in the workspace at `root`.
pub fn evidence_target(root: &Path, memory_id: &str, path: &str) -> Result<PathBuf, String> {
    let memory = lmbrain_core::read_memory(root, memory_id).map_err(|e| e.to_string())?;
    if !memory.available {
        return Err(format!(
            "The local copy of {} is not available",
            memory.name
        ));
    }
    let listed: Vec<&str> = memory
        .encounters
        .iter()
        .flat_map(|encounter| {
            encounter
                .evidence
                .iter()
                .map(|evidence| evidence.path.as_str())
        })
        .collect();
    resolve_evidence(Path::new(&memory.repository_path), &listed, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_listed_file_inside_the_repository_opens() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("docs")).unwrap();
        fs::write(dir.path().join("docs/README.md"), "x").unwrap();
        let target = resolve_evidence(dir.path(), &["docs/README.md"], "docs/README.md").unwrap();
        assert!(target.ends_with("README.md"));
    }

    #[test]
    fn a_path_that_is_not_evidence_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("secret.txt"), "x").unwrap();
        let error = resolve_evidence(dir.path(), &["README.md"], "secret.txt").unwrap_err();
        assert!(error.contains("not evidence"));
    }

    #[test]
    fn a_listed_path_that_leaves_the_repository_is_refused() {
        let outer = tempfile::tempdir().unwrap();
        let repository = outer.path().join("repo");
        fs::create_dir_all(&repository).unwrap();
        fs::write(outer.path().join("outside.txt"), "x").unwrap();
        let error =
            resolve_evidence(&repository, &["../outside.txt"], "../outside.txt").unwrap_err();
        assert!(error.contains("outside the repository"));
    }

    #[test]
    fn a_missing_file_or_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        assert!(resolve_evidence(dir.path(), &["gone.md"], "gone.md")
            .unwrap_err()
            .contains("does not exist"));
        assert!(resolve_evidence(dir.path(), &["src"], "src")
            .unwrap_err()
            .contains("not a file"));
        assert!(resolve_evidence(&dir.path().join("nope"), &["a"], "a")
            .unwrap_err()
            .contains("not available"));
    }
}
