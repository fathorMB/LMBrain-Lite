use std::process::Command;
use std::time::{Duration, SystemTime};

use super::*;
use crate::code_index::{index_db_path, run_snapshot_sync, sync_for_snapshot};
use crate::lite::{
    log_append, milestone_create, milestone_set_status, task_set, MilestoneCreate, TaskState,
    KIT_DIR, MILESTONES_DIR, PROJECT_PATH,
};

const RUST_FILE: &str = "// a comment\npub fn a() -> u32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn t() {\n        assert_eq!(a(), 1);\n    }\n}\n";
const PYTHON_TEST: &str = "def test_a():\n    assert True\n\n\ndef test_b():\n    assert True\n";
const AREAS: &str = r#"{
  "areas": [
    {"id": "engine", "name": "Engine", "description": "The core.", "patterns": ["engine/**"]},
    {"id": "tools", "name": "Tools", "patterns": ["pkg/**"]}
  ]
}"#;

fn put(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join(MILESTONES_DIR)).unwrap();
    put(root, &format!("{KIT_DIR}/VERSION"), "1.0.0\n");
    put(root, &format!("{KIT_DIR}/AGENT.md"), "# Agent\n");
    put(
        root,
        PROJECT_PATH,
        "---\ntitle: Demo project\n---\n# Demo\n",
    );
    put(root, "engine/src/a.rs", RUST_FILE);
    put(root, "pkg/tests/test_a.py", PYTHON_TEST);
    put(
        root,
        "app/src/main.ts",
        "export const a = 1;\nexport const b = 2;\n",
    );
    put(root, "docs/guide.md", "# Guide\n\nText.\n");
    put(root, "scripts/build.sh", "#!/bin/sh\necho build\n");
    put(
        root,
        "package.json",
        r#"{"dependencies": {"react": "^19.0.0"}, "devDependencies": {"vite": "^7.0.0"}}"#,
    );
    dir
}

fn milestone(root: &Path, title: &str) -> String {
    milestone_create(
        root,
        MilestoneCreate {
            title: title.into(),
            outcome: "Something useful".into(),
            priority: None,
            tasks: vec!["One task".into()],
            by: "lead".into(),
        },
    )
    .unwrap()
    .id
}

fn activate(root: &Path, id: &str) {
    milestone_set_status(root, id, "approved", "operator", None).unwrap();
    milestone_set_status(root, id, "active", "lead", None).unwrap();
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

pub(super) fn index_fixture(path: &Path) -> rusqlite::Connection {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = rusqlite::Connection::open(path).unwrap();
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

fn index_with_function(path: &Path, name: &str) {
    let connection = index_fixture(path);
    connection
        .execute("INSERT INTO files VALUES ('engine/src/a.rs')", [])
        .unwrap();
    connection
        .execute(
            "INSERT INTO nodes (id, name, kind, file_path, start_line, end_line, visibility) \
         VALUES (?1, ?1, 'function', 'engine/src/a.rs', 1, 3, 'public')",
            [name],
        )
        .unwrap();
}

fn set_modified(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(time))
        .unwrap();
}

fn fake_sync(root: &Path, result: i32) -> Command {
    let path = if cfg!(windows) {
        let copy = if result == 0 {
            r"copy /Y .tokensave\ready.db .tokensave\tokensave.db >nul"
        } else {
            ""
        };
        put(root, ".tokensave/fake-sync.cmd", &format!("@echo off\r\nif not \"%1\"==\"sync\" exit /b 10\r\nif not \"%TOKENSAVE_UPDATE_CHECK%\"==\"off\" exit /b 11\r\n{copy}\r\nexit /b {result}\r\n"));
        root.join(".tokensave/fake-sync.cmd")
    } else {
        let copy = if result == 0 {
            "cp .tokensave/ready.db .tokensave/tokensave.db || exit 12"
        } else {
            ""
        };
        put(root, ".tokensave/fake-sync", &format!("#!/bin/sh\n[ \"$1\" = sync ] || exit 10\n[ \"$TOKENSAVE_UPDATE_CHECK\" = off ] || exit 11\n{copy}\nexit {result}\n"));
        root.join(".tokensave/fake-sync")
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    Command::new(path)
}

#[test]
fn the_bundled_kit_has_the_empty_area_map() {
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kit")
        .join(AREAS_PATH);
    let text = fs::read_to_string(bundled).unwrap().replace("\r\n", "\n");
    assert_eq!(text, CodeAreasConfig::empty_text());
}

#[test]
fn production_override_counts_game_scripts_and_respects_exclusions() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "game/scripts/player.gd",
        "extends Node\nvar health = 100\n",
    );
    put(root, "game/scripts/generated/ignored.gd", "extends Node\n");
    put(
        root,
        AREAS_PATH,
        r#"{
      "areas": [{"id":"game","name":"Game","patterns":["game/**"]}],
      "categories": {"prod":["game/scripts/**"], "tooling":["game/**"]},
      "exclude":["game/scripts/generated/**"]
    }"#,
    );

    code_snapshot(root, None, "lead").unwrap();
    let snapshot = read_code_snapshot(root, None).unwrap().unwrap();
    let game = snapshot
        .areas
        .iter()
        .find(|area| area.id == "game")
        .unwrap();
    assert_eq!((game.files, game.code), (1, 2));
    assert!(snapshot
        .files
        .iter()
        .any(|file| file.path == "game/scripts/player.gd" && file.category == "prod"));
    assert!(!snapshot
        .files
        .iter()
        .any(|file| file.path.contains("generated/ignored")));
    assert_eq!(snapshot.totals.tooling_code, 1);
    assert!(snapshot
        .languages
        .iter()
        .any(|row| row.category == "tooling" && row.files == 1 && row.code == 1));
}

