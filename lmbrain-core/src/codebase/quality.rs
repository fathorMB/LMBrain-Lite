//! The quality section of a snapshot. It is read from the tokensave index
//! (`.tokensave/`), which is a SQLite database. The index is only read. When
//! the index is absent or cannot be read, the snapshot has no quality
//! section.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::{CodeAreaMatrix, CodeDeadFunction, CodeFunction, CodeHealth, CodeQuality};
use crate::code_index::{index_db_path, BRANCH_META_PATH};

const TOP_FUNCTIONS: usize = 50;
const TOP_FUNCTIONS_PER_FILE: usize = 3;
const MAX_DEAD_FUNCTIONS: usize = 100;
/// The median maintainability ignores the functions shorter than this.
const MIN_LINES_FOR_MEDIAN: u32 = 5;

/// What the snapshot knows about one counted file.
pub struct QualityFile {
    pub prod: bool,
    /// For a Rust production file: the lines of its inline test modules.
    pub test_lines: Option<Vec<bool>>,
    /// The index of its area in the list that `analyze` gets.
    pub area: Option<usize>,
}

/// The quality figures of one file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileQuality {
    pub functions: u32,
    pub max_cognitive: u32,
    pub max_cyclomatic: u32,
    pub top_functions: Vec<CodeFunction>,
}

pub struct Analysis {
    pub quality: CodeQuality,
    pub files: HashMap<String, FileQuality>,
}

/// The database of the index: the one of `branch`, or the one of the default
/// branch, or `tokensave.db`.
fn database_path(root: &Path, branch: Option<&str>) -> PathBuf {
    let fallback = index_db_path(root);
    let Ok(text) = std::fs::read_to_string(root.join(BRANCH_META_PATH)) else {
        return fallback;
    };
    let Ok(meta) = serde_json::from_str::<serde_json::Value>(&text) else {
        return fallback;
    };
    let file_of = |name: &str| {
        meta.get("branches")
            .and_then(|branches| branches.get(name))
            .and_then(|entry| entry.get("db_file"))
            .and_then(serde_json::Value::as_str)
            .map(|file| root.join(".tokensave").join(file))
            .filter(|path| path.is_file())
    };
    branch
        .and_then(file_of)
        .or_else(|| {
            meta.get("default_branch")
                .and_then(serde_json::Value::as_str)
                .and_then(file_of)
        })
        .unwrap_or(fallback)
}

pub(crate) fn open(path: &Path) -> Result<Connection, String> {
    let read_only = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let usable = |connection: Connection| {
        connection
            .query_row("SELECT COUNT(*) FROM nodes", [], |row| row.get::<_, i64>(0))
            .map(|_| connection)
    };
    let first = Connection::open_with_flags(path, read_only).and_then(usable);
    if let Ok(connection) = first {
        return Ok(connection);
    }
    // A database in a folder that cannot be written has no usable journal.
    // `immutable` reads the file as it is.
    let mut uri = path.to_string_lossy().replace('\\', "/");
    for (character, escape) in [("%", "%25"), ("?", "%3f"), ("#", "%23"), (" ", "%20")] {
        uri = uri.replace(character, escape);
    }
    if !uri.starts_with('/') {
        uri.insert(0, '/');
    }
    Connection::open_with_flags(
        format!("file://{uri}?immutable=1"),
        read_only | OpenFlags::SQLITE_OPEN_URI,
    )
    .and_then(usable)
    .map_err(|error| format!("the tokensave index cannot be read: {error}"))
}

