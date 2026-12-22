//! Read the quality section of a snapshot from the tokensave index.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit::Visit;

use super::{CodeAreaMatrix, CodeDeadFunction, CodeFunction, CodeHealth, CodeQuality};
use crate::code_index::{index_db_path, BRANCH_META_PATH};

const TOP_FUNCTIONS: usize = 50;
const TOP_FUNCTIONS_PER_FILE: usize = 3;
const MAX_DEAD_FUNCTIONS: usize = 100;
/// The median maintainability ignores the functions shorter than this.
const MIN_LINES_FOR_MEDIAN: u32 = 5;

/// What the snapshot knows about one counted file.
pub struct QualityFile<'a> {
    pub prod: bool,
    pub language: &'a str,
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
pub(super) fn database_path(root: &Path, branch: Option<&str>) -> PathBuf {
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

pub(super) fn database_modified(db: &Path) -> Option<chrono::DateTime<chrono::Local>> {
    let modified = crate::code_index::file_modified(db)?;
    let mut wal = db.as_os_str().to_os_string();
    wal.push("-wal");
    let wal = std::fs::metadata(wal)
        .ok()
        .filter(|meta| meta.len() > 0)
        .and_then(|meta| meta.modified().ok())
        .map(chrono::DateTime::from);
    Some(wal.map_or(modified, |wal| modified.max(wal)))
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

const DEAD_CODE_SQL: &str =
    "SELECT id, name, file_path, start_line, parent_id, signature FROM nodes \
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
            OR name = 'wasm_bindgen_test' OR name LIKE '%::wasm_bindgen_test' \
            OR name IN ('tauri::command','wasm_bindgen','wasm_bindgen::wasm_bindgen', \
                        'no_mangle','export_name') \
            OR (nodes.file_path LIKE '%.cs' AND name IN ( \
                'RuntimeInitializeOnLoadMethod','RuntimeInitializeOnLoadMethodAttribute', \
                'InitializeOnLoadMethod','InitializeOnLoadMethodAttribute', \
                'MenuItem','MenuItemAttribute')))))";

struct DeadRow {
    id: String,
    name: String,
    file: String,
    start_line: u32,
    parent_id: Option<String>,
    signature: Option<String>,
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
        Ok(DeadRow {
            id: row.get(0)?,
            name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            file: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            start_line: count(row.get(3)?),
            parent_id: row.get(4)?,
            signature: row.get(5)?,
        })
    }))?;
    let mut dead: Vec<DeadRow> = sql(rows.collect())?;
    let reachable = ambiguous_targets(connection);
    dead.retain(|row| !reachable.contains(&row.id));
    Ok(dead)
}

/// The functions that an ambiguous call can reach. They are not dead. An old
/// index does not have this table.
fn ambiguous_targets(connection: &Connection) -> HashSet<String> {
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
    reachable
}

// Unity dispatches these messages without a source-level call. Restrict the
// filter to indexed classes that directly declare a Unity base: matching a
// method name alone would hide ordinary C# methods.
const UNITY_MESSAGES: &[&str] = &[
    "Awake",
    "Start",
    "Reset",
    "OnEnable",
    "OnDisable",
    "OnDestroy",
    "OnValidate",
    "Update",
    "LateUpdate",
    "FixedUpdate",
    "OnGUI",
    "OnDrawGizmos",
    "OnDrawGizmosSelected",
    "OnApplicationFocus",
    "OnApplicationPause",
    "OnApplicationQuit",
    "OnAudioFilterRead",
    "OnAnimatorIK",
    "OnAnimatorMove",
    "OnBecameVisible",
    "OnBecameInvisible",
    "OnCollisionEnter",
    "OnCollisionExit",
    "OnCollisionStay",
    "OnCollisionEnter2D",
    "OnCollisionExit2D",
    "OnCollisionStay2D",
    "OnTriggerEnter",
    "OnTriggerExit",
    "OnTriggerStay",
    "OnTriggerEnter2D",
    "OnTriggerExit2D",
    "OnTriggerStay2D",
    "OnControllerColliderHit",
    "OnJointBreak",
    "OnJointBreak2D",
    "OnParticleCollision",
    "OnParticleSystemStopped",
    "OnParticleTrigger",
    "OnParticleUpdateJobScheduled",
    "OnMouseDown",
    "OnMouseDrag",
    "OnMouseEnter",
    "OnMouseExit",
    "OnMouseOver",
    "OnMouseUp",
    "OnMouseUpAsButton",
    "OnPreCull",
    "OnPreRender",
    "OnPostRender",
    "OnRenderObject",
    "OnWillRenderObject",
    "OnRenderImage",
    "OnTransformChildrenChanged",
    "OnTransformParentChanged",
    "OnRectTransformDimensionsChange",
    "OnCanvasGroupChanged",
];

fn exclude_unity_messages(connection: &Connection, dead: &mut Vec<DeadRow>) -> Result<(), String> {
    let mut statement = sql(connection.prepare(
        "SELECT id, signature FROM nodes WHERE kind = 'class' AND file_path LIKE '%.cs'",
    ))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    }))?;
    let mut classes = HashSet::new();
    for row in rows {
        let (id, signature) = sql(row)?;
        let Some(signature) = signature else { continue };
        let Some((_, bases)) = signature.split_once(':') else {
            continue;
        };
        if bases.split(',').any(|base| {
            matches!(
                base.split_whitespace().next(),
                Some(
                    "MonoBehaviour"
                        | "UnityEngine.MonoBehaviour"
                        | "ScriptableObject"
                        | "UnityEngine.ScriptableObject"
                )
            )
        }) {
            classes.insert(id);
        }
    }
    dead.retain(|row| {
        !(row
            .parent_id
            .as_ref()
            .is_some_and(|id| classes.contains(id))
            && UNITY_MESSAGES.contains(&row.name.as_str())
            // Unity messages are instance methods. Do not hide a static method
            // just because it has the same name.
            && !row.signature.as_deref().is_some_and(|signature| {
                signature.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| word == "static")
            }))
    });
    Ok(())
}

/// The file extensions of C and C++ source and header files.
const CPP_EXTENSIONS: &[&str] = &["h", "hh", "hpp", "hxx", "inl", "c", "cc", "cpp", "cxx"];

fn is_cpp(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            CPP_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// A file that a compiler gets directly, not a header.
fn is_cpp_source(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["c", "cc", "cpp", "cxx"]
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|part| part == word)
}

