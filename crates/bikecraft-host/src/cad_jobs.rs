//! Persistent CAD build jobs (#364): one folder per job under an authorised
//! output root, built by a detached worker process with the shared STEP build
//! of [crate::cad_build].
//!
//! `jobs/<id>/` holds `request.json` (what to build), `job.json` (state, request
//! hash, engine and catalog identity, manifest hash), `worker.lock` (held by the
//! worker while it lives), `worker.log`, a `cancel` marker while a cancellation
//! is pending, and one `attempt-NNNN/` folder per published attempt: the build
//! bundle with a manifest bound to the job, attempt and request hash. A complete
//! job is reported complete only while its files still match those hashes. A
//! worker stopped while publishing can leave a `.attempt-NNNN-*` staging folder:
//! nothing reads it, and each attempt stages under a new name.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use bikecraft_core::Resources;
use cap_std::fs::{Dir, OpenOptions};
use serde_json::{json, Value};

use crate::{
    cad_build::{bundle, Bundle, OutputDirectory, BUNDLE_FILES},
    json::sha256_hex,
    store::{DirectoryFiles, Store},
    HostError,
};

/// The longest build a job may run, in seconds.
pub const TIMEOUT_SECONDS: f64 = 300.0;
/// How long a queued job may wait for its worker to take `worker.lock`.
const STARTING_SECONDS: f64 = 20.0;
const TERMINAL: [&str; 4] = ["complete", "failed", "cancelled", "interrupted"];

/// Starts `bikecraft cad-worker <job folder> --attempt N` detached, with its
/// output going to the given log file and the authorised `jobs` folder (the
/// last file) as its standard input, and returns its process ID. The worker
/// works through that handle and never reopens the output path.
pub type Spawn<'a> = dyn Fn(&Path, u64, fs::File, fs::File) -> io::Result<u32> + 'a;

fn refused(key: &str, message: &str) -> HostError {
    HostError::new(key, message)
}

fn not_found() -> HostError {
    refused("job_not_found", "No build job with that ID.")
}

fn storage(_: impl std::fmt::Debug) -> HostError {
    refused(
        "job_storage",
        "Could not read or write the job files. Check the output directory and try again.",
    )
}

/// Test barrier, built only with the `worker-hold` feature for the job
/// integration tests: with `BIKECRAFT_CAD_WORKER_HOLD` naming a folder and a
/// file `stage` in it, the worker writes `stage.reached` and waits while that
/// file exists. Without the feature the variable is ignored.
#[cfg(feature = "worker-hold")]
pub(crate) fn hold(stage: &str) {
    if let Some(folder) = std::env::var_os("BIKECRAFT_CAD_WORKER_HOLD") {
        let folder = Path::new(&folder);
        let marker = folder.join(stage);
        if marker.exists() {
            let _ = fs::write(folder.join(format!("{stage}.reached")), b"");
        }
        while marker.exists() {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(not(feature = "worker-hold"))]
pub(crate) fn hold(_: &str) {}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |time| time.as_secs_f64())
}

fn random_hex() -> Result<String, HostError> {
    let mut random = [0; 32];
    getrandom::getrandom(&mut random).map_err(storage)?;
    Ok(sha256_hex(&random))
}

fn attempt_folder(attempt: u64) -> String {
    format!("attempt-{attempt:04}")
}

fn text(value: &Value) -> String {
    format!(
        "{}\n",
        serde_json::to_string_pretty(value).expect("JSON value")
    )
}

fn set(job: &mut Value, status: &str, error: Option<(&str, &str)>) {
    job["status"] = json!(status);
    job["error"] = error.map_or(
        Value::Null,
        |(code, message)| json!({"code": code, "message": message}),
    );
    if status != "complete" {
        job["result"] = Value::Null;
    }
}

/// The public reason a build failed; core and file details stay in the log.
fn failure(error: &HostError) -> (&'static str, &'static str) {
    match error.key.as_str() {
        "geometry_error" => (
            "geometry_error",
            "The geometry could not be resolved. Check the dimensions and component choices.",
        ),
        "build_failed" => (
            "validation_failed",
            "The STEP export did not pass validation.",
        ),
        "publish_failed" => (
            "publish_failed",
            "Could not write the build files. Check the output directory and retry.",
        ),
        _ => (
            "build_failed",
            "The native core rejected the build. Check the document and retry.",
        ),
    }
}

