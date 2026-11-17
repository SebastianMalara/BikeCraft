//! The bundled host as a background service for CAD export.
//!
//! Editing and drawing never come here: they use the core linked into this
//! process. The host is asked only for what it alone can do, the verified
//! CAD exports (direct STEP, FreeCAD, SolidCraft), over its loopback API with
//! the per-launch session key.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::host::{HostCommand, HostState, Listener, Ready, Supervisor, Timing};
use crate::i18n::I18n;
use crate::paths::AppPaths;
use crate::runtime::Runtime;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const QUICK: Duration = Duration::from_secs(30);
/// A synchronous CAD export is bounded by the host; this only ends a hung connection.
pub const EXPORT: Duration = Duration::from_secs(900);
const JOB_LIMIT: Duration = Duration::from_secs(1200);
const MAX_RESPONSE: usize = 80 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// One HTTP/1.0 exchange with the local host, which closes the connection
/// after each response.
pub fn request(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<Response, String> {
    // The path may come from a host response: it must be a plain absolute path.
    if !path.starts_with('/') || path.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Indirizzo non valido nella risposta del motore locale.".into());
    }
    let fail = |error: std::io::Error| format!("Il motore locale non risponde: {error}");
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(fail)?;
    stream.set_read_timeout(Some(timeout)).map_err(fail)?;
    stream.set_write_timeout(Some(QUICK)).map_err(fail)?;
    let mut head = format!("{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = body {
        head.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).map_err(fail)?;
    if let Some(body) = body {
        stream.write_all(body).map_err(fail)?;
    }
    let mut raw = Vec::new();
    stream.take(MAX_RESPONSE as u64 + 1).read_to_end(&mut raw).map_err(fail)?;
    parse_response(&raw)
}

fn parse_response(raw: &[u8]) -> Result<Response, String> {
    let invalid = || "Risposta del motore locale non valida.".to_string();
    if raw.len() > MAX_RESPONSE {
        return Err("Risposta del motore locale troppo grande.".into());
    }
    let split = raw.windows(4).position(|window| window == b"\r\n\r\n").ok_or_else(invalid)?;
    let head = std::str::from_utf8(&raw[..split]).map_err(|_| invalid())?;
    let body = &raw[split + 4..];
    let mut lines = head.split("\r\n");
    let mut status_line = lines.next().ok_or_else(invalid)?.split(' ');
    if !status_line.next().is_some_and(|version| version.starts_with("HTTP/1.")) {
        return Err(invalid());
    }
    let status: u16 = status_line.next().and_then(|code| code.parse().ok()).ok_or_else(invalid)?;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        if name.eq_ignore_ascii_case("content-length") && value.trim().parse() != Ok(body.len()) {
            return Err("Risposta del motore locale incompleta.".into());
        }
    }
    Ok(Response { status, body: body.to_vec() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    /// STEP written by the bundled Open CASCADE backend: no external program.
    StepDirect,
    /// Editable FreeCAD document, through the user's FreeCAD installation.
    FreeCad,
    /// Native SolidCraft file plus STEP, through the user's SolidCraft CLI.
    SolidCraft,
}

impl ExportKind {
    pub const ALL: [Self; 3] = [Self::StepDirect, Self::FreeCad, Self::SolidCraft];

    /// Studio's key for the action that starts this export.
    pub fn label(self) -> &'static str {
        match self {
            Self::StepDirect => "build.dialog.stepAction",
            Self::FreeCad => "build.dialog.fcstdAction",
            Self::SolidCraft => "build.dialog.solidcraftAction",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::StepDirect => "step",
            Self::FreeCad => "freecad",
            Self::SolidCraft => "solidcraft",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::StepDirect => "step",
            Self::FreeCad => "FCStd",
            Self::SolidCraft => "solidcraft",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    pub kind: ExportKind,
    pub files: Vec<PathBuf>,
    /// Solids (STEP) or bodies (SolidCraft) the host verified.
    pub count: Option<u64>,
    /// Version of the CAD backend that wrote the file.
    pub version: Option<String>,
}

impl Exported {
    /// The outcome in the interface language.
    pub fn summary(&self, tr: &crate::i18n::I18n) -> String {
        let count = self.count.map_or_else(|| "?".to_string(), |count| count.to_string());
        let version = self.version.as_deref().unwrap_or("?");
        match self.kind {
            ExportKind::StepDirect => tr.f("desktop.export.step", &[("solids", &count), ("version", version)]),
            ExportKind::FreeCad => tr.f("desktop.export.freecad", &[("version", version)]),
            ExportKind::SolidCraft => tr.f("desktop.export.solidcraft", &[("bodies", &count)]),
        }
    }
}

/// Write beside the destination, then rename: a failed export never leaves a
/// truncated file under the name the user chose.
fn write_file(destination: &Path, data: &[u8]) -> Result<(), String> {
    let fail = |error: std::io::Error| format!("Impossibile scrivere {}: {error}", destination.display());
    let mut name = destination.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    let temporary = destination.with_file_name(name);
    std::fs::write(&temporary, data).map_err(fail)?;
    std::fs::rename(&temporary, destination).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        fail(error)
    })
}

