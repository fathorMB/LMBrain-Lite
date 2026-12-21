//! Performance budgets and measurements of a game project (#81).
//!
//! `budgets.json` holds the limits and the history of each budget change.
//! `perf/M-NN.json` holds the measurements of one milestone. A measurement
//! goes only to an active milestone: the file of a done milestone never
//! changes.

use std::{collections::BTreeMap, fs, path::Path, sync::OnceLock};

use chrono::{Local, SecondsFormat};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    frontmatter::atomic_write,
    lite::{append_log_line, ensure_kit, read_roadmap, LiteError, MilestoneSummary},
    mutation_lock::WorkspaceLock,
    path::PathGuard,
};

pub const BUDGETS_PATH: &str = ".lmbrain-lite/budgets.json";
pub const PERF_DIR: &str = ".lmbrain-lite/perf";

/// Keys of `budgets.json` that are not a budget value.
const RESERVED_KEYS: [&str; 7] = [
    "reference_machine",
    "views",
    "history",
    "triangles_by_asset_class",
    "code_metrics",
    "triangles",
    "asset_classes_without_mesh",
];

/// The key of `budgets.json` with the asset classes that have no mesh, for
/// example textures, materials and sounds (#103). They have no triangle
/// budget.
pub const NO_MESH_KEY: &str = "asset_classes_without_mesh";

/// One limit of `budgets.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PerfBudget {
    /// The budget key, for example `frame_time_p95_ms`.
    pub key: String,
    /// The scene or bench view of the limit. `None` for the default limit.
    pub view: Option<String>,
    pub limit: f64,
    /// The unit from the suffix of the key, for example `ms`.
    pub unit: String,
    /// True when the value must not go below the limit (a key that ends in `fps`).
    pub minimum: bool,
    /// The prefix of the code metrics that receive each measurement of this budget.
    pub code_metric: Option<String>,
}

/// One change of a budget, kept in `budgets.json` under `history`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct PerfBudgetChange {
    pub key: String,
    /// The view, or the asset class of a triangle budget.
    pub view: Option<String>,
    /// The limit before the change. `None` for a new budget.
    pub from: Option<f64>,
    /// The limit after the change. `None` when the budget was removed.
    pub to: Option<f64>,
    pub reason: String,
    pub by: String,
    pub changed: String,
    /// The milestone that was active at the change.
    pub milestone: Option<String>,
    /// For a change of text, for example of the reference machine (#104):
    /// the text before the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from_text: Option<String>,
    /// The text after the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to_text: Option<String>,
}

/// One measured value.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(default)]
pub struct PerfMeasurement {
    pub id: String,
    pub milestone: String,
    pub view: String,
    pub metric: String,
    pub percentile: Option<String>,
    /// The budget key that this measurement is compared with.
    pub key: String,
    pub value: f64,
    pub build: String,
    pub machine: String,
    pub recorded: String,
    pub by: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct PerfMilestoneFile {
    milestone: String,
    measurements: Vec<PerfMeasurement>,
}

/// The input of `lite_perf_record`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PerfMeasurementInput {
    /// Required when more than one milestone is active.
    #[serde(default)]
    pub milestone: Option<String>,
    pub view: String,
    pub metric: String,
    #[serde(default)]
    pub percentile: Option<String>,
    pub value: f64,
    pub build: String,
    pub machine: String,
    #[serde(default = "default_author")]
    pub by: String,
}

fn default_author() -> String {
    "lead".into()
}

/// What `lite_perf_record` gives back.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PerfRecordOutcome {
    pub measurement: PerfMeasurement,
    /// The budget of the view, or the default budget of the key.
    pub budget: Option<PerfBudget>,
    pub over_budget: bool,
    /// The code metric that also received the value.
    pub code_metric: Option<String>,
    pub code_metric_warning: Option<String>,
}

/// The input of `lite_perf_budget_set`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PerfBudgetInput {
    /// The budget key. Use `triangles` with `asset_class`.
    pub key: String,
    #[serde(default)]
    pub view: Option<String>,
    #[serde(default)]
    pub asset_class: Option<String>,
    /// The new limit. `None` removes the budget.
    pub value: Option<f64>,
    pub reason: String,
    /// The prefix of the code metrics that receive the measurements.
    #[serde(default)]
    pub code_metric: Option<String>,
    #[serde(default)]
    pub milestone: Option<String>,
    /// With key `triangles` and `asset_class`: `false` declares a class with
    /// no mesh (no triangle budget); `true` removes the declaration (#103).
    #[serde(default)]
    #[ts(optional)]
    pub mesh: Option<bool>,
    #[serde(default = "default_author")]
    pub by: String,
}

/// What the Performance page shows.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct PerfData {
    pub budgets_found: bool,
    pub reference_machine: String,
    pub budgets: Vec<PerfBudget>,
    pub triangle_budgets: BTreeMap<String, f64>,
    /// The asset classes with no mesh: they have no triangle budget (#103).
    #[serde(default)]
    pub classes_without_mesh: Vec<String>,
    pub history: Vec<PerfBudgetChange>,
    /// All measurements, oldest first.
    pub measurements: Vec<PerfMeasurement>,
    pub milestones: Vec<MilestoneSummary>,
    /// Entries that the app cannot read.
    pub problems: Vec<String>,
}

// ─── Helpers ──────────────────────────────────────────────────────

