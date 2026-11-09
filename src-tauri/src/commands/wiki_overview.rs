//! The overview of the wiki (#41): one read of every document of the kit
//! for the landing page, the backlinks with their sentence, and the link
//! previews. Read-only.

use std::{collections::HashMap, fs, path::Path, sync::OnceLock};

use chrono::{DateTime, Local};
use lmbrain_core::{LogEntry, KIT_DIR};
use regex::Regex;

use crate::commands::parser;
use crate::commands::snapshot::wiki_content_files;
use crate::models::wiki::{WikiBacklink, WikiDocument, WikiOverview};

/// The length of an excerpt and of a backlink sentence, in characters.
const TEXT_MAX: usize = 220;

fn wikilink_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]+))?\]\]").unwrap())
}

fn markdown_link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap())
}

/// The target of a wikilink, without the alias and the heading: `[[a#b|c]]` → `a`.
pub fn link_target(raw: &str) -> String {
    let target = raw.split('|').next().unwrap_or(raw);
    target
        .split('#')
        .next()
        .unwrap_or(target)
        .trim()
        .to_string()
}

/// Plain text of one Markdown line: links become their text, and the inline marks go.
pub fn plain_text(line: &str) -> String {
    let text = wikilink_re().replace_all(line, |caps: &regex::Captures| {
        caps.get(2)
            .or(caps.get(1))
            .map(|m| m.as_str().trim().to_string())
            .unwrap_or_default()
    });
    let text = markdown_link_re().replace_all(&text, "$1");
    let text = text.trim_start_matches(|c: char| {
        c == '-' || c == '*' || c == '>' || c == '#' || c.is_whitespace()
    });
    text.replace("**", "")
        .replace('`', "")
        .replace("__", "")
        .trim()
        .to_string()
}

fn truncate(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        input.to_string()
    } else {
        format!(
            "{}…",
            input.chars().take(max).collect::<String>().trim_end()
        )
    }
}

/// The first paragraph of the body, as plain text. Headings, code and tables are skipped.
pub fn excerpt(body: &str) -> String {
    let mut lines = Vec::new();
    let mut in_code = false;
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || trimmed.starts_with('#') || trimmed.starts_with('|') {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        if trimmed.is_empty() {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        lines.push(plain_text(trimmed));
    }
    truncate(&lines.join(" "), TEXT_MAX)
}

fn modified(path: &Path) -> Option<String> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    Some(
        DateTime::<Local>::from(time)
            .format("%Y-%m-%dT%H:%M")
            .to_string(),
    )
}

/// The newest log line that names the file: its path under the kit, or its file name.
fn last_log_change<'a>(
    log: &'a [LogEntry],
    kit_relative: &str,
    file_name: &str,
) -> Option<&'a LogEntry> {
    let path = kit_relative.to_lowercase();
    let name = file_name.to_lowercase();
    log.iter().find(|entry| {
        let text = format!(
            "{} {}",
            entry.target.as_deref().unwrap_or(""),
            entry.message
        )
        .to_lowercase();
        text.contains(&path) || text.contains(&name)
    })
}

struct Source {
    document: WikiDocument,
    body: String,
}

