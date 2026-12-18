use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use chrono::Local;
use serde_json::{Map, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FrontmatterError {
    #[error("missing or malformed YAML frontmatter")]
    Malformed,
    #[error("missing or malformed YAML frontmatter: {0}")]
    Invalid(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct Document {
    pub frontmatter: String,
    pub body: String,
    pub newline: &'static str,
    fields: Map<String, Value>,
}

impl Document {
    pub fn parse(source: &str) -> Result<Self, FrontmatterError> {
        let newline = detect_newline(source);
        let (frontmatter, body) = split_frontmatter(source)?;
        let fields = parse_mapping(&frontmatter)?;

        Ok(Self {
            frontmatter,
            body,
            newline,
            fields,
        })
    }

    pub fn value(&self, key: &str) -> Option<String> {
        self.fields.get(key).and_then(value_as_string)
    }

    pub fn string_array(&self, key: &str) -> Vec<String> {
        self.fields
            .get(key)
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(value_as_string).collect())
            .unwrap_or_default()
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.fields.get(key).and_then(Value::as_bool)
    }

    pub fn fields(&self) -> HashMap<String, Value> {
        self.fields.clone().into_iter().collect()
    }

    pub fn object_array(&self, key: &str) -> Vec<Map<String, Value>> {
        self.fields
            .get(key)
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_object).cloned().collect())
            .unwrap_or_default()
    }

    /// Replaces only top-level scalar fields, retaining line order, comments, unrelated
    /// fields, and newline style.
    pub fn set(&mut self, key: &str, value: &str) {
        let scalar = yaml_scalar(value);
        let mut found = false;
        let mut depth = 0usize;
        let lines: Vec<String> = self
            .frontmatter
            .lines()
            .map(|line| {
                let indent = indent_width(line);
                let trimmed = line.trim_start();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    return line.to_string();
                }
                if indent == 0 {
                    depth = 0;
                }
                if !found
                    && depth == 0
                    && indent == 0
                    && top_level_key(trimmed).is_some_and(|candidate| candidate == key)
                {
                    found = true;
                    depth = if trimmed.ends_with(':')
                        || trimmed.ends_with(": |")
                        || trimmed.ends_with(": >")
                    {
                        1
                    } else {
                        0
                    };
                    format!("{key}: {scalar}")
                } else if found && depth > 0 && indent > 0 {
                    String::new()
                } else {
                    line.to_string()
                }
            })
            .filter(|line| !line.is_empty())
            .collect();

        self.frontmatter = lines.join(self.newline);
        if !found {
            if !self.frontmatter.is_empty() {
                self.frontmatter.push_str(self.newline);
            }
            self.frontmatter.push_str(&format!("{key}: {scalar}"));
        }
        self.fields
            .insert(key.to_string(), Value::String(value.to_string()));
    }

    pub fn append_activity(&mut self, action: &str) {
        let today = Local::now().format("%Y-%m-%d");
        if self.fields.contains_key("activity") {
            let lines = self.frontmatter.lines().collect::<Vec<_>>();
            let start = lines
                .iter()
                .position(|line| line.trim() == "activity:" || line.trim() == "activity: []");
            if let Some(start) = start {
                let line_trimmed = lines[start].trim();
                let end = lines
                    .iter()
                    .enumerate()
                    .skip(start + 1)
                    .find(|(_, line)| !line.trim().is_empty() && indent_width(line) == 0)
                    .map(|(index, _)| index)
                    .unwrap_or(lines.len());
                let mut output = Vec::new();
                if line_trimmed == "activity: []" {
                    output.extend(lines[..start].iter().map(|line| (*line).to_string()));
                    output.push("activity:".to_string());
                } else {
                    output.extend(lines[..end].iter().map(|line| (*line).to_string()));
                }
                output.push(format!("  - date: {today}"));
                output.push(format!("    action: {}", yaml_scalar(action)));
                if line_trimmed == "activity: []" {
                    output.extend(lines[start + 1..].iter().map(|line| (*line).to_string()));
                } else {
                    output.extend(lines[end..].iter().map(|line| (*line).to_string()));
                }
                self.frontmatter = output.join(self.newline);
            }
        } else {
            self.frontmatter.push_str(&format!(
                "{}activity:{}  - date: {}{}    action: {}",
                self.newline,
                self.newline,
                today,
                self.newline,
                yaml_scalar(action)
            ));
        }
        let item = serde_json::json!({
            "date": today.to_string(),
            "action": action,
        });
        if let Some(arr) = self
            .fields
            .entry("activity".to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
        {
            arr.push(item);
        }
    }

    pub fn append_object(
        &mut self,
        key: &str,
        fields: &[(String, Value)],
    ) -> Result<(), FrontmatterError> {
        match self.fields.get(key) {
            Some(Value::Array(items)) if items.iter().all(Value::is_object) => {}
            Some(Value::Array(items)) if items.is_empty() => {}
            Some(_) => {
                return Err(FrontmatterError::Invalid(format!(
                    "'{key}' must be an array of objects"
                )));
            }
            None => {}
        }

        let lines = self.frontmatter.lines().collect::<Vec<_>>();
        let start = lines.iter().position(|line| {
            indent_width(line) == 0
                && top_level_key(line.trim_start()).is_some_and(|candidate| candidate == key)
        });
        let rendered = render_object_item(fields);

        self.frontmatter = if let Some(start) = start {
            let end = lines
                .iter()
                .enumerate()
                .skip(start + 1)
                .find(|(_, line)| !line.trim().is_empty() && indent_width(line) == 0)
                .map(|(index, _)| index)
                .unwrap_or(lines.len());
            let mut output = lines[..start]
                .iter()
                .map(|line| (*line).to_string())
                .collect::<Vec<_>>();
            output.push(format!("{key}:"));
            if lines[start].trim_end().ends_with(':') {
                output.extend(lines[start + 1..end].iter().map(|line| (*line).to_string()));
            }
            output.extend(rendered);
            output.extend(lines[end..].iter().map(|line| (*line).to_string()));
            output.join(self.newline)
        } else {
            let mut output = self.frontmatter.clone();
            if !output.is_empty() {
                output.push_str(self.newline);
            }
            output.push_str(&format!("{key}:{}", self.newline));
            output.push_str(&rendered.join(self.newline));
            output
        };

        let object = fields.iter().cloned().collect::<Map<_, _>>();
        self.fields
            .entry(key.to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| {
                FrontmatterError::Invalid(format!("'{key}' must be an array of objects"))
            })?
            .push(Value::Object(object));
        Ok(())
    }

    pub fn render(&self) -> String {
        format!(
            "---{}{}{}---{}{}",
            self.newline, self.frontmatter, self.newline, self.newline, self.body
        )
    }
}

