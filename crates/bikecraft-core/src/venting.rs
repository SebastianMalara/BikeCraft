//! Vents and drains (#229): which frame tubes are sealed, what vents them,
//! one proposed vent for each sealed tube that has none, the low points that
//! take a drain, and the advisory for a sealed tube heated by welding or
//! brazing.
//!
//! Sealing is inferred only where it is clear: the top and down tubes end on
//! other tubes at both ends, the seat tube and head tube are open. The stays
//! depend on their dropouts and caps, so they stay uncertain until the user
//! marks them (`cables.sealed_tubes`). Any hole into a tube vents it: a port
//! of any fitting, the hole under a boss, or a shell hole inside the tube's
//! footprint (the shell is open at both ends).
use crate::{
    accessories::Host,
    interfaces::{cross, distance, unit, vector, Vector},
    joining::{self, Method},
    models::FrameSpec,
    Resources,
};
use serde_json::{json, Value};

pub(crate) const TUBES: [&str; 8] = [
    "top_tube",
    "down_tube",
    "seat_tube",
    "head_tube",
    "chain_left",
    "chain_drive",
    "seat_left",
    "seat_drive",
];

/// The tubes a user may mark sealed or open.
pub(crate) fn markable(tube: &str) -> bool {
    TUBES.contains(&tube)
}

fn inferred(tube: &str) -> Option<bool> {
    match tube {
        "top_tube" | "down_tube" => Some(true),
        "seat_tube" | "head_tube" => Some(false),
        _ => None,
    }
}

fn present(tube: &str, spec: &FrameSpec, geometry: &Value) -> bool {
    match tube {
        "top_tube" => spec.has_top_tube(),
        "down_tube" => spec.has_down_tube(),
        "seat_tube" => !spec.topology.as_ref().is_some_and(|t| t.omit_seat_tube),
        "head_tube" => true,
        stay => geometry["rear_triangle"]["stays"][stay].is_object(),
    }
}

fn port(id: &str, tube: &str, size: f64, fitting: &str, placement: Value) -> Value {
    json!({"id":id,"tube":tube,"kind":"port","length_mm":size,"width_mm":size,"channels":1,
        "stand_off_mm":0,"fitting":fitting,"placement":placement})
}

/// A free guide id from `base`, avoiding `taken`.
fn fresh(base: &str, taken: &[String]) -> String {
    (1..)
        .map(|i| {
            if i == 1 {
                base.to_owned()
            } else {
                format!("{base}-{i}")
            }
        })
        .find(|id| !taken.contains(id))
        .unwrap()
}

