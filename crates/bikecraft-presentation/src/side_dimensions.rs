//! Measured chords in the grounded side drawing. A dimension transaction probes
//! the same geometry controls as a handle and only commits a measured solution.
use super::{direct_edit, p, solve_drawing};
use bikecraft_core::{assembly, ground::GroundPose, CoreError, CoreResult, Resources};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Chord([f64; 3], [f64; 3]);

impl Chord {
    fn length(self) -> f64 {
        let Self(a, b) = self;
        (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2])
    }
    fn angle(self) -> Option<f64> {
        let Self(a, b) = self;
        let (x, z) = (b[0] - a[0], b[2] - a[2]);
        (x.hypot(z) > 1e-6).then(|| wrap(z.atan2(x).to_degrees()).abs())
    }
    fn measure(self, key: &str) -> Option<f64> {
        match key {
            "length" => Some(self.length()),
            "angle" => self.angle(),
            _ => None,
        }
    }
}

fn wrap(degrees: f64) -> f64 {
    (degrees + 90.).rem_euclid(180.) - 90.
}

// All points are actual material endpoints, including constructed proxy stays
// whose ends are offset from the seat and rear axle reference datums.
fn chords(g: &Value, bb_width: f64) -> BTreeMap<String, Chord> {
    let mut result = BTreeMap::new();
    let mut insert = |id: String, a: &Value, b: &Value| {
        if a.is_array() && b.is_array() {
            result.insert(id, Chord(p(a), p(b)));
        }
    };
    let pts = &g["points"];
    insert("seat_tube".into(), &pts["bb"], &pts["seat_top"]);
    insert("head_tube".into(), &pts["head_bottom"], &pts["head_top"]);
    insert(
        "bb_shell".into(),
        &json!([0, -bb_width / 2., 0]),
        &json!([0, bb_width / 2., 0]),
    );
    for (id, t) in g["tubes"].as_object().into_iter().flatten() {
        insert(id.clone(), &t["start"], &t["end"]);
    }
    for (side, key) in [("drive", "Drive"), ("left", "Left")] {
        let path = &g["chainstay_paths"][key]["samples"];
        if let Some(last) = path.as_array().and_then(|a| a.last()) {
            insert(format!("chainstay_{side}"), &path[0], last);
        }
        let seat = &g["study_proxies"]["seatstays"][key];
        insert(format!("seatstay_{side}"), &seat["start"], &seat["end"]);
    }
    for (id, t) in g["rear_triangle"]["stays"]
        .as_object()
        .into_iter()
        .flatten()
    {
        insert(id.replacen('_', "stay_", 1), &t["start_mm"], &t["end_mm"]);
    }
    for (id, t) in g["rear_triangle"]["bridges"]
        .as_object()
        .into_iter()
        .flatten()
    {
        insert(id.clone(), &t["start_mm"], &t["end_mm"]);
    }
    for t in g["extra_tubes"].as_array().into_iter().flatten() {
        insert(
            format!("extra_tube_{}", t["id"].as_str().unwrap()),
            &t["start"],
            &t["end"],
        );
    }
    result
}

fn node_chord(nodes: &Value, id: &str) -> Option<Chord> {
    let point = nodes.get(id)?["point"].as_array()?;
    let reference = if id == "bb" || nodes[id]["motion_node"] == "bb" {
        "rear"
    } else {
        "bb"
    };
    Some(Chord(p(&nodes[reference]["point"]), p(&json!(point))))
}

fn section_fields(g: &Value, id: &str) -> Value {
    let mut fields = json!({});
    let mut pair = |key: &str, path: String| {
        if let Some(value) = g.pointer(&format!("/{path}")).and_then(Value::as_f64) {
            fields[key] = json!({"value":value,"path":path});
        }
    };
    match id {
        "seat_tube" if !g["tube_overrides"][id].is_object() => {
            pair("diameter", "seat_od".into());
            pair("wall", "seat_wall".into());
        }
        "head_tube" => pair("diameter", "head_od".into()),
        "bb_shell" => pair("diameter", "bb_od".into()),
        _ => {
            let extra = id.strip_prefix("extra_tube_");
            let role = id.replace("stay_", "_");
            let path = if let Some(name) = extra {
                if name.starts_with("longtail-") && g["longtail"].is_object() {
                    return fields;
                }
                g["topology"]["extra_tubes"]
                    .as_array()
                    .and_then(|items| items.iter().position(|t| t["id"] == name))
                    .map(|i| format!("topology/extra_tubes/{i}"))
            } else if g["rear_triangle"]["stays"][&role].is_object() {
                Some(format!("rear_triangle/stays/{role}"))
            } else if g["rear_triangle"]["bridges"][id].is_object() {
                Some(format!("rear_triangle/bridges/{id}"))
            } else {
                None
            };
            if let Some(root) = path {
                pair("diameter", format!("{root}/diameter_mm"));
                pair("wall", format!("{root}/wall_mm"));
            }
        }
    }
    fields
}

