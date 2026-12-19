//! The kit documents are brain documentation, and the agents copy their
//! style. They must pass the mechanical ASD-STE100 checks (0.2.3).

use std::path::PathBuf;

use lmbrain_core::writing::{check_text, TextKind, WritingRule};

fn kit() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kit/.lmbrain-lite")
}

/// The kit-owned documents that this release brings into compliance.
const CHECKED: &[&str] = &[
    "WRITING.md",
    "AGENT.md",
    "OPERATOR.md",
    "README.md",
    "UPGRADING.md",
    "mcp/README.md",
    "milestones/README.md",
    "knowledge/README.md",
    "skills/README.md",
    "design/README.md",
    "reports/README.md",
    "memory/README.md",
    "profiles/gamedev/GAMEDEV.md",
    "profiles/gamedev/overlay/skills/visual-review.md",
    "profiles/gamedev/engines/unreal/skills/capture-unreal.md",
    "profiles/gamedev/engines/unreal/skills/game-harness.md",
    "profiles/gamedev/engines/unreal/skills/engine-hygiene.md",
    "profiles/gamedev/engines/unreal/skills/asset-intake.md",
    "profiles/gamedev/engines/unreal/skills/perf-measure.md",
    "profiles/gamedev/engines/unreal/skills/spatial-sanity.md",
];

/// The text after the front matter of a skill. The front matter is data.
fn without_front_matter(text: &str) -> &str {
    text.strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n").map(|end| &rest[end + 5..]))
        .unwrap_or(text)
}

#[test]
fn kit_documents_pass_the_mechanical_writing_checks() {
    let mut failures = Vec::new();
    for name in CHECKED {
        let text = std::fs::read_to_string(kit().join(name))
            .unwrap_or_else(|error| panic!("cannot read {name}: {error}"))
            .replace("\r\n", "\n");
        for warning in check_text(name, without_front_matter(&text), TextKind::Descriptive) {
            if warning.rule != WritingRule::PassiveVoice {
                failures.push(format!("{name}: {:?}: {}", warning.rule, warning.excerpt));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// #88: before the profile change, the gamedev prompts tell the lead to read
/// only files that a standard kit has.
#[test]
fn the_gamedev_prompts_read_only_files_of_a_standard_kit_before_the_profile_change() {
    for name in [
        "gamedev-conversion-prompt.md",
        "gamedev-bootstrap-prompt.md",
    ] {
        let text = std::fs::read_to_string(kit().join("templates").join(name)).unwrap();
        let (before, after) = text.split_once("Call `lite_profile_set`").expect(name);
        let mut checked = 0;
        for line in before
            .lines()
            .filter(|line| line.to_lowercase().contains("read "))
        {
            for path in line
                .split('`')
                .skip(1)
                .step_by(2)
                .filter_map(|path| path.strip_prefix(".lmbrain-lite/"))
            {
                assert!(kit().join(path).exists(), "{name} reads {path}");
                checked += 1;
            }
        }
        assert_eq!(checked, 3, "{name}");
        assert!(!before.contains("PROFILE.json"), "{name}");
        assert!(!before.contains("engine skills"), "{name}");
        assert!(after.contains("read the new engine skills"), "{name}");
    }
}