/// Outcome of a textual duplicate-key repair: the merged keys and, when a
/// merge happened, the full repaired source ready to be re-parsed.
#[derive(Debug, Clone)]
pub struct DuplicateKeyRepair {
    pub merged_keys: Vec<String>,
    pub repaired_source: Option<String>,
}

/// Merges duplicate top-level frontmatter keys produced by failed mutations
/// (e.g. the pre-4.0.2 duplicate `activity:` blocks) without requiring the
/// document to parse first. List-shaped duplicates are concatenated in file
/// order under the first occurrence; identical scalar duplicates keep the
/// first copy. Diverging scalar duplicates or mixed shapes are refused so a
/// repair can never guess at meaning.
pub fn repair_duplicate_top_level_keys(
    source: &str,
) -> Result<DuplicateKeyRepair, FrontmatterError> {
    let newline = detect_newline(source);
    let (frontmatter, body) = split_frontmatter(source)?;
    let lines: Vec<&str> = frontmatter.lines().collect();

    // Segment the frontmatter into top-level blocks: a key line plus every
    // following line that is blank, a comment, or indented deeper.
    struct Block {
        key: Option<String>,
        scalar: Option<String>,
        lines: Vec<String>,
    }
    let mut blocks: Vec<Block> = Vec::new();
    for line in &lines {
        let trimmed = line.trim();
        let is_content = !trimmed.is_empty() && !trimmed.starts_with('#');
        if is_content && indent_width(line) == 0 {
            let (key, rest) = split_key_value(trimmed).ok_or_else(|| {
                FrontmatterError::Invalid(format!("expected key/value in line '{trimmed}'"))
            })?;
            blocks.push(Block {
                key: Some(key.to_string()),
                scalar: (!rest.is_empty()).then(|| rest.to_string()),
                lines: vec![(*line).to_string()],
            });
        } else if let Some(block) = blocks.last_mut() {
            block.lines.push((*line).to_string());
        } else {
            blocks.push(Block {
                key: None,
                scalar: None,
                lines: vec![(*line).to_string()],
            });
        }
    }

    let mut merged_keys: Vec<String> = Vec::new();
    let mut removed: Vec<usize> = Vec::new();
    for index in 0..blocks.len() {
        if removed.contains(&index) {
            continue;
        }
        let Some(key) = blocks[index].key.clone() else {
            continue;
        };
        let duplicates: Vec<usize> = (index + 1..blocks.len())
            .filter(|later| blocks[*later].key.as_deref() == Some(key.as_str()))
            .collect();
        if duplicates.is_empty() {
            continue;
        }

        // Child content lines of a list-shaped block (`- ` items only).
        let list_items = |block: &Block| -> Option<Vec<String>> {
            let scalar_is_list = match block.scalar.as_deref() {
                None => true,
                Some("[]") => true,
                Some(_) => false,
            };
            if !scalar_is_list {
                return None;
            }
            let mut items = Vec::new();
            let mut item_indent: Option<usize> = None;
            for child in &block.lines[1..] {
                let trimmed = child.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                let indent = indent_width(child);
                if trimmed.starts_with('-') {
                    item_indent = Some(indent);
                    items.push(child.clone());
                } else if item_indent.is_some_and(|marker| indent > marker) {
                    // Continuation line of the current `- key: value` item.
                    items.push(child.clone());
                } else {
                    return None;
                }
            }
            Some(items)
        };

        let all_scalar = std::iter::once(index)
            .chain(duplicates.iter().copied())
            .all(|position| blocks[position].scalar.is_some() && blocks[position].lines.len() == 1);
        if all_scalar {
            let first = blocks[index].scalar.clone();
            if duplicates
                .iter()
                .any(|position| blocks[*position].scalar != first)
            {
                return Err(FrontmatterError::Invalid(format!(
                    "duplicate key '{key}' has diverging scalar values; repair refused"
                )));
            }
            removed.extend(duplicates.iter().copied());
            merged_keys.push(key);
            continue;
        }

        let mut all_items = list_items(&blocks[index]).ok_or_else(|| {
            FrontmatterError::Invalid(format!(
                "duplicate key '{key}' is not list-shaped; repair refused"
            ))
        })?;
        for position in &duplicates {
            let items = list_items(&blocks[*position]).ok_or_else(|| {
                FrontmatterError::Invalid(format!(
                    "duplicate key '{key}' is not list-shaped; repair refused"
                ))
            })?;
            all_items.extend(items);
        }
        blocks[index].lines = if all_items.is_empty() {
            vec![format!("{key}: []")]
        } else {
            let mut rebuilt = vec![format!("{key}:")];
            rebuilt.extend(all_items);
            rebuilt
        };
        removed.extend(duplicates.iter().copied());
        merged_keys.push(key);
    }

    if merged_keys.is_empty() {
        return Ok(DuplicateKeyRepair {
            merged_keys,
            repaired_source: None,
        });
    }

    let repaired_frontmatter = blocks
        .iter()
        .enumerate()
        .filter(|(position, _)| !removed.contains(position))
        .flat_map(|(_, block)| block.lines.iter().cloned())
        .collect::<Vec<_>>()
        .join(newline);
    let repaired = format!("---{newline}{repaired_frontmatter}{newline}---{newline}{body}");
    // The repaired document must parse cleanly; otherwise refuse to write it.
    Document::parse(&repaired)?;
    Ok(DuplicateKeyRepair {
        merged_keys,
        repaired_source: Some(repaired),
    })
}

