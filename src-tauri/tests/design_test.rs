use std::fs;

use lmbrain_lib::commands::design::{
    force_color_scheme, force_theme_html, read_design_asset, read_design_details, read_design_html,
    read_design_preview_html, scan_design_mockups, split_theme_prefix,
};

#[test]
fn scan_design_mockups_finds_packages_and_html_files() {
    let dir = tempfile::tempdir().unwrap();
    let design_dir = dir.path().join(".lmbrain-lite/design");
    let package = design_dir.join("checkout-flow");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("index.html"), "<html>checkout</html>").unwrap();
    fs::write(
        package.join("manifest.json"),
        r#"{"title":"Checkout Flow","description":"Responsive checkout."}"#,
    )
    .unwrap();
    fs::write(design_dir.join("single.html"), "<html>single</html>").unwrap();

    let mockups = scan_design_mockups(dir.path()).unwrap();

    assert_eq!(mockups.len(), 2);
    assert!(mockups
        .iter()
        .any(|mockup| mockup.manifest_title.as_deref() == Some("Checkout Flow")));
    assert!(mockups
        .iter()
        .any(|mockup| mockup.entry_path == ".lmbrain-lite/design/single.html"));
}

#[test]
fn read_design_html_rejects_entries_outside_design_tree() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".lmbrain-lite/design")).unwrap();
    fs::write(dir.path().join("outside.html"), "<html>secret</html>").unwrap();

    let result = read_design_html(dir.path(), dir.path().join("outside.html").as_path());

    assert!(result.is_err());
}

#[test]
fn read_design_html_rejects_non_html_entries() {
    let dir = tempfile::tempdir().unwrap();
    let design_dir = dir.path().join(".lmbrain-lite/design");
    fs::create_dir_all(&design_dir).unwrap();
    fs::write(design_dir.join("notes.txt"), "not html").unwrap();

    let result = read_design_html(dir.path(), &design_dir.join("notes.txt"));

    assert!(result.is_err());
}

#[test]
fn read_design_asset_serves_files_under_design_tree() {
    let dir = tempfile::tempdir().unwrap();
    let design_dir = dir.path().join(".lmbrain-lite/design/mockup");
    fs::create_dir_all(&design_dir).unwrap();
    fs::write(design_dir.join("app.js"), "console.log('ok')").unwrap();

    let asset = read_design_asset(dir.path(), "/.lmbrain-lite/design/mockup/app.js").unwrap();

    assert_eq!(asset.mime_type, "text/javascript; charset=utf-8");
    assert_eq!(asset.content, b"console.log('ok')");
}

#[test]
fn read_design_asset_serves_a_relative_package_image() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join(".lmbrain-lite/design/m41-city-art");
    fs::create_dir_all(package.join("assets")).unwrap();
    fs::write(package.join("index.html"), r#"<img src="assets/x.png">"#).unwrap();
    fs::write(package.join("assets/x.png"), [0x89, b'P', b'N', b'G']).unwrap();

    let asset = read_design_asset(
        dir.path(),
        "/.lmbrain-lite/design/m41-city-art/assets/x.png",
    )
    .unwrap();

    assert_eq!(asset.mime_type, "image/png");
    assert_eq!(asset.content, [0x89, b'P', b'N', b'G']);
}

#[test]
fn read_design_asset_rejects_traversal_outside_design_tree() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".lmbrain-lite/design/mockup")).unwrap();
    fs::write(dir.path().join(".lmbrain-lite/STATUS.md"), "secret").unwrap();

    let result = read_design_asset(dir.path(), "/.lmbrain-lite/design/mockup/../../STATUS.md");

    assert!(result.is_err());
}

