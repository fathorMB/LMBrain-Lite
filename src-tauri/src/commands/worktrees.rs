//! Git worktrees the app creates, removes and prunes (#18).
//!
//! The read side (`git_details::get_git_worktrees`) already enumerates linked
//! worktrees from git's own registry. This is the write side. Every target is
//! resolved through that registry, never from a client-supplied path, and the
//! app places the worktrees it creates in one predictable directory beside the
//! repository, so they never appear in the main tree's status.

use std::path::{Path, PathBuf};

use crate::commands::git_details::{
    get_git_worktrees, resolve_worktree_path, run_git_raw, GitWorktree,
};

/// `<parent>/<repo name>-worktrees/`, beside the repository. Outside the
/// working tree, so nothing in it is ever untracked in the main checkout.
pub fn worktrees_dir(repo_root: &Path) -> PathBuf {
    let name = repo_root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "repository".into());
    repo_root
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| repo_root.to_path_buf())
        .join(format!("{name}-worktrees"))
}

/// `agent/m-02-t-03-refresh-tokens` → `agent-m-02-t-03-refresh-tokens`: the
/// directory name, and therefore the worktree name in git's registry.
pub fn branch_slug(branch: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = true;
    for ch in branch.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    let slug = slug.trim_matches(|c| c == '-' || c == '.').to_string();
    if slug.is_empty() {
        "worktree".into()
    } else {
        slug
    }
}

/// Refuse anything git would not accept as a branch name, before spawning it.
pub fn validate_branch(repo_root: &Path, branch: &str) -> Result<String, String> {
    let branch = branch.trim();
    if branch.is_empty() {
        return Err("a branch name is required".into());
    }
    if branch.len() > 200 || branch.contains(char::is_whitespace) || branch.starts_with('-') {
        return Err(format!("'{branch}' is not a valid branch name"));
    }
    run_git_raw(
        &repo_root.to_string_lossy(),
        &["check-ref-format", "--branch", branch],
    )
    .map_err(|_| format!("'{branch}' is not a valid branch name"))?;
    Ok(branch.to_string())
}

/// `git worktree add`, on a new branch or an existing one, in the predictable
/// directory. Returns the worktree as git now registers it.
/// The linked worktrees under [`worktrees_dir`] that exist on disk. A plain
/// directory listing: no git call, so the open of a workspace stays fast.
pub fn app_worktree_dirs(repo_root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(worktrees_dir(repo_root)) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(".git").is_file())
        .collect();
    dirs.sort();
    dirs
}

