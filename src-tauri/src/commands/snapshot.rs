//! Derived, read-only views over `.lmbrain-lite/` for the desktop app:
//! wiki tree, wikilink index, search, skills, statistics, and the snapshot
//! the frontend loads in one call.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use lmbrain_core::KIT_DIR;

use crate::commands::parser::{self, fm_string, fm_string_array};
use crate::errors::AppError;
use crate::models::file::ParsedDocument;
use crate::models::skill::Skill;
use crate::models::statistics::{ProjectStatistics, StatusCount};
use crate::models::wiki::{WikiNode, WikiNodeKind, WikiTree};
use crate::models::workspace::WorkspaceSnapshot;

const WIKI_CONTENT_DIRS: &[(&str, WikiNodeKind)] = &[
    ("knowledge", WikiNodeKind::Knowledge),
    ("milestones", WikiNodeKind::Milestones),
    ("skills", WikiNodeKind::Skills),
    ("reports", WikiNodeKind::Reports),
    ("dreams", WikiNodeKind::Dreams),
    ("memory", WikiNodeKind::Memory),
];

fn parse_document(path: &Path) -> Result<ParsedDocument, AppError> {
    let content = fs::read_to_string(path)?;
    Ok(parser::parse_markdown_file(
        &path.to_string_lossy(),
        &content,
    ))
}

fn scan_md_files(dir: &Path) -> Result<Vec<PathBuf>, AppError> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            out.extend(scan_md_files(&path)?);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("md") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

// ─── Skills ───────────────────────────────────────────────────────

/// Skills are plain Markdown runbooks under `skills/`. Any `.md` file except
/// `README.md` counts; `status` defaults to `active`.
pub fn build_skills(root: &Path) -> Result<Vec<Skill>, AppError> {
    let dir = root.join(KIT_DIR).join("skills");
    let mut skills = Vec::new();
    for path in scan_md_files(&dir)? {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if file_name.eq_ignore_ascii_case("README.md") {
            continue;
        }
        let parsed = parse_document(&path)?;
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let title = fm_string(&parsed.frontmatter, "title")
            .or_else(|| {
                parsed
                    .body
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("# ").map(str::to_string))
            })
            .unwrap_or_else(|| stem.clone());
        skills.push(Skill {
            id: fm_string(&parsed.frontmatter, "id").unwrap_or_else(|| stem.clone()),
            title,
            status: fm_string(&parsed.frontmatter, "status").unwrap_or_else(|| "active".into()),
            kind: fm_string(&parsed.frontmatter, "kind"),
            risk: fm_string(&parsed.frontmatter, "risk"),
            applies_to: fm_string_array(&parsed.frontmatter, "applies_to"),
            commands: fm_string_array(&parsed.frontmatter, "commands"),
            tags: fm_string_array(&parsed.frontmatter, "tags"),
            body: parsed.body,
            path: relative,
            updated: fm_string(&parsed.frontmatter, "updated"),
            malformed: parsed.malformed,
        });
    }
    skills.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(skills)
}

// ─── Wiki ─────────────────────────────────────────────────────────

