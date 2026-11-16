//! Supervises the local host process: start, handshake, failure and clean-up.
//!
//! The host is the bundled Python launcher (`desktop/host`). It reports one JSON object per
//! line on standard output. Its lifetime is bound to this process in three
//! layers:
//!
//! 1. closing its standard input asks it to stop (also happens by itself when
//!    the shell dies, however it dies);
//! 2. the host runs in its own process group, which receives a termination
//!    signal if it has not stopped in time;
//! 3. the group is killed if it still runs after that.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

pub const MARKER: &str = "bikecraft_desktop_host";
pub const PROTOCOL: u64 = 1;
const POLL: Duration = Duration::from_millis(25);

#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    pub pid: u32,
    pub port: u16,
    pub url: String,
    /// Name of the request header that carries the session key.
    pub session_header: String,
    /// The per-launch secret. Never logged, displayed or written to disk.
    pub session_key: String,
    /// The remaining handshake fields (paths, versions), safe to display.
    pub details: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostState {
    Stopped,
    Starting,
    Ready(Ready),
    Failed { code: String, message: String },
}

impl HostState {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Ready(_) => "ready",
            Self::Failed { .. } => "failed",
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Message {
    Ready(Ready),
    Error { code: String, message: String },
    Stopped,
}

/// Parse one protocol line. Anything else on the stream is diagnostics.
pub fn parse_line(line: &str) -> Option<Message> {
    let mut fields = match serde_json::from_str::<Value>(line.trim()).ok()? {
        Value::Object(fields) => fields,
        _ => return None,
    };
    if fields.remove(MARKER)?.as_u64()? != PROTOCOL {
        return None;
    }
    let text = |fields: &mut Map<String, Value>, key: &str| match fields.remove(key) {
        Some(Value::String(value)) => Some(value),
        _ => None,
    };
    match text(&mut fields, "event")?.as_str() {
        "ready" => {
            let pid = u32::try_from(fields.remove("pid")?.as_u64()?).ok()?;
            let port = u16::try_from(fields.remove("port")?.as_u64()?).ok().filter(|port| *port != 0)?;
            let url = text(&mut fields, "url")?;
            let session_header = text(&mut fields, "session_header")?;
            let session_key = text(&mut fields, "session_key")?;
            // Requests only ever go to the loopback port just reported.
            if url != format!("http://127.0.0.1:{port}/") || session_header.is_empty() || session_key.is_empty() {
                return None;
            }
            Some(Message::Ready(Ready { pid, port, url, session_header, session_key, details: fields }))
        }
        "error" => Some(Message::Error {
            code: text(&mut fields, "code").unwrap_or_else(|| "host_error".into()),
            message: text(&mut fields, "message").unwrap_or_default(),
        }),
        "stopped" => Some(Message::Stopped),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct HostCommand {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
}

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Time allowed until the handshake.
    pub start: Duration,
    /// Time allowed to stop after standard input closes.
    pub graceful: Duration,
    /// Time allowed after the termination signal before the group is killed.
    pub terminate: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self { start: Duration::from_secs(90), graceful: Duration::from_secs(5), terminate: Duration::from_secs(2) }
    }
}

pub type Listener = Arc<dyn Fn(&HostState) + Send + Sync>;

struct Inner {
    state: HostState,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    generation: u64,
    stopping: bool,
}

#[derive(Clone)]
pub struct Supervisor {
    inner: Arc<Mutex<Inner>>,
    listener: Listener,
    log: PathBuf,
    timing: Timing,
}

impl Supervisor {
    pub fn new(log: PathBuf, timing: Timing, listener: Listener) -> Self {
        let inner = Inner { state: HostState::Stopped, child: None, stdin: None, generation: 0, stopping: false };
        Self { inner: Arc::new(Mutex::new(inner)), listener, log, timing }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn state(&self) -> HostState {
        self.lock().state.clone()
    }

    #[cfg(test)]
    pub fn child_pid(&self) -> Option<u32> {
        self.lock().child.as_ref().map(Child::id)
    }

    #[cfg(test)]
    pub fn log_path(&self) -> &std::path::Path {
        &self.log
    }

    fn set(&self, state: HostState) {
        self.lock().state = state.clone();
        (self.listener)(&state);
    }

    fn open_log(&self) -> std::io::Result<File> {
        if let Some(parent) = self.log.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Keep one previous log: enough to explain the last failed start.
        if std::fs::metadata(&self.log).map(|meta| meta.len() > 2_000_000).unwrap_or(false) {
            let _ = std::fs::rename(&self.log, self.log.with_extension("log.1"));
        }
        OpenOptions::new().create(true).append(true).open(&self.log)
    }

    /// Start the host unless it is already starting or ready.
    pub fn start(&self, command: &HostCommand) {
        let generation = {
            let mut inner = self.lock();
            if matches!(inner.state, HostState::Starting | HostState::Ready(_)) {
                return;
            }
            inner.generation += 1;
            inner.stopping = false;
            inner.state = HostState::Starting;
            inner.generation
        };
        (self.listener)(&HostState::Starting);

        let spawned = self.open_log().and_then(|mut log| {
            writeln!(log, "--- start {}", command.program.display())?;
            let mut process = Command::new(&command.program);
            process
                .args(&command.arguments)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::from(log.try_clone()?));
            isolate(&mut process);
            Ok((process.spawn()?, log))
        });
        let (mut child, log) = match spawned {
            Ok(spawned) => spawned,
            Err(error) => {
                self.set(HostState::Failed {
                    code: "spawn_failed".into(),
                    message: format!("Cannot start {}: {error}", command.program.display()),
                });
                return;
            }
        };
        let stdout = child.stdout.take().expect("piped stdout");
        {
            let mut inner = self.lock();
            inner.stdin = child.stdin.take();
            inner.child = Some(child);
        }

        let watcher = Watcher { inner: Arc::downgrade(&self.inner), listener: self.listener.clone() };
        let reader = watcher.clone();
        thread::spawn(move || reader.read(generation, stdout, log));
        let limit = self.timing.start;
        thread::spawn(move || watcher.enforce_start_timeout(generation, limit));
    }

