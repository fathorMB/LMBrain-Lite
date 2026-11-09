use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

use tempfile::tempdir;

fn run(root: &std::path::Path, lines: &[String]) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lmbrain-lite-mcp"))
        .arg("--root")
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut input = child.stdin.take().unwrap();
        for line in lines {
            writeln!(input, "{line}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn protocol_creates_a_milestone_and_updates_a_task() {
    let d = tempdir().unwrap();
    fs::create_dir_all(d.path().join(".lmbrain-lite/milestones")).unwrap();
    fs::write(d.path().join(".lmbrain-lite/VERSION"), "0.1.0\n").unwrap();

    let out = run(
        d.path(),
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lite_milestone_create","arguments":{"title":"Hello","outcome":"Greet","tasks":["say hi"]}}}"#.to_string(),
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lite_milestone_status","arguments":{"milestone_id":"M-01","status":"approved","by":"operator"}}}"#.to_string(),
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"lite_milestone_status","arguments":{"milestone_id":"M-01","status":"active"}}}"#.to_string(),
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"lite_task_set","arguments":{"milestone_id":"M-01","task_id":"T-01","state":"done"}}}"#.to_string(),
        ],
    );
    assert_eq!(out.matches("\"result\"").count(), 4, "{out}");
    let source = fs::read_to_string(d.path().join(".lmbrain-lite/milestones/M-01.md")).unwrap();
    assert!(source.contains("status: active"));
    assert!(source.contains("- [x] T-01 say hi"));
    let log = fs::read_to_string(d.path().join(".lmbrain-lite/LOG.md")).unwrap();
    assert!(log.contains("M-01/T-01 | task | done"));
    assert!(d.path().join(".lmbrain-lite/ROADMAP.md").exists());
}

#[test]
fn protocol_does_not_reply_to_notifications() {
    let d = tempdir().unwrap();
    let out = run(
        d.path(),
        &[
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_string(),
        ],
    );
    assert_eq!(out.lines().count(), 1);
    assert!(out.contains("\"id\":2"));
    assert!(out.contains("\"tools\""));
}

#[test]
fn presence_file_lives_as_long_as_the_connection() {
    use std::io::{BufRead, BufReader};

    let d = tempdir().unwrap();
    fs::create_dir_all(d.path().join(".lmbrain-lite")).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_lmbrain-lite-mcp"))
        .arg("--root")
        .arg(d.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    writeln!(
        input,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"clientInfo":{{"name":"codex-mcp-client","version":"0.144.1"}}}}}}"#
    )
    .unwrap();
    // The reply comes after the request is recorded.
    let mut reply = String::new();
    output.read_line(&mut reply).unwrap();
    assert!(reply.contains("\"serverInfo\""), "{reply}");

    let path = d
        .path()
        .join(".lmbrain-lite/runtime")
        .join(format!("sidecar-{}.json", child.id()));
    let record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(record["pid"], child.id());
    assert_eq!(record["client"]["name"], "codex-mcp-client");
    assert_eq!(record["client"]["version"], "0.144.1");

    // The host closes stdin: the sidecar stops and removes its file.
    drop(input);
    child.wait().unwrap();
    assert!(!path.exists());
}
