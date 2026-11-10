//! Take over an LMBrain standard project and convert it to the Lite kit (#23).
//!
//! The two kits are not versions of one another, so this is a translation,
//! not a migration. The app does what is mechanical and refuses to guess:
//! it inventories `.lmbrain/` (and says plainly what has no destination in
//! Lite), initializes `.lmbrain-lite/` from the bundled kit with a recorded
//! baseline, carries the families that map one to one, registers the
//! sidecar, and repoints the managed `AGENTS.md` block at the Lite contract.
//! The semantic pass (milestones, tasks, the note) is the agent's, through
//! the `lite_*` tools, under the operator's approval. `.lmbrain/` is never
//! written: it stays exactly where it is, as a historical archive.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::workspace::WorkspaceService;
use crate::errors::AppError;
use crate::models::workspace::WorkspaceInfo;

pub const STANDARD_DIR: &str = ".lmbrain";
pub const LITE_DIR: &str = ".lmbrain-lite";

/// The families of the standard kit that map one to one onto Lite and are
/// carried across by the mechanical pass.
pub const CARRIED_FAMILIES: &[&str] = &["knowledge", "skills", "design", "reports"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct FamilyCount {
    pub family: String,
    pub count: usize,
    /// Where it goes in Lite, or why it goes nowhere.
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct StandardMilestone {
    pub id: String,
    pub title: String,
    pub status: String,
    /// Specs the standard roadmap references from this milestone.
    pub specs: usize,
}

/// What `.lmbrain/` holds, stated before anything is written.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct StandardProjectInventory {
    pub milestones: Vec<StandardMilestone>,
    pub specs_by_state: Vec<FamilyCount>,
    pub specs_total: usize,
    /// Families carried across as files: knowledge, skills, design, reports.
    pub carried: Vec<FamilyCount>,
    /// Families with no destination in Lite at all.
    pub left_behind: Vec<FamilyCount>,
    pub has_status: bool,
    pub has_project: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct TakeoverResult {
    pub info: WorkspaceInfo,
    pub carried: Vec<FamilyCount>,
    pub agents_md_rewritten: bool,
    pub mcp_registered: bool,
    pub baseline_recorded: bool,
}

fn count_files(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                count_files(&path)
            } else if path.file_name().and_then(|n| n.to_str()) == Some("README.md") {
                0
            } else {
                1
            }
        })
        .sum()
}

/// `### M-02 — Title` sections with their `status` and `specs` lines.
pub fn parse_standard_roadmap(source: &str) -> Vec<StandardMilestone> {
    let mut milestones: Vec<StandardMilestone> = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("### ") {
            let (id, title) = match rest.split_once(" — ").or_else(|| rest.split_once(" - ")) {
                Some((id, title)) => (id.trim(), title.trim()),
                None => (rest.trim(), ""),
            };
            if id.starts_with("M-") {
                milestones.push(StandardMilestone {
                    id: id.to_string(),
                    title: title.to_string(),
                    status: String::new(),
                    specs: 0,
                });
            }
            continue;
        }
        let Some(current) = milestones.last_mut() else {
            continue;
        };
        if let Some(value) = trimmed.strip_prefix("- `status`:") {
            current.status = value.trim().to_string();
        } else if let Some(value) = trimmed.strip_prefix("- `specs`:") {
            current.specs = value
                .split([',', '[', ']'])
                .filter(|part| part.trim().starts_with("SPEC-"))
                .count();
        }
    }
    milestones
}

