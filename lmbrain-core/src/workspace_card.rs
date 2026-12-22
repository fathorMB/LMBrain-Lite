//! A light digest of one workspace for the launch screen (#38).
//!
//! The picker shows a card for each recent workspace. A card needs the
//! progress of the active milestone, the log activity of the last days, the
//! last log lines, the open diagnostics and the last code snapshot. This
//! module reads only these items, for one workspace that is not open.

use std::path::Path;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::codebase::{read_code_history, CodeSnapshotHead};
use crate::diagnostics::{build_diagnostics, Diagnostic};
use crate::insights::parse_timestamp;
use crate::lite::{log_read, read_roadmap, LogEntry, Milestone, KIT_DIR};

/// The number of days in [`WorkspaceCard::activity`].
pub const CARD_ACTIVITY_DAYS: usize = 14;
/// The number of lines in [`WorkspaceCard::recent_log`].
pub const CARD_LOG_LINES: usize = 5;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct WorkspaceCard {
    pub path: String,
    /// False when the folder does not exist any more.
    pub exists: bool,
    /// True when the folder has a `.lmbrain-lite/` directory.
    pub has_kit: bool,
    /// The app fills the git fields; the core does not run git.
    pub branch: Option<String>,
    pub is_clean: Option<bool>,
    pub active_milestone: Option<Milestone>,
    /// The log lines of each day, oldest first. The last item is `today`.
    pub activity: Vec<u32>,
    /// The newest log lines, newest first.
    pub recent_log: Vec<LogEntry>,
    /// The diagnostics with severity warning or error.
    pub diagnostics: Vec<Diagnostic>,
    /// The newest milestone snapshot of the code, when there is one.
    pub code: Option<CodeSnapshotHead>,
    /// The production lines that the newest snapshot added to the snapshot before it.
    pub code_lines_added: Option<i32>,
    /// The kit profile from `PROFILE.json`, for example `gamedev`. `None` without a kit.
    pub profile: Option<String>,
    /// The engine of a gamedev profile, for example `unreal`. `None` for other profiles.
    pub engine: Option<String>,
}

/// Reads the card of the workspace at `root`. `today` is the last day of the activity.
pub fn build_workspace_card(root: &Path, today: NaiveDate) -> WorkspaceCard {
    let mut card = WorkspaceCard {
        path: root.to_string_lossy().into_owned(),
        exists: root.is_dir(),
        activity: vec![0; CARD_ACTIVITY_DAYS],
        ..WorkspaceCard::default()
    };
    if !card.exists {
        return card;
    }
    card.has_kit = root.join(KIT_DIR).is_dir();
    if !card.has_kit {
        return card;
    }

    let profile = crate::profile::read_profile(root);
    if profile.profile == "gamedev" {
        card.engine = Some(profile.engine.clone());
    }
    card.profile = Some(profile.profile);

    card.active_milestone = read_roadmap(root)
        .milestones
        .into_iter()
        .find(|milestone| milestone.status == "active");

    let log = log_read(root, Some(usize::MAX));
    card.activity = activity_per_day(&log, today);
    card.recent_log = log.into_iter().take(CARD_LOG_LINES).collect();

    card.diagnostics = build_diagnostics(root)
        .into_iter()
        .filter(|d| !matches!(d.severity, crate::diagnostics::DiagnosticSeverity::Info))
        .collect();
    card.diagnostics.dedup_by(|a, b| a.id == b.id);

    let history = read_code_history(root);
    if let Some(last) = history.last() {
        let before = history
            .len()
            .checked_sub(2)
            .and_then(|index| history.get(index));
        // Before 1.4.1 the data files were code (#112). The difference of two
        // rules is not a change of the project.
        let same_rule = before.map_or(true, |head| {
            head.totals.data_lines.is_some() == last.totals.data_lines.is_some()
        });
        card.code_lines_added = same_rule.then(|| {
            last.totals.prod_code as i32 - before.map_or(0, |head| head.totals.prod_code as i32)
        });
        card.code = Some(last.clone());
    }
    card
}