pub fn build_wiki_overview(root: &Path) -> WikiOverview {
    let kit = root.join(KIT_DIR);
    if !kit.is_dir() {
        return WikiOverview::default();
    }
    let log = lmbrain_core::log_read(root, Some(usize::MAX));
    let mut sources: Vec<Source> = Vec::new();

    for file in wiki_content_files(&kit) {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        let kit_relative = file
            .strip_prefix(&kit)
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let file_name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let parsed = parser::parse_markdown_file(&file.to_string_lossy(), &content);
        let change = last_log_change(&log, &kit_relative, &file_name);
        let mut links: Vec<String> = parsed
            .wikilinks
            .iter()
            .map(|raw| link_target(raw))
            .filter(|t| !t.is_empty())
            .collect();
        links.dedup();
        sources.push(Source {
            document: WikiDocument {
                path: format!("{KIT_DIR}/{kit_relative}"),
                name: file_name.trim_end_matches(".md").to_string(),
                folder: kit_relative
                    .rsplit_once('/')
                    .map(|(folder, _)| folder.to_string())
                    .unwrap_or_default(),
                modified: modified(&file),
                changed_by: change.map(|entry| entry.by.clone()),
                changed_at: change.map(|entry| entry.timestamp.clone()),
                excerpt: excerpt(&parsed.body),
                words: content.split_whitespace().count(),
                links,
                backlinks: Vec::new(),
            },
            body: parsed.body,
        });
    }

    // A wikilink names a document by its file name, without `.md`.
    let by_name: HashMap<String, usize> = sources
        .iter()
        .enumerate()
        .map(|(index, source)| (source.document.name.to_lowercase(), index))
        .collect();
    let mut backlinks: Vec<Vec<WikiBacklink>> = vec![Vec::new(); sources.len()];
    for (index, source) in sources.iter().enumerate() {
        let mut seen = std::collections::HashSet::new();
        for line in source.body.lines() {
            for caps in wikilink_re().captures_iter(line) {
                let target = caps[1].trim().trim_end_matches(".md").to_lowercase();
                let Some(&target_index) = by_name.get(&target) else {
                    continue;
                };
                if target_index == index || !seen.insert(target_index) {
                    continue;
                }
                backlinks[target_index].push(WikiBacklink {
                    source: source.document.path.clone(),
                    source_name: source.document.name.clone(),
                    sentence: truncate(&plain_text(line.trim()), TEXT_MAX),
                });
            }
        }
    }

    let mut documents: Vec<WikiDocument> = sources
        .into_iter()
        .zip(backlinks)
        .map(|(source, backlinks)| WikiDocument {
            backlinks,
            ..source.document
        })
        .collect();
    // Newest first: the landing page shows the recent changes.
    documents.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    WikiOverview { documents }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_target_drops_the_alias_and_the_heading() {
        assert_eq!(
            link_target("architecture#Request flow|the flow"),
            "architecture"
        );
        assert_eq!(link_target(" glossary "), "glossary");
    }

    #[test]
    fn the_excerpt_is_the_first_paragraph_as_plain_text() {
        let body = "# Title\n\n```\ncode\n```\n\nAtlas is a **Fastify** service. See [[codebase-map|the map]]\nand [docs](https://x).\n\nSecond paragraph.";
        assert_eq!(
            excerpt(body),
            "Atlas is a Fastify service. See the map and docs."
        );
    }

    #[test]
    fn the_overview_has_backlinks_with_their_sentence_and_the_log_change() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        fs::create_dir_all(kit.join("knowledge")).unwrap();
        fs::write(kit.join("knowledge/architecture.md"), "# Architecture\n\nOne service. See [[glossary]] for the words.\n\nAlso [[glossary|terms]] again.\n").unwrap();
        fs::write(
            kit.join("knowledge/glossary.md"),
            "# Glossary\n\nThe words of the project.\n",
        )
        .unwrap();
        fs::write(
            kit.join("PROJECT.md"),
            "# Project\n\nRead [[architecture#Request flow]] first.\n",
        )
        .unwrap();
        fs::write(
            kit.join("LOG.md"),
            "# Log\n\n2026-09-03T10:00 | by:operator | - | note | read glossary.md\n2026-09-04T10:00 | by:lead | - | knowledge | updated knowledge/architecture.md\n",
        )
        .unwrap();

        let overview = build_wiki_overview(dir.path());
        let find = |name: &str| overview.documents.iter().find(|d| d.name == name).unwrap();

        let glossary = find("glossary");
        assert_eq!(glossary.path, ".lmbrain-lite/knowledge/glossary.md");
        assert_eq!(glossary.folder, "knowledge");
        assert_eq!(glossary.excerpt, "The words of the project.");
        assert_eq!(
            glossary.backlinks.len(),
            1,
            "one backlink for each source document"
        );
        assert_eq!(glossary.backlinks[0].source_name, "architecture");
        assert_eq!(
            glossary.backlinks[0].sentence,
            "One service. See glossary for the words."
        );
        assert_eq!(glossary.changed_by.as_deref(), Some("operator"));

        let architecture = find("architecture");
        assert_eq!(architecture.links, vec!["glossary"]);
        assert_eq!(architecture.backlinks[0].source_name, "PROJECT");
        assert_eq!(architecture.changed_by.as_deref(), Some("lead"));
        assert_eq!(architecture.changed_at.as_deref(), Some("2026-09-04T10:00"));
        assert!(architecture.modified.is_some());
        assert!(find("PROJECT").folder.is_empty());
    }

    #[test]
    fn a_workspace_without_kit_has_no_documents() {
        let dir = tempfile::tempdir().unwrap();
        assert!(build_wiki_overview(dir.path()).documents.is_empty());
    }
}