/// The maintainability index of a function, from 0 to 100.
pub fn maintainability(volume: f64, cyclomatic: u32, lines: u32) -> f64 {
    let raw = 171.0
        - 5.2 * volume.max(1.0).ln()
        - 0.23 * f64::from(cyclomatic)
        - 16.2 * f64::from(lines.max(1)).ln();
    (raw * 100.0 / 171.0).clamp(0.0, 100.0)
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// The Gini coefficient of a list of values. 0 is full equality.
pub fn gini(values: &[f64]) -> f64 {
    let sum: f64 = values.iter().sum();
    if values.len() <= 1 || sum <= 0.0 {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len() as f64;
    let weighted: f64 = sorted
        .iter()
        .enumerate()
        .map(|(index, value)| (index as f64 + 1.0) * value)
        .sum();
    (2.0 * weighted / (n * sum) - (n + 1.0) / n).clamp(0.0, 1.0)
}

/// The dependency graph of the files: `out[a]` holds the files that `a`
/// calls or uses.
pub struct FileGraph {
    pub out: Vec<Vec<usize>>,
}

impl FileGraph {
    fn edge_count(&self) -> usize {
        self.out.iter().map(Vec::len).sum()
    }

    /// The strongly connected component of each node (Kosaraju, with no
    /// recursion).
    fn components(&self) -> (Vec<usize>, usize) {
        let n = self.out.len();
        let mut order = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        for start in 0..n {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut stack = vec![(start, 0usize)];
            while let Some((node, next)) = stack.last_mut() {
                if let Some(&target) = self.out[*node].get(*next) {
                    *next += 1;
                    if !seen[target] {
                        seen[target] = true;
                        stack.push((target, 0));
                    }
                } else {
                    order.push(*node);
                    stack.pop();
                }
            }
        }
        let mut reverse = vec![Vec::new(); n];
        for (source, targets) in self.out.iter().enumerate() {
            for &target in targets {
                reverse[target].push(source);
            }
        }
        let mut component = vec![usize::MAX; n];
        let mut count = 0;
        for &start in order.iter().rev() {
            if component[start] != usize::MAX {
                continue;
            }
            component[start] = count;
            let mut stack = vec![start];
            while let Some(node) = stack.pop() {
                for &source in &reverse[node] {
                    if component[source] == usize::MAX {
                        component[source] = count;
                        stack.push(source);
                    }
                }
            }
            count += 1;
        }
        (component, count)
    }

    /// 1 when no dependency is in a cycle.
    pub fn acyclicity(&self) -> f64 {
        let edges = self.edge_count();
        if edges == 0 {
            return 1.0;
        }
        let (component, _) = self.components();
        let cyclic = self
            .out
            .iter()
            .enumerate()
            .flat_map(|(source, targets)| targets.iter().map(move |target| (source, *target)))
            .filter(|(source, target)| component[*source] == component[*target])
            .count();
        1.0 - cyclic as f64 / edges as f64
    }

    /// 1 when the longest dependency chain is not longer than the logarithm
    /// of the file count.
    pub fn depth(&self) -> f64 {
        let (component, count) = self.components();
        let mut out: Vec<HashSet<usize>> = vec![HashSet::new(); count];
        let mut incoming = vec![0usize; count];
        for (source, targets) in self.out.iter().enumerate() {
            for &target in targets {
                let (a, b) = (component[source], component[target]);
                if a != b && out[a].insert(b) {
                    incoming[b] += 1;
                }
            }
        }
        let mut distance = vec![0usize; count];
        let mut queue: VecDeque<usize> = (0..count).filter(|node| incoming[*node] == 0).collect();
        while let Some(node) = queue.pop_front() {
            for &target in &out[node] {
                distance[target] = distance[target].max(distance[node] + 1);
                incoming[target] -= 1;
                if incoming[target] == 0 {
                    queue.push_back(target);
                }
            }
        }
        let longest = distance.into_iter().max().unwrap_or(0);
        if longest == 0 {
            return 1.0;
        }
        let ideal = (self.out.len() as f64).log2().ceil();
        (ideal / longest as f64).min(1.0)
    }

    /// 1 when the files fall into many separate groups after the removal of
    /// the hub files.
    pub fn modularity(&self) -> f64 {
        let n = self.out.len();
        if n == 0 {
            return 1.0;
        }
        let mut degree = vec![0usize; n];
        for (source, targets) in self.out.iter().enumerate() {
            degree[source] += targets.len();
            for &target in targets {
                degree[target] += 1;
            }
        }
        let mean = degree.iter().sum::<usize>() as f64 / n as f64;
        let variance = degree
            .iter()
            .map(|value| (*value as f64 - mean).powi(2))
            .sum::<f64>()
            / n as f64;
        let threshold = mean + 2.0 * variance.sqrt();
        let hub: Vec<bool> = degree
            .iter()
            .map(|value| *value as f64 > threshold)
            .collect();
        if hub.iter().all(|flag| *flag) {
            return 1.0;
        }
        let mut neighbours = vec![Vec::new(); n];
        for (source, targets) in self.out.iter().enumerate() {
            for &target in targets {
                if !hub[source] && !hub[target] {
                    neighbours[source].push(target);
                    neighbours[target].push(source);
                }
            }
        }
        let mut seen = hub.clone();
        let mut groups = 0usize;
        for start in 0..n {
            if seen[start] {
                continue;
            }
            groups += 1;
            seen[start] = true;
            let mut stack = vec![start];
            while let Some(node) = stack.pop() {
                for &next in &neighbours[node] {
                    if !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        (1.0 - 1.0 / groups as f64).clamp(0.0, 1.0)
    }
}

/// The geometric mean of the five dimensions. 0 when a dimension is 0.
pub fn health_score(dimensions: [f64; 5]) -> f64 {
    if dimensions.iter().any(|value| *value <= 0.0) {
        return 0.0;
    }
    dimensions.iter().product::<f64>().powf(1.0 / 5.0)
}

const DEAD_CODE_SQL: &str = "SELECT id, name, file_path, start_line FROM nodes \
    WHERE kind != 'route' AND name != 'main' AND name != '_bind_methods' \
    AND name NOT LIKE 'test%' AND NOT (name = 'init' AND file_path LIKE '%.go') \
    AND visibility != 'public' AND kind IN ('function','method','singleton_method') \
    AND (parent_id IS NULL OR parent_id NOT IN ( \
        SELECT p.id FROM nodes p WHERE p.kind = 'impl' AND ( \
            p.signature LIKE '% for %' \
            OR p.id IN (SELECT source FROM edges WHERE kind = 'implements')))) \
    AND NOT EXISTS (SELECT 1 FROM edges WHERE target = nodes.id \
        AND kind IN ('calls','implements','extends','type_of','returns','receives','uses')) \
    AND id NOT IN (SELECT target FROM edges WHERE kind = 'annotates' AND source IN ( \
        SELECT id FROM nodes WHERE kind = 'annotation_usage' AND ( \
            name = 'test' OR name LIKE '%::test' \
            OR name = 'wasm_bindgen_test' OR name LIKE '%::wasm_bindgen_test')))";

struct DeadRow {
    name: String,
    file: String,
    start_line: u32,
}

fn sql<T>(result: rusqlite::Result<T>) -> Result<T, String> {
    result.map_err(|error| format!("the tokensave index cannot be read: {error}"))
}

fn count(value: Option<i64>) -> u32 {
    value.unwrap_or(0).clamp(0, i64::from(u32::MAX)) as u32
}

fn dead_functions(connection: &Connection) -> Result<Vec<DeadRow>, String> {
    let mut statement = sql(connection.prepare(DEAD_CODE_SQL))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            DeadRow {
                name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                file: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                start_line: count(row.get(3)?),
            },
        ))
    }))?;
    let mut dead: Vec<(String, DeadRow)> = sql(rows.collect())?;

    // A function that an ambiguous call can reach is not dead. An old index
    // does not have this table.
    let mut reachable: HashSet<String> = HashSet::new();
    if let Ok(mut statement) = connection.prepare("SELECT candidate_node_ids FROM ambiguous_calls")
    {
        if let Ok(rows) = statement.query_map([], |row| row.get::<_, Option<String>>(0)) {
            for text in rows.flatten().flatten() {
                if let Ok(ids) = serde_json::from_str::<Vec<serde_json::Value>>(&text) {
                    for id in ids {
                        reachable.insert(match id {
                            serde_json::Value::String(id) => id,
                            other => other.to_string(),
                        });
                    }
                }
            }
        }
    }
    dead.retain(|(id, _)| !reachable.contains(id));
    Ok(dead.into_iter().map(|(_, row)| row).collect())
}