/// #112: reference data in a test folder is not test code.
#[test]
fn a_data_file_adds_no_code_to_a_snapshot() {
    let dir = workspace();
    let root = dir.path();
    code_snapshot(root, None, "lead").unwrap();
    let before = read_code_snapshot(root, None).unwrap().unwrap().totals;
    put(
        root,
        "engine/Tests/city.json",
        "{\n  \"a\": 1,\n\n  \"b\": 2\n}\n",
    );
    code_snapshot(root, None, "lead").unwrap();
    let after = read_code_snapshot(root, None).unwrap().unwrap();
    assert_eq!(
        after.totals,
        CodeTotals {
            data_lines: before.data_lines.map(|lines| lines + 4),
            ..before
        }
    );
    assert!(after
        .languages
        .iter()
        .any(|row| row.language == "JSON" && row.category == "data" && row.files == 2));

    // A snapshot from before 1.4.1 has no data total.
    let old: CodeTotals = serde_json::from_str(r#"{"prod_code":5}"#).unwrap();
    assert_eq!(old.data_lines, None);
}

#[test]
fn an_unreal_snapshot_says_that_it_does_not_read_blueprint_assets() {
    let dir = workspace();
    let root = dir.path();
    assert!(code_snapshot(root, None, "lead")
        .unwrap()
        .not_analyzed
        .is_none());
    put(root, "Game.uproject", "{}\n");
    put(root, "Content/Maps/Test.umap", "binary");
    put(root, "Content/Door.uasset", "binary");
    let outcome = code_snapshot(root, None, "lead").unwrap();
    let notes = outcome.not_analyzed.expect("an Unreal project has a note");
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].contains("Blueprint logic in 2 .uasset and .umap files"),
        "{}",
        notes[0]
    );
    let snapshot = read_code_snapshot(root, None).unwrap().unwrap();
    assert_eq!(snapshot.not_analyzed, Some(notes));
    assert_eq!(
        not_analyzed(&["Game.uproject".to_string()]).unwrap()[0],
        "Blueprint assets: the analysis does not read the Blueprint logic in 0 .uasset and .umap files. The dead functions do not include UFUNCTION functions, because Blueprints can call them."
    );
}