    /// Stop the host and wait until it is gone. Safe to call repeatedly.
    pub fn stop(&self) {
        let child = {
            let mut inner = self.lock();
            inner.stopping = true;
            inner.stdin = None; // End of input: the host shuts down by itself.
            inner.child.take()
        };
        if let Some(mut child) = child {
            if !wait_for(&mut child, self.timing.graceful) {
                terminate_tree(&child);
                if !wait_for(&mut child, self.timing.terminate) {
                    kill_tree(&mut child);
                }
            }
        }
        self.set(HostState::Stopped);
    }
}

/// What the background threads hold. The reference is weak: when the last
/// `Supervisor` is dropped the host is killed instead of being kept alive by
/// the thread that reads its output.
#[derive(Clone)]
struct Watcher {
    inner: Weak<Mutex<Inner>>,
    listener: Listener,
}

enum Step {
    Wait,
    Done(Option<HostState>),
}

impl Watcher {
    fn with<T>(&self, action: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        let inner = self.inner.upgrade()?;
        let mut guard = inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        Some(action(&mut guard))
    }

    /// Apply a state change if this thread still belongs to the running host.
    fn transition(&self, generation: u64, change: impl FnOnce(&mut Inner) -> Option<HostState>) {
        let state = self.with(|inner| if inner.generation == generation { change(inner) } else { None });
        if let Some(Some(state)) = state {
            (self.listener)(&state);
        }
    }

    fn read(&self, generation: u64, stdout: impl std::io::Read, mut log: File) {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            match parse_line(&line) {
                Some(Message::Ready(ready)) => {
                    let _ = writeln!(log, "--- ready pid {} port {}", ready.pid, ready.port);
                    self.transition(generation, |inner| {
                        (inner.state == HostState::Starting).then(|| {
                            inner.state = HostState::Ready(ready);
                            inner.state.clone()
                        })
                    });
                }
                Some(Message::Error { code, message }) => {
                    let _ = writeln!(log, "--- error {code}: {message}");
                    self.transition(generation, |inner| {
                        (!inner.stopping).then(|| {
                            inner.state = HostState::Failed { code, message };
                            inner.state.clone()
                        })
                    });
                }
                Some(Message::Stopped) => {
                    let _ = writeln!(log, "--- stopped");
                }
                // A protocol line that failed validation may hold the secret.
                None if line.contains(MARKER) => {
                    let _ = writeln!(log, "--- ignored an invalid protocol line");
                }
                None => {
                    let _ = writeln!(log, "{line}");
                }
            }
        }
        self.finish(generation);
    }

