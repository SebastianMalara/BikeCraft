//! Invert drawing motion in the active driving dimensions. Each probe is an
//! ordinary geometry transaction on the original document, including its locks.
use super::{p, project, solve_drawing, FrameSpec};
use bikecraft_core::{assembly, CoreError, CoreResult, Resources};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn front(c: &Value) -> [&'static str; 2] {
    match c["mode"].as_str() {
        Some("effective_top_tube_stack") => ["effective_top_tube", "stack"],
        Some("effective_top_tube_angle") => ["effective_top_tube", "top_tube_angle"],
        Some("front_center_head_length") => ["front_center", "head_length"],
        Some("handlebar_xy") => ["handlebar_x", "handlebar_z"],
        Some("hand_polar") => ["bb_to_hands", "bb_to_hands_angle"],
        Some("handlebar_distances") => ["bb_to_handlebar", "saddle_to_handlebar"],
        _ => ["reach", "stack"],
    }
}
pub(super) fn rear(c: &Value) -> &str {
    match c["rear_mode"].as_str().unwrap_or("chainstay") {
        "rear_axle_seat_direct" => "chainstay",
        "rear_axle_seat_horizontal" => "rear_horizontal",
        mode => mode,
    }
}
fn frame(d: &Value) -> &Value {
    d.get("frame").unwrap_or(d)
}

pub(super) fn nodes(doc: &Value, spec: &FrameSpec, g: &Value, view: &str) -> CoreResult<Value> {
    if view == "cockpit" {
        return Ok(json!({}));
    }
    let side = view == "side";
    let dim = if side { 2 } else { 1 };
    let mut nodes = json!({});
    let c = &frame(doc)["constraints"];
    let front = front(c).map(|k| format!("v/{k}")).to_vec();
    let rear = vec![
        format!("v/{}", rear(c)),
        format!("v/{}", c["bb_mode"].as_str().unwrap_or("bb_drop")),
    ];
    let pose = bikecraft_core::ground::GroundPose::for_geometry(g);
    let mut aliases = Vec::new();
    let drawing_pose = if side {
        pose
    } else {
        super::stay_plane::pose(
            g,
            super::stay_plane::family(view)
                .ok_or_else(|| CoreError::validation("Unknown drawing view"))?,
        )
    };
    let mut add = |id: String, point: [f64; 3], drivers: Vec<String>| {
        nodes[id] = json!({"xy":project(drawing_pose.place(point),side),"point":pose.place(point),"drivers":drivers});
    };
    let pts = &g["points"];
    let geometry = &frame(doc)["geometry"];
    let on_upper_joint = |index: usize, tube: &Value, end: &str| {
        matches!(tube["id"].as_str(), Some("stoker-upper" | "rider-upper"))
            && geometry["topology"]["extra_tubes"][index][end]["tube"] == "seat_tube"
            && pts.get("top_seat_joint").is_some_and(|point| {
                p(point)
                    .into_iter()
                    .zip(p(&tube[end]))
                    .all(|(a, b)| (a - b).abs() < 1e-6)
            })
    };
    if side {
        for (id, key, drivers) in [
            ("head", "head_top", front),
            (
                "head_bottom",
                "head_bottom",
                vec![
                    "head_angle".into(),
                    if c["mode"] == "front_center_head_length" {
                        "v/head_length"
                    } else {
                        "head_length"
                    }
                    .into(),
                ],
            ),
            (
                "seat_top",
                "seat_top",
                vec!["seat_angle".into(), "seat_length".into()],
            ),
            (
                "fork_crown",
                "fork_crown",
                vec!["lower_headset_stack".into()],
            ),
            (
                "front_axle",
                "front_axle",
                vec!["fork_length".into(), "fork_offset".into()],
            ),
            ("bb", "bb", rear.clone()),
            ("rear", "rear_axle", rear.clone()),
        ] {
            add(id.into(), p(&pts[key]), drivers);
        }
        if let Some(point) = pts.get("seat_stay_joint") {
            add(
                "seat_stay_joint".into(),
                p(point),
                vec!["seat_stay_drop".into()],
            );
        }
        for (key, driver) in [
            ("top_head_joint", "top_joint_inset"),
            ("down_head_joint", "down_joint_inset"),
            ("top_seat_joint", "seat_joint_inset"),
        ] {
            if (key.starts_with("top_")
                && !spec.has_top_tube()
                && (key != "top_seat_joint"
                    || !g["extra_tubes"].as_array().is_some_and(|tubes| {
                        tubes.iter().enumerate().any(|(i, tube)| {
                            on_upper_joint(i, tube, "start") || on_upper_joint(i, tube, "end")
                        })
                    })))
                || (key == "down_head_joint" && !spec.has_down_tube())
            {
                continue;
            }
            let pt = if key == "top_seat_joint" {
                g["tubes"]["top_tube"].get("start").or(pts.get(key))
            } else {
                pts.get(key)
            };
            if let Some(pt) = pt {
                let driver = match (
                    key,
                    spec.topology.as_ref().and_then(|t| t.step_through.as_ref()),
                ) {
                    ("top_head_joint", Some(_)) if spec.has_top_tube() => {
                        "topology/step_through/head_offset_mm"
                    }
                    ("top_seat_joint", Some(_)) if spec.has_top_tube() => {
                        "topology/step_through/seat_offset_mm"
                    }
                    _ => driver,
                };
                add(key.into(), p(pt), vec![driver.into()]);
            }
        }
    } else {
        for (name, sign) in [("left", 1.), ("drive", -1.)] {
            add(
                format!("axle:{name}"),
                [
                    p(&pts["rear_axle"])[0],
                    sign * spec.rear_old / 2.,
                    p(&pts["rear_axle"])[2],
                ],
                vec![rear[0].clone(), "rear_old".into()],
            );
            add(
                format!("bb:{name}"),
                [0., sign * spec.bb_width / 2., 0.],
                vec!["bb_width".into()],
            );
        }
    }
    if spec.rear_triangle.is_none() {
        // In elevation the two implicit stays share a projected start. In plan
        // their lateral positions follow the two faces of the BB shell.
        for (key, name) in [("Drive", "drive"), ("Left", "left")] {
            if side && name == "left" {
                continue;
            }
            let id = format!("proxy:chain_{name}:start");
            let point = p(&g["chainstay_paths"][key]["samples"][0]);
            if side {
                aliases.push((id.clone(), "bb"));
            }
            add(id, point, vec!["bb_width".into()]);
        }
    }
    let dropouts = &g["rear_triangle"]["dropouts"];
    if let Some(origin) = dropouts.get("carrier_origin_mm") {
        for name in ["drive", "left"] {
            let mut drivers = Vec::new();
            if dropouts["mode"] == "slider" {
                drivers.push("rear_triangle/dropouts/slider_position_mm".into());
            }
            if !side {
                drivers.push(format!("rear_triangle/dropouts/{name}_reference_y_mm"));
            }
            if !drivers.is_empty() {
                let mut point = p(origin);
                point[1] = dropouts[format!("{name}_reference_y_mm")].as_f64().unwrap();
                add(format!("dropout:{name}"), point, drivers);
            }
        }
    }
    // A transverse host projects to a single point in side view. Move the
    // underlying frame datum there; the transverse station stays editable in plan.
    let alias_host = |aliases: &mut Vec<_>, node: String, host: &Value| {
        if side {
            let alias = match host["tube"].as_str() {
                Some("bb_shell") => "bb",
                Some("rear_axle") => "rear",
                _ => return,
            };
            aliases.push((node, alias));
        }
    };
    if let Some(topology) = &spec.topology {
        let joints = topology.drawing_joints(g, spec)?;
        for (i, joint) in geometry["topology"]["joints"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let id = joint["id"].as_str().unwrap();
            let path = format!("topology/joints/{i}");
            let drivers = if let Some(deck) = spec
                .longtail
                .as_ref()
                .and_then(|t| t.joint_drivers(id, side))
            {
                deck
            } else if joint["host"].is_object() {
                vec![format!("{path}/host/fraction")]
            } else {
                vec![
                    format!("{path}/position_mm/0"),
                    format!("{path}/position_mm/{dim}"),
                ]
            };
            alias_host(&mut aliases, format!("joint:{id}"), &joint["host"]);
            add(format!("joint:{id}"), joints[id], drivers);
        }
        for (i, tube) in g["extra_tubes"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            for end in ["start", "end"] {
                let host = &geometry["topology"]["extra_tubes"][i][end];
                if host["tube"].as_str().unwrap().starts_with("joint:") {
                    continue;
                }
                let node = format!("extra:{}:{end}", tube["id"].as_str().unwrap());
                if side && on_upper_joint(i, tube, end) {
                    continue;
                }
                alias_host(&mut aliases, node.clone(), host);
                add(
                    node,
                    p(&tube[end]),
                    vec![format!("topology/extra_tubes/{i}/{end}/fraction")],
                );
            }
        }
    }
    for (id, stay) in g["rear_triangle"]["stays"]
        .as_object()
        .into_iter()
        .flatten()
    {
        for end in ["start", "end"] {
            if end == "start"
                && geometry["rear_triangle"]["stays"][id]["start_at_seat_stay_joint"] == true
            {
                // Hosted ends use the shared station; an offset-based stay can
                // still be shaped independently from its shared station.
                if side || geometry["rear_triangle"]["stays"][id]["start_host"].is_object() {
                    continue;
                }
            }
            let base = format!("rear_triangle/stays/{id}");
            let drivers = if end == "start"
                && geometry["rear_triangle"]["stays"][id]["start_host"].is_object()
            {
                vec![format!("{base}/start_host/fraction")]
            } else {
                vec![
                    format!("{base}/{end}_offset_mm/0"),
                    format!("{base}/{end}_offset_mm/{dim}"),
                ]
            };
            if end == "start" {
                alias_host(
                    &mut aliases,
                    format!("stay:{id}:start"),
                    &geometry["rear_triangle"]["stays"][id]["start_host"],
                );
            }
            add(
                format!("stay:{id}:{end}"),
                p(&stay[format!("{end}_mm")]),
                drivers,
            );
        }
    }
    for (id, bridge) in g["rear_triangle"]["bridges"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let declared = &geometry["rear_triangle"]["bridges"][id];
        let station = [
            "from_dropout_mm",
            "axle_to_center_xz_mm",
            "axle_to_hole_face_xz_mm",
        ]
        .into_iter()
        .find(|k| declared[k].is_number());
        if let Some(station) = station {
            // The drive-side joint has its own offset. The opposite joint
            // follows whichever placement dimension the document declares.
            for (end, field) in [("start", "drive_offset_mm"), ("end", station)] {
                add(
                    format!("bridge:{id}:{end}"),
                    p(&bridge[format!("{end}_mm")]),
                    vec![format!("rear_triangle/bridges/{id}/{field}")],
                );
            }
        }
    }
    super::tube_bend::handles(spec, g, side, &mut add);
    for (id, alias) in aliases {
        nodes[&id]["drivers"] = nodes[alias]["drivers"].clone();
        nodes[&id]["motion_node"] = json!(alias);
    }
    Ok(nodes)
}

pub(super) fn geometry_value(g: &Value, path: &str) -> f64 {
    g.pointer(&format!("/{path}"))
        .and_then(Value::as_f64)
        .unwrap_or(0.)
}
pub(super) fn put(g: &mut Value, path: &str, value: f64) -> CoreResult<()> {
    let (parent, key) = path.rsplit_once('/').unwrap_or(("", path));
    let object = g
        .pointer_mut(&if parent.is_empty() {
            String::new()
        } else {
            format!("/{parent}")
        })
        .ok_or_else(|| CoreError::validation("Missing node dimension"))?;
    if object.is_array() {
        let index = key
            .parse::<usize>()
            .map_err(|_| CoreError::validation("Invalid node dimension"))?;
        object[index] = json!(value);
    } else {
        object[key] = json!(value);
    }
    Ok(())
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Predict a stay handle's drawing position for candidate driver values `q`
/// from the solved geometry, without running the full core check. The host
/// tube is sampled with the core's own `stay_host_point` (handling bends,
/// developed length and seat stay drop), and the plan view pose uses the
/// VIEW's family (matching `nodes`), with moved chords when linked.
#[allow(clippy::too_many_arguments)]
fn predict_stay_xy(
    geometry: &Value,
    spec: &FrameSpec,
    view: &str,
    family: &str,
    role: &str,
    end: &str,
    is_linked: bool,
    host_tube: Option<&str>,
    drivers: &[String],
    original: &[f64],
    q: &[f64],
) -> CoreResult<[f64; 2]> {
    let stays = &geometry["rear_triangle"]["stays"];
    let ends =
        |r: &str| -> ([f64; 3], [f64; 3]) { (p(&stays[r]["start_mm"]), p(&stays[r]["end_mm"])) };
    let mut pair = [
        ("chain_left", ends("chain_left")),
        ("chain_drive", ends("chain_drive")),
        ("seat_left", ends("seat_left")),
        ("seat_drive", ends("seat_drive")),
    ];
    let other = format!(
        "{family}_{}",
        if role.ends_with("_left") {
            "drive"
        } else {
            "left"
        }
    );
    let is_start = end == "start";
    let mut role_pt = [0.; 3];
    if let Some(tube) = host_tube.filter(|_| drivers.len() == 1 && drivers[0].ends_with("fraction"))
    {
        let pt = bikecraft_core::geometry::stay_host_point(tube, q[0], geometry, spec)?;
        let peer_pt = if is_linked && tube == "bb_shell" {
            bikecraft_core::geometry::stay_host_point(tube, 1. - q[0], geometry, spec)?
        } else {
            pt
        };
        for (name, pts) in &mut pair {
            if *name == role {
                if is_start {
                    pts.0 = pt;
                } else {
                    pts.1 = pt;
                }
                role_pt = pt;
            } else if is_linked && *name == other {
                if is_start {
                    pts.0 = peer_pt;
                } else {
                    pts.1 = peer_pt;
                }
            }
        }
    } else {
        let mut delta = [0.; 3];
        for ((d, &orig), &val) in drivers.iter().zip(original).zip(q) {
            let axis = d
                .rsplit('/')
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| CoreError::validation("Invalid stay offset driver"))?;
            delta[axis] = val - orig;
        }
        for (name, pts) in &mut pair {
            if *name == role {
                let target = if is_start { &mut pts.0 } else { &mut pts.1 };
                for i in 0..3 {
                    target[i] += delta[i];
                }
                role_pt = *target;
            } else if is_linked && *name == other {
                let target = if is_start { &mut pts.0 } else { &mut pts.1 };
                target[0] += delta[0];
                target[1] -= delta[1];
                target[2] += delta[2];
            }
        }
    }
    let side = view == "side";
    let drawing_pose = if side {
        bikecraft_core::ground::GroundPose::for_geometry(geometry)
    } else {
        let vf = super::stay_plane::family(view)
            .ok_or_else(|| CoreError::validation("Unknown drawing view"))?;
        let (left, drive) = if vf == "chain" {
            (pair[0].1, pair[1].1)
        } else {
            (pair[2].1, pair[3].1)
        };
        let chord = [
            (left.1[0] - left.0[0]) + (drive.1[0] - drive.0[0]),
            0.,
            (left.1[2] - left.0[2]) + (drive.1[2] - drive.0[2]),
        ];
        bikecraft_core::ground::GroundPose::from_pitch(chord[2].atan2(-chord[0]))
    };
    let placed = drawing_pose.place(role_pt);
    Ok(if side {
        [placed[0], -placed[2]]
    } else {
        [placed[0], -placed[1]]
    })
}

