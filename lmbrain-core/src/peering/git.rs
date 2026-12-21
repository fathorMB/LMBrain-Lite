//! A small `git` runner for peering. Git never asks for input: a fetch that
//! needs credentials fails, and the caller reports it.

use std::{
    path::Path,
    process::{Command, Stdio},
};

fn command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(["-c", "core.quotepath=off"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window when the app starts git.
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Run git. Returns the standard output, or the standard error on a failure.
pub fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = command(root)
        .args(args)
        .output()
        .map_err(|error| format!("git does not start: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if error.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            error
        })
    }
}

/// Run git and give the trimmed output, or `None` on a failure.
pub fn text(root: &Path, args: &[&str]) -> Option<String> {
    run(root, args)
        .ok()
        .map(|out| out.trim().to_string())
        .filter(|out| !out.is_empty())
}

pub fn head(root: &Path) -> Option<String> {
    text(root, &["rev-parse", "--verify", "--quiet", "HEAD"])
}

pub fn branch(root: &Path) -> Option<String> {
    text(root, &["rev-parse", "--abbrev-ref", "HEAD"]).filter(|name| name != "HEAD")
}

/// The upstream of the current branch, for example `origin/main`. Without an
/// upstream, `origin/<branch>` when it exists.
pub fn upstream(root: &Path) -> Option<String> {
    if let Some(upstream) = text(
        root,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    ) {
        return Some(upstream);
    }
    let branch = branch(root)?;
    let candidate = format!("origin/{branch}");
    text(root, &["rev-parse", "--verify", "--quiet", &candidate]).map(|_| candidate)
}

/// The paths with changes in the working tree, relative to the root, at most
/// `limit` paths.
pub fn dirty_paths(root: &Path, limit: usize) -> Vec<String> {
    let Ok(output) = run(
        root,
        &["status", "--porcelain=v1", "--untracked-files=normal"],
    ) else {
        return Vec::new();
    };
    output
        .lines()
        .filter_map(|line| {
            let path = line.get(3..)?.trim();
            // A rename gives `old -> new`: keep the new path.
            let path = path.rsplit(" -> ").next().unwrap_or(path);
            let path = path.trim_matches('"').replace('\\', "/");
            (!path.is_empty() && !path.starts_with(".lmbrain-lite/runtime/")).then_some(path)
        })
        .take(limit)
        .collect()
}

/// `(ahead, behind)` of `HEAD` against `upstream`.
pub fn ahead_behind(root: &Path, upstream: &str) -> Option<(u32, u32)> {
    let range = format!("HEAD...{upstream}");
    let out = text(root, &["rev-list", "--left-right", "--count", &range])?;
    let mut parts = out.split_whitespace();
    let ahead = parts.next()?.parse().ok()?;
    let behind = parts.next()?.parse().ok()?;
    Some((ahead, behind))
}

/// True when `commit` is an ancestor of `HEAD` (the checkout has it).
pub fn has_commit(root: &Path, commit: &str) -> bool {
    command(root)
        .args(["merge-base", "--is-ancestor", commit, "HEAD"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// The merge driver that keeps the local `ROADMAP.md` at a merge (#93). The
/// kit `.gitattributes` names it; git reads the driver from `.git/config`.
pub const ROADMAP_MERGE_DRIVER: &str = "lmbrain-roadmap";

/// Write the roadmap merge driver to the local git configuration when it is
/// missing. Returns `Ok(true)` when it wrote the driver. A workspace that is
/// not a repository gives `Ok(false)`.
pub fn ensure_roadmap_merge_driver(root: &Path) -> Result<bool, String> {
    if text(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") {
        return Ok(false);
    }
    let key = format!("merge.{ROADMAP_MERGE_DRIVER}.driver");
    if text(root, &["config", "--local", "--get", &key]).is_some() {
        return Ok(false);
    }
    run(
        root,
        &[
            "config",
            "--local",
            &format!("merge.{ROADMAP_MERGE_DRIVER}.name"),
            "LMBrain Lite: keep the local generated ROADMAP.md",
        ],
    )?;
    run(root, &["config", "--local", &key, "true"])?;
    Ok(true)
}
