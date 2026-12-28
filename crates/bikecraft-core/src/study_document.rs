//! Portable nominal study envelopes shared by the core and CAD planners.
use serde_json::{json, Map, Value};

#[cfg(not(target_family = "wasm"))]
use crate::object_member;

use crate::{
    assembly, component_library, dispatch, documents, geometry::norm, interfaces::vector,
    special_frames, CoreError, CoreResult, Resources,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Tandem,
    Bakfiets,
    PowerUnit,
}

impl Kind {
    fn read(value: &Value) -> CoreResult<Self> {
        match value.as_str() {
            Some("tandem") => Ok(Self::Tandem),
            Some("bakfiets") => Ok(Self::Bakfiets),
            Some("power_unit") => Ok(Self::PowerUnit),
            _ => Err(invalid()),
        }
    }

    fn operation(self) -> &'static str {
        match self {
            Self::Tandem => "project.tandem",
            Self::Bakfiets => "project.bakfiets",
            Self::PowerUnit => "project.power_unit",
        }
    }

    fn options(self) -> &'static [&'static str] {
        match self {
            Self::Tandem => &["rear_bb"],
            Self::Bakfiets => &["bucket_wall_mm", "tie_rod_interfaces", "handlebar_deg"],
            Self::PowerUnit => &["battery_preset", "housing_preset", "mounting_support"],
        }
    }

    fn incomplete(self) -> &'static str {
        match self {
            Self::Tandem => "Tandem study configuration must contain every resolved field",
            Self::Bakfiets => "Cargo study configuration must contain every resolved field",
            Self::PowerUnit => "Power-unit study configuration must contain every resolved field",
        }
    }

    fn invalid_version(self) -> &'static str {
        match self {
            Self::Tandem => "Unsupported tandem study document version",
            Self::Bakfiets => "Unsupported cargo study document version",
            Self::PowerUnit => "Unsupported power-unit study document version",
        }
    }
}

fn invalid() -> CoreError {
    invalid_with("Invalid study document")
}

fn invalid_with(message: &'static str) -> CoreError {
    CoreError::new("study_document_invalid", "/payload/study", message)
}

// Only fixed messages from the portable study validators may be shown by MCP.
fn rejected(message: &'static str) -> CoreError {
    CoreError::new("study_document_rejected", "/payload/study", message)
}

fn fields<'a>(value: &'a Value, allowed: &[&str]) -> CoreResult<&'a Map<String, Value>> {
    value
        .as_object()
        .filter(|object| object.keys().all(|key| allowed.contains(&key.as_str())))
        .ok_or_else(invalid)
}

fn positive(object: &Map<String, Value>, key: &str) -> CoreResult<f64> {
    object
        .get(key)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.)
        .ok_or_else(invalid)
}

fn axis(
    object: &Map<String, Value>,
    key: &str,
    default: [f64; 3],
    message: &'static str,
) -> CoreResult<[f64; 3]> {
    let point = object
        .get(key)
        .map(|value| vector(value).map_err(|_| invalid()))
        .transpose()?
        .unwrap_or(default);
    if norm(point) <= 1e-9 {
        return Err(invalid_with(message));
    }
    Ok(point)
}

