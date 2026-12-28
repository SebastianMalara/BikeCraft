//! Persistent CAD build jobs (#364) through the real MCP server and detached
//! `cad-worker` processes: start, idempotent restart, cancel, retry, a killed
//! worker, the artifact hash check, the build timeout and two servers on one
//! output root. With the `worker-hold` feature, `BIKECRAFT_CAD_WORKER_HOLD`
//! holds workers at a stage while a marker file exists. Run in the local CAD
//! gate.
#![cfg(all(feature = "worker-hold", unix))]

use std::{
    ffi::OsStr,
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Server {
    fn start(allow: Option<&Path>, output_dir: &Path) -> Self {
        Self::with_env(allow, output_dir, &[])
    }

    fn with_env(allow: Option<&Path>, output_dir: &Path, env: &[(&str, &OsStr)]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bikecraft"));
        command.arg("mcp");
        if let Some(allow) = allow {
            command.arg("--allow-path").arg(allow);
        }
        command
            .env_remove("BIKECRAFT_BUILD_TIMEOUT_SECONDS")
            .env_remove("BIKECRAFT_CAD_WORKER_HOLD");
        for (key, value) in env {
            command.env(key, value);
        }
        let mut child = command
            .env("BIKECRAFT_OUTPUT_DIR", output_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut server = Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            id: 0,
        };
        server.request(
            "initialize",
            json!({"protocolVersion":"2025-11-25","capabilities":{},
            "clientInfo":{"name":"cad jobs test","version":"1"}}),
        );
        writeln!(
            server.input,
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )
        .unwrap();
        server
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let request = json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params});
        writeln!(self.input, "{request}").unwrap();
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "server closed"
            );
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == self.id {
                return reply["result"].clone();
            }
        }
    }

    /// The tool's JSON result, or its error text.
    fn call(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let result = self.request("tools/call", json!({"name":name,"arguments":arguments}));
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        if result["isError"] == true {
            Err(text)
        } else {
            Ok(result
                .get("structuredContent")
                .cloned()
                .unwrap_or_else(|| serde_json::from_str(&text).unwrap()))
        }
    }

    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        self.call(name, arguments)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    fn wait_within(&mut self, id: &str, seconds: u64, until: impl Fn(&str) -> bool) -> Value {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            let job = self.ok("build_job_status", json!({"job_id": id}));
            if until(job["status"].as_str().unwrap()) {
                return job;
            }
            assert!(Instant::now() < deadline, "job stuck: {job}");
            sleep(Duration::from_millis(20));
        }
    }

    fn finish(&mut self, id: &str) -> Value {
        self.finish_within(id, 900)
    }

    fn finish_within(&mut self, id: &str, seconds: u64) -> Value {
        self.wait_within(id, seconds, |status| {
            matches!(status, "complete" | "failed" | "cancelled" | "interrupted")
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn example(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Every artifact matches the manifest, and the manifest is bound to the job.
fn check_bundle(job: &Value) -> PathBuf {
    assert_eq!(job["status"], "complete", "{job}");
    let folder = PathBuf::from(job["result"]["directory"].as_str().unwrap());
    assert_eq!(
        folder.file_name().unwrap().to_str().unwrap(),
        format!("attempt-{:04}", job["attempt"].as_u64().unwrap())
    );
    let raw = std::fs::read(folder.join("manifest.json")).unwrap();
    assert_eq!(job["manifest_sha256"], sha256(&raw));
    let manifest: Value = serde_json::from_slice(&raw).unwrap();
    for key in ["job_id", "attempt", "input_sha256", "identity"] {
        assert_eq!(manifest[key], job[key], "{key}");
    }
    assert_eq!(manifest["kind"], job["kind"]);
    let artifacts = manifest["artifacts"].as_object().unwrap();
    assert_eq!(artifacts.len(), 4);
    for (name, record) in artifacts {
        let bytes = std::fs::read(folder.join(name)).unwrap();
        assert_eq!(record["sha256"], sha256(&bytes), "{name}");
        assert_eq!(record["bytes"], bytes.len(), "{name}");
    }
    let request = std::fs::read(folder.parent().unwrap().join("request.json")).unwrap();
    assert_eq!(job["input_sha256"], sha256(&request));
    let step = std::fs::read_to_string(folder.join("frame.step")).unwrap();
    assert!(step.starts_with("ISO-10303-21;"));
    assert!(step
        .to_ascii_uppercase()
        .contains("SI_UNIT(.MILLI.,.METRE.)"));
    folder
}

fn signal(name: &str, pid: &str) {
    assert!(Command::new("kill")
        .args([&format!("-{name}"), pid])
        .status()
        .unwrap()
        .success());
}

fn alive(pid: u64) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

fn exits(job: &Value) {
    let pid = job["worker_pid"].as_u64().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(pid) && Instant::now() < deadline {
        sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "the worker exits: {job}");
}

fn code(job: &Value) -> (&str, &str) {
    (
        job["status"].as_str().unwrap(),
        job["error"]["code"].as_str().unwrap_or_default(),
    )
}

/// Whether attempt `attempt` has staged its files in the job folder.
fn staged(job: &Path, attempt: u64) -> bool {
    let prefix = format!(".attempt-{attempt:04}-");
    fs::read_dir(job).unwrap().any(|entry| {
        let entry = entry.unwrap();
        entry.file_name().to_string_lossy().starts_with(&prefix)
            && entry.path().join("manifest.json").exists()
    })
}

fn wait_staged(job: &Path, attempt: u64) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !staged(job, attempt) {
        assert!(Instant::now() < deadline, "attempt {attempt} never staged");
        sleep(Duration::from_millis(20));
    }
}

/// Wait until a worker is held at `stage`.
fn reached(folder: &Path, stage: &str) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !folder.join(format!("{stage}.reached")).exists() {
        assert!(Instant::now() < deadline, "no worker reached {stage}");
        sleep(Duration::from_millis(20));
    }
}

/// A marker that holds workers at `stage` until it is removed.
fn hold(folder: &Path, stage: &str) -> PathBuf {
    let marker = folder.join(stage);
    fs::write(&marker, b"").unwrap();
    marker
}

#[test]
fn job_lifecycle_through_mcp_and_detached_workers() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("output");
    let frame = example("albarda-custom-m.json");

    // Writes need --allow-path, and nothing is created without it.
    let mut denied = Server::start(None, &output);
    let refusal = denied
        .call("build_job_start", json!({"document": frame}))
        .unwrap_err();
    assert!(refusal.contains("--allow-path"), "{refusal}");
    assert!(!output.exists());
    drop(denied);

    let mut mcp = Server::start(Some(temp.path()), &output);
    let refusal = mcp
        .call(
            "build_job_start",
            json!({"document": frame, "source_job_id": "0".repeat(32)}),
        )
        .unwrap_err();
    assert!(refusal.contains("source_job_id is retired"), "{refusal}");
    let refusal = mcp
        .call("build_job_start", json!({"document": {"kind": "beam"}}))
        .unwrap_err();
    assert!(refusal.contains("rejected"), "{refusal}");
    // Refused builds and job lookups create no folders.
    let deep = temp.path().join("refused/deep");
    let refusal = mcp
        .call(
            "document_build",
            json!({"document": {"assembly_version": 1}, "output_dir": deep}),
        )
        .unwrap_err();
    assert!(refusal.contains("rejected"), "{refusal}");
    for name in ["build_job_status", "build_job_bodies", "build_job_retry"] {
        let refusal = mcp
            .call(name, json!({"job_id": "0".repeat(32)}))
            .unwrap_err();
        assert!(refusal.contains("No build job"), "{name}: {refusal}");
    }
    assert!(mcp
        .call("tandem_document_build", json!({"study": {}}))
        .is_err());
    assert!(!output.exists() && !temp.path().join("refused").exists());

    // Start, then an idempotent restart while the worker runs.
    let started = mcp.ok(
        "build_job_start",
        json!({"document": frame, "idempotency_key": "albarda-1"}),
    );
    let id = started["job_id"].as_str().unwrap().to_owned();
    let busy = mcp
        .call("build_job_retry", json!({"job_id": id}))
        .unwrap_err();
    assert!(busy.contains("still running"), "{busy}");
    assert_eq!(id, sha256(b"albarda-1")[..32]);
    assert_eq!(
        (started["status"].as_str(), started["attempt"].as_u64()),
        (Some("queued"), Some(1))
    );
    let again = mcp.ok(
        "build_job_start",
        json!({"document": frame, "idempotency_key": "albarda-1"}),
    );
    assert_eq!(
        (&again["job_id"], &again["created_at"]),
        (&started["job_id"], &started["created_at"])
    );
    let conflict = mcp
        .call(
            "build_job_start",
            json!({"document": frame, "idempotency_key": "albarda-1", "cope_tube_ends": true}),
        )
        .unwrap_err();
    assert!(conflict.contains("different request"), "{conflict}");

    let job = mcp.finish(&id);
    let folder = check_bundle(&job);
    let bodies = mcp.ok("build_job_bodies", json!({"job_id": id}))["result"].clone();
    assert_eq!(bodies, job["result"]["bodies"]);
    let body = bodies[0].as_str().unwrap();
    let exported = mcp.ok("build_job_body_step", json!({"job_id": id, "body": body}));
    assert_eq!(exported["filename"], format!("{body}.step"));
    let step = String::from_utf8(
        STANDARD
            .decode(exported["content_base64"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(step.starts_with("ISO-10303-21;") && step.contains("SI_UNIT(.MILLI.,.METRE.)"));
    let missing = mcp
        .call(
            "build_job_body_step",
            json!({"job_id": id, "body": "no_such_body"}),
        )
        .unwrap_err();
    assert!(missing.contains("no verified body"), "{missing}");
    // A restart of a complete job returns it; so does a retry.
    assert_eq!(
        mcp.ok(
            "build_job_start",
            json!({"document": frame, "idempotency_key": "albarda-1"})
        )["status"],
        "complete"
    );
    assert_eq!(
        mcp.ok("build_job_retry", json!({"job_id": id}))["attempt"],
        1
    );

    // The hash check: a changed artifact fails the job and hides its bodies.
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(folder.join("frame.step"))
        .unwrap();
    file.write_all(b"\n").unwrap();
    drop(file);
    let corrupt = mcp.ok("build_job_status", json!({"job_id": id}));
    assert_eq!(
        (
            corrupt["status"].as_str(),
            corrupt["error"]["code"].as_str()
        ),
        (Some("failed"), Some("artifact_corrupt"))
    );
    assert!(mcp
        .call("build_job_bodies", json!({"job_id": id}))
        .unwrap_err()
        .contains("no complete"));
    let retried = mcp.ok("build_job_retry", json!({"job_id": id}));
    assert_eq!(retried["attempt"], 2);
    let job = mcp.finish(&id);
    assert_ne!(check_bundle(&job), folder);
    assert!(folder.exists(), "earlier attempts stay for diagnosis");

    // A worker killed mid-build is reported as interrupted; a retry completes the job.
    // Builds are quick, so freeze the worker and kill it only if it is still running.
    let assembly = example("albarda-custom-assembly.json");
    let killed = (0..20)
        .find_map(|_| {
            let started = mcp.ok("build_job_start", json!({"document": assembly}));
            let id = started["job_id"].as_str().unwrap().to_owned();
            let record = output.join("jobs").join(&id).join("job.json");
            let read =
                || serde_json::from_slice::<Value>(&std::fs::read(&record).unwrap()).unwrap();
            let deadline = Instant::now() + Duration::from_secs(60);
            while read()["status"] == "queued" && Instant::now() < deadline {
                sleep(Duration::from_millis(1));
            }
            let pid = started["worker_pid"].as_u64().unwrap().to_string();
            signal("STOP", &pid);
            if read()["status"] != "running" {
                signal("CONT", &pid);
                mcp.finish(&id);
                return None;
            }
            signal("KILL", &pid);
            Some(id)
        })
        .expect("a worker caught mid-build");
    let interrupted = mcp.finish(&killed);
    assert_eq!(
        (
            interrupted["status"].as_str(),
            interrupted["error"]["code"].as_str()
        ),
        (Some("interrupted"), Some("worker_interrupted")),
        "{interrupted}"
    );
    assert!(interrupted["result"].is_null());
    assert_eq!(
        mcp.ok("build_job_retry", json!({"job_id": killed}))["attempt"],
        2
    );
    check_bundle(&mcp.finish(&killed));

    // Cancel: the worker stops, nothing is published, and a retry starts again.
    let started = mcp.ok("build_job_start", json!({"document": assembly}));
    let cancelled = started["job_id"].as_str().unwrap().to_owned();
    assert_eq!(
        mcp.ok("build_job_cancel", json!({"job_id": cancelled}))["status"],
        "cancelling"
    );
    let job = mcp.finish(&cancelled);
    assert_eq!(
        (job["status"].as_str(), job["error"]["code"].as_str()),
        (Some("cancelled"), Some("cancelled"))
    );
    let jobs = output.join("jobs").join(&cancelled);
    assert!(!jobs.join("attempt-0001").exists());
    let retried = mcp.ok("build_job_retry", json!({"job_id": cancelled}));
    assert_eq!(retried["attempt"], 2);
    assert_eq!(
        mcp.ok("build_job_cancel", json!({"job_id": cancelled}))["status"],
        "cancelling"
    );
    assert_eq!(mcp.finish(&cancelled)["status"], "cancelled");
    let pid = retried["worker_pid"].as_u64().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(pid) && Instant::now() < deadline {
        sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "the cancelled worker exits");
    assert!(!jobs.join("attempt-0002").exists());
}

#[test]
fn study_jobs_build_tandem_and_cargo_documents() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("output");
    let mut mcp = Server::start(Some(temp.path()), &output);
    let tandem = mcp.ok(
        "tandem_document_build",
        json!({"study": example("tandem-study-document.json")}),
    );
    let cargo = mcp.ok(
        "bakfiets_document_build",
        json!({"study": example("bakfiets-study-document.json")}),
    );
    let inline = mcp.ok(
        "build_job_start",
        json!({
            "document": example("tandem-reference-frame.json"),
            "study": {"kind": "tandem", "configuration": example("tandem-two-station-study.json")},
        }),
    );
    let refusal = mcp
        .call(
            "build_job_start",
            json!({
                "document": example("tandem-reference-frame.json"),
                "study": {"kind": "tandem", "handlebar_deg": 3},
            }),
        )
        .unwrap_err();
    assert!(
        refusal.contains("takes only kind, configuration"),
        "{refusal}"
    );
    for (job, kind) in [(tandem, "tandem"), (cargo, "bakfiets"), (inline, "tandem")] {
        let job = mcp.finish(job["job_id"].as_str().unwrap());
        assert_eq!(job["kind"], kind);
        check_bundle(&job);
        assert!(job["result"]["body_count"].as_u64().unwrap() > 0);
        let document: Value = serde_json::from_slice(
            &std::fs::read(
                Path::new(job["result"]["directory"].as_str().unwrap()).join("document.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(document["kind"], kind, "the saved study document is built");
    }
}

#[test]
fn cancel_during_kernel_step_write_ends_the_worker_without_publishing() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("output");
    let holds = temp.path().join("holds");
    fs::create_dir(&holds).unwrap();
    let marker = hold(&holds, "step-write");
    let mut mcp = Server::with_env(
        Some(temp.path()),
        &output,
        &[("BIKECRAFT_CAD_WORKER_HOLD", holds.as_os_str())],
    );
    let started = mcp.ok("build_job_start", json!({"document": example("albarda-custom-m.json")}));
    let id = started["job_id"].as_str().unwrap();
    reached(&holds, "step-write");
    assert_eq!(mcp.ok("build_job_status", json!({"job_id": id}))["status"], "running");
    assert_eq!(mcp.ok("build_job_cancel", json!({"job_id": id}))["status"], "cancelling");
    assert_eq!(code(&mcp.finish_within(id, 15)), ("cancelled", "cancelled"));
    exits(&started);
    assert!(marker.exists(), "cancellation never released the STEP writer");
    let folder = output.join("jobs").join(id);
    assert!(!folder.join("attempt-0001").exists());
    assert!(!staged(&folder, 1));
}

#[test]
fn a_running_build_stops_at_its_timeout() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("output");
    let holds = temp.path().join("holds");
    fs::create_dir(&holds).unwrap();
    hold(&holds, "build");
    let mut mcp = Server::with_env(
        Some(temp.path()),
        &output,
        &[
            ("BIKECRAFT_CAD_WORKER_HOLD", holds.as_os_str()),
            ("BIKECRAFT_BUILD_TIMEOUT_SECONDS", OsStr::new("2")),
        ],
    );
    let started = mcp.ok("build_job_start", json!({"document": example("albarda-custom-m.json")}));
    let id = started["job_id"].as_str().unwrap();
    assert_eq!(started["timeout_seconds"], 2.0);
    // The worker is inside the native build, after the STEP export.
    reached(&holds, "build");
    assert_eq!(mcp.ok("build_job_status", json!({"job_id": id}))["status"], "running");
    let running = Instant::now();
    let job = mcp.finish_within(id, 30);
    assert_eq!(code(&job), ("failed", "timeout"), "{job}");
    assert!(running.elapsed() < Duration::from_secs(12), "{:?}", running.elapsed());
    exits(&started);
    assert!(!output.join("jobs").join(id).join("attempt-0001").exists());
}

#[test]
fn two_servers_share_one_output_root() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("output");
    let holds = temp.path().join("holds");
    fs::create_dir(&holds).unwrap();
    let build = hold(&holds, "build");
    let env = &[("BIKECRAFT_CAD_WORKER_HOLD", holds.as_os_str())];
    let mut a = Server::with_env(Some(temp.path()), &output, env);
    let mut b = Server::with_env(Some(temp.path()), &output, env);
    let frame = json!({"document": example("albarda-custom-m.json"), "idempotency_key": "shared"});

    // The same key from both servers at once admits one job and one worker.
    let (from_a, from_b) = std::thread::scope(|scope| {
        let first = scope.spawn(|| a.ok("build_job_start", frame.clone()));
        let second = scope.spawn(|| b.ok("build_job_start", frame.clone()));
        (first.join().unwrap(), second.join().unwrap())
    });
    for key in ["job_id", "created_at", "attempt", "worker_pid"] {
        assert_eq!(from_a[key], from_b[key], "{key}");
    }
    let id = from_a["job_id"].as_str().unwrap();

    // One server cancels the build the other started, while it runs.
    reached(&holds, "build");
    assert_eq!(a.ok("build_job_status", json!({"job_id": id}))["status"], "running");
    assert_eq!(b.ok("build_job_cancel", json!({"job_id": id}))["status"], "cancelling");
    assert_eq!(code(&a.finish_within(id, 30)), ("cancelled", "cancelled"));
    exits(&from_a);
    assert!(!output.join("jobs").join(id).join("attempt-0001").exists());

    // Retries from both at once start exactly one next attempt.
    let (retry_a, retry_b) = std::thread::scope(|scope| {
        let first = scope.spawn(|| a.call("build_job_retry", json!({"job_id": id})));
        let second = scope.spawn(|| b.call("build_job_retry", json!({"job_id": id})));
        (first.join().unwrap(), second.join().unwrap())
    });
    let (retried, refused) = match (retry_a, retry_b) {
        (Ok(job), Err(refusal)) | (Err(refusal), Ok(job)) => (job, refusal),
        other => panic!("one retry must win: {other:?}"),
    };
    assert_eq!(retried["attempt"], 2);
    assert!(refused.contains("still running"), "{refused}");
    fs::remove_file(build).unwrap();
    check_bundle(&b.finish(id));
    assert_eq!(a.ok("build_job_status", json!({"job_id": id}))["attempt"], 2);
}

#[test]
fn publication_keeps_the_deadline_and_never_blocks_cancel() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("output");
    let holds = temp.path().join("holds");
    fs::create_dir(&holds).unwrap();
    // Publication stalls after the files are staged, before they are committed.
    let publish = hold(&holds, "publish");
    let mut mcp = Server::with_env(
        Some(temp.path()),
        &output,
        &[
            ("BIKECRAFT_CAD_WORKER_HOLD", holds.as_os_str()),
            ("BIKECRAFT_BUILD_TIMEOUT_SECONDS", OsStr::new("10")),
        ],
    );
    let started = mcp.ok("build_job_start", json!({"document": example("albarda-custom-m.json")}));
    let id = started["job_id"].as_str().unwrap();
    let job_dir = output.join("jobs").join(id);

    // Status and cancel answer at once while publication stalls.
    wait_staged(&job_dir, 1);
    let asked = Instant::now();
    assert_eq!(mcp.ok("build_job_status", json!({"job_id": id}))["status"], "running");
    assert_eq!(mcp.ok("build_job_cancel", json!({"job_id": id}))["status"], "cancelling");
    assert!(asked.elapsed() < Duration::from_secs(2), "{:?}", asked.elapsed());
    assert_eq!(code(&mcp.finish_within(id, 10)), ("cancelled", "cancelled"));
    exits(&started);
    assert!(!job_dir.join("attempt-0001").exists());

    // The deadline holds during publication.
    let retried = mcp.ok("build_job_retry", json!({"job_id": id}));
    let at = Instant::now();
    let job = mcp.finish_within(id, 40);
    assert_eq!(code(&job), ("failed", "timeout"), "{job}");
    assert!(at.elapsed() < Duration::from_secs(20), "{:?}", at.elapsed());
    assert!(staged(&job_dir, 2), "the timeout came during publication");
    exits(&retried);
    assert!(!job_dir.join("attempt-0002").exists());

    // A worker killed during publication leaves only its unread staging folder.
    let retried = mcp.ok("build_job_retry", json!({"job_id": id}));
    wait_staged(&job_dir, 3);
    signal("KILL", &retried["worker_pid"].to_string());
    let job = mcp.finish_within(id, 30);
    assert_eq!(code(&job), ("interrupted", "worker_interrupted"), "{job}");
    assert!(!job_dir.join("attempt-0003").exists());
    fs::remove_file(publish).unwrap();
    assert_eq!(mcp.ok("build_job_retry", json!({"job_id": id}))["attempt"], 4);
    check_bundle(&mcp.finish(id));
}