#[test]
fn read_design_preview_html_inlines_local_stylesheets_and_scripts() {
    let dir = tempfile::tempdir().unwrap();
    let design_dir = dir.path().join(".lmbrain-lite/design/mockup");
    let assets = design_dir.join("assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(assets.join("design-system.css"), ".app { color: red; }").unwrap();
    fs::write(assets.join("data.js"), "window.DATA = { ok: true };").unwrap();
    fs::write(
        assets.join("app.js"),
        "document.body.dataset.ready = 'true';",
    )
    .unwrap();
    fs::write(
        design_dir.join("index.html"),
        r#"<!doctype html>
<html>
<head><link rel="stylesheet" href="assets/design-system.css"></head>
<body>
<script src="assets/data.js"></script>
<script src="assets/app.js"></script>
</body>
</html>"#,
    )
    .unwrap();

    let preview = read_design_preview_html(dir.path(), &design_dir.join("index.html")).unwrap();

    assert!(preview
        .content
        .contains("<style data-lmbrain-inline=\"assets/design-system.css\""));
    assert!(preview.content.contains(".app { color: red; }"));
    assert!(preview
        .content
        .contains("<script data-lmbrain-inline=\"assets/data.js\""));
    assert!(preview.content.contains("window.DATA = { ok: true };"));
    assert!(preview
        .content
        .contains("<script data-lmbrain-inline=\"assets/app.js\""));
    assert!(!preview
        .content
        .contains("href=\"assets/design-system.css\""));
    assert!(!preview.content.contains("src=\"assets/data.js\""));
    assert!(!preview.content.contains("src=\"assets/app.js\""));
}

#[test]
fn scan_reads_group_themes_dates_and_file_count() {
    let dir = tempfile::tempdir().unwrap();
    let design_dir = dir.path().join(".lmbrain-lite/design");
    let variant = design_dir.join("nav-a");
    fs::create_dir_all(variant.join("assets")).unwrap();
    fs::write(variant.join("index.html"), "<html>a</html>").unwrap();
    fs::write(
        variant.join("assets/app.css"),
        "@media (prefers-color-scheme: dark) { body { background: #000; } }",
    )
    .unwrap();
    fs::write(
        variant.join("manifest.json"),
        r#"{"title":"Nav A","group":" navigation "}"#,
    )
    .unwrap();
    let declared = design_dir.join("nav-b");
    fs::create_dir_all(&declared).unwrap();
    fs::write(declared.join("index.html"), "<html>b</html>").unwrap();
    fs::write(
        declared.join("manifest.json"),
        r#"{"group":"navigation","themes":["Dark","sepia"]}"#,
    )
    .unwrap();
    fs::write(design_dir.join("plain.html"), "<html>plain</html>").unwrap();

    let mockups = scan_design_mockups(dir.path()).unwrap();
    let a = mockups.iter().find(|m| m.id == "nav-a").unwrap();
    let b = mockups.iter().find(|m| m.id == "nav-b").unwrap();
    let plain = mockups.iter().find(|m| m.id == "plain").unwrap();

    assert_eq!(a.group.as_deref(), Some("navigation"));
    assert_eq!(a.themes, vec!["light", "dark"]);
    assert_eq!(a.file_count, 3);
    assert!(a.modified_at.as_deref().is_some_and(|at| at.contains('T')));
    assert_eq!(b.themes, vec!["dark"]);
    assert!(plain.themes.is_empty());
    assert_eq!(plain.file_count, 1);
}

#[test]
fn read_design_details_lists_manifest_readme_and_files() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join(".lmbrain-lite/design/checkout");
    fs::create_dir_all(package.join("assets")).unwrap();
    fs::write(package.join("index.html"), "<html></html>").unwrap();
    fs::write(package.join("README.md"), "# Checkout\n\nWhy.").unwrap();
    fs::write(package.join("manifest.json"), r#"{"title":"Checkout"}"#).unwrap();
    fs::write(package.join("assets/app.js"), "1").unwrap();
    fs::write(package.join(".DS_Store"), "x").unwrap();

    let details = read_design_details(
        dir.path(),
        std::path::Path::new(".lmbrain-lite/design/checkout"),
    )
    .unwrap();

    assert!(details.manifest_valid);
    assert!(details
        .manifest
        .unwrap()
        .contains("\"title\": \"Checkout\""));
    assert_eq!(details.readme.as_deref(), Some("# Checkout\n\nWhy."));
    let paths: Vec<_> = details.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["README.md", "assets/app.js", "index.html", "manifest.json"]
    );
    assert!(!details.files_truncated);
}

