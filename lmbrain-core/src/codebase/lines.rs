//! Line and test counts for one file, with `tokei`.

use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use tokei::{Config, LanguageType};

use super::areas::{rust_test_lines, Category, Classifier};

/// A file larger than this is not source code that a person wrote.
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// Languages that tokei knows but that are images or data dumps.
const IGNORED_LANGUAGES: &[&str] = &["SVG"];

/// The language of a file, from its name only. The content is not read,
/// thus the result is the same for the working tree and for a past commit.
pub fn detect_language(path: &str) -> Option<LanguageType> {
    let name = path.rsplit('/').next()?;
    // The parent folder does not exist. A name with no extension is then
    // not opened to look for a shebang line.
    let probe = Path::new("lmbrain-no-such-folder").join(name);
    let language = LanguageType::from_path(&probe, &Config::default())?;
    (!IGNORED_LANGUAGES.contains(&language.name())).then_some(language)
}

/// The counts of one file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileCount {
    /// Code lines that are not in a test.
    pub code: u32,
    pub comments: u32,
    pub blanks: u32,
    /// Code lines of an inline test module. Only a production file has them.
    pub inline_test_code: u32,
    pub inline_test_comments: u32,
    pub inline_test_blanks: u32,
    pub tests: u32,
    /// For a Rust production file: one flag for each line, true for a line of
    /// an inline test module.
    pub test_lines: Option<Vec<bool>>,
}

fn stats(language: LanguageType, text: &[u8]) -> (u32, u32, u32) {
    let stats = language
        .parse_from_slice(text, &Config::default())
        .summarise();
    (
        stats.code as u32,
        stats.comments as u32,
        stats.blanks as u32,
    )
}

fn regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("static regex"))
}

/// The test cases of a file, by the pattern of its language.
pub fn count_tests(language: &str, category: Category, text: &str) -> u32 {
    static RUST: OnceLock<Regex> = OnceLock::new();
    static SCRIPT: OnceLock<Regex> = OnceLock::new();
    static PYTHON: OnceLock<Regex> = OnceLock::new();
    static CSHARP: OnceLock<Regex> = OnceLock::new();
    static GO: OnceLock<Regex> = OnceLock::new();
    static JVM: OnceLock<Regex> = OnceLock::new();
    let in_test_file = category == Category::Test;
    let pattern = match language {
        "Rust" => regex(&RUST, r"(?m)^\s*#\[(?:\w+::)*test\b[^\]]*\]"),
        "TypeScript" | "JavaScript" | "TSX" | "JSX" | "Vue" | "Svelte" if in_test_file => {
            regex(&SCRIPT, r"(?m)^\s*(?:it|test)(?:\.\w+)*\(")
        }
        "Python" if in_test_file => regex(&PYTHON, r"(?m)^\s*(?:async\s+)?def\s+test_\w*\s*\("),
        "C#" | "F#" | "Visual Basic" => regex(
            &CSHARP,
            r"(?m)^\s*[\[<]\s*(?:Fact|Theory|Test|TestCase|TestMethod|DataTestMethod)\b",
        ),
        "Go" if in_test_file => regex(&GO, r"(?m)^func\s+Test\w*\s*\("),
        "Java" | "Kotlin" | "Scala" | "Groovy" => {
            regex(&JVM, r"(?m)^\s*@(?:Test|ParameterizedTest|RepeatedTest)\b")
        }
        _ => return 0,
    };
    pattern.find_iter(text).count() as u32
}

