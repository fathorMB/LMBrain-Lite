use serde::{Deserialize, Serialize};
use std::path::{Component, Path};
use std::process::Command;

use crate::commands::filesystem::clean_path;
use crate::commands::process::hide_console;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFile {
    pub path: String,
    pub status: String, // "staged", "unstaged", "untracked", "conflicted", "deleted", "renamed"
    pub diff_target: String, // "staged", "unstaged", "untracked", "conflicted"
    pub original_path: Option<String>, // for renamed
    /// Lines added, from `git diff --numstat`. `None` for a binary file.
    pub additions: Option<u32>,
    /// Lines removed. `None` for a binary file.
    pub deletions: Option<u32>,
}

/// One commit of the recent history of HEAD.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitCommit {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub author: String,
    /// The committer date, in RFC 3339.
    pub date: String,
    /// The tags that point to the commit.
    pub tags: Vec<String>,
}

/// The number of commits in `GitDetails::recent_commits`.
pub const RECENT_COMMITS: usize = 15;
/// An untracked file larger than this is not read to count its lines.
const MAX_COUNTED_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFileDiff {
    pub path: String,
    pub diff: String,
    pub binary: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitDetails {
    pub branch: String,
    pub current_commit: String,
    pub ahead: usize,
    pub behind: usize,
    pub remote_url: Option<String>,
    pub owner: Option<String>,
    pub repo: Option<String>,
    pub files: Vec<GitFile>,
    /// The subject of the HEAD commit.
    pub head_subject: Option<String>,
    /// The upstream branch, for example `origin/main`. `None` without one.
    pub upstream: Option<String>,
    /// The newest commits of HEAD, newest first.
    pub recent_commits: Vec<GitCommit>,
}

pub fn get_git_details(repo_path: &str) -> Result<GitDetails, String> {
    // 1. Current Branch Name
    let branch = run_git(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_else(|_| "HEAD".to_string());

    // 2. Short SHA of the current commit
    let current_commit = run_git(repo_path, &["rev-parse", "--short", "HEAD"])
        .unwrap_or_else(|_| "unknown".to_string());

    // 3. Remote URL of 'origin' remote
    let remote_url = run_git(repo_path, &["remote", "get-url", "origin"])
        .ok()
        .map(|s| s.trim().to_string());

    // 4. Parse Owner and Repo from remote URL
    let (owner, repo) = remote_url
        .as_ref()
        .and_then(|url| parse_github_url(url))
        .unzip();

    // 5. Ahead and Behind tracking branch counts
    let mut ahead = 0;
    let mut behind = 0;
    if let Ok(ab_str) = run_git(
        repo_path,
        &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
    ) {
        let parts: Vec<&str> = ab_str.split_whitespace().collect();
        if parts.len() == 2 {
            ahead = parts[0].parse().unwrap_or(0);
            behind = parts[1].parse().unwrap_or(0);
        }
    }

    // 6. Modified Files and Statuses
    let mut files = Vec::new();
    if let Ok(status_out) = run_git_raw(
        repo_path,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    ) {
        for line in status_out.lines() {
            if line.len() < 4 {
                continue;
            }
            let xy = &line[0..2];
            let path_part = &line[3..];

            let x = xy.chars().next().unwrap_or(' ');
            let y = xy.chars().nth(1).unwrap_or(' ');

            let is_conflicted = matches!(
                (x, y),
                ('D', 'D')
                    | ('A', 'U')
                    | ('U', 'D')
                    | ('U', 'A')
                    | ('D', 'U')
                    | ('A', 'A')
                    | ('U', 'U')
            );

            if is_conflicted {
                files.push(GitFile {
                    path: path_part.to_string(),
                    status: "conflicted".to_string(),
                    diff_target: "conflicted".to_string(),
                    original_path: None,
                    additions: None,
                    deletions: None,
                });
            } else if x == '?' && y == '?' {
                files.push(GitFile {
                    path: path_part.to_string(),
                    status: "untracked".to_string(),
                    diff_target: "untracked".to_string(),
                    original_path: None,
                    additions: None,
                    deletions: None,
                });
            } else if x == 'R' || y == 'R' {
                let diff_target = if x == 'R' { "staged" } else { "unstaged" };
                let parts: Vec<&str> = path_part.split(" -> ").collect();
                if parts.len() == 2 {
                    files.push(GitFile {
                        path: parts[1].trim_matches('"').to_string(),
                        status: "renamed".to_string(),
                        diff_target: diff_target.to_string(),
                        original_path: Some(parts[0].trim_matches('"').to_string()),
                        additions: None,
                        deletions: None,
                    });
                } else {
                    files.push(GitFile {
                        path: path_part.trim_matches('"').to_string(),
                        status: "renamed".to_string(),
                        diff_target: diff_target.to_string(),
                        original_path: None,
                        additions: None,
                        deletions: None,
                    });
                }
            } else {
                if x != ' ' && x != '?' {
                    files.push(GitFile {
                        path: path_part.to_string(),
                        status: if x == 'D' { "deleted" } else { "staged" }.to_string(),
                        diff_target: "staged".to_string(),
                        original_path: None,
                        additions: None,
                        deletions: None,
                    });
                }
                if y != ' ' && y != '?' {
                    files.push(GitFile {
                        path: path_part.to_string(),
                        status: if y == 'D' { "deleted" } else { "unstaged" }.to_string(),
                        diff_target: "unstaged".to_string(),
                        original_path: None,
                        additions: None,
                        deletions: None,
                    });
                }
            }
        }
    }

    add_line_counts(repo_path, &mut files);

    let head_subject = run_git(repo_path, &["log", "-1", "--format=%s"])
        .ok()
        .filter(|subject| !subject.is_empty());
    let upstream = run_git(
        repo_path,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )
    .ok()
    .filter(|name| !name.is_empty());
    let recent_commits = recent_commits(repo_path, RECENT_COMMITS);

    Ok(GitDetails {
        branch,
        current_commit,
        ahead,
        behind,
        remote_url,
        owner,
        repo,
        files,
        head_subject,
        upstream,
        recent_commits,
    })
}

/// Adds the line counts of `git diff --numstat` to the staged and unstaged
/// files, and counts the lines of the untracked text files.
fn add_line_counts(repo_path: &str, files: &mut [GitFile]) {
    let unstaged = run_git_raw(repo_path, &["diff", "--numstat", "-M"])
        .map(|out| parse_numstat(&out))
        .unwrap_or_default();
    let staged = run_git_raw(repo_path, &["diff", "--cached", "--numstat", "-M"])
        .map(|out| parse_numstat(&out))
        .unwrap_or_default();
    for file in files.iter_mut() {
        // A file that git reports as changed but that numstat does not list
        // has no line change: only its mode or its line endings changed.
        let counts = match file.diff_target.as_str() {
            "staged" => Some(staged.get(&file.path).copied().unwrap_or(Some((0, 0)))),
            "unstaged" => Some(unstaged.get(&file.path).copied().unwrap_or(Some((0, 0)))),
            "untracked" => {
                count_lines(Path::new(repo_path), &file.path).map(|lines| Some((lines, 0)))
            }
            _ => None,
        };
        if let Some(Some((additions, deletions))) = counts {
            file.additions = Some(additions);
            file.deletions = Some(deletions);
        }
    }
}

/// The counts of `git diff --numstat`, by the new path of each file. The
/// value is `None` for a binary file (`-` in both columns).
pub fn parse_numstat(output: &str) -> std::collections::HashMap<String, Option<(u32, u32)>> {
    let mut counts = std::collections::HashMap::new();
    for line in output.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let value = match (added.parse::<u32>(), removed.parse::<u32>()) {
            (Ok(added), Ok(removed)) => Some((added, removed)),
            _ => None,
        };
        counts.insert(renamed_target(path), value);
    }
    counts
}

/// The new path of a numstat rename: `a => b` or `dir/{a => b}/file`.
fn renamed_target(path: &str) -> String {
    let path = path.trim_matches('"');
    if let (Some(open), Some(close)) = (path.find('{'), path.find('}')) {
        if open < close {
            if let Some((_, new)) = path[open + 1..close].split_once(" => ") {
                let joined = format!("{}{}{}", &path[..open], new, &path[close + 1..]);
                return joined.replace("//", "/");
            }
        }
    }
    match path.split_once(" => ") {
        Some((_, new)) => new.to_string(),
        None => path.to_string(),
    }
}

/// The lines of an untracked text file. `None` for a binary or a large file.
fn count_lines(repo_path: &Path, relative: &str) -> Option<u32> {
    let path = repo_path.join(relative.trim_matches('"'));
    let metadata = std::fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_COUNTED_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    if bytes.iter().take(8000).any(|byte| *byte == 0) {
        return None;
    }
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count();
    let last = usize::from(!bytes.is_empty() && !bytes.ends_with(b"\n"));
    u32::try_from(newlines + last).ok()
}

/// The newest commits of HEAD with their tags.
fn recent_commits(repo_path: &str, count: usize) -> Vec<GitCommit> {
    let limit = format!("-n{count}");
    let Ok(output) = run_git_raw(
        repo_path,
        &[
            "log",
            &limit,
            "--format=%H%x1f%h%x1f%s%x1f%an%x1f%cI%x1f%D%x1e",
        ],
    ) else {
        return Vec::new();
    };
    parse_log(&output)
}

/// Parses the records of `recent_commits`: fields split by 0x1f, records by 0x1e.
pub fn parse_log(output: &str) -> Vec<GitCommit> {
    output
        .split('\u{1e}')
        .filter_map(|record| {
            let record = record.trim_matches(['\n', '\r']);
            if record.is_empty() {
                return None;
            }
            let fields: Vec<&str> = record.split('\u{1f}').collect();
            if fields.len() < 6 {
                return None;
            }
            let tags = fields[5]
                .split(',')
                .filter_map(|reference| reference.trim().strip_prefix("tag: "))
                .map(str::to_string)
                .collect();
            Some(GitCommit {
                hash: fields[0].to_string(),
                short_hash: fields[1].to_string(),
                subject: fields[2].to_string(),
                author: fields[3].to_string(),
                date: fields[4].to_string(),
                tags,
            })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitWorktree {
    /// Directory basename, the stable handle the frontend refers to.
    pub name: String,
    pub path: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub prunable: bool,
    pub locked: bool,
    /// Absent for prunable worktrees whose directory no longer exists.
    pub details: Option<GitDetails>,
}

/// Linked worktrees registered with this repository (agent workspaces live
/// here even when their directories sit outside the workspace root). The
/// main worktree is excluded — the existing panels already cover it.
pub fn get_git_worktrees(repo_path: &str) -> Result<Vec<GitWorktree>, String> {
    let output = run_git_raw(repo_path, &["worktree", "list", "--porcelain"])?;
    let main_path = run_git(repo_path, &["rev-parse", "--show-toplevel"]).ok();

    let mut worktrees = Vec::new();
    for block in output
        .split("\n\n")
        .filter(|block| !block.trim().is_empty())
    {
        let mut path = None;
        let mut head = None;
        let mut branch = None;
        let mut prunable = false;
        let mut locked = false;
        let mut bare = false;
        for line in block.lines() {
            if let Some(value) = line.strip_prefix("worktree ") {
                path = Some(value.trim().to_string());
            } else if let Some(value) = line.strip_prefix("HEAD ") {
                head = Some(value.trim().chars().take(7).collect::<String>());
            } else if let Some(value) = line.strip_prefix("branch ") {
                branch = Some(
                    value
                        .trim()
                        .strip_prefix("refs/heads/")
                        .unwrap_or(value.trim())
                        .to_string(),
                );
            } else if line.starts_with("prunable") {
                prunable = true;
            } else if line.starts_with("locked") {
                locked = true;
            } else if line.starts_with("bare") {
                bare = true;
            }
        }
        let Some(path) = path else { continue };
        if bare {
            continue;
        }
        let is_main = main_path
            .as_deref()
            .is_some_and(|main| clean_path(Path::new(main)) == clean_path(Path::new(&path)));
        if is_main {
            continue;
        }
        let details = if prunable {
            None
        } else {
            get_git_details(&path).ok()
        };
        let name = Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        worktrees.push(GitWorktree {
            name,
            path,
            branch,
            head,
            prunable,
            locked,
            details,
        });
    }
    Ok(worktrees)
}

/// Resolves a frontend-supplied worktree name against the worktrees git
/// itself reports, so the client can never reach an arbitrary path.
pub fn resolve_worktree_path(repo_path: &str, worktree_name: &str) -> Result<String, String> {
    get_git_worktrees(repo_path)?
        .into_iter()
        .find(|worktree| worktree.name == worktree_name && !worktree.prunable)
        .map(|worktree| worktree.path)
        .ok_or_else(|| "Unknown git worktree".to_string())
}

const MAX_DIFF_BYTES: usize = 512 * 1024;

pub fn get_git_file_diff(
    repo_path: &Path,
    path: &str,
    diff_target: &str,
) -> Result<GitFileDiff, String> {
    validate_git_path(path)?;

    let output = match diff_target {
        "staged" => run_diff(
            repo_path,
            &[
                "diff",
                "--cached",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--",
                path,
            ],
            false,
        )?,
        "unstaged" | "conflicted" => run_diff(
            repo_path,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--",
                path,
            ],
            false,
        )?,
        "untracked" => {
            let canonical_root = clean_path(
                &repo_path
                    .canonicalize()
                    .map_err(|_| "Repository is unavailable".to_string())?,
            );
            let candidate = canonical_root.join(path);
            let canonical_file = clean_path(
                &candidate
                    .canonicalize()
                    .map_err(|_| "Untracked file no longer exists".to_string())?,
            );
            if !canonical_file.starts_with(&canonical_root) || !canonical_file.is_file() {
                return Err("Untracked file is outside the repository".to_string());
            }
            let display_path = format!("./{}", path.replace('\\', "/"));
            run_diff(
                &canonical_root,
                &[
                    "diff",
                    "--no-index",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--no-color",
                    "--",
                    null_device(),
                    &display_path,
                ],
                true,
            )?
        }
        _ => return Err("Unsupported Git diff target".to_string()),
    };

    let binary = output.lines().any(|line| line.starts_with("Binary files "));
    let (diff, truncated) = truncate_diff(output);
    Ok(GitFileDiff {
        path: path.to_string(),
        diff,
        binary,
        truncated,
    })
}

fn validate_git_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.chars().any(char::is_control)
        || path.starts_with(['/', '\\'])
        || path.as_bytes().get(1) == Some(&b':')
        || path.split(['/', '\\']).any(|segment| segment == "..")
    {
        return Err("Invalid repository-relative path".to_string());
    }

    let candidate = Path::new(path);
    if candidate.is_absolute()
        || candidate.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("Invalid repository-relative path".to_string());
    }
    Ok(())
}

fn run_diff(repo_path: &Path, args: &[&str], accept_difference: bool) -> Result<String, String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(repo_path).args(args);
    hide_console(&mut command);
    let output = command.output().map_err(|error| error.to_string())?;
    let code = output.status.code();
    if output.status.success() || (accept_difference && code == Some(1)) {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if detail.is_empty() {
            "Git could not produce a diff for this file".to_string()
        } else {
            detail
        })
    }
}