/// The `jobs` folder of an output root.
pub struct Jobs {
    dir: Dir,
    path: PathBuf,
}

impl Jobs {
    /// The existing `jobs` folder of an output root, for looking jobs up.
    pub fn existing(root: &OutputDirectory) -> Result<Self, HostError> {
        Ok(Self {
            dir: root.dir.open_dir("jobs").map_err(|_| not_found())?,
            path: root.path.join("jobs"),
        })
    }

    /// The `jobs` folder under an authorised output root, created when missing.
    pub fn open(root: &OutputDirectory) -> Result<Self, HostError> {
        root.dir.create_dir_all("jobs").map_err(storage)?;
        Ok(Self {
            dir: root.dir.open_dir("jobs").map_err(storage)?,
            path: root.path.join("jobs"),
        })
    }

    /// Serialises job changes between the server and its workers.
    fn lock(&self) -> Result<fs::File, HostError> {
        // Create the lock file exclusively, and open the existing one when another server
        // made it first. A plain create-or-open (`O_CREAT` without `O_EXCL`) of a name that
        // several servers create at once can fail with `ENOENT` on macOS, even through a
        // raw `openat`; the exclusive create does not, and nothing removes `.lock`.
        let mut create = OpenOptions::new();
        create.write(true).create_new(true);
        let file = match self.dir.open_with(".lock", &create) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                self.dir.open_with(".lock", OpenOptions::new().write(true))
            }
            result => result,
        }
        .map_err(storage)?
        .into_std();
        file.lock().map_err(storage)?;
        Ok(file)
    }

    fn folder(&self, id: &str) -> Result<Dir, HostError> {
        let valid = id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !valid {
            return Err(not_found());
        }
        self.dir.open_dir(id).map_err(|_| not_found())
    }

    /// The job as stored, with a dead worker reported as `interrupted` and a
    /// complete job whose files changed reported as `failed`.
    fn refresh(&self, folder: &Dir) -> Result<Value, HostError> {
        let mut job = load(folder)?;
        let status = job["status"].as_str().unwrap_or_default().to_owned();
        if matches!(status.as_str(), "queued" | "running" | "cancelling") && !worker_alive(folder) {
            let waited = now() - job["updated_at"].as_f64().unwrap_or(0.0);
            if status == "cancelling" {
                set(
                    &mut job,
                    "cancelled",
                    Some(("cancelled", "The build was cancelled.")),
                );
                save(folder, &mut job)?;
            } else if status == "running" || waited >= STARTING_SECONDS {
                set(
                    &mut job,
                    "interrupted",
                    Some((
                        "worker_interrupted",
                        "The worker stopped before the build finished. Retry the job.",
                    )),
                );
                save(folder, &mut job)?;
            }
        }
        if job["status"] == "complete" && !verified(folder, &job) {
            set(
                &mut job,
                "failed",
                Some((
                    "artifact_corrupt",
                    "The build files no longer match their recorded hashes.",
                )),
            );
            save(folder, &mut job)?;
        }
        Ok(job)
    }

    /// Admit a build of `payload` (a `project.cad_plan` request whose `document`
    /// becomes `document.json`). With `key` the job ID is derived from it, and
    /// the same request, engine and timeout return the existing job unchanged.
    pub fn start(
        &self,
        kind: &str,
        payload: Value,
        key: Option<&str>,
        identity: &Value,
        timeout: f64,
        spawn: &Spawn,
    ) -> Result<Value, HostError> {
        let request = text(&json!({"schema_version": 1, "kind": kind, "payload": payload}));
        let digest = sha256_hex(request.as_bytes());
        let id = match key {
            Some(key) => sha256_hex(key.as_bytes())[..32].to_owned(),
            None => random_hex()?[..32].to_owned(),
        };
        let _lock = self.lock()?;
        if let Err(error) = self.dir.create_dir(&id) {
            if error.kind() != io::ErrorKind::AlreadyExists || key.is_none() {
                return Err(storage(error));
            }
            let folder = self.folder(&id)?;
            // Without job.json a start stopped early and no worker can have run.
            if folder.exists("job.json") {
                let job = self.refresh(&folder)?;
                if job["input_sha256"] != digest
                    || job["identity"] != *identity
                    || job["timeout_seconds"] != json!(timeout)
                {
                    return Err(refused(
                        "job_conflict",
                        "The idempotency key names a job with a different request, engine or timeout.",
                    ));
                }
                return Ok(job);
            }
        }
        let folder = self.folder(&id)?;
        DirectoryFiles(folder.try_clone().map_err(storage)?)
            .set("request", &request)
            .map_err(storage)?;
        let mut job = json!({
            "schema_version": 1,
            "job_id": id,
            "kind": kind,
            "attempt": 1,
            "input_sha256": digest,
            "identity": identity,
            "timeout_seconds": timeout,
            "created_at": now(),
        });
        self.launch(&folder, &mut job, spawn)?;
        Ok(job)
    }

    /// Save the job's attempt as queued, then spawn its worker and record its
    /// PID. The caller holds the jobs lock, so the worker reads the job only
    /// once it is saved. A server that dies after the first save leaves a
    /// queued attempt: its worker, if started, builds it; without one the job
    /// turns `interrupted` after the start grace and a retry starts the next
    /// attempt.
    fn launch(&self, folder: &Dir, job: &mut Value, spawn: &Spawn) -> Result<(), HostError> {
        set(job, "queued", None);
        job["manifest_sha256"] = Value::Null;
        job["worker_pid"] = Value::Null;
        save(folder, job)?;
        let log = folder
            .open_with("worker.log", OpenOptions::new().create(true).append(true))
            .map_err(storage)?
            .into_std();
        let path = self.path.join(job["job_id"].as_str().expect("job ID"));
        let jobs = self.dir.try_clone().map_err(storage)?.into_std_file();
        match spawn(&path, job["attempt"].as_u64().expect("attempt"), log, jobs) {
            Ok(pid) => job["worker_pid"] = json!(pid),
            Err(_) => {
                set(
                    job,
                    "failed",
                    Some((
                        "worker_start_failed",
                        "Could not start the CAD worker. Check the server and retry.",
                    )),
                );
            }
        }
        save(folder, job)
    }

    /// The job's state, checked against its worker and files.
    pub fn status(&self, id: &str) -> Result<Value, HostError> {
        let _lock = self.lock()?;
        self.refresh(&self.folder(id)?)
    }

    /// Ask the worker to stop. The job reports `cancelling` until it has.
    pub fn cancel(&self, id: &str) -> Result<Value, HostError> {
        let _lock = self.lock()?;
        let folder = self.folder(id)?;
        let mut job = self.refresh(&folder)?;
        if TERMINAL.contains(&job["status"].as_str().unwrap_or_default()) {
            return Ok(job);
        }
        folder.write("cancel", b"").map_err(storage)?;
        job["status"] = json!("cancelling");
        save(&folder, &mut job)?;
        Ok(job)
    }

    /// Start the next attempt of a failed, cancelled or interrupted job. A
    /// complete job is returned as it is.
    pub fn retry(&self, id: &str, identity: &Value, spawn: &Spawn) -> Result<Value, HostError> {
        let _lock = self.lock()?;
        let folder = self.folder(id)?;
        let mut job = self.refresh(&folder)?;
        match job["status"].as_str().unwrap_or_default() {
            "complete" => return Ok(job),
            status if !TERMINAL.contains(&status) => {
                return Err(refused(
                    "job_running",
                    "The job is still running. Cancel it or wait for it to finish.",
                ))
            }
            _ => {}
        }
        if job["identity"] != *identity {
            return Err(refused(
                "engine_changed",
                "The engine or catalog changed since this job started. Start a new job.",
            ));
        }
        match folder.remove_file("cancel") {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(storage(error)),
            _ => {}
        }
        job["attempt"] = json!(job["attempt"].as_u64().unwrap_or_default() + 1);
        self.launch(&folder, &mut job, spawn)?;
        Ok(job)
    }

    fn complete(&self, id: &str) -> Result<(Dir, Value), HostError> {
        let _lock = self.lock()?;
        let folder = self.folder(id)?;
        let job = self.refresh(&folder)?;
        if job["status"] != "complete" {
            return Err(refused(
                "job_unavailable",
                "The job has no complete, verified build.",
            ));
        }
        Ok((folder, job))
    }

    /// The body names of a complete job, as its STEP validation reported them.
    pub fn bodies(&self, id: &str) -> Result<Vec<String>, HostError> {
        let (folder, job) = self.complete(id)?;
        body_names(&folder, &job).ok_or_else(|| storage("validation.json"))
    }

    /// One body of a complete job as STEP, in the job's coordinates and mm,
    /// exported again from its verified request.
    pub fn body_step(
        &self,
        id: &str,
        body: &str,
        identity: &Value,
        resources: &Resources,
    ) -> Result<(String, Vec<u8>), HostError> {
        let (folder, job) = self.complete(id)?;
        if job["identity"] != *identity {
            return Err(refused(
                "engine_changed",
                "The engine or catalog changed since this job was built. Start a new job.",
            ));
        }
        let names = body_names(&folder, &job).ok_or_else(|| storage("validation.json"))?;
        if !names.iter().any(|name| name == body) {
            return Err(refused(
                "body_not_found",
                "The job has no verified body with that name. List them with build_job_bodies.",
            ));
        }
        let request: Value = serde_json::from_slice(&folder.read("request.json").map_err(storage)?)
            .map_err(storage)?;
        let mut payload = request["payload"].clone();
        payload["body_name"] = json!(body);
        let export = crate::run("project.cad_step", payload, resources)?;
        let step = export["step"]
            .as_str()
            .unwrap_or_default()
            .as_bytes()
            .to_vec();
        let bodies = &export["report"]["bodies"];
        if bodies.as_array().map(Vec::len) != Some(1)
            || bodies[0]["name"] != body
            || !String::from_utf8_lossy(&step)
                .to_ascii_uppercase()
                .contains("SI_UNIT(.MILLI.,.METRE.)")
        {
            return Err(refused(
                "build_failed",
                "The body STEP export did not pass validation.",
            ));
        }
        // The same verified attempt must still be in place after the export.
        let (_, again) = self.complete(id)?;
        if again["manifest_sha256"] != job["manifest_sha256"] {
            return Err(refused(
                "job_unavailable",
                "The job changed during the export. Try again.",
            ));
        }
        let mut filename: String = body
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches(['.', '-'])
            .chars()
            .take(100)
            .collect();
        if filename.is_empty() {
            filename = "body".into();
        }
        Ok((filename + ".step", step))
    }
}