fn invalid(message: impl Into<String>) -> LiteError {
    LiteError::Invalid(message.into())
}

fn now_second() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("static regex"))
}

/// A stable id: lower-case letters, digits, `_`, `.` and `-`.
pub(crate) fn check_id(value: &str, name: &str) -> Result<(), LiteError> {
    static ID: OnceLock<Regex> = OnceLock::new();
    if regex(&ID, r"^[a-z0-9][a-z0-9_.-]*$").is_match(value) {
        Ok(())
    } else {
        Err(invalid(format!(
            "{name} must use lower-case letters, digits, `_`, `.` and `-`"
        )))
    }
}

fn check_milestone_id(id: &str) -> Result<(), LiteError> {
    static ID: OnceLock<Regex> = OnceLock::new();
    if regex(&ID, r"^M-\d+$").is_match(id) {
        Ok(())
    } else {
        Err(invalid(format!(
            "`{id}` is not a milestone id such as M-07"
        )))
    }
}

fn required(value: &str, name: &str) -> Result<(), LiteError> {
    if value.trim().is_empty() {
        Err(invalid(format!("{name} must contain text")))
    } else {
        Ok(())
    }
}

/// The budget key of a metric and a percentile: `frame_time_ms` with `p95`
/// gives `frame_time_p95_ms`. Without a percentile the key is the metric.
pub fn perf_budget_key(metric: &str, percentile: Option<&str>) -> String {
    match percentile {
        None => metric.to_string(),
        Some(percentile) => match metric.rsplit_once('_') {
            Some((base, unit)) if !base.is_empty() && is_unit(unit) => {
                format!("{base}_{percentile}_{unit}")
            }
            _ => format!("{metric}_{percentile}"),
        },
    }
}

fn is_unit(suffix: &str) -> bool {
    matches!(suffix, "ms" | "s" | "us" | "mb" | "kb" | "gb" | "fps")
}

/// The unit from the suffix of a budget key.
pub fn perf_unit(key: &str) -> String {
    let suffix = key.rsplit_once('_').map_or(key, |(_, suffix)| suffix);
    match suffix {
        "ms" => "ms",
        "s" => "s",
        "us" => "µs",
        "mb" => "MB",
        "kb" => "KB",
        "gb" => "GB",
        "fps" => "fps",
        "triangles" => "triangles",
        _ => "",
    }
    .to_string()
}

/// A key that ends in `fps` is a minimum. Each other key is a maximum.
pub fn perf_is_minimum(key: &str) -> bool {
    key.ends_with("fps")
}

fn over(budget: &PerfBudget, value: f64) -> bool {
    if budget.minimum {
        value < budget.limit
    } else {
        value > budget.limit
    }
}

fn read_budgets_map(root: &Path) -> Result<Option<Map<String, Value>>, LiteError> {
    let text = match fs::read_to_string(root.join(BUDGETS_PATH)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(map)) => Ok(Some(map)),
        Ok(_) => Err(invalid("budgets.json must contain a JSON object")),
        Err(error) => Err(invalid(format!("budgets.json is not valid JSON: {error}"))),
    }
}

struct ParsedBudgets {
    reference_machine: String,
    budgets: Vec<PerfBudget>,
    triangles: BTreeMap<String, f64>,
    without_mesh: Vec<String>,
    history: Vec<PerfBudgetChange>,
    problems: Vec<String>,
}

fn parse_budgets(map: &Map<String, Value>) -> ParsedBudgets {
    let mut problems = Vec::new();
    let links: BTreeMap<String, String> = map
        .get("code_metrics")
        .and_then(Value::as_object)
        .map(|links| {
            links
                .iter()
                .filter_map(|(key, value)| value.as_str().map(|link| (key.clone(), link.into())))
                .collect()
        })
        .unwrap_or_default();
    let budget = |key: &str, view: Option<&str>, limit: f64| PerfBudget {
        key: key.to_string(),
        view: view.map(str::to_string),
        limit,
        unit: perf_unit(key),
        minimum: perf_is_minimum(key),
        code_metric: links.get(key).cloned(),
    };
    let mut budgets = Vec::new();
    for (key, value) in map {
        if RESERVED_KEYS.contains(&key.as_str()) {
            continue;
        }
        match value.as_f64() {
            Some(limit) => budgets.push(budget(key, None, limit)),
            None => problems.push(format!("budget {key} is not a number")),
        }
    }
    if let Some(views) = map.get("views") {
        match views.as_object() {
            Some(views) => {
                for (view, limits) in views {
                    let Some(limits) = limits.as_object() else {
                        problems.push(format!("budgets of view {view} are not an object"));
                        continue;
                    };
                    for (key, value) in limits {
                        match value.as_f64() {
                            Some(limit) => budgets.push(budget(key, Some(view), limit)),
                            None => problems
                                .push(format!("budget {key} of view {view} is not a number")),
                        }
                    }
                }
            }
            None => problems.push("views must be an object".into()),
        }
    }
    let mut triangles = BTreeMap::new();
    if let Some(classes) = map.get("triangles_by_asset_class") {
        match classes.as_object() {
            Some(classes) => {
                for (class, value) in classes {
                    match value.as_f64() {
                        Some(limit) => {
                            triangles.insert(class.clone(), limit);
                        }
                        None => problems.push(format!(
                            "triangle budget of asset class {class} is not a number"
                        )),
                    }
                }
            }
            None => problems.push("triangles_by_asset_class must be an object".into()),
        }
    }
    let without_mesh: Vec<String> = match map.get(NO_MESH_KEY) {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item.as_str() {
                Some(class) => Some(class.to_string()),
                None => {
                    problems.push(format!("{NO_MESH_KEY} must contain text values"));
                    None
                }
            })
            .collect(),
        Some(_) => {
            problems.push(format!("{NO_MESH_KEY} must be an array"));
            Vec::new()
        }
    };
    let history = match map.get("history") {
        None => Vec::new(),
        Some(value) => serde_json::from_value(value.clone()).unwrap_or_else(|error| {
            problems.push(format!("the budget history is not valid: {error}"));
            Vec::new()
        }),
    };
    ParsedBudgets {
        reference_machine: map
            .get("reference_machine")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        budgets,
        triangles,
        without_mesh,
        history,
        problems,
    }
}