#[test]
fn a_snapshot_counts_lines_tests_areas_and_dependencies() {
    let dir = workspace();
    let root = dir.path();
    put(root, AREAS_PATH, AREAS);

    let outcome = code_snapshot(root, None, "lead").unwrap();
    assert_eq!(outcome.paths, vec![CURRENT_SNAPSHOT_PATH.to_string()]);
    assert_eq!(outcome.unmapped, vec!["app/src/main.ts".to_string()]);
    assert_eq!(outcome.unmapped_count, 1);
    assert!(outcome.quality_missing.is_some());

    let snapshot = read_code_snapshot(root, None).unwrap().unwrap();
    assert_eq!(snapshot.detail, DETAIL_FULL);
    assert_eq!(snapshot.schema_version, SCHEMA_VERSION);
    assert!(snapshot.quality.is_none());
    assert!(snapshot.git.is_none() && snapshot.commit.is_none());
    let totals = &snapshot.totals;
    assert_eq!(totals.prod_code, 3 + 2);
    assert_eq!(totals.test_code, 8 + 4);
    assert_eq!(totals.tests, 1 + 2);
    assert_eq!(totals.source_files, 3);
    assert_eq!(totals.comment_lines, 1);
    assert_eq!(totals.tooling_code, 1);
    assert_eq!(totals.docs_lines, 2);
    assert_eq!(totals.data_lines, Some(1), "package.json");
    assert!(snapshot
        .files
        .iter()
        .all(|file| file.path != "package.json"));

    let ids: Vec<&str> = snapshot.areas.iter().map(|area| area.id.as_str()).collect();
    assert_eq!(ids, vec!["engine", "tools", UNMAPPED_AREA]);
    let engine = &snapshot.areas[0];
    assert_eq!(
        (engine.files, engine.code, engine.test_code, engine.tests),
        (1, 3, 8, 1)
    );
    assert_eq!(snapshot.areas[1].test_code, 4);

    let rust_test = snapshot
        .languages
        .iter()
        .find(|row| row.language == "Rust" && row.category == "test")
        .unwrap();
    assert_eq!((rust_test.files, rust_test.code), (0, 8));

    let npm = snapshot
        .dependencies
        .iter()
        .find(|entry| entry.ecosystem == "npm")
        .unwrap();
    assert_eq!(
        (npm.manifests, npm.direct, npm.dev, npm.total),
        (1, 1, 1, None)
    );

    // The kit files are not source code.
    assert!(snapshot
        .files
        .iter()
        .all(|file| !file.path.starts_with(".lmbrain-lite/")));
    let log = fs::read_to_string(root.join(".lmbrain-lite/LOG.md")).unwrap();
    assert!(
        log.contains("| code-snapshot | Code snapshot: 5 production lines"),
        "{log}"
    );
}

#[test]
fn a_milestone_snapshot_is_also_the_current_one() {
    let dir = workspace();
    let root = dir.path();
    let id = milestone(root, "First");

    assert!(matches!(
        code_snapshot(root, Some("M-99"), "lead"),
        Err(LiteError::NotFound(_))
    ));
    assert!(matches!(
        code_snapshot(root, Some("nope"), "lead"),
        Err(LiteError::Invalid(_))
    ));

    let outcome = code_snapshot(root, Some(&id), "lead").unwrap();
    assert_eq!(outcome.paths.len(), 2);
    let kept = read_code_snapshot(root, Some(&id)).unwrap().unwrap();
    let current = read_code_snapshot(root, None).unwrap().unwrap();
    assert_eq!(kept, current);
    assert_eq!(kept.milestone.as_deref(), Some(id.as_str()));
    assert_eq!(kept.milestones.tasks_total, 1);

    let history = read_code_history(root);
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].totals, kept.totals);
    assert_eq!(history[0].areas_hash, kept.areas_hash);
}

#[test]
fn a_milestone_syncs_before_the_snapshot_reads_the_index() {
    let dir = workspace();
    let root = dir.path();
    let id = milestone(root, "First");
    index_with_function(&index_db_path(root), "before_sync");
    index_with_function(&root.join(".tokensave/ready.db"), "after_sync");

    let outcome = code_snapshot_with_sync(root, Some(&id), "lead", |root| {
        run_snapshot_sync(root, fake_sync(root, 0), Duration::from_secs(5))
    })
    .unwrap();
    let snapshot = read_code_snapshot(root, Some(&id)).unwrap().unwrap();
    assert_eq!(outcome.quality_stale, None);
    assert_eq!(
        snapshot.quality.unwrap().top_functions[0].name,
        "after_sync"
    );
}