/// The first candidate that resolves on this frame.
fn first_resolved(
    candidates: Vec<(Value, &'static str)>,
    geometry: &Value,
    spec: &FrameSpec,
    check: impl Fn(&Value) -> bool,
) -> Option<(Value, Value, &'static str)> {
    candidates.into_iter().find_map(|(guide, hidden)| {
        let solved = crate::cables::place_one(&guide, geometry, spec).ok()?;
        check(&solved).then_some((guide, solved, hidden))
    })
}

fn dot(a: Vector, b: Vector) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// A station past the joint at the tube's start, without a miter study: the
/// farthest point of a round tube's cut on a round host crossing its axis is
/// `R / sin θ + r / tan θ` from the axis point, θ the angle between them.
/// The host is the shell for the tubes that start at the bottom bracket (down
/// tube, seat tube, chainstays) and the seat tube's top for the top tube and
/// seat stays. A 6 mm margin clears the fillet or lug edge.
fn clear_of_start(tube: &str, geometry: &Value, spec: &FrameSpec) -> Option<f64> {
    let member = Host::for_member(tube, geometry, spec, &Value::Null).ok()?;
    let start = member.sample(0.).ok()?;
    let r = start
        .surface_radius(unit(cross(start.tangent, [0., 1., 0.])).unwrap_or([0., 1., 0.]))
        .ok()?;
    let (radius, axis) = if tube.starts_with("chain_") || matches!(tube, "down_tube" | "seat_tube")
    {
        (spec.bb_od / 2., [0., 1., 0.])
    } else {
        let seat = Host::for_member("seat_tube", geometry, spec, &Value::Null).ok()?;
        let top = seat.sample(seat.length()).ok()?;
        (
            top.surface_radius(unit(cross(top.tangent, [0., 1., 0.])).ok()?)
                .ok()?,
            top.tangent,
        )
    };
    let cos = dot(start.tangent, axis).abs().min(1.);
    let sin = (1. - cos * cos).sqrt().max(0.2);
    Some(radius / sin + r * cos / sin + 6.)
}

/// The proposed vent for a sealed tube: hidden inside the shell under the
/// down tube's footprint, otherwise on the underside just past the joint.
fn vent(tube: &str, id: &str, geometry: &Value, spec: &FrameSpec) -> Option<(Value, &'static str)> {
    let near = |reference: &str, offset: f64| json!({"reference":reference,"offset_mm":offset,"around":"angle","angle_deg":180});
    let mut candidates = Vec::new();
    if tube == "down_tube" {
        let t = &geometry["tubes"]["down_tube"];
        let (a, b) = (&t["start"], &t["end"]);
        let d = [0, 2].map(|i| b[i].as_f64().unwrap_or(0.) - a[i].as_f64().unwrap_or(0.));
        let clock = d[0].atan2(d[1]).to_degrees();
        candidates.push((
            port(id, "bb_shell", 2., "vent", json!({"reference":"joint","joint":"bb","offset_mm":0,"around":"angle","angle_deg":clock})),
            "inside_down_tube_footprint",
        ));
    }
    if let Some(offset) = clear_of_start(tube, geometry, spec) {
        candidates.push((
            port(id, tube, 2., "vent", near("start", offset)),
            "underside_near_joint",
        ));
    }
    candidates.push((
        port(id, tube, 2., "vent", near("start", 40.)),
        "underside_near_joint",
    ));
    let inside = |solved: &Value| {
        solved["tube"] != "bb_shell"
            || solved["shell_footprints"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|f| f["tube"] == tube && f["inside"] == true)
    };
    first_resolved(candidates, geometry, spec, inside).map(|(guide, _, hidden)| (guide, hidden))
}

/// A drain at the tube's low point, the first candidate `clear` of the
/// holes already there (a shell boss sits under the BB too): the shell's
/// moves along its axis, the seat tube's up the tube.
fn drain(
    tube: &str,
    id: &str,
    geometry: &Value,
    spec: &FrameSpec,
    clear: impl Fn(&Value) -> bool,
) -> Option<(Value, Value)> {
    let at = |reference: &str, offset: f64| json!({"reference":reference,"offset_mm":offset,"around":"angle","angle_deg":180});
    let candidates = match tube {
        "bb_shell" => [0., 12., -12., 20., -20.]
            .map(|offset| json!({"reference":"joint","joint":"bb","offset_mm":offset,"around":"angle","angle_deg":180}))
            .to_vec(),
        "seat_tube" => [8., 20., 32.].map(|o| at("start", spec.bb_od / 2. + o)).to_vec(),
        _ => {
            let host = Host::for_member(tube, geometry, spec, &Value::Null).ok()?;
            let low_start =
                host.sample(0.).ok()?.origin[2] <= host.sample(host.length()).ok()?.origin[2];
            if low_start {
                let clear = clear_of_start(tube, geometry, spec).unwrap_or(30.);
                vec![at("start", clear), at("start", 30.)]
            } else {
                vec![at("end", 15.)]
            }
        }
    };
    let candidates = candidates
        .into_iter()
        .map(|p| (port(id, tube, 4., "drain", p), ""))
        .collect();
    first_resolved(candidates, geometry, spec, clear).map(|(guide, solved, _)| (guide, solved))
}

fn heated(method: Option<Method>) -> bool {
    matches!(
        method,
        Some(Method::Tig | Method::FilletBrazed | Method::LuggedBrazed)
    )
}

/// The venting report. `solved` holds the resolved `accessories` and
/// `cables` (null for a frame without features); `layout` is the document's
/// cable layout, with the user's `sealed_tubes` marks.
pub fn report(
    spec: &FrameSpec,
    geometry: &Value,
    solved: &Value,
    layout: &Value,
    resources: &Resources,
) -> Value {
    let guides: Vec<&Value> = solved["cables"]["guides"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let mounts: Vec<&Value> = solved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let mut taken: Vec<String> = guides
        .iter()
        .filter_map(|g| g["id"].as_str().map(String::from))
        .collect();
    let joints = joining::resolve(spec, resources);
    let mut tubes = Vec::new();
    let mut vents = Vec::new();
    let mut warnings = Vec::new();
    for tube in TUBES.into_iter().filter(|t| present(t, spec, geometry)) {
        let mark = layout["sealed_tubes"][tube].as_bool();
        let (sealed, source) = match (mark, inferred(tube)) {
            (Some(m), _) => (Some(m), "user"),
            (None, Some(i)) => (Some(i), "inferred"),
            (None, None) => (None, "uncertain"),
        };
        let mut vented_by: Vec<Value> = guides
            .iter()
            .filter(|g| g["tube"] == tube && g["kind"] == "port")
            .map(|g| g["id"].clone())
            .collect();
        vented_by.extend(
            mounts
                .iter()
                .filter(|m| {
                    m["tube_hole_mm"].is_number() && m["bosses"][0]["placement"]["host"] == tube
                })
                .map(|m| m["id"].clone()),
        );
        let into = |rows: &Value| {
            rows.as_array()
                .into_iter()
                .flatten()
                .any(|f| f["tube"] == tube && f["clearance_mm"].as_f64().is_some_and(|c| c < 0.))
        };
        vented_by.extend(
            guides
                .iter()
                .filter(|g| g["kind"] == "port" && into(&g["shell_footprints"]))
                .map(|g| g["id"].clone()),
        );
        vented_by.extend(
            mounts
                .iter()
                .filter(|m| {
                    m["bosses"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|b| into(&b["shell_footprints"]))
                })
                .map(|m| m["id"].clone()),
        );
        let heat: Vec<&str> = joints
            .iter()
            .filter(|j| j.members.iter().any(|m| m == tube) && heated(j.method))
            .filter_map(|j| j.method.map(Method::id))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut row = json!({"tube":tube,"sealed":sealed,"source":source,"vented_by":vented_by,"heat_methods":heat});
        if sealed == Some(true) && vented_by.is_empty() {
            let id = fresh(&format!("vent-{}", tube.replace('_', "-")), &taken);
            if let Some((guide, hidden)) = vent(tube, &id, geometry, spec) {
                taken.push(id);
                row["proposal"] = json!({"guide":guide,"hidden":hidden});
                vents.push(guide);
            }
            if !heat.is_empty() {
                warnings.push(json!({"code":"sealed_without_vent","tube":tube,"methods":heat,
                    "message":format!("The {} is sealed with no vent and its joints are {}: drill a vent before heating it.",
                        tube.replace('_', " "), heat.join(", ").replace('_', " "))}));
            }
        }
        tubes.push(row);
    }
    let pick = |f: &dyn Fn(&Value) -> bool| -> Vec<Value> {
        tubes
            .iter()
            .filter(|r| f(r))
            .map(|r| r["tube"].clone())
            .collect()
    };
    let unvented =
        pick(&|r| r["sealed"] == true && r["vented_by"].as_array().is_some_and(Vec::is_empty));
    let uncertain =
        pick(&|r| r["sealed"].is_null() && r["vented_by"].as_array().is_some_and(Vec::is_empty));
    let mut drains = Vec::new();
    let mut low_points = Vec::new();
    // The holes already planned, drains aside.
    let holes: Vec<Value> = crate::bb_shell::drill_rows(solved)
        .into_iter()
        .filter(|h| h["fitting"] != "drain")
        .collect();
    for tube in ["bb_shell", "seat_tube", "chain_left", "chain_drive"] {
        if tube != "bb_shell" && !present(tube, spec, geometry) {
            continue;
        }
        let existing: Vec<Value> = guides
            .iter()
            .filter(|g| g["tube"] == tube && g["fitting"] == "drain")
            .map(|g| g["id"].clone())
            .collect();
        let id = fresh(&format!("drain-{}", tube.replace('_', "-")), &taken);
        // Clear of every other hole on the tube by a 3 mm web.
        let clear = |at: &Value| {
            let Ok(p) = vector(&at["surface_mm"]) else {
                return false;
            };
            holes.iter().filter(|h| h["host"] == tube).all(|h| {
                let size = h["diameter_mm"]
                    .as_f64()
                    .or_else(|| Some(h["length_mm"].as_f64()?.max(h["width_mm"].as_f64()?)))
                    .unwrap_or(6.);
                vector(&h["surface_mm"]).is_ok_and(|q| distance(p, q) >= size / 2. + 2. + 3.)
            })
        };
        // Every candidate on a hole: the low point stays listed, unproposed.
        let (found, blocked) = match drain(tube, &id, geometry, spec, clear) {
            Some(found) => (found, false),
            None => match drain(tube, &id, geometry, spec, |_| true) {
                Some(found) => (found, true),
                None => continue,
            },
        };
        let (guide, at) = found;
        let mut row = json!({"tube":tube,"station_mm":at["station_mm"],"surface_mm":at["surface_mm"],"drains":existing});
        if blocked {
            row["blocked_by_hole"] = json!(true);
        } else if existing.is_empty() {
            taken.push(id);
            row["proposal"] = guide.clone();
            drains.push(guide);
        }
        low_points.push(row);
    }
    json!({"tubes":tubes,"unvented":unvented,"uncertain":uncertain,"proposed_vents":vents,
        "low_points":low_points,"proposed_drains":drains,"warnings":warnings})
}
