//! Code analysis snapshots.
//!
//! The sidecar computes a snapshot of the codebase and the kit keeps it in
//! `.lmbrain-lite/codebase/`:
//!
//! - `areas.json`: the area map and the category rules. The lead keeps it.
//! - `current.json`: the last snapshot.
//! - `snapshots/<M-xx>.json`: one snapshot for each completed milestone.
//! - `notes/<M-xx>.md`, `notes/current.md`: the notes of the lead.
//! - `metrics.json`: the custom metrics of the project.
//!
//! The lines come from `tokei`, the history from `git`, and the quality
//! section from the tokensave index when the workspace has one.

pub mod areas;
pub mod deps;
pub mod git;
pub mod lines;
pub mod quality;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use chrono::{Local, SecondsFormat};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::diagnostics::{diagnostic, Diagnostic, DiagnosticFixability, DiagnosticSeverity};
use crate::frontmatter::atomic_write;
use crate::lite::{append_log_line, ensure_kit, log_read, read_roadmap, LiteError};
use crate::mutation_lock::WorkspaceLock;
use crate::path::PathGuard;

pub use areas::{
    load_areas, CodeAreaDef, CodeAreasConfig, CodeCategoryPatterns, CodeTestCounter, AREAS_PATH,
    UNMAPPED_AREA,
};
use areas::{Category, Classifier};

pub const SCHEMA_VERSION: u32 = 1;
pub const CODEBASE_DIR: &str = ".lmbrain-lite/codebase";
pub const CURRENT_SNAPSHOT_PATH: &str = ".lmbrain-lite/codebase/current.json";
pub const SNAPSHOTS_DIR: &str = ".lmbrain-lite/codebase/snapshots";
pub const NOTES_DIR: &str = ".lmbrain-lite/codebase/notes";
pub const METRICS_PATH: &str = ".lmbrain-lite/codebase/metrics.json";

/// A snapshot with all its sections.
pub const DETAIL_FULL: &str = "full";
/// A snapshot of a past commit: lines, tests and areas only.
pub const DETAIL_LINES: &str = "lines";

const LOG_KIND: &str = "code-snapshot";
const MAX_UNMAPPED_IN_OUTCOME: usize = 50;
const MAX_NOTE_STEPS: usize = 12;
pub const NOTE_CHAPTERS: &[&str] = &["map", "growth", "risk", "structure", "coupling"];
pub const NOTE_LENSES: &[&str] = &["area", "language", "complexity", "churn", "tests"];

// ─── Types ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeTotals {
    /// Code lines of the production files, without their inline tests.
    pub prod_code: u32,
    /// Code lines of the test files and of the inline tests.
    pub test_code: u32,
    /// Comment lines of the production and test files.
    pub comment_lines: u32,
    pub blank_lines: u32,
    pub spike_code: u32,
    pub tooling_code: u32,
    /// Lines of the documents, without the blank lines.
    pub docs_lines: u32,
    /// The production and test files.
    pub source_files: u32,
    pub tests: u32,
    /// Lines of the data files, without the blank lines. `None` in a snapshot
    /// from before 1.4.1: it counted these files as code (#112).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub data_lines: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeLanguageRow {
    pub language: String,
    /// `prod`, `test`, `spike`, `tooling`, `docs` or `data`.
    pub category: String,
    pub files: u32,
    pub code: u32,
    pub comments: u32,
    pub blanks: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeLanguageShare {
    pub language: String,
    pub code: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeAreaRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub files: u32,
    pub code: u32,
    pub test_code: u32,
    pub tests: u32,
    pub languages: Vec<CodeLanguageShare>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeFunction {
    pub name: String,
    pub file: String,
    pub line: u32,
    pub lines: u32,
    pub cognitive: u32,
    pub cyclomatic: u32,
    pub maintainability: f64,
}

/// One production or test file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeFile {
    pub path: String,
    pub language: String,
    /// `prod` or `test`.
    pub category: String,
    pub area: Option<String>,
    /// Code lines that are not test code. 0 for a test file.
    pub code: u32,
    /// Code lines of a test file, or of the inline tests of a production file.
    pub test_code: u32,
    pub comments: u32,
    pub tests: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commits: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub functions: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_cognitive: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_cyclomatic: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub top_functions: Option<Vec<CodeFunction>>,
}

/// Two files that change in the same commits.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodePair {
    pub a: String,
    pub b: String,
    pub shared: u32,
    /// The shared commits divided by the smaller of the two commit counts.
    pub strength: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeGit {
    pub commits: u32,
    /// Commits that the coupling ignores because they change too many files.
    pub ignored_commits: u32,
    pub coupling_max_commit_files: u32,
    pub coupling: Vec<CodePair>,
}

/// The health of the file graph. Each value is from 0 to 1.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeHealth {
    pub acyclicity: f64,
    pub depth: f64,
    pub equality: f64,
    pub redundancy: f64,
    pub modularity: f64,
    pub score: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeDeadFunction {
    pub name: String,
    pub file: String,
    pub line: u32,
}

