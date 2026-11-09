use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::SystemTime,
};

use chrono::{DateTime, Local};
use percent_encoding::percent_decode_str;
use regex::Regex;
use serde::Deserialize;

use crate::{
    errors::AppError,
    models::design::{
        DesignMockup, DesignMockupDetails, DesignMockupFile, DesignMockupHtml, DesignMockupKind,
    },
};

const DESIGN_DIR: &str = ".lmbrain-lite/design";
/// The most files that the metadata panel lists for one package.
const MAX_LISTED_FILES: usize = 200;
/// The most stylesheets that the scan reads to find the theme support.
const MAX_THEME_SOURCES: usize = 20;
const THEMES: [&str; 2] = ["light", "dark"];

#[derive(Debug, Deserialize)]
struct DesignManifest {
    title: Option<String>,
    description: Option<String>,
    group: Option<String>,
    themes: Option<Vec<String>>,
}

pub fn scan_design_mockups(root: &Path) -> Result<Vec<DesignMockup>, AppError> {
    let design_root = root.join(DESIGN_DIR);
    if !design_root.exists() {
        return Ok(Vec::new());
    }
    if !design_root.is_dir() {
        return Err(AppError::InvalidKit(format!(
            "{} is not a directory",
            design_root.display()
        )));
    }

    let mut mockups = Vec::new();
    for entry in fs::read_dir(&design_root)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }

        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            let entry_path = path.join("index.html");
            if entry_path.is_file() {
                mockups.push(build_package(root, &path, &entry_path, name)?);
            }
        } else if file_type.is_file()
            && path.extension().and_then(|ext| ext.to_str()) == Some("html")
        {
            mockups.push(build_html_file(root, &path, name)?);
        }
    }

    mockups.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(mockups)
}

pub fn read_design_html(root: &Path, entry_path: &Path) -> Result<DesignMockupHtml, AppError> {
    let resolved = resolve_design_entry(root, entry_path)?;

    Ok(DesignMockupHtml {
        path: resolved.to_string_lossy().to_string(),
        content: fs::read_to_string(&resolved)?,
    })
}

/// The manifest, the README and the files of one mockup, for the metadata panel.
pub fn read_design_details(
    root: &Path,
    mockup_path: &Path,
) -> Result<DesignMockupDetails, AppError> {
    let design_root = design_root(root)?;
    let path = if mockup_path.is_absolute() {
        mockup_path.to_path_buf()
    } else {
        root.join(mockup_path)
    };
    let resolved = path.canonicalize().map_err(|_| {
        AppError::PathSafety(format!(
            "Design mockup does not exist: {}",
            mockup_path.display()
        ))
    })?;
    if !resolved.starts_with(&design_root) || resolved == design_root {
        return Err(AppError::PathSafety(format!(
            "Design mockup is outside {DESIGN_DIR}: {}",
            mockup_path.display()
        )));
    }

    if resolved.is_file() {
        let size = fs::metadata(&resolved).map(|m| m.len()).unwrap_or(0);
        let name = resolved
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        return Ok(DesignMockupDetails {
            path: relative(root, &resolved),
            manifest: None,
            manifest_valid: false,
            readme: None,
            files: vec![DesignMockupFile { path: name, size }],
            files_truncated: false,
        });
    }

    let manifest_text = fs::read_to_string(resolved.join("manifest.json")).ok();
    let (manifest, manifest_valid) = match manifest_text {
        Some(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(value) => (
                Some(serde_json::to_string_pretty(&value).unwrap_or(text)),
                true,
            ),
            Err(_) => (Some(text), false),
        },
        None => (None, false),
    };
    let mut files = Vec::new();
    collect_files(&resolved, &resolved, &mut files);
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let files_truncated = files.len() > MAX_LISTED_FILES;
    files.truncate(MAX_LISTED_FILES);

    Ok(DesignMockupDetails {
        path: relative(root, &resolved),
        manifest,
        manifest_valid,
        readme: fs::read_to_string(resolved.join("README.md")).ok(),
        files,
        files_truncated,
    })
}