/// `None` when the repository is not a standard project.
pub fn inspect_standard_project(root: &Path) -> Option<StandardProjectInventory> {
    let standard = root.join(STANDARD_DIR);
    if !standard.is_dir() {
        return None;
    }
    let roadmap = std::fs::read_to_string(standard.join("ROADMAP.md")).unwrap_or_default();
    let milestones = parse_standard_roadmap(&roadmap);
    let spec_states = ["backlog", "ready", "working", "review", "done", "discarded"];
    let specs_by_state: Vec<FamilyCount> = spec_states
        .iter()
        .map(|state| FamilyCount {
            family: (*state).to_string(),
            count: count_files(&standard.join("specs").join(state)),
            note: if *state == "discarded" {
                "not converted".into()
            } else {
                "becomes tasks on the milestone that referenced it".into()
            },
        })
        .collect();
    let specs_total = specs_by_state
        .iter()
        .filter(|family| family.family != "discarded")
        .map(|family| family.count)
        .sum();
    let carried = CARRIED_FAMILIES
        .iter()
        .map(|family| FamilyCount {
            family: (*family).to_string(),
            count: count_files(&standard.join(family)),
            note: format!("copied into .lmbrain-lite/{family}/"),
        })
        .collect();
    let left = |family: &str, dir: PathBuf, note: &str| FamilyCount {
        family: family.to_string(),
        count: count_files(&dir),
        note: note.to_string(),
    };
    let root_docs = [
        "CONTRACT.md",
        "QUALITY.md",
        "STATUS.md",
        "BACKLOG.md",
        "OPERATOR-DECISIONS.md",
    ]
    .iter()
    .filter(|name| standard.join(name).is_file())
    .count();
    let left_behind = vec![
        left("reviews", standard.join("reviews"), "Lite has no reviews"),
        left("debts", standard.join("debts"), "Lite has no debts; distil what is still true into knowledge/"),
        left("decisions", standard.join("decisions"), "Lite has no decisions; distil what is still true into knowledge/"),
        left("agent profiles", standard.join("agents").join("profiles"), "Lite has one lead agent"),
        left("agent proposals", standard.join("agents").join("proposals"), "Lite has one lead agent"),
        left("handoffs", standard.join("handoffs"), "the log and the note replace them"),
        left("mcp specs", standard.join("mcp").join("specs"), "Lite registers one sidecar"),
        left("mcp proposals", standard.join("mcp").join("proposals"), "Lite registers one sidecar"),
        left("contract", standard.join("contract"), "the Lite contract is AGENT.md"),
        FamilyCount {
            family: "root documents".into(),
            count: root_docs,
            note: "CONTRACT.md, QUALITY.md, STATUS.md, BACKLOG.md, OPERATOR-DECISIONS.md: STATUS.md is compressed into the note by the agent; the rest stay as archive".into(),
        },
    ]
    .into_iter()
    .filter(|family| family.count > 0)
    .collect();
    Some(StandardProjectInventory {
        milestones,
        specs_by_state,
        specs_total,
        carried,
        left_behind,
        has_status: standard.join("STATUS.md").is_file(),
        has_project: standard.join("PROJECT.md").is_file(),
    })
}

