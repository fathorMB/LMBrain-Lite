//! Read-only consistency checks over the `.lmbrain-lite/` directory.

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

    let roadmap = lite::read_roadmap(root);
    out.extend(roadmap.diagnostics.iter().cloned());

    for memory in crate::memory::list_memories(root)
        .into_iter()
        .filter(|memory| memory.malformed)
    {
        out.push(diagnostic(
            "memory-malformed",
            DiagnosticSeverity::Warning,
            Some(memory.id),
            Some(memory.path),
            "Project memory cannot be parsed or contains unsafe persisted evidence.",
            "Repair the memory document; malformed records remain visible but cannot be updated.",
            DiagnosticFixability::Manual,
        ));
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