pub fn read_design_preview_html(
    root: &Path,
    entry_path: &Path,
) -> Result<DesignMockupHtml, AppError> {
    let design_root = root.join(DESIGN_DIR).canonicalize().map_err(|_| {
        AppError::PathSafety(format!("Design directory does not exist: {DESIGN_DIR}"))
    })?;
    let resolved = resolve_design_entry(root, entry_path)?;
    let content = fs::read_to_string(&resolved)?;
    let entry_dir = resolved.parent().ok_or_else(|| {
        AppError::PathSafety(format!(
            "Design entry has no parent directory: {}",
            entry_path.display()
        ))
    })?;

    Ok(DesignMockupHtml {
        path: resolved.to_string_lossy().to_string(),
        content: inline_preview_assets(&design_root, entry_dir, &content)?,
    })
}

fn design_root(root: &Path) -> Result<PathBuf, AppError> {
    root.join(DESIGN_DIR)
        .canonicalize()
        .map_err(|_| AppError::PathSafety(format!("Design directory does not exist: {DESIGN_DIR}")))
}

fn resolve_design_entry(root: &Path, entry_path: &Path) -> Result<PathBuf, AppError> {
    let design_root = design_root(root)?;
    let path = if entry_path.is_absolute() {
        entry_path.to_path_buf()
    } else {
        root.join(entry_path)
    };
    let resolved = path.canonicalize().map_err(|_| {
        AppError::PathSafety(format!(
            "Design entry does not exist: {}",
            entry_path.display()
        ))
    })?;

    if !resolved.starts_with(&design_root) {
        return Err(AppError::PathSafety(format!(
            "Design entry is outside {DESIGN_DIR}: {}",
            entry_path.display()
        )));
    }
    if resolved.extension().and_then(|ext| ext.to_str()) != Some("html") {
        return Err(AppError::PathSafety(format!(
            "Design entry is not an HTML file: {}",
            entry_path.display()
        )));
    }

    Ok(resolved)
}

pub struct DesignAsset {
    pub content: Vec<u8>,
    pub mime_type: String,
}

/// Reads one file of the design tree for the preview protocol.
///
/// A first path segment `~light` or `~dark` forces that colour theme: the
/// `prefers-color-scheme` queries of the HTML and CSS files get the forced
/// result, and the HTML gets `data-theme` on its root element. The relative
/// links of the page keep the segment, so each asset gets the same theme.
pub fn read_design_asset(root: &Path, request_path: &str) -> Result<DesignAsset, AppError> {
    let design_root = design_root(root)?;
    let decoded = percent_decode_str(request_path.trim_start_matches('/'))
        .decode_utf8()
        .map_err(|error| AppError::PathSafety(format!("Invalid design path encoding: {error}")))?;
    let decoded = decoded.replace('\\', "/");
    let (theme, decoded) = split_theme_prefix(&decoded);
    let decoded = decoded.to_string();
    let path = Path::new(decoded.trim_start_matches('/'));

    if path.is_absolute() {
        return Err(AppError::PathSafety(format!(
            "Design asset path must be workspace-relative: {decoded}"
        )));
    }

    let resolved = root
        .join(path)
        .canonicalize()
        .map_err(|_| AppError::PathSafety(format!("Design asset does not exist: {decoded}")))?;

    if !resolved.starts_with(&design_root) {
        return Err(AppError::PathSafety(format!(
            "Design asset is outside {DESIGN_DIR}: {decoded}"
        )));
    }
    if !resolved.is_file() {
        return Err(AppError::FileNotFound(format!(
            "Design asset is not a file: {decoded}"
        )));
    }

    let mime_type = mime_type(&resolved);
    let mut content = fs::read(&resolved)?;
    if let Some(theme) = theme {
        if mime_type.starts_with("text/html") {
            content = force_theme_html(&String::from_utf8_lossy(&content), theme).into_bytes();
        } else if mime_type.starts_with("text/css") {
            content = force_color_scheme(&String::from_utf8_lossy(&content), theme).into_bytes();
        }
    }

    Ok(DesignAsset {
        mime_type: mime_type.to_string(),
        content,
    })
}