/// The calls and uses between the areas. `counts[a][b]` is the number of
/// references from a file of `areas[a]` to a file of `areas[b]`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeAreaMatrix {
    pub areas: Vec<String>,
    pub counts: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeQuality {
    pub functions: u32,
    pub cyclomatic_over_15: u32,
    pub cognitive_over_30: u32,
    pub median_maintainability: Option<f64>,
    pub dead_functions: u32,
    pub health: CodeHealth,
    pub top_functions: Vec<CodeFunction>,
    pub dead: Vec<CodeDeadFunction>,
    pub area_matrix: Option<CodeAreaMatrix>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeDependencies {
    /// `cargo`, `npm`, `python`, `dotnet` or `go`.
    pub ecosystem: String,
    pub manifests: u32,
    pub direct: u32,
    /// Development and build dependencies that are not direct dependencies.
    pub dev: u32,
    /// The resolved packages of the lock file, if there is one.
    pub total: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeStatusCount {
    pub status: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeMilestones {
    pub statuses: Vec<CodeStatusCount>,
    pub tasks_total: u32,
    pub tasks_done: u32,
    pub tasks_blocked: u32,
}

/// A figure that the sidecar cannot compute. The lead sets it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeMetric {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub unit: Option<String>,
    pub updated: String,
    pub by: String,
}

/// One snapshot of the codebase. The first fields are small, thus a reader
/// can get them from the start of the file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct CodeSnapshot {
    pub schema_version: u32,
    /// `full` or `lines`.
    pub detail: String,
    pub milestone: Option<String>,
    pub commit: Option<String>,
    pub created: String,
    /// The identity of the area map that gave the areas of this snapshot.
    pub areas_hash: String,
    pub unmapped_count: u32,
    /// Why the snapshot has no quality section.
    pub quality_missing: Option<String>,
    // The reason why the quality data can be old.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quality_stale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub db_modified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tree_modified: Option<String>,
    /// The parts of the project that the analysis does not read, for example
    /// the Blueprint assets of an Unreal project.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_analyzed: Option<Vec<String>>,
    pub totals: CodeTotals,
    pub languages: Vec<CodeLanguageRow>,
    pub areas: Vec<CodeAreaRow>,
    pub files: Vec<CodeFile>,
    pub git: Option<CodeGit>,
    pub quality: Option<CodeQuality>,
    pub dependencies: Vec<CodeDependencies>,
    pub milestones: CodeMilestones,
    pub metrics: Vec<CodeMetric>,
}

/// The small fields of a snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(default)]
pub struct CodeSnapshotHead {
    pub detail: String,
    pub milestone: Option<String>,
    pub commit: Option<String>,
    pub created: String,
    pub areas_hash: String,
    pub unmapped_count: u32,
    pub quality_missing: Option<String>,
    pub totals: CodeTotals,
}

/// What `code_snapshot` gives back to the lead.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeSnapshotOutcome {
    /// The files that the call wrote, relative to the workspace root.
    pub paths: Vec<String>,
    pub milestone: Option<String>,
    pub commit: Option<String>,
    pub totals: CodeTotals,
    pub unmapped_count: u32,
    /// The first files with no area.
    pub unmapped: Vec<String>,
    pub quality_missing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quality_stale: Option<String>,
    /// The parts of the project that the analysis does not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_analyzed: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeHistorySkip {
    pub milestone: String,
    pub reason: String,
}

/// What `code_history_rebuild` did.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeHistoryRebuild {
    /// Milestones whose snapshot was counted again from their commit.
    pub rebuilt: Vec<String>,
    /// Snapshots whose files got their areas from the current area map.
    pub remapped: Vec<String>,
    pub skipped: Vec<CodeHistorySkip>,
}

/// Where a step of a note points in the code analysis page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeNoteFocus {
    /// `map`, `growth`, `risk`, `structure` or `coupling`.
    pub chapter: String,
    /// `area`, `language`, `complexity`, `churn` or `tests`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub function: Option<String>,
    /// Two file paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pair: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeNoteStep {
    pub title: String,
    pub body: String,
    /// The figure that the step shows, as a short text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub figure: Option<String>,
    pub focus: CodeNoteFocus,
}

/// The notes of the lead for one snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeNote {
    /// `None` for the note of the current snapshot.
    pub milestone: Option<String>,
    pub updated: String,
    pub by: String,
    pub steps: Vec<CodeNoteStep>,
}

// ─── Helpers ──────────────────────────────────────────────────────

fn now_second() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn now_minute() -> String {
    Local::now().format("%Y-%m-%dT%H:%M").to_string()
}

fn invalid(message: impl Into<String>) -> LiteError {
    LiteError::Invalid(message.into())
}

fn static_regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("static regex"))
}

fn check_milestone_id(id: &str) -> Result<(), LiteError> {
    static ID: OnceLock<Regex> = OnceLock::new();
    if static_regex(&ID, r"^M-\d+$").is_match(id) {
        Ok(())
    } else {
        Err(invalid(format!(
            "`{id}` is not a milestone id such as M-07"
        )))
    }
}

fn snapshot_path(milestone: &str) -> String {
    format!("{SNAPSHOTS_DIR}/{milestone}.json")
}

fn note_path(milestone: Option<&str>) -> String {
    format!("{NOTES_DIR}/{}.md", milestone.unwrap_or("current"))
}

fn write_json<T: Serialize>(root: &Path, relative: &str, value: &T) -> Result<(), LiteError> {
    let text = serde_json::to_string(value).map_err(|error| invalid(error.to_string()))?;
    atomic_write(&root.join(relative), &text)?;
    Ok(())
}

fn read_json<T: for<'de> Deserialize<'de>>(
    root: &Path,
    relative: &str,
) -> Result<Option<T>, LiteError> {
    let text = match fs::read_to_string(root.join(relative)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map(Some)
        .map_err(|error| invalid(format!("{relative} is not valid: {error}")))
}

// ─── The file list ────────────────────────────────────────────────

const SKIPPED_PREFIXES: &[&str] = &[".lmbrain-lite/", ".claude/", ".codex/", ".tokensave/"];
const SKIPPED_SEGMENTS: &[&str] = &[".vscode", ".idea"];
const SKIPPED_FILES: &[&str] = &[
    ".mcp.json",
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "poetry.lock",
    "uv.lock",
    "go.sum",
    "packages.lock.json",
    "composer.lock",
    "Gemfile.lock",
];
/// Folders that the walk of a workspace with no git repository does not
/// enter.
const WALK_SKIPPED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    "bin",
    "obj",
];

/// A file that is not source code of the project: the state of the kit and
/// of the agent hosts, editor settings and lock files.
fn is_skipped(path: &str) -> bool {
    if SKIPPED_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
    {
        return true;
    }
    let mut segments: Vec<&str> = path.split('/').collect();
    let file = segments.pop().unwrap_or(path);
    SKIPPED_FILES.contains(&file)
        || segments
            .iter()
            .any(|segment| SKIPPED_SEGMENTS.contains(segment))
}