/// The C++ text with each comment and each string literal changed to spaces.
/// The line breaks stay, thus the line numbers do not change.
fn blank_comments_and_strings(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    let blank = |byte: u8| if byte == b'\n' { b'\n' } else { b' ' };
    while index < bytes.len() {
        let byte = bytes[index];
        let next = bytes.get(index + 1).copied();
        if byte == b'/' && next == Some(b'/') {
            while index < bytes.len() && bytes[index] != b'\n' {
                out.push(b' ');
                index += 1;
            }
        } else if byte == b'/' && next == Some(b'*') {
            out.extend_from_slice(b"  ");
            index += 2;
            while index < bytes.len()
                && !(bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/'))
            {
                out.push(blank(bytes[index]));
                index += 1;
            }
            if index < bytes.len() {
                out.extend_from_slice(b"  ");
                index += 2;
            }
        } else if byte == b'"' || byte == b'\'' {
            out.push(byte);
            index += 1;
            while index < bytes.len() && bytes[index] != byte && bytes[index] != b'\n' {
                if bytes[index] == b'\\' && index + 1 < bytes.len() {
                    out.push(b' ');
                    index += 1;
                }
                out.push(blank(bytes[index]));
                index += 1;
            }
            if index < bytes.len() && bytes[index] == byte {
                out.push(byte);
                index += 1;
            }
        } else {
            out.push(byte);
            index += 1;
        }
    }
    // Only ASCII bytes changed, thus the text is still UTF-8.
    String::from_utf8(out).unwrap_or_default()
}

/// The functions that a `UFUNCTION` macro marks in a C++ text: the line of
/// the declaration, counted from 0, and the name of the function.
fn reflected_functions(source: &str) -> Vec<(u32, String)> {
    let text = blank_comments_and_strings(source);
    let bytes = text.as_bytes();
    let line_of = |offset: usize| bytes[..offset].iter().filter(|&&b| b == b'\n').count() as u32;
    let ident = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut found = Vec::new();
    let mut search = 0;
    while let Some(position) = text[search..].find("UFUNCTION") {
        let start = search + position;
        search = start + "UFUNCTION".len();
        if (start > 0 && ident(bytes[start - 1])) || bytes.get(search).copied().is_some_and(ident) {
            continue;
        }
        // Skip the arguments of the macro.
        let mut index = search;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if bytes.get(index) != Some(&b'(') {
            continue;
        }
        let mut depth = 0usize;
        while index < bytes.len() {
            match bytes[index] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            index += 1;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let declaration = index;
        // The name is the identifier before the parameter list.
        let Some(open) = text[declaration..].find(['(', ';', '{']) else {
            break;
        };
        let open = declaration + open;
        search = search.max(declaration);
        if bytes[open] != b'(' {
            continue;
        }
        let end = text[..open].trim_end().len();
        let begin = text[..end]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .map_or(0, |at| at + 1);
        if begin < end && begin >= declaration {
            found.push((line_of(declaration), text[begin..end].to_string()));
        }
    }
    found
}

/// Unreal Engine calls the functions that `UFUNCTION` marks through its
/// reflection: from Blueprints, delegates, replication and the console. The
/// engine also calls the virtual functions that a class overrides. The
/// index has no call edge for these calls, thus the snapshot removes them
/// from the dead functions.
fn exclude_unreal_entry_points(
    root: &Path,
    files: &HashMap<String, QualityFile<'_>>,
    dead: &mut Vec<DeadRow>,
) {
    if !dead.iter().any(|row| is_cpp(&row.file)) {
        return;
    }
    dead.retain(|row| {
        !(is_cpp(&row.file)
            && row
                .signature
                .as_deref()
                .is_some_and(|signature| has_word(signature, "override")))
    });
    let mut lines: HashSet<(String, u32)> = HashSet::new();
    let mut names: HashSet<String> = HashSet::new();
    for path in files.keys().filter(|path| is_cpp(path)) {
        let Ok(source) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        if !source.contains("UFUNCTION") {
            continue;
        }
        for (line, name) in reflected_functions(&source) {
            lines.insert((path.clone(), line));
            // The C++ bodies of a Blueprint native event and of an RPC.
            names.insert(format!("{name}_Implementation"));
            names.insert(format!("{name}_Validate"));
            names.insert(name);
        }
    }
    dead.retain(|row| {
        if !is_cpp(&row.file) {
            return true;
        }
        if lines.contains(&(row.file.clone(), row.start_line)) {
            return false;
        }
        // The definition `AClass::Name(` of a reflected function. A free
        // function with the same name stays a dead candidate.
        !(names.contains(&row.name)
            && row
                .signature
                .as_deref()
                .is_some_and(|signature| signature.contains(&format!("::{}(", row.name))))
    });
}

/// The name that tokensave gives to a function without a name of its own.
const ANONYMOUS: &str = "<anonymous>";

/// The class scope in front of the name in the signature of a C++ definition:
/// `["A", "B"]` for `int A<T>::B::Name(int X)`. `None` without a scope.
fn cpp_definition_scope(signature: &str, name: &str) -> Option<Vec<String>> {
    let needle = format!("::{name}");
    let at = signature
        .match_indices(&needle)
        .find(|(at, _)| signature[at + needle.len()..].trim_start().starts_with('('))?
        .0;
    // Read back to the start of the scope. Template arguments are not a part
    // of the name of a class.
    let mut scope = Vec::new();
    let mut part = String::new();
    let mut depth = 0usize;
    for character in signature[..at].chars().rev() {
        match character {
            '>' => depth += 1,
            '<' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            ':' => {
                if !part.is_empty() {
                    scope.push(part.chars().rev().collect());
                    part.clear();
                }
            }
            c if c.is_alphanumeric() || c == '_' => part.push(c),
            _ => break,
        }
    }
    if !part.is_empty() {
        scope.push(part.chars().rev().collect());
    }
    scope.reverse();
    (!scope.is_empty()).then_some(scope)
}

/// The name of a C++ node. tokensave names a definition with two or more
/// qualifiers, for example `void A::B::Go()`, `<anonymous>`: the signature
/// then gives the name.
fn cpp_node_name(name: &str, signature: Option<&str>) -> String {
    if name != ANONYMOUS {
        return name.to_string();
    }
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    signature
        .and_then(|text| text.split_once('('))
        .map(|(head, _)| head.trim_end())
        .and_then(|head| {
            let start = head.trim_end_matches(ident).len();
            (start < head.len() && head[..start].ends_with("::")).then(|| head[start..].to_string())
        })
        .unwrap_or_else(|| name.to_string())
}

/// The functions that a C or C++ header declares outside a class. tokensave
/// makes no node for a prototype in `extern "C" { }` or after a macro, such
/// as `MY_API(int) f(int);`.
fn header_functions(source: &str) -> HashSet<String> {
    let text = blank_comments_and_strings(source);
    let bytes = text.as_bytes();
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = HashSet::new();
    // One flag for each open brace: true for `extern "C"` and a namespace.
    let mut braces: Vec<bool> = Vec::new();
    let mut parens = 0usize;
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'#' if text[start..index].trim().is_empty() => {
                // A preprocessor line, with its continuation lines.
                while index < bytes.len() && bytes[index] != b'\n' {
                    let escaped = bytes[index] == b'\\';
                    index += 1;
                    if escaped && bytes.get(index) == Some(&b'\r') {
                        index += 1;
                    }
                    if escaped && bytes.get(index) == Some(&b'\n') {
                        index += 1;
                    }
                }
                start = index;
                continue;
            }
            b'{' => {
                let head = text[start..index].trim();
                braces.push(
                    !head.contains('(')
                        && ((head.starts_with("extern") && head.contains('"'))
                            || has_word(head, "namespace")),
                );
                parens = 0;
                start = index + 1;
            }
            b'}' => {
                braces.pop();
                parens = 0;
                start = index + 1;
            }
            b';' if parens == 0 => start = index + 1,
            b'(' => {
                if parens == 0 && braces.iter().all(|open| *open) {
                    let head = text[start..index].trim_end();
                    let at = head.trim_end_matches(ident).len();
                    let before = head[..at].trim_end();
                    if at < head.len()
                        && !head.contains('=')
                        && before.ends_with(|c: char| ident(c) || "*&>)".contains(c))
                    {
                        found.insert(head[at..].to_string());
                    }
                }
                parens += 1;
            }
            b')' => parens = parens.saturating_sub(1),
            _ => {}
        }
        index += 1;
    }
    found
}

/// The classes and namespaces of the index.
struct CppScopes(HashMap<String, CppScope>);

struct CppScope {
    name: String,
    parent: Option<String>,
    class: bool,
}

impl CppScopes {
    fn load(connection: &Connection) -> Result<Self, String> {
        let mut statement = sql(connection.prepare(
            "SELECT id, name, parent_id, kind FROM nodes \
             WHERE kind IN ('class','struct','union','namespace')",
        ))?;
        let rows = sql(statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                CppScope {
                    name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    parent: row.get(2)?,
                    class: row.get::<_, String>(3)? != "namespace",
                },
            ))
        }))?;
        Ok(Self(sql(rows.collect())?))
    }

    fn is_class(&self, id: &str) -> bool {
        self.0.get(id).is_some_and(|scope| scope.class)
    }

    /// The names from the outer namespace to the node `parent`.
    fn of(&self, parent: Option<&str>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut next = parent;
        // The limit stops a loop in a damaged index.
        for _ in 0..32 {
            let Some(scope) = next.and_then(|id| self.0.get(id)) else {
                break;
            };
            out.extend(scope.name.rsplit("::").map(str::to_string));
            next = scope.parent.as_deref();
        }
        out.reverse();
        out
    }
}