pub struct Client {
    port: u16,
    session_header: String,
    session_key: String,
}

impl Client {
    pub fn new(ready: &Ready) -> Self {
        Self { port: ready.port, session_header: ready.session_header.clone(), session_key: ready.session_key.clone() }
    }

    /// Any host route, with the launch session and optionally the Studio token.
    pub fn call(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Value>,
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let mut headers = vec![(self.session_header.as_str(), self.session_key.as_str())];
        // Area 5: relay routes retain Studio's same-origin check as well as both session guards.
        let origin = format!("http://127.0.0.1:{}", self.port);
        if path.starts_with("/api/shared-archive/") || path.starts_with("/api/public-archive/") {
            headers.push(("Origin", origin.as_str()));
        }
        if let Some(token) = token {
            headers.push(("X-BikeCraft-Token", token));
        }
        let body = body.map(Value::to_string);
        let response = request(self.port, method, path, &headers, body.as_ref().map(String::as_bytes), timeout)?;
        if (200..300).contains(&response.status) {
            return Ok(response.body);
        }
        // The host explains refusals in its own words (missing CAD program, unsupported data).
        let message = serde_json::from_slice::<Value>(&response.body)
            .ok()
            .and_then(|value| value["error"].as_str().map(str::to_string))
            .unwrap_or_else(|| format!("Il motore locale ha risposto {}.", response.status));
        Err(message)
    }

    pub fn json(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Value>,
        timeout: Duration,
    ) -> Result<Value, String> {
        let bytes = self.call(method, path, token, body, timeout)?;
        serde_json::from_slice(&bytes).map_err(|_| "Risposta del motore locale non valida.".to_string())
    }

    /// Save a file the host produced (a one-time link it returned).
    pub fn download(&self, link: &Value, destination: &Path) -> Result<(), String> {
        let path = link.as_str().ok_or("Il motore locale non ha indicato il file prodotto.")?;
        let data = self.call("GET", path, None, None, EXPORT)?;
        if data.is_empty() {
            return Err("Il file prodotto è vuoto.".into());
        }
        write_file(destination, &data)
    }

    /// The Studio token and engine identity every host action requires.
    pub fn session(&self) -> Result<(String, Value), String> {
        let session = self.json("GET", "/api/project", None, None, QUICK)?;
        let token = session["token"].as_str().ok_or("Sessione del motore locale non valida.")?;
        Ok((token.to_string(), session["core"].clone()))
    }