    /// The host closed its output: record why, unless we asked it to stop.
    fn finish(&self, generation: u64) {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let step = self.with(|inner| {
                if inner.generation != generation || inner.stopping {
                    return Step::Done(None);
                }
                let status = match inner.child.as_mut().map(Child::try_wait) {
                    Some(Ok(Some(status))) => describe(status),
                    Some(Ok(None)) if Instant::now() < deadline => return Step::Wait,
                    Some(Ok(None)) => "it closed its output without exiting".to_string(),
                    Some(Err(error)) => error.to_string(),
                    None => return Step::Done(None),
                };
                if let Some(mut child) = inner.child.take() {
                    kill_tree(&mut child);
                }
                inner.stdin = None;
                if matches!(inner.state, HostState::Failed { .. }) {
                    return Step::Done(None); // The host already reported a more specific error.
                }
                inner.state = HostState::Failed {
                    code: "host_exited".into(),
                    message: format!("The local host stopped unexpectedly: {status}"),
                };
                Step::Done(Some(inner.state.clone()))
            });
            match step {
                Some(Step::Wait) => thread::sleep(POLL),
                Some(Step::Done(Some(state))) => return (self.listener)(&state),
                Some(Step::Done(None)) | None => return,
            }
        }
    }

    fn enforce_start_timeout(&self, generation: u64, limit: Duration) {
        let deadline = Instant::now() + limit;
        let starting = |inner: &mut Inner| inner.generation == generation && inner.state == HostState::Starting;
        while Instant::now() < deadline {
            thread::sleep(POLL.min(limit));
            if self.with(starting) != Some(true) {
                return;
            }
        }
        let expired = self.with(|inner| {
            if !starting(inner) {
                return None;
            }
            inner.state = HostState::Failed {
                code: "start_timeout".into(),
                message: format!("The local host did not start within {} s.", limit.as_secs()),
            };
            inner.stdin = None;
            if let Some(mut child) = inner.child.take() {
                kill_tree(&mut child);
            }
            Some(inner.state.clone())
        });
        if let Some(Some(state)) = expired {
            (self.listener)(&state);
        }
    }
}

fn describe(status: ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exit status {code}"),
        None => status.to_string(),
    }
}

fn wait_for(child: &mut Child, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return true,
            Ok(None) if Instant::now() >= deadline => return false,
            Ok(None) => thread::sleep(POLL),
        }
    }
}

/// Give the host its own process group (Unix) and no console window (Windows).
#[cfg(unix)]
fn isolate(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
fn isolate(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(unix)]
fn signal_group(child: &Child, signal: libc::c_int) {
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // SAFETY: `kill` has no memory-safety requirements. The child was
        // started as the leader of its own group and has not been reaped, so
        // the negative identifier addresses only the host and its children.
        unsafe {
            libc::kill(-group, signal);
        }
    }
}

#[cfg(unix)]
fn terminate_tree(child: &Child) {
    signal_group(child, libc::SIGTERM);
}