/// True when two scopes can be the same one. A definition can omit the outer
/// scope after `using namespace`, but it always gives its class.
fn same_cpp_scope(a: &[String], b: &[String]) -> bool {
    a == b || (!a.is_empty() && !b.is_empty() && (a.ends_with(b) || b.ends_with(a)))
}

/// What each C++ file can see through its `#include` lines (#111).
///
/// tokensave joins some calls by the name only: a call to `TArray::Num` of
/// the engine, which is not in the index, goes to any `Num` of the project.
/// A true call needs a declaration that the source file can see.
struct CppIncludes {
    root: PathBuf,
    files: Vec<String>,
    ids: HashMap<String, usize>,
    /// The files that each file includes directly.
    direct: Vec<Vec<usize>>,
    nodes: HashMap<String, CppNode>,
    /// The nodes with each name: the file and the scope.
    declared: HashMap<String, Vec<(usize, Vec<String>)>>,
    /// The last source file, and the files that it can see.
    seen: Option<(usize, HashSet<usize>)>,
    /// The functions that the text of a header declares, read on demand.
    header_functions: HashMap<usize, HashSet<String>>,
}

struct CppNode {
    name: String,
    scope: Vec<String>,
    /// A function that is not a member, not `static` and not in an anonymous
    /// namespace: a different file can declare it.
    linkable: bool,
}

impl CppIncludes {
    /// `None` when the index has no `#include` of a C or C++ file. Then there
    /// is no information to refuse a call.
    fn load(root: &Path, connection: &Connection) -> Result<Option<Self>, String> {
        let mut statement =
            sql(connection.prepare("SELECT file_path, name FROM nodes WHERE kind = 'include'"))?;
        let rows = sql(statement.query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ))
        }))?;
        let mut includes: Vec<(String, String)> = sql(rows.collect())?;
        includes.retain(|(file, _)| is_cpp(file));
        if includes.is_empty() {
            return Ok(None);
        }

        let mut statement = sql(connection.prepare("SELECT path FROM files"))?;
        let paths = sql(statement.query_map([], |row| row.get::<_, String>(0)))?;
        let mut files: Vec<String> = sql(paths.collect())?;
        files.retain(|path| is_cpp(path));
        let ids: HashMap<String, usize> = files
            .iter()
            .enumerate()
            .map(|(id, path)| (path.clone(), id))
            .collect();
        let file_name = |path: &str| {
            path.rsplit('/')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase()
        };
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (id, path) in files.iter().enumerate() {
            by_name.entry(file_name(path)).or_default().push(id);
        }

        let mut direct = vec![Vec::new(); files.len()];
        for (file, include) in &includes {
            let Some(&from) = ids.get(file) else {
                continue;
            };
            let include = include
                .trim_matches(|c: char| matches!(c, '"' | '<' | '>') || c.is_whitespace())
                .replace('\\', "/");
            if let Some(&to) = ids.get(&relative_to(file, &include)) {
                direct[from].push(to);
                continue;
            }
            // The include folders are not known: accept each file whose path
            // ends with the path of the line.
            let tail = format!(
                "/{}",
                include
                    .split('/')
                    .filter(|part| !matches!(*part, "" | "." | ".."))
                    .collect::<Vec<_>>()
                    .join("/")
                    .to_ascii_lowercase()
            );
            direct[from].extend(
                by_name
                    .get(&file_name(&include))
                    .into_iter()
                    .flatten()
                    .filter(|&&id| format!("/{}", files[id].to_ascii_lowercase()).ends_with(&tail)),
            );
        }

        let scopes = CppScopes::load(connection)?;
        let mut nodes = HashMap::new();
        let mut declared: HashMap<String, Vec<(usize, Vec<String>)>> = HashMap::new();
        let mut statement = sql(connection.prepare(
            "SELECT id, name, file_path, parent_id, signature, kind FROM nodes \
             WHERE kind NOT IN ('file','include')",
        ))?;
        let mut rows = sql(statement.query([]))?;
        while let Some(row) = sql(rows.next())? {
            let file: String = sql(row.get::<_, Option<String>>(2))?.unwrap_or_default();
            let Some(&file) = ids.get(&file) else {
                continue;
            };
            let name: String = sql(row.get::<_, Option<String>>(1))?.unwrap_or_default();
            let parent: Option<String> = sql(row.get(3))?;
            let signature: Option<String> = sql(row.get(4))?;
            let name = cpp_node_name(&name, signature.as_deref());
            let mut scope = scopes.of(parent.as_deref());
            let qualifier = signature
                .as_deref()
                .and_then(|text| cpp_definition_scope(text, &name));
            let linkable = sql(row.get::<_, String>(5))? == "function"
                && qualifier.is_none()
                && !parent.as_deref().is_some_and(|id| scopes.is_class(id))
                && !scope.iter().any(|part| part == ANONYMOUS)
                && !signature
                    .as_deref()
                    .is_some_and(|text| has_word(text, "static"));
            scope.extend(qualifier.unwrap_or_default());
            declared
                .entry(name.clone())
                .or_default()
                .push((file, scope.clone()));
            nodes.insert(
                sql(row.get(0))?,
                CppNode {
                    name,
                    scope,
                    linkable,
                },
            );
        }
        Ok(Some(Self {
            root: root.to_path_buf(),
            files,
            ids,
            direct,
            nodes,
            declared,
            seen: None,
            header_functions: HashMap::new(),
        }))
    }

    /// True when the source file can see the target: it includes the file of
    /// the target or a file that declares it, directly or through other files.
    fn sees(&mut self, source: &str, target: &str, node: &str) -> bool {
        let (Some(&from), Some(&to)) = (self.ids.get(source), self.ids.get(target)) else {
            return true;
        };
        // The edges come in the order of the source file.
        if self.seen.as_ref().map(|(file, _)| *file) != Some(from) {
            let mut seen = HashSet::from([from]);
            let mut stack = vec![from];
            while let Some(file) = stack.pop() {
                for &next in &self.direct[file] {
                    if seen.insert(next) {
                        stack.push(next);
                    }
                }
            }
            self.seen = Some((from, seen));
        }
        let Some((_, seen)) = &self.seen else {
            return true;
        };
        if seen.contains(&to) {
            return true;
        }
        let Some(node) = self.nodes.get(node) else {
            return false;
        };
        let declared = self
            .declared
            .get(&node.name)
            .into_iter()
            .flatten()
            .any(|(file, declared)| seen.contains(file) && same_cpp_scope(&node.scope, declared));
        if declared || !node.linkable {
            return declared;
        }
        // The index can omit a prototype. Then the text of the headers that
        // the source file sees tells it.
        seen.iter()
            .filter(|&&file| !is_cpp_source(&self.files[file]))
            .any(|file| {
                self.header_functions
                    .entry(*file)
                    .or_insert_with(|| {
                        std::fs::read_to_string(self.root.join(&self.files[*file]))
                            .map(|text| header_functions(&text))
                            .unwrap_or_default()
                    })
                    .contains(&node.name)
            })
    }
}