/// Finite-difference Jacobian of the cheap forward prediction at `cur`.
fn stay_jac(
    cur: &[f64],
    pos: [f64; 2],
    bounds: Option<[f64; 2]>,
    predict: &impl Fn(&[f64]) -> CoreResult<[f64; 2]>,
) -> CoreResult<[[f64; 2]; 2]> {
    let mut cols = [[0.; 2]; 2];
    for i in 0..cur.len() {
        let mut hi_q = cur.to_vec();
        let mut lo_q = cur.to_vec();
        let (mut a, mut b) = (pos, pos);
        let span = if let Some([lo, hi]) = bounds {
            let h = (1e-6 * (hi - lo).min(1.)).max(1e-8);
            if cur[i] + h <= hi && cur[i] - h >= lo {
                hi_q[i] += h;
                lo_q[i] -= h;
                a = predict(&lo_q)?;
                b = predict(&hi_q)?;
                2. * h
            } else if cur[i] + h <= hi {
                hi_q[i] += h;
                b = predict(&hi_q)?;
                h
            } else {
                lo_q[i] -= h;
                a = predict(&lo_q)?;
                h
            }
        } else {
            let h = 1e-3;
            hi_q[i] += h;
            lo_q[i] -= h;
            a = predict(&lo_q)?;
            b = predict(&hi_q)?;
            2. * h
        };
        cols[i] = [(b[0] - a[0]) / span, (b[1] - a[1]) / span];
    }
    Ok(cols)
}

/// Newton iteration on the cheap forward prediction (backtracking line
/// search, clamped host fraction). Leaves `q` at the converged point and
/// returns the predicted position there. Applies no refusal rules.
fn newton_stay(
    q: &mut [f64],
    target: [f64; 2],
    bounds: Option<[f64; 2]>,
    predict: &impl Fn(&[f64]) -> CoreResult<[f64; 2]>,
) -> CoreResult<[f64; 2]> {
    let one = q.len() == 1;
    let mut pos = predict(q)?;
    for _ in 0..24 {
        let r = [target[0] - pos[0], target[1] - pos[1]];
        if dot(r, r) < 1e-12 {
            break;
        }
        let cols = stay_jac(q, pos, bounds, predict)?;
        let delta = if one {
            let col = cols[0];
            let cc = dot(col, col);
            if cc < 1e-12 {
                return Err(CoreError::geometry(
                    "Node is fixed in this projection by its attachment",
                ));
            }
            let d = dot(r, col) / cc;
            if d.abs() < 1e-9 {
                break;
            }
            [d, 0.]
        } else {
            let [a, b] = cols;
            let det = a[0] * b[1] - a[1] * b[0];
            if det.abs() <= 1e-12 * a[0].hypot(a[1]) * b[0].hypot(b[1]) {
                return Err(CoreError::geometry(
                    "Node is fixed in this projection by its attachment",
                ));
            }
            [
                (r[0] * b[1] - r[1] * b[0]) / det,
                (a[0] * r[1] - a[1] * r[0]) / det,
            ]
        };
        let cur_err = dot(r, r);
        let mut alpha = 1.;
        let mut improved = None;
        for _ in 0..12 {
            let mut cand = q.to_vec();
            for i in 0..cand.len() {
                cand[i] += alpha * delta[i];
                if let Some([lo, hi]) = bounds {
                    cand[i] = cand[i].clamp(lo, hi);
                }
            }
            if cand != q {
                let cpos = predict(&cand)?;
                let cerr = dot(
                    [target[0] - cpos[0], target[1] - cpos[1]],
                    [target[0] - cpos[0], target[1] - cpos[1]],
                );
                if cerr < cur_err {
                    improved = Some((cand, cpos));
                    break;
                }
            }
            alpha *= 0.5;
        }
        let Some((next_q, next_pos)) = improved else {
            break;
        };
        q.copy_from_slice(&next_q);
        pos = next_pos;
    }
    Ok(pos)
}

/// Two-driver stay handles: converge both drivers onto the target and refuse
/// any silent shortfall.
fn solve_stay_prediction(
    q: &mut [f64],
    target: [f64; 2],
    bounds: Option<[f64; 2]>,
    predict: impl Fn(&[f64]) -> CoreResult<[f64; 2]>,
) -> CoreResult<()> {
    let pos = newton_stay(q, target, bounds, &predict)?;
    let r = [target[0] - pos[0], target[1] - pos[1]];
    if dot(r, r) >= 0.0004 {
        return Err(CoreError::geometry(
            "Stay drag did not converge to the requested position",
        ));
    }
    Ok(())
}