fn detect_newline(source: &str) -> &'static str {
    match source.find('\n') {
        Some(index) if index > 0 && source.as_bytes()[index - 1] == b'\r' => "\r\n",
        _ => "\n",
    }
}

/// Reports files that contain both CRLF and LF line endings. The parser keeps
/// the source usable; callers can surface this condition as a warning.
pub fn has_mixed_line_endings(source: &str) -> bool {
    let has_crlf = source.contains("\r\n");
    let has_lf = source.as_bytes().iter().enumerate().any(|(index, byte)| {
        *byte == b'\n' && (index == 0 || source.as_bytes()[index - 1] != b'\r')
    });
    has_crlf && has_lf
}

fn split_frontmatter(source: &str) -> Result<(String, String), FrontmatterError> {
    if !source.starts_with("---") {
        return Err(FrontmatterError::Malformed);
    }

    let mut line_start = 0usize;
    for line in source.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        if line_start > 0 && content == "---" {
            let mut frontmatter_end = line_start;
            if source[..frontmatter_end].ends_with('\n') {
                frontmatter_end -= 1;
                if source[..frontmatter_end].ends_with('\r') {
                    frontmatter_end -= 1;
                }
            }
            let after = line_start + line.len();
            return Ok((
                source[3..frontmatter_end]
                    .trim_start_matches(['\r', '\n'])
                    .to_string(),
                source[after..].trim_start_matches(['\r', '\n']).to_string(),
            ));
        }
        line_start += line.len();
    }

    Err(FrontmatterError::Invalid(
        "Unclosed frontmatter: opening `---` has no matching closing `---`".into(),
    ))
}