#[cfg(windows)]
fn null_device() -> &'static str {
    "NUL"
}

#[cfg(not(windows))]
fn null_device() -> &'static str {
    "/dev/null"
}

fn truncate_diff(mut diff: String) -> (String, bool) {
    if diff.len() <= MAX_DIFF_BYTES {
        return (diff, false);
    }
    let mut end = MAX_DIFF_BYTES;
    while !diff.is_char_boundary(end) {
        end -= 1;
    }
    diff.truncate(end);
    (diff, true)
}

fn parse_github_url(url: &str) -> Option<(String, String)> {
    let trimmed = url.trim().trim_end_matches(".git");
    if trimmed.contains("github.com") {
        if let Some(parts) = trimmed.split("github.com").nth(1) {
            let clean_parts = parts.trim_start_matches(['/', ':']);
            let mut split = clean_parts.split('/');
            let owner = split.next()?.to_string();
            let repo = split.next()?.to_string();
            return Some((owner, repo));
        }
    }
    None
}

fn run_git(repo_path: &str, args: &[&str]) -> Result<String, String> {
    run_git_raw(repo_path, args).map(|output| output.trim().to_string())
}

pub(crate) fn run_git_raw(repo_path: &str, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    command.args(["-C", repo_path]);
    command.args(args);
    hide_console(&mut command);
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn git(repo: &Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn numstat_gives_the_counts_by_the_new_path() {
        let counts = parse_numstat(
            "3\t1\tsrc/a.rs\n-\t-\timg/logo.png\n2\t0\tsrc/{old => new}/b.rs\n0\t4\told.txt => new.txt\n",
        );
        assert_eq!(counts.get("src/a.rs"), Some(&Some((3, 1))));
        assert_eq!(counts.get("img/logo.png"), Some(&None));
        assert_eq!(counts.get("src/new/b.rs"), Some(&Some((2, 0))));
        assert_eq!(counts.get("new.txt"), Some(&Some((0, 4))));
    }

    #[test]
    fn the_log_records_give_the_commits_and_their_tags() {
        let output = "aaaa\u{1f}aa\u{1f}feat: one\u{1f}Ada\u{1f}2026-11-09T10:00:00+01:00\u{1f}HEAD -> main, tag: v1.0.0, tag: rc1, origin/main\u{1e}\nbbbb\u{1f}bb\u{1f}fix: two\u{1f}Bob\u{1f}2026-11-08T09:00:00+01:00\u{1f}\u{1e}\n";
        let commits = parse_log(output);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].tags, vec!["v1.0.0", "rc1"]);
        assert_eq!(commits[0].subject, "feat: one");
        assert!(commits[1].tags.is_empty());
    }

    #[test]
    fn details_have_the_subject_the_commits_and_the_line_counts() {
        let repo = repository();
        fs::write(repo.path().join("tracked.txt"), "after\nmore\n").unwrap();
        fs::write(repo.path().join("new.txt"), "one\ntwo\nthree").unwrap();
        git(repo.path(), &["tag", "v0.1.0"]);

        let details = get_git_details(repo.path().to_str().unwrap()).unwrap();

        assert_eq!(details.head_subject.as_deref(), Some("baseline"));
        assert_eq!(details.upstream, None);
        assert_eq!(details.recent_commits.len(), 1);
        assert_eq!(details.recent_commits[0].tags, vec!["v0.1.0"]);
        let tracked = details
            .files
            .iter()
            .find(|f| f.path == "tracked.txt")
            .unwrap();
        assert_eq!((tracked.additions, tracked.deletions), (Some(2), Some(1)));
        assert!(details.files.iter().all(|f| f.additions.is_some()));
        let new = details.files.iter().find(|f| f.path == "new.txt").unwrap();
        assert_eq!((new.additions, new.deletions), (Some(3), Some(0)));
    }

    fn repository() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        git(dir.path(), &["init"]);
        git(dir.path(), &["config", "user.email", "tests@example.com"]);
        git(dir.path(), &["config", "user.name", "LMBrain tests"]);
        fs::write(dir.path().join("tracked.txt"), "before\n").unwrap();
        git(dir.path(), &["add", "tracked.txt"]);
        git(dir.path(), &["commit", "-m", "baseline"]);
        dir
    }

    #[test]
    fn linked_worktrees_are_enumerated_with_changes_and_prunable_state() {
        let dir = repository();
        let repo = dir.path().to_string_lossy().into_owned();
        assert!(get_git_worktrees(&repo).unwrap().is_empty());

        let holder = tempdir().unwrap();
        let wt_path = holder.path().join("agent-fix-97");
        git(
            dir.path(),
            &[
                "worktree",
                "add",
                "-b",
                "agent/fix-97",
                &wt_path.to_string_lossy(),
            ],
        );
        fs::write(wt_path.join("tracked.txt"), "worktree change\n").unwrap();

        let worktrees = get_git_worktrees(&repo).unwrap();
        assert_eq!(worktrees.len(), 1);
        let worktree = &worktrees[0];
        assert_eq!(worktree.name, "agent-fix-97");
        assert_eq!(worktree.branch.as_deref(), Some("agent/fix-97"));
        assert!(!worktree.prunable);
        let details = worktree.details.as_ref().unwrap();
        assert_eq!(details.branch, "agent/fix-97");
        assert_eq!(details.files.len(), 1);
        assert_eq!(details.files[0].path, "tracked.txt");

        // Names resolve only through git's own registry.
        assert!(resolve_worktree_path(&repo, "agent-fix-97").is_ok());
        assert!(resolve_worktree_path(&repo, "..").is_err());
        assert!(resolve_worktree_path(&repo, "nonexistent").is_err());

        // Diffs work against the resolved worktree path.
        let resolved = resolve_worktree_path(&repo, "agent-fix-97").unwrap();
        let diff = get_git_file_diff(Path::new(&resolved), "tracked.txt", "unstaged").unwrap();
        assert!(diff.diff.contains("+worktree change"));

        // A deleted-but-unpruned worktree is reported prunable, not an error.
        fs::remove_dir_all(&wt_path).unwrap();
        let worktrees = get_git_worktrees(&repo).unwrap();
        assert_eq!(worktrees.len(), 1);
        assert!(worktrees[0].prunable);
        assert!(worktrees[0].details.is_none());
        assert!(resolve_worktree_path(&repo, "agent-fix-97").is_err());
    }

    #[test]
    fn rejects_paths_and_unknown_targets_that_could_escape_git_scope() {
        let dir = repository();
        for path in [
            "",
            "../outside",
            r"..\outside",
            "/absolute",
            "C:\\absolute",
            "bad\npath",
        ] {
            assert!(get_git_file_diff(dir.path(), path, "unstaged").is_err());
        }
        assert!(get_git_file_diff(dir.path(), "tracked.txt", "mystery").is_err());
    }

    #[test]
    fn returns_staged_and_unstaged_diffs_from_the_correct_git_area() {
        let dir = repository();
        fs::write(dir.path().join("tracked.txt"), "staged\n").unwrap();
        git(dir.path(), &["add", "tracked.txt"]);
        fs::write(dir.path().join("tracked.txt"), "unstaged\n").unwrap();

        let staged = get_git_file_diff(dir.path(), "tracked.txt", "staged").unwrap();
        assert!(staged.diff.contains("+staged"));
        assert!(!staged.diff.contains("+unstaged"));

        let unstaged = get_git_file_diff(dir.path(), "tracked.txt", "unstaged").unwrap();
        assert!(unstaged.diff.contains("+unstaged"));
        assert!(unstaged.diff.contains("-staged"));
    }

    #[test]
    fn renders_untracked_files_as_additions() {
        let dir = repository();
        fs::write(dir.path().join("new file.txt"), "first\nsecond\n").unwrap();

        let diff = get_git_file_diff(dir.path(), "new file.txt", "untracked").unwrap();
        assert!(diff.diff.contains("+first"));
        assert!(diff.diff.contains("+second"));
        assert!(!diff.binary);
        assert!(!diff.truncated);
    }

    #[test]
    fn classifies_renames_and_deletions_with_the_correct_diff_target() {
        let dir = repository();
        git(dir.path(), &["mv", "tracked.txt", "renamed.txt"]);
        let renamed = get_git_details(&dir.path().to_string_lossy())
            .unwrap()
            .files
            .into_iter()
            .find(|file| file.path == "renamed.txt")
            .unwrap();
        assert_eq!(renamed.status, "renamed");
        assert_eq!(renamed.diff_target, "staged");

        git(dir.path(), &["reset", "--hard", "HEAD"]);
        fs::remove_file(dir.path().join("tracked.txt")).unwrap();
        let worktree_deleted = get_git_details(&dir.path().to_string_lossy())
            .unwrap()
            .files
            .into_iter()
            .find(|file| file.path == "tracked.txt")
            .unwrap();
        assert_eq!(worktree_deleted.status, "deleted");
        assert_eq!(worktree_deleted.diff_target, "unstaged");

        git(dir.path(), &["add", "-u"]);
        let staged_deleted = get_git_details(&dir.path().to_string_lossy())
            .unwrap()
            .files
            .into_iter()
            .find(|file| file.path == "tracked.txt")
            .unwrap();
        assert_eq!(staged_deleted.status, "deleted");
        assert_eq!(staged_deleted.diff_target, "staged");
    }

    #[test]
    fn conflicted_target_reads_the_worktree_diff() {
        let dir = repository();
        fs::write(dir.path().join("tracked.txt"), "changed\n").unwrap();
        let diff = get_git_file_diff(dir.path(), "tracked.txt", "conflicted").unwrap();
        assert!(diff.diff.contains("+changed"));
    }

    #[test]
    fn truncation_preserves_utf8_boundaries() {
        let source = "é".repeat(MAX_DIFF_BYTES);
        let (diff, truncated) = truncate_diff(source);
        assert!(truncated);
        assert!(diff.len() <= MAX_DIFF_BYTES);
        assert!(diff.is_char_boundary(diff.len()));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_an_untracked_symlink_that_escapes_the_repository() {
        use std::os::unix::fs::symlink;

        let dir = repository();
        let outside = tempdir().unwrap();
        fs::write(outside.path().join("secret.txt"), "outside\n").unwrap();
        symlink(
            outside.path().join("secret.txt"),
            dir.path().join("escape.txt"),
        )
        .unwrap();

        let error = get_git_file_diff(dir.path(), "escape.txt", "untracked").unwrap_err();
        assert!(error.contains("outside the repository"));
    }
}