/// Counts the log lines of each of the [`CARD_ACTIVITY_DAYS`] days that end on `today`.
fn activity_per_day(log: &[LogEntry], today: NaiveDate) -> Vec<u32> {
    let first = today - Duration::days(CARD_ACTIVITY_DAYS as i64 - 1);
    let mut days = vec![0u32; CARD_ACTIVITY_DAYS];
    for entry in log {
        let Some(at) = parse_timestamp(&entry.timestamp) else {
            continue;
        };
        let offset = (at.date() - first).num_days();
        if (0..CARD_ACTIVITY_DAYS as i64).contains(&offset) {
            days[offset as usize] += 1;
        }
    }
    days
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn day(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn a_missing_folder_gives_an_empty_card() {
        let dir = tempfile::tempdir().unwrap();
        let card = build_workspace_card(&dir.path().join("gone"), day("2026-09-04"));
        assert!(!card.exists);
        assert!(!card.has_kit);
        assert_eq!(card.activity, vec![0; CARD_ACTIVITY_DAYS]);
    }

    #[test]
    fn a_folder_without_kit_has_no_digest() {
        let dir = tempfile::tempdir().unwrap();
        let card = build_workspace_card(dir.path(), day("2026-09-04"));
        assert!(card.exists);
        assert!(!card.has_kit);
        assert!(card.diagnostics.is_empty());
    }

    #[test]
    fn the_card_counts_the_log_per_day_and_keeps_the_newest_lines() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        fs::create_dir_all(kit.join("milestones")).unwrap();
        fs::write(
            kit.join("LOG.md"),
            "# Log\n\n\
             2026-08-01T10:00 | by:lead | - | note | too old\n\
             2026-08-22T10:00 | by:lead | - | note | first day\n\
             2026-09-03T09:00 | by:operator | M-01 | status | proposed -> approved\n\
             2026-09-04T10:00 | by:lead | M-01 | task | done\n\
             2026-09-04T11:00 | by:sub:tests | M-01 | test | 4 passed\n\
             2026-09-04T12:00 | by:lead | - | note | a\n\
             2026-09-04T13:00 | by:lead | - | note | b\n\
             2026-09-04T14:00 | by:lead | - | note | c\n",
        )
        .unwrap();
        fs::write(
            kit.join("milestones/M-01.md"),
            "---\nid: M-01\ntitle: Login\nstatus: active\npriority: 1\n---\n\n## Tasks\n\n- [x] T-01 Form\n- [ ] T-02 Logout\n",
        )
        .unwrap();

        let card = build_workspace_card(dir.path(), day("2026-09-04"));
        assert!(card.has_kit);
        assert_eq!(card.activity.len(), CARD_ACTIVITY_DAYS);
        assert_eq!(card.activity[0], 1, "2026-08-22 is the first day");
        assert_eq!(card.activity[12], 1, "2026-09-03");
        assert_eq!(card.activity[13], 5, "today");
        assert_eq!(card.activity.iter().sum::<u32>(), 7);
        assert_eq!(card.recent_log.len(), CARD_LOG_LINES);
        assert_eq!(card.recent_log[0].message, "c");
        let active = card.active_milestone.expect("M-01 is active");
        assert_eq!(active.id, "M-01");
        assert!(card.code.is_none());
        assert!(card.code_lines_added.is_none());
        assert_eq!(card.profile.as_deref(), Some("standard"));
        assert!(card.engine.is_none());
    }

    #[test]
    fn the_card_compares_only_snapshots_with_the_same_rule_for_data() {
        let dir = tempfile::tempdir().unwrap();
        let snapshots = dir.path().join(crate::codebase::SNAPSHOTS_DIR);
        fs::create_dir_all(&snapshots).unwrap();
        fs::create_dir_all(dir.path().join(KIT_DIR)).unwrap();
        let put = |id: &str, totals: &str| {
            fs::write(
                snapshots.join(format!("{id}.json")),
                format!(r#"{{"milestone":"{id}","totals":{totals}}}"#),
            )
            .unwrap();
        };
        let added = || build_workspace_card(dir.path(), day("2026-09-04")).code_lines_added;
        put("M-01", r#"{"prod_code":100}"#);
        assert_eq!(added(), Some(100));
        put("M-02", r#"{"prod_code":130}"#);
        assert_eq!(added(), Some(30));
        put("M-03", r#"{"prod_code":60,"data_lines":90}"#);
        assert_eq!(added(), None);
        put("M-04", r#"{"prod_code":75,"data_lines":90}"#);
        assert_eq!(added(), Some(15));
    }

    #[test]
    fn the_card_gives_the_profile_and_the_engine() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(KIT_DIR);
        fs::create_dir_all(&kit).unwrap();
        fs::write(
            kit.join("PROFILE.json"),
            r#"{"profile":"gamedev","engine":"unreal","focus":[]}"#,
        )
        .unwrap();
        let card = build_workspace_card(dir.path(), day("2026-09-04"));
        assert_eq!(card.profile.as_deref(), Some("gamedev"));
        assert_eq!(card.engine.as_deref(), Some("unreal"));
    }
}