fn walk(root: &Path, relative: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(if relative.is_empty() {
        root.to_path_buf()
    } else {
        root.join(relative)
    }) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !WALK_SKIPPED_DIRS.contains(&name.as_str()) {
                walk(root, &path, out);
            }
        } else if kind.is_file() {
            out.push(path);
        }
    }
}

/// All the files of the workspace: the ones that git tracks or does not
/// ignore, or a walk when the workspace is not a repository.
fn workspace_files(root: &Path, repository: bool) -> Vec<String> {
    if repository {
        if let Some(files) = git::working_files(root) {
            return files;
        }
    }
    let mut files = Vec::new();
    walk(root, "", &mut files);
    files.sort();
    files
}

// ─── Counting ─────────────────────────────────────────────────────

struct Counted {
    files: Vec<CodeFile>,
    languages: Vec<CodeLanguageRow>,
    totals: CodeTotals,
    /// The inline test lines of the Rust production files.
    test_lines: HashMap<String, Vec<bool>>,
}

/// The language of a file that the snapshot counts.
fn countable(path: &str, classifier: &Classifier) -> Option<tokei::LanguageType> {
    if is_skipped(path) || classifier.is_excluded(path) {
        return None;
    }
    lines::detect_language(path)
}

fn count_tree(
    paths: &[String],
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    classifier: &Classifier,
) -> Counted {
    let mut counted = Counted {
        files: Vec::new(),
        languages: Vec::new(),
        totals: CodeTotals {
            data_lines: Some(0),
            ..CodeTotals::default()
        },
        test_lines: HashMap::new(),
    };
    let mut languages: BTreeMap<(String, Category), CodeLanguageRow> = BTreeMap::new();
    let mut row =
        |language: &str, category: Category, files: u32, code: u32, comments: u32, blanks: u32| {
            let entry = languages
                .entry((language.to_string(), category))
                .or_insert_with(|| CodeLanguageRow {
                    language: language.to_string(),
                    category: category.as_str().to_string(),
                    ..CodeLanguageRow::default()
                });
            entry.files += files;
            entry.code += code;
            entry.comments += comments;
            entry.blanks += blanks;
        };

    for path in paths {
        let Some(language) = countable(path, classifier) else {
            continue;
        };
        let Some(bytes) = read(path) else {
            continue;
        };
        if bytes.len() as u64 > lines::MAX_FILE_BYTES {
            continue;
        }
        let name = language.name();
        let category = classifier.category(path, name);
        let count = lines::count_file(path, language, category, &bytes, classifier);
        row(name, category, 1, count.code, count.comments, count.blanks);
        let totals = &mut counted.totals;
        match category {
            Category::Spike => totals.spike_code += count.code,
            Category::Tooling => totals.tooling_code += count.code,
            Category::Docs => totals.docs_lines += count.code + count.comments,
            Category::Data => {
                *totals.data_lines.get_or_insert(0) += count.code + count.comments;
            }
            Category::Prod | Category::Test => {
                let inline = count.inline_test_code;
                if inline + count.inline_test_comments + count.inline_test_blanks > 0 {
                    row(
                        name,
                        Category::Test,
                        0,
                        inline,
                        count.inline_test_comments,
                        count.inline_test_blanks,
                    );
                }
                let (code, test_code) = if category == Category::Prod {
                    (count.code, inline)
                } else {
                    (0, count.code)
                };
                let comments = count.comments + count.inline_test_comments;
                totals.prod_code += code;
                totals.test_code += test_code;
                totals.comment_lines += comments;
                totals.blank_lines += count.blanks + count.inline_test_blanks;
                totals.source_files += 1;
                totals.tests += count.tests;
                counted.files.push(CodeFile {
                    path: path.clone(),
                    language: name.to_string(),
                    category: category.as_str().to_string(),
                    area: classifier.area(path).map(str::to_string),
                    code,
                    test_code,
                    comments,
                    tests: count.tests,
                    ..CodeFile::default()
                });
                if let Some(marked) = count.test_lines {
                    counted.test_lines.insert(path.clone(), marked);
                }
            }
        }
    }
    counted.languages = languages.into_values().collect();
    counted.languages.sort_by(|a, b| {
        b.code
            .cmp(&a.code)
            .then_with(|| (&a.language, &a.category).cmp(&(&b.language, &b.category)))
    });
    counted
}

/// The rows of the areas, in the order of the area map, and the number of
/// files with no area. A last row holds those files.
fn area_rows(config: &CodeAreasConfig, files: &[CodeFile]) -> (Vec<CodeAreaRow>, u32) {
    let mut rows: Vec<CodeAreaRow> = config
        .areas
        .iter()
        .map(|area| CodeAreaRow {
            id: area.id.clone(),
            name: area.name.clone(),
            description: area.description.clone(),
            ..CodeAreaRow::default()
        })
        .collect();
    rows.push(CodeAreaRow {
        id: UNMAPPED_AREA.into(),
        name: "Unmapped".into(),
        description: "Files that no area pattern matches.".into(),
        ..CodeAreaRow::default()
    });
    let unmapped_row = rows.len() - 1;
    let position: HashMap<&str, usize> = config
        .areas
        .iter()
        .enumerate()
        .map(|(index, area)| (area.id.as_str(), index))
        .collect();
    let mut languages: Vec<BTreeMap<&str, u32>> = vec![BTreeMap::new(); rows.len()];
    for file in files {
        let index = file
            .area
            .as_deref()
            .and_then(|id| position.get(id).copied())
            .unwrap_or(unmapped_row);
        let row = &mut rows[index];
        row.files += 1;
        row.code += file.code;
        row.test_code += file.test_code;
        row.tests += file.tests;
        *languages[index].entry(file.language.as_str()).or_default() += file.code + file.test_code;
    }
    for (row, languages) in rows.iter_mut().zip(languages) {
        row.languages = languages
            .into_iter()
            .map(|(language, code)| CodeLanguageShare {
                language: language.to_string(),
                code,
            })
            .collect();
        row.languages.sort_by(|a, b| {
            b.code
                .cmp(&a.code)
                .then_with(|| a.language.cmp(&b.language))
        });
    }
    let unmapped = rows[unmapped_row].files;
    if unmapped == 0 {
        rows.pop();
    }
    (rows, unmapped)
}