fn load(folder: &Dir) -> Result<Value, HostError> {
    serde_json::from_slice(&folder.read("job.json").map_err(storage)?).map_err(storage)
}

fn save(folder: &Dir, job: &mut Value) -> Result<(), HostError> {
    job["updated_at"] = json!(now());
    DirectoryFiles(folder.try_clone().map_err(storage)?)
        .set("job", &text(job))
        .map_err(storage)
}

fn worker_lock(folder: &Dir) -> io::Result<fs::File> {
    Ok(folder
        .open_with(
            "worker.lock",
            OpenOptions::new().create(true).write(true).truncate(false),
        )?
        .into_std())
}

/// Whether a worker holds the job's lock. An OS lock is released when its
/// process dies, so a reused PID cannot pass for the worker.
fn worker_alive(folder: &Dir) -> bool {
    let Ok(file) = worker_lock(folder) else {
        return true;
    };
    !matches!(file.try_lock(), Ok(()))
}

fn body_names(folder: &Dir, job: &Value) -> Option<Vec<String>> {
    let attempt = attempt_folder(job["attempt"].as_u64()?);
    let validation: Value =
        serde_json::from_slice(&folder.read(format!("{attempt}/validation.json")).ok()?).ok()?;
    validation["bodies"]
        .as_array()?
        .iter()
        .map(|body| body["name"].as_str().map(str::to_owned))
        .collect()
}

