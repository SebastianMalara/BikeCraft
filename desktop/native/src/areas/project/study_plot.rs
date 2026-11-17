//! Study geometry projections. Inputs and member scope come from the solved core graph.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
type P = [f64; 3];
#[derive(Clone, Debug)]
pub struct Stroke {
    pub member: String,
    pub role: String,
    pub points: Vec<P>,
    pub closed: bool,
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn point(v: &Value) -> Option<P> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}
fn points(v: &Value) -> Vec<P> {
    v.as_array().into_iter().flatten().filter_map(point).collect()
}
fn add(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: P, k: f64) -> P {
    a.map(|x| x * k)
}
fn length(a: P) -> f64 {
    a.iter().map(|x| x * x).sum::<f64>().sqrt()
}
fn path_at(path: &[P], fraction: f64) -> Option<P> {
    let first = *path.first()?;
    let spans = path.windows(2).map(|p| length(sub(p[1], p[0]))).collect::<Vec<_>>();
    let total = spans.iter().sum::<f64>();
    if total <= 0.0 {
        return Some(first);
    }
    let mut remaining = fraction.clamp(0., 1.) * total;
    for (i, span) in spans.iter().enumerate() {
        if remaining <= *span || i + 1 == spans.len() {
            return Some(add(
                path[i],
                scale(sub(path[i + 1], path[i]), if *span > 0. { (remaining / span).min(1.) } else { 0. }),
            ));
        }
        remaining -= span;
    }
    path.last().copied()
}
fn ring(center: P, radius: f64, forward: P, up: P) -> Vec<P> {
    (0..64)
        .map(|i| {
            let a = (i as f64) * std::f64::consts::TAU / 64.;
            add(center, add(scale(forward, radius * a.cos()), scale(up, radius * a.sin())))
        })
        .collect()
}
fn push(rows: &mut Vec<Stroke>, id: &str, role: &str, path: Vec<P>, closed: bool) {
    if path.len() > 1 {
        rows.push(Stroke { member: id.into(), role: role.into(), points: path, closed });
    }
}
struct Hosts<'a> {
    paths: BTreeMap<String, Vec<P>>,
    extras: BTreeSet<String>,
    anchors: &'a Value,
    bb: P,
    bb_width: f64,
    rear: Option<P>,
    rear_old: f64,
}
impl Hosts<'_> {
    fn at(&self, host: &str, fraction: f64, visiting: &mut BTreeSet<String>) -> Option<P> {
        if host == "bb_shell" {
            return Some(add(self.bb, [0., self.bb_width * (fraction - 0.5), 0.]));
        }
        if host == "rear_axle" {
            return self.rear.map(|p| add(p, [0., self.rear_old * (fraction - 0.5), 0.]));
        }
        if let Some(path) = self.paths.get(host) {
            return path_at(path, fraction);
        }
        let id = host.strip_prefix("extra_tube_").unwrap_or(host);
        if !self.extras.contains(id) || !visiting.insert(id.into()) {
            return None;
        }
        let path = self.extra(id, visiting);
        visiting.remove(id);
        path.and_then(|path| path_at(&path, fraction))
    }
    fn extra(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<Vec<P>> {
        let id = format!("extra_tube_{id}");
        let links = self.anchors.as_array()?;
        let end = |endpoint: &str, visiting: &mut BTreeSet<String>| {
            let anchor = links.iter().find(|a| a["member"] == id && a["endpoint"] == endpoint)?;
            self.at(anchor["host"].as_str()?, n(&anchor["fraction"]), visiting)
        };
        Some(vec![end("start", visiting)?, end("end", visiting)?])
    }
}
/// Same nominal member/attachment reconstruction as Studio's bakfietsFrameStrokes.
pub fn bakfiets_frame(result: &Value, document: &Value) -> Vec<Stroke> {
    let neutral = &result["neutral"];
    let graph = &result["frame_connectivity"];
    let base = &graph["base_frame"];
    let g = document.get("frame").unwrap_or(document).get("geometry").unwrap_or(&Value::Null);
    let bb = point(&neutral["bb_mm"]).unwrap_or([0.; 3]);
    let seat = point(&neutral["seat_top_mm"]);
    let rear = point(&neutral["rear_axle_mm"]);
    let bottom = point(&neutral["middle_bottom_mm"]).or_else(|| point(&graph["anchors_mm"]["middle_bottom"]));
    let top = point(&neutral["middle_top_mm"]).or_else(|| point(&graph["anchors_mm"]["middle_top"]));
    let axis = bottom.zip(top).and_then(|(a, b)| {
        let v = sub(b, a);
        let l = length(v);
        (l > 0.).then(|| scale(v, 1. / l))
    });
    let top_joint = top.map(|p| sub(p, scale(axis.unwrap_or([0.; 3]), n(&g["top_joint_inset"]))));
    let down_joint = bottom.map(|p| add(p, scale(axis.unwrap_or([0.; 3]), n(&g["down_joint_inset"]))));
    let mut seat_path = vec![bb];
    if let Some(seat) = seat {
        let h = n(&g["seat_bend_height"]);
        let a = n(&g["seat_angle"]).to_radians();
        if h > 0. && h < seat[2] && a > 0. && a < std::f64::consts::PI {
            seat_path.push([-h / a.tan() + n(&g["seat_bend_offset"]), 0., h]);
        }
        seat_path.push(seat);
    }
    let seat_joint = seat.map(|p| {
        let v = sub(p, seat_path[seat_path.len().saturating_sub(2)]);
        let l = length(v);
        if l > 0. {
            sub(p, scale(v, n(&g["seat_joint_inset"]) / l))
        } else {
            p
        }
    });
    let members =
        base["members"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).collect::<BTreeSet<_>>();
    let mut hosts = Hosts {
        paths: BTreeMap::new(),
        extras: members.iter().filter_map(|id| id.strip_prefix("extra_tube_").map(str::to_string)).collect(),
        anchors: &base["anchors"],
        bb,
        bb_width: n(&g["bb_width"]),
        rear,
        rear_old: n(&g["rear_old"]),
    };
    hosts.paths.insert("bb".into(), vec![bb]);
    if let Some(p) = seat {
        hosts.paths.insert("seat_top".into(), vec![p]);
    }
    if seat_path.len() > 1 {
        hosts.paths.insert("seat_tube".into(), seat_path.clone());
    }
    for (id, a, b) in
        [("head_tube", bottom, top), ("top_tube", seat_joint, top_joint), ("down_tube", Some(bb), down_joint)]
    {
        if let Some((a, b)) = a.zip(b) {
            hosts.paths.insert(id.into(), vec![a, b]);
        }
    }
    if let Some(p) = top_joint {
        hosts.paths.insert("top_head_joint".into(), vec![p]);
    }
    if let Some(p) = down_joint {
        hosts.paths.insert("down_head_joint".into(), vec![p]);
    }
    for (side, sign) in [("left", 1.), ("drive", -1.)] {
        if let Some(rear) = rear {
            let end = add(rear, [0., sign * hosts.rear_old / 2., 0.]);
            hosts
                .paths
                .insert(format!("chain_{side}"), vec![add(bb, [-15., sign * (hosts.bb_width / 2. - 8.), 0.]), end]);
            if let Some(seat) = seat {
                hosts
                    .paths
                    .insert(format!("seat_{side}"), vec![add(seat, [5., sign * n(&g["seat_od"]) / 2., -20.]), end]);
            }
        }
    }
    let mut rows = Vec::new();
    for id in ["seat_tube", "top_tube", "down_tube", "chain_left", "chain_drive", "seat_left", "seat_drive"] {
        if members.contains(id) {
            if let Some(path) = hosts.paths.get(id) {
                push(
                    &mut rows,
                    id,
                    if id.starts_with("chain_") || id.starts_with("seat_") && id != "seat_tube" {
                        "rear"
                    } else {
                        "frame"
                    },
                    path.clone(),
                    false,
                );
            }
        }
    }
    for id in &hosts.extras {
        if let Some(path) = hosts.extra(id, &mut BTreeSet::new()) {
            push(&mut rows, &format!("extra_tube_{id}"), "frame", path, false);
        }
    }
    if let Some(cargo) = graph["members"].as_object() {
        for (id, ends) in cargo {
            let path = ends
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|key| point(&graph["anchors_mm"][key.as_str()?]))
                .collect();
            push(&mut rows, id, if id.contains("head") { "axis" } else { "beam" }, path, false);
        }
        if members.contains("head_tube") && !cargo.contains_key("Head_tube_PROXY") {
            if let Some((a, b)) = bottom.zip(top) {
                push(&mut rows, "head_tube", "axis", vec![a, b], false);
            }
        }
    }
    rows
}
pub fn strokes(kind: &str, document: &Value, result: &Value) -> Vec<Stroke> {
    let mut rows = Vec::new();
    if kind == "tandem" {
        let members = result["frame_connectivity"].get("spatial_members").unwrap_or(&result["members"]);
        for m in members.as_array().into_iter().flatten() {
            push(&mut rows, m["id"].as_str().unwrap_or_default(), "member", points(&m["points"]), false);
        }
        // The resolved spatial graph omits the reference fork; the study's member list retains it.
        if let Some(fork) = result["members"].as_array().and_then(|ms| ms.iter().find(|m| m["id"] == "fork")) {
            push(&mut rows, "fork", "member", points(&fork["points"]), false);
        }
        for (id, w) in result["wheels"].as_object().into_iter().flatten() {
            if let Some(p) = point(&w["center_mm"]) {
                push(&mut rows, id, "wheel", ring(p, n(&w["radius_mm"]), [1., 0., 0.], [0., 0., 1.]), true);
            }
        }
        for name in ["timing", "final_drive"] {
            let c = &result[name];
            let role = if name == "timing" { "timing" } else { "final-drive" };
            for (i, p) in points(&c["centers_mm"]).into_iter().enumerate() {
                push(
                    &mut rows,
                    "sprocket",
                    role,
                    ring(p, n(&c["pitch_radii_mm"][i]), [1., 0., 0.], [0., 0., 1.]),
                    true,
                );
            }
            push(&mut rows, "chain", role, points(&c["outline_mm"]), true);
        }
        for name in ["captain", "stoker"] {
            let station = &result[name];
            if let Some((a, b)) = point(&station["seat_top_mm"]).zip(point(&station["saddle_mm"])) {
                push(&mut rows, "post", "post", vec![a, b], false);
                push(&mut rows, "saddle", "saddle", vec![add(b, [-35., 0., 0.]), add(b, [35., 0., 0.])], false);
            }
            for (key, r) in [("bb_mm", 9.), ("handlebar_mm", 12.)] {
                if let Some(p) = point(&station[key]) {
                    push(&mut rows, key, "bar", ring(p, r, [1., 0., 0.], [0., 0., 1.]), true);
                }
            }
        }
    } else {
        let neutral = &result["neutral"];
        let pose = &result["pose"];
        let actual = |key: &str| point(&pose[key]).or_else(|| point(&neutral[key]));
        let axle = actual("front_axle_mm");
        let pin = actual("fork_pin_mm");
        let frame = bakfiets_frame(result, document);
        rows.extend(frame.iter().filter(|row| !matches!(row.role.as_str(), "axis" | "beam")).cloned());
        if let Some((a, b)) = point(&neutral["fork_crown_mm"]).zip(axle) {
            push(&mut rows, "fork", "fork", vec![a, b], false);
        }
        if let Some((a, b)) = point(&neutral["bucket_min_mm"]).zip(point(&neutral["bucket_max_mm"])) {
            push(
                &mut rows,
                "bucket",
                "bucket",
                vec![a, [b[0], a[1], a[2]], [b[0], b[1], b[2]], [a[0], b[1], b[2]]],
                true,
            );
        }
        rows.extend(frame.into_iter().filter(|row| matches!(row.role.as_str(), "axis" | "beam")));
        if let Some(p) = point(&neutral["rear_axle_mm"]) {
            push(
                &mut rows,
                "rear-wheel",
                "tire",
                ring(p, n(&neutral["rear_tire_radius_mm"]), [1., 0., 0.], [0., 0., 1.]),
                true,
            );
        }
        if let Some(p) = axle {
            push(
                &mut rows,
                "front-wheel",
                "front",
                ring(
                    p,
                    n(&result["configuration"]["front_tire_radius_mm"]),
                    point(&pose["wheel_forward"]).unwrap_or([1., 0., 0.]),
                    point(&pose["wheel_up"]).unwrap_or([0., 0., 1.]),
                ),
                true,
            );
        }
        for (id, a, b) in [
            ("input-arm", point(&neutral["middle_bottom_mm"]), point(&result["input_pin_mm"])),
            ("fork-arm", point(&neutral["front_bottom_mm"]), pin),
            ("tie-rod", point(&result["input_pin_mm"]), pin),
        ] {
            if let Some((a, b)) = a.zip(b) {
                if id != "tie-rod" || pose.is_object() {
                    push(&mut rows, id, if id == "tie-rod" { "tie-rod" } else { "lever" }, vec![a, b], false);
                }
            }
        }
    }
    rows
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// SVG is local native drawing data, never a web view. Area 4 may use the same projection.
pub fn svg(kind: &str, document: &Value, result: &Value, plan: bool) -> Result<String, String> {
    let tandem = kind == "tandem";
    let pitch =
        if tandem { n(&result["ground"]["pitch_deg"]) } else { n(&result["neutral"]["ground_pitch_deg"]) }.to_radians();
    let gz = if tandem { n(&result["ground"]["z_mm"]) } else { n(&result["neutral"]["ground_z_mm"]) };
    let project = |p: P| {
        if plan {
            [p[0], -p[1]]
        } else {
            [p[0] * pitch.cos() - p[2] * pitch.sin(), gz - p[0] * pitch.sin() - p[2] * pitch.cos()]
        }
    };
    let rows = strokes(kind, document, result);
    let mut bounds = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut body = String::new();
    for row in rows {
        let path = row.points.iter().copied().map(project).collect::<Vec<_>>();
        for p in &path {
            bounds[0] = bounds[0].min(p[0]);
            bounds[1] = bounds[1].min(p[1]);
            bounds[2] = bounds[2].max(p[0]);
            bounds[3] = bounds[3].max(p[1]);
        }
        let color = match row.role.as_str() {
            "member" | "frame" => "#385947",
            "timing" | "final-drive" => "#935424",
            "lever" | "tie-rod" => "#975e2c",
            "bucket" => "#536745",
            "front" => "#2d5e49",
            _ => "#536d5f",
        };
        let fill = if row.role == "bucket" { "#dce7d1" } else { "none" };
        let width = if matches!(row.role.as_str(), "member" | "axis") { 4 } else { 2 };
        let dash = if row.role == "tie-rod" || row.role == "timing" && row.member == "chain" {
            " stroke-dasharray=\"7 4\""
        } else {
            ""
        };
        let coords = path.iter().map(|p| format!("{:.5},{:.5}", p[0], p[1])).collect::<Vec<_>>().join(" ");
        write!(body,"<{} data-member=\"{}\" data-role=\"{}\" points=\"{}\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{width}\" stroke-linejoin=\"round\"{dash}/>",if row.closed{"polygon"}else{"polyline"},esc(&row.member),esc(&row.role),coords).unwrap();
    }
    if !bounds.iter().all(|v| v.is_finite()) {
        return Err("special.failure".into());
    }
    bounds[1] = bounds[1].min(0.);
    bounds[3] = bounds[3].max(0.);
    let [left, top, right, bottom] = [bounds[0] - 35., bounds[1] - 35., bounds[2] + 35., bounds[3] + 35.];
    // Studio uses non-scaling strokes; express them in model units for resvg.
    let scale = (right - left) / 700.;
    body = body
        .replace("stroke-width=\"4\"", &format!("stroke-width=\"{}\"", 4. * scale))
        .replace("stroke-width=\"2\"", &format!("stroke-width=\"{}\"", 2. * scale));
    let ground =
        if plan { String::new() } else { format!("<path d=\"M{left} 0H{right}\" stroke=\"#9cae9f\" fill=\"none\"/>") };
    Ok(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{left} {top} {} {}\" width=\"1200\" height=\"{}\">{ground}{body}</svg>",right-left,bottom-top,1200.*(bottom-top)/(right-left)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::project::test_support::Harness;
    use serde_json::json;
    #[test]
    fn graph_members_and_pose_are_drawn_for_every_family_variant_without_inventing_omitted_tubes() {
        let mut h = Harness::without_host();
        let renderer = crate::drawing::Renderer::new();
        for family in ["tandem", "long_john"] {
            for variant in ["diamond", "step-through", "mixte", "branched"] {
                h.project = crate::project::road();
                h.project
                    .edit("project.special_frame.apply", json!({"family":family,"variant":variant}), None)
                    .unwrap();
                let doc = h.project.document();
                let kind = if family == "tandem" { "tandem" } else { "bakfiets" };
                let result=h.project.query(&format!("project.{kind}"),json!({"document":doc,"configuration":doc["special_frame"]["configuration"],"handlebar_deg":if family=="long_john"{json!(0.)}else{Value::Null}}));
                // Tandem has no steering argument.
                let result = if family == "tandem" {
                    h.project
                        .query(
                            "project.tandem",
                            json!({"document":doc,"configuration":doc["special_frame"]["configuration"]}),
                        )
                        .unwrap()
                } else {
                    result.unwrap()
                };
                for plan in if family == "tandem" { vec![false] } else { vec![false, true] } {
                    let svg = svg(kind, doc, &result, plan).unwrap();
                    assert!(!svg.contains("NaN"));
                    renderer.render(&svg, 1200).unwrap();
                    assert!(svg.contains(if family == "tandem" {
                        "data-role=\"timing\""
                    } else {
                        "data-role=\"tie-rod\""
                    }));
                }
                let rows = strokes(kind, doc, &result);
                if variant == "step-through" {
                    assert!(!rows.iter().any(|r| r.member == "top_tube"));
                }
                if variant == "mixte" {
                    assert!(rows.iter().filter(|r| r.member.starts_with("extra_tube_")).count() >= 2);
                }
                if family == "long_john" {
                    let shifted = h
                        .project
                        .query(
                            "project.bakfiets",
                            json!({"document":doc,"configuration":result["configuration"],"handlebar_deg":15.}),
                        )
                        .unwrap();
                    assert_eq!(shifted["state"], "solved");
                    assert_ne!(svg(kind, doc, &result, true).unwrap(), svg(kind, doc, &shifted, true).unwrap());
                }
            }
        }
    }
    #[test]
    fn curved_attachment_fractions_follow_arc_length_and_recursive_extras_are_guarded() {
        assert_eq!(path_at(&[[0., 0., 0.], [3., 0., 0.], [3., 4., 0.]], 0.5), Some([3., 0.5, 0.]));
        let anchors = json!([{"member":"extra_tube_loop","endpoint":"start","host":"extra_tube_loop","fraction":0.},{"member":"extra_tube_loop","endpoint":"end","host":"bb","fraction":0.}]);
        let hosts = Hosts {
            paths: BTreeMap::from([("bb".into(), vec![[0.; 3]])]),
            extras: BTreeSet::from(["loop".into()]),
            anchors: &anchors,
            bb: [0.; 3],
            bb_width: 68.,
            rear: None,
            rear_old: 135.,
        };
        assert!(hosts.at("extra_tube_loop", 0.5, &mut BTreeSet::new()).is_none());
    }
}