/// Give the files of a snapshot their areas from the current area map. The
/// categories and the counts do not change.
fn remap_areas(snapshot: &mut CodeSnapshot, config: &CodeAreasConfig, classifier: &Classifier) {
    for file in &mut snapshot.files {
        file.area = classifier.area(&file.path).map(str::to_string);
    }
    let (areas, unmapped) = area_rows(config, &snapshot.files);
    snapshot.areas = areas;
    snapshot.unmapped_count = unmapped;
    let hash = config.hash();
    if snapshot.areas_hash != hash {
        if let Some(quality) = snapshot.quality.as_mut() {
            // The matrix was computed with the old areas.
            quality.area_matrix = None;
        }
        snapshot.areas_hash = hash;
    }
}

fn milestone_summary(root: &Path) -> CodeMilestones {
    let roadmap = read_roadmap(root);
    let mut statuses: BTreeMap<String, u32> = BTreeMap::new();
    let mut summary = CodeMilestones::default();
    for milestone in &roadmap.milestones {
        *statuses.entry(milestone.status.clone()).or_default() += 1;
        summary.tasks_total += milestone.total as u32;
        summary.tasks_done += milestone.done as u32;
        summary.tasks_blocked += milestone.blocked as u32;
    }
    summary.statuses = statuses
        .into_iter()
        .map(|(status, count)| CodeStatusCount { status, count })
        .collect();
    summary
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct MetricsFile {
    schema_version: u32,
    metrics: Vec<CodeMetric>,
}

fn read_metrics(root: &Path) -> Result<Vec<CodeMetric>, LiteError> {
    Ok(read_json::<MetricsFile>(root, METRICS_PATH)?
        .map(|file| file.metrics)
        .unwrap_or_default())
}

// ─── The snapshot ─────────────────────────────────────────────────

/// Compute a full snapshot of the working tree. Nothing is written.
pub fn compute_snapshot(root: &Path, config: &CodeAreasConfig) -> Result<CodeSnapshot, LiteError> {
    let classifier = Classifier::new(config).map_err(invalid)?;
    let repository = git::is_repository(root);
    let paths = workspace_files(root, repository);
    let read = |path: &str| -> Option<Vec<u8>> {
        let full = root.join(path);
        let size = fs::metadata(&full).ok()?.len();
        if size > lines::MAX_FILE_BYTES {
            return None;
        }
        fs::read(full).ok()
    };
    let mut counted = count_tree(&paths, &read, &classifier);
    let (areas, unmapped_count) = area_rows(config, &counted.files);
    let tree_modified = if repository {
        crate::code_index::tree_modified_for(root, |path| countable(path, &classifier).is_some())
    } else {
        counted
            .files
            .iter()
            .filter_map(|file| crate::code_index::file_modified(&root.join(&file.path)))
            .max()
    };

    // ── Git ──
    let mut git_section = None;
    if repository {
        let tracked: HashSet<&str> = counted
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        let history = git::history(root, config.coupling_max_commit_files as usize, &|path| {
            tracked.contains(path)
        });
        if let Some(history) = history {
            for file in &mut counted.files {
                if let Some(entry) = history.files.get(&file.path) {
                    file.commits = Some(entry.commits);
                    file.first_commit = Some(entry.first_commit.clone());
                    file.last_commit = Some(entry.last_commit.clone());
                }
            }
            git_section = Some(CodeGit {
                commits: history.commits,
                ignored_commits: history.ignored_commits,
                coupling_max_commit_files: config.coupling_max_commit_files,
                coupling: history.pairs,
            });
        }
    }

    // ── Quality ──
    let mut matrix_areas: Vec<String> = Vec::new();
    if !config.areas.is_empty() {
        matrix_areas = config.areas.iter().map(|area| area.id.clone()).collect();
        if unmapped_count > 0 {
            matrix_areas.push(UNMAPPED_AREA.into());
        }
    }
    let area_index: HashMap<&str, usize> = matrix_areas
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let branch = repository.then(|| git::current_branch(root)).flatten();
    let database = quality::database_path(root, branch.as_deref());
    let db_modified = quality::database_modified(&database);
    let quality_stale = db_modified
        .zip(tree_modified)
        .filter(|(index, tree)| index < tree)
        .map(|_| "The tokensave index is older than the working tree.".into());
    let (quality, quality_missing) = if database.is_file() {
        let files: HashMap<String, quality::QualityFile> = counted
            .files
            .iter()
            .map(|file| {
                let area = file.area.as_deref().unwrap_or(UNMAPPED_AREA);
                (
                    file.path.clone(),
                    quality::QualityFile {
                        prod: file.category == Category::Prod.as_str(),
                        language: file.language.as_str(),
                        test_lines: counted.test_lines.remove(&file.path),
                        area: area_index.get(area).copied(),
                    },
                )
            })
            .collect();
        match quality::analyze_database(root, &database, &files, &matrix_areas) {
            Ok(analysis) => {
                for file in &mut counted.files {
                    if let Some(entry) = analysis.files.get(&file.path) {
                        file.functions = Some(entry.functions);
                        file.max_cognitive = Some(entry.max_cognitive);
                        file.max_cyclomatic = Some(entry.max_cyclomatic);
                        file.top_functions = Some(entry.top_functions.clone());
                    }
                }
                (Some(analysis.quality), None)
            }
            Err(reason) => (None, Some(reason)),
        }
    } else {
        (
            None,
            Some("The workspace has no tokensave index.".to_string()),
        )
    };

    let not_analyzed = not_analyzed(&paths);

    // ── Dependencies ──
    let dependencies = deps::dependencies(&paths, &|path| {
        read(path).map(|bytes| String::from_utf8_lossy(&bytes).to_string())
    });

    Ok(CodeSnapshot {
        schema_version: SCHEMA_VERSION,
        detail: DETAIL_FULL.into(),
        milestone: None,
        commit: if repository { git::head(root) } else { None },
        created: now_second(),
        areas_hash: config.hash(),
        unmapped_count,
        quality_missing,
        quality_stale,
        db_modified: db_modified.map(|time| time.to_rfc3339()),
        tree_modified: tree_modified.map(|time| time.to_rfc3339()),
        not_analyzed,
        totals: counted.totals,
        languages: counted.languages,
        areas,
        files: counted.files,
        git: git_section,
        quality,
        dependencies,
        milestones: milestone_summary(root),
        metrics: read_metrics(root).unwrap_or_default(),
    })
}

/// The statements about the parts of the project that the analysis does not
/// read. Blueprint logic is in binary `.uasset` and `.umap` files.
fn not_analyzed(paths: &[String]) -> Option<Vec<String>> {
    let extension = |path: &str| {
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
    };
    let mut unreal = false;
    let mut assets = 0usize;
    for path in paths {
        match extension(path).as_deref() {
            Some("uasset" | "umap") => assets += 1,
            Some("uproject") => unreal = true,
            _ => {}
        }
    }
    if !unreal && assets == 0 {
        return None;
    }
    let plural = if assets == 1 { "" } else { "s" };
    Some(vec![format!(
        "Blueprint assets: the analysis does not read the Blueprint logic in {assets} .uasset and .umap file{plural}. The dead functions do not include UFUNCTION functions, because Blueprints can call them."
    )])
}

/// Count the tree of a past commit: lines, tests and areas only.
fn compute_past_snapshot(
    root: &Path,
    milestone: &str,
    commit: &str,
    config: &CodeAreasConfig,
    classifier: &Classifier,
) -> Result<CodeSnapshot, String> {
    let files = git::files_at(root, commit, &|path| countable(path, classifier).is_some())?;
    let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
    let content: HashMap<String, Vec<u8>> = files.into_iter().collect();
    let counted = count_tree(&paths, &|path| content.get(path).cloned(), classifier);
    let (areas, unmapped_count) = area_rows(config, &counted.files);
    Ok(CodeSnapshot {
        schema_version: SCHEMA_VERSION,
        detail: DETAIL_LINES.into(),
        milestone: Some(milestone.to_string()),
        commit: Some(commit.to_string()),
        created: git::commit_date(root, commit).unwrap_or_else(now_second),
        areas_hash: config.hash(),
        unmapped_count,
        totals: counted.totals,
        languages: counted.languages,
        areas,
        files: counted.files,
        ..CodeSnapshot::default()
    })
}

/// Compute a snapshot and keep it. With a milestone, the snapshot is the
/// record of that milestone and it is also the current snapshot.
pub fn code_snapshot(
    root: &Path,
    milestone: Option<&str>,
    by: &str,
) -> Result<CodeSnapshotOutcome, LiteError> {
    code_snapshot_with_sync(root, milestone, by, |root| {
        crate::code_index::sync_for_snapshot(root, std::env::var_os("PATH").as_deref())
    })
}

fn code_snapshot_with_sync(
    root: &Path,
    milestone: Option<&str>,
    by: &str,
    sync: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<CodeSnapshotOutcome, LiteError> {
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    if let Some(id) = milestone {
        check_milestone_id(id)?;
        if !read_roadmap(root)
            .milestones
            .iter()
            .any(|entry| entry.id == id)
        {
            return Err(LiteError::NotFound(format!("milestone {id}")));
        }
    }
    let config = load_areas(root).map_err(invalid)?;
    let sync_warning = milestone.and_then(|_| sync(root).err());
    let mut snapshot = compute_snapshot(root, &config)?;
    snapshot.milestone = milestone.map(str::to_string);
    if let Some(mut warning) = sync_warning {
        if let Some(stale) = &snapshot.quality_stale {
            warning.push(' ');
            warning.push_str(stale);
        }
        snapshot.quality_stale = Some(warning);
    }

    let _lock = WorkspaceLock::acquire(root)?;
    let mut paths = Vec::new();
    if let Some(id) = milestone {
        let path = snapshot_path(id);
        write_json(root, &path, &snapshot)?;
        paths.push(path);
    }
    write_json(root, CURRENT_SNAPSHOT_PATH, &snapshot)?;
    paths.push(CURRENT_SNAPSHOT_PATH.to_string());

    let totals = &snapshot.totals;
    let mut message = format!(
        "Code snapshot: {} production lines, {} test lines, {} tests, {} source files",
        totals.prod_code, totals.test_code, totals.tests, totals.source_files
    );
    if let Some(lines) = totals.data_lines.filter(|lines| *lines > 0) {
        message.push_str(&format!(", {lines} data lines"));
    }
    if snapshot.unmapped_count > 0 {
        message.push_str(&format!(", {} files with no area", snapshot.unmapped_count));
    }
    message.push('.');
    append_log_line(root, by, milestone, LOG_KIND, &message)?;

    Ok(CodeSnapshotOutcome {
        paths,
        milestone: snapshot.milestone.clone(),
        commit: snapshot.commit.clone(),
        totals: snapshot.totals.clone(),
        unmapped_count: snapshot.unmapped_count,
        unmapped: snapshot
            .files
            .iter()
            .filter(|file| file.area.is_none())
            .take(MAX_UNMAPPED_IN_OUTCOME)
            .map(|file| file.path.clone())
            .collect(),
        quality_missing: snapshot.quality_missing,
        quality_stale: snapshot.quality_stale,
        not_analyzed: snapshot.not_analyzed,
    })
}

/// Read a snapshot: the one of a milestone, or the current one.
pub fn read_code_snapshot(
    root: &Path,
    milestone: Option<&str>,
) -> Result<Option<CodeSnapshot>, LiteError> {
    match milestone {
        Some(id) => {
            check_milestone_id(id)?;
            read_json(root, &snapshot_path(id))
        }
        None => read_json(root, CURRENT_SNAPSHOT_PATH),
    }
}

fn milestone_number(id: &str) -> u32 {
    id.trim_start_matches("M-").parse().unwrap_or(u32::MAX)
}

/// The ids of the milestones that have a snapshot, in the order of their
/// numbers.
fn snapshot_ids(root: &Path) -> Vec<String> {
    let mut ids: Vec<String> = fs::read_dir(root.join(SNAPSHOTS_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let id = name.strip_suffix(".json")?;
            check_milestone_id(id).ok().map(|()| id.to_string())
        })
        .collect();
    ids.sort_by_key(|id| (milestone_number(id), id.clone()));
    ids
}

/// The small fields of the snapshots of the milestones, oldest first. A file
/// that cannot be read is left out.
pub fn read_code_history(root: &Path) -> Vec<CodeSnapshotHead> {
    snapshot_ids(root)
        .into_iter()
        .filter_map(|id| {
            let mut head: CodeSnapshotHead = read_json(root, &snapshot_path(&id)).ok()??;
            head.milestone = Some(id);
            Some(head)
        })
        .collect()
}

// ─── The history ──────────────────────────────────────────────────

/// The commit of each milestone, from the `commit` lines of the kit log.
/// The newest line with a commit that exists wins.
fn milestone_commits(root: &Path) -> (BTreeMap<String, String>, BTreeSet<String>) {
    static HASH: OnceLock<Regex> = OnceLock::new();
    let hash = static_regex(&HASH, r"\b[0-9a-f]{7,40}\b");
    let mut commits: BTreeMap<String, String> = BTreeMap::new();
    let mut named: BTreeSet<String> = BTreeSet::new();
    // The log comes newest first.
    for entry in log_read(root, Some(usize::MAX)) {
        if entry.kind != "commit" {
            continue;
        }
        let Some(target) = entry.target.as_deref() else {
            continue;
        };
        let id = target.split('/').next().unwrap_or(target).trim();
        if check_milestone_id(id).is_err() {
            continue;
        }
        named.insert(id.to_string());
        if commits.contains_key(id) {
            continue;
        }
        for candidate in hash.find_iter(&entry.message) {
            if let Some(full) = git::resolve_commit(root, candidate.as_str()) {
                commits.insert(id.to_string(), full);
                break;
            }
        }
    }
    (commits, named)
}

/// Recreate the history of the snapshots from the kit log. A milestone with
/// a full snapshot keeps it: only its areas come from the current area map.
/// A milestone with no full snapshot is counted again from its commit.
pub fn code_history_rebuild(root: &Path, by: &str) -> Result<CodeHistoryRebuild, LiteError> {
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let config = load_areas(root).map_err(invalid)?;
    let classifier = Classifier::new(&config).map_err(invalid)?;
    let hash = config.hash();

    let repository = git::is_repository(root);
    let (commits, named) = if repository {
        milestone_commits(root)
    } else {
        (BTreeMap::new(), BTreeSet::new())
    };
    let mut ids: BTreeSet<String> = snapshot_ids(root).into_iter().collect();
    ids.extend(named.iter().cloned());
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort_by_key(|id| (milestone_number(id), id.clone()));

    let mut outcome = CodeHistoryRebuild::default();
    let mut writes: Vec<(String, CodeSnapshot)> = Vec::new();
    for id in ids {
        let path = snapshot_path(&id);
        let existing: Option<CodeSnapshot> = read_json(root, &path).unwrap_or(None);
        let full = existing
            .as_ref()
            .is_some_and(|snapshot| snapshot.detail == DETAIL_FULL);
        if let (false, Some(commit)) = (full, commits.get(&id)) {
            match compute_past_snapshot(root, &id, commit, &config, &classifier) {
                Ok(snapshot) => {
                    writes.push((path, snapshot));
                    outcome.rebuilt.push(id);
                }
                Err(reason) => outcome.skipped.push(CodeHistorySkip {
                    milestone: id,
                    reason,
                }),
            }
        } else if let Some(mut snapshot) = existing {
            if snapshot.areas_hash != hash {
                remap_areas(&mut snapshot, &config, &classifier);
                writes.push((path, snapshot));
                outcome.remapped.push(id);
            }
        } else {
            let reason = if repository {
                "The log has no commit of this milestone that git can find."
            } else {
                "The workspace is not a git repository."
            };
            outcome.skipped.push(CodeHistorySkip {
                milestone: id,
                reason: reason.into(),
            });
        }
    }
    if let Some(mut current) =
        read_json::<CodeSnapshot>(root, CURRENT_SNAPSHOT_PATH).unwrap_or(None)
    {
        if current.areas_hash != hash {
            remap_areas(&mut current, &config, &classifier);
            writes.push((CURRENT_SNAPSHOT_PATH.to_string(), current));
            outcome.remapped.push("current".into());
        }
    }

    let _lock = WorkspaceLock::acquire(root)?;
    for (path, snapshot) in &writes {
        write_json(root, path, snapshot)?;
    }
    append_log_line(
        root,
        by,
        None,
        LOG_KIND,
        &format!(
            "Rebuilt the code history: {} counted again, {} mapped again, {} skipped.",
            outcome.rebuilt.len(),
            outcome.remapped.len(),
            outcome.skipped.len()
        ),
    )?;
    Ok(outcome)
}

// ─── Custom metrics ───────────────────────────────────────────────

/// Set or remove a custom metric. `value: None` removes it. The metric goes
/// to `metrics.json` and to the current snapshot.
pub fn code_metric_set(
    root: &Path,
    key: &str,
    label: &str,
    value: Option<f64>,
    unit: Option<&str>,
    by: &str,
) -> Result<Vec<CodeMetric>, LiteError> {
    code_metric_set_for_milestone(root, None, key, label, value, unit, by)
}

/// Set a metric for a selected active milestone, or for the generic snapshot.
pub fn code_metric_set_for_milestone(
    root: &Path,
    milestone: Option<&str>,
    key: &str,
    label: &str,
    value: Option<f64>,
    unit: Option<&str>,
    by: &str,
) -> Result<Vec<CodeMetric>, LiteError> {
    static KEY: OnceLock<Regex> = OnceLock::new();
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let roadmap = read_roadmap(root);
    let active_count = roadmap
        .milestones
        .iter()
        .filter(|entry| entry.status == "active")
        .count();
    if milestone.is_none() && active_count > 1 {
        return Err(invalid(
            "more than one milestone is active; give milestone explicitly",
        ));
    }
    if let Some(id) = milestone {
        check_milestone_id(id)?;
        if !roadmap
            .milestones
            .iter()
            .any(|entry| entry.id == id && entry.status == "active")
        {
            return Err(invalid("milestone must be active"));
        }
    }
    let key = key.trim();
    if !static_regex(&KEY, r"^[a-z0-9][a-z0-9_.-]*$").is_match(key) {
        return Err(invalid(
            "key must use lower-case letters, digits, `_`, `.` and `-`",
        ));
    }
    if let Some(value) = value {
        if !value.is_finite() {
            return Err(invalid("value must be a finite number"));
        }
        if label.trim().is_empty() {
            return Err(invalid("label is required"));
        }
    }

    let _lock = WorkspaceLock::acquire(root)?;
    let mut metrics = read_metrics(root)?;
    let position = metrics.iter().position(|metric| metric.key == key);
    match (value, position) {
        (None, None) => return Err(LiteError::NotFound(format!("metric {key}"))),
        (None, Some(index)) => {
            metrics.remove(index);
        }
        (Some(value), position) => {
            let metric = CodeMetric {
                key: key.to_string(),
                label: label.trim().to_string(),
                value,
                unit: unit
                    .map(str::trim)
                    .filter(|unit| !unit.is_empty())
                    .map(str::to_string),
                updated: now_minute(),
                by: by.to_string(),
            };
            match position {
                Some(index) => metrics[index] = metric,
                None => metrics.push(metric),
            }
        }
    }
    write_json(
        root,
        METRICS_PATH,
        &MetricsFile {
            schema_version: SCHEMA_VERSION,
            metrics: metrics.clone(),
        },
    )?;

    // A selected active snapshot receives the metric. A generic current
    // snapshot receives it only when no milestone selection is necessary.
    let selected_path = milestone
        .map(snapshot_path)
        .unwrap_or_else(|| CURRENT_SNAPSHOT_PATH.into());
    if let Some(mut current) = read_json::<CodeSnapshot>(root, &selected_path).unwrap_or(None) {
        let milestone_id = current
            .milestone
            .as_deref()
            .filter(|id| check_milestone_id(id).is_ok())
            .map(str::to_string);
        let active = milestone_id.as_deref().map_or(true, |id| {
            read_roadmap(root)
                .milestones
                .iter()
                .any(|entry| entry.id == id && entry.status == "active")
        });
        if active {
            current.metrics = metrics.clone();
            write_json(root, &selected_path, &current)?;
            if milestone.is_some() {
                if let Some(mut generic) =
                    read_json::<CodeSnapshot>(root, CURRENT_SNAPSHOT_PATH).unwrap_or(None)
                {
                    if generic.created == current.created {
                        generic.metrics = metrics.clone();
                        write_json(root, CURRENT_SNAPSHOT_PATH, &generic)?;
                    }
                }
            } else if let Some(id) = milestone_id {
                let path = snapshot_path(&id);
                if let Some(mut snapshot) = read_json::<CodeSnapshot>(root, &path).unwrap_or(None) {
                    if snapshot.created == current.created {
                        snapshot.metrics = metrics.clone();
                        write_json(root, &path, &snapshot)?;
                    }
                }
            }
        }
    }
    let action = match value {
        Some(value) => format!("Set the code metric {key} to {value}."),
        None => format!("Removed the code metric {key}."),
    };
    append_log_line(root, by, milestone, "code-metric", &action)?;
    Ok(metrics)
}

// ─── Notes ────────────────────────────────────────────────────────

fn check_steps(steps: &[CodeNoteStep]) -> Result<(), LiteError> {
    if steps.is_empty() || steps.len() > MAX_NOTE_STEPS {
        return Err(invalid(format!(
            "a note has from 1 to {MAX_NOTE_STEPS} steps"
        )));
    }
    for (index, step) in steps.iter().enumerate() {
        let number = index + 1;
        if step.title.trim().is_empty() || step.body.trim().is_empty() {
            return Err(invalid(format!(
                "step {number} must have a title and a body"
            )));
        }
        if !NOTE_CHAPTERS.contains(&step.focus.chapter.as_str()) {
            return Err(invalid(format!(
                "step {number}: focus.chapter must be one of {}",
                NOTE_CHAPTERS.join(", ")
            )));
        }
        if let Some(lens) = step.focus.lens.as_deref() {
            if !NOTE_LENSES.contains(&lens) {
                return Err(invalid(format!(
                    "step {number}: focus.lens must be one of {}",
                    NOTE_LENSES.join(", ")
                )));
            }
        }
        if step.focus.pair.as_ref().is_some_and(|pair| pair.len() != 2) {
            return Err(invalid(format!(
                "step {number}: focus.pair must have two file paths"
            )));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct NoteFrontmatter {
    #[serde(default)]
    milestone: String,
    #[serde(default)]
    updated: String,
    #[serde(default)]
    by: String,
    #[serde(default)]
    steps: Vec<CodeNoteStep>,
}

fn render_note(note: &CodeNote) -> String {
    let json = |text: &str| serde_json::to_string(text).expect("a string");
    let name = note.milestone.as_deref().unwrap_or("current");
    let mut out = format!(
        "---\nmilestone: {}\nupdated: {}\nby: {}\nsteps:\n",
        json(name),
        json(&note.updated),
        json(&note.by)
    );
    for step in &note.steps {
        // One JSON object on one line is also a YAML mapping.
        out.push_str(&format!(
            "  - {}\n",
            serde_json::to_string(step).expect("plain data")
        ));
    }
    out.push_str(&format!("---\n\n# Code notes: {name}\n"));
    for (index, step) in note.steps.iter().enumerate() {
        out.push_str(&format!(
            "\n## {}. {}\n\n{}\n",
            index + 1,
            step.title.trim(),
            step.body.trim()
        ));
        if let Some(figure) = step
            .figure
            .as_deref()
            .filter(|figure| !figure.trim().is_empty())
        {
            out.push_str(&format!("\nFigure: {}\n", figure.trim()));
        }
    }
    out
}

fn parse_note(text: &str) -> Result<CodeNote, String> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let body = text
        .strip_prefix("---\n")
        .ok_or("the note has no frontmatter")?;
    let end = body
        .find("\n---")
        .ok_or("the frontmatter of the note has no end")?;
    let front: NoteFrontmatter = serde_saphyr::from_str(&body[..end])
        .map_err(|error| format!("the note is not valid: {error}"))?;
    Ok(CodeNote {
        milestone: Some(front.milestone).filter(|name| name != "current" && !name.is_empty()),
        updated: front.updated,
        by: front.by,
        steps: front.steps,
    })
}

/// Write the notes of the lead for a snapshot: the one of a milestone, or
/// the current one. The new notes replace the old ones.
pub fn code_note_set(
    root: &Path,
    milestone: Option<&str>,
    steps: Vec<CodeNoteStep>,
    by: &str,
) -> Result<CodeNote, LiteError> {
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    if let Some(id) = milestone {
        check_milestone_id(id)?;
    }
    check_steps(&steps)?;
    let note = CodeNote {
        milestone: milestone.map(str::to_string),
        updated: now_minute(),
        by: by.to_string(),
        steps,
    };
    let _lock = WorkspaceLock::acquire(root)?;
    atomic_write(&root.join(note_path(milestone)), &render_note(&note))?;
    append_log_line(
        root,
        by,
        milestone,
        "code-note",
        &format!("Wrote the code notes: {} steps.", note.steps.len()),
    )?;
    Ok(note)
}

/// Read the notes of a snapshot.
pub fn read_code_note(root: &Path, milestone: Option<&str>) -> Result<Option<CodeNote>, LiteError> {
    if let Some(id) = milestone {
        check_milestone_id(id)?;
    }
    let relative = note_path(milestone);
    match fs::read_to_string(root.join(&relative)) {
        Ok(text) => parse_note(&text)
            .map(Some)
            .map_err(|error| invalid(format!("{relative}: {error}"))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

// ─── Diagnostics ──────────────────────────────────────────────────

/// The start of a snapshot file holds its `areas_hash`.
fn areas_hash_of(path: &Path) -> Option<String> {
    use std::io::Read;
    static HASH: OnceLock<Regex> = OnceLock::new();
    let mut start = vec![0u8; 1024];
    let read = fs::File::open(path).ok()?.read(&mut start).ok()?;
    let text = String::from_utf8_lossy(&start[..read]).to_string();
    static_regex(&HASH, r#""areas_hash"\s*:\s*"([0-9a-f]*)""#)
        .captures(&text)
        .map(|capture| capture[1].to_string())
}

/// The checks of the code analysis data. A workspace with no `codebase/`
/// folder gives nothing.
pub(crate) fn codebase_diagnostics(root: &Path) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if !root.join(CODEBASE_DIR).is_dir() {
        return out;
    }
    let config = match load_areas(root) {
        Ok(config) => config,
        Err(error) => {
            out.push(diagnostic(
                "code-areas-invalid",
                DiagnosticSeverity::Error,
                None,
                Some(AREAS_PATH.into()),
                format!("The area map cannot be used: {error}"),
                "Correct codebase/areas.json. The file is JSON with `areas`, and each area has `id`, `name` and `patterns`.",
                DiagnosticFixability::Manual,
            ));
            return out;
        }
    };
    let hash = config.hash();

    if let Ok(Some(head)) = read_json::<CodeSnapshotHead>(root, CURRENT_SNAPSHOT_PATH) {
        if head.unmapped_count > 0 && head.areas_hash == hash {
            let (severity, message, action) = if config.areas.is_empty() {
                (
                    DiagnosticSeverity::Info,
                    "The area map has no area. All the files of the code analysis are unmapped."
                        .to_string(),
                    "Add the product areas to codebase/areas.json, then call lite_code_snapshot.",
                )
            } else {
                (
                    DiagnosticSeverity::Warning,
                    format!("{} source files have no area in the code analysis.", head.unmapped_count),
                    "Add patterns for these files to codebase/areas.json, then call lite_code_snapshot.",
                )
            };
            out.push(diagnostic(
                "code-areas-unmapped",
                severity,
                None,
                Some(AREAS_PATH.into()),
                message,
                action,
                DiagnosticFixability::Manual,
            ));
        }
        if let Some(reason) = head.quality_missing {
            out.push(diagnostic(
                "code-quality-missing",
                DiagnosticSeverity::Info,
                None,
                Some(CURRENT_SNAPSHOT_PATH.into()),
                format!("The code snapshot has no quality section. {reason}"),
                "Create the tokensave index (Code Index) and call lite_code_snapshot, or continue with no quality data.",
                DiagnosticFixability::Manual,
            ));
        }
    }

    let mut stale: Vec<String> = snapshot_ids(root)
        .into_iter()
        .filter(|id| areas_hash_of(&root.join(snapshot_path(id))).is_some_and(|old| old != hash))
        .collect();
    if areas_hash_of(&root.join(CURRENT_SNAPSHOT_PATH)).is_some_and(|old| old != hash) {
        stale.push("current".into());
    }
    if !stale.is_empty() {
        out.push(diagnostic(
            "code-history-stale",
            DiagnosticSeverity::Warning,
            None,
            Some(SNAPSHOTS_DIR.into()),
            format!(
                "The area map changed after {} code snapshots were made ({}). Their area figures are old.",
                stale.len(),
                stale.join(", ")
            ),
            "Call lite_code_snapshot with rebuild_history: true.",
            DiagnosticFixability::GovernedMutation,
        ));
    }
    out
}

#[cfg(test)]
mod tests;