fn in_test_lines(file: &QualityFile, start_line: u32) -> bool {
    file.test_lines
        .as_ref()
        .and_then(|lines| lines.get(start_line as usize))
        .copied()
        .unwrap_or(false)
}

/// Read the quality section. `files` holds the counted files of the snapshot
/// and `areas` the ids of the areas, in the order of the matrix. An empty
/// `areas` gives no matrix.
pub fn analyze(
    root: &Path,
    branch: Option<&str>,
    files: &HashMap<String, QualityFile>,
    areas: &[String],
) -> Result<Analysis, String> {
    let connection = open(&database_path(root, branch))?;
    let production = |path: &str, start_line: u32| {
        files
            .get(path)
            .is_some_and(|file| file.prod && !in_test_lines(file, start_line))
    };

    // ── Functions ──
    let mut statement = sql(connection.prepare(
        "SELECT name, file_path, start_line, end_line, branches, cognitive_complexity, \
         distinct_operators + distinct_operands, total_operators + total_operands \
         FROM nodes WHERE kind IN ('function','method')",
    ))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?.unwrap_or_default(),
            row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            count(row.get(2)?),
            count(row.get(3)?),
            count(row.get(4)?),
            count(row.get(5)?),
            count(row.get(6)?),
            count(row.get(7)?),
        ))
    }))?;
    let mut functions: Vec<CodeFunction> = Vec::new();
    for row in rows {
        let (name, file, start, end, branches, cognitive, distinct, total) = sql(row)?;
        if !production(&file, start) {
            continue;
        }
        let lines = end.saturating_sub(start).saturating_add(1).max(1);
        let cyclomatic = branches + 1;
        let volume = if distinct > 1 {
            f64::from(total) * f64::from(distinct).log2()
        } else {
            1.0
        };
        functions.push(CodeFunction {
            name,
            file,
            line: start + 1,
            lines,
            cognitive,
            cyclomatic,
            maintainability: round1(maintainability(volume, cyclomatic, lines)),
        });
    }
    functions.sort_by(|a, b| {
        b.cognitive
            .cmp(&a.cognitive)
            .then(b.cyclomatic.cmp(&a.cyclomatic))
            .then_with(|| (&a.file, a.line).cmp(&(&b.file, b.line)))
    });

    let mut per_file: HashMap<String, FileQuality> = HashMap::new();
    for function in &functions {
        let entry = per_file.entry(function.file.clone()).or_default();
        entry.functions += 1;
        entry.max_cognitive = entry.max_cognitive.max(function.cognitive);
        entry.max_cyclomatic = entry.max_cyclomatic.max(function.cyclomatic);
        if entry.top_functions.len() < TOP_FUNCTIONS_PER_FILE && function.name != "<anonymous>" {
            entry.top_functions.push(function.clone());
        }
    }
    let mut scores: Vec<f64> = functions
        .iter()
        .filter(|function| function.lines >= MIN_LINES_FOR_MEDIAN)
        .map(|function| function.maintainability)
        .collect();
    scores.sort_by(f64::total_cmp);
    let median_maintainability = (!scores.is_empty()).then(|| scores[scores.len() / 2]);

    // ── Dead code ──
    let all_dead = dead_functions(&connection)?;
    let total_functions: i64 = sql(connection.query_row(
        "SELECT COUNT(*) FROM nodes WHERE kind IN ('function','method','singleton_method')",
        [],
        |row| row.get(0),
    ))?;
    let redundancy = if total_functions > 0 {
        (1.0 - all_dead.len() as f64 / total_functions as f64).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut dead: Vec<CodeDeadFunction> = all_dead
        .into_iter()
        .filter(|row| production(&row.file, row.start_line))
        .map(|row| CodeDeadFunction {
            name: row.name,
            file: row.file,
            line: row.start_line + 1,
        })
        .collect();
    dead.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    let dead_count = dead.len() as u32;
    dead.truncate(MAX_DEAD_FUNCTIONS);

    // ── The file graph ──
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut statement = sql(connection.prepare("SELECT path FROM files"))?;
    let paths = sql(statement.query_map([], |row| row.get::<_, String>(0)))?;
    for path in paths {
        let next = index.len();
        index.entry(sql(path)?).or_insert(next);
    }
    let mut graph = FileGraph {
        out: vec![Vec::new(); index.len()],
    };
    let mut matrix = vec![vec![0u32; areas.len()]; areas.len()];
    let mut statement = sql(connection.prepare(
        "SELECT n1.file_path, n2.file_path, COUNT(*) FROM edges e \
         JOIN nodes n1 ON e.source = n1.id JOIN nodes n2 ON e.target = n2.id \
         WHERE e.kind IN ('calls','uses') AND n1.file_path != n2.file_path \
         GROUP BY n1.file_path, n2.file_path",
    ))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            count(row.get(2)?),
        ))
    }))?;
    for row in rows {
        let (source, target, edges) = sql(row)?;
        for path in [&source, &target] {
            if !index.contains_key(path) {
                index.insert(path.clone(), graph.out.len());
                graph.out.push(Vec::new());
            }
        }
        graph.out[index[&source]].push(index[&target]);
        let area = |path: &str| files.get(path).and_then(|file| file.area);
        if let (Some(a), Some(b)) = (area(&source), area(&target)) {
            if let Some(cell) = matrix.get_mut(a).and_then(|row| row.get_mut(b)) {
                *cell = cell.saturating_add(edges);
            }
        }
    }

    // ── Equality of the complexity ──
    let mut complexity = vec![0f64; graph.out.len()];
    let mut statement = sql(connection.prepare(
        "SELECT file_path, SUM(COALESCE(branches,0) * 2 + COALESCE(loops,0) * 2 \
         + COALESCE(max_nesting,0) * 3 + (end_line - start_line + 1)) \
         FROM nodes WHERE kind != 'file' GROUP BY file_path",
    ))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, Option<f64>>(1)?,
        ))
    }))?;
    for row in rows {
        if let (Some(path), Some(value)) = sql(row)? {
            if let Some(&position) = index.get(&path) {
                complexity[position] = value.max(0.0);
            }
        }
    }

    let acyclicity = graph.acyclicity();
    let depth = graph.depth();
    let equality = 1.0 - gini(&complexity);
    let modularity = graph.modularity();
    let health = CodeHealth {
        acyclicity: round3(acyclicity),
        depth: round3(depth),
        equality: round3(equality),
        redundancy: round3(redundancy),
        modularity: round3(modularity),
        score: round3(health_score([
            acyclicity, depth, equality, redundancy, modularity,
        ])),
    };

    let quality = CodeQuality {
        functions: functions.len() as u32,
        cyclomatic_over_15: functions
            .iter()
            .filter(|function| function.cyclomatic > 15)
            .count() as u32,
        cognitive_over_30: functions
            .iter()
            .filter(|function| function.cognitive > 30)
            .count() as u32,
        median_maintainability,
        dead_functions: dead_count,
        health,
        top_functions: functions
            .iter()
            .filter(|function| function.name != "<anonymous>")
            .take(TOP_FUNCTIONS)
            .cloned()
            .collect(),
        dead,
        area_matrix: (!areas.is_empty()).then(|| CodeAreaMatrix {
            areas: areas.to_vec(),
            counts: matrix,
        }),
    };
    Ok(Analysis {
        quality,
        files: per_file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(n: usize, edges: &[(usize, usize)]) -> FileGraph {
        let mut out = vec![Vec::new(); n];
        for (source, target) in edges {
            out[*source].push(*target);
        }
        FileGraph { out }
    }

    #[test]
    fn the_maintainability_index_is_between_0_and_100() {
        assert_eq!(round1(maintainability(1.0, 1, 1)), 99.9);
        assert_eq!(maintainability(1.0e12, 400, 100_000), 0.0);
        let small = maintainability(100.0, 2, 10);
        let large = maintainability(5000.0, 20, 200);
        assert!(small > large && large > 0.0);
    }

    #[test]
    fn the_gini_coefficient_is_0_for_equal_values() {
        assert_eq!(gini(&[]), 0.0);
        assert_eq!(gini(&[5.0]), 0.0);
        assert_eq!(gini(&[0.0, 0.0]), 0.0);
        assert!(gini(&[3.0, 3.0, 3.0]).abs() < 1e-9);
        // All the complexity in one of four files: (n - 1) / n.
        assert!((gini(&[0.0, 0.0, 0.0, 8.0]) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn a_cycle_lowers_the_acyclicity() {
        assert_eq!(graph(3, &[]).acyclicity(), 1.0);
        assert_eq!(graph(3, &[(0, 1), (1, 2)]).acyclicity(), 1.0);
        // 0 -> 1 -> 0 is a cycle; 1 -> 2 and 2 -> 3 are not.
        assert_eq!(
            graph(4, &[(0, 1), (1, 0), (1, 2), (2, 3)]).acyclicity(),
            0.5
        );
    }

    #[test]
    fn a_long_chain_lowers_the_depth() {
        assert_eq!(graph(4, &[]).depth(), 1.0);
        // 4 files: the ideal depth is 2. A chain of 3 steps gives 2 / 3.
        assert!((graph(4, &[(0, 1), (1, 2), (2, 3)]).depth() - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(graph(4, &[(0, 1), (0, 2), (2, 3)]).depth(), 1.0);
        // A cycle is one step.
        assert_eq!(graph(4, &[(0, 1), (1, 0), (1, 2)]).depth(), 1.0);
    }

    #[test]
    fn separate_groups_raise_the_modularity() {
        assert_eq!(graph(0, &[]).modularity(), 1.0);
        // One group.
        assert_eq!(graph(3, &[(0, 1), (1, 2)]).modularity(), 0.0);
        // Two groups.
        assert_eq!(graph(4, &[(0, 1), (2, 3)]).modularity(), 0.5);
    }

    #[test]
    fn the_score_is_the_geometric_mean() {
        assert_eq!(health_score([1.0, 1.0, 1.0, 1.0, 1.0]), 1.0);
        assert_eq!(health_score([1.0, 0.0, 1.0, 1.0, 1.0]), 0.0);
        assert!((health_score([0.5, 0.5, 0.5, 0.5, 0.5]) - 0.5).abs() < 1e-9);
    }

    fn index(root: &Path) -> Connection {
        std::fs::create_dir_all(root.join(".tokensave")).unwrap();
        let connection = Connection::open(root.join(".tokensave/tokensave.db")).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE nodes (id TEXT PRIMARY KEY, kind TEXT, name TEXT, file_path TEXT, \
                 start_line INTEGER, end_line INTEGER, visibility TEXT, branches INTEGER, loops INTEGER, \
                 max_nesting INTEGER, parent_id TEXT, cognitive_complexity INTEGER, \
                 distinct_operators INTEGER, distinct_operands INTEGER, total_operators INTEGER, \
                 total_operands INTEGER, signature TEXT);
                 CREATE TABLE edges (id INTEGER PRIMARY KEY, source TEXT, target TEXT, kind TEXT);
                 CREATE TABLE files (path TEXT PRIMARY KEY);
                 CREATE TABLE ambiguous_calls (from_node_id TEXT, reference_name TEXT, \
                 file_path TEXT, line INTEGER, candidate_node_ids TEXT);",
            )
            .unwrap();
        connection
    }

    #[allow(clippy::too_many_arguments)]
    fn function(
        connection: &Connection,
        id: &str,
        file: &str,
        start: u32,
        end: u32,
        visibility: &str,
        branches: u32,
        cognitive: u32,
    ) {
        connection
            .execute(
                "INSERT INTO nodes VALUES (?1, 'function', ?1, ?2, ?3, ?4, ?5, ?6, 0, 1, NULL, ?7, 4, 6, 20, 30, '')",
                rusqlite::params![id, file, start, end, visibility, branches, cognitive],
            )
            .unwrap();
    }

    #[test]
    fn the_quality_section_is_read_from_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        for path in ["src/a.rs", "src/b.rs", "tests/t.rs"] {
            connection
                .execute("INSERT INTO files VALUES (?1)", [path])
                .unwrap();
        }
        function(&connection, "a_main", "src/a.rs", 0, 9, "public", 20, 40);
        function(&connection, "a_helper", "src/a.rs", 20, 22, "private", 0, 0);
        // An inline test: line index 30 is a test line.
        function(&connection, "a_inline", "src/a.rs", 30, 40, "private", 3, 9);
        function(&connection, "b_used", "src/b.rs", 0, 5, "private", 1, 2);
        function(&connection, "b_maybe", "src/b.rs", 10, 15, "private", 1, 1);
        function(&connection, "t_case", "tests/t.rs", 0, 5, "private", 0, 0);
        for (source, target) in [
            ("a_main", "b_used"),
            ("a_main", "b_used"),
            ("t_case", "a_main"),
        ] {
            connection
                .execute(
                    "INSERT INTO edges (source, target, kind) VALUES (?1, ?2, 'calls')",
                    [source, target],
                )
                .unwrap();
        }
        connection
            .execute("INSERT INTO ambiguous_calls VALUES ('a_main', 'x', 'src/a.rs', 3, '[\"b_maybe\"]')", [])
            .unwrap();
        drop(connection);

        let mut test_lines = vec![false; 50];
        for line in test_lines.iter_mut().skip(28) {
            *line = true;
        }
        let files: HashMap<String, QualityFile> = [
            (
                "src/a.rs",
                QualityFile {
                    prod: true,
                    test_lines: Some(test_lines),
                    area: Some(0),
                },
            ),
            (
                "src/b.rs",
                QualityFile {
                    prod: true,
                    test_lines: None,
                    area: Some(1),
                },
            ),
            (
                "tests/t.rs",
                QualityFile {
                    prod: false,
                    test_lines: None,
                    area: Some(1),
                },
            ),
        ]
        .into_iter()
        .map(|(path, file)| (path.to_string(), file))
        .collect();
        let areas = vec!["one".to_string(), "two".to_string()];

        let analysis = analyze(dir.path(), None, &files, &areas).unwrap();
        let quality = &analysis.quality;
        // The inline test and the function of the test file are not counted.
        assert_eq!(quality.functions, 4);
        assert_eq!(quality.cyclomatic_over_15, 1);
        assert_eq!(quality.cognitive_over_30, 1);
        assert_eq!(quality.top_functions[0].name, "a_main");
        assert_eq!(
            (
                quality.top_functions[0].line,
                quality.top_functions[0].lines
            ),
            (1, 10)
        );
        assert_eq!(quality.top_functions[0].cyclomatic, 21);
        assert!(quality.median_maintainability.is_some());
        // `a_helper` is dead. `b_maybe` is the target of an ambiguous call.
        assert_eq!(quality.dead_functions, 1);
        assert_eq!(quality.dead[0].name, "a_helper");
        assert_eq!(quality.dead[0].line, 21);
        assert_eq!(quality.health.acyclicity, 1.0);
        assert!((0.0..=1.0).contains(&quality.health.score));
        let matrix = quality.area_matrix.as_ref().unwrap();
        assert_eq!(matrix.counts, vec![vec![0, 2], vec![1, 0]]);

        let a = &analysis.files["src/a.rs"];
        assert_eq!(
            (a.functions, a.max_cognitive, a.max_cyclomatic),
            (2, 40, 21)
        );
        assert_eq!(a.top_functions.len(), 2);
        assert!(!analysis.files.contains_key("tests/t.rs"));

        assert!(analyze(dir.path(), None, &files, &[])
            .unwrap()
            .quality
            .area_matrix
            .is_none());
    }

    #[test]
    fn a_missing_index_is_an_error_that_the_snapshot_reports() {
        let dir = tempfile::tempdir().unwrap();
        assert!(analyze(dir.path(), None, &HashMap::new(), &[]).is_err());
    }
}
