use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WikiNode {
    pub name: String,
    pub path: String,
    pub kind: WikiNodeKind,
    pub children: Vec<WikiNode>,
    pub count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
pub enum WikiNodeKind {
    #[serde(rename = "file")]
    File,
    #[serde(rename = "folder")]
    Folder,
    #[serde(rename = "knowledge")]
    Knowledge,
    #[serde(rename = "milestones")]
    Milestones,
    #[serde(rename = "skills")]
    Skills,
    #[serde(rename = "reports")]
    Reports,
    #[serde(rename = "dreams")]
    Dreams,
    #[serde(rename = "memory")]
    Memory,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WikiPage {
    pub path: String,
    pub name: String,
    pub content_html: String,
    pub frontmatter: std::collections::HashMap<String, String>,
    pub wikilinks: Vec<String>,
    pub backlinks: Vec<String>,
    pub updated: Option<String>,
    pub word_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct WikiTree {
    pub root: WikiNode,
}

/// One document of the wiki for the landing page and the link preview (#41).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
pub struct WikiDocument {
    /// The path from the workspace root, as in the tree: `.lmbrain-lite/knowledge/x.md`.
    pub path: String,
    /// The file name without `.md`: the name that a wikilink uses.
    pub name: String,
    /// The folder under the kit, empty for a root document.
    pub folder: String,
    /// The modification time of the file, local `YYYY-MM-DDTHH:MM`.
    pub modified: Option<String>,
    /// The author and time of the newest log line that names the file.
    pub changed_by: Option<String>,
    pub changed_at: Option<String>,
    /// The first paragraph, as plain text.
    pub excerpt: String,
    pub words: usize,
    /// The wikilink targets of the document, without alias and heading.
    pub links: Vec<String>,
    pub backlinks: Vec<WikiBacklink>,
}

/// A document that links to another one, with the sentence of the link.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
pub struct WikiBacklink {
    pub source: String,
    pub source_name: String,
    pub sentence: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
pub struct WikiOverview {
    /// Newest first.
    pub documents: Vec<WikiDocument>,
}
