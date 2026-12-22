//! The configuration that the lead keeps (`codebase/areas.json`) and the
//! rules that put each file in a category and in a product area.

use std::path::Path;

use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The configuration file, relative to the workspace root.
pub const AREAS_PATH: &str = ".lmbrain-lite/codebase/areas.json";

/// The id of the pseudo-area that holds the files with no area.
pub const UNMAPPED_AREA: &str = "unmapped";

const DEFAULT_COUPLING_MAX_COMMIT_FILES: u32 = 30;

fn default_schema_version() -> u32 {
    super::SCHEMA_VERSION
}

fn default_coupling_max_commit_files() -> u32 {
    DEFAULT_COUPLING_MAX_COMMIT_FILES
}

/// One product area. The first area with a matching pattern wins.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeAreaDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub patterns: Vec<String>,
}

/// Glob patterns for explicit category rules. Production overrides are
/// evaluated before the other categories.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeCategoryPatterns {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub prod: Option<Vec<String>>,
    /// Data files that the language does not show (#112).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub data: Option<Vec<String>>,
    #[serde(default)]
    pub spike: Vec<String>,
    #[serde(default)]
    pub tooling: Vec<String>,
    #[serde(default)]
    pub docs: Vec<String>,
}

/// One more test counter: a regular expression that is applied to each line
/// of the files that match `glob`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeTestCounter {
    pub glob: String,
    pub pattern: String,
}

/// The content of `codebase/areas.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct CodeAreasConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub areas: Vec<CodeAreaDef>,
    #[serde(default)]
    pub categories: CodeCategoryPatterns,
    /// More test-file patterns, on top of the general rules.
    #[serde(default)]
    pub test_patterns: Vec<String>,
    #[serde(default)]
    pub test_counters: Vec<CodeTestCounter>,
    /// Files that the snapshot does not count.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// A commit with more files than this number is ignored for the change
    /// coupling.
    #[serde(default = "default_coupling_max_commit_files")]
    pub coupling_max_commit_files: u32,
}

impl Default for CodeAreasConfig {
    fn default() -> Self {
        Self {
            schema_version: super::SCHEMA_VERSION,
            areas: Vec::new(),
            categories: CodeCategoryPatterns::default(),
            test_patterns: Vec::new(),
            test_counters: Vec::new(),
            exclude: Vec::new(),
            coupling_max_commit_files: DEFAULT_COUPLING_MAX_COMMIT_FILES,
        }
    }
}

impl CodeAreasConfig {
    /// The text of an empty configuration, as the kit writes it.
    pub fn empty_text() -> String {
        let mut text = serde_json::to_string_pretty(&Self::default()).expect("plain data");
        text.push('\n');
        text
    }

    /// The identity of the rules that decide the area and the category of a
    /// file. White space and the coupling threshold do not change it.
    pub fn hash(&self) -> String {
        let identity = serde_json::json!({
            "areas": self.areas,
            "categories": self.categories,
            "test_patterns": self.test_patterns,
            "test_counters": self.test_counters,
            "exclude": self.exclude,
        });
        let mut hasher = Sha256::new();
        hasher.update(identity.to_string().as_bytes());
        format!("{:x}", hasher.finalize())[..16].to_string()
    }
}

/// Read `codebase/areas.json`. A missing file gives the empty configuration.
pub fn load_areas(root: &Path) -> Result<CodeAreasConfig, String> {
    let path = root.join(AREAS_PATH);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(CodeAreasConfig::default())
        }
        Err(error) => return Err(format!("cannot read {AREAS_PATH}: {error}")),
    };
    let config: CodeAreasConfig = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("{AREAS_PATH} is not valid: {error}"))?;
    Classifier::new(&config)?;
    Ok(config)
}

/// The category of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Prod,
    Test,
    Spike,
    Tooling,
    Docs,
    /// Data formats, for example JSON. They are not code (#112).
    Data,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Prod => "prod",
            Category::Test => "test",
            Category::Spike => "spike",
            Category::Tooling => "tooling",
            Category::Docs => "docs",
            Category::Data => "data",
        }
    }
}

