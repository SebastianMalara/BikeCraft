use std::{
    io::Write,
    process::{Command, Stdio},
};

use serde_json::{json, Value};

#[test]
fn mcp_archive_writes_distinguish_missing_and_disallowed_roots() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    assert_refusal(dir.path(), None, "Start MCP with --allow-path", false);
    assert_refusal(
        outside.path(),
        Some(dir.path()),
        "outside the allowed directories",
        false,
    );
    assert_refusal(&missing, Some(&missing), "was missing at startup", false);
    assert!(!missing.exists());
    assert!(dir.path().read_dir().unwrap().next().is_none());
    assert!(outside.path().read_dir().unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn dangling_multiuser_archive_marker_refuses_reads_and_writes() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("studio-multiuser.sqlite");
    std::os::unix::fs::symlink("missing.sqlite", &marker).unwrap();
    assert_refusal(dir.path(), Some(dir.path()), "studio-multiuser.sqlite", true);
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

fn assert_refusal(
    root: &std::path::Path,
    allowed: Option<&std::path::Path>,
    message: &str,
    list_refused: bool,
) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bikecraft"));
    cmd.arg("mcp");
    if let Some(allowed) = allowed {
        cmd.arg("--allow-path").arg(allowed);
    }
    let mut child = cmd
        .env("BIKECRAFT_DATA_DIR", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let frame: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/road.json"
    ))
    .unwrap();
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"archive test","version":"1"}
        }}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
            "name":"project_archive_save","arguments":{"document":frame}
        }}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
            "name":"project_archive_list","arguments":{}
        }}),
    ] {
        writeln!(input, "{request}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[1]["result"]["isError"], true);
    assert!(replies[1]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains(message));
    assert_eq!(replies[2]["result"]["isError"], list_refused);
    if list_refused {
        assert!(replies[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains(message));
        return;
    }
    assert_eq!(
        serde_json::from_str::<Value>(replies[2]["result"]["content"][0]["text"].as_str().unwrap())
            .unwrap(),
        json!({"entries": [], "next_before": null})
    );
}