#[cfg(unix)]
fn kill_tree(child: &mut Child) {
    if matches!(child.try_wait(), Ok(None)) {
        signal_group(child, libc::SIGKILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
fn taskkill(child: &Child) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = Command::new("taskkill")
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// Windows has no termination signal for a windowless process: both steps end the tree.
#[cfg(windows)]
fn terminate_tree(child: &Child) {
    taskkill(child);
}

#[cfg(windows)]
fn kill_tree(child: &mut Child) {
    if matches!(child.try_wait(), Ok(None)) {
        taskkill(child);
    }
    let _ = child.kill();
    let _ = child.wait();
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            kill_tree(&mut child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: &str = r#"{"bikecraft_desktop_host":1,"event":"ready","pid":7,"port":4242,"url":"http://127.0.0.1:4242/","session_header":"X-BikeCraft-Desktop-Session","session_key":"secret","output_dir":"/data/output"}"#;

    #[test]
    fn parses_the_ready_handshake_and_keeps_display_details() {
        let Some(Message::Ready(ready)) = parse_line(READY) else { panic!("expected ready") };
        assert_eq!((ready.pid, ready.port), (7, 4242));
        assert_eq!(ready.url, "http://127.0.0.1:4242/");
        assert_eq!(ready.details.get("output_dir").unwrap(), "/data/output");
        assert_eq!(ready.session_header, "X-BikeCraft-Desktop-Session");
        assert_eq!(ready.session_key, "secret");
        assert!(!ready.details.contains_key("session_key"));
    }

    #[test]
    fn refuses_addresses_other_than_the_reported_loopback_port() {
        for (from, to) in [
            ("http://127.0.0.1:4242/", "http://example.com:4242/"),
            ("http://127.0.0.1:4242/", "http://127.0.0.1:4243/"),
            ("http://127.0.0.1:4242/", "http://127.0.0.1:4242.example.com/"),
            ("\"port\":4242", "\"port\":0"),
            ("\"session_key\":\"secret\"", "\"session_key\":\"\""),
            ("\"bikecraft_desktop_host\":1", "\"bikecraft_desktop_host\":2"),
        ] {
            assert!(READY.contains(from));
            assert_eq!(parse_line(&READY.replace(from, to)), None, "{to}");
        }
    }

    #[test]
    fn parses_errors_and_ignores_other_output() {
        let error = r#"{"bikecraft_desktop_host":1,"event":"error","code":"bind_failed","message":"no port"}"#;
        assert_eq!(parse_line(error), Some(Message::Error { code: "bind_failed".into(), message: "no port".into() }));
        assert_eq!(parse_line(r#"{"bikecraft_desktop_host":1,"event":"stopped"}"#), Some(Message::Stopped));
        for noise in ["", "BikeCraft · http://127.0.0.1:8769", "[1,2]", r#"{"event":"ready"}"#] {
            assert_eq!(parse_line(noise), None);
        }
    }

    #[cfg(unix)]
    mod process {
        use super::*;
        use std::sync::mpsc::{channel, Receiver};

        fn alive(pid: u32) -> bool {
            // SAFETY: signal 0 only checks that the process exists.
            unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
        }

        fn supervisor(name: &str, timing: Timing) -> (Supervisor, Receiver<HostState>, PathBuf) {
            let folder = std::env::temp_dir().join(format!("bikecraft-host-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            let (sender, receiver) = channel();
            let sender = Mutex::new(sender);
            let listener: Listener = Arc::new(move |state| {
                let _ = sender.lock().unwrap().send(state.clone());
            });
            (Supervisor::new(folder.join("logs/host.log"), timing, listener), receiver, folder)
        }

        fn shell(script: &str) -> HostCommand {
            HostCommand { program: "/bin/sh".into(), arguments: vec!["-c".into(), script.into()] }
        }

        fn next(receiver: &Receiver<HostState>) -> HostState {
            receiver.recv_timeout(Duration::from_secs(10)).expect("state change")
        }

        fn quick() -> Timing {
            Timing {
                start: Duration::from_secs(10),
                graceful: Duration::from_millis(400),
                terminate: Duration::from_millis(400),
            }
        }

        #[test]
        fn becomes_ready_and_stops_when_input_closes() {
            let (host, states, folder) = supervisor("graceful", quick());
            let script = format!(
                "echo '{READY}'; echo diagnostics; cat > /dev/null; echo '{{\"{MARKER}\":1,\"event\":\"stopped\"}}'"
            );
            host.start(&shell(&script));
            assert_eq!(next(&states), HostState::Starting);
            assert_eq!(next(&states).name(), "ready");
            let pid = host.child_pid().unwrap();
            assert!(alive(pid));
            let started = Instant::now();
            host.stop();
            assert!(started.elapsed() < Duration::from_millis(350), "stopped by end of input, not by a signal");
            assert_eq!(next(&states), HostState::Stopped);
            assert!(!alive(pid));
            let log = std::fs::read_to_string(host.log_path()).unwrap();
            assert!(log.contains("diagnostics") && log.contains("--- ready pid 7 port 4242"));
            assert!(!log.contains("secret"), "the session secret must not reach the log");
            std::fs::remove_dir_all(folder).unwrap();
        }

        #[test]
        fn kills_the_whole_group_when_the_host_ignores_every_request() {
            let (host, states, folder) = supervisor("stubborn", quick());
            // Ignores end of input and the termination signal, and owns a child.
            let script =
                format!("trap '' TERM; sleep 300 & echo \"child $!\"; echo '{READY}'; while :; do sleep 1; done");
            host.start(&shell(&script));
            assert_eq!(next(&states), HostState::Starting);
            assert_eq!(next(&states).name(), "ready");
            let pid = host.child_pid().unwrap();
            let log = std::fs::read_to_string(host.log_path()).unwrap();
            let grandchild: u32 = log.lines().find_map(|line| line.strip_prefix("child ")).unwrap().parse().unwrap();
            assert!(alive(pid) && alive(grandchild));
            host.stop();
            assert_eq!(next(&states), HostState::Stopped);
            assert!(!alive(pid));
            let deadline = Instant::now() + Duration::from_secs(2);
            while alive(grandchild) && Instant::now() < deadline {
                thread::sleep(POLL);
            }
            assert!(!alive(grandchild), "children of the host must not outlive it");
            std::fs::remove_dir_all(folder).unwrap();
        }

        #[test]
        fn reports_a_start_error_from_the_host() {
            let (host, states, folder) = supervisor("error", quick());
            host.start(&shell(&format!(
                "echo '{{\"{MARKER}\":1,\"event\":\"error\",\"code\":\"native_core_unavailable\",\"message\":\"no core\"}}'; exit 1"
            )));
            assert_eq!(next(&states), HostState::Starting);
            assert_eq!(
                next(&states),
                HostState::Failed { code: "native_core_unavailable".into(), message: "no core".into() }
            );
            thread::sleep(Duration::from_millis(200));
            assert_eq!(host.state().name(), "failed", "the specific error is kept after exit");
            host.stop();
            std::fs::remove_dir_all(folder).unwrap();
        }

        #[test]
        fn reports_a_crash_after_ready_and_can_start_again() {
            let (host, states, folder) = supervisor("crash", quick());
            host.start(&shell(&format!("echo '{READY}'; sleep 0.2; exit 3")));
            assert_eq!(next(&states), HostState::Starting);
            assert_eq!(next(&states).name(), "ready");
            let HostState::Failed { code, message } = next(&states) else { panic!("expected failure") };
            assert_eq!(code, "host_exited");
            assert!(message.contains("exit status 3"), "{message}");
            assert_eq!(host.child_pid(), None);
            host.start(&shell(&format!("echo '{READY}'; cat > /dev/null")));
            assert_eq!(next(&states), HostState::Starting);
            assert_eq!(next(&states).name(), "ready");
            host.stop();
            assert_eq!(next(&states), HostState::Stopped);
            std::fs::remove_dir_all(folder).unwrap();
        }

        #[test]
        fn fails_when_the_program_is_missing_or_never_answers() {
            let (host, states, folder) = supervisor("missing", quick());
            host.start(&HostCommand { program: folder.join("no-such-python"), arguments: vec![] });
            assert_eq!(next(&states), HostState::Starting);
            let HostState::Failed { code, .. } = next(&states) else { panic!("expected failure") };
            assert_eq!(code, "spawn_failed");

            let timing = Timing { start: Duration::from_millis(300), ..quick() };
            let (silent, silent_states, silent_folder) = supervisor("silent", timing);
            silent.start(&shell("sleep 300"));
            assert_eq!(next(&silent_states), HostState::Starting);
            let pid = silent.child_pid().unwrap();
            let HostState::Failed { code, .. } = next(&silent_states) else { panic!("expected failure") };
            assert_eq!(code, "start_timeout");
            assert!(!alive(pid));
            for folder in [folder, silent_folder] {
                let _ = std::fs::remove_dir_all(folder);
            }
        }

        #[test]
        fn dropping_the_supervisor_does_not_leave_the_host_running() {
            let (host, states, folder) = supervisor("drop", quick());
            host.start(&shell(&format!("trap '' TERM; echo '{READY}'; while :; do sleep 1; done")));
            assert_eq!(next(&states), HostState::Starting);
            assert_eq!(next(&states).name(), "ready");
            let pid = host.child_pid().unwrap();
            drop(states);
            drop(host);
            let deadline = Instant::now() + Duration::from_secs(5);
            while alive(pid) && Instant::now() < deadline {
                thread::sleep(POLL);
            }
            assert!(!alive(pid));
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}