/// Convert a glob pattern to a regular expression on a `/` path. `**`
/// matches any number of folders, `*` matches a part of one name, `?`
/// matches one character, and a pattern that ends with `/` matches all the
/// files below that folder.
pub fn glob_to_regex(pattern: &str) -> Result<Regex, String> {
    let mut normalized = pattern.trim().replace('\\', "/");
    if let Some(stripped) = normalized.strip_prefix("./") {
        normalized = stripped.to_string();
    }
    if normalized.ends_with('/') {
        normalized.push_str("**");
    }
    let chars: Vec<char> = normalized.chars().collect();
    let mut out = String::from("^");
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '*' if chars.get(index + 1) == Some(&'*') => {
                if chars.get(index + 2) == Some(&'/') {
                    out.push_str("(?:.*/)?");
                    index += 3;
                } else {
                    out.push_str(".*");
                    index += 2;
                }
                continue;
            }
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            other => out.push_str(&regex::escape(&other.to_string())),
        }
        index += 1;
    }
    out.push('$');
    Regex::new(&out).map_err(|error| format!("bad pattern `{pattern}`: {error}"))
}

fn globs(patterns: &[String]) -> Result<Vec<Regex>, String> {
    patterns
        .iter()
        .map(|pattern| glob_to_regex(pattern))
        .collect()
}

fn any(list: &[Regex], path: &str) -> bool {
    list.iter().any(|regex| regex.is_match(path))
}

/// Languages of build and automation scripts.
const TOOLING_LANGUAGES: &[&str] = &[
    "Shell",
    "BASH",
    "Zsh",
    "Fish",
    "Batch",
    "PowerShell",
    "Makefile",
    "Dockerfile",
    "CMake",
];
/// Folders of build and automation scripts.
const TOOLING_DIRS: &[&str] = &["scripts", "tools", ".github", ".circleci", "ci"];

/// Languages that are prose, not code.
const DOC_LANGUAGES: &[&str] = &[
    "Markdown",
    "Plain Text",
    "ReStructuredText",
    "AsciiDoc",
    "Org",
    "MDX",
    "Typst",
    "TeX",
];

/// Languages that hold data or settings, not code. `tokei` gives the names.
const DATA_LANGUAGES: &[&str] = &[
    "JSON",
    "YAML",
    "TOML",
    "INI",
    "XML",
    ".NET Resource",
    "Rusty Object Notation",
    "Edn",
    "PO File",
    // JSON files with a different extension.
    "Unreal Project",
    "Unreal Plugin",
];

/// The compiled configuration.
pub struct Classifier {
    areas: Vec<(String, Vec<Regex>)>,
    prod: Vec<Regex>,
    spike: Vec<Regex>,
    tooling: Vec<Regex>,
    docs: Vec<Regex>,
    data: Vec<Regex>,
    tests: Vec<Regex>,
    exclude: Vec<Regex>,
    counters: Vec<(Regex, Regex)>,
}

impl Classifier {
    pub fn new(config: &CodeAreasConfig) -> Result<Self, String> {
        let mut areas = Vec::new();
        for area in &config.areas {
            if area.id.trim().is_empty() {
                return Err("an area has no id".into());
            }
            if area.id == UNMAPPED_AREA {
                return Err(format!("the area id `{UNMAPPED_AREA}` is reserved"));
            }
            if areas.iter().any(|(id, _)| id == &area.id) {
                return Err(format!("the area id `{}` is used two times", area.id));
            }
            areas.push((area.id.clone(), globs(&area.patterns)?));
        }
        let mut counters = Vec::new();
        for counter in &config.test_counters {
            let pattern = Regex::new(&counter.pattern)
                .map_err(|error| format!("bad test counter `{}`: {error}", counter.pattern))?;
            counters.push((glob_to_regex(&counter.glob)?, pattern));
        }
        Ok(Self {
            areas,
            prod: globs(config.categories.prod.as_deref().unwrap_or_default())?,
            spike: globs(&config.categories.spike)?,
            tooling: globs(&config.categories.tooling)?,
            docs: globs(&config.categories.docs)?,
            data: globs(config.categories.data.as_deref().unwrap_or_default())?,
            tests: globs(&config.test_patterns)?,
            exclude: globs(&config.exclude)?,
            counters,
        })
    }

    pub fn is_excluded(&self, path: &str) -> bool {
        any(&self.exclude, path)
    }

    /// The category of a file. `language` is the tokei name of its language.
    pub fn category(&self, path: &str, language: &str) -> Category {
        if any(&self.prod, path) {
            return Category::Prod;
        }
        if any(&self.spike, path) {
            return Category::Spike;
        }
        if any(&self.data, path) {
            return Category::Data;
        }
        if any(&self.docs, path)
            || DOC_LANGUAGES.contains(&language)
            || path.split('/').rev().skip(1).any(|segment| {
                matches!(
                    segment.to_ascii_lowercase().as_str(),
                    "docs" | "doc" | "documentation"
                )
            })
        {
            return Category::Docs;
        }
        if any(&self.tooling, path)
            || TOOLING_LANGUAGES.contains(&language)
            || path
                .split('/')
                .rev()
                .skip(1)
                .any(|segment| TOOLING_DIRS.contains(&segment))
        {
            return Category::Tooling;
        }
        if DATA_LANGUAGES.contains(&language) {
            return Category::Data;
        }
        if any(&self.tests, path) || is_test_path(path) {
            return Category::Test;
        }
        Category::Prod
    }