#[test]
fn a_milestone_keeps_its_snapshot_when_tokensave_is_missing_or_fails() {
    let dir = workspace();
    let root = dir.path();
    let id = milestone(root, "First");
    let outcome = code_snapshot_with_sync(root, Some(&id), "lead", |root| {
        sync_for_snapshot(root, None)
    })
    .unwrap();
    assert_eq!(
        outcome.quality_stale.as_deref(),
        Some("The sidecar could not find tokensave.")
    );
    let snapshot = read_code_snapshot(root, Some(&id)).unwrap().unwrap();
    assert!(snapshot.quality_missing.is_some());
    assert_eq!(snapshot.quality_stale, outcome.quality_stale);

    index_with_function(&index_db_path(root), "available");
    set_modified(
        &index_db_path(root),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
    );
    let outcome = code_snapshot_with_sync(root, Some(&id), "lead", |root| {
        run_snapshot_sync(root, fake_sync(root, 7), Duration::from_secs(5))
    })
    .unwrap();
    let snapshot = read_code_snapshot(root, Some(&id)).unwrap().unwrap();
    let reason = outcome.quality_stale.as_deref().unwrap();
    assert!(reason.contains("tokensave sync failed"), "{reason}");
    assert!(
        reason.contains("The tokensave index is older than the working tree."),
        "{reason}"
    );
    assert_eq!(snapshot.quality_stale, outcome.quality_stale);
    assert_eq!(snapshot.quality.unwrap().top_functions[0].name, "available");
}

#[test]
fn the_snapshot_compares_the_branch_database_time_with_the_tree_time() {
    let dir = workspace();
    let root = dir.path();
    git(root, &["init", "-b", "feature"]);
    git(root, &["add", "engine"]);
    git(root, &["commit", "-m", "Add a function"]);
    let branch_db = root.join(".tokensave/feature.db");
    put(
        root,
        ".tokensave/branch-meta.json",
        r#"{"branches":{"feature":{"db_file":"feature.db"}}}"#,
    );
    index_with_function(&branch_db, "branch");
    index_with_function(&index_db_path(root), "default");
    put(root, "engine/src/a.rs", "pub fn changed() {}");

    let db_time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let tree_time = SystemTime::now() + Duration::from_secs(60);
    let fresh_time = tree_time + Duration::from_secs(60);
    set_modified(&branch_db, db_time);
    set_modified(&index_db_path(root), fresh_time);
    set_modified(&root.join("engine/src/a.rs"), tree_time);

    let read = || {
        code_snapshot_with_sync(root, None, "lead", |_| {
            panic!("A current snapshot must not sync")
        })
        .unwrap();
        read_code_snapshot(root, None).unwrap().unwrap()
    };
    let snapshot = read();
    assert_eq!(snapshot.quality.unwrap().top_functions[0].name, "branch");
    assert_eq!(
        snapshot.db_modified,
        Some(chrono::DateTime::<Local>::from(db_time).to_rfc3339())
    );
    assert_eq!(
        snapshot.tree_modified,
        crate::code_index::file_modified(&root.join("engine/src/a.rs"))
            .map(|time| time.to_rfc3339())
    );
    assert_eq!(
        snapshot.quality_stale.as_deref(),
        Some("The tokensave index is older than the working tree.")
    );

    set_modified(&branch_db, fresh_time);
    assert!(read().quality_stale.is_none());
}