/// The asset classes that have no mesh (#103).
pub fn classes_without_mesh(root: &Path) -> Vec<String> {
    read_budgets_map(root)
        .ok()
        .flatten()
        .map(|map| parse_budgets(&map).without_mesh)
        .unwrap_or_default()
}

/// The triangle budget of each asset class. An unreadable file gives no budgets.
pub fn triangle_budgets(root: &Path) -> BTreeMap<String, f64> {
    read_budgets_map(root)
        .ok()
        .flatten()
        .map(|map| parse_budgets(&map).triangles)
        .unwrap_or_default()
}

fn find_budget<'a>(budgets: &'a [PerfBudget], key: &str, view: &str) -> Option<&'a PerfBudget> {
    budgets
        .iter()
        .find(|budget| budget.key == key && budget.view.as_deref() == Some(view))
        .or_else(|| {
            budgets
                .iter()
                .find(|budget| budget.key == key && budget.view.is_none())
        })
}

fn milestone_file(milestone: &str) -> String {
    format!("{PERF_DIR}/{milestone}.json")
}

fn read_milestone_file(path: &Path) -> Result<PerfMilestoneFile, LiteError> {
    let text = fs::read_to_string(path)?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| {
        invalid(format!(
            "{} is not a valid measurement file: {error}",
            path.display()
        ))
    })
}

/// The only active milestone, or the given one when it is active.
fn active_milestone(root: &Path, requested: Option<&str>) -> Result<String, LiteError> {
    let roadmap = read_roadmap(root);
    let active: Vec<&str> = roadmap
        .milestones
        .iter()
        .filter(|milestone| milestone.status == "active")
        .map(|milestone| milestone.id.as_str())
        .collect();
    match requested {
        Some(id) => {
            check_milestone_id(id)?;
            if active.contains(&id) {
                Ok(id.to_string())
            } else {
                Err(invalid(format!(
                    "milestone {id} is not active; a measurement goes only to an active milestone"
                )))
            }
        }
        None => match active.as_slice() {
            [] => Err(invalid(
                "no milestone is active; a measurement goes only to an active milestone",
            )),
            [only] => Ok((*only).to_string()),
            _ => Err(invalid(
                "more than one milestone is active; give milestone explicitly",
            )),
        },
    }
}

fn write_pretty<T: Serialize>(path: &Path, value: &T) -> Result<(), LiteError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| invalid(format!("cannot encode JSON: {error}")))?
        + "\n";
    atomic_write(path, &text)?;
    Ok(())
}

fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

// ─── Reading ──────────────────────────────────────────────────────

/// Read the budgets, their history and all measurements.
pub fn read_perf(root: impl AsRef<Path>) -> Result<PerfData, LiteError> {
    let root = root.as_ref();
    let mut data = PerfData::default();
    match read_budgets_map(root) {
        Ok(Some(map)) => {
            let parsed = parse_budgets(&map);
            data.budgets_found = true;
            data.reference_machine = parsed.reference_machine;
            data.budgets = parsed.budgets;
            data.triangle_budgets = parsed.triangles;
            data.classes_without_mesh = parsed.without_mesh;
            data.history = parsed.history;
            data.problems = parsed.problems;
        }
        Ok(None) => {}
        Err(error) => data.problems.push(error.to_string()),
    }
    let directory = root.join(PERF_DIR);
    if directory.is_dir() {
        let mut paths: Vec<_> = fs::read_dir(&directory)?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("json"))
            .collect();
        paths.sort();
        for path in paths {
            match read_milestone_file(&path) {
                Ok(file) => data.measurements.extend(file.measurements),
                Err(error) => data.problems.push(error.to_string()),
            }
        }
    }
    data.measurements
        .sort_by(|left, right| left.recorded.cmp(&right.recorded));
    data.milestones = read_roadmap(root)
        .milestones
        .iter()
        .map(MilestoneSummary::from)
        .collect();
    Ok(data)
}

// ─── Writing ──────────────────────────────────────────────────────