/// Count one file. A Rust production file is split: the lines of its inline
/// test modules are counted as test lines.
pub fn count_file(
    path: &str,
    language: LanguageType,
    category: Category,
    bytes: &[u8],
    classifier: &Classifier,
) -> FileCount {
    let text = String::from_utf8_lossy(bytes);
    let mut count = FileCount::default();
    if matches!(category, Category::Prod | Category::Test) {
        count.tests = count_tests(language.name(), category, &text)
            + classifier.count_configured_tests(path, &text);
    }
    if category == Category::Prod && language == LanguageType::Rust {
        let marked = rust_test_lines(&text);
        if marked.iter().any(|flag| *flag) {
            let mut production = String::with_capacity(text.len());
            let mut test = String::new();
            for (line, flag) in text.lines().zip(&marked) {
                let target = if *flag { &mut test } else { &mut production };
                target.push_str(line);
                target.push('\n');
            }
            (count.code, count.comments, count.blanks) = stats(language, production.as_bytes());
            (
                count.inline_test_code,
                count.inline_test_comments,
                count.inline_test_blanks,
            ) = stats(language, test.as_bytes());
            count.test_lines = Some(marked);
            return count;
        }
    }
    (count.code, count.comments, count.blanks) = stats(language, bytes);
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codebase::areas::CodeAreasConfig;

    fn classifier() -> Classifier {
        Classifier::new(&CodeAreasConfig::default()).unwrap()
    }

    #[test]
    fn the_language_comes_from_the_name() {
        let name = |path: &str| detect_language(path).map(LanguageType::name);
        assert_eq!(name("engine/src/a.rs"), Some("Rust"));
        assert_eq!(name("app/src/a.ts"), Some("TypeScript"));
        assert_eq!(name("app/src/a.tsx"), Some("TSX"));
        assert_eq!(name("pkg/a.py"), Some("Python"));
        assert_eq!(name("src/A.cs"), Some("C#"));
        assert_eq!(name("go/a.go"), Some("Go"));
        assert_eq!(name("README.md"), Some("Markdown"));
        assert_eq!(name("Makefile"), Some("Makefile"));
        assert_eq!(name("assets/logo.svg"), None);
        assert_eq!(name("assets/logo.png"), None);
        assert_eq!(name("bin/run"), None);
    }

    #[test]
    fn the_test_patterns_count_the_cases_of_each_language() {
        let rust = "#[test]\nfn a() {}\n    #[tokio::test]\nasync fn b() {}\n#[tokio::test(flavor = \"multi_thread\")]\nasync fn c() {}\n#[test_case(1)]\nfn d() {}\n// #[test]\n";
        assert_eq!(count_tests("Rust", Category::Prod, rust), 3);

        let script = "describe('x', () => {\n  it('a', () => {});\n  test('b', () => {});\n  it.each([1])('c', () => {});\n  test.skip('d', () => {});\n  submit('e');\n});\n";
        assert_eq!(count_tests("TypeScript", Category::Test, script), 4);
        assert_eq!(count_tests("TypeScript", Category::Prod, script), 0);

        let python = "def test_a():\n    pass\n\nclass TestX:\n    async def test_b(self):\n        pass\n\ndef helper_test():\n    pass\n";
        assert_eq!(count_tests("Python", Category::Test, python), 2);

        let csharp = "[Fact]\npublic void A() {}\n    [Theory]\n    [InlineData(1)]\npublic void B(int x) {}\n[Test]\npublic void C() {}\n[TestMethod]\npublic void D() {}\n[TestClass]\npublic class E {}\n";
        assert_eq!(count_tests("C#", Category::Test, csharp), 4);

        let go = "func TestA(t *testing.T) {}\nfunc helper() {}\nfunc TestB(t *testing.T) {}\nfunc Testify() {}\n";
        assert_eq!(count_tests("Go", Category::Test, go), 3);

        let java =
            "@Test\nvoid a() {}\n  @ParameterizedTest\n  void b() {}\n@TestFactory\nvoid c() {}\n";
        assert_eq!(count_tests("Java", Category::Test, java), 2);

        assert_eq!(count_tests("CSS", Category::Test, "it('a')"), 0);
    }

    #[test]
    fn the_configuration_adds_test_counters() {
        let config: CodeAreasConfig = serde_json::from_str(
            r#"{"test_counters":[{"glob":"**/*.feature","pattern":"^\\s*Scenario:"}]}"#,
        )
        .unwrap();
        let classifier = Classifier::new(&config).unwrap();
        let text = "Feature: x\n  Scenario: a\n  Scenario: b\n";
        assert_eq!(
            classifier.count_configured_tests("features/login.feature", text),
            2
        );
        assert_eq!(
            classifier.count_configured_tests("features/login.txt", text),
            0
        );
    }

    #[test]
    fn a_rust_production_file_gives_its_inline_tests_as_test_lines() {
        let text = "// a comment\npub fn a() -> u32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    // check\n    #[test]\n    fn t() {\n        assert_eq!(a(), 1);\n    }\n}\n";
        let count = count_file(
            "src/a.rs",
            LanguageType::Rust,
            Category::Prod,
            text.as_bytes(),
            &classifier(),
        );
        assert_eq!((count.code, count.comments, count.blanks), (3, 1, 1));
        assert_eq!(
            (
                count.inline_test_code,
                count.inline_test_comments,
                count.inline_test_blanks
            ),
            (8, 1, 1)
        );
        assert_eq!(count.tests, 1);
        assert!(count.test_lines.is_some());

        let whole = count_file(
            "tests/a.rs",
            LanguageType::Rust,
            Category::Test,
            text.as_bytes(),
            &classifier(),
        );
        assert_eq!((whole.code, whole.inline_test_code), (11, 0));
        assert!(whole.test_lines.is_none());
    }
}