/// The path of an `#include` line from the folder of its file.
fn relative_to(file: &str, include: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in include.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The index has two nodes for a C++ member function that has its body out of
/// the class: the declaration and the definition. The calls go to the
/// definition only. Join the two (#110):
/// - a declaration is not dead when a call reaches its definition;
/// - when the two are dead, the row shows the place of the definition.
///
/// The visibility of a definition does not help: the index does not know that
/// the member is private. Overloads have the same name, thus a call to one of
/// them keeps all of them out of the list.
///
/// A prototype of a free function in the same file, for example `static int
/// F();`, is a second node also. The same two rules apply to it.
fn join_cpp_declarations(
    connection: &Connection,
    production: impl Fn(&str, u32) -> bool,
    dead: &mut Vec<DeadRow>,
) -> Result<(), String> {
    struct Definition {
        id: String,
        file: String,
        start_line: u32,
        scope: Vec<String>,
    }

    // The compiler calls a destructor, and the index gives no name to an
    // operator: a missing call tells nothing about them.
    dead.retain(|row| !(is_cpp(&row.file) && (row.name.starts_with('~') || row.name == ANONYMOUS)));
    let names: HashSet<String> = dead
        .iter()
        .filter(|row| is_cpp(&row.file))
        .map(|row| row.name.clone())
        .collect();
    if names.is_empty() {
        return Ok(());
    }

    let scopes = CppScopes::load(connection)?;

    let mut definitions: HashMap<String, Vec<Definition>> = HashMap::new();
    let mut statement = sql(connection.prepare(
        "SELECT id, name, file_path, start_line, parent_id, signature FROM nodes \
         WHERE kind IN ('function','method') AND signature LIKE '%::%' \
         ORDER BY file_path, start_line",
    ))?;
    let mut rows = sql(statement.query([]))?;
    while let Some(row) = sql(rows.next())? {
        let name: String = sql(row.get::<_, Option<String>>(1))?.unwrap_or_default();
        let file: String = sql(row.get::<_, Option<String>>(2))?.unwrap_or_default();
        if !is_cpp(&file) {
            continue;
        }
        let signature: String = sql(row.get(5))?;
        let name = cpp_node_name(&name, Some(&signature));
        if !names.contains(&name) {
            continue;
        }
        let Some(qualifier) = cpp_definition_scope(&signature, &name) else {
            continue;
        };
        let parent: Option<String> = sql(row.get(4))?;
        let mut scope = scopes.of(parent.as_deref());
        scope.extend(qualifier);
        definitions.entry(name).or_default().push(Definition {
            id: sql(row.get(0))?,
            file,
            start_line: count(sql(row.get(3))?),
            scope,
        });
    }

    let reachable = ambiguous_targets(connection);
    let mut used = sql(connection.prepare(
        "SELECT EXISTS (SELECT 1 FROM edges WHERE target = ?1 \
         AND kind IN ('calls','implements','extends','type_of','returns','receives','uses'))",
    ))?;
    let mut is_live = |id: &str| -> Result<bool, String> {
        Ok(reachable.contains(id) || sql(used.query_row([id], |row| row.get::<_, bool>(0)))?)
    };
    let mut same_name = sql(connection.prepare(
        "SELECT id, start_line, parent_id, signature FROM nodes \
         WHERE file_path = ?1 AND name = ?2 AND id != ?3 AND kind = 'function'",
    ))?;
    // Two dead overloads give two rows: each takes its own definition.
    let mut shown: HashSet<String> = HashSet::new();
    let mut kept = Vec::with_capacity(dead.len());
    for mut row in std::mem::take(dead) {
        let in_class = row
            .parent_id
            .as_ref()
            .is_some_and(|parent| scopes.is_class(parent));
        if !is_cpp(&row.file) {
            kept.push(row);
            continue;
        }
        let scope = scopes.of(row.parent_id.as_deref());
        if !in_class {
            let others = sql(
                same_name.query_map([&row.file, &row.name, &row.id], |other| {
                    Ok((
                        other.get::<_, String>(0)?,
                        count(other.get(1)?),
                        other.get::<_, Option<String>>(2)?,
                        other.get::<_, Option<String>>(3)?,
                    ))
                }),
            )?;
            let mut hidden = false;
            for other in others {
                let (id, start_line, parent, signature) = sql(other)?;
                let member = signature
                    .as_deref()
                    .is_some_and(|text| cpp_definition_scope(text, &row.name).is_some());
                if member || scopes.of(parent.as_deref()) != scope {
                    continue;
                }
                // The definition comes after its prototype: show only that one.
                let prototype = start_line > row.start_line && signature == row.signature;
                hidden = hidden || prototype || is_live(&id)?;
            }
            if !hidden {
                kept.push(row);
            }
            continue;
        }
        let found: Vec<&Definition> = definitions
            .get(&row.name)
            .into_iter()
            .flatten()
            .filter(|definition| {
                definition.id != row.id && same_cpp_scope(&scope, &definition.scope)
            })
            .collect();
        let mut live = false;
        for definition in &found {
            live = live || is_live(&definition.id)?;
        }
        if live {
            continue;
        }
        if let Some(definition) = found.iter().find(|definition| {
            !shown.contains(&definition.id) && production(&definition.file, definition.start_line)
        }) {
            shown.insert(definition.id.clone());
            row.file.clone_from(&definition.file);
            row.start_line = definition.start_line;
        }
        kept.push(row);
    }
    *dead = kept;
    Ok(())
}

const SERDE_FUNCTION_KEYS: &[&str] = &[
    "default",
    "with",
    "serialize_with",
    "deserialize_with",
    "skip_serializing_if",
];

#[derive(Default)]
struct SerdeFunctions(HashSet<String>);

impl<'ast> Visit<'ast> for SerdeFunctions {
    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        if !attr.path().is_ident("serde") {
            return;
        }
        let Ok(entries) =
            attr.parse_args_with(Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated)
        else {
            return;
        };
        for entry in entries {
            let syn::Meta::NameValue(entry) = entry else {
                continue;
            };
            if !SERDE_FUNCTION_KEYS
                .iter()
                .any(|key| entry.path.is_ident(key))
            {
                continue;
            }
            let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(value),
                ..
            }) = entry.value
            else {
                continue;
            };
            if let Ok(path) = syn::Path::parse_mod_style.parse_str(&value.value()) {
                if let Some(name) = path.segments.last() {
                    self.0.insert(name.ident.to_string());
                }
            }
        }
    }
}

fn exclude_serde_functions(
    root: &Path,
    files: &HashMap<String, QualityFile<'_>>,
    dead: &mut Vec<DeadRow>,
) {
    if !dead.iter().any(|row| files[&row.file].language == "Rust") {
        return;
    }
    let mut packages_by_dir = HashMap::new();
    let mut packages_by_file = HashMap::new();
    for (path, _) in files.iter().filter(|(_, file)| file.language == "Rust") {
        let Some(parent) = Path::new(path).parent() else {
            continue;
        };
        let package = packages_by_dir.entry(parent).or_insert_with(|| {
            parent
                .ancestors()
                .find(|dir| root.join(dir).join("Cargo.toml").is_file())
        });
        if let Some(package) = *package {
            packages_by_file.insert(path.as_str(), package);
        }
    }
    let mut references = HashMap::new();
    for row in dead.iter() {
        if let Some(&package) = packages_by_file.get(row.file.as_str()) {
            references
                .entry(package)
                .or_insert_with(SerdeFunctions::default);
        }
    }
    for (path, package) in &packages_by_file {
        let Some(functions) = references.get_mut(package) else {
            continue;
        };
        let Ok(source) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        if !source.contains("serde") {
            continue;
        }
        if let Ok(syntax) = syn::parse_file(&source) {
            functions.visit_file(&syntax);
        }
    }
    dead.retain(|row| {
        !packages_by_file
            .get(row.file.as_str())
            .and_then(|package| references.get(package))
            .is_some_and(|functions| functions.0.contains(&row.name))
    });
}

fn in_test_lines(file: &QualityFile<'_>, start_line: u32) -> bool {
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
    files: &HashMap<String, QualityFile<'_>>,
    areas: &[String],
) -> Result<Analysis, String> {
    analyze_database(root, &database_path(root, branch), files, areas)
}

