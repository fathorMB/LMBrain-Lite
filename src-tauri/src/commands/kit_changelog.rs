//! The kit history for Settings → About (#51): the releases of the bundled
//! kit `CHANGELOG.md`, newest first.

use serde::Serialize;
use ts_rs::TS;

/// One release of the kit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct KitRelease {
    /// The version, for example `1.0.0`.
    pub version: String,
    /// The date of the heading, for example `2026-11-09`.
    pub date: Option<String>,
    /// One Markdown item for each change.
    pub changes: Vec<String>,
}

/// Reads the `## <version> — <date>` sections and their `- ` items. The text
/// before the first section and other lines are ignored. A line that
/// continues an item is joined to it.
pub fn parse_changelog(text: &str) -> Vec<KitRelease> {
    let mut releases: Vec<KitRelease> = Vec::new();
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            let heading = heading.trim();
            let (version, date) = match heading.split_once(['—', '–']) {
                Some((version, date)) => (version.trim(), Some(date.trim().to_string())),
                None => match heading.split_once(" - ") {
                    Some((version, date)) => (version.trim(), Some(date.trim().to_string())),
                    None => (heading, None),
                },
            };
            releases.push(KitRelease {
                version: version.trim_start_matches('v').to_string(),
                date: date.filter(|date| !date.is_empty()),
                changes: Vec::new(),
            });
            continue;
        }
        let Some(release) = releases.last_mut() else {
            continue;
        };
        let trimmed = line.trim();
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            release.changes.push(item.trim().to_string());
        } else if !trimmed.is_empty() && line.starts_with(' ') {
            if let Some(last) = release.changes.last_mut() {
                last.push(' ');
                last.push_str(trimmed);
            }
        }
    }
    releases
}

#[cfg(test)]
mod tests {
    use super::parse_changelog;

    #[test]
    fn the_sections_and_their_items_are_read() {
        let text = "# Kit changelog\n\nIntro text.\n\n## 1.0.0 — 2026-11-09\n\n- `AGENT.md`: one.\n- Two, with\n  a second line.\n\n## 0.2.3 - 2026-11-01\n\n* Three.\n\n## 0.1.0\n";

        let releases = parse_changelog(text);

        assert_eq!(releases.len(), 3);
        assert_eq!(releases[0].version, "1.0.0");
        assert_eq!(releases[0].date.as_deref(), Some("2026-11-09"));
        assert_eq!(
            releases[0].changes,
            vec!["`AGENT.md`: one.", "Two, with a second line."]
        );
        assert_eq!(releases[1].version, "0.2.3");
        assert_eq!(releases[1].changes, vec!["Three."]);
        assert_eq!(releases[2].date, None);
        assert!(releases[2].changes.is_empty());
    }

    #[test]
    fn the_bundled_changelog_parses() {
        let text = include_str!("../../../kit/.lmbrain-lite/CHANGELOG.md");
        let releases = parse_changelog(text);
        assert!(!releases.is_empty());
        let version = include_str!("../../../kit/.lmbrain-lite/VERSION").trim();
        assert_eq!(releases[0].version, version);
        assert!(releases.iter().all(|release| !release.changes.is_empty()));
    }
}
