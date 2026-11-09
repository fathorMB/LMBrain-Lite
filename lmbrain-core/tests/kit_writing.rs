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
];

#[test]
fn kit_documents_pass_the_mechanical_writing_checks() {
    let mut failures = Vec::new();
    for name in CHECKED {
        let text = std::fs::read_to_string(kit().join(name))
            .unwrap_or_else(|error| panic!("cannot read {name}: {error}"));
        for warning in check_text(name, &text, TextKind::Descriptive) {
            if warning.rule != WritingRule::PassiveVoice {
                failures.push(format!("{name}: {:?}: {}", warning.rule, warning.excerpt));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