fn normalize_interface(study: &mut Value, key: &str) -> CoreResult<()> {
    let value = &study[key];
    if value.is_null() {
        return Ok(());
    }

    if key == "mounting_support" {
        let support = fields(
            value,
            &[
                "plate_length_mm",
                "plate_height_mm",
                "plate_thickness_mm",
                "hole_diameter_mm",
                "hole_axis",
            ],
        )?;
        let length = positive(support, "plate_length_mm")?;
        let height = positive(support, "plate_height_mm")?;
        let thickness = positive(support, "plate_thickness_mm")?;
        let diameter = positive(support, "hole_diameter_mm")?;
        let axis = axis(
            support,
            "hole_axis",
            [0., 1., 0.],
            "Mounting hole axis must be non-degenerate",
        )?;
        if diameter >= length.min(height) {
            return Err(invalid_with(
                "Mounting hole diameter does not fit the plate",
            ));
        }
        study[key] = json!({
            "plate_length_mm": length, "plate_height_mm": height, "plate_thickness_mm": thickness,
            "hole_diameter_mm": diameter, "hole_axis": axis,
        });
        return Ok(());
    }

    let eye = key == "tie_rod_interfaces";
    let allowed = [
        "width_mm",
        "outer_diameter_mm",
        "bore_diameter_mm",
        "pin_axis",
    ];
    let sizes = fields(value, if eye { &allowed } else { &allowed[..3] })?;
    let width = positive(sizes, "width_mm")?;
    let od = positive(sizes, "outer_diameter_mm")?;
    let bore = positive(sizes, "bore_diameter_mm")?;
    if bore >= od {
        return Err(invalid_with(if eye {
            "Tie-rod eye bore must be smaller than the outer diameter"
        } else {
            "Rear bottom-bracket bore must be smaller than its outer diameter"
        }));
    }
    let mut normalized = json!({"width_mm":width, "outer_diameter_mm":od, "bore_diameter_mm":bore});
    if eye {
        normalized["pin_axis"] = json!(axis(
            sizes,
            "pin_axis",
            [0., 0., 1.],
            "Tie-rod pin axis must be non-degenerate",
        )?);
    }
    study[key] = normalized;
    Ok(())
}

fn profile(study: &mut Value, kind: Kind, creating: bool) -> CoreResult<()> {
    match kind {
        Kind::Tandem => {
            normalize_interface(study, "rear_bb")?;
            let configured = if study["rear_bb"].is_null() {
                "nominal-planar-v1"
            } else {
                "nominal-planar-tandem-rear-bb-v1"
            };
            if creating {
                study["cad_profile"] = json!(configured);
            } else if !matches!(
                study["cad_profile"].as_str(),
                Some("nominal-planar-v1" | "nominal-planar-tandem-rear-bb-v1")
            ) {
                return Err(invalid());
            } else if study["cad_profile"] != configured {
                return Err(invalid_with(
                    "Rear bottom-bracket profile and dimensions must be specified together",
                ));
            }
        }
        Kind::Bakfiets => {
            normalize_interface(study, "tie_rod_interfaces")?;
            let bucket = !study["bucket_wall_mm"].is_null();
            let eyes = !study["tie_rod_interfaces"].is_null();
            if creating && bucket && eyes {
                return Err(rejected(
                    "Choose either the cargo bucket or the tie-rod interface profile",
                ));
            }
            if creating {
                study["cad_profile"] = json!(if bucket {
                    "nominal-long-john-bucket-v1"
                } else if eyes {
                    "nominal-long-john-tie-v1"
                } else {
                    "nominal-long-john-v1"
                });
            }
            let profile = study["cad_profile"].as_str().ok_or_else(invalid)?;
            if !matches!(
                profile,
                "nominal-long-john-v1" | "nominal-long-john-bucket-v1" | "nominal-long-john-tie-v1"
            ) {
                return Err(invalid());
            }
            if bucket != (profile == "nominal-long-john-bucket-v1") {
                return Err(invalid_with(
                    "Cargo profile and bucket wall must be specified together",
                ));
            }
            if eyes != (profile == "nominal-long-john-tie-v1") {
                return Err(invalid_with(if eyes {
                    "Tie-rod interface parameters require the tie-rod profile"
                } else {
                    "Tie-rod interface profile requires explicit eye parameters"
                }));
            }
            if !creating && bucket && bucket_wall(&study["bucket_wall_mm"]).is_none() {
                return Err(invalid_with("Invalid bucket wall thickness"));
            }
        }
        Kind::PowerUnit => {
            normalize_interface(study, "mounting_support")?;
            for key in ["battery_preset", "housing_preset"] {
                if !study[key].is_null() && !study[key].is_object() {
                    return Err(invalid());
                }
            }
        }
    }
    Ok(())
}

fn bucket_wall(wall: &Value) -> Option<f64> {
    wall.as_f64().filter(|wall| (0.5..=30.).contains(wall))
}

