//! Persistent CAD build jobs over MCP (#364) and the detached `cad-worker`.
//!
//! Jobs live under `<output root>/jobs`, the root chosen as for the build tools
//! and authorised with `--allow-path`. `source_job_id`, which asked the Python
//! server to update a SolidCraft native model, is retired: a non-null value is
//! refused and every job builds new STEP bodies.

#[cfg(not(feature = "step"))]
pub fn call(
    _: &crate::engine::Engine,
    _: &str,
    _: crate::registry::Arguments,
) -> Result<serde_json::Value, String> {
    Err(crate::cad_build::NO_STEP.into())
}

#[cfg(not(feature = "step"))]
pub fn worker(_: crate::engine::Engine, _: &std::path::Path, _: u64) -> Result<(), String> {
    Err(crate::cad_build::NO_STEP.into())
}

#[cfg(feature = "step")]
pub use step::{call, worker};

#[cfg(feature = "step")]
mod step {
    use std::{
        env, fs, io,
        path::Path,
        process::{Command, Stdio},
    };

    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use bikecraft_host::{
        cad_jobs::{self, Jobs},
        HostError,
    };
    use serde_json::{json, Value};

    use crate::{
        adapters::study_document,
        cad_build::{cope_tube_ends, Output},
        engine::Engine,
        registry::Arguments,
    };

    const GEOMETRY: &str =
        "The geometry could not be resolved. Check the dimensions and component choices.";
    const CORE: &str =
        "The native core rejected the request. Check the input document and tool parameters.";

    /// Host refusals carry fixed public messages; core details stay private.
    fn public(error: HostError) -> String {
        match error.key.as_str() {
            "job_not_found" | "job_storage" | "job_conflict" | "job_running" | "engine_changed"
            | "job_unavailable" | "body_not_found" | "build_failed" => error.message,
            "geometry_error" => GEOMETRY.into(),
            _ => CORE.into(),
        }
    }

    fn timeout() -> Result<f64, String> {
        let Some(raw) = env::var_os("BIKECRAFT_BUILD_TIMEOUT_SECONDS") else {
            return Ok(cad_jobs::TIMEOUT_SECONDS);
        };
        raw.to_str()
            .and_then(|raw| raw.trim().parse::<f64>().ok())
            .filter(|seconds| *seconds > 0.0 && *seconds <= cad_jobs::TIMEOUT_SECONDS)
            .ok_or_else(|| {
                "BIKECRAFT_BUILD_TIMEOUT_SECONDS must be a number of seconds above 0 and at most 300."
                    .into()
            })
    }

