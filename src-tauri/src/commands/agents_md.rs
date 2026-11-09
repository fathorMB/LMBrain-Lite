//! Scaffolds the LMBrain-managed pointer block in the repository's root
//! `AGENTS.md`, so any host that reads `AGENTS.md` natively finds the Lite
//! contract. User-authored content outside the block is preserved.

use std::path::{Path, PathBuf};

use crate::errors::AppError;

pub const AGENTS_BEGIN: &str = "<!-- lmbrain:begin -->";
pub const AGENTS_END: &str = "<!-- lmbrain:end -->";

/// Build a root `AGENTS.md` with a concise LMBrain-managed pointer block.
pub fn build_agents_md(existing: Option<&str>) -> String {
    let block = managed_agents_block();
    let existing = existing.unwrap_or_default();

    if let (Some(begin), Some(end)) = (existing.find(AGENTS_BEGIN), existing.find(AGENTS_END)) {
        let end = end + AGENTS_END.len();
        let mut content = String::new();
        content.push_str(existing[..begin].trim_end());
        if !content.is_empty() {
            content.push_str("\n\n");
        }
        content.push_str(&block);
        let suffix = existing[end..].trim_start();
        if !suffix.is_empty() {
            content.push_str("\n\n");
            content.push_str(suffix);
        }
        ensure_trailing_newline(content)
    } else if existing.trim().is_empty() {
        ensure_trailing_newline(block)
    } else {
        let mut content = existing.trim_end().to_string();
        content.push_str("\n\n");
        content.push_str(&block);
        ensure_trailing_newline(content)
    }
}

/// Write/refresh root `AGENTS.md`, preserving user-authored content outside the
/// LMBrain managed block.
pub fn scaffold_agents_md(root: &Path) -> Result<PathBuf, AppError> {
    let path = root.join("AGENTS.md");
    let existing = std::fs::read_to_string(&path).ok();
    let content = build_agents_md(existing.as_deref());
    write_if_changed(&path, existing.as_deref(), &content)?;
    Ok(path)
}

fn managed_agents_block() -> String {
    format!(
        "{AGENTS_BEGIN}\n# LMBrain Lite Agent Instructions\n\nRead `.lmbrain-lite/AGENT.md` first. It is the operating contract for the lead agent in this workspace. Start each session with the `lite_digest` MCP tool. Record the work with `lite_task_set` and `lite_log`. Do not edit `.lmbrain-lite/ROADMAP.md`: the app makes it from `.lmbrain-lite/milestones/`.\n\nLanguage (mandatory): {}\n{AGENTS_END}",
        lmbrain_core::writing::WRITING_RULES
    )
}

fn write_if_changed(path: &Path, existing: Option<&str>, content: &str) -> Result<(), AppError> {
    if existing == Some(content) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!(
        "{}.tmp",
        path.extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("tmp")
    ));
    std::fs::write(&temp, content)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn ensure_trailing_newline(mut content: String) -> String {
    if !content.ends_with('\n') {
        content.push('\n');
    }
    content
}

#[cfg(test)]
mod tests {
    use super::{build_agents_md, scaffold_agents_md};

    #[test]
    fn managed_agents_block_is_idempotent_and_preserves_user_text() {
        let first = build_agents_md(Some("# Team Notes\n\nKeep this."));
        let second = build_agents_md(Some(&first));
        assert_eq!(first, second);
        assert!(first.contains("# Team Notes"));
        assert!(first.contains(".lmbrain-lite/AGENT.md"));
    }

    #[test]
    fn scaffold_replaces_only_the_managed_block() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "Intro\n\n<!-- lmbrain:begin -->\nold block\n<!-- lmbrain:end -->\n\nOutro\n",
        )
        .unwrap();
        scaffold_agents_md(dir.path()).unwrap();
        let content = std::fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        assert!(content.starts_with("Intro\n\n<!-- lmbrain:begin -->"));
        assert!(content.ends_with("<!-- lmbrain:end -->\n\nOutro\n"));
        assert!(!content.contains("old block"));
    }
}