pub fn create_worktree(repo_root: &Path, branch: &str) -> Result<GitWorktree, String> {
    let repo = repo_root.to_string_lossy().into_owned();
    let branch = validate_branch(repo_root, branch)?;
    let slug = branch_slug(&branch);
    let directory = worktrees_dir(repo_root);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    let target = directory.join(&slug);
    if target.exists() {
        return Err(format!(
            "{} already exists; remove or prune it first",
            target.display()
        ));
    }
    if get_git_worktrees(&repo)?
        .iter()
        .any(|worktree| worktree.name == slug)
    {
        return Err(format!(
            "a worktree named '{slug}' is already registered; prune it first"
        ));
    }
    let target_text = target.to_string_lossy().into_owned();
    let branch_exists = run_git_raw(
        &repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .is_ok();
    if branch_exists {
        run_git_raw(&repo, &["worktree", "add", &target_text, &branch])?;
    } else {
        run_git_raw(&repo, &["worktree", "add", "-b", &branch, &target_text])?;
    }
    get_git_worktrees(&repo)?
        .into_iter()
        .find(|worktree| worktree.name == slug)
        .ok_or_else(|| format!("git did not register the worktree '{slug}'"))
}

/// The reasons a worktree cannot be removed, named. Pure so the rule is
/// testable: a dirty tree is the one refusal.
pub fn removal_blockers(worktree: &GitWorktree) -> Vec<String> {
    let mut blockers = Vec::new();
    if let Some(details) = &worktree.details {
        if !details.files.is_empty() {
            blockers.push(format!(
                "{} has {} uncommitted change{}",
                worktree.name,
                details.files.len(),
                if details.files.len() == 1 { "" } else { "s" }
            ));
        }
    }
    blockers
}

/// `git worktree remove`, refused when the tree is dirty. Forcing past that is
/// a terminal decision, not an app button.
pub fn remove_worktree(repo_root: &Path, name: &str) -> Result<Vec<GitWorktree>, String> {
    let repo = repo_root.to_string_lossy().into_owned();
    let path = resolve_worktree_path(&repo, name)?;
    let worktree = get_git_worktrees(&repo)?
        .into_iter()
        .find(|worktree| worktree.name == name)
        .ok_or_else(|| "Unknown git worktree".to_string())?;
    let blockers = removal_blockers(&worktree);
    if !blockers.is_empty() {
        return Err(format!("refusing to remove: {}", blockers.join("; ")));
    }
    run_git_raw(&repo, &["worktree", "remove", &path])?;
    get_git_worktrees(&repo)
}

/// `git worktree prune`: forgets registrations whose directory is gone.
pub fn prune_worktrees(repo_root: &Path) -> Result<Vec<GitWorktree>, String> {
    let repo = repo_root.to_string_lossy().into_owned();
    run_git_raw(&repo, &["worktree", "prune"])?;
    get_git_worktrees(&repo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(repo: &Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// A repository inside a holder directory, so the sibling worktrees
    /// directory lands in the holder and is cleaned up with it.
    fn repository() -> (tempfile::TempDir, PathBuf) {
        let holder = tempfile::tempdir().unwrap();
        let repo = holder.path().join("project");
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init"]);
        git(&repo, &["config", "user.email", "tests@example.com"]);
        git(&repo, &["config", "user.name", "LMBrain tests"]);
        std::fs::write(repo.join("tracked.txt"), "before\n").unwrap();
        git(&repo, &["add", "tracked.txt"]);
        git(&repo, &["commit", "-m", "baseline"]);
        (holder, repo)
    }

    #[test]
    fn slugs_and_the_worktrees_directory_are_derived_predictably() {
        assert_eq!(
            branch_slug("agent/M-02-T-03 Refresh tokens!"),
            "agent-m-02-t-03-refresh-tokens"
        );
        assert_eq!(branch_slug("///"), "worktree");
        assert_eq!(
            worktrees_dir(Path::new("/srv/repos/lite")),
            PathBuf::from("/srv/repos/lite-worktrees")
        );
    }

    #[test]
    fn creates_beside_the_repository_and_never_dirties_the_main_tree() {
        let (holder, repo) = repository();
        let created = create_worktree(&repo, "agent/m-01-t-01-form").unwrap();
        assert_eq!(created.name, "agent-m-01-t-01-form");
        assert_eq!(created.branch.as_deref(), Some("agent/m-01-t-01-form"));
        assert_eq!(
            Path::new(&created.path).canonicalize().unwrap(),
            holder
                .path()
                .join("project-worktrees")
                .join("agent-m-01-t-01-form")
                .canonicalize()
                .unwrap()
        );
        // The main tree's status is untouched by the new directory.
        let status = run_git_raw(&repo.to_string_lossy(), &["status", "--porcelain"]).unwrap();
        assert!(status.trim().is_empty(), "{status}");
        // Creating it again is refused rather than clobbered.
        assert!(create_worktree(&repo, "agent/m-01-t-01-form").is_err());
        // An existing branch is checked out rather than recreated.
        git(&repo, &["branch", "feature/existing"]);
        let existing = create_worktree(&repo, "feature/existing").unwrap();
        assert_eq!(existing.branch.as_deref(), Some("feature/existing"));
        // Invalid names never reach git worktree add.
        assert!(create_worktree(&repo, "bad name").is_err());
        assert!(create_worktree(&repo, "-flag").is_err());
        assert!(create_worktree(&repo, "a..b").is_err());
    }

    #[test]
    fn removal_refuses_dirty_trees_by_name_and_prune_clears_stale_entries() {
        let (_holder, repo) = repository();
        let created = create_worktree(&repo, "agent/m-01-t-02-api").unwrap();
        std::fs::write(Path::new(&created.path).join("tracked.txt"), "dirty\n").unwrap();
        let error = remove_worktree(&repo, &created.name).unwrap_err();
        assert!(error.contains("1 uncommitted change"), "{error}");
        git(Path::new(&created.path), &["checkout", "--", "tracked.txt"]);

        let remaining = remove_worktree(&repo, &created.name).unwrap();
        assert!(remaining.is_empty());
        assert!(!Path::new(&created.path).exists());
        assert!(remove_worktree(&repo, "..").is_err());

        // A directory deleted behind git's back is prunable, and prune clears it.
        let stale = create_worktree(&repo, "agent/m-01-t-03-stale").unwrap();
        std::fs::remove_dir_all(&stale.path).unwrap();
        let listed = get_git_worktrees(&repo.to_string_lossy()).unwrap();
        assert!(listed.iter().any(|worktree| worktree.prunable));
        let pruned = prune_worktrees(&repo).unwrap();
        assert!(pruned.is_empty());
    }
}
