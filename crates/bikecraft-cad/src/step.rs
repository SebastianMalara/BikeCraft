//! Native STEP export of the nominal solids in a resolved BikeCraft CAD plan.
//!
//! Geometry is built and checked in millimetres. Oval sections use periodic
//! cubic B-splines through 96 ellipse points. See the C3 notes in docs/build.

mod geometry;
mod names;
pub mod tasks;
mod validation;

use crate::{Bounds, Plan, Vector};
use cadrum::{Color, Solid, Step, Unit, WriteAssembly};
use serde::Serialize;
use std::{collections::HashSet, fmt, sync::Mutex};
use validation::{bounds_error, relative_error, Reference};

type Result<T> = std::result::Result<T, String>;

// Serialize our STEP exchanges through the native OCCT translator.
static STEP_EXCHANGE: Mutex<()> = Mutex::new(());

/// Job-test barrier. Signal when a marked stage is reached and wait for release.
#[cfg(feature = "worker-hold")]
#[doc(hidden)]
pub fn hold(stage: &str) {
    use std::{fs, path::Path, thread, time::Duration};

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

#[cfg(feature = "worker-hold")]
#[derive(Default)]
struct HeldStepWriter(Vec<u8>);

#[cfg(feature = "worker-hold")]
impl std::io::Write for HeldStepWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        // cadrum flushes its 8192-byte buffer while OCCT is still writing.
        // Ignore the short tail, which can arrive when the stream is destroyed.
        if self.0.is_empty() && data.len() == 8192 {
            hold("step-write");
        }
        self.0.write(data)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// STEP file contents and the checks completed before returning them.
#[derive(Debug, Serialize)]
pub struct StepExport {
    /// ISO 10303-21 text, suitable for writing directly as a .step file.
    pub step: String,
    pub report: ValidationReport,
}

#[derive(Debug, Serialize)]
pub struct ValidationReport {
    pub profile: String,
    pub units: &'static str,
    pub solid_count: usize,
    pub total_expected_volume_mm3: f64,
    pub total_reopened_volume_mm3: f64,
    pub bodies: Vec<BodyValidation>,
    pub limitations: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub omitted: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct BodyValidation {
    pub name: String,
    pub measurement: Measurement,
    pub expected_volume_mm3: f64,
    pub volume_mm3: f64,
    pub reopened_volume_mm3: f64,
    pub volume_relative_tolerance: f64,
    pub expected_bounds_mm: Option<Bounds>,
    pub bounds_mm: Bounds,
    pub reopened_bounds_mm: Bounds,
    pub bounds_tolerance_mm: f64,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Measurement {
    KernelIntegral,
    /// The kernel's adaptive integral, span by span (a loft through many sections).
    AdaptiveIntegral,
    Tessellation,
}

fn kernel_error<E: fmt::Debug>(context: &str) -> impl Fn(E) -> String + '_ {
    move |err| format!("{context}: {err:?}")
}

/// Export all bodies in plan order, or one body selected by its exact name.
/// A failed build, measurement, naming pass, or STEP readback returns an error
/// without an output file. The report concerns the nominal bodies in the plan.
pub fn export(plan: &Plan, body_name: Option<&str>) -> Result<StepExport> {
    if plan.version != 1 || plan.units != "mm" || plan.bodies.is_empty() {
        return Err("STEP requires a version 1 millimetre plan with at least one body".into());
    }
    let mut names = HashSet::new();
    for body in &plan.bodies {
        if body.name.trim().is_empty() || !names.insert(body.name.as_str()) {
            return Err(format!(
                "invalid or duplicate STEP body name {:?}",
                body.name
            ));
        }
    }
    let bodies = plan
        .bodies
        .iter()
        .filter(|body| body_name.is_none_or(|name| body.name == name))
        .collect::<Vec<_>>();
    if bodies.is_empty() {
        return Err(format!(
            "unknown STEP body {:?}",
            body_name.unwrap_or_default()
        ));
    }

    let mut solids = Vec::with_capacity(bodies.len());
    let mut references = Vec::with_capacity(bodies.len());
    let mut rows = Vec::with_capacity(bodies.len());
    for body in &bodies {
        let context = |message| format!("{}: {message}", body.name);
        let reference = Reference::from_shape(&body.shape).map_err(context)?;
        let mut solid = geometry::build(&body.shape).map_err(context)?;
        if let Some(color) = &body.color {
            solid = solid.color(
                color
                    .parse::<Color>()
                    .map_err(kernel_error("invalid body colour"))
                    .map_err(context)?,
            );
        }
        let (volume, bounds) = reference.validate(&solid).map_err(context)?;
        rows.push(BodyValidation {
            name: body.name.clone(),
            measurement: reference.method,
            expected_volume_mm3: reference.volume,
            volume_mm3: volume,
            reopened_volume_mm3: 0.0,
            volume_relative_tolerance: reference.volume_tolerance,
            expected_bounds_mm: reference.bounds,
            bounds_mm: bounds,
            reopened_bounds_mm: bounds,
            bounds_tolerance_mm: reference.bounds_tolerance,
        });
        solids.push(solid);
        references.push(reference);
    }

    let (step, reopened) = write_named(
        &solids,
        bodies.iter().map(|body| body.name.as_str()),
        &plan.omitted,
    )?;
    if reopened.len() != rows.len() {
        return Err(format!(
            "STEP readback contains {} solids, expected {}",
            reopened.len(),
            rows.len()
        ));
    }
    for ((row, reference), solid) in rows.iter_mut().zip(&references).zip(&reopened) {
        let (volume, bounds) = reference
            .validate(solid)
            .map_err(|error| format!("{} after STEP readback: {error}", row.name))?;
        let delta = bounds_error(row.bounds_mm, bounds);
        if delta > reference.bounds_tolerance {
            return Err(format!(
                "{}: STEP readback changed body bounds by {delta:.6} mm",
                row.name
            ));
        }
        if relative_error(volume, row.volume_mm3) > reference.volume_tolerance {
            return Err(format!("{}: STEP readback changed body volume", row.name));
        }
        row.reopened_volume_mm3 = volume;
        row.reopened_bounds_mm = bounds;
    }
    let report = ValidationReport {
        profile: plan.profile.clone(),
        units: "mm",
        solid_count: rows.len(),
        total_expected_volume_mm3: rows.iter().map(|row| row.expected_volume_mm3).sum(),
        total_reopened_volume_mm3: rows.iter().map(|row| row.reopened_volume_mm3).sum(),
        bodies: rows,
        limitations: plan.limitations.clone(),
        omitted: plan.omitted.clone(),
    };
    Ok(StepExport { step, report })
}

const OPTIONS: Step = Step {
    assembly: WriteAssembly::Off,
    unit: Unit::Millimeter,
};

/// Millimetre STEP text of `solids` with their `names`, and the solids read back
/// from it, under the exchange lock. A partial model (`omitted`) keeps its warning
/// in the file's header even when the file is separated from the report. Both
/// native STEP writers (the plan export and the tasks) go through here.
fn write_named<'a>(
    solids: impl IntoIterator<Item = &'a Solid>,
    names: impl IntoIterator<Item = &'a str>,
    omitted: &[String],
) -> Result<(String, Vec<Solid>)> {
    let _exchange = STEP_EXCHANGE
        .lock()
        .map_err(|_| "STEP exchange lock is poisoned")?;
    #[cfg(not(feature = "worker-hold"))]
    let mut bytes = Vec::new();
    #[cfg(feature = "worker-hold")]
    let mut bytes = HeldStepWriter::default();
    Solid::write_step(solids, &mut bytes, OPTIONS).map_err(kernel_error("write STEP"))?;
    #[cfg(feature = "worker-hold")]
    let bytes = bytes.0;
    let text = String::from_utf8(bytes).map_err(kernel_error("decode STEP"))?;
    let mut step = names::name_solids(&text, names)?;
    if !omitted.is_empty() {
        let at = step.find("HEADER;").ok_or("Missing STEP header")? + "HEADER;".len();
        let ids = omitted.join(", ").replace(
            |c: char| !c.is_ascii_alphanumeric() && !matches!(c, ',' | '_'),
            " ",
        );
        step.insert_str(at, &format!("\n/* Partial model. Omitted: {ids} */"));
    }
    let reopened =
        Solid::read_step(&mut step.as_bytes(), OPTIONS).map_err(kernel_error("reopen STEP"))?;
    Ok((step, reopened))
}

/// Read STEP text back in millimetres: each solid's kernel volume (mm³) and
/// bounds, in file order. Callers that only received the text use it to check it.
pub fn measure(step: &str) -> Result<Vec<(f64, Bounds)>> {
    let _exchange = STEP_EXCHANGE
        .lock()
        .map_err(|_| "STEP exchange lock is poisoned")?;
    let solids =
        Solid::read_step(&mut step.as_bytes(), OPTIONS).map_err(kernel_error("read STEP"))?;
    Ok(solids
        .iter()
        .map(|solid| (solid.volume(), solid.bounding_box().map(|p| p.to_array())))
        .collect())
}

/// Read STEP text back and tessellate each solid finely: its surface points, in file
/// order, for checks of where a cut lies (a bore's wall, a recess floor).
pub fn surface_points(step: &str) -> Result<Vec<Vec<Vector>>> {
    let _exchange = STEP_EXCHANGE
        .lock()
        .map_err(|_| "STEP exchange lock is poisoned")?;
    let solids =
        Solid::read_step(&mut step.as_bytes(), OPTIONS).map_err(kernel_error("read STEP"))?;
    solids
        .iter()
        .map(|solid| {
            let mesh = Solid::mesh(
                [solid],
                cadrum::Tessellation {
                    deflection_linear: 0.002,
                    deflection_angular: 0.05,
                    relative_linear: false,
                },
            )
            .map_err(kernel_error("tessellate readback"))?;
            Ok(mesh.vertices.iter().map(|p| p.to_array()).collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shape;

    #[test]
    fn a_baseline_primitive_too_small_for_the_kernel_is_an_error_not_an_abort() {
        // The cavity of this bucket is 1.8e-15 mm wide: positive, so the declared
        // reference accepts it, but OCCT raises a C++ exception for such a box.
        let bucket = Shape::OpenBucket {
            min_mm: [0., 0., 0.],
            max_mm: [10., 10., 10.],
            wall_mm: 4.999999999999999,
        };
        let error = geometry::build(&bucket).unwrap_err();
        assert!(error.contains("box extent"), "{error}");
        let sound = Shape::OpenBucket {
            min_mm: [0., 0., 0.],
            max_mm: [10., 10., 10.],
            wall_mm: 1.,
        };
        assert!(geometry::build(&sound).is_ok());
    }

    #[test]
    fn refuses_an_oval_loft_with_an_incorrect_declared_volume() {
        let mut plan: Plan = serde_json::from_str(include_str!(
            "../../bikecraft-host/tests/fixtures/cad/advanced-tubing.plan.json"
        ))
        .unwrap();
        let body = plan
            .bodies
            .iter_mut()
            .find(|body| matches!(body.shape, Shape::OvalLoft { .. }))
            .unwrap();
        let Shape::OvalLoft { volume_mm3, .. } = &mut body.shape else {
            unreachable!()
        };
        *volume_mm3 *= 1.01;
        let name = body.name.clone();
        let error = export(&plan, Some(&name)).unwrap_err();
        assert!(
            error.starts_with(&name) && error.contains("declared volume"),
            "{error}"
        );
    }
}
