//! Published component constraints, evaluated separately from generic study geometry.
use crate::{models::FrameSpec, CoreError, CoreResult, Resources};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

pub(super) fn check(ok: Option<bool>) -> Value {
    let (status, reason) = match ok {
        Some(true) => ("compatible", "matches_published_requirement"),
        Some(false) => ("incompatible", "differs_from_published_requirement"),
        None => ("unknown", "missing_published_or_project_value"),
    };
    json!({"status":status,"reason":reason})
}

pub(super) fn member<T: PartialEq>(actual: Option<T>, allowed: impl Iterator<Item = T>) -> Value {
    let allowed: Vec<_> = allowed.collect();
    check(
        actual
            .filter(|_| !allowed.is_empty())
            .map(|x| allowed.contains(&x)),
    )
}

pub(super) fn range(actual: f64, min: &Value, max: &Value) -> Value {
    let (min, max) = (min.as_f64(), max.as_f64());
    check(
        (min.is_some() || max.is_some()).then(|| {
            min.is_none_or(|x| actual >= x - 1e-8) && max.is_none_or(|x| actual <= x + 1e-8)
        }),
    )
}

pub(super) fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

pub(super) fn report(record: &Value, checks: Map<String, Value>) -> Value {
    super::assert_drive_check_keys(&checks);
    let status = if checks.values().any(|c| c["status"] == "incompatible") {
        "incompatible"
    } else if checks.values().any(|c| c["status"] == "warning") {
        "warning"
    } else if checks.is_empty() || checks.values().any(|c| c["status"] == "unknown") {
        "unknown"
    } else {
        "compatible"
    };
    let mut result = json!({"id":record["id"],"status":status,"checks":checks});
    if record["unofficial_values"]
        .as_object()
        .is_some_and(|fields| !fields.is_empty())
    {
        result["unofficial_values"] = record["unofficial_values"].clone();
        result["name"] = record["name"].clone();
    }
    result
}

pub(super) fn unofficial(record: &Value, field: &str) -> bool {
    record["unofficial_values"][field]["note_only"] == false
}

#[derive(Clone, Copy)]
pub(super) struct SurroundingDrive {
    pub ring_count: usize,
    pub cog_count: usize,
    pub smallest_ring: u32,
    pub largest_ring: u32,
    pub smallest_cog: u32,
    pub largest_cog: u32,
    pub front_chainline_mm: f64,
}

fn fit_member<T: PartialEq + Serialize>(
    actual: Option<T>,
    allowed: impl Iterator<Item = T>,
) -> Value {
    let allowed: Vec<_> = allowed.collect();
    let mut result = member(actual.as_ref(), allowed.iter());
    result["required"] = json!(actual);
    result["component"] = json!(allowed);
    result
}

fn fit_range(actual: f64, min: &Value, max: &Value, tooth_margin: bool) -> Value {
    let mut result = range(actual, min, max);
    result["required"] = json!(actual);
    result["component"] = json!({"min":min,"max":max});
    // #183's provisional band covers positive tooth limits, not fixed sizes or 1×.
    if tooth_margin && result["status"] == "incompatible" && (min.is_null() || min != max) {
        let below = min.as_f64().filter(|limit| actual < *limit - 1e-8);
        let above = max.as_f64().filter(|limit| actual > *limit + 1e-8);
        if below
            .or(above)
            .is_some_and(|limit| limit > 0. && (actual - limit).abs() <= 0.07 * limit + 1e-8)
        {
            result["status"] = json!("warning");
            result["reason"] = json!("within_derailleur_margin");
        }
    }
    result
}

fn interface(record: &Value, key: &str) -> Option<String> {
    record["interfaces"][key].as_str().map(str::to_owned)
}

pub(super) fn crankset_fit(record: &Value, rear_speeds: usize) -> Value {
    let declared = record["drivetrain"]["rear_speeds"].as_u64().or_else(|| {
        let (_, speeds) = record["interfaces"]["drivetrain_configuration"]
            .as_str()?
            .split_once('x')?;
        speeds.parse().ok()
    });
    let mut checks = Map::new();
    if let Some(speeds) = declared {
        checks.insert(
            "crankset_rear_speeds".into(),
            fit_member(Some(rear_speeds as u64), std::iter::once(speeds)),
        );
    }
    report(record, checks)
}