    /// The id of the first area that matches, if any.
    pub fn area(&self, path: &str) -> Option<&str> {
        self.areas
            .iter()
            .find(|(_, patterns)| any(patterns, path))
            .map(|(id, _)| id.as_str())
    }

    /// The test cases that the counters of the configuration find.
    pub fn count_configured_tests(&self, path: &str, text: &str) -> u32 {
        self.counters
            .iter()
            .filter(|(glob, _)| glob.is_match(path))
            .map(|(_, pattern)| text.lines().filter(|line| pattern.is_match(line)).count() as u32)
            .sum()
    }
}

const TEST_DIRS: &[&str] = &["test", "tests", "__tests__", "spec", "specs", "e2e"];
const SCRIPT_EXTENSIONS: &[&str] = &[
    "js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts", "vue", "svelte",
];

/// The general rules for a test file: test folders and test-file names per
/// language.
pub fn is_test_path(path: &str) -> bool {
    let mut segments: Vec<&str> = path.split('/').collect();
    let Some(file) = segments.pop() else {
        return false;
    };
    for segment in &segments {
        let lower = segment.to_ascii_lowercase();
        if TEST_DIRS.contains(&lower.as_str())
            || lower.ends_with(".tests")
            || lower.ends_with(".test")
            || lower.ends_with("-tests")
            || lower.ends_with("_tests")
        {
            return true;
        }
    }
    let (stem, extension) = match file.rsplit_once('.') {
        Some((stem, extension)) => (stem, extension.to_ascii_lowercase()),
        None => (file, String::new()),
    };
    match extension.as_str() {
        "rs" => {
            stem == "test"
                || stem == "tests"
                || stem.starts_with("test_")
                || stem.starts_with("tests_")
                || stem.ends_with("_test")
                || stem.ends_with("_tests")
        }
        "py" => stem.starts_with("test_") || stem.ends_with("_test") || stem == "conftest",
        "go" => stem.ends_with("_test"),
        "java" | "kt" | "kts" | "cs" | "fs" | "vb" | "scala" | "groovy" | "swift" => {
            stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("Spec")
        }
        "rb" => stem.ends_with("_spec") || stem.ends_with("_test"),
        "php" => stem.ends_with("Test"),
        "dart" => stem.ends_with("_test"),
        extension if SCRIPT_EXTENSIONS.contains(&extension) => {
            let lower = stem.to_ascii_lowercase();
            lower.ends_with(".test")
                || lower.ends_with(".spec")
                || lower.ends_with("-test")
                || lower.ends_with("_test")
        }
        _ => false,
    }
}