    /// POST a JSON body to a Studio route with the token, for actions without a dedicated helper.
    pub fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let (token, _) = self.session()?;
        self.json("POST", path, Some(&token), Some(body), EXPORT)
    }

    /// Export the document and write the result at `destination`.
    pub fn export(&self, kind: ExportKind, document: &Value, destination: &Path) -> Result<Exported, String> {
        if kind == ExportKind::SolidCraft {
            self.export_solidcraft_with_miters(document, &[], destination)
        } else {
            self.export_options(kind, document, destination, &[])
        }
    }

    // Areas 1/5 — additive selected-miter export, retaining ordinary export callers.
    pub fn export_solidcraft_with_miters(
        &self,
        document: &Value,
        miter_joints: &[String],
        destination: &Path,
    ) -> Result<Exported, String> {
        self.export_options(ExportKind::SolidCraft, document, destination, miter_joints)
    }
    fn export_options(
        &self,
        kind: ExportKind,
        document: &Value,
        destination: &Path,
        miter_joints: &[String],
    ) -> Result<Exported, String> {
        let session = self.json("GET", "/api/project", None, None, QUICK)?;
        let token = session["token"].as_str().ok_or("Sessione del motore locale non valida.")?;
        let mut request = json!({ "document": document, "core": session["core"] });
        if !miter_joints.is_empty() {
            request["miter_joints"] = json!(miter_joints);
        }
        match kind {
            ExportKind::StepDirect => {
                let result = self.json("POST", "/api/step-build", Some(token), Some(&request), EXPORT)?;
                self.download(&result["download"], destination)?;
                Ok(Exported {
                    kind,
                    files: vec![destination.to_path_buf()],
                    count: result["solid_count"].as_u64(),
                    version: result["ocp_version"].as_str().map(str::to_string),
                })
            }
            ExportKind::FreeCad => {
                let mut request = request;
                request["format"] = json!("fcstd");
                let result = self.json("POST", "/api/freecad-build", Some(token), Some(&request), EXPORT)?;
                self.download(&result["download"], destination)?;
                Ok(Exported {
                    kind,
                    files: vec![destination.to_path_buf()],
                    count: None,
                    version: result["freecad_version"].as_str().map(str::to_string),
                })
            }
            ExportKind::SolidCraft => {
                let mut job = self.json("POST", "/api/build/start", Some(token), Some(&request), QUICK)?;
                let id = job["job_id"].as_str().ok_or("Il motore locale non ha avviato la generazione.")?.to_string();
                let deadline = Instant::now() + JOB_LIMIT;
                while matches!(job["status"].as_str(), Some("queued" | "running" | "cancelling")) {
                    if Instant::now() > deadline {
                        return Err("La generazione SolidCraft non è terminata in tempo.".into());
                    }
                    std::thread::sleep(Duration::from_millis(750));
                    job = self.json("GET", &format!("/api/build/status?id={id}"), Some(token), None, QUICK)?;
                }
                if job["status"] != "complete" {
                    let reason = job["error"]["message"].as_str().unwrap_or("Generazione SolidCraft non riuscita.");
                    return Err(reason.to_string());
                }
                let step = destination.with_extension("step");
                self.download(&job["download"]["native"], destination)?;
                self.download(&job["download"]["step"], &step)?;
                Ok(Exported {
                    kind,
                    files: vec![destination.to_path_buf(), step],
                    count: job["body_count"].as_u64(),
                    version: None,
                })
            }
        }
    }
}

/// The bundled host: located, started and stopped by the application.
pub struct HostService {
    pub paths: Result<AppPaths, String>,
    pub runtime: Result<Runtime, String>,
    supervisor: Option<Supervisor>,
}