fn parse_mapping(input: &str) -> Result<Map<String, Value>, FrontmatterError> {
    let fields: Map<String, Value> = serde_saphyr::from_str(input).map_err(|error| {
        FrontmatterError::Invalid(format!("YAML parse error (check indentation): {error}"))
    })?;
    Ok(fields
        .into_iter()
        .map(|(key, value)| (key, normalize_yaml_value(value)))
        .collect())
}

/// Preserve the document API's historical scalar contract while delegating all
/// YAML syntax and nesting to the conforming parser. Artifact metadata uses
/// strings for identifiers, dates, and enumerated values even when YAML could
/// infer a numeric representation.
fn normalize_yaml_value(value: Value) -> Value {
    match value {
        Value::Number(value) => Value::String(value.to_string()),
        Value::String(value) => Value::String(value),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize_yaml_value).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, normalize_yaml_value(value)))
                .collect(),
        ),
        value => value,
    }
}

fn value_as_string(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Bool(value) => Some(value.to_string()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn split_key_value(line: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    for (index, ch) in line.char_indices() {
        match (quote, ch) {
            (Some(active), c) if c == active => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, ':') => {
                let key = line[..index].trim();
                let value = line[index + 1..].trim_start();
                if key.is_empty() {
                    return None;
                }
                return Some((key, value));
            }
            _ => {}
        }
    }
    None
}

fn top_level_key(line: &str) -> Option<&str> {
    split_key_value(line).map(|(key, _)| key)
}

fn indent_width(line: &str) -> usize {
    line.chars().take_while(|ch| *ch == ' ').count()
}

pub(crate) fn yaml_scalar(value: &str) -> String {
    // A conservative plain subset avoids YAML indicators and implicit scalar types.
    // JSON string escapes are also valid in YAML double-quoted scalars.
    if value.starts_with(|c: char| c.is_ascii_alphabetic())
        && value.trim() == value
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " _-/".contains(c))
        && matches!(serde_saphyr::from_str::<Value>(value), Ok(Value::String(ref parsed)) if parsed == value)
    {
        value.to_string()
    } else {
        serde_json::to_string(value).expect("serializing a string cannot fail")
    }
}