/// The lines of a Rust file that are in an inline test module: a
/// `#[cfg(test)]` attribute, then a `mod name {` item, up to its closing
/// brace. The result has one flag for each line.
pub fn rust_test_lines(text: &str) -> Vec<bool> {
    static MODULE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let module = MODULE.get_or_init(|| {
        Regex::new(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{").expect("static regex")
    });
    let lines: Vec<&str> = text.lines().collect();
    let mut marked = vec![false; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        if !lines[index].trim_start().starts_with("#[cfg(test)]") {
            index += 1;
            continue;
        }
        let mut start = index + 1;
        while start < lines.len() {
            let trimmed = lines[start].trim();
            if trimmed.is_empty() || trimmed.starts_with("#[") || trimmed.starts_with("//") {
                start += 1;
            } else {
                break;
            }
        }
        if start >= lines.len() || !module.is_match(lines[start]) {
            index += 1;
            continue;
        }
        let mut depth: i64 = 0;
        let mut end = start;
        while end < lines.len() {
            depth += lines[end].matches('{').count() as i64;
            depth -= lines[end].matches('}').count() as i64;
            end += 1;
            if depth <= 0 {
                break;
            }
        }
        for flag in &mut marked[index..end] {
            *flag = true;
        }
        index = end;
    }
    marked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classifier(json: &str) -> Classifier {
        Classifier::new(&serde_json::from_str::<CodeAreasConfig>(json).unwrap()).unwrap()
    }

    #[test]
    fn a_glob_matches_folders_names_and_prefixes() {
        let deep = glob_to_regex("engine/src/text/**").unwrap();
        assert!(deep.is_match("engine/src/text/a.rs"));
        assert!(deep.is_match("engine/src/text/b/c.rs"));
        assert!(!deep.is_match("engine/src/textual.rs"));

        let any_folder = glob_to_regex("**/generated/*.ts").unwrap();
        assert!(any_folder.is_match("generated/a.ts"));
        assert!(any_folder.is_match("src/x/generated/a.ts"));
        assert!(!any_folder.is_match("src/generated/x/a.ts"));

        let name = glob_to_regex("app/src/table*.ts").unwrap();
        assert!(name.is_match("app/src/tablestyles.ts"));
        assert!(!name.is_match("app/src/sub/tables.ts"));

        assert!(glob_to_regex("spikes/").unwrap().is_match("spikes/a/b.rs"));
        assert!(glob_to_regex("a.b").unwrap().is_match("a.b"));
        assert!(!glob_to_regex("a.b").unwrap().is_match("axb"));
    }

    #[test]
    fn the_general_rules_find_test_files_of_each_language() {
        for path in [
            "engine/tests/layout.rs",
            "engine/src/text/tests_tables.rs",
            "engine/src/track_tests.rs",
            "src/__tests__/McpView.test.tsx",
            "src/lib/format.spec.ts",
            "pkg/test_parser.py",
            "pkg/parser_test.py",
            "pkg/conftest.py",
            "internal/store/store_test.go",
            "src/test/java/com/acme/OrderServiceTest.java",
            "Acme.Orders.Tests/OrderTotals.cs",
            "src/Acme/OrderTests.cs",
            "spec/models/user_spec.rb",
        ] {
            assert!(is_test_path(path), "{path} is a test file");
        }
        for path in [
            "engine/src/table.rs",
            "src/lib/commands.ts",
            "pkg/parser.py",
            "src/latest.rs",
            "src/contest.py",
            "internal/store/store.go",
            "src/Acme/Order.cs",
            "src/attestation/verify.rs",
        ] {
            assert!(!is_test_path(path), "{path} is not a test file");
        }
    }

    #[test]
    fn the_category_order_is_spike_docs_tooling_test_prod() {
        let classifier = classifier(
            r#"{"categories":{"spike":["spikes/**"],"tooling":["scripts/**","**/*.nsh"],"docs":["manual/**"]},
                "test_patterns":["**/checks/*.rs"]}"#,
        );
        assert_eq!(
            classifier.category("spikes/tests/a.rs", "Rust"),
            Category::Spike
        );
        assert_eq!(
            classifier.category("spikes/README.md", "Markdown"),
            Category::Spike
        );
        assert_eq!(classifier.category("README.md", "Markdown"), Category::Docs);
        assert_eq!(
            classifier.category("docs/build.py", "Python"),
            Category::Docs
        );
        assert_eq!(
            classifier.category("manual/index.html", "HTML"),
            Category::Docs
        );
        assert_eq!(
            classifier.category("scripts/tests/run.py", "Python"),
            Category::Tooling
        );
        assert_eq!(
            classifier.category("installer/setup.nsh", "NSIS"),
            Category::Tooling
        );
        assert_eq!(
            classifier.category(".github/workflows/ci.yml", "YAML"),
            Category::Tooling
        );
        assert_eq!(
            classifier.category("engine/checks/a.rs", "Rust"),
            Category::Test
        );
        assert_eq!(
            classifier.category("engine/tests/a.rs", "Rust"),
            Category::Test
        );
        assert_eq!(
            classifier.category("engine/src/a.rs", "Rust"),
            Category::Prod
        );
        // A folder named `docs` makes a file a document, but a file named
        // `docs.rs` is code.
        assert_eq!(classifier.category("src/docs.rs", "Rust"), Category::Prod);
    }

    #[test]
    fn production_overrides_all_category_rules() {
        let configured = classifier(
            r#"{
            "categories":{"prod":["game/**"],"spike":["game/**"],
                          "docs":["game/**"],"tooling":["game/**"]},
            "test_patterns":["game/**"], "exclude":["game/scripts/generated/**"]
        }"#,
        );
        for (path, language) in [
            ("game/scripts/player.gd", "GDScript"),
            ("game/docs/readme.md", "Markdown"),
            ("game/tests/build.sh", "Shell"),
        ] {
            assert_eq!(
                configured.category(path, language),
                Category::Prod,
                "{path}"
            );
        }
        assert!(configured.is_excluded("game/scripts/generated/code.gd"));
        assert_eq!(
            configured.category("scripts/build.sh", "Shell"),
            Category::Tooling
        );
        assert_eq!(
            classifier(r#"{}"#).category("game/scripts/player.gd", "GDScript"),
            Category::Tooling
        );
    }

    /// #112: a data file is not code, also in a test folder.
    #[test]
    fn data_files_have_their_own_category() {
        let default = classifier("{}");
        for (path, language) in [
            ("Tests/Data/city.json", "JSON"),
            ("package.json", "JSON"),
            ("engine/Cargo.toml", "TOML"),
            ("Config/DefaultEngine.ini", "INI"),
            ("Game.uproject", "Unreal Project"),
            ("Plugins/Sea/Sea.uplugin", "Unreal Plugin"),
        ] {
            assert_eq!(default.category(path, language), Category::Data, "{path}");
        }
        // The documentation and tooling rules come before the data languages.
        assert_eq!(default.category("docs/api.json", "JSON"), Category::Docs);
        assert_eq!(
            default.category(".github/workflows/ci.yml", "YAML"),
            Category::Tooling
        );

        let configured = classifier(
            r#"{"categories":{"prod":["game/levels/**"],"data":["game/tables/**","tools/seed/**"]}}"#,
        );
        assert_eq!(
            configured.category("game/levels/one.json", "JSON"),
            Category::Prod
        );
        assert_eq!(
            configured.category("game/tables/items.rs", "Rust"),
            Category::Data
        );
        assert_eq!(
            configured.category("tools/seed/users.sql", "SQL"),
            Category::Data
        );
    }

    /// An area map without `categories.data` keeps its identity, thus the
    /// history of an earlier version does not become old.
    #[test]
    fn the_data_key_changes_the_identity_only_when_it_is_there() {
        let hash = |text: &str| {
            serde_json::from_str::<CodeAreasConfig>(text)
                .unwrap()
                .hash()
        };
        assert!(!CodeAreasConfig::empty_text().contains("data"));
        assert_ne!(hash("{}"), hash(r#"{"categories":{"data":["a/**"]}}"#));
    }

    #[test]
    fn the_first_area_with_a_matching_pattern_wins() {
        let classifier = classifier(
            r#"{"areas":[
                {"id":"tables","name":"Tables","patterns":["engine/src/table.rs","engine/src/text/table_flow.rs"]},
                {"id":"text","name":"Text","patterns":["engine/src/text/**"]}]}"#,
        );
        assert_eq!(
            classifier.area("engine/src/text/table_flow.rs"),
            Some("tables")
        );
        assert_eq!(classifier.area("engine/src/text/shape.rs"), Some("text"));
        assert_eq!(classifier.area("engine/src/pdf.rs"), None);
    }

    #[test]
    fn a_bad_configuration_is_refused() {
        let parse = |json: &str| {
            Classifier::new(&serde_json::from_str::<CodeAreasConfig>(json).unwrap()).err()
        };
        assert!(parse(r#"{"areas":[{"id":"a","name":"A"},{"id":"a","name":"B"}]}"#).is_some());
        assert!(parse(r#"{"areas":[{"id":"unmapped","name":"A"}]}"#).is_some());
        assert!(parse(r#"{"test_counters":[{"glob":"**/*.x","pattern":"("}]}"#).is_some());
        assert!(parse(r#"{"_comment":"free text","areas":[]}"#).is_none());
    }

    #[test]
    fn the_hash_changes_with_the_rules_and_not_with_the_threshold() {
        let base: CodeAreasConfig =
            serde_json::from_str(r#"{"areas":[{"id":"a","name":"A","patterns":["a/**"]}]}"#)
                .unwrap();
        let mut threshold = base.clone();
        threshold.coupling_max_commit_files = 5;
        let mut rules = base.clone();
        rules.areas[0].patterns.push("b/**".into());
        assert_eq!(base.hash(), threshold.hash());
        assert_ne!(base.hash(), rules.hash());
    }

    #[test]
    fn the_inline_test_module_of_a_rust_file_is_found() {
        let text = "pub fn a() {}\n\n#[cfg(test)]\n#[allow(dead_code)]\nmod tests {\n    #[test]\n    fn t() {\n        assert!(true);\n    }\n}\n\npub fn b() {}\n#[cfg(test)]\nmod external;\n";
        let marked = rust_test_lines(text);
        let lines: Vec<usize> = marked
            .iter()
            .enumerate()
            .filter(|(_, flag)| **flag)
            .map(|(index, _)| index)
            .collect();
        assert_eq!(lines, (2..=9).collect::<Vec<_>>());
    }
}