/// Splits a leading `~light/` or `~dark/` segment from a request path.
pub fn split_theme_prefix(path: &str) -> (Option<&'static str>, &str) {
    for theme in THEMES {
        let prefix = format!("~{theme}/");
        if let Some(rest) = path.strip_prefix(prefix.as_str()) {
            return (Some(theme), rest);
        }
    }
    (None, path)
}

fn color_scheme_query() -> &'static Regex {
    static QUERY: OnceLock<Regex> = OnceLock::new();
    QUERY.get_or_init(|| {
        Regex::new(r"(?i)\(\s*prefers-color-scheme\s*:\s*(light|dark)\s*\)").expect("valid regex")
    })
}

/// Replaces each `(prefers-color-scheme: …)` feature with a feature that is
/// always true for the forced theme and never true for the other theme.
pub fn force_color_scheme(text: &str, theme: &str) -> String {
    color_scheme_query()
        .replace_all(text, |caps: &regex::Captures| {
            if caps[1].eq_ignore_ascii_case(theme) {
                "(min-width: 0px)".to_string()
            } else {
                "(max-width: 0.01px)".to_string()
            }
        })
        .into_owned()
}

/// Forces a theme on an HTML page: the media queries of its inline styles,
/// `data-theme` and `color-scheme` on the root element, and `matchMedia`.
pub fn force_theme_html(html: &str, theme: &str) -> String {
    let html = force_color_scheme(html, theme);
    let script = format!(
        "<script data-lmbrain-theme=\"{theme}\">(function(){{var t=\"{theme}\";var d=document.documentElement;d.setAttribute(\"data-theme\",t);d.style.colorScheme=t;var m=window.matchMedia.bind(window);window.matchMedia=function(q){{return m(String(q).replace(/\\(\\s*prefers-color-scheme\\s*:\\s*(light|dark)\\s*\\)/gi,function(_,v){{return v.toLowerCase()===t?\"(min-width: 0px)\":\"(max-width: 0.01px)\"}}))}}}})();</script>"
    );
    let insert_at = ["<head", "<html"]
        .iter()
        .find_map(|tag| {
            let start = find_ascii_ci(&html, tag)?;
            html[start..].find('>').map(|end| start + end + 1)
        })
        .unwrap_or(0);
    let mut output = String::with_capacity(html.len() + script.len());
    output.push_str(&html[..insert_at]);
    output.push_str(&script);
    output.push_str(&html[insert_at..]);
    output
}

fn build_package(
    root: &Path,
    path: &Path,
    entry_path: &Path,
    name: String,
) -> Result<DesignMockup, AppError> {
    let readme = path.join("README.md");
    let manifest = path.join("manifest.json");
    let parsed_manifest = read_manifest(&manifest);
    let summary = parsed_manifest
        .as_ref()
        .and_then(|manifest| manifest.description.clone())
        .or_else(|| read_summary(&readme));
    let mut files = Vec::new();
    collect_files(path, path, &mut files);
    let latest = files
        .iter()
        .filter_map(|file| fs::metadata(path.join(&file.path)).ok()?.modified().ok())
        .max();
    let themes = match parsed_manifest.as_ref().and_then(|m| m.themes.as_ref()) {
        Some(declared) => known_themes(declared),
        None => {
            let mut sources = vec![entry_path.to_path_buf()];
            sources.extend(
                files
                    .iter()
                    .filter(|file| file.path.to_ascii_lowercase().ends_with(".css"))
                    .take(MAX_THEME_SOURCES)
                    .map(|file| path.join(&file.path)),
            );
            detect_themes(&sources)
        }
    };

    Ok(DesignMockup {
        id: slug(&name),
        name,
        path: relative(root, path),
        entry_path: relative(root, entry_path),
        kind: DesignMockupKind::Package,
        modified: latest.and_then(format_system_time),
        modified_at: latest.map(rfc3339),
        size: files.iter().map(|file| file.size).sum(),
        file_count: u32::try_from(files.len()).unwrap_or(u32::MAX),
        summary,
        manifest_title: parsed_manifest
            .as_ref()
            .and_then(|manifest| manifest.title.clone()),
        manifest_description: parsed_manifest
            .as_ref()
            .and_then(|manifest| manifest.description.clone()),
        group: parsed_manifest
            .and_then(|manifest| manifest.group)
            .map(|group| group.trim().to_string())
            .filter(|group| !group.is_empty()),
        themes,
        has_manifest: manifest.is_file(),
        has_readme: readme.is_file(),
    })
}