#[test]
fn the_history_comes_from_the_commit_lines_of_the_log() {
    let dir = workspace();
    let root = dir.path();
    put(root, AREAS_PATH, AREAS);
    let first = milestone(root, "First");
    let second = milestone(root, "Second");
    let third = milestone(root, "Third");

    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "one"]);
    let one = git(root, &["rev-parse", "--short", "HEAD"]);
    put(root, "engine/src/b.rs", "pub fn b() {}\npub fn c() {}\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "an unrelated subject"]);
    let two = git(root, &["rev-parse", "HEAD"]);

    log_append(
        root,
        "lead",
        Some(&first),
        "commit",
        &format!("Made commit {one} on main for {first}."),
    )
    .unwrap();
    log_append(
        root,
        "lead",
        Some(&format!("{second}/T-01")),
        "commit",
        &format!("Made commit {two} on main."),
    )
    .unwrap();
    log_append(
        root,
        "lead",
        Some(&third),
        "commit",
        "Made commit 0123456789abcdef on main.",
    )
    .unwrap();
    log_append(
        root,
        "lead",
        Some(&first),
        "note",
        &format!("Looked at {two}."),
    )
    .unwrap();

    let outcome = code_history_rebuild(root, "lead").unwrap();
    assert_eq!(outcome.rebuilt, vec![first.clone(), second.clone()]);
    assert_eq!(outcome.skipped.len(), 1);
    assert_eq!(outcome.skipped[0].milestone, third);

    let old = read_code_snapshot(root, Some(&first)).unwrap().unwrap();
    let new = read_code_snapshot(root, Some(&second)).unwrap().unwrap();
    assert_eq!(old.detail, DETAIL_LINES);
    // `package.json` is a data file (#112).
    assert_eq!(old.totals.prod_code, 5);
    assert_eq!(new.totals.prod_code, 7);
    assert_eq!(old.totals.data_lines, Some(1));
    assert_eq!(new.commit.as_deref(), Some(two.as_str()));
    assert!(old.git.is_none() && old.dependencies.is_empty());
    assert_eq!(old.totals.tests, 3);

    // A full snapshot stays. A new area map changes only its areas.
    code_snapshot(root, Some(&third), "lead").unwrap();
    let full = read_code_snapshot(root, Some(&third)).unwrap().unwrap();
    assert!(full.git.as_ref().is_some_and(|git| git.commits == 2));
    assert_eq!(full.unmapped_count, 1);
    put(
        root,
        AREAS_PATH,
        &AREAS.replace(
            r#""patterns": ["pkg/**"]"#,
            r#""patterns": ["pkg/**", "app/**"]"#,
        ),
    );
    let codes: Vec<String> = codebase_diagnostics(root)
        .into_iter()
        .map(|entry| entry.code)
        .collect();
    assert!(
        codes.contains(&"code-history-stale".to_string()),
        "{codes:?}"
    );

    let outcome = code_history_rebuild(root, "lead").unwrap();
    // A snapshot with lines only is counted again from its commit.
    assert_eq!(outcome.rebuilt, vec![first.clone(), second]);
    assert_eq!(outcome.remapped, vec![third.clone(), "current".to_string()]);
    assert_eq!(
        read_code_snapshot(root, Some(&first))
            .unwrap()
            .unwrap()
            .unmapped_count,
        0
    );
    let remapped = read_code_snapshot(root, Some(&third)).unwrap().unwrap();
    assert_eq!(remapped.detail, DETAIL_FULL);
    assert_eq!(remapped.unmapped_count, 0);
    assert_eq!(remapped.totals, full.totals);
    assert_eq!(remapped.created, full.created);
    assert!(remapped.git.is_some());
    let codes: Vec<String> = codebase_diagnostics(root)
        .into_iter()
        .map(|entry| entry.code)
        .collect();
    assert!(
        !codes.contains(&"code-history-stale".to_string()),
        "{codes:?}"
    );
}

#[test]
fn a_custom_metric_goes_to_the_current_snapshot() {
    let dir = workspace();
    let root = dir.path();
    let id = milestone(root, "First");
    activate(root, &id);
    code_snapshot(root, Some(&id), "lead").unwrap();

    assert!(matches!(
        code_metric_set(root, "Bad Key", "x", Some(1.0), None, "lead"),
        Err(LiteError::Invalid(_))
    ));
    assert!(matches!(
        code_metric_set(root, "gone", "", None, None, "lead"),
        Err(LiteError::NotFound(_))
    ));

    code_metric_set(
        root,
        "perf.open_ms",
        "Time to open a document",
        Some(120.5),
        Some("ms"),
        "lead",
    )
    .unwrap();
    let metrics = code_metric_set(
        root,
        "perf.open_ms",
        "Time to open a document",
        Some(98.0),
        Some("ms"),
        "lead",
    )
    .unwrap();
    assert_eq!(metrics.len(), 1);
    assert_eq!(metrics[0].value, 98.0);
    assert_eq!(
        read_code_snapshot(root, None).unwrap().unwrap().metrics,
        metrics
    );
    assert_eq!(
        read_code_snapshot(root, Some(&id))
            .unwrap()
            .unwrap()
            .metrics,
        metrics
    );

    // A new snapshot keeps the metrics.
    code_snapshot(root, None, "lead").unwrap();
    assert_eq!(
        read_code_snapshot(root, None).unwrap().unwrap().metrics,
        metrics
    );

    assert!(
        code_metric_set(root, "perf.open_ms", "", None, None, "lead")
            .unwrap()
            .is_empty()
    );
    assert!(read_code_snapshot(root, None)
        .unwrap()
        .unwrap()
        .metrics
        .is_empty());
}