pub(super) fn analyze_database(
    root: &Path,
    database: &Path,
    files: &HashMap<String, QualityFile<'_>>,
    areas: &[String],
) -> Result<Analysis, String> {
    let connection = open(database)?;
    let production = |path: &str, start_line: u32| {
        files
            .get(path)
            .is_some_and(|file| file.prod && !in_test_lines(file, start_line))
    };

    // ── Functions ──
    let mut statement = sql(connection.prepare(
        "SELECT name, file_path, start_line, end_line, branches, cognitive_complexity, \
         distinct_operators + distinct_operands, total_operators + total_operands, kind \
         FROM nodes WHERE kind IN ('function','method','singleton_method')",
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
            row.get::<_, String>(8)?,
        ))
    }))?;
    let mut functions: Vec<CodeFunction> = Vec::new();
    let mut total_functions = 0u32;
    for row in rows {
        let (name, file, start, end, branches, cognitive, distinct, total, kind) = sql(row)?;
        if !production(&file, start) {
            continue;
        }
        total_functions += 1;
        if kind == "singleton_method" {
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
    let mut candidates: Vec<_> = dead_functions(&connection)?
        .into_iter()
        .filter(|row| production(&row.file, row.start_line))
        .collect();
    exclude_serde_functions(root, files, &mut candidates);
    exclude_unity_messages(&connection, &mut candidates)?;
    exclude_unreal_entry_points(root, files, &mut candidates);
    join_cpp_declarations(&connection, production, &mut candidates)?;
    let redundancy = if total_functions > 0 {
        1.0 - candidates.len() as f64 / f64::from(total_functions)
    } else {
        1.0
    };
    let mut dead: Vec<CodeDeadFunction> = candidates
        .into_iter()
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
        let path = sql(path)?;
        if files.get(&path).is_some_and(|file| file.prod) {
            let next = index.len();
            index.entry(path).or_insert(next);
        }
    }
    let mut graph = FileGraph {
        out: vec![Vec::new(); index.len()],
    };
    let mut includes = CppIncludes::load(root, &connection)?;
    let mut matrix = vec![vec![0u32; areas.len()]; areas.len()];
    let mut statement = sql(connection.prepare(
        "SELECT n1.file_path, n2.file_path, n1.start_line, n2.start_line, COUNT(*), n2.id FROM edges e \
         JOIN nodes n1 ON e.source = n1.id JOIN nodes n2 ON e.target = n2.id \
         WHERE e.kind IN ('calls','uses') AND n1.file_path != n2.file_path \
         GROUP BY n1.file_path, n2.file_path, n1.start_line, n2.start_line, n2.id \
         ORDER BY n1.file_path, n2.file_path",
    ))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            count(row.get(2)?),
            count(row.get(3)?),
            count(row.get(4)?),
            row.get::<_, String>(5)?,
        ))
    }))?;
    for row in rows {
        let (source, target, source_line, target_line, edges, node) = sql(row)?;
        let (Some(&from), Some(&to)) = (index.get(&source), index.get(&target)) else {
            continue;
        };
        let source_file = &files[&source];
        let target_file = &files[&target];
        if source_file.language != target_file.language
            || in_test_lines(source_file, source_line)
            || in_test_lines(target_file, target_line)
        {
            continue;
        }
        if let Some(includes) = &mut includes {
            if is_cpp(&source) && is_cpp(&target) && !includes.sees(&source, &target, &node) {
                continue;
            }
        }
        if graph.out[from].last() != Some(&to) {
            graph.out[from].push(to);
        }
        if let (Some(a), Some(b)) = (source_file.area, target_file.area) {
            if let Some(cell) = matrix.get_mut(a).and_then(|row| row.get_mut(b)) {
                *cell = cell.saturating_add(edges);
            }
        }
    }

    // ── Equality of the complexity ──
    let mut complexity = vec![0f64; graph.out.len()];
    let mut statement = sql(connection.prepare(
        "SELECT file_path, start_line, COALESCE(branches,0) * 2 + COALESCE(loops,0) * 2 \
         + COALESCE(max_nesting,0) * 3 + (end_line - start_line + 1) \
         FROM nodes WHERE kind != 'file'",
    ))?;
    let rows = sql(statement.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            count(row.get(1)?),
            row.get::<_, Option<f64>>(2)?,
        ))
    }))?;
    for row in rows {
        if let (Some(path), line, Some(value)) = sql(row)? {
            if let Some(&position) = index.get(&path) {
                if production(&path, line) {
                    complexity[position] += value;
                }
            }
        }
    }
    for value in &mut complexity {
        *value = value.max(0.0);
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
        super::super::tests::index_fixture(&index_db_path(root))
    }

    #[test]
    fn the_index_time_includes_a_nonempty_wal() {
        use std::fs::{File, FileTimes};
        use std::time::{Duration, SystemTime};

        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.db");
        let older = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let newer = older + Duration::from_secs(60);
        File::create(&db)
            .unwrap()
            .set_times(FileTimes::new().set_modified(older))
            .unwrap();
        let wal = db.with_file_name("index.db-wal");
        File::create(&wal)
            .unwrap()
            .set_times(FileTimes::new().set_modified(newer))
            .unwrap();
        assert_eq!(database_modified(&db), Some(older.into()));
        std::fs::write(&wal, "WAL data").unwrap();
        File::options()
            .write(true)
            .open(&wal)
            .unwrap()
            .set_times(FileTimes::new().set_modified(newer))
            .unwrap();
        assert_eq!(database_modified(&db), Some(newer.into()));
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

    fn add_file(connection: &Connection, path: &str, name: &str, branches: u32) {
        connection
            .execute("INSERT INTO files VALUES (?1)", [path])
            .unwrap();
        function(connection, name, path, 0, 5, "public", branches, 0);
    }

    fn edge(connection: &Connection, kind: &str, source: &str, target: &str) {
        connection
            .execute(
                "INSERT INTO edges (kind, source, target) VALUES (?1, ?2, ?3)",
                [kind, source, target],
            )
            .unwrap();
    }

    fn quality_file(prod: bool, language: &str) -> QualityFile<'_> {
        QualityFile {
            prod,
            language,
            test_lines: None,
            area: Some(0),
        }
    }

    #[test]
    fn only_production_files_change_the_graph_and_its_complexity() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        add_file(&connection, "src/a.rs", "a", 1);
        add_file(&connection, "src/b.rs", "b", 1);
        edge(&connection, "calls", "a", "b");
        let areas = ["core".to_string()];
        let mut files = HashMap::from([
            ("src/a.rs".into(), quality_file(true, "Rust")),
            ("src/b.rs".into(), quality_file(true, "Rust")),
        ]);
        let baseline = analyze(dir.path(), None, &files, &areas).unwrap().quality;

        for (name, path, language) in [
            ("spike", "spikes/a.rs", "Rust"),
            ("tooling", "tools/a.rs", "Rust"),
            ("test", "tests/a.rs", "Rust"),
            ("docs", "docs/a.md", "Markdown"),
            ("outside", "outside.rs", "Rust"),
        ] {
            add_file(&connection, path, name, 100);
            edge(&connection, "calls", "b", name);
            edge(&connection, "uses", name, "a");
            if name != "outside" {
                files.insert(path.into(), quality_file(false, language));
            }
            let actual = analyze(dir.path(), None, &files, &areas).unwrap().quality;
            assert_eq!(actual.health, baseline.health, "{name}");
            assert_eq!(actual.area_matrix, baseline.area_matrix, "{name}");
        }
    }

    #[test]
    fn a_name_match_between_languages_does_not_add_a_cycle() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        add_file(&connection, "src/a.rs", "rust", 1);
        add_file(&connection, "src/b.ts", "typescript", 1);
        connection
            .execute("UPDATE nodes SET name = 'shared'", [])
            .unwrap();
        edge(&connection, "calls", "rust", "typescript");
        edge(&connection, "uses", "typescript", "rust");
        let files = HashMap::from([
            ("src/a.rs".into(), quality_file(true, "Rust")),
            ("src/b.ts".into(), quality_file(true, "TypeScript")),
        ]);
        let quality = analyze(dir.path(), None, &files, &["core".into()])
            .unwrap()
            .quality;
        assert_eq!(quality.health.acyclicity, 1.0);
        assert_eq!(quality.area_matrix.unwrap().counts, vec![vec![0]]);
    }

    #[test]
    fn rust_entry_points_and_function_values_are_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        let path = "src/lib.rs";
        let files = HashMap::from([(path.into(), quality_file(true, "Rust"))]);
        function(&connection, "unused", path, 0, 0, "private", 0, 0);
        function(&connection, "callback", path, 1, 1, "private", 0, 0);
        edge(&connection, "uses", "unused", "callback");
        for (line, annotation) in [
            "tauri::command",
            "wasm_bindgen",
            "wasm_bindgen::wasm_bindgen",
            "no_mangle",
            "export_name",
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("entry_{line}");
            function(
                &connection,
                &id,
                path,
                line as u32 + 2,
                line as u32 + 2,
                "private",
                0,
                0,
            );
            connection.execute(
                "INSERT INTO nodes (id, kind, name, file_path) VALUES (?1, 'annotation_usage', ?2, ?3)",
                [annotation, annotation, path],
            ).unwrap();
            edge(&connection, "annotates", annotation, &id);
            let quality = analyze(dir.path(), None, &files, &[]).unwrap().quality;
            assert_eq!(quality.dead_functions, 1, "{annotation}");
            assert_eq!(quality.dead[0].name, "unused", "{annotation}");
        }
    }

    #[test]
    fn unity_messages_and_attributed_entry_points_are_not_dead() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        let path = "Fixture.cs";
        let files = HashMap::from([(path.into(), quality_file(true, "C#"))]);
        for (id, signature) in [
            ("component", "public class Component : MonoBehaviour"),
            ("ordinary", "class Ordinary"),
        ] {
            connection.execute(
                "INSERT INTO nodes (id, kind, name, file_path, signature) VALUES (?1, 'class', ?1, ?2, ?3)",
                [id, path, signature],
            ).unwrap();
        }
        for (id, name, parent, line) in [
            ("awake", "Awake", "component", 4),
            ("validate", "OnValidate", "component", 5),
            ("audio", "OnAudioFilterRead", "component", 6),
            ("init", "Initialize", "component", 7),
            ("menu", "Menu", "component", 8),
            ("unused", "Unused", "component", 9),
            ("ordinary_awake", "Awake", "ordinary", 10),
            ("static_awake", "Awake", "component", 11),
        ] {
            function(&connection, id, path, line, line, "private", 0, 0);
            connection
                .execute(
                    "UPDATE nodes SET kind = 'method', name = ?1, parent_id = ?2 WHERE id = ?3",
                    [name, parent, id],
                )
                .unwrap();
        }
        connection
            .execute(
                "UPDATE nodes SET signature = 'static void Awake()' WHERE id = 'static_awake'",
                [],
            )
            .unwrap();
        for (name, target) in [
            ("RuntimeInitializeOnLoadMethod", "init"),
            ("MenuItem", "menu"),
        ] {
            connection.execute("INSERT INTO nodes (id, kind, name, file_path) VALUES (?1, 'annotation_usage', ?1, ?2)", [name, path]).unwrap();
            edge(&connection, "annotates", name, target);
        }
        let quality = analyze(dir.path(), None, &files, &[]).unwrap().quality;
        assert_eq!(quality.dead_functions, 3);
        assert_eq!(
            quality
                .dead
                .iter()
                .map(|row| row.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Unused", "Awake", "Awake"]
        );
    }

    const UNREAL_HEADER: &str =
        include_str!("../../tests/fixtures/unreal/Source/Fixture/FixtureActor.h");
    const UNREAL_SOURCE: &str =
        include_str!("../../tests/fixtures/unreal/Source/Fixture/FixtureActor.cpp");

    #[test]
    fn the_ufunction_macros_of_a_header_give_their_functions() {
        let found = reflected_functions(UNREAL_HEADER);
        let names: Vec<&str> = found.iter().map(|(_, name)| name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "OpenDoor",
                "OnDoorOpened",
                "ServerRing",
                "HandleHit",
                "GetDoorAngle",
                "HandleOverlap",
                "OnRep_Angle"
            ]
        );
        // The line of the declaration, counted from 0, as the index gives it.
        assert_eq!(found[0].0, 16);
        assert!(reflected_functions("// UFUNCTION()\nvoid A();\n").is_empty());
        assert!(reflected_functions("const char* T = \"UFUNCTION()\";\nvoid A();\n").is_empty());
        assert_eq!(
            reflected_functions(
                "UFUNCTION(meta = (ToolTip = \"a // b\"))\nvirtual\nint32 Count(int32 A) const;\n"
            ),
            vec![(1, "Count".to_string())]
        );
    }

    /// #83: the nodes and lines of the index of the Unreal fixture, from
    /// tokensave 7.16.0. The definitions in the `.cpp` file are public in the
    /// index, thus only the header declarations and `Helper` are candidates.
    #[test]
    fn unreal_reflected_functions_and_overrides_are_not_dead() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        let header = "Source/Fixture/FixtureActor.h";
        let source = "Source/Fixture/FixtureActor.cpp";
        let other = "Source/Fixture/Other.cpp";
        for (path, text) in [
            (header, UNREAL_HEADER),
            (source, UNREAL_SOURCE),
            (other, ""),
        ] {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        let files = HashMap::from([
            (header.into(), quality_file(true, "C Header")),
            (source.into(), quality_file(true, "C++")),
            (other.into(), quality_file(true, "C++")),
        ]);
        for (id, name, path, line, visibility, signature) in [
            (
                "begin_play",
                "BeginPlay",
                header,
                34,
                "pub_super",
                "virtual void BeginPlay() override",
            ),
            (
                "overlap",
                "HandleOverlap",
                header,
                38,
                "pub_super",
                "void HandleOverlap(AActor* Other)",
            ),
            (
                "rep",
                "OnRep_Angle",
                header,
                46,
                "private",
                "void OnRep_Angle()",
            ),
            ("unused", "Unused", header, 50, "private", "void Unused()"),
            (
                "rep_body",
                "OnRep_Angle",
                source,
                52,
                "private",
                "void AFixtureActor::OnRep_Angle()",
            ),
            (
                "event",
                "OnDoorOpened_Implementation",
                source,
                12,
                "private",
                "void AFixtureActor::OnDoorOpened_Implementation()",
            ),
            (
                "helper",
                "Helper",
                source,
                62,
                "private",
                "static int Helper()",
            ),
            (
                "free",
                "OnRep_Angle",
                other,
                1,
                "private",
                "static void OnRep_Angle()",
            ),
        ] {
            function(&connection, id, path, line, line, visibility, 0, 0);
            connection
                .execute(
                    "UPDATE nodes SET name = ?1, signature = ?2 WHERE id = ?3",
                    [name, signature, id],
                )
                .unwrap();
        }
        let quality = analyze(dir.path(), None, &files, &[]).unwrap().quality;
        let dead: Vec<(&str, &str)> = quality
            .dead
            .iter()
            .map(|row| (row.file.as_str(), row.name.as_str()))
            .collect();
        assert_eq!(
            dead,
            vec![
                (source, "Helper"),
                (header, "Unused"),
                (other, "OnRep_Angle")
            ]
        );
    }

    #[test]
    fn the_scope_of_a_cpp_definition_comes_from_its_signature() {
        let scope = |signature: &str, name: &str| {
            cpp_definition_scope(signature, name).map(|parts| parts.join("/"))
        };
        assert_eq!(
            scope("void AActor::Run()", "Run").as_deref(),
            Some("AActor")
        );
        assert_eq!(
            scope(
                "const Game::FItem& Game::FBag::Find(int32 Id) const",
                "Find"
            )
            .as_deref(),
            Some("Game/FBag")
        );
        assert_eq!(
            scope("T* FHeap<TArray<T>, 4>::Top ()", "Top").as_deref(),
            Some("FHeap")
        );
        // A free function, and a scope that is only in the parameters.
        assert_eq!(scope("static int Helper()", "Helper"), None);
        assert_eq!(scope("void Run(EMode Mode = EMode::Walk)", "Run"), None);
    }

    /// #110: the index gives the calls to the definition in the `.cpp` file,
    /// which is public there. The declaration in the header has no call.
    #[test]
    fn a_cpp_declaration_and_its_definition_are_one_function() {
        const HEADER: &str = "Source/Game/Actor.h";
        const SOURCE: &str = "Source/Game/Actor.cpp";
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        let files = HashMap::from([
            (HEADER.into(), quality_file(true, "C Header")),
            (SOURCE.into(), quality_file(true, "C++")),
        ]);
        let set = |id: &str, kind: &str, name: &str, parent: &str, signature: &str| {
            connection
                .execute(
                    "UPDATE nodes SET kind = ?1, name = ?2, parent_id = NULLIF(?3, ''), \
                     signature = ?4 WHERE id = ?5",
                    [kind, name, parent, signature, id],
                )
                .unwrap();
        };
        let mut line = 0;
        let mut node = |id: &str, file: &str, visibility: &str| {
            line += 10;
            function(&connection, id, file, line, line, visibility, 0, 0);
        };
        for (id, kind, parent) in [
            ("Game", "namespace", ""),
            ("FA", "class", "Game"),
            ("FB", "class", "Game"),
            ("FInner", "struct", "FA"),
        ] {
            node(id, HEADER, "public");
            set(id, kind, id, parent, "");
        }
        // The declaration: id, name, class. The definition: id, signature.
        for (declaration, name, class, definition, signature) in [
            ("called", "Run", "FA", "called_body", "void Game::FA::Run()"),
            ("same_name", "Run", "FB", "same_name_body", "void FB::Run()"),
            ("unused", "Unused", "FA", "unused_body", "void FA::Unused()"),
            (
                "inner",
                "Go",
                "FInner",
                "inner_body",
                "void FA::FInner::Go()",
            ),
            ("maybe", "Maybe", "FA", "maybe_body", "void FA::Maybe()"),
            (
                "add_int",
                "Add",
                "FA",
                "add_int_body",
                "void FA::Add(int A)",
            ),
            (
                "add_text",
                "Add",
                "FA",
                "add_text_body",
                "void FA::Add(FText A)",
            ),
            (
                "old_int",
                "Old",
                "FB",
                "old_int_body",
                "void FB::Old(int A)",
            ),
            (
                "old_text",
                "Old",
                "FB",
                "old_text_body",
                "void FB::Old(FText A)",
            ),
        ] {
            node(declaration, HEADER, "private");
            set(declaration, "method", name, class, "void Declaration()");
            node(definition, SOURCE, "public");
            // tokensave 7.16.0 gives no name to a definition with two qualifiers.
            let name = if signature.matches("::").count() > 1 {
                ANONYMOUS
            } else {
                name
            };
            set(definition, "function", name, "", signature);
        }
        // Neither of these can be dead for certain.
        node("destructor", HEADER, "private");
        set("destructor", "method", "~FA", "FA", "~FA()");
        node("operator", HEADER, "private");
        set(
            "operator",
            "method",
            ANONYMOUS,
            "FA",
            "bool operator<(const FA& O) const",
        );
        // A body in the class has no separate definition.
        node("inline", HEADER, "private");
        set("inline", "method", "Inline", "FA", "void Inline()");

        // Prototypes and definitions of free functions in one file.
        for (id, name, signature) in [
            ("free", "Free", "static void Free(int A = 1)"),
            ("free_body", "Free", "static void Free(int A)"),
            ("lost", "Lost", "static void Lost()"),
            ("lost_body", "Lost", "static void Lost()"),
            // A member with the same name does not keep a free function.
            ("go", "Go", "static void Go()"),
        ] {
            node(id, SOURCE, "private");
            set(id, "function", name, "", signature);
        }

        node("caller", SOURCE, "public");
        for target in ["called_body", "inner_body", "add_int_body", "free_body"] {
            edge(&connection, "calls", "caller", target);
        }
        connection
            .execute(
                "INSERT INTO ambiguous_calls VALUES ('caller', 'x', ?1, 3, '[\"maybe_body\"]')",
                [SOURCE],
            )
            .unwrap();

        let line_of = |id: &str| -> u32 {
            connection
                .query_row(
                    "SELECT start_line + 1 FROM nodes WHERE id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .unwrap()
        };
        let quality = analyze(dir.path(), None, &files, &[]).unwrap().quality;
        let dead: Vec<(&str, &str, u32)> = quality
            .dead
            .iter()
            .map(|row| (row.file.as_str(), row.name.as_str(), row.line))
            .collect();
        assert_eq!(
            dead,
            vec![
                (SOURCE, "Run", line_of("same_name_body")),
                (SOURCE, "Unused", line_of("unused_body")),
                (SOURCE, "Old", line_of("old_int_body")),
                (SOURCE, "Old", line_of("old_text_body")),
                (SOURCE, "Lost", line_of("lost_body")),
                (SOURCE, "Go", line_of("go")),
                (HEADER, "Inline", line_of("inline")),
            ]
        );
        assert_eq!(quality.dead_functions, 7);
    }

    #[test]
    fn the_text_of_a_header_gives_the_functions_that_it_declares() {
        let mut found: Vec<String> = header_functions(
            r#"
#ifndef UTIL_H
#define UTIL_H
#define SQUARE(a) \
    mul(a, a)
#ifdef __cplusplus
extern "C" {
#endif
int util_add(int a, int b); // not_this(int)
MY_API(char *) util_name(void);
static inline int twice(int a) { return helper(a); }
#ifdef __cplusplus
}
#endif
extern "C" int one(int a);
namespace Tools { FThing* Make(int Size = Count(3)); }
class FHeap { int Num() const; };
int Value = Compute(1);
"#,
        )
        .into_iter()
        .collect();
        found.sort();
        assert_eq!(found, vec!["Make", "one", "twice", "util_add", "util_name"]);
    }

    /// The index has no node for a prototype in `extern "C"`: the text of the
    /// header must keep the call. A private name in the target does not.
    #[test]
    fn a_call_through_an_extern_c_header_stays() {
        const MAIN: &str = "app/main.c";
        const HEADER: &str = "lib/util.h";
        const SOURCE: &str = "lib/util.c";
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        for (path, text) in [
            (MAIN, "#include \"../lib/util.h\"\n"),
            (
                HEADER,
                "extern \"C\" {\nint util_add(int a);\nint hidden(int a);\n}\n",
            ),
            (SOURCE, "#include \"util.h\"\n"),
        ] {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
            connection
                .execute("INSERT INTO files VALUES (?1)", [path])
                .unwrap();
        }
        for (id, kind, name, path, line, signature) in [
            ("main", "function", "main", MAIN, 1, "int main(void)"),
            ("inc", "include", "../lib/util.h", MAIN, 0, ""),
            (
                "add",
                "function",
                "util_add",
                SOURCE,
                2,
                "int util_add(int a)",
            ),
            (
                "hidden",
                "function",
                "hidden",
                SOURCE,
                5,
                "static int hidden(int a)",
            ),
            ("other", "function", "other", SOURCE, 8, "int other(int a)"),
        ] {
            function(&connection, id, path, line, line, "public", 0, 0);
            connection
                .execute(
                    "UPDATE nodes SET kind = ?1, name = ?2, signature = ?3 WHERE id = ?4",
                    [kind, name, signature, id],
                )
                .unwrap();
        }
        for target in ["add", "hidden", "other"] {
            edge(&connection, "calls", "main", target);
        }
        let mut files: HashMap<String, QualityFile> = [MAIN, SOURCE]
            .iter()
            .map(|path| ((*path).to_string(), quality_file(true, "C")))
            .collect();
        files.get_mut(SOURCE).unwrap().area = Some(1);
        let areas = ["app".to_string(), "lib".to_string()];
        let quality = analyze(dir.path(), None, &files, &areas).unwrap().quality;
        assert_eq!(quality.area_matrix.unwrap().counts[0][1], 1);
    }

    #[test]
    fn an_include_path_starts_at_the_folder_of_its_file() {
        assert_eq!(relative_to("a/b/c.cpp", "d.h"), "a/b/d.h");
        assert_eq!(relative_to("a/b/c.cpp", "../x/./d.h"), "a/x/d.h");
        assert_eq!(relative_to("c.cpp", "d.h"), "d.h");
    }

    /// #111: a call counts only when the source file can see a declaration
    /// of its target.
    #[test]
    fn a_cpp_call_needs_an_include_of_its_target() {
        const MAP: &str = "Source/Map/Private/Map.cpp";
        const MAP_H: &str = "Source/Map/Public/Map.h";
        const ROAD: &str = "Source/Road/Private/RoadDesign.cpp";
        const ROAD_H: &str = "Source/Road/Public/Road.h";
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        let paths = [MAP, MAP_H, ROAD, ROAD_H];
        for path in paths {
            connection
                .execute("INSERT INTO files VALUES (?1)", [path])
                .unwrap();
        }
        let mut line = 0;
        let mut node = |id: &str, kind: &str, name: &str, path: &str, parent: &str, text: &str| {
            line += 1;
            function(&connection, id, path, line, line, "public", 0, 0);
            connection
                .execute(
                    "UPDATE nodes SET kind = ?1, name = ?2, parent_id = NULLIF(?3, ''), \
                     signature = ?4 WHERE id = ?5",
                    [kind, name, parent, text, id],
                )
                .unwrap();
        };
        node("caller", "function", "Make", MAP, "", "void Make()");
        // `Draw` is in a file with a different name from its header.
        node("FRoad", "class", "FRoad", ROAD_H, "", "");
        node("draw", "method", "Draw", ROAD_H, "FRoad", "void Draw()");
        node(
            "draw_body",
            "function",
            "Draw",
            ROAD,
            "",
            "void FRoad::Draw()",
        );
        // `Num` is only in the source file. The call is for the engine.
        node("FHeap", "class", "FHeap", ROAD, "", "");
        node("num", "method", "Num", ROAD, "FHeap", "int32 Num() const");
        // A class that Map.h declares has the same function name.
        node("FMap", "class", "FMap", MAP_H, "", "");
        node(
            "map_num",
            "method",
            "Num",
            MAP_H,
            "FMap",
            "int32 Num() const",
        );
        edge(&connection, "calls", "caller", "draw_body");
        edge(&connection, "calls", "caller", "num");

        let measure = |language: &str| {
            let mut files: HashMap<String, QualityFile> = paths
                .iter()
                .map(|path| ((*path).to_string(), quality_file(true, language)))
                .collect();
            for path in [ROAD, ROAD_H] {
                files.get_mut(path).unwrap().area = Some(1);
            }
            let areas = ["map".to_string(), "road".to_string()];
            let quality = analyze(dir.path(), None, &files, &areas).unwrap().quality;
            quality.area_matrix.unwrap().counts[0][1]
        };
        assert_eq!(measure("C++"), 2, "an index with no include has no filter");

        let mut include = |id: &str, path: &str, name: &str| {
            node(id, "include", name, path, "", "");
        };
        include("engine", MAP, "CoreMinimal.h");
        assert_eq!(measure("C++"), 0, "Map.cpp does not include the road");
        include("own", MAP, "Map.h");
        include("indirect", MAP_H, "../../Road/Public/Road.h");
        assert_eq!(measure("C++"), 1, "an indirect include shows Draw, not Num");
        connection
            .execute("DELETE FROM nodes WHERE id IN ('own', 'indirect')", [])
            .unwrap();
        node("direct", "include", "Public/Road.h", MAP, "", "");
        assert_eq!(
            measure("C++"),
            1,
            "a direct include, from an include folder"
        );
    }

    #[test]
    #[ignore = "Requires LMBRAIN_UNREAL_FIXTURE_INDEX pointing to a tokensave-indexed fixture"]
    fn unreal_real_index_when_available() {
        let root = PathBuf::from(
            std::env::var_os("LMBRAIN_UNREAL_FIXTURE_INDEX")
                .expect("set LMBRAIN_UNREAL_FIXTURE_INDEX to the indexed fixture directory"),
        );
        let files = HashMap::from([
            (
                "Source/Fixture/FixtureActor.h".into(),
                quality_file(true, "C Header"),
            ),
            (
                "Source/Fixture/FixtureActor.cpp".into(),
                quality_file(true, "C++"),
            ),
        ]);
        let quality = analyze(&root, None, &files, &[]).unwrap().quality;
        let dead: Vec<_> = quality
            .dead
            .iter()
            .map(|row| (row.file.as_str(), row.name.as_str()))
            .collect();
        // The body of `Unused` is before `Helper` in the source file (#110).
        assert_eq!(
            dead,
            vec![
                ("Source/Fixture/FixtureActor.cpp", "Unused"),
                ("Source/Fixture/FixtureActor.cpp", "Helper")
            ]
        );
    }

    #[test]
    #[ignore = "Requires LMBRAIN_UNITY_FIXTURE_INDEX pointing to a tokensave-indexed fixture"]
    fn unity_real_index_when_available() {
        let root = std::env::var_os("LMBRAIN_UNITY_FIXTURE_INDEX")
            .expect("set LMBRAIN_UNITY_FIXTURE_INDEX to the indexed fixture directory");
        let root = PathBuf::from(root);
        let files = HashMap::from([("Fixture.cs".into(), quality_file(true, "C#"))]);
        let quality = analyze(&root, None, &files, &[]).unwrap().quality;
        let names: Vec<_> = quality.dead.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, vec!["Callback", "Setup", "Unused", "Awake"]);
    }

    #[test]
    #[ignore = "Requires LMBRAIN_RUST_DEAD_FIXTURE_INDEX pointing to a tokensave-indexed fixture"]
    fn rust_dead_real_index_when_available() {
        let root = PathBuf::from(
            std::env::var_os("LMBRAIN_RUST_DEAD_FIXTURE_INDEX")
                .expect("set LMBRAIN_RUST_DEAD_FIXTURE_INDEX to the indexed fixture directory"),
        );
        let files = ["src/main.rs", "src/consumer.rs", "src/pressure.rs"]
            .into_iter()
            .map(|path| (path.into(), quality_file(true, "Rust")))
            .collect();
        let quality = analyze(&root, None, &files, &[]).unwrap().quality;
        let names: Vec<_> = quality.dead.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["qualified_target", "imported_target", "unused_target"]
        );
    }

    #[test]
    fn serde_references_keep_functions_in_use_in_the_same_package() {
        let dir = tempfile::tempdir().unwrap();
        let connection = index(dir.path());
        let models = "first/src/model.rs";
        let helpers = "first/src/helpers.rs";
        let other = "second/src/lib.rs";
        for package in ["first", "second"] {
            std::fs::create_dir_all(dir.path().join(package).join("src")).unwrap();
            std::fs::write(
                dir.path().join(package).join("Cargo.toml"),
                format!("[package]\nname = \"{package}\"\nversion = \"0.1.0\"\n"),
            )
            .unwrap();
        }
        let files = HashMap::from([
            (models.into(), quality_file(true, "Rust")),
            (helpers.into(), quality_file(true, "Rust")),
            (other.into(), quality_file(true, "Rust")),
        ]);
        function(&connection, "same_name", other, 0, 0, "private", 0, 0);
        connection
            .execute(
                "UPDATE nodes SET name = 'convert' WHERE id = 'same_name'",
                [],
            )
            .unwrap();
        function(&connection, "convert", helpers, 0, 0, "private", 0, 0);
        function(&connection, "renamed", helpers, 1, 1, "private", 0, 0);
        for key in [
            "default",
            "with",
            "serialize_with",
            "deserialize_with",
            "skip_serializing_if",
        ] {
            std::fs::write(
                dir.path().join(models),
                format!(
                    r##"struct Data {{
                    #[serde(rename = "renamed",
                            {key} = "crate::helpers::convert")]
                    field: u32,
                }}"##
                ),
            )
            .unwrap();
            let quality = analyze(dir.path(), None, &files, &[]).unwrap().quality;
            assert_eq!(quality.dead_functions, 2, "{key}");
            assert_eq!(quality.dead[0].name, "renamed", "{key}");
            assert_eq!(quality.dead[1].file, other, "{key}");
            assert_eq!(quality.health.redundancy, 0.333, "{key}");
        }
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
                    language: "Rust",
                    test_lines: Some(test_lines),
                    area: Some(0),
                },
            ),
            (
                "src/b.rs",
                QualityFile {
                    prod: true,
                    language: "Rust",
                    test_lines: None,
                    area: Some(1),
                },
            ),
            (
                "tests/t.rs",
                QualityFile {
                    prod: false,
                    language: "Rust",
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
        assert_eq!(quality.health.redundancy, 0.75);
        assert_eq!(quality.health.acyclicity, 1.0);
        assert!((0.0..=1.0).contains(&quality.health.score));
        let matrix = quality.area_matrix.as_ref().unwrap();
        assert_eq!(matrix.counts, vec![vec![0, 2], vec![0, 0]]);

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