pub(super) fn annotate(result: &mut Value, g: &Value, width: f64) {
    let all = chords(g, width);
    let geometry = &result["effective_geometry"];
    let parts = &result["editable_parts"];
    let stay_drop = json!({"key":"seatStayDrop","value":geometry["seat_stay_drop"].as_f64().unwrap_or(0.),"unit":"mm"});
    let mut measured = BTreeMap::new();
    for (id, &chord) in &all {
        let Some(nodes) = parts[id]["nodes"].as_array() else {
            continue;
        };
        let Chord(a, b) = chord;
        let mut context = Vec::new();
        if nodes.iter().any(|node| node == "seat_stay_joint") {
            context.push(stay_drop.clone());
        }
        if matches!(id.as_str(), "seat_tube" | "bb_shell") {
            if let Some(v) = result["controls"]["rear_wheel_gap"].as_f64() {
                context.push(json!({"key":"rearGap","value":v,"unit":"mm"}));
            }
        }
        if matches!(id.as_str(), "top_tube" | "seat_tube") {
            if let Some(join) = result["drawing_nodes"].get("top_seat_joint") {
                let extension = Chord(
                    p(&join["point"]),
                    p(&result["drawing_nodes"]["seat_top"]["point"]),
                )
                .length();
                context.push(json!({"key":"seatExtension","value":extension,"unit":"mm"}));
            }
        }
        let role = id.replace("stay_", "_");
        let rows = &result["rear_triangle"]["clearance"]["rows"];
        for (kind, key) in [("tire", "tireBound"), ("crank_sweep", "crankBound")] {
            if let Some(v) = rows
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["stay_id"] == role && r["target_kind"] == kind)
                .filter_map(|r| r["lower_mm"].as_f64())
                .min_by(f64::total_cmp)
            {
                context.push(json!({"key":key,"value":v,"unit":"mm"}));
            }
        }
        // Use an incident member for both the relative angle and the station.
        // Prefer a real attachment away from its host endpoint.
        let mut joins = Vec::new();
        for (other, &host) in &all {
            if other == id {
                continue;
            }
            for node in parts[other]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|n| nodes.contains(n))
            {
                let pos = p(&result["drawing_nodes"][node.as_str().unwrap()]["point"]);
                let near = Chord(host.0, pos).length().min(Chord(host.1, pos).length());
                // Construction proxies share a driving datum with a real tube,
                // yet their material axes can be offset from that datum.
                let shared = node.as_str().unwrap();
                if matches!(shared, "bb" | "seat_top" | "rear")
                    && (near > 0.01 || Chord(a, pos).length().min(Chord(b, pos).length()) > 0.01)
                {
                    continue;
                }
                if let (Some(x), Some(y)) = (chord.angle(), host.angle()) {
                    let angle = wrap(x - y).abs();
                    if angle > 0.1 {
                        joins.push((near, angle, other));
                    }
                }
            }
        }
        if let Some((near, angle, other)) = joins.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
            context.push(json!({"key":"jointAngle","value":angle,"unit":"°","relative_to":other}));
            if near > 0.1 && context.len() < 3 {
                context.push(
                    json!({"key":"endDistance","value":near,"unit":"mm","relative_to":other}),
                );
            }
        }
        measured.insert(id.clone(),json!({"points":[[a[0],-a[2]],[b[0],-b[2]]],"length":chord.length(),"angle":chord.angle(),"context":context,"section":section_fields(geometry,id)}));
    }
    for (id, data) in measured {
        result["editable_parts"][id]["side"] = data;
    }
    let feet = &result["drivetrain"]["pedal_fit"]["feet"];
    let axle = p(&g["points"]["front_axle"]);
    let radius = result["effective_geometry"]["front_bsd"]
        .as_f64()
        .unwrap_or(0.)
        / 2.
        + result["effective_geometry"]["front_tire_height"]
            .as_f64()
            .unwrap_or(0.);
    let toe_gap = feet
        .as_object()
        .into_iter()
        .flat_map(|f| f.values())
        .filter(|v| v["toe_mm"].is_array())
        .map(|f| {
            let toe = p(&f["toe_mm"]);
            (toe[0] - axle[0]).hypot(toe[2] - axle[2]) - radius
        })
        .min_by(f64::total_cmp);
    let nodes = &result["drawing_nodes"];
    let mut datums = Vec::new();
    for (id, node) in nodes.as_object().into_iter().flatten() {
        if node["component"].is_string() {
            continue;
        }
        let Some(c) = node_chord(nodes, id) else {
            continue;
        };
        let reference = if id == "bb" || nodes[id]["motion_node"] == "bb" {
            "rear"
        } else {
            "bb"
        };
        let mut context = vec![
            json!({"key":if reference=="bb" {"fromBB"} else {"fromAxle"},
            "value":c.1[0]-c.0[0],"unit":"mm"}),
        ];
        if id == "seat_stay_joint" {
            context.push(stay_drop.clone());
        }
        if id == "front_axle" {
            if let Some(v) = toe_gap {
                context.push(json!({"key":"toeGap","value":v,"unit":"mm"}));
            }
        }
        datums.push((id.clone(),json!({"length":c.length(),"angle":c.angle(),"points":[[c.0[0],-c.0[2]],[c.1[0],-c.1[2]]],"context":context,"reference":reference})));
    }
    for (id, side) in datums {
        result["drawing_nodes"][id]["side"] = side;
    }
}

