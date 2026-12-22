//! Read-only consistency checks over the `.lmbrain-lite/` directory.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::lite::{self, KIT_DIR};

pub const DIAGNOSTIC_SCHEMA_VERSION: &str = "1";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
pub enum DiagnosticFixability {
    Manual,
    GovernedMutation,
    ReadOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct Diagnostic {
    pub schema_version: String,
    pub id: String,
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub artifact_id: Option<String>,
    pub path: Option<String>,
    pub message: String,
    pub next_action: String,
    pub fixability: DiagnosticFixability,
}

pub(crate) fn diagnostic(
    code: &str,
    severity: DiagnosticSeverity,
    artifact_id: Option<String>,
    path: Option<String>,
    message: impl Into<String>,
    next_action: &str,
    fixability: DiagnosticFixability,
) -> Diagnostic {
    let suffix = artifact_id
        .clone()
        .or_else(|| path.clone())
        .unwrap_or_else(|| "workspace".into());
    Diagnostic {
        schema_version: DIAGNOSTIC_SCHEMA_VERSION.into(),
        id: format!("DIAG-{code}-{suffix}"),
        code: code.into(),
        severity,
        artifact_id,
        path,
        message: message.into(),
        next_action: next_action.into(),
        fixability,
    }
}

/// Build every diagnostic for the workspace. Never mutates files.
pub fn build_diagnostics(root: &Path) -> Vec<Diagnostic> {
    let kit = root.join(KIT_DIR);
    let mut out = Vec::new();

    if !kit.is_dir() {
        out.push(diagnostic(
            "workspace-missing",
            DiagnosticSeverity::Error,
            None,
            Some(KIT_DIR.into()),
            format!("No {KIT_DIR} directory found"),
            "Initialize the LMBrain Lite kit in this workspace.",
            DiagnosticFixability::GovernedMutation,
        ));
        return out;
    }

    for (file, code, severity, action) in [
        (
            "VERSION",
            "version-missing",
            DiagnosticSeverity::Warning,
            "Restore the kit VERSION file.",
        ),
        (
            "AGENT.md",
            "agent-contract-missing",
            DiagnosticSeverity::Warning,
            "Restore AGENT.md so agents know the rules.",
        ),
        (
            "PROJECT.md",
            "project-missing",
            DiagnosticSeverity::Info,
            "Describe the project in PROJECT.md.",
        ),
    ] {
        if !kit.join(file).is_file() {
            out.push(diagnostic(
                code,
                severity,
                None,
                Some(format!("{KIT_DIR}/{file}")),
                format!("Missing {file}"),
                action,
                DiagnosticFixability::Manual,
            ));
        }
    }

    if !crate::code_index::index_present(root) {
        out.push(diagnostic(
            "code-index-missing",
            DiagnosticSeverity::Info,
            None,
            Some(crate::code_index::INDEX_DB.into()),
            "The project has no code index. The tokensave tools can be absent.",
            "Read files directly. The LMBrain Lite app builds the index; do not run tokensave init.",
            DiagnosticFixability::Manual,
        ));
    }

    let roadmap = lite::read_roadmap(root);
    out.extend(roadmap.diagnostics.iter().cloned());
    for key in lite::log_correction_problems(root) {
        out.push(diagnostic(
            "log-correction-unresolved",
            DiagnosticSeverity::Warning,
            None,
            Some(lite::LOG_PATH.into()),
            format!("A log correction points to {key}, but no single line has this key. The correction does not apply."),
            "Write the correction again with lite_log and corrects.",
            DiagnosticFixability::GovernedMutation,
        ));
    }
    for path in crate::look_review::read_review_files(root).1 {
        out.push(diagnostic(
            "look-review-unreadable",
            DiagnosticSeverity::Warning,
            None,
            Some(path.clone()),
            format!("The visual review {path} cannot be read. The app does not show it."),
            "Correct the JSON of the file, for example after a merge conflict, or restore it from git.",
            DiagnosticFixability::Manual,
        ));
    }
    if lite::roadmap_is_stale(root) {
        out.push(diagnostic(
            "roadmap-stale",
            DiagnosticSeverity::Warning,
            None,
            Some(lite::ROADMAP_PATH.into()),
            "ROADMAP.md does not agree with the milestone files. A merge can keep an old copy.",
            "Run lite_roadmap_regenerate. Do not edit ROADMAP.md by hand.",
            DiagnosticFixability::GovernedMutation,
        ));
    }
    out.extend(crate::codebase::codebase_diagnostics(root));

    let memories = crate::memory::list_memories(root);
    let mut identities: BTreeMap<String, Vec<&crate::memory::ProjectMemory>> = BTreeMap::new();
    for memory in &memories {
        if let Some(remote) = memory.remote_url.as_ref() {
            identities
                .entry(format!("remote:{remote}"))
                .or_default()
                .push(memory);
        } else if let Ok(path) = std::path::Path::new(&memory.repository_path).canonicalize() {
            identities
                .entry(format!("path:{}", crate::path::clean_path(&path).display()))
                .or_default()
                .push(memory);
        }
    }
    for (identity, records) in identities
        .into_iter()
        .filter(|(_, records)| records.len() > 1)
    {
        let ids = records
            .iter()
            .map(|memory| memory.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        out.push(diagnostic(
            "memory-identity-duplicate",
            DiagnosticSeverity::Warning,
            None,
            None,
            format!("Project memories {ids} share repository identity {identity}"),
            "Consolidate duplicate records before updating either repository memory.",
            DiagnosticFixability::Manual,
        ));
    }
    for memory in memories.into_iter().filter(|memory| memory.malformed) {
        out.push(diagnostic(
            "memory-malformed",
            DiagnosticSeverity::Warning,
            Some(memory.id.clone()),
            Some(memory.path.clone()),
            "Project memory cannot be parsed or contains unsafe persisted evidence.",
            "Repair the memory document; malformed records remain visible but cannot be updated.",
            DiagnosticFixability::Manual,
        ));
        if memory.encounters.iter().any(|encounter| {
            encounter.evidence.iter().any(|evidence| {
                !evidence.path.trim().is_empty()
                    && (!crate::memory::valid_stored_evidence(&evidence.path)
                        || evidence.note.trim().is_empty())
            })
        }) {
            out.push(diagnostic(
                "memory-evidence-invalid",
                DiagnosticSeverity::Warning,
                Some(memory.id),
                Some(memory.path),
                "Project memory contains invalid persisted evidence.",
                "Repair evidence paths and notes so they stay inside the remembered repository.",
                DiagnosticFixability::Manual,
            ));
        }
    }

    if let Err(error) = crate::kit_feedback::read_kit_feedback(root) {
        out.push(diagnostic(
            "kit-feedback-invalid",
            DiagnosticSeverity::Warning,
            None,
            Some(crate::kit_feedback::KIT_FEEDBACK_REPORT_PATH.into()),
            format!("Kit feedback report cannot be parsed: {error}"),
            "Repair the report frontmatter or remove the malformed note.",
            DiagnosticFixability::Manual,
        ));
    }

    out.sort_by(|a, b| b.severity.cmp(&a.severity).then_with(|| a.id.cmp(&b.id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_index_missing_follows_the_index_database() {
        let root = std::env::temp_dir().join(format!(
            "lmbrain-diagnostics-code-index-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(KIT_DIR)).unwrap();
        let has = |root: &Path| {
            build_diagnostics(root)
                .iter()
                .any(|diagnostic| diagnostic.code == "code-index-missing")
        };
        assert!(has(&root));
        std::fs::create_dir_all(root.join(crate::code_index::INDEX_DIR)).unwrap();
        std::fs::write(root.join(crate::code_index::INDEX_DB), b"db").unwrap();
        assert!(!has(&root));
        let _ = std::fs::remove_dir_all(&root);
    }
}
