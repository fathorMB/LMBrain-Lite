//! The facts that come from `git`: the file list, the commits per file, the
//! change coupling, and the tree at a past commit. Only the `git` executable
//! is used. A workspace that is not a repository gives no git section.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use super::CodePair;

/// A pair is kept when its two files changed together at least this number
/// of times.
const MIN_SHARED_COMMITS: u32 = 3;
const MAX_PAIRS: usize = 150;

fn command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(["-c", "core.quotepath=off"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window when the app starts git.
        command.creation_flags(0x0800_0000);
    }
    command
}

fn run(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let output = command(root).args(args).output().ok()?;
    output.status.success().then_some(output.stdout)
}

fn run_text(root: &Path, args: &[&str]) -> Option<String> {
    run(root, args).map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
}

pub fn is_repository(root: &Path) -> bool {
    run_text(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() == Some("true")
}

/// The full hash of `HEAD`. `None` when there is no commit.
pub fn head(root: &Path) -> Option<String> {
    run_text(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).filter(|hash| !hash.is_empty())
}

/// The name of the current branch. `None` for a detached `HEAD`.
pub fn current_branch(root: &Path) -> Option<String> {
    run_text(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .filter(|name| !name.is_empty() && name != "HEAD")
}

/// The full hash of a commit that `revision` names, if it exists.
pub fn resolve_commit(root: &Path, revision: &str) -> Option<String> {
    run_text(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{revision}^{{commit}}"),
        ],
    )
    .filter(|hash| !hash.is_empty())
}

/// The committer date of a commit, as an ISO 8601 text.
pub fn commit_date(root: &Path, revision: &str) -> Option<String> {
    run_text(root, &["show", "-s", "--format=%cI", revision]).filter(|date| !date.is_empty())
}

/// The version of the `git` executable, for example `2.47.1.windows.1`.
/// `None` when git does not run.
pub fn version() -> Option<String> {
    let output = Command::new("git")
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim()
        .strip_prefix("git version ")
        .map(str::to_string)
        .or_else(|| Some(text.trim().to_string()))
        .filter(|version| !version.is_empty())
}

/// The files that `git status` reports as changed or untracked, relative to
/// `root`. `None` when the folder is not a repository.
pub fn changed_files(root: &Path) -> Option<Vec<String>> {
    let output = run(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let text = String::from_utf8_lossy(&output);
    let mut files = Vec::new();
    let mut entries = text.split('\0');
    while let Some(entry) = entries.next() {
        if entry.len() < 4 {
            continue;
        }
        let status = &entry[..2];
        files.push(entry[3..].to_string());
        // A rename or a copy gives the old path as the next entry.
        if status.contains('R') || status.contains('C') {
            entries.next();
        }
    }
    Some(files)
}

/// The files of the working tree that git tracks or does not ignore,
/// relative to `root`, with `/` separators.
pub fn working_files(root: &Path) -> Option<Vec<String>> {
    let output = run(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for raw in output.split(|byte| *byte == 0) {
        let path = String::from_utf8_lossy(raw).to_string();
        if !path.is_empty() && seen.insert(path.clone()) {
            files.push(path);
        }
    }
    files.sort();
    Some(files)
}

/// What the log says about one file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileHistory {
    pub commits: u32,
    pub first_commit: String,
    pub last_commit: String,
}

/// What the log says about the workspace.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    pub commits: u32,
    /// Commits that the coupling ignores because they change too many files.
    pub ignored_commits: u32,
    pub files: HashMap<String, FileHistory>,
    pub pairs: Vec<CodePair>,
}

/// One commit of the log: its date and the files that it changed.
pub type LogCommit = (String, Vec<String>);

/// Parse the output of `git log --format=%x01%H%x09%cI --name-only`. The
/// commits come newest first.
pub fn parse_log(text: &str) -> Vec<LogCommit> {
    let mut commits: Vec<LogCommit> = Vec::new();
    for line in text.lines() {
        if let Some(header) = line.strip_prefix('\u{1}') {
            let date = header.split('\t').nth(1).unwrap_or_default().to_string();
            commits.push((date, Vec::new()));
        } else if !line.trim().is_empty() {
            if let Some((_, files)) = commits.last_mut() {
                let path = line.trim().trim_matches('"').replace('\\', "/");
                if !files.contains(&path) {
                    files.push(path);
                }
            }
        }
    }
    commits
}

/// Compute the commits per file and the change coupling. Only the files that
/// `tracked` accepts enter the coupling. The strength of a pair is the number
/// of shared commits divided by the smaller of the two commit counts.
pub fn summarize(
    commits: &[LogCommit],
    max_commit_files: usize,
    tracked: &dyn Fn(&str) -> bool,
) -> History {
    let mut history = History {
        commits: commits.len() as u32,
        ..History::default()
    };
    let mut shared: BTreeMap<(String, String), u32> = BTreeMap::new();
    for (date, files) in commits {
        for path in files {
            let entry = history.files.entry(path.clone()).or_default();
            entry.commits += 1;
            if entry.last_commit.is_empty() {
                entry.last_commit = date.clone();
            }
            // The log is newest first: the last date that is seen is the
            // oldest one.
            entry.first_commit = date.clone();
        }
        let mut coupled: Vec<&String> = files.iter().filter(|path| tracked(path)).collect();
        if files.len() > max_commit_files {
            history.ignored_commits += 1;
            continue;
        }
        coupled.sort();
        for (index, a) in coupled.iter().enumerate() {
            for b in &coupled[index + 1..] {
                *shared.entry(((*a).clone(), (*b).clone())).or_default() += 1;
            }
        }
    }
    let mut pairs: Vec<CodePair> = shared
        .into_iter()
        .filter(|(_, count)| *count >= MIN_SHARED_COMMITS)
        .map(|((a, b), count)| {
            let churn = history.files[&a]
                .commits
                .min(history.files[&b].commits)
                .max(1);
            CodePair {
                strength: (f64::from(count) / f64::from(churn) * 1000.0).round() / 1000.0,
                a,
                b,
                shared: count,
            }
        })
        .collect();
    pairs.sort_by(|x, y| {
        y.strength
            .total_cmp(&x.strength)
            .then(y.shared.cmp(&x.shared))
            .then_with(|| (&x.a, &x.b).cmp(&(&y.a, &y.b)))
    });
    pairs.truncate(MAX_PAIRS);
    history.pairs = pairs;
    history
}

/// Read the log of the workspace. Paths are relative to `root`.
pub fn history(
    root: &Path,
    max_commit_files: usize,
    tracked: &dyn Fn(&str) -> bool,
) -> Option<History> {
    let output = run(
        root,
        &["log", "--relative", "--format=%x01%H%x09%cI", "--name-only"],
    )?;
    let commits = parse_log(&String::from_utf8_lossy(&output));
    Some(summarize(&commits, max_commit_files, tracked))
}

/// The files of a past commit with their content. Only the paths that
/// `wanted` accepts are read.
pub fn files_at(
    root: &Path,
    revision: &str,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let listing = run(root, &["ls-tree", "-r", "-z", revision])
        .ok_or_else(|| format!("git cannot list the tree of {revision}"))?;
    let mut entries: Vec<(String, String)> = Vec::new();
    for raw in listing.split(|byte| *byte == 0) {
        let line = String::from_utf8_lossy(raw);
        let Some((meta, path)) = line.split_once('\t') else {
            continue;
        };
        let mut fields = meta.split_whitespace();
        let (_mode, kind, hash) = (fields.next(), fields.next(), fields.next());
        if kind == Some("blob") && wanted(path) {
            if let Some(hash) = hash {
                entries.push((path.to_string(), hash.to_string()));
            }
        }
    }
    if entries.is_empty() {
        return Ok(Vec::new());
    }

    let mut child = command(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start git: {error}"))?;
    let mut stdin = child.stdin.take().ok_or("git has no input")?;
    let request: String = entries
        .iter()
        .map(|(_, hash)| format!("{hash}\n"))
        .collect();
    // A thread writes the request: git answers while it reads, and the two
    // pipes would stop each other.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(request.as_bytes());
    });
    let output = child
        .wait_with_output()
        .map_err(|error| format!("git cat-file failed: {error}"))?;
    let _ = writer.join();

    let data = output.stdout;
    let mut files = Vec::with_capacity(entries.len());
    let mut offset = 0;
    for (path, _) in entries {
        let Some(line_end) = data[offset..].iter().position(|byte| *byte == b'\n') else {
            break;
        };
        let header = String::from_utf8_lossy(&data[offset..offset + line_end]).to_string();
        offset += line_end + 1;
        let mut fields = header.split(' ');
        let (_hash, kind, size) = (fields.next(), fields.next(), fields.next());
        if kind != Some("blob") {
            // `<hash> missing` has no content after it.
            continue;
        }
        let size: usize = size.and_then(|size| size.parse().ok()).unwrap_or(0);
        if offset + size > data.len() {
            break;
        }
        files.push((path, data[offset..offset + size].to_vec()));
        offset += size + 1;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(commits: &[(&str, &[&str])]) -> Vec<LogCommit> {
        commits
            .iter()
            .map(|(date, files)| {
                (
                    (*date).to_string(),
                    files.iter().map(|file| (*file).to_string()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_log_is_parsed_into_commits_with_their_files() {
        let text = "\u{1}aaa\t2026-03-02T10:00:00+01:00\n\nsrc/a.rs\nsrc/b.rs\n\u{1}bbb\t2026-03-01T10:00:00+01:00\n\u{1}ccc\t2026-02-01T10:00:00+01:00\n\nsrc/a.rs\n";
        let commits = parse_log(text);
        assert_eq!(commits.len(), 3);
        assert_eq!(
            commits[0],
            (
                "2026-03-02T10:00:00+01:00".into(),
                vec!["src/a.rs".into(), "src/b.rs".into()]
            )
        );
        assert!(commits[1].1.is_empty());
        assert_eq!(commits[2].1, ["src/a.rs"]);
    }

    #[test]
    fn the_coupling_is_shared_commits_divided_by_the_smaller_churn() {
        // Newest first. `a` and `b` change together 3 times; `a` changes 5
        // times and `b` 4 times.
        let commits = log(&[
            ("2026-05", &["a", "b"]),
            ("2026-04", &["a", "b", "c"]),
            ("2026-03", &["a", "b"]),
            ("2026-02", &["a"]),
            ("2026-01", &["a", "c"]),
            ("2025-12", &["b"]),
        ]);
        let history = summarize(&commits, 30, &|_| true);
        assert_eq!(history.commits, 6);
        assert_eq!(history.files["a"].commits, 5);
        assert_eq!(history.files["a"].first_commit, "2026-01");
        assert_eq!(history.files["a"].last_commit, "2026-05");
        assert_eq!(history.files["b"].first_commit, "2025-12");
        // `a`/`c` share 2 commits only, which is below the minimum.
        assert_eq!(history.pairs.len(), 1);
        let pair = &history.pairs[0];
        assert_eq!(
            (pair.a.as_str(), pair.b.as_str(), pair.shared),
            ("a", "b", 3)
        );
        assert_eq!(pair.strength, 0.75);
    }

    #[test]
    fn a_large_commit_is_ignored_for_the_coupling_but_not_for_the_churn() {
        let commits = log(&[
            ("4", &["a", "b", "c", "d"]),
            ("3", &["a", "b"]),
            ("2", &["a", "b"]),
            ("1", &["a", "b"]),
        ]);
        let history = summarize(&commits, 3, &|_| true);
        assert_eq!(history.ignored_commits, 1);
        assert_eq!(history.files["a"].commits, 4);
        assert_eq!(history.pairs.len(), 1);
        assert_eq!(history.pairs[0].shared, 3);
        assert_eq!(history.pairs[0].strength, 0.75);

        let all = summarize(&commits, 30, &|_| true);
        assert_eq!(all.ignored_commits, 0);
        assert_eq!(all.pairs[0].shared, 4);
        assert_eq!(all.pairs[0].strength, 1.0);
    }

    #[test]
    fn a_file_that_is_not_tracked_does_not_enter_a_pair() {
        let commits = log(&[
            ("3", &["a", "b", "x"]),
            ("2", &["a", "b", "x"]),
            ("1", &["a", "b", "x"]),
        ]);
        let history = summarize(&commits, 30, &|path| path != "x");
        assert_eq!(history.pairs.len(), 1);
        assert_eq!(history.files["x"].commits, 3);
    }
}