// A node with two free side coordinates can keep the other chord dimension.
// The lateral separation is fixed during this side-view construction. Check the
// actual solved chord because shared datums, locks and ground pitch can couple
// the opposite endpoint. The scalar driver solve handles those cases below.
fn move_endpoint(
    input: &Value,
    base: &Value,
    side: &Value,
    incident: &[Value],
    active: &Value,
    resources: &Resources,
) -> Option<Value> {
    let member = input["member"].as_str()?;
    let key = input["dimension"].as_str()?;
    let target = input["value"].as_f64()?;
    let length = side["length"].as_f64()?;
    let angle = side["angle"].as_f64()?;
    let ends: [[f64; 2]; 2] = serde_json::from_value(side["points"].clone()).ok()?;
    let dx = ends[1][0] - ends[0][0];
    let dz = ends[0][1] - ends[1][1];
    let run = dx.hypot(dz);
    if run < 1e-5 {
        return None;
    }
    let (want_length, want_angle) = if key == "length" {
        (target, angle)
    } else {
        (length, target)
    };
    let lateral2 = (length * length - run * run).max(0.);
    let wanted = (want_length * want_length - lateral2).sqrt();
    if !wanted.is_finite() {
        return None;
    }
    let signed_angle = wrap(dz.atan2(dx).to_degrees());
    let signed_target = if signed_angle < 0. {
        -want_angle
    } else {
        want_angle
    };
    let (sin, cos) = wrap(signed_target - signed_angle).to_radians().sin_cos();
    let diff = [
        (dx * cos - dz * sin) * wanted / run,
        -(dz * cos + dx * sin) * wanted / run,
    ];
    for node in incident {
        let id = node.as_str()?;
        let n = &base["drawing_nodes"][id];
        if id == "bb" || n["motion_node"].is_string() || n["drivers"].as_array()?.len() != 2 {
            continue;
        }
        let xy: [f64; 2] = serde_json::from_value(n["xy"].clone()).ok()?;
        let Some(end) = ends
            .iter()
            .position(|p| (p[0] - xy[0]).hypot(p[1] - xy[1]) < 0.001)
        else {
            continue;
        };
        let sign = if end == 1 { 1. } else { -1. };
        let pos = [
            ends[1 - end][0] + sign * diff[0],
            ends[1 - end][1] + sign * diff[1],
        ];
        let move_request = json!({"view":"side","document":base["document"],"node":id,"target":pos,"values":active});
        if let Ok(next) = direct_edit::preview(&move_request, resources) {
            let solved = if let Some(n) = member.strip_prefix("node:") {
                &next["drawing_nodes"][n]["side"]
            } else {
                &next["editable_parts"][member]["side"]
            };
            if (solved["length"].as_f64()? - want_length).abs() < 0.002
                && wrap(solved["angle"].as_f64()? - want_angle).abs() < 0.002
            {
                return Some(next);
            }
        }
    }
    None
}