/// The attempt folder holds exactly the bundle, every file matches the
/// manifest, and the manifest is the one recorded for this job and attempt.
fn verified(folder: &Dir, job: &Value) -> bool {
    let check = || -> Option<bool> {
        let attempt = job["attempt"].as_u64()?;
        let dir = folder.open_dir(attempt_folder(attempt)).ok()?;
        let request = folder.read("request.json").ok()?;
        let raw = dir.read("manifest.json").ok()?;
        let manifest: Value = serde_json::from_slice(&raw).ok()?;
        let mut names: Vec<String> = dir
            .entries()
            .ok()?
            .map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect::<Option<_>>()?;
        names.sort();
        let mut expected = BUNDLE_FILES.map(str::to_owned).to_vec();
        expected.sort();
        let artifacts = manifest["artifacts"].as_object()?;
        Some(
            names == expected
                && job["manifest_sha256"] == sha256_hex(&raw)
                && job["input_sha256"] == sha256_hex(&request)
                && manifest["job_id"] == job["job_id"]
                && manifest["attempt"] == attempt
                && manifest["input_sha256"] == job["input_sha256"]
                && manifest["identity"] == job["identity"]
                && artifacts.len() == BUNDLE_FILES.len() - 1
                && manifest["document_sha256"] == artifacts.get("document.json")?["sha256"]
                && BUNDLE_FILES[..4].iter().all(|name| {
                    let (Ok(bytes), Some(record)) = (dir.read(name), artifacts.get(*name)) else {
                        return false;
                    };
                    record["sha256"] == sha256_hex(&bytes) && record["bytes"] == bytes.len()
                }),
        )
    };
    check().unwrap_or(false)
}

