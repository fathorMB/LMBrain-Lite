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