/// One-driver (hosted) stay handles: move the handle to the point of the host
/// nearest to the pointer over the whole allowed range. The predicted curve
/// is sampled by developed length, the Newton iteration starts from the
/// current position and the best sample basins, and the nearest result wins;
/// ties within 1e-5 mm keep the earlier start, so a folded projection keeps
/// the continuous branch. A start whose Newton fails contributes no
/// candidate. The existing one-driver refusals apply to the kept point.
fn solve_host_nearest(
    q: &mut [f64],
    original: &[f64],
    target: [f64; 2],
    bounds: [f64; 2],
    step: f64,
    predict: impl Fn(&[f64]) -> CoreResult<[f64; 2]>,
) -> CoreResult<()> {
    let [lo, hi] = bounds;
    let n = ((hi - lo) / step.max(1e-6)).ceil().clamp(8., 32.) as usize;
    let mut dist = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let f = lo + (hi - lo) * i as f64 / n as f64;
        let d = predict(&[f])
            .map(|pos| (target[0] - pos[0]).hypot(target[1] - pos[1]))
            .unwrap_or(f64::INFINITY);
        dist.push((f, d));
    }
    // Starts: the current position first, then the best sample and the best
    // other local minimum of the sampled distance.
    let mut starts = vec![q[0]];
    let best_i = (0..=n)
        .min_by(|&a, &b| {
            dist[a]
                .1
                .partial_cmp(&dist[b].1)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap();
    if dist[best_i].1.is_finite() && (dist[best_i].0 - q[0]).abs() > 1e-12 {
        starts.push(dist[best_i].0);
    }
    let mut second = None;
    for i in 0..=n {
        if (i as isize - best_i as isize).abs() < 3 || !dist[i].1.is_finite() {
            continue;
        }
        let left = if i == 0 { f64::INFINITY } else { dist[i - 1].1 };
        let right = if i == n { f64::INFINITY } else { dist[i + 1].1 };
        if dist[i].1 <= left
            && dist[i].1 <= right
            && second.is_none_or(|j: usize| dist[i].1 < dist[j].1)
        {
            second = Some(i);
        }
    }
    if let Some(i) = second {
        if (dist[i].0 - q[0]).abs() > 1e-12 && (dist[i].0 - dist[best_i].0).abs() > 1e-12 {
            starts.push(dist[i].0);
        }
    }
    const TIE_MM: f64 = 1e-5;
    let mut kept: Option<([f64; 2], f64)> = None;
    let mut kept_q = q[0];
    let mut first_err = None;
    for &s in &starts {
        let mut cand = [s];
        match newton_stay(&mut cand, target, Some([lo, hi]), &predict) {
            Ok(pos) => {
                let d = (target[0] - pos[0]).hypot(target[1] - pos[1]);
                if kept.is_none_or(|(_, kd)| d < kd - TIE_MM) {
                    kept = Some((pos, d));
                    kept_q = cand[0];
                }
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    let Some((pos, _)) = kept else {
        return Err(first_err.unwrap_or_else(|| {
            CoreError::geometry("Stay drag did not converge to the requested position")
        }));
    };
    q[0] = kept_q;
    // Existing one-driver refusals, applied to the kept nearest point.
    let col = stay_jac(q, pos, Some([lo, hi]), &predict)?[0];
    let norm = col[0].hypot(col[1]);
    if norm < 1e-6 {
        return Err(CoreError::geometry(
            "Node is fixed in this projection by its attachment",
        ));
    }
    let r = [target[0] - pos[0], target[1] - pos[1]];
    let along = dot(r, col) / norm;
    if q == original && along.abs() < 1e-6 {
        return Err(CoreError::geometry(
            "Motion is perpendicular to the active driving dimension",
        ));
    }
    if along.abs() > 0.02 {
        if (q[0] >= hi - 1e-12 && along > 0.02) || (q[0] <= lo + 1e-12 && along < -0.02) {
            return Err(CoreError::validation("Invalid stay start host"));
        }
        return Err(CoreError::geometry(
            "Stay drag did not converge to the requested position",
        ));
    }
    Ok(())
}

// A lock on a derived coordinate can couple both drivers (e.g. fixed reach
// under effective-top-tube + stack). Measuring the admissible target first
// lets the solver change the two drivers together in one locked transaction.
fn coupled_lock_target(
    input: &Value,
    base: &super::SolvedDrawing,
    res: &Resources,
) -> CoreResult<Option<Value>> {
    let id = input["node"].as_str().unwrap_or("");
    let is_head = id == "head";
    if !is_head && !["bb", "rear"].contains(&id) {
        return Ok(None);
    }
    let c = &frame(&base.doc)["constraints"];
    let fields = if is_head {
        ["reach", "stack"]
    } else {
        ["chainstay", "bb_drop"]
    };
    let locks = c["locked_fields"].as_array().unwrap();
    let locked = fields.map(|k| locks.iter().any(|v| v == k));
    if !locked.contains(&true) {
        return Ok(None);
    }
    let locked_error = || {
        CoreError::geometry(format!(
            "Locked geometry fields cannot change: {}",
            fields
                .iter()
                .zip(locked)
                .filter_map(|(k, l)| l.then_some(*k))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    };
    let original = &frame(&base.doc)["geometry"];
    let x = input["target"][0].as_f64().unwrap();
    let z = -input["target"][1].as_f64().unwrap();
    let rear_pt = p(&base.geometry["ground_points"]["rear_axle"]);
    let (x, z) = if id == "bb" {
        (rear_pt[0] - x, rear_pt[2] - z)
    } else {
        (x, z)
    };
    if !is_head && x >= 0. {
        return Err(CoreError::geometry(
            "Rear axle must remain behind the bottom bracket",
        ));
    }
    let head = p(&base.geometry["ground_points"]["head_top"]);
    let previous = if is_head {
        [head[0], head[2]]
    } else {
        [base.spec.chainstay, rear_pt[2]]
    };
    let mut desired = if is_head {
        [x, z]
    } else if locked[0] && !locked[1] {
        [previous[0], z * previous[0] / x.hypot(z)]
    } else {
        [x.hypot(if locked[1] { previous[1] } else { z }), z]
    };
    for i in 0..2 {
        if locked[i] {
            desired[i] = previous[i];
        } else if input["snap"] == true {
            desired[i] = desired[i].round();
        }
    }
    if (0..2).all(|i| (desired[i] - previous[i]).abs() < 1e-8) {
        return Err(locked_error());
    }

    // Fit the two physical coordinates first. Then replay the corresponding
    // driving values in the project's own front/rear mode. A ground lock can
    // require a change of construction coordinates as the frame pitches.
    let mut source = base.doc.clone();
    let frame = if source.get("frame").is_some() {
        &mut source["frame"]
    } else {
        &mut source
    };
    let locks = frame["constraints"]["locked_fields"].clone();
    frame["constraints"]["locked_fields"]
        .as_array_mut()
        .unwrap()
        .retain(|k| !fields.iter().any(|f| k == f));
    let mut fit = source.clone();
    let fit_frame = if fit.get("frame").is_some() {
        &mut fit["frame"]
    } else {
        &mut fit
    };
    fit_frame["constraints"]["mode"] = json!("reach_stack");
    fit_frame["constraints"]["rear_mode"] = json!("chainstay");
    fit_frame["constraints"]["bb_mode"] = json!("bb_drop");
    let mut targets = json!({});
    let mut changes = json!({});
    for (i, key) in fields.iter().enumerate() {
        if !is_head && i == 0 {
            changes[*key] = json!(desired[i]);
        } else {
            targets[*key] = json!(desired[i]);
            changes[*key] = original[*key].clone();
        }
    }
    let candidate = assembly::apply_geometry(
        &fit,
        &json!({"changes":changes,"ground_targets":targets}),
        res,
    )?;
    let view = input["view"].as_str().unwrap_or("side");
    let measured = super::preview(&candidate, view, res)?;
    let mut values = input["values"].clone();
    let drivers = if is_head {
        front(c)
    } else {
        [rear(c), c["bb_mode"].as_str().unwrap()]
    };
    for key in drivers {
        values[key] = measured["controls"][key].clone();
    }
    let mut doc = assembly::apply_geometry(
        &source,
        &json!({"mode":c["mode"],"values":values,"ground_targets":{}}),
        res,
    )?;
    let frame = if doc.get("frame").is_some() {
        &mut doc["frame"]
    } else {
        &mut doc
    };
    frame["constraints"]["locked_fields"] = locks;
    bikecraft_core::ground::check_locks(&base.doc, &doc, res)?;
    let mut result = super::preview_switchable(&doc, view, res)?;
    let mut changed = json!({});
    for key in drivers {
        if let (Some(a), Some(b)) = (
            result["controls"][key].as_f64(),
            input["values"][key].as_f64(),
        ) {
            if (a - b).abs() > 1e-8 {
                changed[key] = json!(a);
            }
        }
    }
    let new = &result["drawing_nodes"][if id == "bb" { "rear" } else { id }]["xy"];
    let xy: [f64; 2] =
        serde_json::from_value(new.clone()).map_err(|_| CoreError::geometry("Missing node"))?;
    if changed.as_object().unwrap().is_empty() {
        return Err(locked_error());
    }
    result["handle_position"] = if id == "bb" {
        json!([rear_pt[0] - xy[0], -rear_pt[2] - xy[1]])
    } else {
        json!(xy)
    };
    result["handle_values"] = changed;
    ground_readouts(&mut result);
    Ok(Some(result))
}

pub fn preview(input: &Value, resources: &Resources) -> CoreResult<Value> {
    let doc = &input["document"];
    let view = input["view"].as_str().unwrap_or("side");
    let id = input["node"].as_str().unwrap_or("");
    if id.starts_with("component/") {
        return super::component_edit::change(input, resources);
    }
    let target: [f64; 2] = serde_json::from_value(input["target"].clone())
        .map_err(|_| CoreError::validation("Invalid node position"))?;
    let base = solve_drawing(doc, resources)?;
    let c = &frame(&base.doc)["constraints"];
    if c["frame_locked"] == true {
        return Err(CoreError::geometry(
            "Locked geometry fields cannot change: frame",
        ));
    }
    let all = nodes(&base.doc, &base.spec, &base.geometry, view)?;
    // Use the canonical datum for coupled locks, BB-relative motion and snap.
    let original_id = id;
    let id = all[id]["motion_node"].as_str().unwrap_or(id);
    let mut target = target;
    if id != original_id {
        for (axis, value) in target.iter_mut().enumerate() {
            *value += all[id]["xy"][axis].as_f64().unwrap()
                - all[original_id]["xy"][axis].as_f64().unwrap();
        }
    }
    let mut input = input.clone();
    input["target"] = json!(target);
    input["node"] = json!(id);
    if let Some(result) = coupled_lock_target(&input, &base, resources)? {
        return Ok(result);
    }
    let entry = &all[id];
    let drivers: Vec<String> = serde_json::from_value(entry["drivers"].clone())
        .map_err(|_| CoreError::validation("Unknown drawing node"))?;
    // The Project plan handle edits an exact signed lateral offset. The
    // existing free-position operation still uses both projection drivers.
    let lateral = if let Some(value) = input.get("lateral_offset_mm") {
        let stay_bend = (view == "top" && id.starts_with("bend:chainstay_"))
            || (view == "seat_plan" && id.starts_with("bend:seatstay_"));
        if !stay_bend
            || base.spec.chainstay_layout == "legacy_yoke"
            || drivers.len() != 2
            || !drivers[1].ends_with("/offset_y_mm")
        {
            return Err(CoreError::validation(
                "Expected an editable stay bend in plan view",
            ));
        }
        Some(
            value
                .as_f64()
                .filter(|v| v.is_finite())
                .ok_or_else(|| CoreError::validation("Invalid lateral bend offset"))?,
        )
    } else {
        None
    };
    let g = &frame(&base.doc)["geometry"];
    // Attachment linkage is decided once from the drag-start document; the
    // request cannot override it (the bend route below keeps its override).
    let stay_drag = ["chain", "seat"].into_iter().find_map(|family| {
        let (side, end) = id
            .strip_prefix(&format!("stay:{family}_"))
            .and_then(|s| s.split_once(':'))?;
        let is_linked = super::tube_bend::linked(&g["rear_triangle"], family, &Value::Null);
        Some((family, format!("{family}_{side}"), end, is_linked))
    });
    if let Some((_, ref role, "start", true)) = stay_drag {
        if let Some(tube) = g["rear_triangle"]["stays"][role]["start_host"]["tube"].as_str() {
            if !super::tube_bend::mirrored_host_station(&base.geometry, &base.spec, tube) {
                return Err(CoreError::geometry(super::tube_bend::OFF_CENTRE_HOST_MSG));
            }
        }
    }
    let active = &input["values"];
    let mut q: Vec<_> = drivers
        .iter()
        .map(|d| {
            d.strip_prefix("v/")
                .and_then(|k| active[k].as_f64())
                .unwrap_or_else(|| geometry_value(g, d))
        })
        .collect();
    let original = q.clone();
    let xy = |nodes: &Value| -> CoreResult<[f64; 2]> {
        let key = if id == "bb" { "rear" } else { id };
        let mut value: [f64; 2] = serde_json::from_value(nodes[key]["xy"].clone())
            .map_err(|_| CoreError::geometry("Node no longer exists"))?;
        if id == "bb" {
            for (i, v) in value.iter_mut().enumerate() {
                *v = all["rear"]["xy"][i].as_f64().unwrap() - *v;
            }
        }
        Ok(value)
    };
    let trial = |q: &[f64],
                 targets: Option<&Value>|
     -> CoreResult<(Value, [f64; 2], [f64; 3], Value)> {
        let mut changes = json!({});
        let mut values = active.clone();
        for (key, &value) in drivers.iter().zip(q) {
            if let Some(k) = key.strip_prefix("v/") {
                values[k] = json!(value);
            } else {
                if let Some((root, _)) = key.split_once('/') {
                    if changes.get(root).is_none() {
                        changes[root] = g[root].clone();
                    }
                }
                put(&mut changes, key, value)?;
            }
        }
        if id == "top_seat_joint" && drivers[0] == "seat_joint_inset" {
            let inset = q[0];
            let drop = base.spec.seat_joint_inset + base.spec.seat_stay_drop - inset;
            if drop < -1e-8 {
                return Err(CoreError::geometry(
                    "The top tube joint cannot move below the seat stay joint",
                ));
            }
            changes["seat_stay_drop"] = json!(drop.max(0.));
            if let Some(rear) =
                bikecraft_core::geometry::hold_legacy_seat_stays(&base.spec, &base.geometry, inset)?
            {
                changes["rear_triangle"] = json!(rear);
            }
        }
        // Without "different stays per side" a bend drag in any view keeps
        // the two stays of the family mirrored (#136/#137).
        for family in ["chain", "seat"] {
            if let Some((side, _)) = id
                .strip_prefix(&format!("bend:{family}stay_"))
                .and_then(|s| s.split_once(':'))
            {
                if super::tube_bend::linked(&g["rear_triangle"], family, &input) {
                    super::stay_plane::mirror(
                        &mut changes["rear_triangle"],
                        &format!("{family}_{side}"),
                    );
                }
            }
        }
        // A stay attachment drag mirrors onto the other side like the typed
        // edit, while the pair still mirrors (#136/#137). Unsupported hosts
        // were already refused before entering the solver.
        if let Some((_, ref role, _, true)) = stay_drag {
            super::tube_bend::mirror_stay_onto_other(&mut changes["rear_triangle"], role)?;
        }
        let mut payload = json!({"changes":changes,"mode":c["mode"],"values":values});
        if let Some(targets) = targets {
            payload["ground_targets"] = targets.clone();
        } else if c["locked_fields"]
            .as_array()
            .is_some_and(|locks| !locks.is_empty())
        {
            payload["ground_targets"] = json!({});
        }
        let updated = assembly::apply_geometry(&base.doc, &payload, resources)?;
        let resolved = solve_drawing(&updated, resources)?;
        let pos = nodes(&resolved.doc, &resolved.spec, &resolved.geometry, view)?;
        Ok((updated, xy(&pos)?, p(&pos[id]["point"]), resolved.geometry))
    };
    let mut pos = xy(&all)?;
    let mut updated = base.doc.clone();
    let mut point3 = p(&entry["point"]);
    let mut scales = vec![1.; drivers.len()];
    if let Some((family, ref role, end, is_linked)) = stay_drag {
        let host_tube = g["rear_triangle"]["stays"][role]["start_host"]["tube"].as_str();
        let hosted = host_tube.is_some() && drivers.len() == 1 && drivers[0].ends_with("fraction");
        let mut cur_geom = base.geometry.clone();
        let mut cur_spec = base.spec.clone();
        let mut cur_orig = original.clone();
        if hosted {
            let len = bikecraft_core::geometry::stay_host_length(
                host_tube.unwrap(),
                &cur_geom,
                &cur_spec,
            )?;
            scales[0] = len.max(1e-9);
        }
        let mut converged = false;
        for _ in 0..6 {
            let r = [target[0] - pos[0], target[1] - pos[1]];
            if dot(r, r) < 0.0004 {
                converged = true;
                break;
            }
            let bounds = if hosted {
                let tube = host_tube.unwrap();
                let lo = if tube == "seat_tube" && cur_spec.seat_stay_drop > 0. {
                    let len =
                        bikecraft_core::geometry::stay_host_length(tube, &cur_geom, &cur_spec)?;
                    (cur_spec.seat_stay_drop / len + 1e-9).min(1.)
                } else {
                    0.
                };
                Some([lo, 1.])
            } else {
                None
            };
            if hosted {
                // One-driver handle on a host tube: go to the host point
                // nearest the pointer over the whole allowed range.
                let [lo, hi] = bounds.unwrap_or([0., 1.]);
                let step = 4.0 / scales[0].max(1e-9);
                solve_host_nearest(&mut q, &cur_orig, target, [lo, hi], step, |cand| {
                    predict_stay_xy(
                        &cur_geom, &cur_spec, view, family, role, end, is_linked, host_tube,
                        &drivers, &cur_orig, cand,
                    )
                })?;
            } else {
                solve_stay_prediction(&mut q, target, bounds, |cand| {
                    predict_stay_xy(
                        &cur_geom, &cur_spec, view, family, role, end, is_linked, host_tube,
                        &drivers, &cur_orig, cand,
                    )
                })?;
            }
            let pred_pos = predict_stay_xy(
                &cur_geom, &cur_spec, view, family, role, end, is_linked, host_tube, &drivers,
                &cur_orig, &q,
            )?;
            let (next_doc, next_pos, next_pt3, next_geom) = trial(&q, None)?;
            updated = next_doc;
            pos = next_pos;
            point3 = next_pt3;
            cur_geom = next_geom;
            cur_spec = bikecraft_core::models::frame_spec(&frame(&updated)["geometry"])?;
            cur_orig = q.clone();
            if hosted && (pos[0] - pred_pos[0]).hypot(pos[1] - pred_pos[1]) < 0.02 {
                // Single-driver handles converge when the prediction reached
                // the nearest point on the curve and the real trial matches it.
                converged = true;
                break;
            }
        }
        if !converged {
            // The last real trial may already sit within tolerance.
            let r = [target[0] - pos[0], target[1] - pos[1]];
            if dot(r, r) < 0.0004 {
                converged = true;
            }
        }
        if !converged {
            return Err(CoreError::geometry(
                "Stay drag did not converge to the requested position",
            ));
        }
        if hosted {
            scales[0] = bikecraft_core::geometry::stay_host_length(
                host_tube.unwrap(),
                &cur_geom,
                &cur_spec,
            )?
            .max(1e-9);
        }
        let _ = point3;
    } else {
        let iterations = if let Some(offset) = lateral {
            q[1] = offset;
            if q != original {
                (updated, pos, _, _) = trial(&q, None)?;
            }
            0
        } else {
            6
        };
        for _ in 0..iterations {
            let r = [target[0] - pos[0], target[1] - pos[1]];
            if dot(r, r) < 0.0004 {
                break;
            }
            let mut cols = [[0.; 2]; 2];
            let mut error = None;
            for (i, d) in drivers.iter().enumerate() {
                let h = if d.ends_with("fraction") {
                    0.0001
                } else {
                    0.01
                };
                for step in [h, -h] {
                    let mut probe = q.clone();
                    probe[i] += step;
                    match trial(&probe, None) {
                        Ok((_, point, next3, _)) => {
                            if d.ends_with("fraction") {
                                scales[i] = ((next3[0] - point3[0])
                                    .hypot(next3[1] - point3[1])
                                    .hypot(next3[2] - point3[2])
                                    / step.abs())
                                .max(1e-9);
                            }
                            cols[i] = [(point[0] - pos[0]) / step, (point[1] - pos[1]) / step];
                            break;
                        }
                        Err(e) => error = Some(e),
                    }
                }
            }
            let [a, b] = cols;
            let det = a[0] * b[1] - a[1] * b[0];
            let mut delta = [0.; 2];
            if det.abs() > 1e-5 * a[0].hypot(a[1]) * b[0].hypot(b[1]) && det.abs() > 1e-9 {
                delta = [
                    (r[0] * b[1] - r[1] * b[0]) / det,
                    (a[0] * r[1] - a[1] * r[0]) / det,
                ];
            } else {
                let i = usize::from(dot(b, b) > dot(a, a));
                let col = cols[i];
                if dot(col, col) < 1e-12 {
                    return Err(error.unwrap_or_else(|| {
                        CoreError::geometry("Node is fixed in this projection by its attachment")
                    }));
                }
                delta[i] = dot(r, col) / dot(col, col);
                if delta[i].abs() < 1e-6 {
                    if q == original {
                        return Err(error.unwrap_or_else(|| {
                            CoreError::geometry(
                                "Motion is perpendicular to the active driving dimension",
                            )
                        }));
                    }
                    break;
                }
            }
            for (i, value) in q.iter_mut().enumerate() {
                *value += delta[i];
            }
            (updated, pos, point3, _) = trial(&q, None)?;
        }
    }
    if lateral.is_none() && input["snap"] == true {
        let measured = super::preview(&updated, view, resources)?;
        let mut targets = json!({});
        for (i, d) in drivers.iter().enumerate() {
            if (q[i] - original[i]).abs() < 1e-8 {
                continue;
            }
            let step = if d.rsplit('/').next().unwrap().contains("angle") {
                0.5
            } else {
                1. / scales[i]
            };
            let field = d.strip_prefix("v/").unwrap_or(d);
            if let Some(value) = measured["ground_controls"][field].as_f64() {
                targets[field] = json!((value / step).round() * step);
            } else {
                q[i] = (q[i] / step).round() * step;
            }
        }
        (updated, pos, _, _) = trial(&q, Some(&targets))?;
    }
    bikecraft_core::ground::check_locks(&base.doc, &updated, resources)?;
    let mut result = super::preview_switchable(&updated, view, resources)?;
    result["handle_scales"] = json!(drivers.iter().zip(scales).collect::<BTreeMap<_, _>>());
    result["handle_position"] = json!(pos);
    result["handle_values"] = json!(drivers
        .iter()
        .zip(q)
        .filter(|(d, v)| {
            let old = d
                .strip_prefix("v/")
                .and_then(|k| active[k].as_f64())
                .unwrap_or_else(|| geometry_value(g, d));
            (*v - old).abs() > 1e-7
        })
        .collect::<BTreeMap<_, _>>());
    ground_readouts(&mut result);
    Ok(result)
}

fn ground_readouts(result: &mut Value) {
    let controls = &result["ground_controls"];
    let mut readouts = result["handle_values"].clone();
    for (driver, value) in readouts.as_object_mut().unwrap() {
        if let Some(placed) = controls.get(driver.strip_prefix("v/").unwrap_or(driver)) {
            *value = placed.clone();
        }
    }
    result["handle_values"] = readouts;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn resources() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }
    fn move_by(
        doc: &Value,
        node: &str,
        delta: [f64; 2],
        resources: &Resources,
    ) -> CoreResult<Value> {
        let base = super::super::preview(doc, "side", resources)?;
        let c = &base["constraints"];
        let keys = front(c);
        let mut values = json!({});
        for key in [keys[0], keys[1], rear(c), c["bb_mode"].as_str().unwrap()] {
            values[key] = base["controls"][key].clone();
        }
        let xy = &base["drawing_nodes"][node]["xy"];
        let target = [
            xy[0].as_f64().unwrap() + delta[0],
            xy[1].as_f64().unwrap() + delta[1],
        ];
        preview(
            &json!({"document":doc,"node":node,"view":"side","values":values,"target":target}),
            resources,
        )
    }
    fn values_of(base: &Value) -> Value {
        let c = &base["constraints"];
        let keys = front(c);
        let mut values = json!({});
        for key in [keys[0], keys[1], rear(c), c["bb_mode"].as_str().unwrap()] {
            values[key] = base["controls"][key].clone();
        }
        values
    }
    fn node_xy(doc: &Value, node: &str, view: &str, resources: &Resources) -> [f64; 2] {
        let base = super::super::preview(doc, view, resources).unwrap();
        let xy = &base["drawing_nodes"][node]["xy"];
        [xy[0].as_f64().unwrap(), xy[1].as_f64().unwrap()]
    }
    fn drag_in(
        doc: &Value,
        node: &str,
        view: &str,
        delta: [f64; 2],
        extra: Value,
        resources: &Resources,
    ) -> CoreResult<Value> {
        let base = super::super::preview(doc, view, resources)?;
        let xy = &base["drawing_nodes"][node]["xy"];
        let target = [
            xy[0].as_f64().unwrap() + delta[0],
            xy[1].as_f64().unwrap() + delta[1],
        ];
        let mut request = json!({"document":doc,"node":node,"view":view,"values":values_of(&base),"target":target});
        for (key, value) in extra.as_object().unwrap() {
            request[key] = value.clone();
        }
        preview(&request, resources)
    }
    fn type_stay(
        doc: &Value,
        member: &str,
        edit: Value,
        resources: &Resources,
    ) -> CoreResult<Value> {
        let base = super::super::preview(doc, "side", resources)?;
        let mut input =
            json!({"document":doc,"view":"side","member":member,"values":values_of(&base)});
        for (key, value) in edit.as_object().unwrap() {
            input[key] = value.clone();
        }
        super::super::tube_bend::change(&input, resources)
    }
    /// A road document with a declared rear triangle whose two stays of each
    /// family mirror (the pair is linked) and no seat stay drop, so every
    /// stay end carries a side-view node.
    fn linked_stay_doc(resources: &Resources) -> Value {
        let mut doc = bikecraft_core::projects::new("road", None, resources).unwrap();
        doc["geometry"]["seat_stay_drop"] = json!(0.);
        let spec = bikecraft_core::models::frame_spec(&doc["geometry"]).unwrap();
        doc["geometry"]["rear_triangle"] =
            json!(bikecraft_core::rear_triangle::defaults(&spec).unwrap());
        doc
    }
    fn longtail_doc() -> Value {
        serde_json::from_str(include_str!(
            "../../../examples/longtail-wizard-project.json"
        ))
        .unwrap()
    }
    fn peer_role(role: &str) -> String {
        let (f, s) = role.split_once('_').unwrap();
        format!("{f}_{}", if s == "left" { "drive" } else { "left" })
    }
    fn canonical(doc: &Value) -> Value {
        if doc.get("frame").is_some() {
            let mut copy = doc.clone();
            copy["frame"] = bikecraft_core::documents::load_document(&doc["frame"]).unwrap();
            copy
        } else {
            bikecraft_core::documents::load_document(doc).unwrap()
        }
    }
    fn stays(doc: &Value) -> Value {
        let loaded = canonical(doc);
        frame(&loaded)["geometry"]["rear_triangle"]["stays"].clone()
    }
    fn open_rear(doc: &Value) -> Value {
        let loaded = canonical(doc);
        frame(&loaded)["geometry"]["rear_triangle"].clone()
    }
    fn expected_document(doc: &Value, changes: &[(&str, Value)]) -> Value {
        let mut expected = canonical(doc);
        let target = if expected.get("frame").is_some() {
            &mut expected["frame"]
        } else {
            &mut expected
        };
        for (field, value) in changes {
            target["geometry"][field] = value.clone();
            target["evidence"][field] = json!({"basis":"declared","reference":null,"note":"Updated by geometry transaction."});
        }
        canonical(&expected)
    }
    fn mirror_offset(v: &Value) -> Value {
        let y = v[1].as_f64().unwrap();
        json!([v[0].clone(), json!(0. - y), v[2].clone()])
    }
    fn side_pose(doc: &Value, r: &Resources) -> bikecraft_core::ground::GroundPose {
        bikecraft_core::ground::GroundPose::for_geometry(&solve_drawing(doc, r).unwrap().geometry)
    }
    fn expected_side_offset(
        doc: &Value,
        start: [f64; 3],
        delta: [f64; 2],
        r: &Resources,
    ) -> [f64; 3] {
        let pose = side_pose(doc, r);
        let (x, z) = (pose.place([1., 0., 0.]), pose.place([0., 0., 1.]));
        [
            start[0] + delta[0] * x[0] - delta[1] * x[2],
            start[1],
            start[2] + delta[0] * z[0] - delta[1] * z[2],
        ]
    }
    /// Radial 0.02 mm tolerance, matching the solver's stop threshold.
    fn assert_reached(result: &Value, target: [f64; 2], what: &str) {
        let got = [
            result["handle_position"][0].as_f64().unwrap(),
            result["handle_position"][1].as_f64().unwrap(),
        ];
        let dist = (got[0] - target[0]).hypot(got[1] - target[1]);
        assert!(
            dist < 0.02,
            "{what}: radial error {dist:.6} mm ({got:?} vs {target:?})"
        );
    }
    fn run_drag(
        doc: &Value,
        node: &str,
        view: &str,
        target: [f64; 2],
        extra: Value,
        r: &Resources,
    ) -> CoreResult<Value> {
        let base = super::super::preview(doc, view, r)?;
        let mut req = json!({"document":doc,"node":node,"view":view,"values":values_of(&base),"target":target});
        for (k, v) in extra.as_object().unwrap() {
            req[k] = v.clone();
        }
        preview(&req, r)
    }
    #[allow(clippy::too_many_arguments)]
    fn check_stay_offset(
        doc: &Value,
        role: &str,
        end: &str,
        view: &str,
        target: [f64; 2],
        expected: [f64; 3],
        fixed_axis: usize,
        linked: bool,
        extra: Value,
        check_typed: bool,
        r: &Resources,
        what: &str,
    ) -> Value {
        let (node, key, other) = (
            format!("stay:{role}:{end}"),
            format!("{end}_offset_mm"),
            peer_role(role),
        );
        let dragged = run_drag(doc, &node, view, target, extra.clone(), r)
            .unwrap_or_else(|e| panic!("{what}: {}", e.message));
        if extra.get("snap") != Some(&json!(true)) {
            assert_reached(&dragged, target, what);
        }
        let moved = stays(&dragged["document"])[role][&key].clone();
        assert_ne!(moved, stays(doc)[role][&key], "{what}: did not move");
        let got = p(&moved);
        assert_eq!(
            got[fixed_axis], expected[fixed_axis],
            "{what}: fixed axis changed"
        );
        let err = (got[0] - expected[0])
            .hypot(got[1] - expected[1])
            .hypot(got[2] - expected[2]);
        assert!(err < 0.02, "{what}: {got:?} vs {expected:?} (err {err:.6})");
        let mut rear = open_rear(doc);
        rear["stays"][role][&key] = moved.clone();
        if linked {
            let m = mirror_offset(&moved);
            assert_eq!(
                stays(&dragged["document"])[&other][&key],
                m,
                "{what}: mirror"
            );
            rear["stays"][&other][&key] = m;
        } else {
            assert_eq!(
                stays(&dragged["document"])[&other],
                stays(doc)[&other],
                "{what}: peer moved"
            );
        }
        assert_eq!(
            dragged["document"],
            expected_document(doc, &[("rear_triangle", rear)]),
            "{what}: doc"
        );
        if check_typed {
            let mut edit = json!({"set_attachment":{}});
            edit["set_attachment"][&key] = moved;
            let typed = type_stay(doc, &role.replacen('_', "stay_", 1), edit, r)
                .unwrap_or_else(|e| panic!("{what} typed: {}", e.message));
            assert_eq!(typed["document"], dragged["document"], "{what}: typed");
        }
        dragged
    }
    #[allow(clippy::too_many_arguments)]
    fn check_side_drag(
        doc: &Value,
        role: &str,
        end: &str,
        delta: [f64; 2],
        linked: bool,
        extra: Value,
        check_typed: bool,
        r: &Resources,
        what: &str,
    ) -> Value {
        let start = p(&stays(doc)[role][format!("{end}_offset_mm")]);
        let target = asked(doc, &format!("stay:{role}:{end}"), "side", delta, r);
        check_stay_offset(
            doc,
            role,
            end,
            "side",
            target,
            expected_side_offset(doc, start, delta, r),
            1,
            linked,
            extra,
            check_typed,
            r,
            what,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn check_host_drag(
        doc: &Value,
        role: &str,
        view: &str,
        target: [f64; 2],
        expected_f: f64,
        length: f64,
        reflect: bool,
        r: &Resources,
        what: &str,
    ) {
        let other = peer_role(role);
        let dragged = run_drag(
            doc,
            &format!("stay:{role}:start"),
            view,
            target,
            json!({}),
            r,
        )
        .unwrap_or_else(|e| panic!("{what}: {}", e.message));
        assert_reached(&dragged, target, what);
        let f = stays(&dragged["document"])[role]["start_host"]["fraction"]
            .as_f64()
            .unwrap();
        assert!(
            (f - expected_f).abs() * length < 0.02,
            "{what}: {f} vs {expected_f}"
        );
        let peer_f = if reflect { 1. - f } else { f };
        assert_eq!(
            stays(&dragged["document"])[&other]["start_host"]["fraction"],
            json!(peer_f),
            "{what}: mirror"
        );
        let mut rear = open_rear(doc);
        rear["stays"][role]["start_host"]["fraction"] = json!(f);
        rear["stays"][&other]["start_host"]["fraction"] = json!(peer_f);
        assert_eq!(
            dragged["document"],
            expected_document(doc, &[("rear_triangle", rear)]),
            "{what}: doc"
        );
        let typed = type_stay(
            doc,
            &role.replacen('_', "stay_", 1),
            json!({"set_start_host":{"fraction":f}}),
            r,
        )
        .unwrap_or_else(|e| panic!("{what} typed: {}", e.message));
        assert_eq!(typed["document"], dragged["document"], "{what}: typed");
    }
    fn asked(
        doc: &Value,
        node: &str,
        view: &str,
        delta: [f64; 2],
        resources: &Resources,
    ) -> [f64; 2] {
        let xy = node_xy(doc, node, view, resources);
        [xy[0] + delta[0], xy[1] + delta[1]]
    }
    #[test]
    fn seat_joints_move_independently_and_respect_locks() {
        let r = resources();
        let classic = bikecraft_core::projects::new("road", None, &r).unwrap();
        let start = super::super::preview(&classic, "side", &r).unwrap();
        let nodes = &start["drawing_nodes"];
        assert_eq!(
            nodes["seat_stay_joint"]["point"],
            nodes["top_seat_joint"]["point"]
        );
        let dropped = move_by(&classic, "seat_stay_joint", [3., 12.], &r).unwrap();
        let near = |before: &Value, after: &Value| {
            assert!(p(before)
                .into_iter()
                .zip(p(after))
                .all(|(a, b)| (a - b).abs() < 1e-6));
        };
        near(
            &nodes["top_seat_joint"]["point"],
            &dropped["drawing_nodes"]["top_seat_joint"]["point"],
        );
        let raised = move_by(&dropped["document"], "top_seat_joint", [-1., -4.], &r).unwrap();
        near(
            &dropped["drawing_nodes"]["seat_stay_joint"]["point"],
            &raised["drawing_nodes"]["seat_stay_joint"]["point"],
        );
        assert_ne!(
            dropped["drawing_nodes"]["top_seat_joint"]["point"],
            raised["drawing_nodes"]["top_seat_joint"]["point"]
        );
        assert!(move_by(&classic, "seat_stay_joint", [-1., -5.], &r).is_err());
        let mut locked = dropped["document"].clone();
        locked["constraints"]["locked_fields"] = json!(["seat_stay_drop"]);
        let error = move_by(&locked, "seat_stay_joint", [1., 4.], &r).unwrap_err();
        assert!(error.message.contains("seat_stay_drop"), "{error:?}");
    }

    #[test]
    fn material_deck_gesture_resizes_all_incident_members_and_keeps_brace_stations() {
        let r = resources();
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/longtail-wizard-project.json"
        ))
        .unwrap();
        let moved = move_by(&doc, "extra:longtail-brace-left:end", [4., 0.], &r).unwrap();
        let brace = |doc: &Value| {
            doc["geometry"]["topology"]["extra_tubes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["id"] == "longtail-brace-left")
                .unwrap()["end"]["fraction"]
                .as_f64()
                .unwrap()
        };
        assert_ne!(brace(&doc), brace(&moved["document"]));
        let resized = move_by(
            &moved["document"],
            "joint:longtail-back-left",
            [-9., -4.],
            &r,
        )
        .unwrap();
        let next = &resized["document"];
        let deck = &next["geometry"]["longtail"];
        assert!(deck["deck_length_mm"].as_f64().unwrap() > 800.);
        assert_eq!(brace(next), brace(&moved["document"]));
        assert_eq!(
            next["geometry"]["rear_triangle"],
            doc["geometry"]["rear_triangle"]
        );
        assert_eq!(next["evidence"]["longtail"]["basis"], "declared");
        assert_eq!(next["evidence"]["topology"]["basis"], "declared");
        let parts = &resized["editable_parts"];
        for id in [
            "extra_tube_longtail-rail-left",
            "extra_tube_longtail-cross-back",
        ] {
            assert!(parts[id]["nodes"]
                .as_array()
                .unwrap()
                .contains(&json!("joint:longtail-back-left")));
        }
        let reopened = super::super::preview(next, "side", &r).unwrap();
        assert_eq!(reopened["drawing_nodes"], resized["drawing_nodes"]);
        assert!(move_by(next, "joint:longtail-front-left", [0., 150.], &r).is_err());
        let mut locked = next.clone();
        locked["constraints"]["frame_locked"] = json!(true);
        assert!(move_by(&locked, "joint:longtail-back-left", [1., -2.], &r).is_err());
    }

    #[test]
    fn an_unconnected_joint_can_be_reached_from_initial_fit() {
        let r = resources();
        let doc = json!({"topology":{"extra_tubes":[], "joints":[{"id":"datum","position_mm":[1800.,150.,950.]}]}});
        for view in ["side", "top"] {
            let out = super::super::preview(&doc, view, &r).unwrap();
            let svg = out["svg"].as_str().unwrap();
            let box_values: Vec<f64> = svg
                .split("viewBox=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            for axis in 0..2 {
                let at = out["drawing_nodes"]["joint:datum"]["xy"][axis]
                    .as_f64()
                    .unwrap();
                assert!(at > box_values[axis] && at < box_values[axis] + box_values[axis + 2]);
            }
            assert_eq!(
                out["editable_parts"]["joint:datum"]["nodes"],
                json!(["joint:datum"])
            );
        }
    }

    #[test]
    fn transverse_attachments_move_the_datum_in_side_view_and_station_in_plan() {
        let r = resources();
        let doc: Value =
            serde_json::from_str(include_str!("../../../examples/mixte-study.json")).unwrap();
        let id = format!(
            "extra:{}:end",
            doc["topology"]["extra_tubes"][0]["id"].as_str().unwrap()
        );
        let side = move_by(&doc, &id, [3., -1.], &r).unwrap();
        assert_eq!(side["drawing_nodes"][&id]["motion_node"], "rear");
        assert_eq!(
            side["document"]["geometry"]["topology"]["extra_tubes"][0]["end"],
            doc["topology"]["extra_tubes"][0]["end"]
        );
        let top = super::super::preview(&side["document"], "top", &r).unwrap();
        assert!(top["drawing_nodes"][&id]["motion_node"].is_null());
        assert!(top["drawing_nodes"][&id]["drivers"][0]
            .as_str()
            .unwrap()
            .ends_with("fraction"));
    }

    #[test]
    fn ground_contacts_follow_every_active_driver_pair() {
        let r = resources();
        for rear_height in [35., 54.] {
            let mut doc = bikecraft_core::documents::load_document(&json!({
                "front_tire_height":35.,"rear_tire_height":rear_height,"seat_joint_inset":20.
            }))
            .unwrap();
            for front in [
                "reach_stack",
                "effective_top_tube_stack",
                "effective_top_tube_angle",
                "front_center_head_length",
            ] {
                doc["constraints"]["mode"] = json!(front);
                for rear in ["chainstay", "rear_horizontal"] {
                    doc["constraints"]["rear_mode"] = json!(rear);
                    for bottom in ["bb_drop", "bb_height"] {
                        doc["constraints"]["bb_mode"] = json!(bottom);
                        for node in [
                            "head",
                            "head_bottom",
                            "seat_top",
                            "bb",
                            "rear",
                            "top_head_joint",
                            "down_head_joint",
                            "top_seat_joint",
                        ] {
                            let out = move_by(&doc, node, [1., -1.], &r).unwrap_or_else(|e| {
                                panic!("{front}/{rear}/{bottom}/{node}: {e:?}")
                            });
                            let pts = &out["ground_points"];
                            let gap = pts["front_axle"][2].as_f64().unwrap()
                                - 35.
                                - pts["rear_axle"][2].as_f64().unwrap()
                                + rear_height;
                            assert!(gap.abs() < 1e-8, "{front}/{rear}/{bottom}/{node}: {gap}");
                            let reopened =
                                super::super::preview(&out["document"], "side", &r).unwrap();
                            assert_eq!(pts, &reopened["ground_points"]);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn unlocked_node_motion_preserves_each_ground_lock() {
        let r = resources();
        let mut doc = bikecraft_core::documents::load_document(&json!({
            "seat_joint_inset":20.,"bb_bore":34.,"head_upper_od":51.,"rear_tire_width":42.
        }))
        .unwrap();
        let base = super::super::preview(&doc, "side", &r).unwrap();
        let keys = base["document"]["geometry"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, v)| v.is_number())
            .map(|(k, _)| k.as_str());
        for key in keys {
            doc["constraints"]["locked_fields"] = json!([key]);
            for node in [
                "head",
                "head_bottom",
                "seat_top",
                "bb",
                "rear",
                "top_head_joint",
                "down_head_joint",
                "top_seat_joint",
            ] {
                let movement = move_by(&doc, node, [2., -1.], &r);
                if base["drawing_nodes"][node]["drivers"] == json!([key]) {
                    assert!(movement.unwrap_err().message.contains(key));
                    continue;
                }
                let result = movement.unwrap_or_else(|e| panic!("{key} × {node}: {}", e.message));
                let reading = |p: &Value| {
                    p["ground_controls"][key]
                        .as_f64()
                        .or_else(|| p["document"]["geometry"][key].as_f64())
                        .unwrap()
                };
                assert!(
                    (reading(&base) - reading(&result)).abs() < 1e-7,
                    "{key} × {node}"
                );
                assert_ne!(result["document"]["geometry"], doc["geometry"]);
            }
        }
    }
    #[test]
    fn mounted_driver_modes_share_ground_with_mixed_wheels() {
        let resources = resources();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-mounted-assembly-study.json"
        ))
        .unwrap();
        for (front, rear, bb) in [
            ("handlebar_xy", "rear_axle_seat_direct", "bb_drop"),
            ("hand_polar", "rear_axle_seat_horizontal", "bb_height"),
            ("handlebar_distances", "rear_wheel_gap", "pedal_axle_height"),
        ] {
            let c = &mut doc["frame"]["constraints"];
            c["mode"] = json!(front);
            c["rear_mode"] = json!(rear);
            c["bb_mode"] = json!(bb);
            let moved = move_by(&doc, "rear", [1., -1.], &resources).unwrap();
            let rebuilt = super::super::preview(&moved["document"], "side", &resources).unwrap();
            assert_eq!(moved["ground_points"], rebuilt["ground_points"]);
            let contact = |side: &str| {
                let wheel = &doc["wheels"][side];
                moved["ground_points"][format!("{side}_axle")][2]
                    .as_f64()
                    .unwrap()
                    - wheel["tire_bsd_mm"].as_f64().unwrap() / 2.
                    - wheel["tire_height_mm"].as_f64().unwrap()
            };
            assert!((contact("front") - contact("rear")).abs() < 1e-8);
        }
    }
    #[test]
    fn primary_nodes_obey_drivers_and_keep_document_valid() {
        let r = resources();
        let doc = bikecraft_core::documents::load_document(&json!({})).unwrap();
        for id in ["head", "head_bottom", "seat_top", "bb", "rear"] {
            let next = move_by(&doc, id, [2., -1.], &r).unwrap();
            assert_ne!(next["document"]["geometry"], doc["geometry"], "{id}");
            assert_eq!(next["document"]["constraints"], doc["constraints"]);
            assert!(next["handle_values"]
                .as_object()
                .is_some_and(|m| !m.is_empty()));
        }
        let mut locked = doc.clone();
        locked["constraints"]["locked_fields"] = json!(["reach"]);
        let next = move_by(&locked, "head", [2., -1.], &r).unwrap();
        let initial = super::super::preview(&locked, "side", &r).unwrap();
        assert!(
            (next["ground_controls"]["reach"].as_f64().unwrap()
                - initial["ground_controls"]["reach"].as_f64().unwrap())
            .abs()
                < 1e-5
        );
        assert!(move_by(&locked, "head", [2., 0.], &r)
            .unwrap_err()
            .message
            .contains("reach"));
        assert!(move_by(&doc, "head_bottom", [0., -1000.], &r).is_err());
        locked["constraints"]["mode"] = json!("effective_top_tube_stack");
        let coupled = move_by(&locked, "head", [2., -3.], &r).unwrap();
        assert!(
            (coupled["ground_controls"]["reach"].as_f64().unwrap()
                - initial["ground_controls"]["reach"].as_f64().unwrap())
            .abs()
                < 1e-5
        );
        assert!(
            (coupled["ground_controls"]["stack"].as_f64().unwrap()
                - initial["ground_controls"]["stack"].as_f64().unwrap()
                - 3.)
                .abs()
                < 1e-5
        );
        locked["constraints"]["frame_locked"] = json!(true);
        assert!(move_by(&locked, "bb", [1., 0.], &r).is_err());
    }

    #[test]
    fn paired_stay_attachment_drag_equals_typing() {
        let r = resources();
        let doc = linked_stay_doc(&r);
        for role in ["chain_drive", "chain_left", "seat_drive", "seat_left"] {
            for end in ["start", "end"] {
                check_side_drag(
                    &doc,
                    role,
                    end,
                    [2., -3.],
                    true,
                    json!({}),
                    true,
                    &r,
                    &format!("stay:{role}:{end}"),
                );
            }
        }
    }

    #[test]
    fn independent_stay_drag_moves_one_side() {
        let r = resources();
        let mut doc = linked_stay_doc(&r);
        for member in ["chainstay_drive", "seatstay_drive"] {
            doc = type_stay(&doc, member, json!({"set_per_side":true}), &r).unwrap()["document"]
                .clone();
        }
        for role in ["chain_drive", "seat_drive"] {
            for end in ["start", "end"] {
                check_side_drag(
                    &doc,
                    role,
                    end,
                    [2., -3.],
                    false,
                    json!({}),
                    true,
                    &r,
                    &format!("stay:{role}:{end}"),
                );
            }
        }
    }

    #[test]
    fn paired_stay_host_drag_mirrors() {
        let r = resources();
        let doc = longtail_doc();
        let solved = solve_drawing(&doc, &r).unwrap();
        let (bb, top) = (
            p(&solved.geometry["points"]["bb"]),
            p(&solved.geometry["points"]["seat_top"]),
        );
        let seat_len = (top[0] - bb[0]).hypot(top[1] - bb[1]).hypot(top[2] - bb[2]);
        let pt = side_pose(&doc, &r).place([
            bb[0] + 0.8 * (top[0] - bb[0]),
            bb[1] + 0.8 * (top[1] - bb[1]),
            bb[2] + 0.8 * (top[2] - bb[2]),
        ]);
        check_host_drag(
            &doc,
            "seat_drive",
            "side",
            [pt[0], -pt[2]],
            0.8,
            seat_len,
            false,
            &r,
            "seat host drag",
        );
        let bb_w = solved.spec.bb_width;
        let target = asked(&doc, "stay:chain_drive:start", "top", [0., -4.], &r);
        check_host_drag(
            &doc,
            "chain_drive",
            "top",
            target,
            0.15 + 4. / bb_w,
            bb_w,
            true,
            &r,
            "chain host drag",
        );
    }

    #[test]
    fn lopsided_saved_stays_load_unchanged() {
        let r = resources();
        let mut doc = linked_stay_doc(&r);
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["end_offset_mm"] =
            json!([18., 0., 3.]);
        let canonical = canonical(&doc);
        let opened = super::super::preview(&doc, "side", &r).unwrap();
        assert_eq!(opened["document"], canonical);
        assert_eq!(
            canonical["geometry"]["rear_triangle"],
            doc["geometry"]["rear_triangle"]
        );
        assert_eq!(opened["stay_sides"]["chain"]["per_side"], json!(true));
        assert_eq!(opened["stay_sides"]["chain"]["mirrored"], json!(false));
        assert_eq!(opened["stay_sides"]["seat"]["per_side"], json!(false));
        check_side_drag(
            &doc,
            "chain_drive",
            "end",
            [2., -3.],
            false,
            json!({}),
            true,
            &r,
            "lopsided drag",
        );
    }

    /// Linked chain pair inside 40 mm hoods centered at (35, 0) ± (14.14210, 14.14210).
    fn hooded_stay_doc(r: &Resources) -> Value {
        let mut doc = linked_stay_doc(r);
        for role in ["chain_drive", "chain_left"] {
            doc["geometry"]["rear_triangle"]["stays"][role]["end_offset_mm"] = json!([35., 0., 0.]);
        }
        doc["geometry"]["rear_triangle"]["dropouts"]["hoods"] = json!({
            "drive": {"diameter_mm":40., "center_x_mm":20.85790, "center_z_mm":-14.14210, "inward_limit_mm":-5., "outward_limit_mm":5.},
            "left": {"diameter_mm":40., "center_x_mm":49.14210, "center_z_mm":14.14210, "inward_limit_mm":-5., "outward_limit_mm":5.}
        });
        doc
    }

    #[test]
    fn paired_stay_diagonal_drag_through_tight_hoods() {
        let r = resources();
        let doc = hooded_stay_doc(&r);
        let moved = side_pose(&doc, &r).place([0.03, 0., -0.03]);
        check_side_drag(
            &doc,
            "chain_drive",
            "end",
            [moved[0], -moved[2]],
            true,
            json!({}),
            true,
            &r,
            "diagonal drag",
        );
    }

    #[test]
    fn stay_drag_link_comes_from_the_document() {
        let r = resources();
        let doc = linked_stay_doc(&r);
        let mut ind = doc.clone();
        ind["geometry"]["rear_triangle"]["stays"]["chain_left"]["diameter_mm"] = json!(21.);
        check_side_drag(
            &ind,
            "chain_drive",
            "end",
            [2., -3.],
            false,
            json!({"link_stays":true}),
            false,
            &r,
            "ind drag",
        );
        check_side_drag(
            &doc,
            "chain_drive",
            "end",
            [2., -3.],
            true,
            json!({"link_stays":false}),
            false,
            &r,
            "linked drag",
        );
        // set_start_host ignores link_stays the same way drags do.
        let longtail = longtail_doc();
        let mut ind_host = longtail.clone();
        ind_host["geometry"]["rear_triangle"]["stays"]["seat_left"]["start_host"] =
            json!({"tube":"head_tube","fraction":0.5});
        ind_host["geometry"]["rear_triangle"]["stays"]["seat_left"]["diameter_mm"] = json!(21.);
        let peer_before = stays(&ind_host)["seat_left"].clone();
        let typed = type_stay(
            &ind_host,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.8},"link_stays":true}),
            &r,
        )
        .unwrap();
        assert_eq!(
            stays(&typed["document"])["seat_drive"]["start_host"]["fraction"],
            json!(0.8)
        );
        assert_eq!(stays(&typed["document"])["seat_left"], peer_before);
        let typed = type_stay(
            &longtail,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.8},"link_stays":false}),
            &r,
        )
        .unwrap();
        assert_eq!(
            stays(&typed["document"])["seat_drive"]["start_host"]["fraction"],
            json!(0.8)
        );
        assert_eq!(
            stays(&typed["document"])["seat_left"]["start_host"]["fraction"],
            json!(0.8)
        );
    }

    #[test]
    fn set_start_host_refuses_invalid_targets() {
        let (r, longtail, doc) = (resources(), longtail_doc(), linked_stay_doc(&resources()));
        let mut joint_held = longtail.clone();
        joint_held["geometry"]["seat_stay_drop"] = json!(20.);
        for role in ["seat_drive", "seat_left"] {
            joint_held["geometry"]["rear_triangle"]["stays"][role]["start_at_seat_stay_joint"] =
                json!(true);
        }
        assert!(type_stay(
            &joint_held,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.8}}),
            &r
        )
        .unwrap_err()
        .message
        .contains("seat stay joint"));
        for edit in [
            json!({"set_start_host":{"fraction":0.5}}),
            json!({"set_attachment":{"end_offset_mm":[20.,0.,0.]}}),
        ] {
            assert!(type_stay(&doc, "seat_tube", edit, &r)
                .unwrap_err()
                .message
                .contains("apply to stays"));
        }
        for edit in [
            json!({"set_start_host":{"tube":"seat_tube","fraction":0.8}}),
            json!({"set_start_host":{"tube":42,"fraction":0.8}}),
        ] {
            assert!(type_stay(&longtail, "seatstay_drive", edit, &r)
                .unwrap_err()
                .message
                .contains("host tube"));
        }
        assert!(type_stay(
            &doc,
            "chainstay_drive",
            json!({"set_start_host":{"fraction":0.5}}),
            &r
        )
        .unwrap_err()
        .message
        .contains("no host tube"));
        let mut crossed = longtail.clone();
        for role in ["seat_drive", "seat_left"] {
            crossed["geometry"]["rear_triangle"]["stays"][role]["start_host"] =
                json!({"tube":"longtail-cross-front","fraction":0.6});
        }
        assert_refuses_off_centre_host(&crossed, "cross", &r);
        let mut independent = crossed;
        independent["geometry"]["rear_triangle"]["seat_stays_per_side"] = json!(true);
        let out = type_stay(
            &independent,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.7}}),
            &r,
        )
        .unwrap();
        let mut rear = open_rear(&independent);
        rear["stays"]["seat_drive"]["start_host"]["fraction"] = json!(0.7);
        assert_eq!(
            out["document"],
            expected_document(&independent, &[("rear_triangle", rear)])
        );
        for fraction in [1.5, -0.1] {
            assert!(type_stay(
                &longtail,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":fraction}}),
                &r
            )
            .is_err());
        }
    }

    fn assert_refuses_off_centre_host(fixture: &Value, label: &str, r: &Resources) {
        let typed = type_stay(
            fixture,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.6}}),
            r,
        );
        let dragged = drag_in(
            fixture,
            "stay:seat_drive:start",
            "side",
            [2., 0.],
            json!({}),
            r,
        );
        for (how, res) in [("typed", typed), ("drag", dragged)] {
            let err = res.expect_err(&format!("{label} host {how} accepted"));
            assert!(
                err.message.contains("centre plane"),
                "{label} {how}: {err:?}"
            );
        }
    }

    #[test]
    fn set_start_host_refuses_oblique_host() {
        let (r, mut oblique) = (resources(), longtail_doc());
        oblique["geometry"]["topology"]["extra_tubes"].as_array_mut().unwrap().push(json!({
            "id":"oblique-host", "start":{"tube":"joint:longtail-front-left","fraction":0.0},
            "end":{"tube":"joint:longtail-back-drive","fraction":0.0}, "diameter_mm":25.0, "wall_mm":1.0
        }));
        for role in ["seat_drive", "seat_left"] {
            oblique["geometry"]["rear_triangle"]["stays"][role]["start_host"] =
                json!({"tube":"oblique-host","fraction":0.5});
        }
        assert_refuses_off_centre_host(&oblique, "oblique", &r);
    }

    #[test]
    fn set_start_host_refuses_side_rail_host() {
        let (r, mut rail) = (resources(), longtail_doc());
        for role in ["seat_drive", "seat_left"] {
            rail["geometry"]["rear_triangle"]["stays"][role]["start_host"] =
                json!({"tube":"longtail-rail-left","fraction":0.5});
        }
        assert_refuses_off_centre_host(&rail, "side rail", &r);
    }

    fn mounted_slider_doc(r: &Resources) -> (Value, f64) {
        let mut frame_doc = bikecraft_core::projects::new("gravel", None, r).unwrap();
        let spec = bikecraft_core::models::frame_spec(&frame_doc["geometry"]).unwrap();
        let mut rear = json!(bikecraft_core::rear_triangle::defaults(&spec).unwrap());
        rear["bridges"] = json!({"seat_bridge": {"axle_to_center_xz_mm":290.,"drive_offset_mm":5.,"diameter_mm":14.,"wall_mm":1.}});
        frame_doc["geometry"]["rear_triangle"] = rear;
        let mut slider = bikecraft_core::assembly::promote_document(&frame_doc).unwrap();
        let shard = bikecraft_core::parts::slider_catalog();
        let row = shard["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "alternator-fm-142-ss")
            .unwrap();
        let sources = shard["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (s["id"].as_str().unwrap(), s))
            .collect();
        let snapshot = bikecraft_core::parts::reference_snapshots(row, &sources).remove(0);
        slider["wheels"]["rear"]["axle_diameter_mm"] =
            snapshot["parameters"]["axle_diameter_mm"].clone();
        let applied = bikecraft_core::execute(
            &json!({"contract_version":1,"operation":"component.catalog_apply","payload":{"document":slider,"slot":"rear_dropout","snapshot":snapshot}}),
            r,
        );
        assert_eq!(applied["ok"], true, "{applied}");
        slider = applied["result"]["document"].clone();
        let max_slide = slider["frame"]["geometry"]["rear_triangle"]["dropouts"]["slider_max_mm"]
            .as_f64()
            .unwrap();
        let mut slid_rear = slider["frame"]["geometry"]["rear_triangle"].clone();
        slid_rear["dropouts"]["slider_position_mm"] = json!(max_slide);
        (
            assembly::apply_geometry(&slider, &json!({"changes":{"rear_triangle":slid_rear}}), r)
                .unwrap(),
            max_slide,
        )
    }

    #[test]
    fn stay_drag_edge_cases() {
        let (r, doc, node) = (
            resources(),
            linked_stay_doc(&resources()),
            "stay:chain_drive:end",
        );
        let start = p(&stays(&doc)["chain_drive"]["end_offset_mm"]);
        // Plan-view drag: exact independent target [start + 2, start - 3, start].
        let plan_expected = [start[0] + 2., start[1] - 3., start[2]];
        let mut plan_rear = open_rear(&doc);
        plan_rear["stays"]["chain_drive"]["end_offset_mm"] = json!(plan_expected);
        plan_rear["stays"]["chain_left"]["end_offset_mm"] = mirror_offset(&json!(plan_expected));
        let plan_target = node_xy(
            &expected_document(&doc, &[("rear_triangle", plan_rear)]),
            node,
            "top",
            &r,
        );
        check_stay_offset(
            &doc,
            "chain_drive",
            "end",
            "top",
            plan_target,
            plan_expected,
            2,
            true,
            json!({}),
            true,
            &r,
            "plan drag",
        );
        // Snapped drag: exact rounded offset derived from starting pose.
        let snap_free = expected_side_offset(&doc, start, [2.4, -3.4], &r);
        let snap_expected = [snap_free[0].round(), start[1], snap_free[2].round()];
        let snapped = check_stay_offset(
            &doc,
            "chain_drive",
            "end",
            "side",
            asked(&doc, node, "side", [2.4, -3.4], &r),
            snap_expected,
            1,
            true,
            json!({"snap":true}),
            false,
            &r,
            "snapped drag",
        );
        assert_eq!(
            stays(&snapped["document"])["chain_drive"]["end_offset_mm"],
            json!(snap_expected)
        );
        // Locked frame refusal.
        let mut locked = doc.clone();
        locked["constraints"]["frame_locked"] = json!(true);
        assert!(drag_in(&locked, node, "side", [2., -3.], json!({}), &r)
            .unwrap_err()
            .message
            .contains("Locked"));
        // Asymmetric hood refusal names the opposite stay; one-sided succeeds.
        let hooded = hooded_stay_doc(&r);
        assert!(drag_in(&hooded, node, "side", [0., 0.2], json!({}), &r)
            .unwrap_err()
            .message
            .starts_with("chain_left: "));
        let mut independent = hooded;
        independent["geometry"]["rear_triangle"]["chain_stays_per_side"] = json!(true);
        check_side_drag(
            &independent,
            "chain_drive",
            "end",
            [0., 0.2],
            false,
            json!({}),
            false,
            &r,
            "one-sided hood move",
        );
        // Bound slider dropout at travel max with nonzero drive bridge offset.
        let (slider, max_slide) = mounted_slider_doc(&r);
        let dragged = check_side_drag(
            &slider,
            "chain_drive",
            "end",
            [2., -3.],
            true,
            json!({}),
            false,
            &r,
            "bound slider drag",
        );
        let opened = open_rear(&slider);
        assert_eq!(
            dragged["document"]["component_presets"]["rear_dropout"],
            slider["component_presets"]["rear_dropout"]
        );
        assert_eq!(
            dragged["document"]["frame"]["geometry"]["rear_triangle"]["dropouts"],
            opened["dropouts"]
        );
        assert_eq!(
            dragged["document"]["frame"]["geometry"]["rear_triangle"]["bridges"],
            opened["bridges"]
        );
        assert_eq!(opened["dropouts"]["slider_position_mm"], json!(max_slide));
        assert_eq!(
            opened["bridges"]["seat_bridge"]["drive_offset_mm"],
            json!(5.)
        );
    }

    #[test]
    fn cross_family_plan_stay_drags_use_view_pose() {
        let r = resources();
        let mut doc = linked_stay_doc(&r);
        let base = solve_drawing(&doc, &r).unwrap();
        let seat_end = p(&base.geometry["rear_triangle"]["stays"]["seat_drive"]["end_mm"]);
        let seat_base = p(&base.geometry["points"]["seat_top"]);
        let start_z = seat_base[2] - 50.;
        let chord_z = seat_end[2] - start_z;
        let chord_x = chord_z / 10.;
        let seat_start_x = seat_end[0] - chord_x;
        let off = [seat_start_x - seat_base[0], -base.spec.seat_od / 2., -50.];
        doc["geometry"]["rear_triangle"]["stays"]["seat_drive"]["start_offset_mm"] = json!(off);
        doc["geometry"]["rear_triangle"]["stays"]["seat_left"]["start_offset_mm"] =
            mirror_offset(&json!(off));
        // Both cross-family plan directions: chain start in seat_plan, seat start in top.
        for (role, view, vf) in [
            ("chain_drive", "seat_plan", "seat"),
            ("seat_drive", "top", "chain"),
        ] {
            let start = p(&stays(&doc)[role]["start_offset_mm"]);
            let expected = [start[0] + 20., start[1], start[2]];
            let view_pose =
                super::super::stay_plane::pose(&solve_drawing(&doc, &r).unwrap().geometry, vf);
            let moved = view_pose.place([20., 0., 0.]);
            let node = format!("stay:{role}:start");
            let target = asked(&doc, &node, view, [moved[0], -moved[1]], &r);
            check_stay_offset(
                &doc,
                role,
                "start",
                view,
                target,
                expected,
                2,
                true,
                json!({}),
                true,
                &r,
                &format!("{role} in {view}"),
            );
        }
    }

    #[test]
    fn bent_seat_tube_host_drag_reaches_near_limit() {
        let r = resources();
        let mut doc = longtail_doc();
        doc["geometry"]["seat_bend_offset"] = json!(35.);
        doc["geometry"]["seat_stay_drop"] = json!(20.);
        let check_case = |d: &Value, target_f: f64, label: &str| {
            let typed = type_stay(
                d,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":target_f}}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{label} oracle: {}", e.message));
            let xy = &typed["drawing_nodes"]["stay:seat_drive:start"]["xy"];
            let target = [xy[0].as_f64().unwrap(), xy[1].as_f64().unwrap()];
            let dragged = run_drag(d, "stay:seat_drive:start", "side", target, json!({}), &r)
                .unwrap_or_else(|e| panic!("{label}: {}", e.message));
            assert_reached(&dragged, target, label);
            let f = stays(&dragged["document"])["seat_drive"]["start_host"]["fraction"]
                .as_f64()
                .unwrap();
            assert!((f - target_f).abs() < 1e-4, "{label}: {f} vs {target_f}");
            let mut rear = open_rear(d);
            rear["stays"]["seat_drive"]["start_host"]["fraction"] = json!(f);
            rear["stays"]["seat_left"]["start_host"]["fraction"] = json!(f);
            assert_eq!(
                dragged["document"],
                expected_document(d, &[("rear_triangle", rear)]),
                "{label}: doc"
            );
        };
        check_case(&doc, 0.95870, "drop 20 near clamp limit");
        // Verify snap scale matches the bent tube's developed length, not its chord.
        let solved_bent = solve_drawing(&doc, &r).unwrap();
        let dev_len = bikecraft_core::geometry::stay_host_length(
            "seat_tube",
            &solved_bent.geometry,
            &solved_bent.spec,
        )
        .unwrap();
        let (bb, top) = (
            p(&solved_bent.geometry["points"]["bb"]),
            p(&solved_bent.geometry["points"]["seat_top"]),
        );
        let chord_len = (top[0] - bb[0]).hypot(top[1] - bb[1]).hypot(top[2] - bb[2]);
        assert!(
            dev_len > chord_len + 1.,
            "expected bent host longer than chord"
        );
        let scaled = run_drag(
            &doc,
            "stay:seat_drive:start",
            "side",
            [
                node_xy(&doc, "stay:seat_drive:start", "side", &r)[0],
                node_xy(&doc, "stay:seat_drive:start", "side", &r)[1] - 5.,
            ],
            json!({}),
            &r,
        )
        .unwrap();
        let got_scale = scaled["handle_scales"]
            ["rear_triangle/stays/seat_drive/start_host/fraction"]
            .as_f64()
            .unwrap();
        assert!(
            (got_scale - dev_len).abs() < 1e-6,
            "snap scale {got_scale} != developed length {dev_len}"
        );
        let mut no_drop = doc.clone();
        no_drop["geometry"]["seat_stay_drop"] = json!(0.);
        check_case(&no_drop, 0.9999, "drop 0 near tube end");
        // Target just past the clamp limit must be refused, document unchanged.
        let pose = side_pose(&doc, &r);
        let past_pt = pose.place(
            bikecraft_core::geometry::stay_host_point(
                "seat_tube",
                0.9595,
                &solved_bent.geometry,
                &solved_bent.spec,
            )
            .unwrap(),
        );
        let err = run_drag(
            &doc,
            "stay:seat_drive:start",
            "side",
            [past_pt[0], -past_pt[2]],
            json!({}),
            &r,
        )
        .unwrap_err();
        assert!(err.message.contains("clamp allowance"), "{err:?}");
    }

    #[test]
    fn all_stay_handles_sweep() {
        let r = resources();
        let load = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
        let mut tilted = linked_stay_doc(&r);
        {
            let base = solve_drawing(&tilted, &r).unwrap();
            let seat_end = p(&base.geometry["rear_triangle"]["stays"]["seat_drive"]["end_mm"]);
            let seat_base = p(&base.geometry["points"]["seat_top"]);
            let chord_z = seat_end[2] - (seat_base[2] - 50.);
            let off = [
                seat_end[0] - chord_z / 10. - seat_base[0],
                -base.spec.seat_od / 2.,
                -50.,
            ];
            tilted["geometry"]["rear_triangle"]["stays"]["seat_drive"]["start_offset_mm"] =
                json!(off);
            tilted["geometry"]["rear_triangle"]["stays"]["seat_left"]["start_offset_mm"] =
                mirror_offset(&json!(off));
        }
        let mut bent = longtail_doc();
        bent["geometry"]["seat_bend_offset"] = json!(35.);
        bent["geometry"]["seat_stay_drop"] = json!(20.);
        let mut override_host = longtail_doc();
        override_host["geometry"]["tube_overrides"] = json!({
            "seat_tube": {
                "stock_length_mm": 600., "trim_start_mm": 0., "roll_deg": 0., "reverse": false,
                "source": "test",
                "stations": [
                    {"s_mm":0.,"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":0.8,"corner_radius_mm":0.},
                    {"s_mm":600.,"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":0.8,"corner_radius_mm":0.}
                ],
                "bends": [{"fraction": 0.4, "offset_mm": 25., "radius_mm": 80.}]
            }
        });
        let (slider, _) = mounted_slider_doc(&r);
        let mut independent = linked_stay_doc(&r);
        independent["geometry"]["rear_triangle"]["chain_stays_per_side"] = json!(true);
        independent["geometry"]["rear_triangle"]["seat_stays_per_side"] = json!(true);
        let docs = [
            ("road_linked", linked_stay_doc(&r)),
            ("road_tilted", tilted),
            ("road_independent", independent),
            ("longtail", longtail_doc()),
            ("longtail_bent", bent),
            ("longtail_override_host", override_host),
            ("slider", slider),
            (
                "mixte_curved",
                load(include_str!(
                    "../../../examples/mixte-curved-host-study.json"
                )),
            ),
            (
                "mixte_hosted",
                load(include_str!(
                    "../../../examples/mixte-hosted-joint-study.json"
                )),
            ),
            (
                "beam_rear",
                load(include_str!(
                    "../../../examples/beam-rear-support-study.json"
                )),
            ),
            (
                "albarda",
                load(include_str!(
                    "../../../examples/albarda-custom-assembly.json"
                )),
            ),
        ];
        let r = &r;
        let start_time = std::time::Instant::now();
        type SweepResult = (
            usize,
            usize,
            Vec<String>,
            Vec<(String, String, String)>,
            usize,
        );
        let results: Vec<SweepResult> = std::thread::scope(|scope| {
            let handles: Vec<_> = docs
                .iter()
                .map(|(name, doc)| {
                    scope.spawn(move || {
                        let (mut checked, mut ok_count) = (0usize, 0usize);
                        let (mut oracle_count, mut lines, mut skips) =
                            (0usize, Vec::new(), Vec::new());
                        for view in ["side", "top", "seat_plan"] {
                            let base = match super::super::preview(doc, view, r) {
                                Ok(b) => b,
                                Err(e) => {
                                    skips.push((
                                        name.to_string(),
                                        view.to_string(),
                                        format!("preview refused: {}", e.message),
                                    ));
                                    continue;
                                }
                            };
                            let vals = values_of(&base);
                            let Some(nodes_obj) = base["drawing_nodes"].as_object() else {
                                skips.push((
                                    name.to_string(),
                                    view.to_string(),
                                    "no drawing nodes".to_string(),
                                ));
                                continue;
                            };
                            let stay_nodes: Vec<String> = nodes_obj
                                .iter()
                                .filter(|(k, v)| {
                                    k.starts_with("stay:") && v.get("motion_node").is_none()
                                })
                                .map(|(k, _)| k.clone())
                                .collect();
                            if stay_nodes.is_empty() {
                                skips.push((
                                    name.to_string(),
                                    view.to_string(),
                                    "no stay handles".to_string(),
                                ));
                                continue;
                            }
                            for node in stay_nodes {
                                let xy = [
                                    nodes_obj[&node]["xy"][0].as_f64().unwrap(),
                                    nodes_obj[&node]["xy"][1].as_f64().unwrap(),
                                ];
                                let drivers = nodes_obj[&node]["drivers"].as_array().unwrap();
                                let is_one = drivers.len() == 1;
                                for delta in [[3., 3.], [-3., -3.]] {
                                    checked += 1;
                                    let target = [xy[0] + delta[0], xy[1] + delta[1]];
                                    let req = json!({"document":doc,"node":node,"view":view,"values":vals,"target":target});
                                    match preview(&req, r) {
                                        Ok(res) => {
                                            ok_count += 1;
                                            let got = [
                                                res["handle_position"][0].as_f64().unwrap(),
                                                res["handle_position"][1].as_f64().unwrap(),
                                            ];
                                            let dist =
                                                (got[0] - target[0]).hypot(got[1] - target[1]);
                                            if !is_one {
                                                assert!(
                                                    dist < 0.02,
                                                    "{name}/{view}/{node}/{delta:?}: radial error {dist:.6} mm"
                                                );
                                            } else if dist >= 0.02 {
                                                // Hosted handle that did not reach the pointer:
                                                // compare against an independent minimum over
                                                // typed stations read back from solved documents
                                                // (never the drag predictor).
                                                let (_, rest) = node.split_once(':').unwrap();
                                                let (role, _) = rest.split_once(':').unwrap();
                                                let family = role.split('_').next().unwrap();
                                                let solved0 = solve_drawing(doc, r).unwrap();
                                                let g0 = &frame(&solved0.doc)["geometry"];
                                                let tube = g0["rear_triangle"]["stays"][role]
                                                    ["start_host"]["tube"]
                                                    .as_str()
                                                    .map(str::to_owned);
                                                let linked = super::super::tube_bend::linked(
                                                    &g0["rear_triangle"],
                                                    family,
                                                    &Value::Null,
                                                );
                                                let lo = if tube.as_deref() == Some("seat_tube")
                                                    && solved0.spec.seat_stay_drop > 0.
                                                {
                                                    let len =
                                                        bikecraft_core::geometry::stay_host_length(
                                                            "seat_tube",
                                                            &solved0.geometry,
                                                            &solved0.spec,
                                                        )
                                                        .unwrap();
                                                    (solved0.spec.seat_stay_drop / len + 1e-9)
                                                        .min(1.)
                                                } else {
                                                    0.
                                                };
                                                let c0 = frame(&solved0.doc)["constraints"].clone();
                                                let rear0 = g0["rear_triangle"].clone();
                                                let read_station = |f: f64| -> Option<f64> {
                                                    let mut rear = rear0.clone();
                                                    rear["stays"][role]["start_host"]["fraction"] =
                                                        json!(f);
                                                    if linked {
                                                        let other = peer_role(role);
                                                        let peer_f =
                                                            if tube.as_deref() == Some("bb_shell") {
                                                                1. - f
                                                            } else {
                                                                f
                                                            };
                                                        rear["stays"][&other]["start_host"]
                                                            ["fraction"] = json!(peer_f);
                                                    }
                                                    let payload = json!({
                                                        "changes": {"rear_triangle": rear},
                                                        "mode": c0["mode"],
                                                        "values": vals
                                                    });
                                                    let updated = assembly::apply_geometry(
                                                        &solved0.doc,
                                                        &payload,
                                                        r,
                                                    )
                                                    .ok()?;
                                                    let s2 = solve_drawing(&updated, r).ok()?;
                                                    let pos = nodes(
                                                        &s2.doc,
                                                        &s2.spec,
                                                        &s2.geometry,
                                                        view,
                                                    )
                                                    .ok()?;
                                                    let xy = pos[format!("stay:{role}:start")]["xy"]
                                                        .as_array()?;
                                                    Some(
                                                        (xy[0].as_f64()? - target[0])
                                                            .hypot(xy[1].as_f64()? - target[1]),
                                                    )
                                                };
                                                let n = 12;
                                                let mut best = (f64::INFINITY, lo);
                                                for i in 0..=n {
                                                    let f = lo + (1. - lo) * i as f64 / n as f64;
                                                    if let Some(d) = read_station(f) {
                                                        if d < best.0 {
                                                            best = (d, f);
                                                        }
                                                    }
                                                }
                                                let (mut bd, mut bf) = best;
                                                for k in 1..=6 {
                                                    for s in [-1f64, 1.] {
                                                        let f = bf
                                                            + s * k as f64 * (1. - lo) / n as f64
                                                                * 0.25;
                                                        if !(lo..=1.).contains(&f) {
                                                            continue;
                                                        }
                                                        if let Some(d) = read_station(f) {
                                                            if d < bd {
                                                                bd = d;
                                                                bf = f;
                                                            }
                                                        }
                                                    }
                                                }
                                                oracle_count += 1;
                                                assert!(
                                                    dist <= bd + 0.1,
                                                    "{name}/{view}/{node}/{delta:?}: drag stopped {dist:.4} mm from the pointer but typed stations reach {bd:.4} mm at fraction {bf:.5}"
                                                );
                                            }
                                            lines.push(String::new());
                                        }
                                        Err(e) => {
                                            let is_end = node.ends_with(":end");
                                            let allowed = (is_end
                                                && view != "side"
                                                && (e.message.contains(
                                                    "Stay endpoint must lie within the dropout thickness",
                                                ) || e.message.contains(
                                                    "Declared dropout endpoint requires a fixed plate",
                                                )))
                                                || (is_end
                                                    && view == "seat_plan"
                                                    && e.message.contains(
                                                        "Stay endpoint must lie on the dropout plate",
                                                    ))
                                                || (view == "seat_plan"
                                                    && node.starts_with("stay:seat_")
                                                    && node.ends_with(":start")
                                                    && delta == [-3., -3.]
                                                    && e.message
                                                        == "Stay drag did not converge to the requested position");
                                            assert!(
                                                allowed,
                                                "unexpected refusal {name}/{view}/{node}/{delta:?}: {}",
                                                e.message
                                            );
                                            lines.push(e.message);
                                        }
                                    }
                                }
                            }
                        }
                        (checked, ok_count, lines, skips, oracle_count)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let (mut checked, mut ok_count, mut err_count, mut oracle_total) =
            (0usize, 0usize, 0usize, 0usize);
        let mut all_skips: Vec<(String, String, String)> = Vec::new();
        for (c, o, lines, skips, oracle) in results {
            checked += c;
            ok_count += o;
            err_count += lines.iter().filter(|l| !l.is_empty()).count();
            all_skips.extend(skips);
            oracle_total += oracle;
        }
        // Every skipped fixture/view, with its reason: this list fails if it
        // changes (R4-S2).
        const BEAM_REAR: &str = "preview refused: unknown field `study_document_version`, expected one of `name`, `reach`, `stack`, `head_angle`, `head_length`, `seat_angle`, `seat_length`, `chainstay`, `bb_drop`, `rear_old`, `bb_width`, `bb_od`, `bb_bore`, `bb_standard`, `chainstay_layout`, `head_od`, `head_upper_od`, `head_id`, `seat_od`, `seat_wall`, `seat_bend_height`, `seat_bend_offset`, `seat_joint_inset`, `seat_stay_drop`, `top_joint_inset`, `down_joint_inset`, `fork_length`, `fork_offset`, `lower_headset_stack`, `front_bsd`, `front_tire_height`, `rear_bsd`, `rear_tire_height`, `rear_tire_width`, `top_tube`, `down_tube`, `tube_overrides`, `seat_sleeve`, `seat_sleeve_lower`, `seat_slot`, `gussets`, `rear_triangle`, `topology`, `longtail`, `front_cargo`, `tandem_variant`, `joining`, `member_materials`, `parts_used`, `source_id`";
        let mut expected_skips: Vec<(String, String, String)> = [
            ("albarda", "side", "no stay handles"),
            ("albarda", "seat_plan", "no stay handles"),
            ("albarda", "top", "no stay handles"),
            ("beam_rear", "side", BEAM_REAR),
            ("beam_rear", "seat_plan", BEAM_REAR),
            ("beam_rear", "top", BEAM_REAR),
        ]
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
        all_skips.sort();
        expected_skips.sort();
        assert_eq!(
            all_skips, expected_skips,
            "skipped fixture/view list changed"
        );
        eprintln!(
            "all_stay_handles_sweep: {checked} drags ({ok_count} ok, {err_count} refused, {oracle_total} hosted oracle checks) in {:.2}s",
            start_time.elapsed().as_secs_f64()
        );
        assert_eq!(checked, 416);
    }

    // ===== Fix round 4 witnesses (R4-M1) =====
    fn r4_override(stock: f64, bends: Value) -> Value {
        json!({ "seat_tube": {
            "stock_length_mm": stock, "trim_start_mm": 0., "roll_deg": 0., "reverse": false,
            "source": "probe",
            "stations": [
                {"s_mm":0., "kind":"round", "width_mm":28.6, "height_mm":28.6, "wall_mm":0.8, "corner_radius_mm":0.},
                {"s_mm":stock, "kind":"round", "width_mm":28.6, "height_mm":28.6, "wall_mm":0.8, "corner_radius_mm":0.}
            ],
            "bends": bends
        }})
    }

    fn r4_xy(doc: &Value, node: &str, view: &str, r: &Resources) -> Option<[f64; 2]> {
        let b = super::super::preview(doc, view, r).ok()?;
        let xy = b["drawing_nodes"].get(node)?.get("xy")?.as_array()?;
        if xy.len() != 2 {
            return None;
        }
        Some([xy[0].as_f64()?, xy[1].as_f64()?])
    }

    /// Fixture for the fix-round-4 witnesses: a longtail whose seat stays are
    /// hosted on a bent seat tube declared through tube_overrides.
    fn r4_bent_doc(bends: Value) -> Value {
        let mut doc = longtail_doc();
        doc["geometry"]["seat_stay_drop"] = json!(0.);
        doc["geometry"]["tube_overrides"] = r4_override(800., bends);
        doc
    }

    /// Independent nearest-point search on the seat_tube host: type stations
    /// along the host and read the handle back from each solved document,
    /// then golden-section refine every coarse local minimum. Never uses the
    /// drag predictor. Returns (distance mm, fraction).
    fn r4_independent_min(doc: &Value, view: &str, target: [f64; 2], r: &Resources) -> (f64, f64) {
        let read = |f: f64| -> Option<f64> {
            type_stay(
                doc,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":f}}),
                r,
            )
            .ok()
            .and_then(|t| r4_xy(&t["document"], "stay:seat_drive:start", view, r))
            .map(|xy| (xy[0] - target[0]).hypot(xy[1] - target[1]))
        };
        let n = 40;
        let mut dist = Vec::with_capacity(n + 1);
        for i in 0..=n {
            dist.push(read(i as f64 / n as f64).unwrap_or(f64::INFINITY));
        }
        let gr = (5f64.sqrt() - 1.) / 2.;
        let mut best = (f64::INFINITY, 0f64);
        for i in 0..=n {
            let left = if i == 0 { f64::INFINITY } else { dist[i - 1] };
            let right = if i == n { f64::INFINITY } else { dist[i + 1] };
            if !dist[i].is_finite() || dist[i] > left || dist[i] > right {
                continue;
            }
            // Golden-section refine the basin bracketed by the coarse neighbours.
            let (mut a, mut b) = (
                (i as f64 - 1.).max(0.) / n as f64,
                (i as f64 + 1.).min(n as f64) / n as f64,
            );
            let (mut c, mut d) = (b - gr * (b - a), a + gr * (b - a));
            let (mut fc, mut fd) = (
                read(c).unwrap_or(f64::INFINITY),
                read(d).unwrap_or(f64::INFINITY),
            );
            for _ in 0..24 {
                if fc < fd {
                    b = d;
                    d = c;
                    fd = fc;
                    c = b - gr * (b - a);
                    fc = read(c).unwrap_or(f64::INFINITY);
                } else {
                    a = c;
                    c = d;
                    fc = fd;
                    d = a + gr * (b - a);
                    fd = read(d).unwrap_or(f64::INFINITY);
                }
            }
            let (bd, bf) = if fc < fd { (fc, c) } else { (fd, d) };
            if bd < best.0 {
                best = (bd, bf);
            }
        }
        best
    }

    /// R4-M1 witness A, side view: a 200 mm bend offset at the 5% station.
    /// The target is the handle position read back from the typed station
    /// 0.48728818. On the old solver the drag stopped on the incoming leg at
    /// fraction 0.23280146, 143.57 mm from the pointer; the nearest host
    /// point is the typed target station itself.
    #[test]
    fn bent_host_drag_takes_nearest_point_side() {
        let r = resources();
        // Time of one drag on the bent host (release, native), printed first
        // for the before/after comparison of fix round 4.
        let doc = r4_bent_doc(json!([{"fraction":0.05,"offset_mm":200.,"radius_mm":25.}]));
        let doc_start = type_stay(
            &doc,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.21578625}}),
            &r,
        )
        .unwrap()["document"]
            .clone();
        let typed_target = type_stay(
            &doc,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.48728818}}),
            &r,
        )
        .unwrap();
        let target_xy = node_xy(
            &typed_target["document"],
            "stay:seat_drive:start",
            "side",
            &r,
        );
        let base = super::super::preview(&doc_start, "side", &r).unwrap();
        let req = json!({
            "document": doc_start, "node": "stay:seat_drive:start", "view": "side",
            "values": values_of(&base), "target": target_xy
        });
        let t0 = std::time::Instant::now();
        let reps = 20;
        for _ in 0..reps {
            let _ = preview(&req, &r).unwrap();
        }
        eprintln!(
            "bent host drag timing: {:.3} ms/drag",
            t0.elapsed().as_secs_f64() * 1000.0 / reps as f64
        );
        for free in [false, true] {
            let mut doc = r4_bent_doc(json!([{"fraction":0.05,"offset_mm":200.,"radius_mm":25.}]));
            if free {
                doc["geometry"]["rear_triangle"]["seat_stays_per_side"] = json!(true);
            }
            let what = format!("witness A side free={free}");
            let solved = solve_drawing(&doc, &r).unwrap();
            let dev = bikecraft_core::geometry::stay_host_length(
                "seat_tube",
                &solved.geometry,
                &solved.spec,
            )
            .unwrap();
            let doc_start = type_stay(
                &doc,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":0.21578625}}),
                &r,
            )
            .unwrap()["document"]
                .clone();
            let typed_target = type_stay(
                &doc,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":0.48728818}}),
                &r,
            )
            .unwrap();
            let target_xy = node_xy(
                &typed_target["document"],
                "stay:seat_drive:start",
                "side",
                &r,
            );
            let dragged = run_drag(
                &doc_start,
                "stay:seat_drive:start",
                "side",
                target_xy,
                json!({}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{what}: {}", e.message));
            assert_reached(&dragged, target_xy, &what);
            let f = stays(&dragged["document"])["seat_drive"]["start_host"]["fraction"]
                .as_f64()
                .unwrap();
            assert!(
                (f - 0.48728818).abs() * dev < 0.05,
                "{what}: fraction {f:.8} vs typed target 0.48728818 (developed length {dev:.4} mm)"
            );
            let typed = type_stay(
                &doc_start,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":f}}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{what} typed: {}", e.message));
            assert_eq!(typed["document"], dragged["document"], "{what}: typed");
            let peer = stays(&dragged["document"])["seat_left"]["start_host"]["fraction"].clone();
            if free {
                assert_eq!(
                    peer,
                    stays(&doc_start)["seat_left"]["start_host"]["fraction"],
                    "{what}: peer moved"
                );
            } else {
                assert_eq!(peer, json!(f), "{what}: mirror");
            }
        }
    }

    /// R4-M1 witness B, side view: a midpoint bend (75 mm offset, 20 mm
    /// radius). The start is 9 mm before the virtual corner; the pointer is
    /// 7 mm back along the incoming tangent and 24 mm toward the bend normal
    /// (a 24.08 mm drag). The old solver stayed on the incoming leg at
    /// 24.00 mm error; the outgoing leg offers 23.72 mm.
    #[test]
    fn bent_host_drag_offset_pointer_takes_nearer_leg() {
        let r = resources();
        for free in [false, true] {
            let mut doc = r4_bent_doc(json!([{"fraction":0.5,"offset_mm":75.,"radius_mm":20.}]));
            if free {
                doc["geometry"]["rear_triangle"]["seat_stays_per_side"] = json!(true);
            }
            let what = format!("witness B side free={free}");
            let solved = solve_drawing(&doc, &r).unwrap();
            let dev = bikecraft_core::geometry::stay_host_length(
                "seat_tube",
                &solved.geometry,
                &solved.spec,
            )
            .unwrap();
            let bb = p(&solved.geometry["points"]["bb"]);
            let top = p(&solved.geometry["points"]["seat_top"]);
            let d3 = [top[0] - bb[0], top[1] - bb[1], top[2] - bb[2]];
            let dl = d3[0].hypot(d3[1]).hypot(d3[2]).max(1e-9);
            let dir = [d3[0] / dl, d3[1] / dl, d3[2] / dl];
            let t3 = [dir[2], 0., -dir[0]];
            let tn = t3[0].hypot(t3[1]).hypot(t3[2]).max(1e-9);
            let tr = [t3[0] / tn, t3[1] / tn, t3[2] / tn];
            let corner = [
                bb[0] + d3[0] * 0.5 + tr[0] * 75.,
                bb[1] + d3[1] * 0.5 + tr[1] * 75.,
                bb[2] + d3[2] * 0.5 + tr[2] * 75.,
            ];
            let ic = [corner[0] - bb[0], corner[1] - bb[1], corner[2] - bb[2]];
            let il = ic[0].hypot(ic[1]).hypot(ic[2]).max(1e-9);
            let incoming = [ic[0] / il, ic[1] / il, ic[2] / il];
            let n3 = [incoming[2], 0., -incoming[0]];
            let nn = n3[0].hypot(n3[1]).hypot(n3[2]).max(1e-9);
            let nrm = [n3[0] / nn, n3[1] / nn, n3[2] / nn];
            let f_start = (il - 9.) / dev;
            let target3 = [
                corner[0] - incoming[0] * 7. - nrm[0] * 24.,
                corner[1] - incoming[1] * 7. - nrm[1] * 24.,
                corner[2] - incoming[2] * 7. - nrm[2] * 24.,
            ];
            let pose = side_pose(&doc, &r);
            let pt = pose.place(target3);
            let target_xy = [pt[0], -pt[2]];
            let doc_start = type_stay(
                &doc,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":f_start}}),
                &r,
            )
            .unwrap()["document"]
                .clone();
            let dragged = run_drag(
                &doc_start,
                "stay:seat_drive:start",
                "side",
                target_xy,
                json!({}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{what}: {}", e.message));
            let got = [
                dragged["handle_position"][0].as_f64().unwrap(),
                dragged["handle_position"][1].as_f64().unwrap(),
            ];
            let dist = (got[0] - target_xy[0]).hypot(got[1] - target_xy[1]);
            let (min_d, min_f) = r4_independent_min(&doc, "side", target_xy, &r);
            assert!(
                dist <= min_d + 0.05,
                "{what}: drag stopped {dist:.4} mm from the pointer but typed stations reach {min_d:.4} mm at fraction {min_f:.5}"
            );
            assert!(
                dist >= min_d - 0.05,
                "{what}: drag reached {dist:.4} mm, better than the independent minimum {min_d:.4} mm"
            );
            let f = stays(&dragged["document"])["seat_drive"]["start_host"]["fraction"]
                .as_f64()
                .unwrap();
            assert!(
                (f - min_f).abs() * dev < 0.5,
                "{what}: fraction {f:.6} vs independent argmin {min_f:.6} (developed length {dev:.4} mm)"
            );
            let typed = type_stay(
                &doc_start,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":f}}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{what} typed: {}", e.message));
            assert_eq!(typed["document"], dragged["document"], "{what}: typed");
            let peer = stays(&dragged["document"])["seat_left"]["start_host"]["fraction"].clone();
            if free {
                assert_eq!(
                    peer,
                    stays(&doc_start)["seat_left"]["start_host"]["fraction"],
                    "{what}: peer moved"
                );
            } else {
                assert_eq!(peer, json!(f), "{what}: mirror");
            }
        }
    }

    /// R4-M1 witness A in a plan view: the seat_plan projection of the bent
    /// host folds into two humps (screen x peaks at 173.41 near fraction
    /// 0.30, valleys at 108.72 near 0.65, then rises to 189.02 at fraction
    /// 1). A pointer at screen x=180 is reachable only on the second hump
    /// (fraction ~0.983); the old solver refused the drag. In the free
    /// (per-side) document the first hump still reaches x=180, so both solvers
    /// succeed there; that case pins the screen contract and typing equality.
    #[test]
    fn bent_host_drag_takes_nearest_point_seat_plan() {
        let r = resources();
        for free in [false, true] {
            let mut doc = r4_bent_doc(json!([{"fraction":0.05,"offset_mm":200.,"radius_mm":25.}]));
            if free {
                doc["geometry"]["rear_triangle"]["seat_stays_per_side"] = json!(true);
            }
            let what = format!("witness A seat_plan free={free}");
            let doc_start = type_stay(
                &doc,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":0.21578625}}),
                &r,
            )
            .unwrap()["document"]
                .clone();
            let target_xy = [180.0, 0.0];
            let dragged = run_drag(
                &doc_start,
                "stay:seat_drive:start",
                "seat_plan",
                target_xy,
                json!({}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{what}: {}", e.message));
            assert_reached(&dragged, target_xy, &what);
            let f = stays(&dragged["document"])["seat_drive"]["start_host"]["fraction"]
                .as_f64()
                .unwrap();
            if !free {
                assert!(
                    f > 0.65,
                    "{what}: fraction {f:.6} is not on the second hump of the folded projection"
                );
            }
            let typed = type_stay(
                &doc_start,
                "seatstay_drive",
                json!({"set_start_host":{"fraction":f}}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{what} typed: {}", e.message));
            assert_eq!(typed["document"], dragged["document"], "{what}: typed");
            let peer = stays(&dragged["document"])["seat_left"]["start_host"]["fraction"].clone();
            if free {
                assert_eq!(
                    peer,
                    stays(&doc_start)["seat_left"]["start_host"]["fraction"],
                    "{what}: peer moved"
                );
            } else {
                assert_eq!(peer, json!(f), "{what}: mirror");
            }
        }
    }
}
