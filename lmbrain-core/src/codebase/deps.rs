//! The dependencies that the manifests of the workspace declare. Each
//! ecosystem is read from its manifest files and, when there is one, from its
//! lock file. Nothing is downloaded and no build tool is started.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

use super::areas::is_test_path;
use super::CodeDependencies;

type Names = BTreeSet<String>;

/// The names that one ecosystem declares.
#[derive(Default)]
struct Ecosystem {
    manifests: u32,
    direct: Names,
    dev: Names,
    /// The packages of the workspace itself. They are not dependencies.
    local: Names,
    /// The resolved packages of the lock files. `None` when there is no lock
    /// file.
    locked: Option<Names>,
}

impl Ecosystem {
    fn locked(&mut self) -> &mut Names {
        self.locked.get_or_insert_with(Names::new)
    }

    fn finish(mut self, name: &str) -> Option<CodeDependencies> {
        if self.manifests == 0 {
            return None;
        }
        for local in &self.local {
            self.direct.remove(local);
            self.dev.remove(local);
        }
        let dev = self.dev.difference(&self.direct).count() as u32;
        Some(CodeDependencies {
            ecosystem: name.to_string(),
            manifests: self.manifests,
            direct: self.direct.len() as u32,
            dev,
            total: self.locked.map(|locked| locked.len() as u32),
        })
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn table_keys(value: Option<&toml::Value>, into: &mut Names) {
    if let Some(table) = value.and_then(toml::Value::as_table) {
        into.extend(table.keys().cloned());
    }
}

// ─── Cargo ────────────────────────────────────────────────────────

fn cargo_manifest(text: &str, eco: &mut Ecosystem) {
    let Ok(manifest) = text.parse::<toml::Table>() else {
        return;
    };
    eco.manifests += 1;
    if let Some(name) = manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
    {
        eco.local.insert(name.to_string());
    }
    table_keys(manifest.get("dependencies"), &mut eco.direct);
    table_keys(
        manifest
            .get("workspace")
            .and_then(|workspace| workspace.get("dependencies")),
        &mut eco.direct,
    );
    table_keys(manifest.get("dev-dependencies"), &mut eco.dev);
    table_keys(manifest.get("build-dependencies"), &mut eco.dev);
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for target in targets.values() {
            table_keys(target.get("dependencies"), &mut eco.direct);
            table_keys(target.get("dev-dependencies"), &mut eco.dev);
            table_keys(target.get("build-dependencies"), &mut eco.dev);
        }
    }
}

/// The `[[package]]` entries of a TOML lock file that have a `source`. An
/// entry with no source is a package of the workspace.
fn toml_lock(text: &str, need_source: bool, into: &mut Names) {
    for block in text.split("[[package]]").skip(1) {
        let field = |key: &str| {
            block.lines().find_map(|line| {
                line.strip_prefix(key)
                    .and_then(|rest| rest.trim_start().strip_prefix('='))
                    .map(|value| value.trim().trim_matches('"').to_string())
            })
        };
        if need_source && field("source").is_none() {
            continue;
        }
        if let Some(name) = field("name") {
            into.insert(format!("{name} {}", field("version").unwrap_or_default()));
        }
    }
}

// ─── npm ──────────────────────────────────────────────────────────

fn object_keys(value: Option<&Value>, into: &mut Names) {
    if let Some(object) = value.and_then(Value::as_object) {
        into.extend(object.keys().cloned());
    }
}

fn npm_manifest(text: &str, eco: &mut Ecosystem) {
    let Ok(manifest) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
        return;
    };
    eco.manifests += 1;
    if let Some(name) = manifest.get("name").and_then(Value::as_str) {
        eco.local.insert(name.to_string());
    }
    object_keys(manifest.get("dependencies"), &mut eco.direct);
    object_keys(manifest.get("optionalDependencies"), &mut eco.direct);
    object_keys(manifest.get("devDependencies"), &mut eco.dev);
}

