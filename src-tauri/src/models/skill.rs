use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Markdown runbook under `.lmbrain-lite/skills/`. Displayed, never executed.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct Skill {
    pub id: String,
    pub title: String,
    /// Free text from frontmatter; defaults to `active`.
    pub status: String,
    pub kind: Option<String>,
    pub risk: Option<String>,
    pub applies_to: Vec<String>,
    pub commands: Vec<String>,
    pub tags: Vec<String>,
    pub body: String,
    pub path: String,
    pub updated: Option<String>,
    pub malformed: bool,
}
