//! The 3D build (#363), one pipeline for the app's 3D > Genera and the CLI's build tools.
//!
//! The core resolves the plan (`project.cad_plan`), the preview mesh (`project.cad_mesh`)
//! and the STEP text (`project.cad_step`: cadrum/OCCT, every solid measured, written,
//! reopened and checked before the text is returned). [build] runs those stages for the
//! app's background job. The `*_build` functions run the same STEP export and write a new
//! output folder: the document, the plan, `frame.step`, the validation report and a
//! manifest with each file's SHA-256. A refused or failed build writes nothing.
//!
//! STEP needs the `step` feature and a native target; the web build links none of it.

use std::sync::Arc;

use bikecraft_core::Resources;
use serde_json::{json, Value};

pub use crate::cad_preview::{Build, Failure, Stage, STEP};

fn operation(resources: &Resources, op: &str, payload: Value) -> Result<(Value, Value), Failure> {
    crate::run_with_metadata(op, payload, resources).map_err(|error| Failure::Failed(error.message))
}

/// Plan, preview mesh and (with [STEP]) the whole STEP and one STEP per body, for
/// a `project.cad_plan` payload. `progress(stage, done, total, body)` runs before
/// each stage; returning false cancels the build there.
pub fn build(
    payload: &Value,
    resources: &Resources,
    progress: &mut dyn FnMut(Stage, usize, usize, &str) -> bool,
) -> Result<Build, Failure> {
    let mut step = |stage: Stage, done: usize, total: usize, body: &str| {
        if progress(stage, done, total, body) {
            Ok(())
        } else {
            Err(Failure::Cancelled)
        }
    };
    step(Stage::Plan, 0, 2, "")?;
    let (plan, metadata) = operation(resources, "project.cad_plan", payload.clone())?;
    let bodies: Vec<String> = plan["bodies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| b["name"].as_str().map(str::to_owned))
        .collect();
    let total = if STEP { 3 + bodies.len() } else { 2 };
    step(Stage::Mesh, 1, total, "")?;
    let (mesh, _) = operation(resources, "project.cad_mesh", payload.clone())?;
    let mesh = Arc::new(serde_json::from_value(mesh).map_err(|e| Failure::Failed(e.to_string()))?);
    let mut output = Build {
        bodies,
        mesh,
        step: None,
        report: None,
        body_steps: Vec::new(),
        metadata,
    };
    if STEP {
        let refused = |failure| match failure {
            Failure::Failed(reason) => Failure::Step(reason),
            other => other,
        };
        step(Stage::Step, 2, total, "")?;
        let (mut export, _) =
            operation(resources, "project.cad_step", payload.clone()).map_err(refused)?;
        output.step = export["step"].as_str().map(str::to_owned);
        output.report = Some(export["report"].take());
        for (i, name) in output.bodies.clone().iter().enumerate() {
            step(Stage::Bodies, 3 + i, total, name)?;
            let mut body = payload.clone();
            body["body_name"] = json!(name);
            let (one, _) = operation(resources, "project.cad_step", body).map_err(refused)?;
            output.body_steps.push((
                name.clone(),
                one["step"].as_str().unwrap_or_default().to_owned(),
            ));
        }
    }
    step(Stage::Bodies, total, total, "")?;
    Ok(output)
}

#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub use files::*;

#[cfg(all(feature = "step", not(target_family = "wasm")))]
mod files {
    use std::{
        io::{self, Write},
        path::{Path, PathBuf},
    };

    use bikecraft_core::Resources;
    use cap_std::fs::{Dir, DirBuilder, OpenOptions};
    use serde_json::{json, Value};

    use crate::{json::sha256_hex, run, HostError};

    /// A directory capability and its path for reporting published artifacts.
    pub struct OutputDirectory {
        pub dir: Dir,
        pub path: PathBuf,
    }

    impl OutputDirectory {
        fn publish(&self, prefix: &str, files: &[(&str, Vec<u8>)]) -> io::Result<PathBuf> {
            self.publish_with(prefix, |_| files.to_vec())
        }

        /// Publish the files `contents(folder)` returns as a new folder `<prefix>-<id>`,
        /// where `folder` is its final path, so a report inside the folder can name it.
        /// The files are staged privately and renamed in once without replacing, so a
        /// reader never sees a partial folder; nothing stays behind when a step fails.
        pub(crate) fn publish_with<'a>(
            &self,
            prefix: &str,
            contents: impl FnOnce(&Path) -> Vec<(&'a str, Vec<u8>)>,
        ) -> io::Result<PathBuf> {
            let mut random = [0; 32];
            getrandom::getrandom(&mut random)
                .map_err(|_| io::Error::other("Could not generate a build directory name"))?;
            let nonce = sha256_hex(&random);
            let staging = format!(".build-{}", &nonce[..24]);
            let name = format!("{prefix}-{}", &nonce[24..48]);
            let folder = self.path.join(&name);
            self.publish_named(&staging, &name, &contents(&folder))?;
            Ok(folder)
        }

        pub(crate) fn publish_named(
            &self,
            staging: &str,
            name: &str,
            files: &[(&str, Vec<u8>)],
        ) -> io::Result<()> {
            self.stage(staging, files)?;
            let result = if stranded() {
                Err(io::Error::other("injected commit failure"))
            } else {
                self.commit(staging, name)
            };
            match result {
                Err(error) => Err(self.discard(staging, error)),
                ok => ok,
            }
        }

        /// Remove the unfinished `staging` folder after `error`. When that fails too,
        /// the error says which folder is left behind (see [`Unfinished`]).
        fn discard(&self, staging: &str, error: io::Error) -> io::Error {
            let removed = if stranded() {
                Err(io::Error::other("injected removal failure"))
            } else {
                self.dir.remove_dir_all(staging)
            };
            match removed {
                Ok(()) => error,
                Err(_) => io::Error::new(error.kind(), Unfinished(self.path.join(staging))),
            }
        }

        /// Write `files` into a new private folder `staging` and sync them; the
        /// folder is removed again if that fails.
        pub(crate) fn stage(&self, staging: &str, files: &[(&str, Vec<u8>)]) -> io::Result<()> {
            let builder = DirBuilder::new();
            #[cfg(unix)]
            let builder = {
                use cap_std::fs::DirBuilderExt;
                let mut builder = builder;
                builder.mode(0o700);
                builder
            };
            self.dir.create_dir_with(staging, &builder)?;
            let result = (|| {
                let dir = self.dir.open_dir(staging)?;
                let mut options = OpenOptions::new();
                options.create_new(true).write(true);
                for (file, bytes) in files {
                    let mut output = dir.open_with(file, &options)?;
                    output.write_all(bytes)?;
                    output.sync_all()?;
                }
                crate::store::sync_dir(&dir)
            })();
            result.map_err(|error| self.discard(staging, error))
        }

        /// Publish a staged folder as `name`, never replacing an existing one.
        pub(crate) fn commit(&self, staging: &str, name: &str) -> io::Result<()> {
            rename_new(&self.dir, staging, name)
        }
    }

    // Test seam: while set on this thread, a publication fails after staging and the
    // staging folder cannot be removed, which no real directory does on demand.
    #[cfg(test)]
    thread_local!(static STRANDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

    #[cfg(test)]
    pub(crate) fn strand_staging(on: bool) {
        STRANDED.with(|flag| flag.set(on));
    }

    #[cfg(test)]
    fn stranded() -> bool {
        STRANDED.with(std::cell::Cell::get)
    }

    #[cfg(not(test))]
    fn stranded() -> bool {
        false
    }

    /// A failed publication whose unfinished staging folder could not be removed.
    #[derive(Debug)]
    struct Unfinished(PathBuf);

    impl std::fmt::Display for Unfinished {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(
                f,
                "could not remove the unfinished folder {}",
                self.0.display()
            )
        }
    }

    impl std::error::Error for Unfinished {}

    /// The build error for a failed publication.
    pub(crate) fn publish_error(error: &io::Error) -> HostError {
        match error.get_ref().and_then(|e| e.downcast_ref::<Unfinished>()) {
            Some(left) => failed(&format!("Could not write the build files, and {left}.")),
            None => failed("Could not write the build files."),
        }
    }

    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    fn rename_new(root: &Dir, stage: &str, name: &str) -> io::Result<()> {
        use rustix::fs::{renameat_with, RenameFlags};
        renameat_with(root, stage, root, name, RenameFlags::NOREPLACE).map_err(Into::into)
    }

    #[cfg(any(windows, test))]
    const WINDOWS_RENAME_NAME_CAPACITY: usize = 128;

    #[cfg(any(windows, test))]
    fn windows_rename_name(name: &str) -> io::Result<([u16; WINDOWS_RENAME_NAME_CAPACITY], u32)> {
        let size = name.encode_utf16().count();
        let mut buffer = [0; WINDOWS_RENAME_NAME_CAPACITY];
        if size >= buffer.len() {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        for (destination, code_unit) in buffer.iter_mut().zip(name.encode_utf16()) {
            *destination = code_unit;
        }
        Ok((buffer, (size * size_of::<u16>()) as u32))
    }

    #[cfg(windows)]
    fn rename_new(root: &Dir, stage: &str, name: &str) -> io::Result<()> {
        use cap_std::fs::OpenOptionsExt;
        use std::{ffi::c_void, os::windows::io::AsRawHandle};
        use windows_sys::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{
                FileRenameInfo, SetFileInformationByHandle, DELETE, FILE_FLAG_BACKUP_SEMANTICS,
                FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
            },
        };

        // FILE_RENAME_INFO has a variable-length UTF-16 name after its fixed header.
        #[repr(C)]
        struct RenameInfo {
            flags: u32,
            root: HANDLE,
            length: u32,
            name: [u16; WINDOWS_RENAME_NAME_CAPACITY],
        }

        let (name, length) = windows_rename_name(name)?;
        let mut options = OpenOptions::new();
        options
            .access_mode(DELETE | FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        let stage = root.open_with(stage, &options)?;
        let info = RenameInfo {
            flags: 0,
            root: root.as_raw_handle(),
            length,
            name,
        };
        // SAFETY: The aligned buffer includes the header, checked UTF-16 name
        // and its terminator. Both directory handles remain open for the call.
        // The destination is relative to the authorized directory handle.
        let renamed = unsafe {
            SetFileInformationByHandle(
                stage.as_raw_handle(),
                FileRenameInfo,
                (&info as *const RenameInfo).cast::<c_void>(),
                size_of::<RenameInfo>() as u32,
            )
        };
        if renamed != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    #[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
    fn rename_new(_: &Dir, _: &str, _: &str) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// Where a build is published. It is opened only once the build has passed
    /// its checks, so a refused build creates no folder.
    pub trait Root {
        fn open(&self) -> Result<OutputDirectory, HostError>;
    }

    impl Root for OutputDirectory {
        fn open(&self) -> Result<OutputDirectory, HostError> {
            Ok(OutputDirectory {
                dir: self
                    .dir
                    .try_clone()
                    .map_err(|_| failed("Could not open the output directory."))?,
                path: self.path.clone(),
            })
        }
    }

    impl<F: Fn() -> Result<OutputDirectory, HostError>> Root for F {
        fn open(&self) -> Result<OutputDirectory, HostError> {
            self()
        }
    }

    /// The typed CAD plan of a frame, assembly or saved study (`project.cad_plan`).
    pub fn project_cad_plan(payload: Value, resources: &Resources) -> Result<Value, HostError> {
        run("project.cad_plan", payload, resources)
    }

    /// The STEP text and its validation report, all bodies or `body_name` (`project.cad_step`).
    pub fn project_cad_step(payload: Value, resources: &Resources) -> Result<Value, HostError> {
        run("project.cad_step", payload, resources)
    }

    /// Build a bare frame geometry (a legacy v0.1 spec), as Python's `frame_build`.
    pub fn frame_build(
        spec: &Value,
        cope_tube_ends: bool,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let normalized = run("document.normalize", json!({"document": spec}), resources)?;
        document_build(&normalized["document"], cope_tube_ends, resources, root)
    }

    /// Build a project document (frame or supported assembly), as Python's `document_build`.
    pub fn document_build(
        document: &Value,
        cope_tube_ends: bool,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        write_build(
            "frame",
            document,
            json!({"document": document, "cope_tube_ends": cope_tube_ends}),
            resources,
            root,
        )
    }

    /// Build the nominal tandem study of a frame document and its configuration
    /// (the applied special frame's when `None`).
    pub fn tandem_build(
        document: &Value,
        configuration: Option<&Value>,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let mut request = json!({"kind": "tandem", "document": document});
        if let Some(configuration) = configuration {
            request["configuration"] = configuration.clone();
        }
        study_build("tandem", request, json!({}), resources, root)
    }

    /// Build the nominal long-john study at `handlebar_deg`.
    pub fn bakfiets_build(
        document: &Value,
        handlebar_deg: f64,
        configuration: Option<&Value>,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let mut request =
            json!({"kind": "bakfiets", "document": document, "handlebar_deg": handlebar_deg});
        if let Some(configuration) = configuration {
            request["configuration"] = configuration.clone();
        }
        study_build("bakfiets", request, json!({}), resources, root)
    }

    /// Build the frame with the motor/gearbox housing and battery envelopes of a
    /// frame or assembly document and its power-unit configuration.
    pub fn power_unit_build(
        document: &Value,
        configuration: Option<&Value>,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let mut request = json!({"kind": "power_unit", "document": document});
        if let Some(configuration) = configuration {
            request["configuration"] = configuration.clone();
        }
        study_build("power_unit", request, json!({"python_build": true}), resources, root)
    }

    /// Build an assembly's frame, wheels and front end. Attached sections the CAD
    /// plan does not model are left out and listed in `omitted`.
    pub fn assembly_build(
        document: &Value,
        cope_tube_ends: bool,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        write_build(
            "assembly",
            document,
            json!({
                "document": document, "cope_tube_ends": cope_tube_ends,
                "omit_attached_sections": true, "python_build": true,
            }),
            resources,
            root,
        )
    }

    /// Build only the declared bodies of a beam study (and its rear plates and axle).
    pub fn beam_document_build(
        study: &Value,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let loaded = run("beam.document.load", json!({"study": study}), resources)?;
        write_build(
            "beam",
            &loaded["study"],
            json!({"document": loaded["study"]}),
            resources,
            root,
        )
    }

    /// Create the study document of `request` and build it; `options` are extra
    /// `project.cad_plan` switches.
    fn study_build(
        kind: &str,
        request: Value,
        mut options: Value,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let study = run("study.document.create", request, resources)?;
        options["document"] = study.clone();
        write_build(kind, &study, options, resources, root)
    }

    fn failed(message: &str) -> HostError {
        HostError::new("build_failed", message)
    }

    /// Export, check and write one build into a new folder under `root`.
    fn write_build(
        kind: &str,
        document: &Value,
        payload: Value,
        resources: &Resources,
        root: &dyn Root,
    ) -> Result<Value, HostError> {
        let bundle = bundle(kind, document, payload, json!({}), resources)?;
        let folder = root
            .open()?
            .publish(&format!("{kind}-{}", &bundle.digest[..12]), &bundle.files)
            .map_err(|e| publish_error(&e))?;
        Ok(bundle.report(&folder))
    }

    /// The checked files of one build, the manifest last, before publication.
    pub struct Bundle {
        pub files: Vec<(&'static str, Vec<u8>)>,
        /// SHA-256 of `document.json`.
        pub digest: String,
        summary: Value,
    }

    impl Bundle {
        /// What the build tools report once the files are in `folder`.
        pub fn report(&self, folder: &Path) -> Value {
            let mut report = self.summary.clone();
            report["directory"] = json!(folder.to_string_lossy());
            report["step"] = json!(folder.join("frame.step").to_string_lossy());
            report
        }
    }

    /// The files written by every build, in publication order.
    pub const BUNDLE_FILES: [&str; 5] = [
        "document.json",
        "plan.json",
        "frame.step",
        "validation.json",
        "manifest.json",
    ];

    /// Export and check one build; `extra` adds fields to its manifest.
    pub fn bundle(
        kind: &str,
        document: &Value,
        payload: Value,
        extra: Value,
        resources: &Resources,
    ) -> Result<Bundle, HostError> {
        let plan = run("project.cad_plan", payload.clone(), resources)?;
        let mut export = run("project.cad_step", payload, resources)?;
        // Job tests stop here, inside the native build after the STEP export.
        crate::cad_jobs::hold("build");
        let step = export["step"].as_str().unwrap_or_default().to_owned();
        let report = export["report"].take();
        let bodies: Vec<&str> = plan["bodies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b["name"].as_str())
            .collect();
        let reported: Vec<&str> = report["bodies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b["name"].as_str())
            .collect();
        // The core reopened every solid; check the report covers the whole plan in mm.
        if report["units"] != "mm"
            || report["solid_count"].as_u64() != Some(bodies.len() as u64)
            || reported != bodies
            || !step
                .to_ascii_uppercase()
                .contains("SI_UNIT(.MILLI.,.METRE.)")
        {
            return Err(failed("The STEP export does not match the plan."));
        }
        // The solved power-unit boxes against the reopened solids, before anything is written.
        let power_unit_checks = if kind == "power_unit" {
            power_unit_checks(&plan, &report).map_err(|message| failed(&message))?
        } else {
            Vec::new()
        };
        let mut report = report;
        if !power_unit_checks.is_empty() {
            report["power_unit_checks"] = json!(power_unit_checks);
        }
        let text =
            |value: &Value| format!("{}\n", serde_json::to_string_pretty(value).expect("JSON"));
        let document_text = text(document);
        let mut files = vec![
            ("document.json", document_text.clone().into_bytes()),
            ("plan.json", text(&plan).into_bytes()),
            ("frame.step", step.into_bytes()),
            ("validation.json", text(&report).into_bytes()),
        ];
        let artifacts: serde_json::Map<String, Value> = files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.to_string(),
                    json!({"sha256": sha256_hex(bytes), "bytes": bytes.len()}),
                )
            })
            .collect();
        let digest = sha256_hex(document_text.as_bytes());
        let mut manifest = json!({
            "schema_version": 1,
            "kind": kind,
            "document_sha256": digest,
            "profile": plan["profile"],
            "artifacts": artifacts,
            "scope": "Study proxies and envelopes; not manufacturing-qualified.",
        });
        if let (Some(fields), Value::Object(engine)) =
            (manifest.as_object_mut(), bikecraft_core::engine_metadata())
        {
            fields.extend(engine);
        }
        if let (Some(fields), Value::Object(extra)) = (manifest.as_object_mut(), extra) {
            fields.extend(extra);
        }
        files.push(("manifest.json", text(&manifest).into_bytes()));
        let summary = json!({
            "status": "complete",
            "kind": kind,
            "body_count": bodies.len(),
            "bodies": bodies,
            "profile": plan["profile"],
            "limitations": plan.get("limitations").cloned().unwrap_or(json!([])),
            "omitted": report.get("omitted").cloned().unwrap_or(json!([])),
            "total_reopened_volume_mm3": report["total_reopened_volume_mm3"],
        });
        let mut summary = summary;
        // Only the builds that describe themselves as Python's do (`python_build`).
        for key in ["warnings", "miter_joints"] {
            if let Some(value) = plan.get(key) {
                summary[key] = value.clone();
            }
        }
        if !power_unit_checks.is_empty() {
            summary["power_unit_checks"] = json!(power_unit_checks);
        }
        Ok(Bundle {
            files,
            digest,
            summary,
        })
    }

    /// Each solved power-unit box against its reopened solid, as Python's
    /// `_validate_mechanical_bounds`: world bounds within 0.1 mm, volume within
    /// 0.1 % of length x width x height, and a positive finite volume.
    pub(crate) fn power_unit_checks(plan: &Value, report: &Value) -> Result<Vec<Value>, String> {
        let primitives = plan["power_unit"]["primitives"].as_array();
        let bodies = report["bodies"].as_array().map_or(&[][..], Vec::as_slice);
        let mut rows = Vec::new();
        for primitive in primitives.into_iter().flatten() {
            let id = primitive["id"].as_str().unwrap_or_default();
            let name = format!("power_unit_{id}");
            let numbers = |value: &Value| -> Option<[f64; 3]> {
                let list = value.as_array()?;
                let [x, y, z] = list.as_slice() else {
                    return None;
                };
                Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])
            };
            let axes = ["x_axis", "y_axis", "z_axis"].map(|key| numbers(&primitive[key]));
            let (Some(centre), Some(dimensions), [Some(x), Some(y), Some(z)]) = (
                numbers(&primitive["center_mm"]),
                numbers(&primitive["dimensions_mm"]),
                axes,
            ) else {
                return Err(format!("{name}: the solved box is incomplete"));
            };
            let body = bodies
                .iter()
                .find(|body| body["name"] == name.as_str())
                .ok_or_else(|| format!("{name}: no solid for the solved box"))?;
            let reopened: Option<[[f64; 3]; 2]> =
                serde_json::from_value(body["reopened_bounds_mm"].clone()).ok();
            let volume = body["reopened_volume_mm3"].as_f64();
            let (Some([lower, upper]), Some(volume)) = (reopened, volume) else {
                return Err(format!("{name}: the reopened solid has no measurements"));
            };
            let reach = |i: usize| {
                [x, y, z]
                    .iter()
                    .zip(dimensions)
                    .map(|(axis, length)| axis[i].abs() * length / 2.)
                    .sum::<f64>()
            };
            let expected = [
                [0, 1, 2].map(|i| centre[i] - reach(i)),
                [0, 1, 2].map(|i| centre[i] + reach(i)),
            ];
            let error = (0..3)
                .flat_map(|i| [(lower[i] - expected[0][i]).abs(), (upper[i] - expected[1][i]).abs()])
                .fold(0., f64::max);
            let expected_volume: f64 = dimensions.iter().product();
            let relative = (volume - expected_volume).abs() / expected_volume;
            let passed = error.is_finite() && error <= 0.1 && relative.is_finite() && relative <= 0.001;
            if !passed {
                return Err(format!(
                    "{name}: geometry differs (bounds {error:.6} mm, volume {relative:.6})"
                ));
            }
            rows.push(json!({
                "body": name, "expected_bbox_mm": {"min": expected[0], "max": expected[1]},
                "max_error_mm": error, "expected_volume_mm3": expected_volume,
                "relative_volume_error": relative, "closed": true, "passed": true,
            }));
        }
        Ok(rows)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use cap_std::ambient_authority;

        /// One solved box (rotated 90 degrees about Z) and the solid reopened from it.
        fn box_and_solid() -> (Value, Value) {
            let plan = json!({"power_unit": {"primitives": [{
                "id": "housing", "kind": "oriented_box", "center_mm": [10., 20., 30.],
                "x_axis": [0., 1., 0.], "y_axis": [-1., 0., 0.], "z_axis": [0., 0., 1.],
                "dimensions_mm": [100., 40., 20.],
            }]}});
            let report = json!({"bodies": [{
                "name": "power_unit_housing", "reopened_volume_mm3": 80000.,
                "reopened_bounds_mm": [[-10., -30., 20.], [30., 70., 40.]],
            }]});
            (plan, report)
        }

        #[test]
        fn a_solid_that_matches_its_solved_box_is_checked() {
            let (plan, report) = box_and_solid();
            let rows = power_unit_checks(&plan, &report).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0]["body"], "power_unit_housing");
            assert_eq!(rows[0]["expected_bbox_mm"]["min"], json!([-10., -30., 20.]));
            assert_eq!(rows[0]["expected_bbox_mm"]["max"], json!([30., 70., 40.]));
            assert_eq!(rows[0]["expected_volume_mm3"], 80000.);
            assert_eq!(rows[0]["passed"], true);
        }

        #[test]
        fn a_solid_that_differs_from_its_solved_box_refuses_the_build() {
            let (plan, report) = box_and_solid();
            let mut moved = report.clone();
            moved["bodies"][0]["reopened_bounds_mm"][1][0] = json!(30.2);
            let error = power_unit_checks(&plan, &moved).unwrap_err();
            assert!(error.starts_with("power_unit_housing: geometry differs"), "{error}");
            let mut thin = report.clone();
            thin["bodies"][0]["reopened_volume_mm3"] = json!(79000.);
            assert!(power_unit_checks(&plan, &thin).unwrap_err().contains("volume"));
            let mut missing = report;
            missing["bodies"] = json!([]);
            assert!(power_unit_checks(&plan, &missing).unwrap_err().contains("no solid"));
        }

        #[test]
        fn a_plan_without_solved_boxes_has_nothing_to_check() {
            assert!(power_unit_checks(&json!({}), &json!({})).unwrap().is_empty());
        }

        #[test]
        fn windows_rename_name_reserves_a_utf16_terminator() {
            let name = format!("{}a", "\u{1d11e}".repeat(63));
            let (buffer, bytes) = windows_rename_name(&name).unwrap();
            assert_eq!(bytes, 254);
            assert_eq!(buffer[..127], name.encode_utf16().collect::<Vec<_>>());
            assert_eq!(buffer[127], 0);

            for name in ["a".repeat(128), "\u{1d11e}".repeat(64)] {
                assert_eq!(
                    windows_rename_name(&name).unwrap_err().kind(),
                    io::ErrorKind::InvalidInput
                );
            }
        }

        fn output(root: &Path) -> OutputDirectory {
            OutputDirectory {
                dir: Dir::open_ambient_dir(root, ambient_authority()).unwrap(),
                path: root.to_owned(),
            }
        }

        fn names(root: &Path) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(root)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }

        #[test]
        fn a_folder_is_published_whole_under_the_path_its_contents_were_told() {
            let temp = tempfile::tempdir().unwrap();
            let output = output(temp.path());
            let mut told = None;
            let folder = output
                .publish_with("study", |folder| {
                    // Nothing is published while the contents are prepared.
                    told = Some((folder.to_owned(), names(temp.path())));
                    vec![("a.txt", b"one".to_vec()), ("b.txt", b"two".to_vec())]
                })
                .unwrap();
            let (told, before) = told.unwrap();
            assert_eq!(told, folder);
            assert!(before.is_empty(), "{before:?}");
            assert!(folder.starts_with(temp.path()));
            assert_eq!(
                names(temp.path()),
                [folder.file_name().unwrap().to_str().unwrap()]
            );
            assert_eq!(names(&folder), ["a.txt", "b.txt"]);
            let other = output.publish_with("study", |_| vec![]).unwrap();
            assert_ne!(other, folder);
        }

        #[test]
        fn a_failed_write_publishes_nothing_and_says_so() {
            let temp = tempfile::tempdir().unwrap();
            // The second file cannot be written: its name is a path into a missing folder.
            let error = output(temp.path())
                .publish_with("study", |_| {
                    vec![
                        ("a.txt", b"one".to_vec()),
                        ("missing/b.txt", b"two".to_vec()),
                    ]
                })
                .unwrap_err();
            assert_eq!(
                publish_error(&error).message,
                "Could not write the build files."
            );
            assert!(names(temp.path()).is_empty());
        }

        #[test]
        fn a_folder_that_cannot_be_removed_is_named_in_the_error() {
            let temp = tempfile::tempdir().unwrap();
            strand_staging(true);
            let error = output(temp.path())
                .publish_with("study", |_| vec![("a.txt", b"one".to_vec())])
                .unwrap_err();
            strand_staging(false);
            let left = names(temp.path());
            assert_eq!(left.len(), 1, "the staging folder stays: {left:?}");
            assert_eq!(
                publish_error(&error).message,
                format!(
                    "Could not write the build files, and could not remove the unfinished folder {}.",
                    temp.path().join(&left[0]).display()
                )
            );
        }

        #[test]
        fn incomplete_builds_and_existing_destinations_are_preserved() {
            let temp = tempfile::tempdir().unwrap();
            let output = OutputDirectory {
                dir: Dir::open_ambient_dir(temp.path(), ambient_authority()).unwrap(),
                path: temp.path().to_owned(),
            };
            let files = [("document.json", b"{}".to_vec())];
            let invalid_files = [files[0].clone(), files[0].clone()];
            assert!(output
                .publish_named(".staging", "failed", &invalid_files)
                .is_err());
            assert_eq!(output.dir.entries().unwrap().count(), 0);

            output.dir.create_dir("existing").unwrap();
            assert!(output
                .publish_named(".staging", "existing", &files)
                .is_err());
            assert_eq!(output.dir.entries().unwrap().count(), 1);
            assert_eq!(
                output
                    .dir
                    .open_dir("existing")
                    .unwrap()
                    .entries()
                    .unwrap()
                    .count(),
                0
            );

            output
                .publish_named(".staging", "complete", &files)
                .unwrap();
            assert_eq!(output.dir.read("complete/document.json").unwrap(), b"{}");
        }
    }
}