pub(super) fn chain_fit<'a>(
    record: &Value,
    rear_speeds: usize,
    parts: impl IntoIterator<Item = (&'static str, Option<&'a Value>)>,
) -> Value {
    let speeds = list(&record["drivetrain"]["rear_speed_options"]).filter_map(Value::as_u64);
    let mut checks = Map::new();
    checks.insert(
        "chain_speeds".into(),
        fit_member(Some(rear_speeds as u64), speeds),
    );
    let systems = |record: &Value| {
        interface(record, "chain_systems").map(|value| {
            value
                .split(',')
                .map(str::trim)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
    };
    let declared = systems(record);
    for (key, part) in parts {
        if let (Some(component), Some(required)) = (&declared, part.and_then(systems)) {
            let mut result = check(Some(
                component.iter().any(|system| required.contains(system)),
            ));
            result["required"] = json!(required);
            result["component"] = json!(component);
            checks.insert(key.into(), result);
        }
    }
    report(record, checks)
}

pub(super) fn derailleur(
    record: &Value,
    mount: Option<&str>,
    clamp_diameter_mm: Option<f64>,
    drive: SurroundingDrive,
    front: bool,
    cassette: Option<&Value>,
) -> Value {
    let specs = &record["drivetrain"];
    let mounts = || list(&specs["mounts"]).filter_map(Value::as_str);
    let mut checks = Map::new();
    checks.insert("mount".into(), fit_member(mount, mounts()));
    let mut speeds = fit_member(
        Some(drive.cog_count as u64),
        list(&specs["rear_speed_options"])
            .chain(std::iter::once(&specs["rear_speeds"]))
            .filter_map(Value::as_u64),
    );
    // The listed speed count alone cannot rule out rear indexing.
    if !front && speeds["status"] == "incompatible" {
        speeds["status"] = json!("warning");
        speeds["reason"] = json!("check_cable_pull");
    }
    checks.insert("rear_speeds".into(), speeds);
    let front_difference = f64::from(drive.largest_ring - drive.smallest_ring);
    if let Some(cassette) = cassette {
        let cassette_system = interface(cassette, "shift_ecosystem");
        let component_system = interface(record, "shift_ecosystem");
        if cassette_system.is_some() && component_system.is_some() {
            checks.insert(
                "shift_ecosystem".into(),
                fit_member(cassette_system, component_system.into_iter()),
            );
        }
    }
    let mut preset = Map::new();
    if front {
        checks.insert(
            "front_speeds".into(),
            fit_member(
                Some(drive.ring_count as u64),
                specs["front_speeds"].as_u64().into_iter(),
            ),
        );
        checks.insert(
            "largest_ring".into(),
            fit_range(
                f64::from(drive.largest_ring),
                &specs["largest_ring_min_teeth"],
                &specs["largest_ring_max_teeth"],
                true,
            ),
        );
        checks.insert(
            "capacity".into(),
            fit_range(
                front_difference,
                &Value::Null,
                &specs["capacity_teeth"],
                true,
            ),
        );
        let chainline = &record["dimensions_mm"]["chainline"];
        checks.insert(
            "chainline".into(),
            fit_range(drive.front_chainline_mm, chainline, chainline, false),
        );
        if mount == Some("clamp_band") {
            checks.insert(
                "clamp_diameter".into(),
                fit_member(
                    clamp_diameter_mm,
                    list(&specs["clamp_diameters_mm"]).filter_map(Value::as_f64),
                ),
            );
        }
        let mount = match mount {
            Some(mount) => mounts().find(|candidate| *candidate == mount),
            None => mounts().next().filter(|_| mounts().count() == 1),
        };
        let family = match mount {
            Some("braze_on") => Some("braze_on"),
            Some("clamp_band") => Some("clamp"),
            Some("direct_mount") => Some("direct"),
            _ => None,
        };
        if let Some(family) = family {
            preset.insert("mount_family".into(), json!(family));
        }
    } else {
        checks.insert(
            "largest_cog".into(),
            fit_range(
                f64::from(drive.largest_cog),
                &specs["largest_cog_min_teeth"],
                &specs["largest_cog_max_teeth"],
                true,
            ),
        );
        // The listed top sprocket is the smallest the derailleur reaches, not an
        // exact size: a larger smallest cog (11T on a 10T derailleur) fits.
        checks.insert(
            "smallest_cog".into(),
            fit_range(
                f64::from(drive.smallest_cog),
                &specs["smallest_cog_min_teeth"],
                &Value::Null,
                true,
            ),
        );
        checks.insert(
            "capacity".into(),
            fit_range(
                front_difference + f64::from(drive.largest_cog - drive.smallest_cog),
                &Value::Null,
                &specs["capacity_teeth"],
                true,
            ),
        );
        checks.insert(
            "front_difference".into(),
            fit_range(
                front_difference,
                &Value::Null,
                &specs["max_front_difference_teeth"],
                true,
            ),
        );
        if specs["front_speeds"].is_number() {
            checks.insert(
                "front_speeds".into(),
                fit_member(
                    Some(drive.ring_count as u64),
                    specs["front_speeds"].as_u64().into_iter(),
                ),
            );
        }
        for field in ["guide_teeth", "tension_teeth"] {
            if specs[field].is_u64() {
                preset.insert(field.into(), specs[field].clone());
            }
        }
    }
    let mut result = report(record, checks);
    result["study_preset"] = json!(preset);
    result["manufacturer_geometry_status"] = json!("unknown");
    result
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PickerGear {
    teeth: u32,
    chainline_mm: f64,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PickerSelection {
    chainrings: Vec<PickerGear>,
    cassette: Vec<PickerGear>,
    crankset_id: Option<String>,
    chain_id: Option<String>,
    cassette_id: Option<String>,
    front_derailleur_id: Option<String>,
    rear_derailleur_id: Option<String>,
    front_derailleur_mount: Option<String>,
    rear_derailleur_mount: Option<String>,
    front_clamp_diameter_mm: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickerCandidate {
    id: String,
    gears: Option<Vec<PickerGear>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum PickerSlot {
    Chain,
    Crankset,
    Cassette,
    FrontDerailleur,
    RearDerailleur,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickerRequest {
    selection: PickerSelection,
    slot: PickerSlot,
    candidates: Vec<PickerCandidate>,
}

impl SurroundingDrive {
    pub(super) fn from_gears(
        rings: impl Iterator<Item = (u32, f64)>,
        cogs: impl Iterator<Item = u32>,
    ) -> CoreResult<Self> {
        let (rings, mut lines): (Vec<_>, Vec<_>) = rings.unzip();
        let cogs: Vec<_> = cogs.collect();
        if rings.is_empty() || cogs.is_empty() {
            return Err(CoreError::validation(
                "The drivetrain requires chainring and cassette teeth",
            ));
        }
        lines.sort_by(f64::total_cmp);
        let front_chainline_mm = match lines.as_slice() {
            [inner, outer] => (inner + outer) / 2.,
            _ => lines[lines.len() / 2],
        };
        Ok(Self {
            ring_count: rings.len(),
            cog_count: cogs.len(),
            smallest_ring: *rings.iter().min().unwrap(),
            largest_ring: *rings.iter().max().unwrap(),
            smallest_cog: *cogs.iter().min().unwrap(),
            largest_cog: *cogs.iter().max().unwrap(),
            front_chainline_mm,
        })
    }
}

pub(crate) fn picker(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let request: PickerRequest = serde_json::from_value(payload.clone())
        .map_err(|error| CoreError::validation(error.to_string()))?;
    let selection = &request.selection;
    let lookup =
        |id: Option<&str>, kind| id.and_then(|id| resources.drivetrain_component(id, kind).ok());
    let mut results = Vec::with_capacity(request.candidates.len());
    for candidate in request.candidates {
        let id = Some(candidate.id.as_str());
        let mut reports = Vec::new();
        let (rings, cogs, crankset_id, cassette_id) = match request.slot {
            PickerSlot::Crankset => (
                candidate.gears.as_ref().unwrap_or(&selection.chainrings),
                &selection.cassette,
                id,
                selection.cassette_id.as_deref(),
            ),
            PickerSlot::Cassette => (
                &selection.chainrings,
                candidate.gears.as_ref().unwrap_or(&selection.cassette),
                selection.crankset_id.as_deref(),
                id,
            ),
            _ => (
                &selection.chainrings,
                &selection.cassette,
                selection.crankset_id.as_deref(),
                selection.cassette_id.as_deref(),
            ),
        };
        let drive = SurroundingDrive::from_gears(
            rings.iter().map(|gear| (gear.teeth, gear.chainline_mm)),
            cogs.iter().map(|gear| gear.teeth),
        )?;
        let cassette = lookup(cassette_id, "cassette");
        let gear_picker = matches!(request.slot, PickerSlot::Crankset | PickerSlot::Cassette);
        if gear_picker {
            if let Some(record) = lookup(crankset_id, "crankset") {
                reports.push(crankset_fit(record, drive.cog_count));
            }
        }
        let front_candidate = matches!(request.slot, PickerSlot::FrontDerailleur);
        let rear_candidate = matches!(request.slot, PickerSlot::RearDerailleur);
        let front = lookup(
            if front_candidate {
                id
            } else {
                selection.front_derailleur_id.as_deref()
            },
            "front_derailleur",
        );
        let rear = lookup(
            if rear_candidate {
                id
            } else {
                selection.rear_derailleur_id.as_deref()
            },
            "rear_derailleur",
        );
        let chain_candidate = matches!(request.slot, PickerSlot::Chain);
        if let Some(chain) = lookup(
            if chain_candidate {
                id
            } else {
                selection.chain_id.as_deref()
            },
            "chain",
        ) {
            reports.push(chain_fit(
                chain,
                drive.cog_count,
                [
                    ("cassette_chain", cassette),
                    ("crankset_chain", lookup(crankset_id, "crankset")),
                    ("front_derailleur_chain", front),
                    ("rear_derailleur_chain", rear),
                ],
            ));
        }
        for (record, mount, diameter, is_front, is_candidate) in [
            (
                front,
                selection.front_derailleur_mount.as_deref(),
                selection.front_clamp_diameter_mm,
                true,
                front_candidate,
            ),
            (
                rear,
                selection.rear_derailleur_mount.as_deref(),
                None,
                false,
                rear_candidate,
            ),
        ] {
            if let Some(record) = record.filter(|_| gear_picker || is_candidate) {
                reports.push(derailleur(
                    record, mount, diameter, drive, is_front, cassette,
                ));
            }
        }
        let mut problems = Map::new();
        for row in reports {
            if let Some(checks) = row["checks"].as_object() {
                for (key, check) in checks {
                    let affected = match request.slot {
                        PickerSlot::Crankset => matches!(
                            key.as_str(),
                            "crankset_rear_speeds"
                                | "front_speeds"
                                | "largest_ring"
                                | "capacity"
                                | "front_difference"
                                | "chainline"
                                | "crankset_chain"
                        ),
                        PickerSlot::Cassette => matches!(
                            key.as_str(),
                            "rear_speeds"
                                | "crankset_rear_speeds"
                                | "largest_cog"
                                | "smallest_cog"
                                | "capacity"
                                | "shift_ecosystem"
                                | "chain_speeds"
                                | "cassette_chain"
                        ),
                        PickerSlot::FrontDerailleur => {
                            !key.ends_with("_chain") && key != "chain_speeds"
                                || key == "front_derailleur_chain"
                        }
                        PickerSlot::RearDerailleur => {
                            !key.ends_with("_chain") && key != "chain_speeds"
                                || key == "rear_derailleur_chain"
                        }
                        PickerSlot::Chain => true,
                    };
                    if !affected {
                        continue;
                    }
                    let unknown_speed = !gear_picker
                        && matches!(key.as_str(), "rear_speeds" | "chain_speeds")
                        && check["status"] == "unknown";
                    if unknown_speed
                        || matches!(check["status"].as_str(), Some("incompatible" | "warning"))
                    {
                        // Keep the strongest result when two installed parts constrain the same value.
                        let rank = |entry: &Value| match entry["status"].as_str() {
                            Some("incompatible") => 2,
                            Some("warning") => 1,
                            _ => 0,
                        };
                        if problems.get(key).is_none_or(|old| rank(check) > rank(old)) {
                            problems.insert(key.clone(), check.clone());
                        }
                    }
                }
            }
        }
        results.push(problems);
    }
    Ok(json!({"problems":results}))
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FrameFit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rear_dropout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rear_axle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rear_axle_diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rear_torque_reaction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gearbox_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gearbox_clearance_verified: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gearbox_stock_sprocket: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drive_line: Option<DriveLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rear_sprocket_interface: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motor_torque_nm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_shell_standard: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_shell_chamfered: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_shell_chamfer_od_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_shell_id_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chainring_bcd_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_chainline_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_torque_arm_attached: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_mount_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ebike: Option<bool>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum DriveLine {
    Chain,
    Belt,
}

pub(super) fn internal_drive(
    record: &Value,
    declaration: &FrameFit,
    frame: &FrameSpec,
    rear_line: f64,
    drive: SurroundingDrive,
    gearing_known: bool,
) -> Value {
    let specs = &record["drivetrain"];
    let fit = &specs["fit"];
    let dims = &record["dimensions_mm"];
    let mut checks = Map::new();
    let matches = |field: &str, observed: Option<&str>| {
        member(observed, list(&fit[field]).filter_map(Value::as_str))
    };
    let single = drive.ring_count == 1 && drive.cog_count == 1;
    // A rear hub takes one sprocket; with a chain, the front may still carry
    // two or three chainrings and a front derailleur.
    let rear_hub = matches!(specs["system_type"].as_str(), Some("hub" | "cvt_hub"));
    let one_sprocket = if rear_hub {
        drive.cog_count == 1
    } else {
        single
    };
    if fit["single_sprocket_pair"] == true {
        checks.insert("external_sprockets".into(), check(Some(one_sprocket)));
    }
    if let Some(minimum) = fit["minimum_primary_ratio"].as_f64() {
        checks.insert(
            "primary_ratio".into(),
            check(single.then(|| {
                f64::from(drive.largest_ring) / f64::from(drive.largest_cog) >= minimum - 1e-8
            })),
        );
    }
    let gearbox = specs["system_type"] == "gearbox";
    if gearbox {
        checks.insert(
            "gearbox_mount".into(),
            matches("gearbox_mount", declaration.gearbox_mount.as_deref()),
        );
        let mut clearance = check(declaration.gearbox_clearance_verified);
        if declaration.gearbox_clearance_verified.is_some() {
            clearance["reason"] = json!("project_clearance_check");
        }
        checks.insert("gearbox_clearance".into(), clearance);
    }
    if rear_hub {
        let mut old = range(frame.rear_old, &dims["old"], &dims["old"]);
        if unofficial(record, "dimensions_mm.old") {
            old["provenance"] = json!("third_party");
            old["reason"] = json!(if old["status"] == "compatible" {
                "matches_unofficial_requirement"
            } else {
                "differs_from_unofficial_requirement"
            });
        }
        checks.insert("rear_old".into(), old);
        checks.insert(
            "rear_dropout".into(),
            matches("rear_dropout", declaration.rear_dropout.as_deref()),
        );
        checks.insert(
            "rear_axle".into(),
            matches("rear_axle", declaration.rear_axle.as_deref()),
        );
        checks.insert(
            "rear_torque_reaction".into(),
            matches(
                "rear_torque_reaction",
                declaration.rear_torque_reaction.as_deref(),
            ),
        );
        let modeled_bore = || {
            (declaration.rear_dropout.as_deref() == Some("closed_thru"))
                .then(|| {
                    frame
                        .rear_triangle
                        .as_ref()
                        .map(|rear| rear.dropouts.axle_diameter_mm)
                })
                .flatten()
        };
        let observed_bore = modeled_bore().or(declaration.rear_axle_diameter_mm);
        checks.insert(
            "rear_axle_diameter".into(),
            check(
                observed_bore
                    .zip(dims["axle_diameter"].as_f64())
                    .map(|(actual, expected)| (actual - expected).abs() <= 1e-8),
            ),
        );
    }
    if gearbox || rear_hub {
        let field = match declaration.drive_line {
            Some(DriveLine::Chain) => "chainline",
            Some(DriveLine::Belt) => "beltline",
            None => "",
        };
        let measured = if gearbox {
            drive.front_chainline_mm
        } else {
            rear_line
        };
        let tolerance = dims["line_tolerance"].as_f64().unwrap_or_default();
        let compatibility = dims[field]
            .as_f64()
            .filter(|_| {
                one_sprocket
                    && (!gearbox
                        || record["interfaces"]["chainline_configuration"].is_null()
                        || declaration.gearbox_stock_sprocket == Some(true))
            })
            .map(|expected| (measured - expected).abs() <= tolerance + 1e-8);
        checks.insert("drive_line".into(), check(compatibility));
    }
    let mut result = report(record, checks);
    result["gearing_status"] = json!(if !gearing_known {
        "unknown"
    } else if unofficial(record, "drivetrain.ratios") {
        "unofficial"
    } else {
        "published"
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn gears(teeth: &[u32], chainline_mm: f64) -> Value {
        json!(teeth
            .iter()
            .map(|teeth| json!({"teeth":teeth,"chainline_mm":chainline_mm}))
            .collect::<Vec<_>>())
    }

    fn selection() -> Value {
        json!({
            "chainrings": gears(&[40, 24], 45.),
            "cassette": gears(&[11, 13, 15, 17, 19, 21, 24, 28, 32, 36], 42.)
        })
    }

    #[test]
    fn picker_filters_speeds_tooth_range_and_capacity_with_values() {
        let result = picker(
            &json!({
                "slot":"rear_derailleur", "selection":selection(),
                "candidates":[{"id":"shimano-rd-rx400"}, {"id":"shimano-rd-r9250"},
                    {"id":"shimano-rd-m5130-gs"}, {"id":"sram-rival-mechanical-unidentified"}]
            }),
            &resources(),
        )
        .unwrap();
        let problems = &result["problems"];
        assert_eq!(problems[0], json!({}));
        assert_eq!(problems[1]["rear_speeds"]["status"], "warning");
        assert_eq!(problems[1]["rear_speeds"]["required"], 10);
        assert_eq!(problems[1]["rear_speeds"]["component"], json!([12]));
        assert_eq!(problems[2]["largest_cog"]["status"], "incompatible");
        assert_eq!(problems[2]["capacity"]["required"].as_f64(), Some(41.));
        assert_eq!(problems[2]["capacity"]["component"]["max"], 32);
        assert_eq!(problems[2]["front_difference"]["status"], "incompatible");
        assert_eq!(problems[3]["rear_speeds"]["status"], "unknown");
    }

    #[test]
    fn a_larger_smallest_cog_than_the_derailleur_minimum_fits() {
        // RX822-SGS lists a 10T top sprocket; an 11-51 cassette starts at 11T.
        let selection = json!({
            "chainrings": gears(&[40], 45.),
            "cassette": gears(&[11, 13, 15, 18, 21, 24, 28, 33, 39, 45, 51], 42.)
        });
        let result = picker(
            &json!({"slot":"rear_derailleur", "selection":selection,
                "candidates":[{"id":"shimano-rd-rx822-sgs"}]}),
            &resources(),
        )
        .unwrap();
        let problems = &result["problems"][0];
        assert_eq!(
            problems,
            &json!({"rear_speeds": {"status": "warning", "reason": "check_cable_pull",
                                     "required": 11, "component": [12]}})
        );
    }

    #[test]
    fn picker_rechecks_selected_parts_when_either_gear_set_changes() {
        let mut selected = selection();
        selected["rear_derailleur_id"] = json!("shimano-rd-rx400");
        let result = picker(
            &json!({
                "slot":"cassette", "selection":selected,
                "candidates":[
                    {"id":"test-cassette", "gears":gears(&[11,13,15,17,19,21,24,28,32,37],42.)},
                    {"id":"test-cassette", "gears":gears(&[10,13,15,17,19,21,24,28,32,40],42.)}
                ]
            }),
            &resources(),
        )
        .unwrap();
        assert_eq!(result["problems"][0]["largest_cog"]["status"], "warning");
        assert_eq!(result["problems"][0]["capacity"]["status"], "warning");
        assert_eq!(
            result["problems"][1]["smallest_cog"]["status"],
            "incompatible"
        );
        assert_eq!(
            result["problems"][1]["largest_cog"]["status"],
            "incompatible"
        );

        let result = picker(
            &json!({
                "slot":"crankset", "selection":selected,
                "candidates":[
                    {"id":"test-crankset", "gears":gears(&[40,24],45.)},
                    {"id":"shimano-fc-rx820-2", "gears":gears(&[48,31],47.)}
                ]
            }),
            &resources(),
        )
        .unwrap();
        assert_eq!(result["problems"][0], json!({}));
        assert_eq!(
            result["problems"][1]["crankset_rear_speeds"]["component"],
            json!([12])
        );
        assert_eq!(
            result["problems"][1]["front_difference"]["status"],
            "warning"
        );
    }

    #[test]
    fn picker_checks_documented_front_fit_and_cassette_ecosystem() {
        let mut selected = selection();
        selected["cassette_id"] = json!("shimano-cs-hg710-12");
        let resources = resources();
        let front = resources
            .drivetrain_components
            .values()
            .find(|row| row["model"] == "FD-RX820")
            .unwrap();
        let result = picker(
            &json!({
                "slot":"front_derailleur", "selection":selected, "candidates":[{"id":front["id"]}]
            }),
            &resources,
        )
        .unwrap();
        assert_eq!(
            result["problems"][0]["largest_ring"]["status"],
            "incompatible"
        );
        assert_eq!(result["problems"][0]["chainline"]["status"], "incompatible");
        assert_eq!(
            result["problems"][0]["rear_speeds"]["status"],
            "incompatible"
        );
        let result = picker(
            &json!({
                "slot":"rear_derailleur", "selection":selected,
                "candidates":[{"id":"shimano-rd-m5130-gs"}]
            }),
            &resources,
        )
        .unwrap();
        assert_eq!(
            result["problems"][0]["shift_ecosystem"]["status"],
            "incompatible"
        );
    }

    #[test]
    fn chain_picker_checks_compatible_chain_families_independently_of_speed() {
        let resources = resources();
        let mut selected = selection();
        selected["rear_derailleur_id"] = json!("shimano-rd-rx400");
        let result = picker(
            &json!({
                "slot":"chain", "selection":selected, "candidates":[
                    {"id":"shimano-cn-hg54"}, {"id":"shimano-cn-lg500"}, {"id":"shimano-cn-m8100"},
                ]
            }),
            &resources,
        )
        .unwrap();
        assert_eq!(result["problems"][0], json!({}));
        assert_eq!(
            result["problems"][1]["rear_derailleur_chain"]["required"],
            json!(["HG-X 10-speed"])
        );
        assert_eq!(
            result["problems"][1]["rear_derailleur_chain"]["status"],
            "incompatible"
        );
        assert_eq!(
            result["problems"][2]["chain_speeds"]["status"],
            "incompatible"
        );

        selected["chain_id"] = json!("shimano-cn-lg500");
        let result = picker(&json!({
            "slot":"rear_derailleur", "selection":selected, "candidates":[{"id":"shimano-rd-rx400"}]
        }), &resources).unwrap();
        assert_eq!(
            result["problems"][0]["rear_derailleur_chain"]["status"],
            "incompatible"
        );
    }

    #[test]
    fn tooth_margin_is_inclusive_and_never_relaxes_zero_or_exact_sizes() {
        assert_eq!(
            fit_range(107., &Value::Null, &json!(100), true)["status"],
            "warning"
        );
        assert_eq!(
            fit_range(108., &Value::Null, &json!(100), true)["status"],
            "incompatible"
        );
        assert_eq!(
            fit_range(1., &Value::Null, &json!(0), true)["status"],
            "incompatible"
        );
        assert_eq!(
            fit_range(44., &json!(43), &json!(43), true)["status"],
            "incompatible"
        );
    }

    #[test]
    fn incompatible_pair_can_be_applied_and_solved_after_reopening() {
        let resources = resources();
        let document = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/assembly_flat.json"
        ))
        .unwrap();
        let added = crate::assembly::add_drivetrain(&document, &json!({}), &resources).unwrap();
        let result = crate::component_catalog::apply(
            &added,
            "rear_derailleur",
            &json!({"id":"shimano-rd-m5130-gs"}),
            &Value::Null,
            &resources,
        )
        .unwrap();
        assert_eq!(result["fit"]["status"], "incompatible");
        let reopened = serde_json::from_str(&result["document"].to_string()).unwrap();
        let resolved = crate::assembly::solve(&reopened, &resources).unwrap();
        assert_eq!(
            resolved["drivetrain"]["catalog"]["rear_derailleur"]["checks"]["capacity"],
            result["fit"]["checks"]["capacity"]
        );
    }
}