fn npm_package_lock(text: &str, into: &mut Names) {
    let Ok(lock) = serde_json::from_str::<Value>(text) else {
        return;
    };
    if let Some(packages) = lock.get("packages").and_then(Value::as_object) {
        for (key, package) in packages {
            if let Some((_, name)) = key.rsplit_once("node_modules/") {
                let version = package
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                into.insert(format!("{name} {version}"));
            }
        }
    }
}

/// The keys of the `packages:` section of `pnpm-lock.yaml`.
fn pnpm_lock(text: &str, into: &mut Names) {
    let mut in_packages = false;
    for line in text.lines() {
        if !line.starts_with(' ') && !line.trim().is_empty() {
            in_packages = line.trim_end() == "packages:";
            continue;
        }
        if in_packages && line.starts_with("  ") && !line.starts_with("   ") {
            let key = line
                .trim()
                .trim_end_matches(':')
                .trim_matches(|c| c == '\'' || c == '"');
            if !key.is_empty() {
                into.insert(key.to_string());
            }
        }
    }
}

/// The entries of `yarn.lock`: the lines that start in the first column.
fn yarn_lock(text: &str, into: &mut Names) {
    for line in text.lines() {
        if line.starts_with(|c: char| c.is_whitespace() || c == '#')
            || !line.trim_end().ends_with(':')
        {
            continue;
        }
        let key = line.trim_end().trim_end_matches(':');
        if key != "__metadata" {
            into.insert(key.to_string());
        }
    }
}

// ─── Python ───────────────────────────────────────────────────────

/// The package name of a requirement such as `Requests[socks]>=2 ; extra`.
fn requirement_name(requirement: &str) -> Option<String> {
    static NAME: OnceLock<Regex> = OnceLock::new();
    let name = NAME
        .get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]*").expect("static regex"))
        .find(requirement.trim())?;
    Some(name.as_str().to_ascii_lowercase().replace(['_', '.'], "-"))
}

fn requirement_list(value: Option<&toml::Value>, into: &mut Names) {
    if let Some(list) = value.and_then(toml::Value::as_array) {
        into.extend(
            list.iter()
                .filter_map(toml::Value::as_str)
                .filter_map(requirement_name),
        );
    }
}

fn requirement_groups(value: Option<&toml::Value>, into: &mut Names) {
    if let Some(groups) = value.and_then(toml::Value::as_table) {
        for group in groups.values() {
            requirement_list(Some(group), into);
        }
    }
}

fn poetry_names(value: Option<&toml::Value>, into: &mut Names) {
    if let Some(table) = value.and_then(toml::Value::as_table) {
        into.extend(
            table
                .keys()
                .filter(|name| name.as_str() != "python")
                .filter_map(|name| requirement_name(name)),
        );
    }
}

fn pyproject(text: &str, eco: &mut Ecosystem) {
    let Ok(manifest) = text.parse::<toml::Table>() else {
        return;
    };
    let project = manifest.get("project");
    let poetry = manifest.get("tool").and_then(|tool| tool.get("poetry"));
    if project.is_none() && poetry.is_none() && manifest.get("dependency-groups").is_none() {
        // A `pyproject.toml` that only configures tools is not a manifest.
        return;
    }
    eco.manifests += 1;
    if let Some(name) = project
        .or(poetry)
        .and_then(|table| table.get("name"))
        .and_then(toml::Value::as_str)
        .and_then(requirement_name)
    {
        eco.local.insert(name);
    }
    requirement_list(
        project.and_then(|project| project.get("dependencies")),
        &mut eco.direct,
    );
    requirement_groups(
        project.and_then(|project| project.get("optional-dependencies")),
        &mut eco.dev,
    );
    requirement_groups(manifest.get("dependency-groups"), &mut eco.dev);
    if let Some(poetry) = poetry {
        poetry_names(poetry.get("dependencies"), &mut eco.direct);
        poetry_names(poetry.get("dev-dependencies"), &mut eco.dev);
        if let Some(groups) = poetry.get("group").and_then(toml::Value::as_table) {
            for group in groups.values() {
                poetry_names(group.get("dependencies"), &mut eco.dev);
            }
        }
    }
}

