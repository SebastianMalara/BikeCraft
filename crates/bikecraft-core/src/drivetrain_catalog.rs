//! Published component constraints, evaluated separately from generic study geometry.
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
    json!({"id":record["id"],"status":status,"checks":checks})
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