impl HostService {
    /// `wake` is called on every state change, so the window can redraw.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let paths = AppPaths::resolve();
        let runtime = Runtime::locate();
        let listener: Listener = std::sync::Arc::new(move |_| wake());
        let supervisor =
            paths.as_ref().ok().map(|paths| Supervisor::new(paths.host_log(), Timing::default(), listener));
        Self { paths, runtime, supervisor }
    }

    pub fn start(&self) {
        if let (Some(supervisor), Ok(runtime), Ok(paths)) = (&self.supervisor, &self.runtime, &self.paths) {
            let arguments = runtime.launcher_arguments("serve", paths);
            supervisor.start(&HostCommand { program: runtime.python.clone(), arguments });
        }
    }

    pub fn stop(&self) {
        if let Some(supervisor) = &self.supervisor {
            supervisor.stop();
        }
    }

    pub fn state(&self) -> HostState {
        let unavailable =
            |message: &String| HostState::Failed { code: "runtime_missing".into(), message: message.clone() };
        match (&self.paths, &self.runtime, &self.supervisor) {
            (Err(message), _, _) | (_, Err(message), _) => unavailable(message),
            (_, _, Some(supervisor)) => supervisor.state(),
            _ => HostState::Stopped,
        }
    }

    /// A client for the running host, or why there is none, in the interface language.
    pub fn client(&self, tr: &I18n) -> Result<Client, String> {
        match self.state() {
            HostState::Ready(ready) => Ok(Client::new(&ready)),
            HostState::Starting => Err(tr.t("desktop.host.starting")),
            HostState::Failed { message, .. } => Err(tr.f("desktop.host.failed", &[("message", &message)])),
            HostState::Stopped => Err(tr.t("desktop.host.stopped")),
        }
    }

    /// Ask the runtime which CAD programs it can really use (blocking).
    pub fn probe(&self) -> Result<Value, String> {
        let runtime = self.runtime.as_ref().map_err(Clone::clone)?;
        let paths = self.paths.as_ref().map_err(Clone::clone)?;
        let mut command = std::process::Command::new(&runtime.python);
        command
            .args(runtime.launcher_arguments("probe", paths))
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // no console window
        }
        let output = command.output().map_err(|error| error.to_string())?;
        let text = String::from_utf8_lossy(&output.stdout);
        serde_json::from_str(text.lines().last().unwrap_or_default())
            .map_err(|_| "The runtime check returned no report.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// A stand-in host: answers each connection with the next scripted response.
    fn serve(responses: Vec<(u16, &'static str, Vec<u8>)>) -> (u16, mpsc::Receiver<String>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            for (status, media, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut received = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let count = stream.read(&mut buffer).unwrap();
                    received.extend_from_slice(&buffer[..count]);
                    let text = String::from_utf8_lossy(&received).to_string();
                    let Some(end) = text.find("\r\n\r\n") else { continue };
                    let length = text[..end]
                        .lines()
                        .find_map(|line| line.strip_prefix("Content-Length: "))
                        .map_or(0, |value| value.parse::<usize>().unwrap());
                    if received.len() >= end + 4 + length {
                        sender.send(text).unwrap();
                        break;
                    }
                }
                let head =
                    format!("HTTP/1.0 {status} X\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        (port, receiver)
    }

    fn client(port: u16) -> Client {
        Client { port, session_header: "X-BikeCraft-Desktop-Session".into(), session_key: "launch-secret".into() }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("bikecraft-service-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn sends_host_session_and_body_and_reads_the_whole_response() {
        let (port, seen) = serve(vec![(200, "application/json", br#"{"ok":true}"#.to_vec())]);
        let headers = [("X-BikeCraft-Desktop-Session", "k")];
        let response = request(port, "POST", "/api/preview", &headers, Some(b"{\"a\":1}"), QUICK).unwrap();
        assert_eq!(response, Response { status: 200, body: br#"{"ok":true}"#.to_vec() });
        let sent = seen.recv().unwrap();
        assert!(sent.starts_with("POST /api/preview HTTP/1.0\r\n"), "{sent}");
        assert!(sent.contains(&format!("Host: 127.0.0.1:{port}\r\n")));
        assert!(sent.contains("X-BikeCraft-Desktop-Session: k\r\n") && sent.contains("Content-Length: 7\r\n"));
        assert!(sent.ends_with("\r\n\r\n{\"a\":1}"));
    }

    #[test]
    fn refuses_unsafe_paths_and_broken_responses() {
        for path in ["api/project", "/a b", "/a\r\nX-Injected: 1", "http://example.com/"] {
            assert!(request(1, "GET", path, &[], None, QUICK).is_err(), "{path}");
        }
        assert!(parse_response(b"HTTP/1.0 200 OK\r\nContent-Length: 10\r\n\r\nshort")
            .unwrap_err()
            .contains("incompleta"));
        assert!(parse_response(b"SSH-2.0 hello\r\n\r\n").is_err());
        assert!(parse_response(b"no header end").is_err());
        assert_eq!(parse_response(b"HTTP/1.0 404 Not Found\r\n\r\n").unwrap().status, 404);
    }

    #[test]
    fn a_direct_step_export_uses_the_session_the_token_and_the_reported_link() {
        let project = br#"{"token":"studio-token","core":{"contract_version":1}}"#.to_vec();
        let built = br#"{"download":"/download/abc/step-ocp","solid_count":9,"ocp_version":"8.0"}"#.to_vec();
        let (port, seen) = serve(vec![
            (200, "application/json", project),
            (200, "application/json", built),
            (200, "application/octet-stream", b"ISO-10303-21;".to_vec()),
        ]);
        let folder = folder("step");
        let destination = folder.join("telaio.step");
        let exported = client(port).export(ExportKind::StepDirect, &json!({"geometry": {}}), &destination).unwrap();
        assert_eq!(exported.files, vec![destination.clone()]);
        assert_eq!((exported.count, exported.version.as_deref()), (Some(9), Some("8.0")));
        assert!(exported.summary(&crate::i18n::I18n::new("it")).contains("9 solidi"));
        assert_eq!(std::fs::read(&destination).unwrap(), b"ISO-10303-21;");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "no partial file is left behind");

        let bootstrap = seen.recv().unwrap();
        assert!(
            bootstrap.starts_with("GET /api/project ")
                && bootstrap.contains("X-BikeCraft-Desktop-Session: launch-secret")
        );
        assert!(!bootstrap.contains("X-BikeCraft-Token"));
        let build = seen.recv().unwrap();
        assert!(build.starts_with("POST /api/step-build ") && build.contains("X-BikeCraft-Token: studio-token"));
        assert!(build.contains(r#""core":{"contract_version":1}"#) && build.contains(r#""document":{"geometry":{}}"#));
        let download = seen.recv().unwrap();
        assert!(download.starts_with("GET /download/abc/step-ocp ") && download.contains("launch-secret"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_refusal_from_the_host_is_shown_in_its_words_and_writes_nothing() {
        let project = br#"{"token":"t","core":{}}"#.to_vec();
        let refusal = r#"{"code":"freecad_unavailable","error":"FreeCAD non disponibile. Controlla installazione e configurazione."}"#;
        let (port, _seen) = serve(vec![(200, "application/json", project), (503, "application/json", refusal.into())]);
        let folder = folder("refusal");
        let error = client(port).export(ExportKind::FreeCad, &json!({}), &folder.join("telaio.FCStd")).unwrap_err();
        assert_eq!(error, "FreeCAD non disponibile. Controlla installazione e configurazione.");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_solidcraft_job_is_followed_to_its_verified_files() {
        let json = |text: &str| (200, "application/json", text.as_bytes().to_vec());
        let (port, seen) = serve(vec![
            json(r#"{"token":"t","core":{}}"#),
            json(r#"{"job_id":"0123456789abcdef0123456789abcdef","status":"queued"}"#),
            json(
                r#"{"job_id":"0123456789abcdef0123456789abcdef","status":"complete","body_count":10,"download":{"native":"/download/x/native","step":"/download/x/step"}}"#,
            ),
            (200, "application/octet-stream", b"native".to_vec()),
            (200, "application/octet-stream", b"step".to_vec()),
        ]);
        let folder = folder("solidcraft");
        let destination = folder.join("telaio.solidcraft");
        let exported = client(port)
            .export_solidcraft_with_miters(&json!({"snapshot":7}), &["top_head".into()], &destination)
            .unwrap();
        assert_eq!(exported.files, vec![destination.clone(), folder.join("telaio.step")]);
        assert_eq!(std::fs::read(&destination).unwrap(), b"native");
        assert_eq!(std::fs::read(folder.join("telaio.step")).unwrap(), b"step");
        let requests: Vec<String> = seen.iter().take(5).collect();
        assert!(requests[1].starts_with("POST /api/build/start "));
        let body: Value = serde_json::from_str(requests[1].split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["document"], json!({"snapshot":7}));
        assert_eq!(body["miter_joints"], json!(["top_head"]));
        assert!(requests[2].starts_with("GET /api/build/status?id=0123456789abcdef0123456789abcdef "));
        assert!(requests[2].contains("X-BikeCraft-Token: t"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_failed_job_reports_the_reason() {
        let json = |text: &str| (200, "application/json", text.as_bytes().to_vec());
        let (port, _seen) = serve(vec![
            json(r#"{"token":"t","core":{}}"#),
            json(
                r#"{"job_id":"0123456789abcdef0123456789abcdef","status":"failed","error":{"code":"backend","message":"SolidCraft CLI non trovata."}}"#,
            ),
        ]);
        let folder = folder("failed");
        let error = client(port).export(ExportKind::SolidCraft, &json!({}), &folder.join("t.solidcraft")).unwrap_err();
        assert_eq!(error, "SolidCraft CLI non trovata.");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