fn normalize_project(document: &Value, kind: Kind, creating: bool) -> CoreResult<Value> {
    if document.get("assembly_version").is_some() {
        let assembly = assembly::normalize(document).map_err(|_| invalid())?;
        if kind != Kind::PowerUnit {
            return if creating {
                Err(rejected(match kind {
                    Kind::Tandem => "Tandem CAD study requires a frame document, not an assembly",
                    _ => "Cargo CAD study requires a frame document, not an assembly",
                }))
            } else {
                Err(invalid())
            };
        }
        return Ok(assembly);
    }
    if !creating && document.get("schema_version").is_none() {
        return Err(invalid());
    }
    documents::load_document(document).map_err(|_| invalid())
}

fn solve(kind: Kind, study: &Value, resources: &Resources) -> CoreResult<Value> {
    let source = &study["document"];
    let document = if kind == Kind::PowerUnit {
        source.clone()
    } else {
        special_frames::bare(source)
    };
    let mut payload = json!({"document":document});
    let config = &study["configuration"];
    if !config.is_null() {
        payload["configuration"] = config.clone();
    } else if kind != Kind::PowerUnit && source["special_frame"].is_object() {
        payload["configuration"] = source["special_frame"]["configuration"].clone();
    }
    if kind == Kind::Bakfiets {
        let angle = study["handlebar_deg"].as_f64().filter(|n| n.is_finite());
        payload["handlebar_deg"] = json!(angle
            .ok_or_else(|| { invalid_with("Cargo handlebar angle must be a finite number") })?);
    }
    let report = dispatch(kind.operation(), &payload, resources)?;
    match kind {
        Kind::Tandem if report["frame_connectivity"].is_null() => {
            return Err(rejected("Tandem CAD study requires a spatially connected straight front without custom tubes, sleeves or rear triangle"));
        }
        Kind::Bakfiets if report["state"] != "solved" || report["pose"].is_null() => {
            return Err(rejected("Cargo steering pose is unreachable or singular"));
        }
        Kind::Bakfiets if report["frame_connectivity"].is_null() => return Err(invalid()),
        _ => {}
    }
    if kind != Kind::PowerUnit {
        dispatch(
            "frame.solve",
            &json!({"document":payload["document"]}),
            resources,
        )?;
    }
    if !study["bucket_wall_mm"].is_null() {
        let wall = bucket_wall(&study["bucket_wall_mm"]).ok_or_else(|| {
            rejected("Cargo bucket wall must be a finite thickness between 0.5 and 30 mm")
        })?;
        let min = vector(&report["neutral"]["bucket_min_mm"])?;
        let max = vector(&report["neutral"]["bucket_max_mm"])?;
        let [length, width, height] = crate::geometry::sub(max, min);
        if wall * 2. >= length.min(width) || wall >= height {
            return Err(rejected("Cargo bucket wall leaves no interior"));
        }
    }
    Ok(report)
}

fn preset(preset: &Value, slot: &str) -> CoreResult<Value> {
    let preset = component_library::validate(preset, false)?;
    if preset["family"] != slot {
        return Err(rejected(if slot == "battery" {
            "Expected a battery envelope preset"
        } else {
            "Expected a power-unit housing envelope preset"
        }));
    }
    Ok(preset)
}

fn check_binding(configuration: &Value, preset: &Value, slot: &str) -> CoreResult<()> {
    if slot == "battery" && configuration["battery_mount"] == "none" {
        return Err(rejected(
            "A battery preset requires an active battery mount",
        ));
    }
    if preset["parameters"]
        .as_object()
        .into_iter()
        .flatten()
        .any(|(key, value)| {
            let actual = &configuration[key];
            actual != value
                && match (actual.as_f64(), value.as_f64()) {
                    (Some(actual), Some(expected)) => actual != expected,
                    _ => true,
                }
        })
    {
        return Err(rejected(if slot == "battery" {
            "Battery dimensions differ from the preset; remove the binding or reapply the preset"
        } else {
            "Housing dimensions differ from the preset; remove the binding or reapply the preset"
        }));
    }
    Ok(())
}