/// Record one measurement for an active milestone and append a log line.
pub fn perf_record(
    root: impl AsRef<Path>,
    input: PerfMeasurementInput,
) -> Result<PerfRecordOutcome, LiteError> {
    static PERCENTILE: OnceLock<Regex> = OnceLock::new();
    required(&input.by, "by")?;
    let view = input.view.trim();
    let metric = input.metric.trim();
    check_id(view, "view")?;
    check_id(metric, "metric")?;
    let percentile = input
        .percentile
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(percentile) = percentile {
        if !regex(&PERCENTILE, r"^(p[0-9]{1,2}(\.[0-9]+)?|p100|avg|min|max)$").is_match(percentile)
        {
            return Err(invalid(
                "percentile must be p50, p95, p99 (any p0 to p100), avg, min or max",
            ));
        }
    }
    if !input.value.is_finite() || input.value < 0.0 {
        return Err(invalid("value must be a finite number of 0 or more"));
    }
    required(&input.build, "build")?;
    required(&input.machine, "machine")?;

    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let lock = WorkspaceLock::acquire(root)?;
    let milestone = active_milestone(root, input.milestone.as_deref().map(str::trim))?;
    let budgets = read_budgets_map(root)?
        .map(|map| parse_budgets(&map).budgets)
        .unwrap_or_default();
    let key = perf_budget_key(metric, percentile);
    let path = root.join(milestone_file(&milestone));
    let mut file = if path.is_file() {
        read_milestone_file(&path)?
    } else {
        PerfMilestoneFile {
            milestone: milestone.clone(),
            measurements: Vec::new(),
        }
    };
    let measurement = PerfMeasurement {
        id: format!("P-{:03}", file.measurements.len() + 1),
        milestone: milestone.clone(),
        view: view.to_string(),
        metric: metric.to_string(),
        percentile: percentile.map(str::to_string),
        key: key.clone(),
        value: input.value,
        build: input.build.trim().to_string(),
        machine: input.machine.trim().to_string(),
        recorded: now_second(),
        by: input.by.trim().to_string(),
    };
    file.measurements.push(measurement.clone());
    write_pretty(&path, &file)?;
    let budget = find_budget(&budgets, &key, view).cloned();
    let over_budget = budget
        .as_ref()
        .is_some_and(|budget| over(budget, input.value));
    let unit = perf_unit(&key);
    let verdict = match &budget {
        Some(budget) => format!(
            "; budget {} {}; {}",
            number(budget.limit),
            budget.unit,
            if over_budget {
                "over budget"
            } else {
                "within budget"
            }
        ),
        None => "; no budget".into(),
    };
    append_log_line(
        root,
        &measurement.by,
        Some(&milestone),
        "perf",
        &format!(
            "{} {key} {} {unit} on build {}, machine {}{verdict}",
            measurement.view,
            number(input.value),
            measurement.build,
            measurement.machine
        ),
    )?;
    drop(lock);

    // The linked code metric gets the same value, thus the two pages agree.
    let mut code_metric = None;
    let mut code_metric_warning = None;
    if let Some(prefix) = budget
        .as_ref()
        .and_then(|budget| budget.code_metric.clone())
    {
        let metric_key = format!("{prefix}.{view}");
        match crate::codebase::code_metric_set_for_milestone(
            root,
            Some(&milestone),
            &metric_key,
            &format!("{key} {view}"),
            Some(input.value),
            Some(&unit)
                .filter(|unit| !unit.is_empty())
                .map(String::as_str),
            &measurement.by,
        ) {
            Ok(_) => code_metric = Some(metric_key),
            Err(error) => code_metric_warning = Some(error.to_string()),
        }
    }
    Ok(PerfRecordOutcome {
        measurement,
        budget,
        over_budget,
        code_metric,
        code_metric_warning,
    })
}