fn build_html_file(root: &Path, path: &Path, name: String) -> Result<DesignMockup, AppError> {
    let changed = fs::metadata(path).ok().and_then(|m| m.modified().ok());
    Ok(DesignMockup {
        id: slug(name.trim_end_matches(".html")),
        name: name.trim_end_matches(".html").to_string(),
        path: relative(root, path),
        entry_path: relative(root, path),
        kind: DesignMockupKind::HtmlFile,
        modified: changed.and_then(format_system_time),
        modified_at: changed.map(rfc3339),
        size: fs::metadata(path)
            .map(|metadata| metadata.len())
            .unwrap_or(0),
        file_count: 1,
        summary: None,
        manifest_title: None,
        manifest_description: None,
        group: None,
        themes: detect_themes(&[path.to_path_buf()]),
        has_manifest: false,
        has_readme: false,
    })
}

/// The files of a package, with paths relative to `base`. Hidden files are skipped.
fn collect_files(base: &Path, dir: &Path, files: &mut Vec<DesignMockupFile>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_files(base, &path, files);
        } else if file_type.is_file() {
            files.push(DesignMockupFile {
                path: relative(base, &path),
                size: entry.metadata().map(|m| m.len()).unwrap_or(0),
            });
        }
    }
}

fn known_themes(declared: &[String]) -> Vec<String> {
    THEMES
        .iter()
        .filter(|theme| {
            declared
                .iter()
                .any(|value| value.trim().eq_ignore_ascii_case(theme))
        })
        .map(|theme| theme.to_string())
        .collect()
}

/// A mockup supports both themes when its HTML or CSS reads
/// `prefers-color-scheme` or a `data-theme` attribute.
fn detect_themes(sources: &[PathBuf]) -> Vec<String> {
    let supports = sources.iter().any(|source| {
        fs::read_to_string(source)
            .map(|text| {
                let lower = text.to_ascii_lowercase();
                lower.contains("prefers-color-scheme") || lower.contains("data-theme")
            })
            .unwrap_or(false)
    });
    if supports {
        THEMES.iter().map(|theme| theme.to_string()).collect()
    } else {
        Vec::new()
    }
}

fn rfc3339(time: SystemTime) -> String {
    DateTime::<Local>::from(time).to_rfc3339()
}

fn inline_preview_assets(
    design_root: &Path,
    entry_dir: &Path,
    html: &str,
) -> Result<String, AppError> {
    let html = inline_stylesheets(design_root, entry_dir, html)?;
    inline_scripts(design_root, entry_dir, &html)
}