    /// Start `bikecraft cad-worker` detached from the server, logging to `log`,
    /// with the authorised `jobs` folder as its standard input.
    fn spawn(engine: &Engine) -> impl Fn(&Path, u64, fs::File, fs::File) -> io::Result<u32> + '_ {
        move |job, attempt, log, jobs| {
            let mut command = Command::new(env::current_exe()?);
            if let Some(catalog) = &engine.catalog_file {
                command.arg("--catalog-file").arg(catalog);
            }
            command
                .arg("cad-worker")
                .arg(job)
                .arg("--attempt")
                .arg(attempt.to_string())
                .stdin(jobs)
                .stdout(Stdio::null())
                .stderr(log);
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                command.process_group(0);
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const DETACHED_PROCESS: u32 = 0x0000_0008;
                const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
                command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
            }
            let mut child = command.spawn()?;
            let pid = child.id();
            // Reap the worker if the server outlives it.
            std::thread::spawn(move || child.wait());
            Ok(pid)
        }
    }

    /// The build kind and `project.cad_plan` payload of a start request.
    fn request(
        engine: &Engine,
        name: &str,
        args: &mut Arguments,
    ) -> Result<(String, Value), String> {
        if let Some(kind) = name.strip_suffix("_document_build") {
            let study = study_document(
                engine,
                &format!("{kind}_document_load"),
                "study.document.load",
                Arguments::from_iter([("study".into(), args["study"].take())]),
            )?;
            return Ok((kind.into(), json!({"document": study})));
        }
        if args.get("source_job_id").is_some_and(|id| !id.is_null()) {
            return Err("source_job_id is retired: native SolidCraft updates are not available. Start a new job without it.".into());
        }
        let cope = cope_tube_ends(args)?;
        let document = args["document"].take();
        let Some(study) = args.remove("study").filter(|study| !study.is_null()) else {
            return Ok((
                "frame".into(),
                json!({"document": document, "cope_tube_ends": cope}),
            ));
        };
        let kind = match study["kind"].as_str() {
            Some(kind @ ("tandem" | "bakfiets")) => kind,
            _ => return Err("study.kind must be tandem or bakfiets.".into()),
        };
        let allowed: &[&str] = if kind == "bakfiets" {
            &["kind", "configuration", "handlebar_deg", "bucket_wall_mm"]
        } else {
            &["kind", "configuration"]
        };
        let fields = study.as_object().expect("validated study object");
        if cope || fields.keys().any(|key| !allowed.contains(&key.as_str())) {
            return Err(format!(
                "A {kind} study job takes only {} and no tube end cuts.",
                allowed.join(", ")
            ));
        }
        let mut create = Arguments::from_iter([("document".into(), document)]);
        create.extend(fields.clone());
        create.remove("kind");
        if kind == "bakfiets" {
            create.entry("handlebar_deg").or_insert(json!(0));
        }
        let study = study_document(
            engine,
            &format!("{kind}_document_create"),
            "study.document.create",
            create,
        )?;
        Ok((kind.into(), json!({"document": study})))
    }

    pub fn call(engine: &Engine, name: &str, mut args: Arguments) -> Result<Value, String> {
        let output = Output::new(engine, None)?;
        let text = |key: &str| {
            args.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let id = text("job_id");
        // Looking a job up never creates a folder.
        let jobs = || {
            let root = output
                .existing()
                .map_err(|_| HostError::new("job_not_found", "No build job with that ID."))?;
            Jobs::existing(&root)
        };
        let result = match name {
            "build_job_status" => jobs().and_then(|jobs| jobs.status(&id)),
            "build_job_cancel" => jobs().and_then(|jobs| jobs.cancel(&id)),
            "build_job_retry" => {
                jobs().and_then(|jobs| jobs.retry(&id, &engine.identity(), &spawn(engine)))
            }
            "build_job_bodies" => {
                jobs().and_then(|jobs| jobs.bodies(&id).map(|names| json!({"result": names})))
            }
            "build_job_body_step" => jobs().and_then(|jobs| {
                jobs.body_step(&id, &text("body"), &engine.identity(), &engine.resources)
                    .map(|(filename, step)| {
                        json!({
                            "filename": filename,
                            "content_type": "application/step",
                            "content_base64": STANDARD.encode(step),
                        })
                    })
            }),
            _ => {
                let key = args
                    .get("idempotency_key")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if key
                    .as_ref()
                    .is_some_and(|key| !(1..=200).contains(&key.chars().count()))
                {
                    return Err("idempotency_key must have 1 to 200 characters.".into());
                }
                let timeout = timeout()?;
                let (kind, payload) = request(engine, name, &mut args)?;
                // Refuse a document the build cannot plan before admitting a job.
                engine
                    .run("project.cad_plan", payload.clone())
                    .map_err(str::to_owned)?;
                let jobs = Jobs::open(&output.create()?).map_err(public)?;
                jobs.start(
                    &kind,
                    payload,
                    key.as_deref(),
                    &engine.identity(),
                    timeout,
                    &spawn(engine),
                )
            }
        };
        result.map_err(public)
    }

    /// `bikecraft cad-worker JOB_DIR --attempt N`, with the server's authorised
    /// `jobs` folder as standard input: the worker never reopens the path.
    pub fn worker(engine: Engine, job: &Path, attempt: u64) -> Result<(), String> {
        #[cfg(unix)]
        let jobs = {
            use std::os::fd::AsFd;
            io::stdin().as_fd().try_clone_to_owned()
        };
        #[cfg(windows)]
        let jobs = {
            use std::os::windows::io::AsHandle;
            io::stdin().as_handle().try_clone_to_owned()
        };
        let jobs = fs::File::from(
            jobs.map_err(|_| "cad-worker needs its jobs folder as standard input.".to_owned())?,
        );
        let identity = engine.identity();
        cad_jobs::run_worker(jobs, job, attempt, &identity, engine.resources)
            .map_err(|error| format!("{}: {}", error.key, error.message))
    }
}