/// Set, change or remove a budget. The change goes to the budget history
/// with its reason, and to the log.
pub fn perf_budget_set(
    root: impl AsRef<Path>,
    input: PerfBudgetInput,
) -> Result<PerfBudgetChange, LiteError> {
    required(&input.by, "by")?;
    required(&input.reason, "reason")?;
    let key = input.key.trim();
    check_id(key, "key")?;
    let view = input
        .view
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let asset_class = input
        .asset_class
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(mesh) = input.mesh {
        let class = match (key == "triangles", asset_class) {
            (true, Some(class)) => class,
            _ => return Err(invalid("mesh needs the key triangles and an asset_class")),
        };
        if input.value.is_some() {
            return Err(invalid(
                "give mesh or value, not the two: a class with no mesh has no triangle budget",
            ));
        }
        check_id(class, "asset_class")?;
        return set_class_mesh(root, class, mesh, &input);
    }
    match (key == "triangles", asset_class) {
        (true, None) => return Err(invalid("a triangles budget needs asset_class")),
        (false, Some(_)) => return Err(invalid("asset_class needs the key triangles")),
        (true, Some(class)) => {
            check_id(class, "asset_class")?;
            if view.is_some() {
                return Err(invalid("a triangles budget has no view"));
            }
        }
        (false, None) => {
            if RESERVED_KEYS.contains(&key) {
                return Err(invalid(format!("{key} is not a budget key")));
            }
        }
    }
    if let Some(view) = view {
        check_id(view, "view")?;
    }
    if let Some(value) = input.value {
        if !value.is_finite() || value <= 0.0 {
            return Err(invalid("value must be a finite number above 0"));
        }
    }
    let link = input
        .code_metric
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(link) = link {
        check_id(link, "code_metric")?;
        if key == "triangles" || view.is_some() {
            return Err(invalid(
                "code_metric links a default budget, not a view or an asset class",
            ));
        }
    }
    let requested = input
        .milestone
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(id) = requested {
        check_milestone_id(id)?;
    }

    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let roadmap = read_roadmap(root);
    let milestone = match requested {
        Some(id) => {
            if !roadmap
                .milestones
                .iter()
                .any(|milestone| milestone.id == id)
            {
                return Err(LiteError::NotFound(format!("milestone {id}")));
            }
            Some(id.to_string())
        }
        None => {
            let active: Vec<&str> = roadmap
                .milestones
                .iter()
                .filter(|milestone| milestone.status == "active")
                .map(|milestone| milestone.id.as_str())
                .collect();
            (active.len() == 1).then(|| active[0].to_string())
        }
    };
    let mut map = read_budgets_map(root)?.unwrap_or_default();
    let (container, field) = match (asset_class, view) {
        (Some(class), _) => ("triangles_by_asset_class", class),
        (None, Some(view)) => ("views", view),
        (None, None) => ("", key),
    };
    let from = {
        let target = if container.is_empty() {
            Some(&map)
        } else {
            map.get(container).and_then(Value::as_object)
        };
        let target = match (container, target) {
            ("views", Some(views)) => views.get(field).and_then(Value::as_object),
            (_, target) => target,
        };
        let lookup = if container == "views" { key } else { field };
        target
            .and_then(|target| target.get(lookup))
            .and_then(Value::as_f64)
    };
    if from.is_none() && input.value.is_none() {
        return Err(LiteError::NotFound(format!("budget {key}")));
    }
    let new_value = input.value.map(Value::from);
    {
        let target: &mut Map<String, Value> = match container {
            "" => &mut map,
            "triangles_by_asset_class" => object_entry(&mut map, container)?,
            _ => {
                let views = object_entry(&mut map, "views")?;
                object_entry(views, field)?
            }
        };
        let lookup = if container == "views" { key } else { field };
        match &new_value {
            Some(value) => {
                target.insert(lookup.to_string(), value.clone());
            }
            None => {
                target.remove(lookup);
            }
        }
    }
    if container == "views" && input.value.is_none() {
        let empty = map
            .get("views")
            .and_then(Value::as_object)
            .and_then(|views| views.get(field))
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty);
        if empty {
            if let Some(views) = map.get_mut("views").and_then(Value::as_object_mut) {
                views.remove(field);
            }
        }
    }
    if let Some(link) = link {
        object_entry(&mut map, "code_metrics")?.insert(key.to_string(), Value::from(link));
    } else if container.is_empty() && input.value.is_none() {
        if let Some(links) = map.get_mut("code_metrics").and_then(Value::as_object_mut) {
            links.remove(key);
        }
    }
    let change = PerfBudgetChange {
        key: key.to_string(),
        view: asset_class.or(view).map(str::to_string),
        from,
        to: input.value,
        reason: input.reason.trim().to_string(),
        by: input.by.trim().to_string(),
        changed: now_second(),
        milestone: milestone.clone(),
        from_text: None,
        to_text: None,
    };
    let history = map
        .entry("history")
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(history) = history.as_array_mut() else {
        return Err(invalid("history of budgets.json must be an array"));
    };
    history.push(
        serde_json::to_value(&change)
            .map_err(|error| invalid(format!("cannot encode the change: {error}")))?,
    );
    write_pretty(&root.join(BUDGETS_PATH), &Value::Object(map))?;
    let scope = match (&change.view, asset_class) {
        (Some(class), Some(_)) => format!("{key} of asset class {class}"),
        (Some(view), None) => format!("{key} of view {view}"),
        (None, _) => key.to_string(),
    };
    let show = |value: Option<f64>| value.map_or_else(|| "none".to_string(), number);
    append_log_line(
        root,
        &change.by,
        milestone.as_deref(),
        "budget",
        &format!(
            "{scope} from {} to {}: {}",
            show(change.from),
            show(change.to),
            change.reason
        ),
    )?;
    Ok(change)
}

/// The milestone of a budget change: the given one, or the only active one.
fn change_milestone(
    roadmap: &crate::lite::Roadmap,
    requested: Option<&str>,
) -> Result<Option<String>, LiteError> {
    match requested.map(str::trim).filter(|value| !value.is_empty()) {
        Some(id) => {
            check_milestone_id(id)?;
            if !roadmap
                .milestones
                .iter()
                .any(|milestone| milestone.id == id)
            {
                return Err(LiteError::NotFound(format!("milestone {id}")));
            }
            Ok(Some(id.to_string()))
        }
        None => {
            let active: Vec<&str> = roadmap
                .milestones
                .iter()
                .filter(|milestone| milestone.status == "active")
                .map(|milestone| milestone.id.as_str())
                .collect();
            Ok((active.len() == 1).then(|| active[0].to_string()))
        }
    }
}

fn push_history(map: &mut Map<String, Value>, change: &PerfBudgetChange) -> Result<(), LiteError> {
    let history = map
        .entry("history")
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(history) = history.as_array_mut() else {
        return Err(invalid("history of budgets.json must be an array"));
    };
    history.push(
        serde_json::to_value(change)
            .map_err(|error| invalid(format!("cannot encode the change: {error}")))?,
    );
    Ok(())
}