#[test]
fn a_custom_metric_does_not_change_a_done_milestone() {
    let dir = workspace();
    let root = dir.path();
    let done_id = milestone(root, "Done");
    activate(root, &done_id);
    code_snapshot(root, Some(&done_id), "lead").unwrap();
    task_set(root, &done_id, "T-01", TaskState::Done, None, "lead").unwrap();
    milestone_set_status(root, &done_id, "done", "lead", None).unwrap();
    let before = read_code_snapshot(root, Some(&done_id)).unwrap().unwrap();
    assert_eq!(read_code_snapshot(root, None).unwrap().unwrap(), before);

    let metrics = code_metric_set(
        root,
        "m112.district_fps",
        "District frame rate",
        Some(46.187),
        Some("fps"),
        "lead",
    )
    .unwrap();
    assert_eq!(
        read_code_snapshot(root, Some(&done_id)).unwrap().unwrap(),
        before
    );
    assert_eq!(read_code_snapshot(root, None).unwrap().unwrap(), before);

    let active_id = milestone(root, "Active");
    activate(root, &active_id);
    code_snapshot(root, Some(&active_id), "lead").unwrap();
    assert_eq!(
        read_code_snapshot(root, Some(&active_id))
            .unwrap()
            .unwrap()
            .metrics,
        metrics
    );
}

#[test]
fn parallel_active_milestones_need_an_explicit_metric_target() {
    let dir = workspace();
    let root = dir.path();
    let first = milestone(root, "First");
    let second = milestone(root, "Second");
    activate(root, &first);
    activate(root, &second);
    code_snapshot(root, Some(&first), "lead").unwrap();
    code_snapshot(root, Some(&second), "lead").unwrap();
    let error = code_metric_set(
        root,
        "perf.fps",
        "Frame rate",
        Some(60.0),
        Some("fps"),
        "lead",
    )
    .unwrap_err();
    assert!(error.to_string().contains("give milestone explicitly"));
    code_metric_set_for_milestone(
        root,
        Some(&first),
        "perf.fps",
        "Frame rate",
        Some(60.0),
        Some("fps"),
        "lead",
    )
    .unwrap();
    assert_eq!(
        read_code_snapshot(root, Some(&first))
            .unwrap()
            .unwrap()
            .metrics[0]
            .value,
        60.0
    );
    assert!(read_code_snapshot(root, Some(&second))
        .unwrap()
        .unwrap()
        .metrics
        .is_empty());
}

#[test]
fn a_note_is_a_markdown_file_that_reads_back() {
    let dir = workspace();
    let root = dir.path();
    let step = |title: &str, focus: CodeNoteFocus| CodeNoteStep {
        title: title.into(),
        body: "The engine holds most of the code: \"quoted\" text, and a colon.".into(),
        figure: Some("42 493 lines".into()),
        focus,
    };
    let steps = vec![
        step(
            "The engine is the largest area",
            CodeNoteFocus {
                chapter: "map".into(),
                lens: Some("area".into()),
                area: Some("engine".into()),
                ..CodeNoteFocus::default()
            },
        ),
        step(
            "Two files change together",
            CodeNoteFocus {
                chapter: "coupling".into(),
                pair: Some(vec!["engine/src/a.rs".into(), "engine/src/b.rs".into()]),
                ..CodeNoteFocus::default()
            },
        ),
    ];
    let written = code_note_set(root, None, steps.clone(), "lead").unwrap();
    let text = fs::read_to_string(root.join(format!("{NOTES_DIR}/current.md"))).unwrap();
    assert!(
        text.contains("## 1. The engine is the largest area"),
        "{text}"
    );
    assert!(text.contains("Figure: 42 493 lines"), "{text}");
    assert_eq!(read_code_note(root, None).unwrap().unwrap(), written);
    assert_eq!(read_code_note(root, Some("M-01")).unwrap(), None);

    code_note_set(root, Some("M-01"), steps.clone(), "lead").unwrap();
    assert_eq!(
        read_code_note(root, Some("M-01"))
            .unwrap()
            .unwrap()
            .milestone
            .as_deref(),
        Some("M-01")
    );

    let mut bad = steps.clone();
    bad[0].focus.chapter = "nowhere".into();
    assert!(code_note_set(root, None, bad, "lead").is_err());
    let mut bad = steps;
    bad[1].focus.pair = Some(vec!["one".into()]);
    assert!(code_note_set(root, None, bad, "lead").is_err());
    assert!(code_note_set(root, None, Vec::new(), "lead").is_err());
}