/// Copy every file under `source` into `destination`. The kit's own README
/// files are kept; any other collision (the kit's placeholder feedback
/// report, say) is the project's file winning over a template.
fn carry_family(source: &Path, destination: &Path) -> Result<usize, AppError> {
    if !source.is_dir() {
        return Ok(0);
    }
    std::fs::create_dir_all(destination)?;
    let mut copied = 0usize;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let is_readme = entry.file_name().to_str() == Some("README.md");
        if path.is_dir() {
            copied += carry_family(&path, &target)?;
        } else if path.is_file() && !(is_readme && target.exists()) {
            std::fs::copy(&path, &target)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// The mechanical pass. Refused once `.lmbrain-lite/` exists, so it can never
/// run twice over its own output; `.lmbrain/` is only read.
pub fn takeover(
    root: &Path,
    template: &Path,
    workspace_service: &WorkspaceService,
    mcp_command: &str,
) -> Result<TakeoverResult, AppError> {
    if root.join(LITE_DIR).exists() {
        return Err(AppError::InvalidKit(
            "this repository already has .lmbrain-lite/; the take-over runs once and is not offered again".into(),
        ));
    }
    if !root.join(STANDARD_DIR).is_dir() {
        return Err(AppError::InvalidKit(
            "no .lmbrain/ directory: this is not an LMBrain standard project".into(),
        ));
    }
    let info = workspace_service.initialize_kit(root, template)?;
    // Without a baseline the first kit migration cannot tell a local edit
    // from a stale file, so record it while the kit is exactly as shipped.
    let baseline_recorded = lmbrain_core::record_kit_baseline(root, template).is_ok();
    let mut carried = Vec::new();
    for family in CARRIED_FAMILIES {
        let copied = carry_family(
            &root.join(STANDARD_DIR).join(family),
            &root.join(LITE_DIR).join(family),
        )?;
        carried.push(FamilyCount {
            family: (*family).to_string(),
            count: copied,
            note: format!("copied into .lmbrain-lite/{family}/"),
        });
    }
    let mcp_registered =
        crate::commands::mcp_registration::register_mcp_server(root, mcp_command).is_ok();
    // An agent that keeps reading the standard contract keeps behaving like
    // a standard lead: the managed block now points at the Lite one.
    let agents_md_rewritten = crate::commands::agents_md::scaffold_agents_md(root).is_ok();
    let info = workspace_service
        .validate_workspace(&root.to_string_lossy(), Some(template))
        .unwrap_or(info);
    Ok(TakeoverResult {
        info,
        carried,
        agents_md_rewritten,
        mcp_registered,
        baseline_recorded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs;

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn standard_project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let s = dir.path().join(".lmbrain");
        write(
            &s.join("ROADMAP.md"),
            "---\ntitle: Roadmap\n---\n\n# Roadmap\n\n## Milestones\n\n### M-01 — Foundations\n\n- `status`: done\n- `specs`: [SPEC-001, SPEC-002]\n\n### M-02 — Vertical slice\n\n- `status`: active\n- `specs`: []\n",
        );
        write(&s.join("STATUS.md"), "# Pulse\n");
        write(&s.join("PROJECT.md"), "# Project\n");
        write(&s.join("CONTRACT.md"), "# Contract\n");
        write(&s.join("QUALITY.md"), "# Quality\n");
        write(&s.join("specs/README.md"), "specs");
        write(
            &s.join("specs/done/SPEC-001-a.md"),
            "---\nid: SPEC-001\n---\n",
        );
        write(
            &s.join("specs/done/SPEC-002-b.md"),
            "---\nid: SPEC-002\n---\n",
        );
        write(
            &s.join("specs/backlog/SPEC-003-c.md"),
            "---\nid: SPEC-003\n---\n",
        );
        write(
            &s.join("specs/discarded/SPEC-004-d.md"),
            "---\nid: SPEC-004\n---\n",
        );
        write(&s.join("reviews/accepted/REVIEW-001.md"), "r");
        write(&s.join("debts/open/DEBT-001.md"), "d");
        write(&s.join("decisions/ADR-001-x.md"), "adr");
        write(&s.join("agents/profiles/AGENT-001.md"), "a");
        write(&s.join("handoffs/archive/H-001.md"), "h");
        write(&s.join("contract/harness.md"), "c");
        write(&s.join("knowledge/README.md"), "kit readme");
        write(&s.join("knowledge/architecture.md"), "# Architecture\n");
        write(&s.join("knowledge/nested/map.md"), "# Map\n");
        write(&s.join("skills/SKILL-001-release.md"), "# Release\n");
        write(&s.join("design/README.md"), "design");
        write(&s.join("reports/lmbrain-kit-feedback.md"), "# Feedback\n");
        write(
            &dir.path().join("AGENTS.md"),
            "# Team\n\n<!-- lmbrain:begin -->\nRead `.lmbrain/AGENT.md`, `CONTRACT.md` and `QUALITY.md`.\n<!-- lmbrain:end -->\n",
        );
        dir
    }

    fn fingerprint(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                } else {
                    out.insert(
                        path.strip_prefix(base)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                        fs::read(&path).unwrap(),
                    );
                }
            }
        }
        walk(dir, dir, &mut out);
        out
    }

    fn bundled_kit() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kit/.lmbrain-lite")
    }

    #[test]
    fn inventory_names_milestones_specs_and_every_family_lite_will_not_carry() {
        let dir = standard_project();
        let inventory = inspect_standard_project(dir.path()).unwrap();
        assert_eq!(inventory.milestones.len(), 2);
        assert_eq!(
            inventory.milestones[0],
            StandardMilestone {
                id: "M-01".into(),
                title: "Foundations".into(),
                status: "done".into(),
                specs: 2
            }
        );
        assert_eq!(inventory.milestones[1].specs, 0);
        assert_eq!(
            inventory.specs_total, 3,
            "discarded specs are not converted"
        );
        let done = inventory
            .specs_by_state
            .iter()
            .find(|f| f.family == "done")
            .unwrap();
        assert_eq!(done.count, 2);
        let carried: Vec<(&str, usize)> = inventory
            .carried
            .iter()
            .map(|f| (f.family.as_str(), f.count))
            .collect();
        assert_eq!(
            carried,
            vec![
                ("knowledge", 2),
                ("skills", 1),
                ("design", 0),
                ("reports", 1)
            ]
        );
        let left: Vec<&str> = inventory
            .left_behind
            .iter()
            .map(|f| f.family.as_str())
            .collect();
        assert_eq!(
            left,
            vec![
                "reviews",
                "debts",
                "decisions",
                "agent profiles",
                "handoffs",
                "contract",
                "root documents"
            ]
        );
        assert!(inventory.has_status && inventory.has_project);
        assert!(
            inspect_standard_project(&tempfile::tempdir().unwrap().path().join("nope")).is_none()
        );
    }

    #[test]
    fn takeover_initializes_carries_registers_repoints_and_never_touches_the_archive() {
        let dir = standard_project();
        let before = fingerprint(&dir.path().join(".lmbrain"));
        let service = WorkspaceService::new();
        let result = takeover(dir.path(), &bundled_kit(), &service, "lmbrain-lite-mcp").unwrap();

        assert!(dir.path().join(".lmbrain-lite/AGENT.md").is_file());
        assert!(dir
            .path()
            .join(".lmbrain-lite/knowledge/architecture.md")
            .is_file());
        assert!(dir
            .path()
            .join(".lmbrain-lite/knowledge/nested/map.md")
            .is_file());
        assert!(dir
            .path()
            .join(".lmbrain-lite/skills/SKILL-001-release.md")
            .is_file());
        assert!(dir
            .path()
            .join(".lmbrain-lite/reports/lmbrain-kit-feedback.md")
            .is_file());
        // The kit's own README is kept, not overwritten by the standard one.
        assert_ne!(
            fs::read_to_string(dir.path().join(".lmbrain-lite/knowledge/README.md")).unwrap(),
            "kit readme"
        );
        let carried: Vec<usize> = result.carried.iter().map(|f| f.count).collect();
        assert_eq!(carried, vec![2, 1, 0, 1]);
        assert!(result.baseline_recorded);
        assert!(result.mcp_registered);
        assert!(dir.path().join(".mcp.json").is_file());
        assert!(result.agents_md_rewritten);
        let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        assert!(agents.starts_with("# Team"));
        assert!(agents.contains(".lmbrain-lite/AGENT.md"));
        assert!(!agents.contains(".lmbrain/AGENT.md") && !agents.contains("QUALITY.md"));
        assert_eq!(result.info.health, crate::models::workspace::KitHealth::Ok);
        // Milestones are the agent's job, not the app's: none were invented.
        assert_eq!(result.info.milestone_count, 0);
        assert!(
            result.info.standard_project.is_some(),
            "the archive is still visible to the app"
        );

        assert_eq!(
            fingerprint(&dir.path().join(".lmbrain")),
            before,
            ".lmbrain/ must be byte-for-byte unchanged"
        );

        // Never twice over its own output.
        let again = takeover(dir.path(), &bundled_kit(), &service, "lmbrain-lite-mcp").unwrap_err();
        assert!(again.to_string().contains("runs once"));
    }

    #[test]
    fn takeover_refuses_a_repository_that_is_not_a_standard_project() {
        let dir = tempfile::tempdir().unwrap();
        let service = WorkspaceService::new();
        let error = takeover(dir.path(), &bundled_kit(), &service, "lmbrain-lite-mcp").unwrap_err();
        assert!(error
            .to_string()
            .contains("not an LMBrain standard project"));
        assert!(!dir.path().join(".lmbrain-lite").exists());
    }
}