pub fn build_wiki_tree(root: &Path) -> Result<WikiTree, AppError> {
    let kit = root.join(KIT_DIR);
    if !kit.exists() {
        return Ok(WikiTree {
            root: WikiNode {
                name: KIT_DIR.into(),
                path: KIT_DIR.into(),
                kind: WikiNodeKind::Folder,
                children: Vec::new(),
                count: None,
            },
        });
    }

    let mut children = Vec::new();
    let mut file_count = 0;
    for (directory, kind) in WIKI_CONTENT_DIRS {
        let path = kit.join(directory);
        if !path.is_dir() {
            continue;
        }
        let mut child = build_tree_node(&path, &format!("{KIT_DIR}/{directory}"))?;
        child.kind = kind.clone();
        file_count += child.count.unwrap_or(0);
        children.push(child);
    }
    // Root-level documents (PROJECT.md, AGENT.md, ROADMAP.md, ...).
    for entry in fs::read_dir(&kit)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("md") {
            file_count += 1;
            children.push(WikiNode {
                name: name.trim_end_matches(".md").to_string(),
                path: format!("{KIT_DIR}/{name}"),
                kind: WikiNodeKind::File,
                children: Vec::new(),
                count: None,
            });
        }
    }
    children.sort_by(|left, right| {
        right
            .kind
            .ne(&WikiNodeKind::File)
            .cmp(&left.kind.ne(&WikiNodeKind::File))
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(WikiTree {
        root: WikiNode {
            name: KIT_DIR.into(),
            path: KIT_DIR.into(),
            kind: WikiNodeKind::Folder,
            children,
            count: Some(file_count),
        },
    })
}

fn build_tree_node(dir: &Path, relative: &str) -> Result<WikiNode, AppError> {
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut children = Vec::new();
    let mut file_count = 0;

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let child_relative = format!("{relative}/{name}");
        if path.is_dir() {
            let child = build_tree_node(&path, &child_relative)?;
            file_count += child.count.unwrap_or(0);
            children.push(child);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("md") {
            file_count += 1;
            children.push(WikiNode {
                name: name.trim_end_matches(".md").to_string(),
                path: child_relative,
                kind: WikiNodeKind::File,
                children: Vec::new(),
                count: None,
            });
        }
    }

    children.sort_by(|left, right| {
        right
            .kind
            .ne(&WikiNodeKind::File)
            .cmp(&left.kind.ne(&WikiNodeKind::File))
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(WikiNode {
        name,
        path: relative.to_string(),
        kind: WikiNodeKind::Folder,
        children,
        count: Some(file_count),
    })
}

pub(crate) fn wiki_content_files(kit: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = WIKI_CONTENT_DIRS
        .iter()
        .filter_map(|(directory, _)| scan_md_files(&kit.join(directory)).ok())
        .flatten()
        .collect();
    if let Ok(entries) = fs::read_dir(kit) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("md") {
                files.push(path);
            }
        }
    }
    files
}

pub fn build_wikilink_index(root: &Path) -> HashMap<String, Vec<String>> {
    let mut index: HashMap<String, Vec<String>> = HashMap::new();
    let kit = root.join(KIT_DIR);
    for file_path in wiki_content_files(&kit) {
        if let Ok(parsed) = parse_document(&file_path) {
            let source = file_path
                .strip_prefix(&kit)
                .ok()
                .map(|path| path.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            for link in &parsed.wikilinks {
                index
                    .entry(link.to_lowercase())
                    .or_default()
                    .push(source.clone());
            }
        }
    }
    index
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SearchResult {
    pub path: String,
    pub snippet: String,
}

/// Case-insensitive substring search over every Markdown file in the kit.
pub fn search_content(root: &Path, query: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();
    let kit = root.join(KIT_DIR);
    if !kit.exists() || query.trim().is_empty() {
        return results;
    }
    let query_lower = query.to_lowercase();
    let Ok(entries) = scan_md_files(&kit) else {
        return results;
    };
    for file_path in entries {
        if let Ok(content) = fs::read_to_string(&file_path) {
            if content.to_lowercase().contains(&query_lower) {
                let relative = file_path
                    .strip_prefix(&kit)
                    .ok()
                    .map(|path| path.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let snippet = content
                    .lines()
                    .find(|line| line.to_lowercase().contains(&query_lower))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                results.push(SearchResult {
                    path: relative,
                    snippet: truncate(&snippet, 120),
                });
            }
        }
    }
    results
}

fn truncate(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        input.to_string()
    } else {
        format!("{}…", input.chars().take(max).collect::<String>())
    }
}

// ─── Statistics and snapshot ──────────────────────────────────────

fn status_counts(values: impl Iterator<Item = String>) -> Vec<StatusCount> {
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(status, count)| StatusCount { status, count })
        .collect()
}

pub fn build_project_statistics(root: &Path) -> Result<ProjectStatistics, AppError> {
    let roadmap = lmbrain_core::read_roadmap(root);
    let diagnostics = lmbrain_core::build_diagnostics(root);
    let all_tasks = roadmap.milestones.iter().flat_map(|m| m.tasks.iter());
    let total_tasks = roadmap.milestones.iter().map(|m| m.total).sum();
    let done_tasks = roadmap.milestones.iter().map(|m| m.done).sum::<usize>();
    let blocked_tasks = roadmap.milestones.iter().map(|m| m.blocked).sum();
    Ok(ProjectStatistics {
        milestones_total: roadmap.milestones.len(),
        milestones_by_status: status_counts(roadmap.milestones.iter().map(|m| m.status.clone())),
        tasks_total: total_tasks,
        tasks_done: done_tasks,
        tasks_blocked: blocked_tasks,
        tasks_by_state: status_counts(all_tasks.map(|t| t.state.as_str().to_string())),
        progress: if total_tasks == 0 {
            0.0
        } else {
            done_tasks as f64 / total_tasks as f64
        },
        log_entries: lmbrain_core::log_read(root, Some(usize::MAX)).len(),
        dreams: lmbrain_core::list_dreams(root).len(),
        memories: lmbrain_core::list_memories(root).len(),
        skills: build_skills(root)?.len(),
        diagnostics_total: diagnostics.len(),
        diagnostics_by_severity: status_counts(
            diagnostics
                .iter()
                .map(|d| format!("{:?}", d.severity).to_lowercase()),
        ),
    })
}

pub fn build_workspace_snapshot(root: &Path) -> Result<WorkspaceSnapshot, AppError> {
    Ok(WorkspaceSnapshot {
        pulse: lmbrain_core::build_digest(root),
        roadmap: lmbrain_core::read_roadmap(root),
        dreams: lmbrain_core::list_dreams(root),
        memories: lmbrain_core::list_memories(root),
        skills: build_skills(root)?,
        diagnostics: lmbrain_core::build_diagnostics(root),
        statistics: build_project_statistics(root)?,
    })
}