fn finish(
    mut study: Value,
    kind: Kind,
    creating: bool,
    resources: &Resources,
) -> CoreResult<(Value, Value)> {
    study["document"] = normalize_project(&study["document"], kind, creating)?;
    profile(&mut study, kind, creating)?;
    let report = solve(kind, &study, resources)?;
    if !creating {
        let supplied = study["configuration"].as_object().ok_or_else(invalid)?;
        let resolved = report["configuration"].as_object().ok_or_else(invalid)?;
        if supplied.len() != resolved.len()
            || supplied.keys().any(|key| !resolved.contains_key(key))
        {
            return Err(rejected(kind.incomplete()));
        }
    }
    study["configuration"] = report["configuration"].clone();
    if kind == Kind::Bakfiets {
        study["handlebar_deg"] = report["handlebar_deg"].clone();
    }
    if kind == Kind::PowerUnit {
        for (key, slot) in [
            ("battery_preset", "battery"),
            ("housing_preset", "power_housing"),
        ] {
            if !study[key].is_null() {
                let validated = preset(&study[key], slot)?;
                check_binding(&study["configuration"], &validated, slot)?;
                study[key] = validated;
            }
        }
    }
    study
        .as_object_mut()
        .expect("study object")
        .retain(|_, value| !value.is_null());
    Ok((study, report))
}

pub(crate) fn resolve(
    study: &Value,
    expected: Option<&Value>,
    resources: &Resources,
) -> CoreResult<(Value, Value)> {
    let kind = Kind::read(&study["kind"])?;
    if expected.is_some_and(|expected| expected != &study["kind"]) {
        return Err(invalid());
    }
    let mut allowed = vec![
        "kind",
        "study_document_version",
        "document",
        "configuration",
    ];
    allowed.extend(kind.options());
    if kind != Kind::PowerUnit {
        allowed.push("cad_profile");
    }
    fields(study, &allowed)?;
    if study.get("study_document_version").is_none() || !study["configuration"].is_object() {
        return Err(invalid());
    }
    if study["study_document_version"].as_u64() != Some(1) {
        return Err(invalid_with(kind.invalid_version()));
    }
    if kind == Kind::Bakfiets && study.get("handlebar_deg").is_none() {
        return Err(invalid());
    }
    finish(study.clone(), kind, false, resources)
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn create(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let kind = Kind::read(&payload["kind"])?;
    let document = object_member(payload, "document")?;
    let mut study = json!({
        "kind":payload["kind"], "study_document_version":1,
        "document":document, "configuration":payload["configuration"],
    });
    let options = kind.options();
    for key in [
        "rear_bb",
        "bucket_wall_mm",
        "tie_rod_interfaces",
        "handlebar_deg",
        "battery_preset",
        "housing_preset",
        "mounting_support",
    ] {
        if let Some(value) = payload.get(key) {
            if !options.contains(&key) {
                return Err(invalid());
            }
            study[key] = value.clone();
        }
    }
    if kind == Kind::Bakfiets && study.get("handlebar_deg").is_none() {
        study["handlebar_deg"] = json!(0.);
    }
    Ok(finish(study, kind, true, resources)?.0)
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn apply_preset(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let slot = match payload["slot"].as_str() {
        Some(slot @ ("battery" | "power_housing")) => slot,
        _ => return Err(invalid()),
    };
    let expected = json!("power_unit");
    let (mut study, _) = resolve(&payload["study"], Some(&expected), resources)?;
    let preset = preset(object_member(payload, "preset")?, slot)?;
    for (key, value) in preset["parameters"].as_object().into_iter().flatten() {
        study["configuration"][key] = value.clone();
    }
    if slot == "battery" {
        check_binding(&study["configuration"], &preset, slot)?;
    }
    study["configuration"] = solve(Kind::PowerUnit, &study, resources)?["configuration"].take();
    study[if slot == "battery" {
        "battery_preset"
    } else {
        "housing_preset"
    }] = preset;
    Ok(study)
}