/// Declare an asset class with no mesh, or remove the declaration (#103).
/// A class with no mesh loses its triangle budget.
fn set_class_mesh(
    root: impl AsRef<Path>,
    class: &str,
    mesh: bool,
    input: &PerfBudgetInput,
) -> Result<PerfBudgetChange, LiteError> {
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let milestone = change_milestone(&read_roadmap(root), input.milestone.as_deref())?;
    let mut map = read_budgets_map(root)?.unwrap_or_default();
    let list = map
        .entry(NO_MESH_KEY)
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(list) = list.as_array_mut() else {
        return Err(invalid(format!(
            "{NO_MESH_KEY} of budgets.json must be an array"
        )));
    };
    let present = list.iter().any(|item| item.as_str() == Some(class));
    if mesh == !present {
        return Err(invalid(if mesh {
            format!("asset class {class} is not declared without a mesh")
        } else {
            format!("asset class {class} is already declared without a mesh")
        }));
    }
    if mesh {
        list.retain(|item| item.as_str() != Some(class));
    } else {
        list.push(Value::from(class));
    }
    if list.is_empty() {
        map.remove(NO_MESH_KEY);
    }
    let from = map
        .get("triangles_by_asset_class")
        .and_then(Value::as_object)
        .and_then(|classes| classes.get(class))
        .and_then(Value::as_f64);
    if !mesh {
        if let Some(classes) = map
            .get_mut("triangles_by_asset_class")
            .and_then(Value::as_object_mut)
        {
            classes.remove(class);
        }
    }
    let change = PerfBudgetChange {
        key: "triangles".into(),
        view: Some(class.to_string()),
        from,
        to: None,
        reason: input.reason.trim().to_string(),
        by: input.by.trim().to_string(),
        changed: now_second(),
        milestone: milestone.clone(),
        from_text: Some(if mesh { "no mesh" } else { "mesh" }.into()),
        to_text: Some(if mesh { "mesh" } else { "no mesh" }.into()),
    };
    push_history(&mut map, &change)?;
    write_pretty(&root.join(BUDGETS_PATH), &Value::Object(map))?;
    append_log_line(
        root,
        &change.by,
        milestone.as_deref(),
        "budget",
        &format!(
            "asset class {class} {}: {}",
            if mesh {
                "has a mesh again"
            } else {
                "has no mesh"
            },
            change.reason
        ),
    )?;
    Ok(change)
}

/// Set the reference machine of the budgets (#104). The change goes to the
/// budget history with its reason, and to the log.
pub fn perf_reference_set(
    root: impl AsRef<Path>,
    reference_machine: &str,
    reason: &str,
    by: &str,
    milestone: Option<&str>,
) -> Result<PerfBudgetChange, LiteError> {
    required(by, "by")?;
    required(reason, "reason")?;
    let machine = reference_machine
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    required(&machine, "reference_machine")?;
    if machine.chars().count() > 200 {
        return Err(invalid("reference_machine is longer than 200 characters"));
    }
    let guard = PathGuard::new(root)?;
    ensure_kit(&guard)?;
    let root = guard.root();
    let _lock = WorkspaceLock::acquire(root)?;
    let milestone = change_milestone(&read_roadmap(root), milestone)?;
    let mut map = read_budgets_map(root)?.unwrap_or_default();
    let before = map
        .get("reference_machine")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    if before.as_deref() == Some(machine.as_str()) {
        return Err(invalid("the reference machine already has this value"));
    }
    map.insert("reference_machine".into(), Value::from(machine.clone()));
    let change = PerfBudgetChange {
        key: "reference_machine".into(),
        view: None,
        from: None,
        to: None,
        reason: reason.trim().to_string(),
        by: by.trim().to_string(),
        changed: now_second(),
        milestone: milestone.clone(),
        from_text: before.clone(),
        to_text: Some(machine.clone()),
    };
    push_history(&mut map, &change)?;
    write_pretty(&root.join(BUDGETS_PATH), &Value::Object(map))?;
    append_log_line(
        root,
        &change.by,
        milestone.as_deref(),
        "budget",
        &format!(
            "reference machine from {} to {machine}: {}",
            before.as_deref().unwrap_or("none"),
            change.reason
        ),
    )?;
    Ok(change)
}

