//! BikeCraft desktop application.
//!
//! One executable, three uses of the same engine and storage:
//!
//! - no argument, or a project file: the native editor window;
//! - `mcp`: the BikeCraft MCP server on standard input and output;
//! - `cli …`: the `bikecraft` command line.
//!
//! The window is drawn by this program (no web view, HTML or JavaScript) and
//! edits through the Rust core linked into it. The MCP server, the command
//! line and CAD export use the bundled Python host with the same core.

// No console window behind the application on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// The shared interface offers more than today's areas use; the rest is for the areas being ported.
#[allow(dead_code)]
mod area;
mod areas;
#[allow(dead_code)]
mod core;
mod drawing;
mod host;
#[allow(dead_code)]
mod i18n;
mod paths;
#[allow(dead_code)]
mod project;
mod runtime;
#[allow(dead_code)]
mod service;
mod shell;
mod smoke;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use paths::AppPaths;
use runtime::Runtime;

const USAGE: &str = "\
Usage: bikecraft-desktop [PROJECT.json]
       bikecraft-desktop mcp
       bikecraft-desktop cli <bikecraft arguments>
       bikecraft-desktop probe
       bikecraft-desktop --version";

#[derive(Debug, PartialEq)]
enum Mode {
    Window {
        project: Option<PathBuf>,
    },
    /// Run a launcher command in place of this process.
    Launcher {
        command: &'static str,
        arguments: Vec<OsString>,
    },
    Version,
    Usage,
}

fn mode(arguments: &[OsString]) -> Mode {
    let Some(first) = arguments.first() else { return Mode::Window { project: None } };
    match first.to_str() {
        Some("mcp") if arguments.len() == 1 => Mode::Launcher { command: "mcp", arguments: vec![] },
        Some("probe") if arguments.len() == 1 => Mode::Launcher { command: "probe", arguments: vec![] },
        Some("cli") => {
            let mut forwarded = vec![OsString::from("--")];
            forwarded.extend_from_slice(&arguments[1..]);
            Mode::Launcher { command: "cli", arguments: forwarded }
        }
        Some("--version" | "-V") => Mode::Version,
        Some("--help" | "-h" | "mcp" | "probe") => Mode::Usage,
        // Options added by the system (for example by a file manager) are not ours to reject.
        Some(option) if option.starts_with('-') => Mode::Window { project: None },
        _ => Mode::Window { project: Some(PathBuf::from(first)) },
    }
}

fn run_launcher(command: &str, extra: Vec<OsString>) -> ExitCode {
    let located = Runtime::locate().and_then(|runtime| Ok((runtime, AppPaths::resolve()?)));
    let (runtime, paths) = match located {
        Ok(located) => located,
        Err(error) => {
            eprintln!("bikecraft-desktop: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut process = Command::new(&runtime.python);
    process.args(runtime.launcher_arguments(command, &paths)).args(extra);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Replace this process: the caller talks to the server directly.
        let error = process.exec();
        eprintln!("bikecraft-desktop: cannot start the bundled runtime: {error}");
        ExitCode::FAILURE
    }
    #[cfg(not(unix))]
    match process.status() {
        Ok(status) => ExitCode::from(status.code().map_or(1, |code| code.clamp(0, 255) as u8)),
        Err(error) => {
            eprintln!("bikecraft-desktop: cannot start the bundled runtime: {error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    match mode(&arguments) {
        Mode::Version => {
            println!("bikecraft-desktop {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Mode::Usage => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Mode::Launcher { command, arguments } => run_launcher(command, arguments),
        Mode::Window { project } => {
            let project = project.map(|path| std::path::absolute(&path).unwrap_or(path));
            match shell::run(project) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("bikecraft-desktop: {error}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Mode {
        mode(&arguments.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn no_argument_or_a_file_opens_the_window() {
        assert_eq!(parse(&[]), Mode::Window { project: None });
        assert_eq!(parse(&["bike.json"]), Mode::Window { project: Some("bike.json".into()) });
        assert_eq!(parse(&["-psn_0_12345"]), Mode::Window { project: None });
    }

    #[test]
    fn server_and_command_line_modes_reach_the_launcher() {
        assert_eq!(parse(&["mcp"]), Mode::Launcher { command: "mcp", arguments: vec![] });
        assert_eq!(parse(&["probe"]), Mode::Launcher { command: "probe", arguments: vec![] });
        assert_eq!(
            parse(&["cli", "solve", "bike.json", "--help"]),
            Mode::Launcher {
                command: "cli",
                arguments: ["--", "solve", "bike.json", "--help"].map(OsString::from).to_vec()
            }
        );
        assert_eq!(parse(&["mcp", "unexpected"]), Mode::Usage);
        assert_eq!(parse(&["--version"]), Mode::Version);
        assert_eq!(parse(&["--help"]), Mode::Usage);
    }
}