#[test]
fn read_design_details_keeps_an_invalid_manifest_as_text() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join(".lmbrain-lite/design/broken");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("index.html"), "<html></html>").unwrap();
    fs::write(package.join("manifest.json"), "{ title: nope").unwrap();

    let details = read_design_details(dir.path(), &package).unwrap();

    assert!(!details.manifest_valid);
    assert_eq!(details.manifest.as_deref(), Some("{ title: nope"));
}

#[test]
fn read_design_details_rejects_paths_outside_design_tree() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".lmbrain-lite/design")).unwrap();
    fs::write(dir.path().join(".lmbrain-lite/STATUS.md"), "secret").unwrap();

    assert!(read_design_details(dir.path(), &dir.path().join(".lmbrain-lite")).is_err());
    assert!(read_design_details(dir.path(), &dir.path().join(".lmbrain-lite/design")).is_err());
}

#[test]
fn theme_prefix_is_split_from_the_request_path() {
    assert_eq!(
        split_theme_prefix("~dark/a/b.html"),
        (Some("dark"), "a/b.html")
    );
    assert_eq!(split_theme_prefix("~light/a.css"), (Some("light"), "a.css"));
    assert_eq!(
        split_theme_prefix("a/~dark/b.html"),
        (None, "a/~dark/b.html")
    );
}

#[test]
fn force_color_scheme_rewrites_media_queries() {
    let css = "@media (prefers-color-scheme: dark) { a {} } @media ( PREFERS-COLOR-SCHEME : light ) { b {} }";

    let dark = force_color_scheme(css, "dark");
    assert!(dark.contains("@media (min-width: 0px) { a {} }"));
    assert!(dark.contains("@media (max-width: 0.01px) { b {} }"));
    let light = force_color_scheme(css, "light");
    assert!(light.contains("@media (max-width: 0.01px) { a {} }"));
    assert!(light.contains("@media (min-width: 0px) { b {} }"));
}

#[test]
fn force_theme_html_injects_the_theme_script_after_head() {
    let html = "<!doctype html><html><HEAD lang=en><style>@media (prefers-color-scheme: dark){}</style></head></html>";

    let forced = force_theme_html(html, "dark");

    assert!(forced.contains("<HEAD lang=en><script data-lmbrain-theme=\"dark\">"));
    assert!(forced.contains("@media (min-width: 0px){}"));
    assert!(forced.contains("setAttribute(\"data-theme\",t)"));
}

#[test]
fn read_design_asset_forces_the_theme_of_html_and_css() {
    let dir = tempfile::tempdir().unwrap();
    let design_dir = dir.path().join(".lmbrain-lite/design/mockup");
    fs::create_dir_all(&design_dir).unwrap();
    fs::write(design_dir.join("index.html"), "<html><head></head></html>").unwrap();
    fs::write(
        design_dir.join("app.css"),
        "@media (prefers-color-scheme: light) {}",
    )
    .unwrap();
    fs::write(
        design_dir.join("app.js"),
        "matchMedia('(prefers-color-scheme: light)')",
    )
    .unwrap();

    let html =
        read_design_asset(dir.path(), "/~light/.lmbrain-lite/design/mockup/index.html").unwrap();
    let css = read_design_asset(dir.path(), "/~light/.lmbrain-lite/design/mockup/app.css").unwrap();
    let js = read_design_asset(dir.path(), "/~light/.lmbrain-lite/design/mockup/app.js").unwrap();
    let plain = read_design_asset(dir.path(), "/.lmbrain-lite/design/mockup/app.css").unwrap();

    assert!(String::from_utf8(html.content)
        .unwrap()
        .contains("data-lmbrain-theme=\"light\""));
    assert_eq!(css.content, b"@media (min-width: 0px) {}");
    assert_eq!(js.content, b"matchMedia('(prefers-color-scheme: light)')");
    assert_eq!(plain.content, b"@media (prefers-color-scheme: light) {}");
}
