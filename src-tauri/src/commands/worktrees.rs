//! Git worktrees the app creates, removes and prunes (#18).
//!
//! The read side (`git_details::get_git_worktrees`) already enumerates linked
//! worktrees from git's own registry. This is the write side. Every target is
//! resolved through that registry, never from a client-supplied path, and the
//! app places the worktrees it creates in one predictable directory beside the
//! repository, so they never appear in the main tree's status.

use std::path::{Path, PathBuf};

use crate::commands::git_details::{get_git_worktrees, resolve_worktree_path, run_git_raw, GitWorktree};
use crate::models::session::{SessionInfo, SessionStatus};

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

/// The branch a dispatched sub-agent gets: `agent/<task-id>-<slug>` (#18).
pub fn agent_branch(task: &str, name: &str) -> String {
    let task = task.to_ascii_lowercase().replace('/', "-");
    format!("agent/{}-{}", task, branch_slug(name))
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
    run_git_raw(&repo_root.to_string_lossy(), &["check-ref-format", "--branch", branch])
        .map_err(|_| format!("'{branch}' is not a valid branch name"))?;
    Ok(branch.to_string())
}

/// `git worktree add`, on a new branch or an existing one, in the predictable
/// directory. Returns the worktree as git now registers it.
pub fn create_worktree(repo_root: &Path, branch: &str) -> Result<GitWorktree, String> {
    let repo = repo_root.to_string_lossy().into_owned();
    let branch = validate_branch(repo_root, branch)?;
    let slug = branch_slug(&branch);
    let directory = worktrees_dir(repo_root);
    std::fs::create_dir_all(&directory).map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    let target = directory.join(&slug);
    if target.exists() {
        return Err(format!(
            "{} already exists; remove or prune it first",
            target.display()
        ));
    }
    if get_git_worktrees(&repo)?.iter().any(|worktree| worktree.name == slug) {
        return Err(format!("a worktree named '{slug}' is already registered; prune it first"));
    }
    let target_text = target.to_string_lossy().into_owned();
    let branch_exists = run_git_raw(&repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok();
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
/// testable: a dirty tree and a live session are both refusals.
pub fn removal_blockers(worktree: &GitWorktree, sessions: &[SessionInfo]) -> Vec<String> {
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
    let live: Vec<&str> = sessions
        .iter()
        .filter(|session| {
            session.status == SessionStatus::Running && session.worktree.as_deref() == Some(worktree.name.as_str())
        })
        .map(|session| session.label.as_str())
        .collect();
    if !live.is_empty() {
        blockers.push(format!("{} has a live session: {}", worktree.name, live.join(", ")));
    }
    blockers
}

/// `git worktree remove`, refused when the tree is dirty or a session lives in
/// it. Forcing past either is a terminal decision, not an app button.
pub fn remove_worktree(repo_root: &Path, name: &str, sessions: &[SessionInfo]) -> Result<Vec<GitWorktree>, String> {
    let repo = repo_root.to_string_lossy().into_owned();
    let path = resolve_worktree_path(&repo, name)?;
    let worktree = get_git_worktrees(&repo)?
        .into_iter()
        .find(|worktree| worktree.name == name)
        .ok_or_else(|| "Unknown git worktree".to_string())?;
    let blockers = removal_blockers(&worktree, sessions);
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

/// Where a session for `worktree` runs: the registered path, resolved through
/// git, never a client path.
pub fn session_cwd(repo_root: &Path, worktree: Option<&str>) -> Result<PathBuf, String> {
    match worktree.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => resolve_worktree_path(&repo_root.to_string_lossy(), name).map(PathBuf::from),
        None => Ok(repo_root.to_path_buf()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::session::{AgentHost, ModelRoute};
    use std::process::Command;

    fn git(repo: &Path, args: &[&str]) {
        let output = Command::new("git").arg("-C").arg(repo).args(args).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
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

    fn session(worktree: Option<&str>, status: SessionStatus) -> SessionInfo {
        SessionInfo {
            id: "s".into(),
            label: "sub:x".into(),
            host: AgentHost::Claude,
            route: ModelRoute::Native,
            model: None,
            status,
            exit_code: None,
            subagent_request: None,
            host_session_id: None,
            worktree: worktree.map(str::to_string),
        }
    }

    #[test]
    fn slugs_and_agent_branches_are_derived_predictably() {
        assert_eq!(branch_slug("agent/M-02-T-03 Refresh tokens!"), "agent-m-02-t-03-refresh-tokens");
        assert_eq!(branch_slug("///"), "worktree");
        assert_eq!(agent_branch("M-02/T-03", "refresh-token-rotation"), "agent/m-02-t-03-refresh-token-rotation");
        assert_eq!(agent_branch("M-01", "Audit deps"), "agent/m-01-audit-deps");
        assert_eq!(worktrees_dir(Path::new("/srv/repos/lite")), PathBuf::from("/srv/repos/lite-worktrees"));
    }

    #[test]
    fn creates_beside_the_repository_and_never_dirties_the_main_tree() {
        let (holder, repo) = repository();
        let created = create_worktree(&repo, "agent/m-01-t-01-form").unwrap();
        assert_eq!(created.name, "agent-m-01-t-01-form");
        assert_eq!(created.branch.as_deref(), Some("agent/m-01-t-01-form"));
        assert_eq!(
            Path::new(&created.path).canonicalize().unwrap(),
            holder.path().join("project-worktrees").join("agent-m-01-t-01-form").canonicalize().unwrap()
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
        assert_eq!(session_cwd(&repo, Some("agent-m-01-t-01-form")).unwrap(), PathBuf::from(&created.path));
        assert_eq!(session_cwd(&repo, None).unwrap(), repo);
        assert!(session_cwd(&repo, Some("nope")).is_err());
    }

    #[test]
    fn removal_refuses_dirty_trees_and_live_sessions_by_name_and_prune_clears_stale_entries() {
        let (_holder, repo) = repository();
        let created = create_worktree(&repo, "agent/m-01-t-02-api").unwrap();
        std::fs::write(Path::new(&created.path).join("tracked.txt"), "dirty\n").unwrap();
        let error = remove_worktree(&repo, &created.name, &[]).unwrap_err();
        assert!(error.contains("1 uncommitted change"), "{error}");
        git(Path::new(&created.path), &["checkout", "--", "tracked.txt"]);

        let live = session(Some("agent-m-01-t-02-api"), SessionStatus::Running);
        let error = remove_worktree(&repo, &created.name, std::slice::from_ref(&live)).unwrap_err();
        assert!(error.contains("live session: sub:x"), "{error}");
        let exited = session(Some("agent-m-01-t-02-api"), SessionStatus::Exited);
        let elsewhere = session(None, SessionStatus::Running);
        let remaining = remove_worktree(&repo, &created.name, &[exited, elsewhere]).unwrap();
        assert!(remaining.is_empty());
        assert!(!Path::new(&created.path).exists());
        assert!(remove_worktree(&repo, "..", &[]).is_err());

        // A directory deleted behind git's back is prunable, and prune clears it.
        let stale = create_worktree(&repo, "agent/m-01-t-03-stale").unwrap();
        std::fs::remove_dir_all(&stale.path).unwrap();
        let listed = get_git_worktrees(&repo.to_string_lossy()).unwrap();
        assert!(listed.iter().any(|worktree| worktree.prunable));
        let pruned = prune_worktrees(&repo).unwrap();
        assert!(pruned.is_empty());
    }

    #[test]
    fn blockers_are_named_not_boolean() {
        let worktree = GitWorktree {
            name: "agent-x".into(),
            path: "/tmp/agent-x".into(),
            branch: Some("agent/x".into()),
            head: None,
            prunable: false,
            locked: false,
            details: None,
        };
        assert!(removal_blockers(&worktree, &[session(None, SessionStatus::Running)]).is_empty());
        let blockers = removal_blockers(&worktree, &[session(Some("agent-x"), SessionStatus::Running)]);
        assert_eq!(blockers.len(), 1);
        assert!(blockers[0].contains("live session"));
    }
}
