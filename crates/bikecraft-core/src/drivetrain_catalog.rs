//! Published component constraints, evaluated separately from generic study geometry.
use crate::models::FrameSpec;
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
    let status = if checks.values().any(|c| c["status"] == "incompatible") {
        "incompatible"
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

pub(super) fn derailleur(
    record: &Value,
    mount: Option<&str>,
    clamp_diameter_mm: Option<f64>,
    drive: SurroundingDrive,
    front: bool,
) -> Value {
    let specs = &record["drivetrain"];
    let mounts = || list(&specs["mounts"]).filter_map(Value::as_str);
    let mut checks = Map::new();
    checks.insert("mount".into(), member(mount, mounts()));
    checks.insert(
        "rear_speeds".into(),
        member(
            Some(drive.cog_count as u64),
            list(&specs["rear_speed_options"])
                .chain(std::iter::once(&specs["rear_speeds"]))
                .filter_map(Value::as_u64),
        ),
    );
    let front_difference = f64::from(drive.largest_ring - drive.smallest_ring);
    let mut preset = Map::new();
    if front {
        checks.insert(
            "front_speeds".into(),
            member(
                Some(drive.ring_count as u64),
                specs["front_speeds"].as_u64().into_iter(),
            ),
        );
        checks.insert(
            "largest_ring".into(),
            range(
                f64::from(drive.largest_ring),
                &specs["largest_ring_min_teeth"],
                &specs["largest_ring_max_teeth"],
            ),
        );
        checks.insert(
            "capacity".into(),
            range(front_difference, &Value::Null, &specs["capacity_teeth"]),
        );
        let chainline = &record["dimensions_mm"]["chainline"];
        checks.insert(
            "chainline".into(),
            range(drive.front_chainline_mm, chainline, chainline),
        );
        if mount == Some("clamp_band") {
            checks.insert(
                "clamp_diameter".into(),
                member(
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
            range(
                f64::from(drive.largest_cog),
                &specs["largest_cog_min_teeth"],
                &specs["largest_cog_max_teeth"],
            ),
        );
        checks.insert(
            "smallest_cog".into(),
            range(
                f64::from(drive.smallest_cog),
                &specs["smallest_cog_min_teeth"],
                &specs["smallest_cog_max_teeth"],
            ),
        );
        checks.insert(
            "capacity".into(),
            range(
                front_difference + f64::from(drive.largest_cog - drive.smallest_cog),
                &Value::Null,
                &specs["capacity_teeth"],
            ),
        );
        checks.insert(
            "front_difference".into(),
            range(
                front_difference,
                &Value::Null,
                &specs["max_front_difference_teeth"],
            ),
        );
        if specs["front_speeds"].is_number() {
            checks.insert(
                "front_speeds".into(),
                member(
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
    if fit["single_sprocket_pair"] == true {
        checks.insert("external_sprockets".into(), check(Some(single)));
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
    let rear_hub = matches!(specs["system_type"].as_str(), Some("hub" | "cvt_hub"));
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
                single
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