fn render_object_item(fields: &[(String, Value)]) -> Vec<String> {
    let mut rendered = Vec::new();
    for (index, (key, value)) in fields.iter().enumerate() {
        let prefix = if index == 0 { "  - " } else { "    " };
        rendered.push(format!("{prefix}{key}: {}", yaml_value(value)));
    }
    rendered
}

fn yaml_value(value: &Value) -> String {
    match value {
        Value::String(value) => yaml_scalar(value),
        Value::Bool(value) => value.to_string(),
        Value::Null => "null".into(),
        Value::Number(value) => value.to_string(),
        Value::Array(values) => format!(
            "[{}]",
            values.iter().map(yaml_value).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(_) => yaml_scalar(&value.to_string()),
    }
}

pub fn atomic_write(path: &Path, content: &str) -> Result<(), FrontmatterError> {
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    if !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent)?;
    }
    let temp = if parent.as_os_str().is_empty() {
        PathBuf::from(format!(
            ".{}.{}.tmp",
            path.file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("artifact"),
            std::process::id()
        ))
    } else {
        parent.join(format!(
            ".{}.{}.tmp",
            path.file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("artifact"),
            std::process::id()
        ))
    };

    struct TempCleanup<'a>(&'a Path);
    impl<'a> Drop for TempCleanup<'a> {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0);
        }
    }

    let guard = TempCleanup(&temp);
    fs::write(&temp, content)?;
    fs::rename(&temp, path)?;
    std::mem::forget(guard);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Document {
        Document::parse(source).expect("document should parse")
    }

    #[test]
    fn reads_top_level_scalars() {
        let document = parse("---\nid: SPEC-001\nstatus: ready\n---\nBody");
        assert_eq!(document.value("id").as_deref(), Some("SPEC-001"));
        assert_eq!(document.value("status").as_deref(), Some("ready"));
        assert_eq!(document.body, "Body");
    }

    #[test]
    fn keeps_colons_inside_quoted_values() {
        let document = parse("---\ntitle: \"React UI: list\"\n---\n");
        assert_eq!(document.value("title").as_deref(), Some("React UI: list"));
    }

    #[test]
    fn parses_inline_array() {
        let document = parse("---\ntags: [a, \"b, c\", d]\n---\n");
        assert_eq!(document.string_array("tags"), vec!["a", "b, c", "d"]);
    }

    #[test]
    fn parses_block_scalar() {
        let document = parse("---\nnote: |\n  line one\n  line two\n---\n");
        assert_eq!(
            document.value("note").as_deref(),
            Some("line one\nline two\n")
        );
    }

    #[test]
    fn parses_nested_map_with_inline_scalars() {
        // Regression: a nested map whose children are inline scalars must not loop.
        let document = parse("---\nmeta:\n  a: 1\n  b: two\nid: X\n---\n");
        assert_eq!(document.value("id").as_deref(), Some("X"));
        let fields = document.fields();
        let meta = fields.get("meta").and_then(Value::as_object).unwrap();
        assert_eq!(meta.get("a").and_then(Value::as_str), Some("1"));
        assert_eq!(meta.get("b").and_then(Value::as_str), Some("two"));
    }

    #[test]
    fn parses_activity_block_without_hanging() {
        // Regression for the infinite loop on `activity:` blocks (array of maps with
        // inline scalar fields) written by every transition/creation.
        let source = "---\nid: SPEC-001\nstatus: ready\nactivity:\n  - date: 2026-06-26\n    action: \"transitioned backlog -> ready\"\n  - date: 2026-06-27\n    action: \"set recommended_agent\"\n---\nBody";
        let document = parse(source);
        assert_eq!(document.value("status").as_deref(), Some("ready"));
        let fields = document.fields();
        let activity = fields.get("activity").and_then(Value::as_array).unwrap();
        assert_eq!(activity.len(), 2);
        assert_eq!(
            activity[0].get("action").and_then(Value::as_str),
            Some("transitioned backlog -> ready")
        );
        assert_eq!(
            activity[1].get("date").and_then(Value::as_str),
            Some("2026-06-27")
        );
    }

    #[test]
    fn round_trips_an_activity_block_through_transition_shapes() {
        // Append an activity entry, render, and re-parse: the cycle the engine performs.
        let mut document = parse("---\nid: SPEC-001\nstatus: backlog\n---\nBody");
        document.set("status", "ready");
        document.append_activity("transitioned backlog -> ready");
        let rendered = document.render();
        let reparsed = parse(&rendered);
        assert_eq!(reparsed.value("status").as_deref(), Some("ready"));
        let fields = reparsed.fields();
        assert_eq!(
            fields
                .get("activity")
                .and_then(Value::as_array)
                .map(|items| items.len()),
            Some(1)
        );
    }

    #[test]
    fn empty_valued_key_does_not_swallow_following_top_level_keys() {
        // Regression for #82: `area: ` (empty value) made next_content_indent
        // return 0 and parse_nested_block consumed every remaining top-level
        // key as a nested object under `area`, hiding `activity` and everything
        // after it from the fields map.
        let source = "---\nid: SPEC-002\narea: \nmilestone: \nrecommended_agent: AGENT-XXX\ntags: []\nactivity:\n  - date: 2026-08-06\n    action: \"created\"\n---\nBody";
        let document = parse(source);
        let fields = document.fields();
        for key in [
            "id",
            "area",
            "milestone",
            "recommended_agent",
            "tags",
            "activity",
        ] {
            assert!(fields.contains_key(key), "missing top-level key '{key}'");
        }
        assert_eq!(fields.get("area"), Some(&Value::Null));
        assert_eq!(
            fields
                .get("activity")
                .and_then(Value::as_array)
                .map(|items| items.len()),
            Some(1)
        );
    }

    #[test]
    fn create_then_sequential_setters_keep_a_single_activity_key() {
        // Regression for #82/KIT-NOTE-003: with the template's empty-valued
        // keys, every governed setter after create appended a fresh top-level
        // `activity:` block because the parsed fields map never surfaced the
        // existing one.
        let template = "---\nid: SPEC-XXX\ntitle: \"Feature or work item title\"\nstatus: backlog\narea: \nmilestone: \ncapability_tier: \nthinking_level: \nrelated_decisions: []\ncreated: YYYY-MM-DD\nupdated: YYYY-MM-DD\ntags: []\n---\nBody";
        let mut document = parse(template);
        document.set("id", "SPEC-002");
        document.set("created", "2026-08-06");
        document.set("updated", "2026-08-06");
        document.append_activity("created");
        let after_create = document.render();
        assert_eq!(after_create.matches("\nactivity:").count(), 1);

        let mut second = parse(&after_create);
        second.set("capability_tier", "terra");
        second.set("thinking_level", "standard");
        second.set("updated", "2026-08-06");
        second.append_activity("set effort");
        let after_effort = second.render();
        assert_eq!(after_effort.matches("\nactivity:").count(), 1);

        let mut third = parse(&after_effort);
        third.set("tags", "[governance]");
        third.set("updated", "2026-08-06");
        third.append_activity("set tags");
        let after_tags = third.render();
        assert_eq!(after_tags.matches("\nactivity:").count(), 1);
        let reparsed = parse(&after_tags);
        assert_eq!(
            reparsed
                .fields()
                .get("activity")
                .and_then(Value::as_array)
                .map(|items| items.len()),
            Some(3)
        );
    }

    #[test]
    fn repairs_duplicate_activity_blocks_and_refuses_ambiguity() {
        // The exact corruption 4.0.1 wrote in the field: three top-level
        // activity blocks after create + two setters.
        let corrupted = "---\nid: SPEC-005\nstatus: backlog\ntags: []\nactivity:\n  - date: 2026-08-06\n    action: \"created\"\nactivity:\n  - date: 2026-08-06\n    action: \"set effort\"\nactivity:\n  - date: 2026-08-06\n    action: \"set recommended_agent\"\n---\nBody";
        let repair = super::repair_duplicate_top_level_keys(corrupted).unwrap();
        assert_eq!(repair.merged_keys, vec!["activity".to_string()]);
        let repaired = repair.repaired_source.unwrap();
        assert_eq!(repaired.matches("\nactivity:").count(), 1);
        let document = parse(&repaired);
        assert_eq!(
            document
                .fields()
                .get("activity")
                .and_then(Value::as_array)
                .map(|items| items.len()),
            Some(3)
        );
        assert_eq!(document.value("status").as_deref(), Some("backlog"));

        // A clean document reports nothing to repair.
        let clean = super::repair_duplicate_top_level_keys(&repaired).unwrap();
        assert!(clean.merged_keys.is_empty());
        assert!(clean.repaired_source.is_none());

        // Identical scalar duplicates collapse; diverging ones are refused.
        let scalar = "---\nid: SPEC-006\nstatus: backlog\nstatus: backlog\n---\nBody";
        let collapsed = super::repair_duplicate_top_level_keys(scalar).unwrap();
        assert_eq!(collapsed.merged_keys, vec!["status".to_string()]);
        let diverging = "---\nid: SPEC-006\nstatus: backlog\nstatus: ready\n---\nBody";
        assert!(super::repair_duplicate_top_level_keys(diverging).is_err());
    }

    #[test]
    fn appends_typed_objects_and_rejects_an_incompatible_field() {
        let mut document = parse("---\nid: REVIEW-001\nreview_events: []\n---\nBody");
        document
            .append_object(
                "review_events",
                &[
                    ("id".into(), Value::String("REVIEW-001-EVENT-001".into())),
                    (
                        "evidence_refs".into(),
                        Value::Array(vec![Value::String("SPEC-001".into())]),
                    ),
                ],
            )
            .unwrap();
        let reparsed = parse(&document.render());
        let events = reparsed.object_array("review_events");
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0]
                .get("evidence_refs")
                .and_then(Value::as_array)
                .and_then(|values| values.first())
                .and_then(Value::as_str),
            Some("SPEC-001")
        );

        let mut invalid = parse("---\nreview_events: legacy\n---\nBody");
        assert!(invalid
            .append_object(
                "review_events",
                &[("id".into(), Value::String("EVENT-001".into()))]
            )
            .is_err());
    }

    #[test]
    fn mixed_line_endings_parse_and_roundtrip_without_body_changes() {
        let cases = [
            (
                "---\nid: M-01\nstatus: done\n---\n## Outcome\r\nDone.\n",
                "\n",
                "## Outcome\r\nDone.\n",
            ),
            (
                "---\r\nid: M-01\r\nstatus: done\r\n---\r\n## Outcome\nDone.\r\n",
                "\r\n",
                "## Outcome\nDone.\r\n",
            ),
        ];
        for (source, newline, body) in cases {
            let document = Document::parse(source).unwrap();
            assert_eq!(document.value("status").as_deref(), Some("done"));
            assert_eq!(document.newline, newline);
            assert_eq!(document.body, body);
            assert_eq!(document.render(), source);
            assert!(has_mixed_line_endings(source));
        }
    }

    #[test]
    fn uniform_line_endings_still_roundtrip_exactly() {
        for source in [
            "---\nid: M-01\nstatus: done\n---\n## Outcome\nDone.\n",
            "---\r\nid: M-01\r\nstatus: done\r\n---\r\n## Outcome\r\nDone.\r\n",
        ] {
            let document = Document::parse(source).unwrap();
            assert_eq!(document.render(), source);
            assert!(!has_mixed_line_endings(source));
        }
    }

    #[test]
    fn unterminated_frontmatter_is_malformed() {
        assert!(Document::parse("---\nid: X\nno closing marker").is_err());
    }

    #[test]
    fn atomic_write_creates_missing_parents_and_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a/b/c/nested.md");

        // Write to nested path where parent directories do not exist
        atomic_write(&nested, "---\nid: SPEC-001\n---\nHello").unwrap();
        assert!(nested.exists());
        assert_eq!(
            fs::read_to_string(&nested).unwrap(),
            "---\nid: SPEC-001\n---\nHello"
        );

        // Overwrite existing file
        atomic_write(&nested, "---\nid: SPEC-001\n---\nUpdated").unwrap();
        assert_eq!(
            fs::read_to_string(&nested).unwrap(),
            "---\nid: SPEC-001\n---\nUpdated"
        );

        // Verify no .tmp files left in the directory
        let parent = nested.parent().unwrap();
        let tmp_files: Vec<_> = fs::read_dir(parent)
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(tmp_files.is_empty());
    }

    #[test]
    fn preserves_comments_and_key_order() {
        let source = "---\n# Header comment\nid: SPEC-001\n# Title comment\ntitle: My Spec\nstatus: backlog\n---\n# Body\n";
        let mut document = parse(source);
        document.set("status", "ready");
        let rendered = document.render();
        assert!(rendered.contains("# Header comment"));
        assert!(rendered.contains("# Title comment"));
        assert!(rendered.contains("status: ready"));

        // Check key order is preserved
        let id_pos = rendered.find("id: SPEC-001").unwrap();
        let title_pos = rendered.find("title: My Spec").unwrap();
        let status_pos = rendered.find("status: ready").unwrap();
        assert!(id_pos < title_pos);
        assert!(title_pos < status_pos);
    }

    #[test]
    fn set_round_trips_free_text_as_strings() {
        for value in [
            "Core: foundations",
            "# hash",
            "- dash",
            "[list]",
            "{map}",
            "*alias",
            "&anchor",
            "!tag",
            "%directive",
            "@name",
            "`code`",
            "'quote",
            "\"quote",
            "true",
            "false",
            "null",
            "~",
            "123",
            "2026-09-04",
            "a\\b",
            "two\nlines",
            "",
            " padded ",
            "a\u{0001}b",
            "ends\n",
        ] {
            for source in ["---\ntitle: old\n---\n", "---\nid: X\n---\n"] {
                let mut doc = parse(source);
                doc.set("title", value);
                assert_eq!(doc.value("title").as_deref(), Some(value));
                let reparsed = parse(&doc.render());
                assert_eq!(
                    reparsed.fields().get("title"),
                    Some(&Value::String(value.into()))
                );
            }
        }
    }

    #[test]
    fn parses_multiline_block_array() {
        let source = "---\nid: SPEC-001\ntags:\n  - frontend\n  - ui\n---\n";
        let document = parse(source);
        assert_eq!(document.string_array("tags"), vec!["frontend", "ui"]);
    }

    #[test]
    fn syntax_errors_include_line_numbers() {
        let source = "---\nid: SPEC-001\n  invalid_indent: 123\n---\n";
        let err = Document::parse(source).unwrap_err();
        assert!(err.to_string().contains("line 3") || err.to_string().contains("indentation"));
    }

    #[test]
    fn all_kit_templates_parse_and_roundtrip_cleanly() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let templates_dir = manifest_dir
            .parent()
            .unwrap()
            .join("kit/.lmbrain-lite/templates");
        if templates_dir.exists() {
            for entry in std::fs::read_dir(&templates_dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("md") {
                    let content = std::fs::read_to_string(&path).unwrap();
                    if !content.starts_with("---") {
                        continue;
                    }
                    let doc = Document::parse(&content).unwrap_or_else(|e| {
                        panic!("Failed to parse template {:?}: {}", path, e);
                    });
                    let rendered = doc.render();
                    let doc2 = Document::parse(&rendered).unwrap_or_else(|e| {
                        panic!("Failed to reparse rendered template {:?}: {}", path, e);
                    });
                    assert_eq!(
                        doc.fields().len(),
                        doc2.fields().len(),
                        "Field count mismatch in {:?}",
                        path
                    );
                }
            }
        }
    }
}
