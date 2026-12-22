//! Insights (#21): how the work is actually going over time, derived from the
//! log and the milestones in one pass. Not a second Roadmap and not a second
//! Pulse: those say what is true now; this says how it moved.
//!
//! The honesty rules come first. Every ratio carries its denominator, every
//! exclusion is counted and named in the reliability block, an unknown is
//! never rendered as a zero, and a section with too little history says so
//! instead of drawing a line through two points. Nothing is scored or
//! forecast.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::lite::{log_read, read_roadmap, LogEntry, Milestone};

/// Fewer distinct days than this and the activity chart is not drawn.
const ACTIVITY_MIN_DAYS: usize = 3;
/// A milestone `active` with no log entry against it for this long is stalled.
const STALLED_AFTER_DAYS: f64 = 21.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct ActorCount {
    /// `lead`, `sub`, `operator`, or `other`.
    pub kind: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct ActivityBucket {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub total: usize,
    pub by_kind: Vec<ActorCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct ActivitySeries {
    /// One bucket per day that has entries, oldest first.
    pub buckets: Vec<ActivityBucket>,
    /// Calendar days between the first and the last entry, inclusive.
    pub span_days: usize,
    /// Entries with a parseable timestamp: the denominator of the chart.
    pub denominator: usize,
    /// Enough distinct days to draw; below that the section says so.
    pub enough: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct MilestoneLeadTime {
    pub id: String,
    pub title: String,
    pub created: String,
    pub done_at: String,
    pub days: f64,
    /// `logged`: from the `status` entry that set it done. `updated-date`:
    /// no such entry, so the milestone's `updated` date stands in (lower
    /// confidence).
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct Exclusion {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct LeadTimeReport {
    pub milestones: Vec<MilestoneLeadTime>,
    pub excluded: Vec<Exclusion>,
    pub median_days: Option<f64>,
    /// Milestones marked done: the denominator.
    pub denominator: usize,
    pub low_confidence: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct BlockedTask {
    pub milestone_id: String,
    pub task_id: String,
    pub title: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct IdleMilestone {
    pub id: String,
    pub title: String,
    /// Timestamp of the last log entry against it, or `None` when nothing was
    /// ever logged against it.
    pub last_entry: Option<String>,
    /// Days since that entry, or since `created` when nothing was logged.
    pub days_idle: Option<f64>,
    pub stalled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct StalledReport {
    pub blocked_tasks: Vec<BlockedTask>,
    /// Every `active` milestone, longest idle first.
    pub active: Vec<IdleMilestone>,
    pub stalled_after_days: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct ActorStat {
    /// The exact `by` value: `lead`, `sub:<name>`, `operator`, ...
    pub actor: String,
    pub kind: String,
    pub entries: usize,
    pub targets_touched: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct ActorSplit {
    pub actors: Vec<ActorStat>,
    /// All parsed entries: the denominator.
    pub denominator: usize,
    /// The entries of each machine (#91), most entries first. A line with no
    /// machine part counts as `unknown`. Empty when no line has a machine part.
    #[serde(default)]
    pub machines: Vec<MachineStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct MachineStat {
    pub machine: String,
    pub entries: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct Cadence {
    pub last_entry: Option<String>,
    pub hours_since_last: Option<f64>,
    pub longest_gap_hours: Option<f64>,
    pub longest_gap_from: Option<String>,
    pub longest_gap_to: Option<String>,
    /// At least two timestamped entries, so a gap exists.
    pub enough: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct Reliability {
    pub log_lines_parsed: usize,
    pub unparseable_timestamps: usize,
    pub milestones_total: usize,
    pub milestones_without_created: usize,
    pub done_without_logged_transition: usize,
    pub malformed_milestones: usize,
    /// One line per exclusion, naming the metric and the count.
    pub notes: Vec<String>,
}

/// The headline numbers of a range, for the KPI row and its deltas (#43).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct RangeTotals {
    /// Timestamped log entries in the range.
    pub entries: usize,
    /// Days with at least one entry.
    pub active_days: usize,
    /// Milestones done in the range with a lead time.
    pub done_milestones: usize,
    pub median_lead_days: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct InsightsData {
    pub generated_at: String,
    /// The range in days of the activity, the actor split and the lead time.
    /// `None`: the whole history. Stuck items and cadence are always now.
    pub range_days: Option<u32>,
    pub totals: RangeTotals,
    /// The totals of the range just before this one. `None` without a range.
    pub previous: Option<RangeTotals>,
    pub activity: ActivitySeries,
    pub lead_time: LeadTimeReport,
    pub stalled: StalledReport,
    pub actors: ActorSplit,
    pub cadence: Cadence,
    pub reliability: Reliability,
}

// ─── Parsing helpers ─────────────────────────────────────────────

/// Log timestamps are minute-precision (`2026-09-04T10:22`); accept seconds
/// and a bare date too, so an operator-edited line still counts.
pub fn parse_timestamp(value: &str) -> Option<NaiveDateTime> {
    let value = value.trim();
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M"))
        .ok()
        .or_else(|| parse_date(value).map(|date| date.and_hms_opt(0, 0, 0).unwrap()))
}

pub fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

pub fn actor_kind(by: &str) -> &'static str {
    let by = crate::machine::actor_role(by);
    if by == "lead" {
        "lead"
    } else if by.starts_with("sub:") {
        "sub"
    } else if by == "operator" {
        "operator"
    } else {
        "other"
    }
}

fn days_between(from: NaiveDateTime, to: NaiveDateTime) -> f64 {
    (to - from).num_minutes() as f64 / (60.0 * 24.0)
}

fn hours_between(from: NaiveDateTime, to: NaiveDateTime) -> f64 {
    (to - from).num_minutes() as f64 / 60.0
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn milestone_of_target(target: &str) -> &str {
    target.split('/').next().unwrap_or(target)
}

struct Parsed<'a> {
    entry: &'a LogEntry,
    at: NaiveDateTime,
}

// ─── Derivations ─────────────────────────────────────────────────

/// Build the insights for a workspace, as of `now`.
pub fn build_insights(root: &Path, now: NaiveDateTime) -> InsightsData {
    let entries = {
        let mut newest_first = log_read(root, Some(usize::MAX));
        newest_first.reverse();
        newest_first
    };
    let roadmap = read_roadmap(root);
    derive_insights(&entries, &roadmap.milestones, now)
}

/// Build the insights for the last `range_days` days, as of `now`. `None` or 0: the whole history.
pub fn build_insights_in_range(
    root: &Path,
    now: NaiveDateTime,
    range_days: Option<u32>,
) -> InsightsData {
    let entries = {
        let mut newest_first = log_read(root, Some(usize::MAX));
        newest_first.reverse();
        newest_first
    };
    let roadmap = read_roadmap(root);
    derive_insights_in_range(&entries, &roadmap.milestones, now, range_days)
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mid = sorted.len() / 2;
    Some(round1(if sorted.len() % 2 == 0 {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    }))
}

/// The lead times of the milestones done in `[from, to)`.
fn lead_time_between(
    report: &LeadTimeReport,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> LeadTimeReport {
    let milestones: Vec<MilestoneLeadTime> = report
        .milestones
        .iter()
        .filter(|m| parse_timestamp(&m.done_at).is_some_and(|at| at >= from && at < to))
        .cloned()
        .collect();
    let days: Vec<f64> = milestones.iter().map(|m| m.days).collect();
    LeadTimeReport {
        median_days: median(&days),
        denominator: milestones.len(),
        low_confidence: milestones
            .iter()
            .filter(|m| m.confidence != "logged")
            .count(),
        milestones,
        // An excluded milestone has no usable date, so no range can hold it.
        excluded: Vec::new(),
    }
}

fn entries_between(entries: &[LogEntry], from: NaiveDateTime, to: NaiveDateTime) -> Vec<LogEntry> {
    entries
        .iter()
        .filter(|entry| parse_timestamp(&entry.timestamp).is_some_and(|at| at >= from && at < to))
        .cloned()
        .collect()
}

fn range_totals(entries: &[LogEntry], lead_time: &LeadTimeReport) -> RangeTotals {
    let days: std::collections::BTreeSet<NaiveDate> = entries
        .iter()
        .filter_map(|entry| parse_timestamp(&entry.timestamp).map(|at| at.date()))
        .collect();
    RangeTotals {
        entries: entries
            .iter()
            .filter(|entry| parse_timestamp(&entry.timestamp).is_some())
            .count(),
        active_days: days.len(),
        done_milestones: lead_time.milestones.len(),
        median_lead_days: lead_time.median_days,
    }
}

/// The insights of the last `range_days` days (#43). The activity, the actor
/// split and the lead time cover the range; stuck items, cadence and the
/// reliability block describe the whole history, as of `now`. `previous`
/// has the totals of the range just before, for the deltas.
pub fn derive_insights_in_range(
    entries: &[LogEntry],
    milestones: &[Milestone],
    now: NaiveDateTime,
    range_days: Option<u32>,
) -> InsightsData {
    let full = derive_insights(entries, milestones, now);
    let Some(range) = range_days.filter(|days| *days > 0) else {
        return full;
    };
    let start = now - Duration::days(i64::from(range));
    let before = start - Duration::days(i64::from(range));
    // The end is open: an entry stamped in the current minute still counts.
    let end = now + Duration::days(1);

    let current = entries_between(entries, start, end);
    let previous = entries_between(entries, before, start);
    let windowed = derive_insights(&current, milestones, now);
    let lead_time = lead_time_between(&full.lead_time, start, end);
    let previous_lead = lead_time_between(&full.lead_time, before, start);

    InsightsData {
        range_days: Some(range),
        totals: range_totals(&current, &lead_time),
        previous: Some(range_totals(&previous, &previous_lead)),
        activity: windowed.activity,
        actors: windowed.actors,
        lead_time,
        ..full
    }
}

/// The pure derivation: entries oldest first, plus the milestones.
/// Unit-tested without a workspace.
pub fn derive_insights(
    entries: &[LogEntry],
    milestones: &[Milestone],
    now: NaiveDateTime,
) -> InsightsData {
    let mut unparseable = 0usize;
    let parsed: Vec<Parsed<'_>> = entries
        .iter()
        .filter_map(|entry| match parse_timestamp(&entry.timestamp) {
            Some(at) => Some(Parsed { entry, at }),
            None => {
                unparseable += 1;
                None
            }
        })
        .collect();

    let activity = derive_activity(&parsed);
    let (lead_time, done_without_logged) = derive_lead_time(&parsed, milestones);
    let stalled = derive_stalled(&parsed, milestones, now);
    let actors = derive_actors(&parsed);
    let cadence = derive_cadence(&parsed, now);

    let milestones_without_created = milestones
        .iter()
        .filter(|m| !m.malformed && parse_date(&m.created).is_none())
        .count();
    let malformed_milestones = milestones.iter().filter(|m| m.malformed).count();
    let mut notes = Vec::new();
    if unparseable > 0 {
        notes.push(format!(
            "{unparseable} log line(s) with an unparseable timestamp are excluded from activity, actor split and cadence."
        ));
    }
    if milestones_without_created > 0 {
        notes.push(format!(
            "{milestones_without_created} milestone(s) without a valid created date are excluded from lead time and idle time."
        ));
    }
    if malformed_milestones > 0 {
        notes.push(format!(
            "{malformed_milestones} malformed milestone file(s) are excluded everywhere."
        ));
    }
    if done_without_logged > 0 {
        notes.push(format!(
            "{done_without_logged} milestone(s) are done without a logged status transition; their lead time uses the updated date and is marked lower confidence."
        ));
    }
    for exclusion in &lead_time.excluded {
        notes.push(format!(
            "Lead time excludes {}: {}.",
            exclusion.id, exclusion.reason
        ));
    }
    if !activity.enough && activity.denominator > 0 {
        notes.push(format!(
            "Activity spans {} day(s); the chart needs {ACTIVITY_MIN_DAYS} to be drawn.",
            activity.buckets.len()
        ));
    }

    let totals = RangeTotals {
        entries: activity.denominator,
        active_days: activity.buckets.len(),
        done_milestones: lead_time.milestones.len(),
        median_lead_days: lead_time.median_days,
    };
    InsightsData {
        generated_at: now.format("%Y-%m-%dT%H:%M").to_string(),
        range_days: None,
        totals,
        previous: None,
        activity,
        lead_time,
        stalled,
        actors,
        cadence,
        reliability: Reliability {
            log_lines_parsed: parsed.len(),
            unparseable_timestamps: unparseable,
            milestones_total: milestones.len(),
            milestones_without_created,
            done_without_logged_transition: done_without_logged,
            malformed_milestones,
            notes,
        },
    }
}

fn derive_activity(parsed: &[Parsed<'_>]) -> ActivitySeries {
    let mut days: BTreeMap<NaiveDate, BTreeMap<&'static str, usize>> = BTreeMap::new();
    for item in parsed {
        *days
            .entry(item.at.date())
            .or_default()
            .entry(actor_kind(&item.entry.by))
            .or_insert(0) += 1;
    }
    let buckets: Vec<ActivityBucket> = days
        .iter()
        .map(|(day, kinds)| ActivityBucket {
            day: day.format("%Y-%m-%d").to_string(),
            total: kinds.values().sum(),
            by_kind: kinds
                .iter()
                .map(|(kind, count)| ActorCount {
                    kind: (*kind).to_string(),
                    count: *count,
                })
                .collect(),
        })
        .collect();
    let span_days = match (days.keys().next(), days.keys().next_back()) {
        (Some(first), Some(last)) => (*last - *first).num_days() as usize + 1,
        _ => 0,
    };
    ActivitySeries {
        enough: buckets.len() >= ACTIVITY_MIN_DAYS,
        span_days,
        denominator: parsed.len(),
        buckets,
    }
}

fn derive_lead_time(parsed: &[Parsed<'_>], milestones: &[Milestone]) -> (LeadTimeReport, usize) {
    let mut report = LeadTimeReport {
        milestones: Vec::new(),
        excluded: Vec::new(),
        median_days: None,
        denominator: 0,
        low_confidence: 0,
    };
    let mut done_without_logged = 0usize;
    for milestone in milestones
        .iter()
        .filter(|m| !m.malformed && m.status == "done")
    {
        report.denominator += 1;
        let Some(created) = parse_date(&milestone.created) else {
            report.excluded.push(Exclusion {
                id: milestone.id.clone(),
                reason: "no valid created date".into(),
            });
            continue;
        };
        let created = created.and_hms_opt(0, 0, 0).unwrap();
        // The last `status` entry that set this milestone done wins.
        let logged = parsed
            .iter()
            .rev()
            .find(|item| {
                item.entry.kind == "status"
                    && item.entry.target.as_deref() == Some(milestone.id.as_str())
                    && item
                        .entry
                        .message
                        .split("->")
                        .nth(1)
                        .map(|to| to.trim().starts_with("done"))
                        .unwrap_or(false)
            })
            .map(|item| item.at);
        let (done_at, confidence) = match logged {
            Some(at) => (at, "logged"),
            None => {
                done_without_logged += 1;
                match parse_date(&milestone.updated) {
                    Some(updated) => (updated.and_hms_opt(0, 0, 0).unwrap(), "updated-date"),
                    None => {
                        report.excluded.push(Exclusion {
                            id: milestone.id.clone(),
                            reason:
                                "done with neither a logged transition nor a valid updated date"
                                    .into(),
                        });
                        continue;
                    }
                }
            }
        };
        if confidence == "updated-date" {
            report.low_confidence += 1;
        }
        report.milestones.push(MilestoneLeadTime {
            id: milestone.id.clone(),
            title: milestone.title.clone(),
            created: milestone.created.clone(),
            done_at: done_at.format("%Y-%m-%dT%H:%M").to_string(),
            days: round1(days_between(created, done_at).max(0.0)),
            confidence: confidence.into(),
        });
    }
    let days: Vec<f64> = report.milestones.iter().map(|m| m.days).collect();
    report.median_days = median(&days);
    (report, done_without_logged)
}

fn derive_stalled(
    parsed: &[Parsed<'_>],
    milestones: &[Milestone],
    now: NaiveDateTime,
) -> StalledReport {
    let blocked_tasks = milestones
        .iter()
        .filter(|m| !m.malformed && m.status != "dropped" && m.status != "done")
        .flat_map(|m| {
            m.tasks
                .iter()
                .filter(|t| t.state == crate::lite::TaskState::Blocked)
                .map(move |t| BlockedTask {
                    milestone_id: m.id.clone(),
                    task_id: t.id.clone(),
                    title: t.title.clone(),
                    reason: t.reason.clone(),
                })
        })
        .collect();
    let mut active: Vec<IdleMilestone> = milestones
        .iter()
        .filter(|m| !m.malformed && m.status == "active")
        .map(|m| {
            let last = parsed
                .iter()
                .rev()
                .find(|item| {
                    item.entry.target.as_deref().map(milestone_of_target) == Some(m.id.as_str())
                })
                .map(|item| item.at);
            let since =
                last.or_else(|| parse_date(&m.created).map(|d| d.and_hms_opt(0, 0, 0).unwrap()));
            let days_idle = since.map(|since| round1(days_between(since, now).max(0.0)));
            IdleMilestone {
                id: m.id.clone(),
                title: m.title.clone(),
                last_entry: last.map(|at| at.format("%Y-%m-%dT%H:%M").to_string()),
                stalled: days_idle.is_some_and(|days| days >= STALLED_AFTER_DAYS),
                days_idle,
            }
        })
        .collect();
    active.sort_by(|a, b| {
        b.days_idle
            .unwrap_or(f64::MAX)
            .partial_cmp(&a.days_idle.unwrap_or(f64::MAX))
            .unwrap()
    });
    StalledReport {
        blocked_tasks,
        active,
        stalled_after_days: STALLED_AFTER_DAYS,
    }
}

fn derive_actors(parsed: &[Parsed<'_>]) -> ActorSplit {
    let mut actors: BTreeMap<&str, (usize, std::collections::BTreeSet<&str>)> = BTreeMap::new();
    for item in parsed {
        let slot = actors.entry(item.entry.by.as_str()).or_default();
        slot.0 += 1;
        if let Some(target) = item.entry.target.as_deref() {
            slot.1.insert(target);
        }
    }
    let mut list: Vec<ActorStat> = actors
        .into_iter()
        .map(|(actor, (entries, targets))| ActorStat {
            actor: actor.to_string(),
            kind: actor_kind(actor).to_string(),
            entries,
            targets_touched: targets.len(),
        })
        .collect();
    list.sort_by(|a, b| {
        b.entries
            .cmp(&a.entries)
            .then_with(|| a.actor.cmp(&b.actor))
    });
    let mut machines: BTreeMap<&str, usize> = BTreeMap::new();
    for item in parsed {
        let machine = crate::machine::split_actor(&item.entry.by)
            .1
            .unwrap_or(crate::machine::UNKNOWN_MACHINE);
        *machines.entry(machine).or_default() += 1;
    }
    let known = machines
        .keys()
        .any(|machine| *machine != crate::machine::UNKNOWN_MACHINE);
    let mut machines: Vec<MachineStat> = if known {
        machines
            .into_iter()
            .map(|(machine, entries)| MachineStat {
                machine: machine.to_string(),
                entries,
            })
            .collect()
    } else {
        Vec::new()
    };
    machines.sort_by(|a, b| {
        b.entries
            .cmp(&a.entries)
            .then_with(|| a.machine.cmp(&b.machine))
    });
    ActorSplit {
        actors: list,
        denominator: parsed.len(),
        machines,
    }
}

fn derive_cadence(parsed: &[Parsed<'_>], now: NaiveDateTime) -> Cadence {
    let last = parsed.last();
    let mut longest: Option<(f64, NaiveDateTime, NaiveDateTime)> = None;
    for pair in parsed.windows(2) {
        let gap = hours_between(pair[0].at, pair[1].at);
        if longest.map_or(true, |(best, _, _)| gap > best) {
            longest = Some((gap, pair[0].at, pair[1].at));
        }
    }
    Cadence {
        last_entry: last.map(|item| item.at.format("%Y-%m-%dT%H:%M").to_string()),
        hours_since_last: last.map(|item| round1(hours_between(item.at, now).max(0.0))),
        longest_gap_hours: longest.map(|(gap, _, _)| round1(gap)),
        longest_gap_from: longest.map(|(_, from, _)| from.format("%Y-%m-%dT%H:%M").to_string()),
        longest_gap_to: longest.map(|(_, _, to)| to.format("%Y-%m-%dT%H:%M").to_string()),
        enough: parsed.len() >= 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lite::{Task, TaskState};

    fn at(value: &str) -> NaiveDateTime {
        parse_timestamp(value).unwrap()
    }

    fn entry(
        timestamp: &str,
        by: &str,
        target: Option<&str>,
        kind: &str,
        message: &str,
    ) -> LogEntry {
        LogEntry {
            timestamp: timestamp.into(),
            by: by.into(),
            target: target.map(str::to_string),
            kind: kind.into(),
            message: message.into(),
            key: String::new(),
            seq: 0,
            original: None,
        }
    }

    fn milestone(id: &str, status: &str, created: &str, updated: &str) -> Milestone {
        Milestone {
            id: id.into(),
            title: format!("Milestone {id}"),
            status: status.into(),
            waiting_reason: None,
            priority: 1,
            outcome: String::new(),
            tasks: Vec::new(),
            path: format!(".lmbrain-lite/milestones/{id}.md"),
            created: created.into(),
            updated: updated.into(),
            total: 0,
            done: 0,
            blocked: 0,
            progress: 0.0,
            malformed: false,
        }
    }

    #[test]
    fn empty_log_renders_empty_states_and_no_hidden_sections() {
        let data = derive_insights(&[], &[], at("2026-09-05T12:00"));
        assert!(data.activity.buckets.is_empty());
        assert!(!data.activity.enough);
        assert_eq!(data.activity.denominator, 0);
        assert_eq!(data.lead_time.denominator, 0);
        assert_eq!(data.lead_time.median_days, None);
        assert!(data.stalled.active.is_empty());
        assert_eq!(data.actors.denominator, 0);
        assert_eq!(data.cadence.last_entry, None);
        assert!(!data.cadence.enough);
        assert!(data.reliability.notes.is_empty());
    }

    #[test]
    fn activity_actors_and_cadence_come_from_one_pass_with_their_denominators() {
        let entries = vec![
            entry(
                "2026-09-01T09:00",
                "lead",
                Some("M-01"),
                "milestone",
                "created",
            ),
            entry(
                "2026-09-01T10:30",
                "operator",
                Some("M-01"),
                "status",
                "proposed -> approved",
            ),
            entry(
                "2026-09-02T09:00",
                "lead",
                Some("M-01/T-01"),
                "task",
                "done",
            ),
            entry("2026-09-02T09:05", "sub:tests", Some("M-01"), "test", "ran"),
            entry("garbage", "lead", None, "note", "unparseable"),
            entry(
                "2026-09-04T18:00",
                "lead",
                Some("M-01/T-02"),
                "task",
                "done",
            ),
        ];
        let data = derive_insights(&entries, &[], at("2026-09-05T06:00"));
        assert_eq!(data.activity.denominator, 5);
        assert_eq!(data.activity.buckets.len(), 3);
        assert!(data.activity.enough);
        assert_eq!(data.activity.span_days, 4);
        assert_eq!(data.activity.buckets[0].day, "2026-09-01");
        assert_eq!(data.activity.buckets[0].total, 2);
        assert_eq!(
            data.activity.buckets[1].by_kind,
            vec![
                ActorCount {
                    kind: "lead".into(),
                    count: 1
                },
                ActorCount {
                    kind: "sub".into(),
                    count: 1
                }
            ]
        );

        assert_eq!(data.actors.denominator, 5);
        assert_eq!(data.actors.actors[0].actor, "lead");
        assert_eq!(data.actors.actors[0].entries, 3);
        assert_eq!(data.actors.actors[0].targets_touched, 3);
        let sub = data
            .actors
            .actors
            .iter()
            .find(|a| a.actor == "sub:tests")
            .unwrap();
        assert_eq!(sub.kind, "sub");

        assert!(data.cadence.enough);
        assert_eq!(data.cadence.last_entry.as_deref(), Some("2026-09-04T18:00"));
        assert_eq!(data.cadence.hours_since_last, Some(12.0));
        assert_eq!(data.cadence.longest_gap_hours, Some(56.9));
        assert_eq!(
            data.cadence.longest_gap_from.as_deref(),
            Some("2026-09-02T09:05")
        );

        assert_eq!(data.reliability.unparseable_timestamps, 1);
        assert_eq!(data.reliability.log_lines_parsed, 5);
        assert!(data
            .reliability
            .notes
            .iter()
            .any(|n| n.contains("1 log line(s) with an unparseable timestamp")));
    }

    #[test]
    fn lead_time_uses_the_logged_transition_falls_back_with_lower_confidence_and_excludes_the_rest()
    {
        let entries = vec![
            entry(
                "2026-09-10T17:00",
                "lead",
                Some("M-01"),
                "status",
                "active -> done",
            ),
            entry(
                "2026-09-12T17:00",
                "lead",
                Some("M-01"),
                "status",
                "done -> active: reopened",
            ),
            entry(
                "2026-09-14T09:00",
                "lead",
                Some("M-01"),
                "status",
                "active -> done: again",
            ),
        ];
        let milestones = vec![
            milestone("M-01", "done", "2026-09-01", "2026-09-14"),
            milestone("M-02", "done", "2026-09-03", "2026-09-08"),
            milestone("M-03", "done", "", "2026-09-08"),
            milestone("M-04", "done", "2026-09-03", "not a date"),
            milestone("M-05", "active", "2026-09-04", "2026-09-04"),
        ];
        let data = derive_insights(&entries, &milestones, at("2026-09-15T00:00"));
        let report = &data.lead_time;
        assert_eq!(report.denominator, 4);
        assert_eq!(report.milestones.len(), 2);
        let logged = &report.milestones[0];
        assert_eq!(logged.id, "M-01");
        assert_eq!(logged.confidence, "logged");
        assert_eq!(logged.done_at, "2026-09-14T09:00");
        assert_eq!(logged.days, 13.4);
        let fallback = &report.milestones[1];
        assert_eq!(fallback.id, "M-02");
        assert_eq!(fallback.confidence, "updated-date");
        assert_eq!(fallback.days, 5.0);
        assert_eq!(report.low_confidence, 1);
        assert_eq!(report.median_days, Some(9.2));
        assert_eq!(report.excluded.len(), 2);
        assert_eq!(report.excluded[0].id, "M-03");
        assert_eq!(report.excluded[1].id, "M-04");
        assert_eq!(data.reliability.milestones_without_created, 1);
        assert_eq!(data.reliability.done_without_logged_transition, 2);
        assert!(data
            .reliability
            .notes
            .iter()
            .any(|n| n.contains("Lead time excludes M-03")));
        assert!(data
            .reliability
            .notes
            .iter()
            .any(|n| n.contains("lower confidence")));
    }

    #[test]
    fn stalled_work_names_blocked_tasks_and_idle_active_milestones_longest_first() {
        let entries = vec![
            entry(
                "2026-08-01T09:00",
                "lead",
                Some("M-01/T-01"),
                "task",
                "done",
            ),
            entry("2026-09-04T09:00", "lead", Some("M-02"), "note", "touched"),
        ];
        let mut idle = milestone("M-01", "active", "2026-07-20", "2026-08-01");
        idle.tasks.push(Task {
            id: "T-02".into(),
            title: "Blocked one".into(),
            kind: None,
            state: TaskState::Blocked,
            reason: Some("waiting on key".into()),
            line: 0,
            waits_for: Vec::new(),
        });
        let fresh = milestone("M-02", "active", "2026-09-01", "2026-09-04");
        let never = milestone("M-03", "active", "2026-09-03", "2026-09-03");
        let data = derive_insights(&entries, &[idle, fresh, never], at("2026-09-05T09:00"));
        assert_eq!(data.stalled.blocked_tasks.len(), 1);
        assert_eq!(
            data.stalled.blocked_tasks[0].reason.as_deref(),
            Some("waiting on key")
        );
        let ids: Vec<&str> = data.stalled.active.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["M-01", "M-03", "M-02"]);
        assert_eq!(data.stalled.active[0].days_idle, Some(35.0));
        assert!(data.stalled.active[0].stalled);
        assert_eq!(data.stalled.active[1].last_entry, None);
        assert_eq!(data.stalled.active[1].days_idle, Some(2.4));
        assert!(!data.stalled.active[2].stalled);
    }

    #[test]
    fn timestamps_accept_the_log_formats_and_reject_the_rest() {
        assert!(parse_timestamp("2026-09-04T10:22").is_some());
        assert!(parse_timestamp("2026-09-04T10:22:15").is_some());
        assert!(parse_timestamp("2026-09-04").is_some());
        assert!(parse_timestamp("yesterday").is_none());
        assert_eq!(actor_kind("sub:tests"), "sub");
        assert_eq!(actor_kind("someone"), "other");
    }

    #[test]
    fn a_range_keeps_its_entries_and_its_lead_times_and_compares_with_the_range_before() {
        let entries = vec![
            entry(
                "2026-08-01T10:00",
                "lead",
                Some("M-01"),
                "status",
                "approved -> active",
            ),
            entry(
                "2026-08-20T10:00",
                "lead",
                Some("M-01"),
                "status",
                "active -> done",
            ),
            entry("2026-08-25T10:00", "operator", None, "note", "older window"),
            entry("2026-08-26T10:00", "lead", None, "note", "older window"),
            entry(
                "2026-09-02T10:00",
                "lead",
                Some("M-02"),
                "status",
                "active -> done",
            ),
            entry("2026-09-03T09:00", "sub:tests", None, "test", "ok"),
            entry("2026-09-03T11:00", "lead", None, "note", "x"),
            entry("2026-09-04T10:00", "lead", None, "note", "y"),
        ];
        let milestones = vec![
            milestone("M-01", "done", "2026-08-01", "2026-08-20"),
            milestone("M-02", "done", "2026-08-30", "2026-09-02"),
        ];
        let now = at("2026-09-05T12:00");

        let week = derive_insights_in_range(&entries, &milestones, now, Some(7));
        assert_eq!(week.range_days, Some(7));
        assert_eq!(week.totals.entries, 4);
        assert_eq!(week.totals.active_days, 3);
        assert_eq!(
            week.lead_time.milestones.len(),
            1,
            "only M-02 is done in the week"
        );
        assert_eq!(week.lead_time.milestones[0].id, "M-02");
        assert_eq!(week.totals.median_lead_days, Some(3.4));
        assert_eq!(week.actors.denominator, 4);
        let previous = week.previous.clone().expect("a range has a previous range");
        assert_eq!(previous.entries, 2);
        assert_eq!(previous.active_days, 2);
        assert_eq!(previous.done_milestones, 0);
        // Stuck items and the reliability block are about the whole history.
        assert_eq!(week.reliability.log_lines_parsed, 8);

        let all = derive_insights_in_range(&entries, &milestones, now, None);
        assert_eq!(all.range_days, None);
        assert!(all.previous.is_none());
        assert_eq!(all.totals.entries, 8);
        assert_eq!(all.lead_time.milestones.len(), 2);
        assert_eq!(
            derive_insights_in_range(&entries, &milestones, now, Some(0)),
            all
        );
    }
}
