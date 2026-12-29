use std::process::Command;

const CLI: &str = env!("CARGO_BIN_EXE_bikecraft-cli");
const ALIAS: &str = env!("CARGO_BIN_EXE_bikecraft");

#[test]
fn canonical_help_advertises_the_skill_command() {
    let output = Command::new(CLI).arg("--help").output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("Usage: bikecraft-cli "));
    assert!(help.contains("skill"));

    let output = Command::new(CLI)
        .args(["skill", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .any(|line| line.starts_with("Usage: bikecraft-cli skill ") && line.ends_with("[NAME]")));
}

#[test]
fn skill_lists_and_prints_embedded_guides_without_a_catalog() {
    let directory = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(CLI)
            .current_dir(directory.path())
            .args(["--catalog-file", "unavailable.json", "skill"])
            .args(args)
            .output()
            .unwrap()
    };

    let listing = run(&[]);
    assert!(listing.status.success());
    assert!(String::from_utf8(listing.stdout)
        .unwrap()
        .lines()
        .any(|line| line == "bikecraft-mcp"));

    let guide = run(&["bikecraft-mcp"]);
    assert!(guide.status.success());
    assert!(guide.stderr.is_empty());
    assert_eq!(guide.stdout, include_bytes!("../guides/bikecraft-mcp.md"));

    let unknown = run(&["no-such-guide"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(unknown.stdout.is_empty());
    assert!(String::from_utf8(unknown.stderr)
        .unwrap()
        .contains("Unknown guide"));
}

#[test]
fn legacy_alias_warns_on_stderr_and_keeps_stdout_identical() {
    for argument in ["--version", "tools"] {
        let canonical = Command::new(CLI).arg(argument).output().unwrap();
        let legacy = Command::new(ALIAS).arg(argument).output().unwrap();
        assert!(canonical.status.success());
        assert!(legacy.status.success());
        assert!(canonical.stderr.is_empty());
        assert_eq!(legacy.stdout, canonical.stdout);
        let warning = String::from_utf8(legacy.stderr).unwrap();
        assert_eq!(warning.lines().count(), 1);
        assert!(warning.contains("deprecated"));
        assert!(warning.contains("bikecraft-cli"));
    }
}