enum Outcome {
    Built(Result<Bundle, HostError>),
    Cancelled,
    TimedOut,
}

/// Run attempt `attempt` of the job in `job_dir`: the body of `cad-worker`.
/// `jobs_dir` is the authorised `jobs` folder handed over by the server; the
/// path only names the job and its reported files. Returns once the job
/// reaches its final state; a build still running after a cancellation or
/// timeout ends with the process.
pub fn run_worker(
    jobs_dir: fs::File,
    job_dir: &Path,
    attempt: u64,
    identity: &Value,
    resources: Resources,
) -> Result<(), HostError> {
    let id = job_dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(not_found)?;
    let jobs = Jobs {
        dir: Dir::from_std_file(jobs_dir),
        path: job_dir.parent().map(Path::to_owned).unwrap_or_default(),
    };
    let folder = jobs.folder(id)?;
    // Wait out a status check or an earlier worker that is still exiting; the
    // attempt check below stops a worker whose attempt was superseded.
    let lock = worker_lock(&folder).map_err(storage)?;
    lock.lock().map_err(storage)?;
    let (job, request) = {
        let _lock = jobs.lock()?;
        let mut job = load(&folder)?;
        if job["attempt"] != attempt
            || !matches!(job["status"].as_str(), Some("queued" | "cancelling"))
        {
            return Ok(());
        }
        if job["status"] == "cancelling" || folder.exists("cancel") {
            set(
                &mut job,
                "cancelled",
                Some(("cancelled", "The build was cancelled.")),
            );
            return save(&folder, &mut job);
        }
        let request = folder.read("request.json").map_err(storage)?;
        if job["identity"] != *identity || job["input_sha256"] != sha256_hex(&request) {
            set(
                &mut job,
                "failed",
                Some((
                    "engine_changed",
                    "The engine, catalog or request changed since this job started. Start a new job.",
                )),
            );
            return save(&folder, &mut job);
        }
        job["status"] = json!("running");
        save(&folder, &mut job)?;
        let request: Value = serde_json::from_slice(&request).map_err(storage)?;
        (job, request)
    };

    let timeout = job["timeout_seconds"].as_f64().unwrap_or(TIMEOUT_SECONDS);
    let deadline = Instant::now() + Duration::from_secs_f64(timeout.clamp(0.0, TIMEOUT_SECONDS));
    let (sender, receiver) = mpsc::channel();
    let kind = request["kind"].as_str().unwrap_or("frame").to_owned();
    let payload = request["payload"].clone();
    let extra = json!({
        "job_id": job["job_id"],
        "attempt": attempt,
        "input_sha256": job["input_sha256"],
        "identity": identity,
    });
    let name = attempt_folder(attempt);
    let staging = format!(".{name}-{}", &random_hex()?[..12]);
    let output = || -> Result<OutputDirectory, HostError> {
        Ok(OutputDirectory {
            dir: folder.try_clone().map_err(storage)?,
            path: job_dir.to_owned(),
        })
    };
    // The build and its file writes run outside the jobs lock and under the
    // cancellation and deadline checks below; only the rename commits them.
    let staged = output()?;
    let stage = staging.clone();
    thread::spawn(move || {
        let document = payload["document"].clone();
        let built = bundle(&kind, &document, payload, extra, &resources).and_then(|bundle| {
            staged.stage(&stage, &bundle.files).map_err(|error| {
                eprintln!("CAD worker: stage {stage}: {error}");
                HostError::new("publish_failed", "The build files could not be written.")
            })?;
            Ok(bundle)
        });
        hold("publish");
        let _ = sender.send(built);
    });
    let outcome = loop {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(built) => break Outcome::Built(built),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Outcome::Built(Err(HostError::new("worker_panic", "The build stopped.")))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if folder.exists("cancel") {
            break Outcome::Cancelled;
        }
        if Instant::now() >= deadline {
            break Outcome::TimedOut;
        }
    };

    let _lock = jobs.lock()?;
    let mut job = load(&folder)?;
    if job["attempt"] != attempt {
        return Ok(());
    }
    let timed_out = (
        "timeout",
        "The build exceeded its time limit (BIKECRAFT_BUILD_TIMEOUT_SECONDS).",
    );
    match outcome {
        Outcome::Cancelled => set(
            &mut job,
            "cancelled",
            Some(("cancelled", "The build was cancelled.")),
        ),
        _ if folder.exists("cancel") => set(
            &mut job,
            "cancelled",
            Some(("cancelled", "The build was cancelled.")),
        ),
        Outcome::TimedOut => set(&mut job, "failed", Some(timed_out)),
        Outcome::Built(_) if Instant::now() >= deadline => set(&mut job, "failed", Some(timed_out)),
        Outcome::Built(Err(error)) => {
            eprintln!("CAD worker: {}: {}", error.key, error.message);
            set(&mut job, "failed", Some(failure(&error)));
        }
        Outcome::Built(Ok(bundle)) => match output()?.commit(&staging, &name) {
            Ok(()) => {
                let (_, manifest) = bundle.files.last().expect("manifest");
                let folder = job_dir.join(&name);
                job["manifest_sha256"] = json!(sha256_hex(manifest));
                job["result"] = bundle.report(&folder);
                job["result"]["manifest"] = json!(folder.join("manifest.json").to_string_lossy());
                job["result"]["validation"] =
                    json!(folder.join("validation.json").to_string_lossy());
                set(&mut job, "complete", None);
            }
            Err(error) => {
                eprintln!("CAD worker: publish {name}: {error}");
                let error = HostError::new("publish_failed", "");
                set(&mut job, "failed", Some(failure(&error)));
            }
        },
    }
    save(&folder, &mut job)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use cap_std::ambient_authority;

    use super::*;

    fn jobs() -> (tempfile::TempDir, Jobs) {
        let temp = tempfile::tempdir().unwrap();
        let root = OutputDirectory {
            dir: Dir::open_ambient_dir(temp.path(), ambient_authority()).unwrap(),
            path: temp.path().to_owned(),
        };
        let jobs = Jobs::open(&root).unwrap();
        (temp, jobs)
    }

    #[test]
    fn servers_opening_one_new_root_at_once_all_get_the_jobs_lock() {
        // Two servers (here: threads, each opening the root itself) meet on a root that has
        // no `jobs` folder and no lock file yet; every one must get the lock.
        for round in 0..300 {
            let temp = tempfile::tempdir().unwrap();
            let barrier = std::sync::Barrier::new(4);
            let failures: Vec<String> = std::thread::scope(|scope| {
                let servers: Vec<_> = (0..4)
                    .map(|_| {
                        scope.spawn(|| {
                            let root = OutputDirectory {
                                dir: Dir::open_ambient_dir(temp.path(), ambient_authority())
                                    .unwrap(),
                                path: temp.path().to_owned(),
                            };
                            barrier.wait();
                            Jobs::open(&root).and_then(|jobs| jobs.lock().map(drop))
                        })
                    })
                    .collect();
                servers
                    .into_iter()
                    .filter_map(|server| server.join().unwrap().err())
                    .map(|error| error.to_string())
                    .collect()
            });
            assert!(failures.is_empty(), "round {round}: {failures:?}");
        }
    }

    fn no_worker(_: &Path, _: u64, _: fs::File, _: fs::File) -> io::Result<u32> {
        Ok(0)
    }

    fn resources() -> Resources {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn stored(job: &Path) -> Value {
        serde_json::from_slice(&fs::read(job.join("job.json")).unwrap()).unwrap()
    }

    /// The worker the server would start: the folder path and handle it gets.
    type Handed = RefCell<Option<(PathBuf, fs::File)>>;

    fn handing(handed: &Handed) -> impl Fn(&Path, u64, fs::File, fs::File) -> io::Result<u32> + '_ {
        |job, _, _, dir| {
            *handed.borrow_mut() = Some((job.to_owned(), dir));
            Ok(0)
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_worker_keeps_the_authorised_folder_when_its_path_is_swapped() {
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("out");
        fs::create_dir(&out).unwrap();
        let root = OutputDirectory {
            dir: Dir::open_ambient_dir(&out, ambient_authority()).unwrap(),
            path: out.clone(),
        };
        let handed = Handed::default();
        let job = Jobs::open(&root)
            .unwrap()
            .start(
                "frame",
                json!({"document": {}}),
                None,
                &json!({"engine": 1}),
                300.0,
                &handing(&handed),
            )
            .unwrap();
        let id = job["job_id"].as_str().unwrap();
        // Replace the output folder with a lookalike job outside the authorised one.
        let moved = temp.path().join("moved");
        fs::rename(&out, &moved).unwrap();
        let decoy = out.join("jobs").join(id);
        fs::create_dir_all(&decoy).unwrap();
        for file in ["job.json", "request.json"] {
            fs::copy(moved.join("jobs").join(id).join(file), decoy.join(file)).unwrap();
        }
        let (path, dir) = handed.take().unwrap();
        assert_eq!(path, decoy);
        // A changed engine fails the job without building, in the folder the worker was handed.
        run_worker(dir, &path, 1, &json!({"engine": 2}), resources()).unwrap();
        let real = stored(&moved.join("jobs").join(id));
        assert_eq!(real["error"]["code"], "engine_changed", "{real}");
        assert_eq!(
            stored(&decoy)["status"],
            "queued",
            "the lookalike is untouched"
        );
    }

    #[test]
    fn keys_reuse_a_job_and_refuse_a_different_request() {
        let (_temp, jobs) = jobs();
        let identity = json!({"engine": 1});
        let payload = json!({"document": {"a": 1}});
        let first = jobs
            .start(
                "frame",
                payload.clone(),
                Some("k"),
                &identity,
                300.0,
                &no_worker,
            )
            .unwrap();
        assert_eq!(first["status"], "queued");
        assert_eq!(first["job_id"], sha256_hex(b"k")[..32]);
        let again = jobs
            .start(
                "frame",
                payload.clone(),
                Some("k"),
                &identity,
                300.0,
                &no_worker,
            )
            .unwrap();
        assert_eq!(again["created_at"], first["created_at"]);
        for (payload, identity, timeout) in [
            (json!({"document": {"a": 2}}), identity.clone(), 300.0),
            (payload.clone(), json!({"engine": 2}), 300.0),
            (payload.clone(), identity.clone(), 10.0),
        ] {
            let error = jobs
                .start("frame", payload, Some("k"), &identity, timeout, &no_worker)
                .unwrap_err();
            assert_eq!(error.key, "job_conflict");
        }
        let other = jobs
            .start("frame", payload, None, &identity, 300.0, &no_worker)
            .unwrap();
        assert_ne!(other["job_id"], first["job_id"]);
    }

    #[test]
    fn a_job_without_a_worker_is_interrupted_and_can_be_retried() {
        let (_temp, jobs) = jobs();
        let identity = json!({"engine": 1});
        let job = jobs
            .start(
                "frame",
                json!({"document": {}}),
                None,
                &identity,
                300.0,
                &no_worker,
            )
            .unwrap();
        let id = job["job_id"].as_str().unwrap();
        // Within the start grace a queued job waits for its worker.
        assert_eq!(jobs.status(id).unwrap()["status"], "queued");
        let folder = jobs.folder(id).unwrap();
        let mut stored = load(&folder).unwrap();
        stored["status"] = json!("running");
        save(&folder, &mut stored).unwrap();
        let status = jobs.status(id).unwrap();
        assert_eq!(status["status"], "interrupted");
        assert_eq!(status["error"]["code"], "worker_interrupted");
        assert_eq!(
            jobs.retry(id, &json!({"engine": 2}), &no_worker)
                .unwrap_err()
                .key,
            "engine_changed"
        );
        let retried = jobs.retry(id, &identity, &no_worker).unwrap();
        assert_eq!(
            (retried["status"].as_str(), retried["attempt"].as_u64()),
            (Some("queued"), Some(2))
        );
        assert_eq!(
            jobs.retry(id, &identity, &no_worker).unwrap_err().key,
            "job_running"
        );

        let cancelled = jobs.cancel(id).unwrap();
        assert_eq!(cancelled["status"], "cancelling");
        assert!(folder.exists("cancel"));
        assert_eq!(jobs.status(id).unwrap()["status"], "cancelled");
        assert_eq!(jobs.retry(id, &identity, &no_worker).unwrap()["attempt"], 3);
        assert!(!folder.exists("cancel"));
    }

    #[test]
    fn a_retry_is_saved_before_its_worker_starts() {
        let (temp, jobs) = jobs();
        let identity = json!({"engine": 1});
        let job = jobs
            .start(
                "frame",
                json!({"document": {}}),
                None,
                &identity,
                300.0,
                &no_worker,
            )
            .unwrap();
        let id = job["job_id"].as_str().unwrap();
        let path = temp.path().join("jobs").join(id);
        let mut record = stored(&path);
        record["status"] = json!("failed");
        save(&jobs.folder(id).unwrap(), &mut record).unwrap();
        // The server dies once the worker exists, before it records the PID.
        let handed = Handed::default();
        let crash = |job: &Path, attempt: u64, log: fs::File, dir: fs::File| -> io::Result<u32> {
            assert_eq!(
                (
                    stored(job)["status"].as_str(),
                    stored(job)["attempt"].as_u64()
                ),
                (Some("queued"), Some(attempt)),
                "the attempt is saved before its worker starts"
            );
            handing(&handed)(job, attempt, log, dir)?;
            panic!("server crash");
        };
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            jobs.retry(id, &identity, &crash)
        }));
        assert!(crashed.is_err());
        assert_eq!(
            (
                stored(&path)["attempt"].as_u64(),
                stored(&path)["worker_pid"].is_null()
            ),
            (Some(2), true)
        );
        // The worker started before the crash takes that attempt (here it
        // fails it at once on a changed engine instead of building).
        let (job_dir, dir) = handed.take().unwrap();
        run_worker(dir, &job_dir, 2, &json!({"engine": 2}), resources()).unwrap();
        assert_eq!(stored(&path)["error"]["code"], "engine_changed");

        // A crash before the worker starts leaves a queued attempt with no
        // worker: interrupted after the start grace, then retried.
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            jobs.retry(id, &identity, &|_: &Path, _, _, _| panic!("server crash"))
        }));
        assert!(crashed.is_err());
        assert_eq!(jobs.status(id).unwrap()["status"], "queued");
        let folder = jobs.folder(id).unwrap();
        let mut record = load(&folder).unwrap();
        record["updated_at"] = json!(now() - STARTING_SECONDS - 1.0);
        DirectoryFiles(folder.try_clone().unwrap())
            .set("job", &text(&record))
            .unwrap();
        let status = jobs.status(id).unwrap();
        assert_eq!(
            (status["status"].as_str(), status["attempt"].as_u64()),
            (Some("interrupted"), Some(3))
        );
        assert_eq!(jobs.retry(id, &identity, &no_worker).unwrap()["attempt"], 4);
    }

    #[test]
    fn unknown_or_malformed_ids_are_not_found() {
        let (_temp, jobs) = jobs();
        for id in ["", "../jobs", &"A".repeat(32), &"0".repeat(32)] {
            assert_eq!(jobs.status(id).unwrap_err().key, "job_not_found");
        }
    }

    #[test]
    fn a_failed_spawn_fails_the_job() {
        let (_temp, jobs) = jobs();
        let job = jobs
            .start(
                "frame",
                json!({"document": {}}),
                None,
                &json!({}),
                300.0,
                &|_: &Path, _, _, _| Err(io::Error::other("no worker")),
            )
            .unwrap();
        assert_eq!(job["error"]["code"], "worker_start_failed");
        assert_eq!(
            jobs.status(job["job_id"].as_str().unwrap()).unwrap()["status"],
            "failed"
        );
    }
}