fn object_entry<'a>(
    map: &'a mut Map<String, Value>,
    key: &str,
) -> Result<&'a mut Map<String, Value>, LiteError> {
    map.entry(key.to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| invalid(format!("{key} of budgets.json must be an object")))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn milestone(status: &str, id: &str) -> String {
        format!(
            "---\nid: {id}\ntitle: Bench {id}\nstatus: {status}\npriority: 1\ncreated: 2026-12-18\nupdated: 2026-12-18\n---\n\n# {id} — Bench\n\n## Tasks\n\n"
        )
    }

    fn workspace() -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join(".lmbrain-lite");
        fs::create_dir_all(kit.join("milestones")).unwrap();
        fs::write(kit.join("LOG.md"), "# Log\n").unwrap();
        fs::write(kit.join("VERSION"), "1.3.0\n").unwrap();
        fs::write(kit.join("milestones/M-01.md"), milestone("active", "M-01")).unwrap();
        fs::write(
            kit.join("budgets.json"),
            r#"{"reference_machine":"RTX 3060","frame_time_p95_ms":16.67,"memory_mb":4096,"triangles_by_asset_class":{"prop":10000},"views":{"harbor":{"frame_time_p95_ms":20}}}"#,
        )
        .unwrap();
        dir
    }

    fn input(value: f64) -> PerfMeasurementInput {
        PerfMeasurementInput {
            milestone: None,
            view: "harbor".into(),
            metric: "frame_time_ms".into(),
            percentile: Some("p95".into()),
            value,
            build: "a41c9e2".into(),
            machine: "RTX 3060".into(),
            by: "lead".into(),
        }
    }

    #[test]
    fn budget_keys_put_the_percentile_before_the_unit() {
        assert_eq!(
            perf_budget_key("frame_time_ms", Some("p95")),
            "frame_time_p95_ms"
        );
        assert_eq!(perf_budget_key("memory_mb", None), "memory_mb");
        assert_eq!(perf_budget_key("fps", Some("p50")), "fps_p50");
        assert_eq!(perf_unit("frame_time_p95_ms"), "ms");
        assert!(perf_is_minimum("district_fps"));
    }

    #[test]
    fn a_measurement_goes_to_the_active_milestone_and_the_log() {
        let dir = workspace();
        let outcome = perf_record(dir.path(), input(22.5)).unwrap();
        assert_eq!(outcome.measurement.milestone, "M-01");
        assert_eq!(outcome.measurement.key, "frame_time_p95_ms");
        // The view budget wins over the default budget.
        assert_eq!(outcome.budget.as_ref().unwrap().limit, 20.0);
        assert!(outcome.over_budget);
        let stored = fs::read_to_string(dir.path().join(".lmbrain-lite/perf/M-01.json")).unwrap();
        assert!(stored.contains("\"P-001\""));
        let log = fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap();
        assert!(log.contains("| perf | harbor frame_time_p95_ms 22.5 ms"));
        assert!(log.contains("over budget"));
        let data = read_perf(dir.path()).unwrap();
        assert_eq!(data.measurements.len(), 1);
        assert_eq!(data.reference_machine, "RTX 3060");
        assert_eq!(data.triangle_budgets["prop"], 10000.0);
    }

    #[test]
    fn input_errors_write_nothing() {
        let dir = workspace();
        for bad in [
            PerfMeasurementInput {
                view: "Harbor View".into(),
                ..input(1.0)
            },
            PerfMeasurementInput {
                percentile: Some("p999".into()),
                ..input(1.0)
            },
            PerfMeasurementInput {
                value: f64::NAN,
                ..input(1.0)
            },
            PerfMeasurementInput {
                value: -1.0,
                ..input(1.0)
            },
            PerfMeasurementInput {
                build: " ".into(),
                ..input(1.0)
            },
            PerfMeasurementInput {
                machine: String::new(),
                ..input(1.0)
            },
        ] {
            assert!(perf_record(dir.path(), bad).is_err());
        }
        assert!(!dir.path().join(".lmbrain-lite/perf").exists());
        assert_eq!(
            fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap(),
            "# Log\n"
        );
    }

    #[test]
    fn a_done_milestone_keeps_its_record() {
        let dir = workspace();
        let kit = dir.path().join(".lmbrain-lite");
        perf_record(dir.path(), input(15.0)).unwrap();
        fs::write(kit.join("milestones/M-01.md"), milestone("done", "M-01")).unwrap();
        let before = fs::read(kit.join("perf/M-01.json")).unwrap();

        let explicit = perf_record(
            dir.path(),
            PerfMeasurementInput {
                milestone: Some("M-01".into()),
                ..input(30.0)
            },
        )
        .unwrap_err();
        assert!(explicit.to_string().contains("not active"));
        let implicit = perf_record(dir.path(), input(30.0)).unwrap_err();
        assert!(implicit.to_string().contains("no milestone is active"));

        fs::write(kit.join("milestones/M-02.md"), milestone("active", "M-02")).unwrap();
        let next = perf_record(dir.path(), input(14.0)).unwrap();
        assert_eq!(next.measurement.milestone, "M-02");
        assert!(!next.over_budget);
        assert_eq!(fs::read(kit.join("perf/M-01.json")).unwrap(), before);
    }

    #[test]
    fn parallel_active_milestones_need_an_explicit_milestone() {
        let dir = workspace();
        let kit = dir.path().join(".lmbrain-lite");
        fs::write(kit.join("milestones/M-02.md"), milestone("active", "M-02")).unwrap();
        let error = perf_record(dir.path(), input(10.0)).unwrap_err();
        assert!(error.to_string().contains("give milestone explicitly"));
        let outcome = perf_record(
            dir.path(),
            PerfMeasurementInput {
                milestone: Some("M-02".into()),
                ..input(10.0)
            },
        )
        .unwrap();
        assert_eq!(outcome.measurement.milestone, "M-02");
        assert!(!kit.join("perf/M-01.json").exists());
    }

    fn budget_input(key: &str, value: Option<f64>, reason: &str) -> PerfBudgetInput {
        PerfBudgetInput {
            key: key.into(),
            view: None,
            asset_class: None,
            value,
            reason: reason.into(),
            code_metric: None,
            milestone: None,
            mesh: None,
            by: "operator".into(),
        }
    }

    #[test]
    fn an_asset_class_can_have_no_mesh() {
        let dir = workspace();
        let root = dir.path();
        let mut input = budget_input("triangles", None, "Textures have no triangles.");
        input.asset_class = Some("ground_material".into());
        input.mesh = Some(false);
        let change = perf_budget_set(root, input.clone()).unwrap();
        assert_eq!(change.to_text.as_deref(), Some("no mesh"));
        let data = read_perf(root).unwrap();
        assert_eq!(
            data.classes_without_mesh,
            vec!["ground_material".to_string()]
        );
        assert!(!data.triangle_budgets.contains_key("ground_material"));
        // The asset of the class has a record with no triangle budget.
        crate::assets::asset_set(
            root,
            crate::assets::AssetSetInput {
                id: "ground".into(),
                class: Some("ground_material".into()),
                source: Some(crate::assets::ASSET_SOURCES[0].into()),
                by: "lead".into(),
                ..Default::default()
            },
        )
        .unwrap();
        // A second declaration is refused, and mesh with a value too.
        assert!(perf_budget_set(root, input.clone()).is_err());
        let mut both = input.clone();
        both.value = Some(1.0);
        assert!(perf_budget_set(root, both).is_err());
        // An unknown class tells how to declare it.
        let error = crate::assets::asset_set(
            root,
            crate::assets::AssetSetInput {
                id: "rock".into(),
                class: Some("rock_material".into()),
                source: Some(crate::assets::ASSET_SOURCES[0].into()),
                by: "lead".into(),
                ..Default::default()
            },
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("mesh false"), "{error}");
        // The declaration can go away again.
        input.mesh = Some(true);
        perf_budget_set(root, input).unwrap();
        assert!(read_perf(root).unwrap().classes_without_mesh.is_empty());
    }

    #[test]
    fn the_reference_machine_has_a_tool_and_a_history() {
        let dir = workspace();
        let root = dir.path();
        let change = perf_reference_set(
            root,
            "RTX 4070, 16 GB",
            "The team uses this card.",
            "lead",
            None,
        )
        .unwrap();
        assert_eq!(change.from_text.as_deref(), Some("RTX 3060"));
        assert_eq!(change.to_text.as_deref(), Some("RTX 4070, 16 GB"));
        let data = read_perf(root).unwrap();
        assert_eq!(data.reference_machine, "RTX 4070, 16 GB");
        assert_eq!(data.budgets.len(), 3, "the budgets stay");
        assert_eq!(data.triangle_budgets["prop"], 10000.0);
        assert_eq!(data.history.len(), 1);
        assert!(perf_reference_set(root, "  ", "Empty.", "lead", None).is_err());
        assert!(perf_reference_set(root, "RTX 4070, 16 GB", "Same.", "lead", None).is_err());
        let log = fs::read_to_string(root.join(crate::lite::LOG_PATH)).unwrap();
        assert!(log.contains("reference machine from RTX 3060 to RTX 4070, 16 GB"));
    }

    #[test]
    fn a_budget_change_keeps_its_history_and_reason() {
        let dir = workspace();
        let change = perf_budget_set(
            dir.path(),
            budget_input(
                "frame_time_p95_ms",
                Some(33.3),
                "The target is 30 FPS on the Steam Deck",
            ),
        )
        .unwrap();
        assert_eq!(change.from, Some(16.67));
        assert_eq!(change.to, Some(33.3));
        assert_eq!(change.milestone.as_deref(), Some("M-01"));
        perf_budget_set(
            dir.path(),
            PerfBudgetInput {
                view: Some("harbor".into()),
                ..budget_input(
                    "frame_time_p95_ms",
                    None,
                    "The harbor uses the default budget",
                )
            },
        )
        .unwrap();
        perf_budget_set(
            dir.path(),
            PerfBudgetInput {
                asset_class: Some("hero".into()),
                ..budget_input("triangles", Some(50000.0), "Hero props need more detail")
            },
        )
        .unwrap();
        let data = read_perf(dir.path()).unwrap();
        assert_eq!(data.history.len(), 3);
        assert_eq!(
            data.history[0].reason,
            "The target is 30 FPS on the Steam Deck"
        );
        assert_eq!(data.history[1].to, None);
        assert_eq!(data.triangle_budgets["hero"], 50000.0);
        assert!(data
            .budgets
            .iter()
            .all(|budget| budget.view.is_none() && budget.key != "views"));
        let log = fs::read_to_string(dir.path().join(".lmbrain-lite/LOG.md")).unwrap();
        assert!(log.contains("| budget | frame_time_p95_ms from 16.67 to 33.3"));
        assert!(log.contains("of view harbor from 20 to none"));

        let before = fs::read(dir.path().join(BUDGETS_PATH)).unwrap();
        for bad in [
            budget_input("frame_time_p95_ms", Some(10.0), " "),
            budget_input("views", Some(10.0), "reason"),
            budget_input("triangles", Some(10.0), "reason"),
            budget_input("missing_ms", None, "reason"),
            budget_input("memory_mb", Some(-1.0), "reason"),
        ] {
            assert!(perf_budget_set(dir.path(), bad).is_err());
        }
        assert_eq!(fs::read(dir.path().join(BUDGETS_PATH)).unwrap(), before);
    }

    #[test]
    fn a_linked_budget_sets_the_code_metric_of_the_milestone() {
        let dir = workspace();
        perf_budget_set(
            dir.path(),
            PerfBudgetInput {
                code_metric: Some("perf.frame_p95".into()),
                ..budget_input(
                    "frame_time_p95_ms",
                    Some(16.67),
                    "Link the bench to the code page",
                )
            },
        )
        .unwrap();
        let outcome = perf_record(
            dir.path(),
            PerfMeasurementInput {
                view: "district".into(),
                ..input(12.0)
            },
        )
        .unwrap();
        assert_eq!(
            outcome.code_metric.as_deref(),
            Some("perf.frame_p95.district")
        );
        let metrics =
            fs::read_to_string(dir.path().join(".lmbrain-lite/codebase/metrics.json")).unwrap();
        assert!(metrics.contains("perf.frame_p95.district"));
    }
}