#[test]
fn the_diagnostics_show_the_problems_of_the_code_data() {
    let dir = workspace();
    let root = dir.path();
    assert!(codebase_diagnostics(root).is_empty());

    let codes = |root: &Path| -> Vec<(String, DiagnosticSeverity)> {
        codebase_diagnostics(root)
            .into_iter()
            .map(|entry| (entry.code, entry.severity))
            .collect()
    };
    code_snapshot(root, None, "lead").unwrap();
    assert_eq!(
        codes(root),
        vec![
            ("code-areas-unmapped".to_string(), DiagnosticSeverity::Info),
            ("code-quality-missing".to_string(), DiagnosticSeverity::Info),
        ]
    );

    put(root, AREAS_PATH, AREAS);
    code_snapshot(root, None, "lead").unwrap();
    assert_eq!(
        codes(root)[0],
        (
            "code-areas-unmapped".to_string(),
            DiagnosticSeverity::Warning
        )
    );

    put(root, AREAS_PATH, "{ not json");
    assert_eq!(
        codes(root),
        vec![("code-areas-invalid".to_string(), DiagnosticSeverity::Error)]
    );
    assert!(code_snapshot(root, None, "lead").is_err());
}

/// Compare the snapshot of a real workspace with the figures of another tool.
/// The test computes only: it writes nothing in that workspace.
///
/// `LMBRAIN_CODE_COMPARE_ROOT` is the workspace. `LMBRAIN_CODE_COMPARE_AREAS`
/// is an area map to use in place of the one of the workspace.
#[test]
#[ignore = "Needs LMBRAIN_CODE_COMPARE_ROOT; prints the figures of a real workspace."]
fn print_the_snapshot_of_a_real_workspace() {
    let Ok(root) = std::env::var("LMBRAIN_CODE_COMPARE_ROOT") else {
        return;
    };
    let root = Path::new(&root);
    let config = match std::env::var("LMBRAIN_CODE_COMPARE_AREAS") {
        Ok(path) => serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap(),
        Err(_) => load_areas(root).unwrap(),
    };
    let snapshot = compute_snapshot(root, &config).unwrap();
    println!(
        "totals {}",
        serde_json::to_string(&snapshot.totals).unwrap()
    );
    for row in &snapshot.languages {
        println!(
            "language,{},{},{},{},{},{}",
            row.language, row.category, row.files, row.code, row.comments, row.blanks
        );
    }
    for area in &snapshot.areas {
        println!(
            "area,{},{},{},{},{}",
            area.id, area.files, area.code, area.test_code, area.tests
        );
        for share in &area.languages {
            println!(
                "area-language,{},{}",
                area.id,
                serde_json::to_string(share).unwrap()
            );
        }
    }
    let unmapped: Vec<&str> = snapshot
        .files
        .iter()
        .filter(|file| file.category == "prod" && file.area.is_none())
        .map(|file| file.path.as_str())
        .collect();
    println!("unmapped {} {unmapped:?}", unmapped.len());
    println!(
        "dependencies {}",
        serde_json::to_string(&snapshot.dependencies).unwrap()
    );
    if let Some(matrix) = snapshot
        .quality
        .as_ref()
        .and_then(|quality| quality.area_matrix.as_ref())
    {
        for (area, counts) in matrix.areas.iter().zip(&matrix.counts) {
            println!("matrix,{area},{counts:?}");
        }
    }
    for row in snapshot.quality.iter().flat_map(|quality| &quality.dead) {
        println!("dead,{},{},{}", row.name, row.file, row.line);
    }
    println!(
        "quality {}",
        snapshot.quality.as_ref().map_or_else(
            || snapshot.quality_missing.clone().unwrap_or_default(),
            |quality| format!(
                "functions {} dead {} health {}",
                quality.functions,
                quality.dead_functions,
                serde_json::to_string(&quality.health).unwrap()
            ),
        )
    );
}
