use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DesignMockup {
    pub id: String,
    pub name: String,
    pub path: String,
    pub entry_path: String,
    pub kind: DesignMockupKind,
    /// The age of the last change, for example `2d 3h 10m ago`.
    pub modified: Option<String>,
    /// The time of the last change of a file of the mockup, in RFC 3339.
    pub modified_at: Option<String>,
    #[ts(type = "number")]
    pub size: u64,
    pub file_count: u32,
    pub summary: Option<String>,
    pub manifest_title: Option<String>,
    pub manifest_description: Option<String>,
    /// The manifest `group`: mockups with the same group are variants of one decision.
    pub group: Option<String>,
    /// The colour themes that the mockup supports: `light`, `dark`, or none.
    pub themes: Vec<String>,
    pub has_manifest: bool,
    pub has_readme: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
pub enum DesignMockupKind {
    #[serde(rename = "package")]
    Package,
    #[serde(rename = "html-file")]
    HtmlFile,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DesignMockupHtml {
    pub path: String,
    pub content: String,
}

/// The metadata panel of one mockup: the manifest, the README and the files.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DesignMockupDetails {
    pub path: String,
    /// The manifest as formatted JSON, or the raw text when it is not valid JSON.
    pub manifest: Option<String>,
    pub manifest_valid: bool,
    pub readme: Option<String>,
    pub files: Vec<DesignMockupFile>,
    /// True when the package has more files than `files` shows.
    pub files_truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DesignMockupFile {
    /// The path relative to the mockup folder.
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
}