fn inline_stylesheets(
    design_root: &Path,
    entry_dir: &Path,
    html: &str,
) -> Result<String, AppError> {
    let mut output = String::new();
    let mut cursor = 0;

    while let Some(start_rel) = find_ascii_ci(&html[cursor..], "<link") {
        let start = cursor + start_rel;
        let Some(end_rel) = html[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &html[start..end];

        output.push_str(&html[cursor..start]);
        if attr_contains_ascii_ci(tag, "rel", "stylesheet") {
            if let Some(href) = attr_value(tag, "href") {
                if let Some(css) = read_local_text_asset(design_root, entry_dir, &href)? {
                    output.push_str("<style data-lmbrain-inline=\"");
                    output.push_str(&escape_html_attr(&href));
                    output.push_str("\">\n");
                    output.push_str(&css);
                    output.push_str("\n</style>");
                } else {
                    output.push_str(tag);
                }
            } else {
                output.push_str(tag);
            }
        } else {
            output.push_str(tag);
        }
        cursor = end;
    }

    output.push_str(&html[cursor..]);
    Ok(output)
}

fn inline_scripts(design_root: &Path, entry_dir: &Path, html: &str) -> Result<String, AppError> {
    let mut output = String::new();
    let mut cursor = 0;

    while let Some(start_rel) = find_ascii_ci(&html[cursor..], "<script") {
        let start = cursor + start_rel;
        let Some(open_end_rel) = html[start..].find('>') else {
            break;
        };
        let open_end = start + open_end_rel + 1;
        let tag = &html[start..open_end];
        let Some(close_start_rel) = find_ascii_ci(&html[open_end..], "</script>") else {
            break;
        };
        let close_end = open_end + close_start_rel + "</script>".len();

        output.push_str(&html[cursor..start]);
        if let Some(src) = attr_value(tag, "src") {
            if let Some(js) = read_local_text_asset(design_root, entry_dir, &src)? {
                output.push_str("<script");
                if let Some(script_type) = attr_value(tag, "type") {
                    output.push_str(" type=\"");
                    output.push_str(&escape_html_attr(&script_type));
                    output.push('"');
                }
                output.push_str(" data-lmbrain-inline=\"");
                output.push_str(&escape_html_attr(&src));
                output.push_str("\">\n");
                output.push_str(&js);
                output.push_str("\n</script>");
            } else {
                output.push_str(&html[start..close_end]);
            }
        } else {
            output.push_str(&html[start..close_end]);
        }
        cursor = close_end;
    }

    output.push_str(&html[cursor..]);
    Ok(output)
}

fn read_local_text_asset(
    design_root: &Path,
    entry_dir: &Path,
    reference: &str,
) -> Result<Option<String>, AppError> {
    let reference = reference.trim();
    if reference.is_empty()
        || reference.starts_with('#')
        || reference.starts_with("//")
        || reference.starts_with("data:")
        || reference.starts_with("blob:")
        || reference.contains("://")
    {
        return Ok(None);
    }

    let reference = reference
        .split_once('#')
        .map(|(path, _)| path)
        .unwrap_or(reference)
        .split_once('?')
        .map(|(path, _)| path)
        .unwrap_or(reference);
    let resolved = entry_dir
        .join(reference.replace('\\', "/"))
        .canonicalize()
        .map_err(|_| AppError::FileNotFound(format!("Design asset not found: {reference}")))?;

    if !resolved.starts_with(design_root) {
        return Err(AppError::PathSafety(format!(
            "Design asset is outside {DESIGN_DIR}: {reference}"
        )));
    }
    if !resolved.is_file() {
        return Err(AppError::FileNotFound(format!(
            "Design asset is not a file: {reference}"
        )));
    }

    Ok(Some(fs::read_to_string(resolved)?))
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack.to_lowercase().find(&needle.to_lowercase())
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let pattern = format!("{}=", name.to_lowercase());
    let start = lower.find(&pattern)? + pattern.len();
    let rest = tag[start..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let value_start = quote.len_utf8();
        let value_end = rest[value_start..].find(quote)? + value_start;
        Some(rest[value_start..value_end].to_string())
    } else {
        Some(
            rest.split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_end_matches('>')
                .to_string(),
        )
    }
}

fn attr_contains_ascii_ci(tag: &str, name: &str, expected: &str) -> bool {
    attr_value(tag, name)
        .map(|value| value.to_lowercase().contains(&expected.to_lowercase()))
        .unwrap_or(false)
}

fn escape_html_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn read_manifest(path: &Path) -> Option<DesignManifest> {
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

fn read_summary(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| truncate(line, 180))
}

fn format_system_time(modified: SystemTime) -> Option<String> {
    let elapsed = SystemTime::now().duration_since(modified).ok()?;
    let total_minutes = elapsed.as_secs() / 60;
    let days = total_minutes / (24 * 60);
    let hours = (total_minutes % (24 * 60)) / 60;
    let minutes = total_minutes % 60;
    Some(format!("{days}d {hours}h {minutes}m ago"))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .ok()
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn slug(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn truncate(input: &str, max: usize) -> String {
    if input.len() <= max {
        input.to_string()
    } else {
        format!("{}...", &input[..max])
    }
}

fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json" | "map") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("wasm") => "application/wasm",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        _ => "application/octet-stream",
    }
}
