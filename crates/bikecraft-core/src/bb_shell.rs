//! Bottom bracket shell standards and the holes drilled in the shell (#228),
//! and the drilling rows the workshop report lists for every feature hole.
//!
//! The shell is a feature host (`bb_shell`): a straight round member from the
//! drive side (start, −Y) to the left side (end, +Y). The shared placement
//! (#225) puts a hole by clock, 0° at the top and +90° forward, and by offset
//! from the centre plane: reference `joint` `bb`, or `percent` 50, plus
//! `offset_mm` toward the left side.
use crate::{
    accessories::Host,
    interfaces::{add, distance, scale, unit, Vector},
    models::FrameSpec,
    workshop::write_csv_row,
    CoreError, CoreResult,
};
use serde_json::{json, Value};
use std::sync::OnceLock;

/// The sourced shell standards (`src/bikecraft/data/bb_standards.json`).
pub fn standards() -> &'static Value {
    static TABLE: OnceLock<Value> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../src/bikecraft/data/bb_standards.json"
        ))
        .expect("valid BB standards")
    })
}

fn standard(id: &str) -> Option<&'static Value> {
    standards()["standards"]
        .as_array()?
        .iter()
        .find(|s| s["id"] == id)
}

/// A recorded standard fixes the shell width and bore; `custom` records a
/// shell whose dimensions were changed on purpose.
pub(crate) fn check_standard(spec: &FrameSpec) -> CoreResult<()> {
    let Some(id) = spec.bb_standard.as_deref().filter(|id| *id != "custom") else {
        return Ok(());
    };
    let record = standard(id)
        .ok_or_else(|| CoreError::validation(format!("Unknown bottom bracket standard {id}.")))?;
    let (width, bore) = (record["width_mm"].as_f64(), record["bore_mm"].as_f64());
    let off = |a: Option<f64>, b: Option<f64>| a.zip(b).is_none_or(|(a, b)| (a - b).abs() > 1e-6);
    if off(Some(spec.bb_width), width) || off(spec.bb_bore, bore) {
        return Err(CoreError::validation(format!(
            "A {} shell is {} mm wide with a {} mm bore; choose custom to change them.",
            record["label"].as_str().unwrap_or(id),
            width.unwrap_or(0.),
            bore.unwrap_or(0.)
        )));
    }
    Ok(())
}

/// The solved shell: its standard with thread and sources, or the generic
/// warning that stays until a standard is chosen.
pub(crate) fn report(spec: &FrameSpec) -> Value {
    let mut out = json!({"standard":spec.bb_standard,"width_mm":spec.bb_width,
        "od_mm":spec.bb_od,"bore_mm":spec.bb_bore});
    match spec.bb_standard.as_deref().and_then(standard) {
        Some(record) => {
            for key in ["label", "kind", "thread", "sources", "note"] {
                out[key] = record[key].clone();
            }
        }
        None if spec.bb_standard.is_some() => {
            out["kind"] = json!("custom");
            out["warning"] = json!("Custom bottom bracket shell: thread, interface and compatibility are not verified.");
        }
        None => {
            out["warning"] = json!("Generic bottom bracket shell envelope only; thread, interface and compatibility are not verified.");
        }
    }
    out
}

/// The shell as a feature host: drive side to left side through the BB.
pub(crate) fn host<'a>(geometry: &Value, spec: &FrameSpec) -> CoreResult<Host<'a>> {
    let bb = crate::interfaces::vector(&geometry["points"]["bb"])?;
    let half = spec.bb_width / 2.;
    Ok(Host::Standard(
        vec![crate::accessories::Piece::Line(
            [bb[0], bb[1] - half, bb[2]],
            [bb[0], bb[1] + half, bb[2]],
        )],
        spec.bb_od / 2.,
    ))
}

fn dot(a: Vector, b: Vector) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The mating tubes whose ends cover a shell hole of `radius` at `point`:
/// the hole lies inside the tube's cylinder (its real section, stock or
/// custom), on the side of the shell the tube leaves from. `clearance_mm` is
/// the distance from the hole edge to the footprint edge, negative inside.
pub(crate) fn footprints(point: Vector, radius: f64, geometry: &Value, spec: &FrameSpec) -> Value {
    let mut rows = Vec::new();
    for tube in ["down_tube", "seat_tube", "chain_left", "chain_drive"] {
        let Ok(host) = Host::for_member(tube, geometry, spec, &Value::Null) else {
            continue;
        };
        let Ok(sample) = host.sample(0.) else {
            continue;
        };
        let offset = add(point, scale(sample.origin, -1.));
        let along = dot(offset, sample.tangent);
        let radial = add(offset, scale(sample.tangent, -along));
        let gap = distance(radial, [0.; 3]);
        let side =
            unit(radial).or_else(|_| unit(crate::interfaces::cross(sample.tangent, [0., 1., 0.])));
        let Ok(r) = side.and_then(|d| sample.surface_radius(d)) else {
            continue;
        };
        if along > 0. && gap < r + radius {
            rows.push(
                json!({"tube":tube,"clearance_mm":gap - r - radius,"inside":gap + radius <= r}),
            );
        }
    }
    json!(rows)
}