fn requirements_file(name: &str, text: &str, eco: &mut Ecosystem) {
    eco.manifests += 1;
    let lower = name.to_ascii_lowercase();
    let dev = lower.contains("dev") || lower.contains("test");
    let into = if dev { &mut eco.dev } else { &mut eco.direct };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
            continue;
        }
        if let Some(name) = requirement_name(line) {
            into.insert(name);
        }
    }
}

fn is_requirements_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("requirements") && lower.ends_with(".txt")
}

// ─── .NET ─────────────────────────────────────────────────────────

fn dotnet_references(text: &str, tag: &str, into: &mut Names) {
    static REFERENCE: OnceLock<Regex> = OnceLock::new();
    let reference = REFERENCE.get_or_init(|| {
        Regex::new(r#"<(PackageReference|PackageVersion)\s[^>]*?\bInclude\s*=\s*"([^"]+)""#)
            .expect("static regex")
    });
    for capture in reference.captures_iter(text) {
        if &capture[1] == tag {
            into.insert(capture[2].to_ascii_lowercase());
        }
    }
}

fn is_dotnet_project(name: &str) -> bool {
    [".csproj", ".fsproj", ".vbproj"]
        .iter()
        .any(|extension| name.ends_with(extension))
}

// ─── Go ───────────────────────────────────────────────────────────

fn go_mod(text: &str, eco: &mut Ecosystem) {
    eco.manifests += 1;
    let mut in_block = false;
    for line in text.lines() {
        let line = line.trim();
        let requirement = if in_block {
            if line == ")" {
                in_block = false;
                continue;
            }
            line
        } else if line == "require (" {
            in_block = true;
            continue;
        } else if let Some(rest) = line.strip_prefix("require ") {
            rest.trim()
        } else {
            continue;
        };
        let (spec, comment) = requirement.split_once("//").unwrap_or((requirement, ""));
        let Some(module) = spec.split_whitespace().next() else {
            continue;
        };
        eco.locked().insert(module.to_string());
        if comment.trim() != "indirect" {
            eco.direct.insert(module.to_string());
        }
    }
}

/// Read the manifests of all the ecosystems. `paths` is the full file list
/// of the workspace and `read` gives the text of one of them.
pub fn dependencies(
    paths: &[String],
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<CodeDependencies> {
    let mut cargo = Ecosystem::default();
    let mut npm = Ecosystem::default();
    let mut python = Ecosystem::default();
    let mut dotnet = Ecosystem::default();
    let mut go = Ecosystem::default();
    let mut central_versions = Names::new();

    for path in paths {
        let name = file_name(path);
        let text = || read(path).unwrap_or_default();
        match name {
            "Cargo.toml" => cargo_manifest(&text(), &mut cargo),
            "Cargo.lock" => toml_lock(&text(), true, cargo.locked()),
            "package.json" => npm_manifest(&text(), &mut npm),
            "package-lock.json" => npm_package_lock(&text(), npm.locked()),
            "pnpm-lock.yaml" => pnpm_lock(&text(), npm.locked()),
            "yarn.lock" => yarn_lock(&text(), npm.locked()),
            "pyproject.toml" => pyproject(&text(), &mut python),
            "poetry.lock" | "uv.lock" => toml_lock(&text(), false, python.locked()),
            "go.mod" => go_mod(&text(), &mut go),
            "Directory.Packages.props" => {
                dotnet_references(&text(), "PackageVersion", &mut central_versions)
            }
            _ if is_requirements_file(name) => requirements_file(name, &text(), &mut python),
            _ if is_dotnet_project(name) => {
                dotnet.manifests += 1;
                let into = if is_test_path(path) {
                    &mut dotnet.dev
                } else {
                    &mut dotnet.direct
                };
                dotnet_references(&text(), "PackageReference", into);
            }
            _ => {}
        }
    }
    // A central version with no reference is not a dependency of a project.
    // It only counts when no project file names its packages.
    if dotnet.manifests > 0 && dotnet.direct.is_empty() && dotnet.dev.is_empty() {
        dotnet.direct = central_versions;
    }
    // The packages of the Python lock include the project itself.
    if let Some(locked) = python.locked.as_mut() {
        let local = python.local.clone();
        locked.retain(|entry| !local.contains(entry.split(' ').next().unwrap_or_default()));
    }

    [
        cargo.finish("cargo"),
        npm.finish("npm"),
        python.finish("python"),
        dotnet.finish("dotnet"),
        go.finish("go"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn run(files: &[(&str, &str)]) -> Vec<CodeDependencies> {
        let map: HashMap<String, String> = files
            .iter()
            .map(|(path, text)| ((*path).to_string(), (*text).to_string()))
            .collect();
        let mut paths: Vec<String> = map.keys().cloned().collect();
        paths.sort();
        dependencies(&paths, &|path| map.get(path).cloned())
    }

    fn one(files: &[(&str, &str)], ecosystem: &str) -> CodeDependencies {
        run(files)
            .into_iter()
            .find(|row| row.ecosystem == ecosystem)
            .unwrap_or_else(|| panic!("no {ecosystem} row"))
    }

    #[test]
    fn cargo_manifests_and_the_lock_file_are_read() {
        let row = one(
            &[
                (
                    "Cargo.toml",
                    "[workspace]\nmembers = [\"core\"]\n[workspace.dependencies]\nserde = \"1\"\ncore = { path = \"core\" }\nregex = \"1\"\n",
                ),
                (
                    "core/Cargo.toml",
                    "[package]\nname = \"core\"\n[dependencies]\nserde.workspace = true\n[dev-dependencies]\ntempfile = \"3\"\nserde = \"1\"\n[build-dependencies]\ncc = \"1\"\n[target.'cfg(windows)'.dependencies]\nwinapi = \"0.3\"\n",
                ),
                (
                    "Cargo.lock",
                    "version = 3\n\n[[package]]\nname = \"core\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n[[package]]\nname = \"regex\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n[[package]]\nname = \"memchr\"\nversion = \"2.0.0\"\nsource = \"registry\"\n",
                ),
            ],
            "cargo",
        );
        assert_eq!(row.manifests, 2);
        // serde, regex, winapi. `core` is a package of the workspace.
        assert_eq!(row.direct, 3);
        // tempfile, cc. `serde` is a direct dependency.
        assert_eq!(row.dev, 2);
        assert_eq!(row.total, Some(3));
    }

    #[test]
    fn npm_manifests_and_the_lock_files_are_read() {
        let manifest = r#"{"name":"app","dependencies":{"react":"19"},"optionalDependencies":{"fsevents":"2"},"devDependencies":{"vite":"7","react":"19"}}"#;
        let row = one(
            &[
                ("package.json", manifest),
                (
                    "package-lock.json",
                    r#"{"packages":{"":{"name":"app"},"node_modules/react":{"version":"19.0.0"},"node_modules/vite":{"version":"7.0.0"},"node_modules/vite/node_modules/esbuild":{"version":"0.25.0"}}}"#,
                ),
            ],
            "npm",
        );
        assert_eq!(
            (row.manifests, row.direct, row.dev, row.total),
            (1, 2, 1, Some(3))
        );

        let pnpm = one(
            &[
                ("package.json", manifest),
                (
                    "pnpm-lock.yaml",
                    "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      react:\n        specifier: 19\n\npackages:\n\n  react@19.0.0:\n    resolution: {integrity: x}\n\n  '@types/node@22.0.0':\n    resolution: {integrity: y}\n\nsnapshots:\n\n  react@19.0.0: {}\n",
                ),
            ],
            "npm",
        );
        assert_eq!(pnpm.total, Some(2));

        let yarn = one(
            &[
                ("package.json", manifest),
                (
                    "yarn.lock",
                    "# yarn lockfile v1\n\nreact@^19.0.0:\n  version \"19.0.0\"\n\n\"@types/node@^22\":\n  version \"22.0.0\"\n",
                ),
            ],
            "npm",
        );
        assert_eq!(yarn.total, Some(2));

        assert_eq!(one(&[("package.json", manifest)], "npm").total, None);
    }

    #[test]
    fn python_manifests_are_read() {
        let row = one(
            &[
                (
                    "pyproject.toml",
                    "[project]\nname = \"My_App\"\ndependencies = [\"Requests[socks]>=2\", \"click ; python_version > '3.8'\"]\n[project.optional-dependencies]\ndev = [\"pytest>=8\", \"requests\"]\n[dependency-groups]\nlint = [\"ruff\"]\n",
                ),
                ("requirements.txt", "# pinned\nflask==3.0\n-r other.txt\n\nclick\n"),
                ("requirements-dev.txt", "black\n"),
                (
                    "uv.lock",
                    "[[package]]\nname = \"my-app\"\nversion = \"0.1\"\n\n[[package]]\nname = \"requests\"\nversion = \"2.0\"\n\n[[package]]\nname = \"urllib3\"\nversion = \"2.0\"\n",
                ),
            ],
            "python",
        );
        assert_eq!(row.manifests, 3);
        // requests, click, flask.
        assert_eq!(row.direct, 3);
        // pytest, ruff, black.
        assert_eq!(row.dev, 3);
        assert_eq!(row.total, Some(2));

        let poetry = one(
            &[(
                "pyproject.toml",
                "[tool.poetry]\nname = \"x\"\n[tool.poetry.dependencies]\npython = \"^3.12\"\nhttpx = \"*\"\n[tool.poetry.group.dev.dependencies]\npytest = \"*\"\n",
            )],
            "python",
        );
        assert_eq!((poetry.direct, poetry.dev, poetry.total), (1, 1, None));

        assert!(run(&[("pyproject.toml", "[tool.ruff]\nline-length = 100\n")]).is_empty());
    }

    #[test]
    fn dotnet_project_files_are_read() {
        let row = one(
            &[
                (
                    "src/App/App.csproj",
                    "<Project>\n  <ItemGroup>\n    <PackageReference Include=\"Serilog\" Version=\"4.0.0\" />\n    <PackageReference Version=\"8.0.0\" Include=\"Dapper\" />\n    <ProjectReference Include=\"..\\Lib\\Lib.csproj\" />\n  </ItemGroup>\n</Project>\n",
                ),
                (
                    "tests/App.Tests/App.Tests.csproj",
                    "<Project>\n  <ItemGroup>\n    <PackageReference Include=\"xunit\" />\n    <PackageReference Include=\"Serilog\" />\n  </ItemGroup>\n</Project>\n",
                ),
                (
                    "Directory.Packages.props",
                    "<Project><ItemGroup><PackageVersion Include=\"xunit\" Version=\"2.9.0\" /></ItemGroup></Project>",
                ),
            ],
            "dotnet",
        );
        assert_eq!(
            (row.manifests, row.direct, row.dev, row.total),
            (2, 2, 1, None)
        );
    }

    #[test]
    fn go_modules_are_read() {
        let row = one(
            &[(
                "go.mod",
                "module example.com/app\n\ngo 1.23\n\nrequire github.com/a/one v1.0.0\n\nrequire (\n\tgithub.com/b/two v2.0.0\n\tgithub.com/c/three v0.1.0 // indirect\n)\n",
            )],
            "go",
        );
        assert_eq!(
            (row.manifests, row.direct, row.dev, row.total),
            (1, 2, 0, Some(3))
        );
    }

    #[test]
    fn a_workspace_with_no_manifest_gives_no_row() {
        assert!(run(&[("src/main.c", "int main() {}")]).is_empty());
    }
}