fn unreachable() -> CoreError {
    CoreError::geometry("Dimension cannot be reached with the active drivers")
}
pub fn change(input: &Value, resources: &Resources) -> CoreResult<Value> {
    let doc = &input["document"];
    let view = input["view"].as_str().unwrap_or("");
    let id = input["member"].as_str().unwrap_or("");
    let key = input["dimension"].as_str().unwrap_or("");
    if doc["special_frame"].is_object() || (view != "side" && key != "seat_stay_drop") {
        return Err(unreachable());
    }
    if key == "seat_stay_drop" {
        let base = super::preview(doc, view, resources)?;
        let drop = base["editable_parts"][id]["primary"]
            .as_array()
            .is_some_and(|fields| fields.iter().any(|field| field["key"] == key));
        if !drop || !input["value"].is_number() {
            return Err(unreachable());
        }
        let next = assembly::apply_geometry(
            &base["document"],
            &json!({
                "changes":{"seat_stay_drop":input["value"]},"ground_targets":{}
            }),
            resources,
        )?;
        return super::preview_switchable(&next, view, resources);
    }
    let target = input["value"]
        .as_f64()
        .filter(|v| match key {
            "length" | "diameter" | "wall" => *v > 0.,
            "angle" => (0. ..=90.).contains(v),
            _ => false,
        })
        .ok_or_else(unreachable)?;
    let base = super::preview(doc, "side", resources)?;
    let frame = base["document"].get("frame").unwrap_or(&base["document"]);
    if frame["constraints"]["frame_locked"] == true {
        return Err(CoreError::geometry(
            "Locked geometry fields cannot change: frame",
        ));
    }
    let datum = id.strip_prefix("node:");
    let part = if let Some(n) = datum {
        &base["drawing_nodes"][n]
    } else {
        &base["editable_parts"][id]
    };
    if matches!(key, "diameter" | "wall") {
        let path = part["side"]["section"][key]["path"]
            .as_str()
            .ok_or_else(unreachable)?;
        let mut changes = json!({});
        if let Some((root, _)) = path.split_once('/') {
            changes[root] = frame["geometry"][root].clone();
        }
        direct_edit::put(&mut changes, path, target)?;
        let next =
            assembly::apply_geometry(&base["document"], &json!({"changes":changes}), resources)?;
        bikecraft_core::ground::check_locks(&base["document"], &next, resources)?;
        return super::preview_switchable(&next, "side", resources);
    }
    let initial = part["side"][key].as_f64().ok_or_else(unreachable)?;
    let mut drivers = Vec::<String>::new();
    let mut add = |d: &str| {
        if !drivers.iter().any(|x| x == d) {
            drivers.push(d.to_owned())
        }
    };
    match (id, key) {
        ("bb_shell", "length") => add("bb_width"),
        ("head_tube", "length") => add(
            if frame["constraints"]["mode"] == "front_center_head_length" {
                "v/head_length"
            } else {
                "head_length"
            },
        ),
        ("head_tube", "angle") => add("head_angle"),
        ("seat_tube", "length") => add("seat_length"),
        ("seat_tube", "angle") => add("seat_angle"),
        _ => {}
    }
    // Try the selected end first, then its own attachment controls. A hosted
    // member with coincident stations can also be driven by its carrier.
    let datum_nodes = datum.map(|id| vec![json!(id)]);
    let own = datum_nodes
        .as_ref()
        .or_else(|| part["nodes"].as_array())
        .ok_or_else(unreachable)?;
    let mut incident = Vec::new();
    if let Some(n) = input["node"]
        .as_str()
        .filter(|n| own.iter().any(|v| v == n))
    {
        incident.push(json!(n));
    }
    incident.extend(own.iter().cloned());
    // Seen end-on, a crossmember changes length through its transverse
    // stations. Moving a corner forward would shear the member instead.
    if key == "length" && !part["side"]["angle"].is_number() {
        let solved = solve_drawing(doc, resources)?;
        let transverse = direct_edit::nodes(&solved.doc, &solved.spec, &solved.geometry, "top")?;
        for node in &incident {
            for path in transverse[node.as_str().unwrap()]["drivers"]
                .as_array()
                .into_iter()
                .flatten()
            {
                let path = path.as_str().unwrap();
                if path.ends_with("/1")
                    || path.contains("width")
                    || path.contains("reference_y")
                    || path.ends_with("fraction")
                    || path == "rear_old"
                {
                    add(path);
                }
            }
        }
    }
    for node in &incident {
        for d in base["drawing_nodes"][node.as_str().unwrap()]["drivers"]
            .as_array()
            .into_iter()
            .flatten()
        {
            add(d.as_str().unwrap());
        }
    }
    for other in base["editable_parts"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if other["side"].is_object()
            && other["nodes"]
                .as_array()
                .is_some_and(|ns| ns.iter().any(|n| own.contains(n)))
        {
            for d in other["dimensions"].as_array().into_iter().flatten() {
                add(d.as_str().unwrap());
            }
        }
    }
    let residual = |v: f64| {
        if key == "angle" {
            wrap(target - v)
        } else {
            target - v
        }
    };
    let g = &frame["geometry"];
    let constraints = &frame["constraints"];
    let [first, second] = direct_edit::front(constraints);
    let mut active = json!({});
    for key in [
        first,
        second,
        direct_edit::rear(constraints),
        constraints["bb_mode"].as_str().unwrap_or("bb_drop"),
    ] {
        active[key] = base["controls"][key].clone();
    }
    if let Some(next) = move_endpoint(input, &base, &part["side"], &incident, &active, resources) {
        return Ok(next);
    }
    for driver in drivers {
        let field = driver.strip_prefix("v/");
        let mut q = field
            .and_then(|k| base["controls"][k].as_f64())
            .unwrap_or_else(|| direct_edit::geometry_value(g, &driver));
        let probe = |v: f64| -> CoreResult<(Value, f64)> {
            let mut changes = json!({});
            let mut values = active.clone();
            if let Some(k) = field {
                values[k] = json!(v);
            } else {
                if let Some((root, _)) = driver.split_once('/') {
                    changes[root] = g[root].clone();
                }
                direct_edit::put(&mut changes, &driver, v)?;
            }
            let next = assembly::apply_geometry(
                &base["document"],
                &json!({"changes":changes,"values":values,"mode":frame["constraints"]["mode"]}),
                resources,
            )?;
            bikecraft_core::ground::check_locks(&base["document"], &next, resources)?;
            let solved = solve_drawing(&next, resources)?;
            let chord = if let Some(n) = datum {
                let nodes =
                    direct_edit::nodes(&solved.doc, &solved.spec, &solved.geometry, "side")?;
                node_chord(&nodes, n).ok_or_else(unreachable)?
            } else {
                let pose = GroundPose::for_geometry(&solved.geometry);
                let c = *chords(&solved.geometry, solved.spec.bb_width)
                    .get(id)
                    .ok_or_else(unreachable)?;
                Chord(pose.place(c.0), pose.place(c.1))
            };
            let v = chord.measure(key).ok_or_else(unreachable)?;
            Ok((next, v))
        };
        let mut now = initial;
        let mut next = base["document"].clone();
        let h = if driver.ends_with("/fraction") {
            0.0001
        } else {
            0.01
        };
        for _ in 0..12 {
            let err = residual(now);
            if err.abs() < 0.002 {
                return super::preview_switchable(&next, "side", resources);
            }
            let derivative = [h, -h].into_iter().find_map(|step| {
                let (_, v) = probe(q + step).ok()?;
                let slope = (err - residual(v)) / step;
                (slope.abs() > 1e-6).then_some(slope)
            });
            let Some(slope) = derivative else { break };
            let step = err / slope;
            let improved = (0..7).find_map(|i| {
                let new_q = q + step * 0.5_f64.powi(i);
                let (d, v) = probe(new_q).ok()?;
                (residual(v).abs() < err.abs()).then_some((new_q, d, v))
            });
            let Some((v, d, measure)) = improved else {
                break;
            };
            q = v;
            next = d;
            now = measure;
        }
    }
    Err(unreachable())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resources() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }
    fn edit(doc: &Value, id: &str, key: &str, v: f64, r: &Resources) -> CoreResult<Value> {
        change(
            &json!({"document":doc,"view":"side","member":id,"dimension":key,"value":v}),
            r,
        )
    }
    #[test]
    fn typed_ground_dimensions_section_and_locks() {
        let r = resources();
        let start =
            super::super::preview(&json!({"front_bsd":406,"rear_bsd":622}), "side", &r).unwrap();
        let doc = &start["document"];
        assert!(
            start["editable_parts"]["seat_tube"]["side"]["angle"]
                .as_f64()
                .unwrap()
                > 0.
        );
        for part in start["editable_parts"].as_object().unwrap().values() {
            if let Some(angle) = part["side"]["angle"].as_f64() {
                assert!((0. ..=90.).contains(&angle));
            }
        }
        let length = start["editable_parts"]["seat_tube"]["side"]["length"]
            .as_f64()
            .unwrap()
            + 7.;
        let moved = edit(doc, "seat_tube", "length", length, &r).unwrap();
        assert!(
            (moved["editable_parts"]["seat_tube"]["side"]["length"]
                .as_f64()
                .unwrap()
                - length)
                .abs()
                < 0.002
        );
        assert!(
            (moved["editable_parts"]["seat_tube"]["side"]["angle"]
                .as_f64()
                .unwrap()
                - start["editable_parts"]["seat_tube"]["side"]["angle"]
                    .as_f64()
                    .unwrap())
            .abs()
                < 0.002
        );
        let inclined = edit(&moved["document"], "head_tube", "angle", 68.5, &r).unwrap();
        assert!(
            (inclined["editable_parts"]["head_tube"]["side"]["angle"]
                .as_f64()
                .unwrap()
                - 68.5)
                .abs()
                < 0.002
        );
        assert!(edit(&moved["document"], "head_tube", "angle", -68.5, &r).is_err());
        let wall = edit(doc, "seat_tube", "wall", 1.15, &r).unwrap();
        assert_eq!(wall["effective_geometry"]["seat_wall"], 1.15);
        assert!(edit(doc, "seat_tube", "wall", 90., &r).is_err());
        let mut locked = doc.clone();
        locked["constraints"]["frame_locked"] = true.into();
        assert!(edit(&locked, "head_tube", "length", 110., &r).is_err());
        let mut field_locked = doc.clone();
        field_locked["constraints"]["locked_fields"] = json!(["seat_length"]);
        assert!(edit(&field_locked, "seat_tube", "length", length, &r).is_err());
        assert!(edit(doc, "bb_shell", "angle", 12., &r).is_err());
        let arm = start["drawing_nodes"]["front_axle"]["side"]["length"]
            .as_f64()
            .unwrap()
            + 4.;
        let node = edit(doc, "node:front_axle", "length", arm, &r).unwrap();
        assert!(
            (node["drawing_nodes"]["front_axle"]["side"]["length"]
                .as_f64()
                .unwrap()
                - arm)
                .abs()
                < 0.002
        );
    }
    #[test]
    fn both_front_cargo_graphs_accept_the_same_chord_transaction() {
        let r = resources();
        for family in ["long_john", "wheel_deck"] {
            let cargo =
                bikecraft_core::special_frames::apply(&json!({"family":family}), &r).unwrap();
            let preview = super::super::preview(&cargo["document"], "side", &r).unwrap();
            let part = preview["editable_parts"]
                .as_object()
                .unwrap()
                .iter()
                .find(|(id, p)| {
                    id.starts_with("extra_tube_")
                        && p["nodes"]
                            .as_array()
                            .unwrap()
                            .contains(&json!("joint:deck-nose-left"))
                        && p["side"]["angle"].is_number()
                })
                .unwrap();
            let (id, part) = part;
            let length = part["side"]["length"].as_f64().unwrap() + 8.;
            let next = edit(&cargo["document"], id, "length", length, &r).unwrap();
            assert!(
                (next["editable_parts"][id]["side"]["length"]
                    .as_f64()
                    .unwrap()
                    - length)
                    .abs()
                    < 0.002
            );
            let cross = "extra_tube_cross-back";
            let original = &preview["editable_parts"][cross]["side"];
            assert!(original["angle"].is_null());
            let wider = edit(
                &cargo["document"],
                cross,
                "length",
                original["length"].as_f64().unwrap() + 5.,
                &r,
            )
            .unwrap();
            assert!(wider["editable_parts"][cross]["side"]["angle"].is_null());
            assert_eq!(
                next["document"]["geometry"]["front_cargo"]["family"],
                family
            );
        }
    }
}