/// One row per hole the workshop drills: each boss of a mount and each port,
/// with its host, station, angle and developed perimeter in the shared
/// convention, its size or thread, and the shell footprints it falls in.
pub(crate) fn drill_rows(solved: &Value) -> Vec<Value> {
    let mut rows = Vec::new();
    let place = |p: &Value| {
        json!({"host":p["host"],"station_mm":p["station_mm"],"angle_deg":p["angle_deg"],
            "perimeter_mm":p["perimeter_mm"],"surface_mm":p["surface_mm"],"axis":p["axis"],
            "tangent":p["tangent"],"radial":p["radial"],"section_kind":p["section_kind"],
            "perimeter_length_mm":p["perimeter_length_mm"]})
    };
    for m in solved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if !m["tube_hole_mm"].is_number() {
            continue;
        }
        for boss in m["bosses"].as_array().into_iter().flatten() {
            let mut row = place(&boss["placement"]);
            row["id"] = boss["placement"]["feature_id"].clone();
            row["feature"] = m["id"].clone();
            row["kind"] = json!("boss");
            row["diameter_mm"] = m["tube_hole_mm"].clone();
            row["thread"] = m["thread"].clone();
            row["shell_footprints"] = boss["shell_footprints"].clone();
            rows.push(row);
        }
    }
    let guides = solved["cables"]["guides"].as_array();
    for hole in solved["cables"]["drillings"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let guide = guides
            .into_iter()
            .flatten()
            .find(|g| g["id"] == hole["id"])
            .unwrap_or(&Value::Null);
        let mut row = place(&guide["placement"]);
        row["id"] = hole["id"].clone();
        row["feature"] = hole["id"].clone();
        row["kind"] = json!("port");
        row["fitting"] = hole["fitting"].clone();
        row["length_mm"] = hole["length_mm"].clone();
        row["width_mm"] = hole["width_mm"].clone();
        row["tool_angle_deg"] = hole["tool"]["tool_angle_deg"].clone();
        row["slot_angle_deg"] = hole["tool"]["slot_angle_deg"].clone();
        row["developed_mm"] = hole["tool"]["opening"]["developed_mm"].clone();
        // A tilted port is drilled along its tool axis, not the surface normal.
        if hole["tool"]["tool_axis"].is_array() {
            row["axis"] = hole["tool"]["tool_axis"].clone();
        }
        row["port_status"] = hole["port_status"].clone();
        row["shell_footprints"] = guide["shell_footprints"].clone();
        rows.push(row);
    }
    // #243: the seat slot and its relief hole, already in this shape.
    let slot = solved["geometry"]["seat_slot"]["holes"].as_array();
    rows.extend(slot.into_iter().flatten().cloned());
    rows
}

/// The drilling list as CSV, the project in the first column like the
/// workshop's other lists.
pub(crate) fn drill_csv(project: &str, rows: &[Value]) -> String {
    let mut out = "project,id,feature,kind,host,station_mm,angle_deg,perimeter_mm,size_mm,thread,fitting,tool_angle_deg,footprints\r\n".to_owned();
    let text = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or(n.to_string(), |x| format!("{x:.2}")),
        other => other.to_string(),
    };
    for r in rows {
        let size = r["diameter_mm"].as_f64().map_or_else(
            || format!("{} x {}", text(&r["length_mm"]), text(&r["width_mm"])),
            |d| format!("{d:.2}"),
        );
        let footprints: Vec<&str> = r["shell_footprints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["tube"].as_str())
            .collect();
        write_csv_row(
            &mut out,
            [
                project.to_owned(),
                text(&r["id"]),
                text(&r["feature"]),
                text(&r["kind"]),
                text(&r["host"]),
                text(&r["station_mm"]),
                text(&r["angle_deg"]),
                text(&r["perimeter_mm"]),
                size,
                text(&r["thread"]),
                text(&r["fitting"]),
                text(&r["tool_angle_deg"]),
                footprints.join(" "),
            ],
        );
    }
    out
}
