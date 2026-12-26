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
    let chain_linked = super::tube_bend::linked(&g["rear_triangle"], "chain", &Value::Null);
    let seat_linked = super::tube_bend::linked(&g["rear_triangle"], "seat", &Value::Null);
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
    let trial = |q: &[f64], targets: Option<&Value>| -> CoreResult<(Value, [f64; 2], [f64; 3])> {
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
            // A stay attachment drag mirrors onto the other side like the
            // typed edit, while the pair still mirrors (#136/#137). A start
            // station on a host that lies across the frame would put both
            // starts on the same side, so it is refused unless the mirror
            // knows the host (the bottom bracket shell).
            if let Some((side, end)) = id
                .strip_prefix(&format!("stay:{family}_"))
                .and_then(|s| s.split_once(':'))
            {
                let linked = if family == "chain" {
                    chain_linked
                } else {
                    seat_linked
                };
                if linked {
                    let role = format!("{family}_{side}");
                    if end == "start" {
                        if let Some(tube) =
                            g["rear_triangle"]["stays"][&role]["start_host"]["tube"].as_str()
                        {
                            if !super::tube_bend::mirrored_host_station(
                                &base.geometry,
                                &base.spec,
                                tube,
                            ) {
                                return Err(CoreError::geometry(
                                    "This start host lies across the frame; unlink the stays to edit the station",
                                ));
                            }
                        }
                    }
                    super::tube_bend::mirror_stay_onto_other(&mut changes["rear_triangle"], &role)?;
                }
            }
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
        Ok((updated, xy(&pos)?, p(&pos[id]["point"])))
    };
    let mut pos = xy(&all)?;
    let mut updated = base.doc.clone();
    let mut point3 = p(&entry["point"]);
    let mut scales = vec![1.; drivers.len()];
    let iterations = if let Some(offset) = lateral {
        q[1] = offset;
        if q != original {
            (updated, pos, _) = trial(&q, None)?;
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
            // A paired stay attachment can refuse both probe signs at full
            // size while admitting a smaller step; retry smaller before
            // giving up the column. Every trial still runs the full core
            // check, and other nodes keep today's probes.
            let steps: &[f64] = if id.starts_with("stay:") {
                &[h, -h, h * 0.1, -h * 0.1, h * 0.01, -h * 0.01]
            } else {
                &[h, -h]
            };
            for &step in steps {
                let mut probe = q.clone();
                probe[i] += step;
                match trial(&probe, None) {
                    Ok((_, point, next3)) => {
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
        (updated, pos, point3) = trial(&q, None)?;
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
        (updated, pos, _) = trial(&q, Some(&targets))?;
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
    /// The stays of the canonical open of `doc`, so comparisons never depend
    /// on how the fixture was written.
    fn stays(doc: &Value) -> Value {
        bikecraft_core::documents::load_document(doc).unwrap()["geometry"]["rear_triangle"]["stays"]
            .clone()
    }
    /// The rear triangle of the canonical open of `doc`.
    fn open_rear(doc: &Value) -> Value {
        bikecraft_core::documents::load_document(doc).unwrap()["geometry"]["rear_triangle"].clone()
    }
    /// The document a geometry transaction must produce: the canonical open
    /// of `doc` with the hand-written geometry `changes` and the evidence the
    /// transaction writes for each changed field.
    fn expected_document(doc: &Value, changes: &[(&str, Value)]) -> Value {
        let mut expected = bikecraft_core::documents::load_document(doc).unwrap();
        for (field, value) in changes {
            expected["geometry"][field] = value.clone();
            expected["evidence"][field] = json!({"basis":"declared","reference":null,"note":"Updated by geometry transaction."});
        }
        bikecraft_core::documents::load_document(&expected).unwrap()
    }
    /// The handle must reach the asked position within the solver tolerance
    /// (the iteration stops below 0.02 mm).
    fn assert_reached(result: &Value, target: [f64; 2], what: &str) {
        for axis in 0..2 {
            let got = result["handle_position"][axis].as_f64().unwrap();
            assert!(
                (got - target[axis]).abs() < 0.03,
                "{what}: handle at {got}, asked {}",
                target[axis]
            );
        }
    }
    /// The asked screen target of a drag.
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
    /// The screen direction a node actually moves in, measured by a probe
    /// drag (a single-driver node reaches only a ray, so an asked target must
    /// lie along it).
    fn motion_direction(doc: &Value, node: &str, view: &str, resources: &Resources) -> [f64; 2] {
        let from = node_xy(doc, node, view, resources);
        let probe = drag_in(doc, node, view, [1., 1.], json!({}), resources)
            .unwrap_or_else(|e| panic!("probe drag {node}: {}", e.message));
        let d = [
            probe["handle_position"][0].as_f64().unwrap() - from[0],
            probe["handle_position"][1].as_f64().unwrap() - from[1],
        ];
        let norm = d[0].hypot(d[1]);
        assert!(norm > 1e-9, "probe drag did not move {node}");
        [d[0] / norm, d[1] / norm]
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
        // Chain and seat stays, both sides, front (start) and rear (end)
        // attachment, each dragged in the side view.
        for (member, role, other) in [
            ("chainstay_drive", "chain_drive", "chain_left"),
            ("chainstay_left", "chain_left", "chain_drive"),
            ("seatstay_drive", "seat_drive", "seat_left"),
            ("seatstay_left", "seat_left", "seat_drive"),
        ] {
            for end in ["start", "end"] {
                let node = format!("stay:{role}:{end}");
                let key = format!("{end}_offset_mm");
                let delta = [2., -3.];
                let dragged = drag_in(&doc, &node, "side", delta, json!({}), &r)
                    .unwrap_or_else(|e| panic!("{node}: {}", e.message));
                assert_reached(&dragged, asked(&doc, &node, "side", delta, &r), &node);
                let moved = stays(&dragged["document"])[role][&key].clone();
                assert_ne!(moved, stays(&doc)[role][&key], "{node} did not move");
                // The linked pair mirrors: the other side takes the dragged
                // offset with its lateral component reflected.
                let y = moved[1].as_f64().unwrap();
                let mirrored = json!([moved[0].clone(), json!(0. - y), moved[2].clone()]);
                assert_eq!(
                    stays(&dragged["document"])[other][&key],
                    mirrored,
                    "{node} did not mirror onto {other}"
                );
                // The whole document is the open plus exactly these changes.
                let mut rear = open_rear(&doc);
                rear["stays"][role][&key] = moved.clone();
                rear["stays"][other][&key] = mirrored;
                assert_eq!(
                    dragged["document"],
                    expected_document(&doc, &[("rear_triangle", rear)]),
                    "{node} document"
                );
                // Typing the very offsets the drag produced gives the same
                // whole document.
                let mut edit = json!({"set_attachment":{}});
                edit["set_attachment"][&key] = moved.clone();
                let typed = type_stay(&doc, member, edit, &r)
                    .unwrap_or_else(|e| panic!("{node} typed: {}", e.message));
                assert_eq!(typed["document"], dragged["document"], "{node} typed");
            }
        }
    }

    #[test]
    fn independent_stay_drag_moves_one_side() {
        let r = resources();
        let mut doc = linked_stay_doc(&r);
        // Declare both families per side: the pairs are independent now.
        for member in ["chainstay_drive", "seatstay_drive"] {
            doc = type_stay(&doc, member, json!({"set_per_side":true}), &r)
                .unwrap_or_else(|e| panic!("{member}: {}", e.message))["document"]
                .clone();
        }
        for (member, role, other) in [
            ("chainstay_drive", "chain_drive", "chain_left"),
            ("seatstay_drive", "seat_drive", "seat_left"),
        ] {
            for end in ["start", "end"] {
                let node = format!("stay:{role}:{end}");
                let key = format!("{end}_offset_mm");
                let delta = [2., -3.];
                let dragged = drag_in(&doc, &node, "side", delta, json!({}), &r)
                    .unwrap_or_else(|e| panic!("{node}: {}", e.message));
                assert_reached(&dragged, asked(&doc, &node, "side", delta, &r), &node);
                let moved = stays(&dragged["document"])[role][&key].clone();
                assert_ne!(moved, stays(&doc)[role][&key], "{node} did not move");
                // The independent other side stays untouched, as a whole stay.
                assert_eq!(
                    stays(&dragged["document"])[other],
                    stays(&doc)[other],
                    "{node} moved the independent {other}"
                );
                // The whole document is the open plus exactly this change.
                let mut rear = open_rear(&doc);
                rear["stays"][role][&key] = moved.clone();
                assert_eq!(
                    dragged["document"],
                    expected_document(&doc, &[("rear_triangle", rear)]),
                    "{node} document"
                );
                // Typing moves one side only and gives the same document.
                let mut edit = json!({"set_attachment":{}});
                edit["set_attachment"][&key] = moved.clone();
                let typed = type_stay(&doc, member, edit, &r)
                    .unwrap_or_else(|e| panic!("{node} typed: {}", e.message));
                assert_eq!(typed["document"], dragged["document"], "{node} typed");
                assert_eq!(
                    stays(&typed["document"])[other],
                    stays(&doc)[other],
                    "{node}"
                );
            }
        }
    }

    #[test]
    fn paired_stay_host_drag_mirrors() {
        let r = resources();
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/longtail-wizard-project.json"
        ))
        .unwrap();
        // Seat stays hosted on the seat tube: dragging the drive start along
        // the tube in the side view moves the station, and the linked left
        // stay takes the same station (a seat tube host is not reflected).
        let node = "stay:seat_drive:start";
        let dir = motion_direction(&doc, node, "side", &r);
        let delta = [5. * dir[0], 5. * dir[1]];
        let dragged = drag_in(&doc, node, "side", delta, json!({}), &r)
            .unwrap_or_else(|e| panic!("seat host drag: {}", e.message));
        assert_reached(
            &dragged,
            asked(&doc, node, "side", delta, &r),
            "seat host drag",
        );
        let fraction = stays(&dragged["document"])["seat_drive"]["start_host"]["fraction"]
            .as_f64()
            .unwrap();
        assert!(
            (fraction - 0.9).abs() > 1e-6,
            "seat host drag did not move: {fraction}"
        );
        assert_eq!(
            stays(&dragged["document"])["seat_left"]["start_host"]["fraction"],
            json!(fraction),
            "seat host drag did not mirror"
        );
        let mut rear = open_rear(&doc);
        rear["stays"]["seat_drive"]["start_host"]["fraction"] = json!(fraction);
        rear["stays"]["seat_left"]["start_host"]["fraction"] = json!(fraction);
        assert_eq!(
            dragged["document"],
            expected_document(&doc, &[("rear_triangle", rear)]),
            "seat host document"
        );
        let typed = type_stay(
            &doc,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":fraction}}),
            &r,
        )
        .unwrap_or_else(|e| panic!("seat host typed: {}", e.message));
        assert_eq!(typed["document"], dragged["document"], "seat host typed");
        // Chain stays hosted on the BB shell: the plan view drags the station
        // across the shell, and the mirror reflects it (1 - fraction).
        let delta = [0., -4.];
        let dragged = drag_in(&doc, "stay:chain_drive:start", "top", delta, json!({}), &r)
            .unwrap_or_else(|e| panic!("chain host drag: {}", e.message));
        assert_reached(
            &dragged,
            asked(&doc, "stay:chain_drive:start", "top", delta, &r),
            "chain host drag",
        );
        let fraction = stays(&dragged["document"])["chain_drive"]["start_host"]["fraction"]
            .as_f64()
            .unwrap();
        assert!(
            (fraction - 0.15).abs() > 1e-6,
            "chain host drag did not move: {fraction}"
        );
        assert_eq!(
            stays(&dragged["document"])["chain_left"]["start_host"]["fraction"],
            json!(1. - fraction),
            "chain host drag did not mirror"
        );
        let mut rear = open_rear(&doc);
        rear["stays"]["chain_drive"]["start_host"]["fraction"] = json!(fraction);
        rear["stays"]["chain_left"]["start_host"]["fraction"] = json!(1. - fraction);
        assert_eq!(
            dragged["document"],
            expected_document(&doc, &[("rear_triangle", rear)]),
            "chain host document"
        );
        let typed = type_stay(
            &doc,
            "chainstay_drive",
            json!({"set_start_host":{"fraction":fraction}}),
            &r,
        )
        .unwrap_or_else(|e| panic!("chain host typed: {}", e.message));
        assert_eq!(typed["document"], dragged["document"], "chain host typed");
    }

    #[test]
    fn lopsided_saved_stays_load_unchanged() {
        let r = resources();
        // A file saved by an earlier one-sided drag: the chain pair no longer
        // mirrors, so it reads as independent and opening it changes nothing.
        let mut doc = linked_stay_doc(&r);
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["end_offset_mm"] =
            json!([18., 0., 3.]);
        let canonical = bikecraft_core::documents::load_document(&doc).unwrap();
        let opened = super::super::preview(&doc, "side", &r).unwrap();
        assert_eq!(
            opened["document"], canonical,
            "opening a lopsided file must not migrate it"
        );
        assert_eq!(
            canonical["geometry"]["rear_triangle"], doc["geometry"]["rear_triangle"],
            "the lopsided pair must survive the open unchanged"
        );
        assert_eq!(opened["stay_sides"]["chain"]["per_side"], json!(true));
        assert_eq!(opened["stay_sides"]["chain"]["mirrored"], json!(false));
        assert_eq!(opened["stay_sides"]["seat"]["per_side"], json!(false));
        // A drag moves one side only, and typing gives the same document.
        let delta = [2., -3.];
        let dragged = drag_in(&doc, "stay:chain_drive:end", "side", delta, json!({}), &r)
            .unwrap_or_else(|e| panic!("lopsided drag: {}", e.message));
        assert_reached(
            &dragged,
            asked(&doc, "stay:chain_drive:end", "side", delta, &r),
            "lopsided drag",
        );
        let moved = stays(&dragged["document"])["chain_drive"]["end_offset_mm"].clone();
        assert_ne!(
            moved,
            stays(&doc)["chain_drive"]["end_offset_mm"],
            "lopsided drag did not move"
        );
        assert_eq!(
            stays(&dragged["document"])["chain_left"],
            stays(&doc)["chain_left"],
            "lopsided drag moved the other side"
        );
        let mut rear = open_rear(&doc);
        rear["stays"]["chain_drive"]["end_offset_mm"] = moved.clone();
        assert_eq!(
            dragged["document"],
            expected_document(&doc, &[("rear_triangle", rear)]),
            "lopsided document"
        );
        let mut edit = json!({"set_attachment":{}});
        edit["set_attachment"]["end_offset_mm"] = moved;
        let typed = type_stay(&doc, "chainstay_drive", edit, &r)
            .unwrap_or_else(|e| panic!("lopsided typed: {}", e.message));
        assert_eq!(typed["document"], dragged["document"], "lopsided typed");
        assert_eq!(
            stays(&typed["document"])["chain_left"],
            stays(&doc)["chain_left"],
            "lopsided typing moved the other side"
        );
    }

    /// A linked chain pair whose ends sit outside the plate, inside declared
    /// hoods: drive hood at (20.86, -14.14), left hood at (49.14, 14.14),
    /// both 40 mm across and admitting outward offset 0.
    fn hooded_stay_doc(resources: &Resources) -> Value {
        let mut doc = linked_stay_doc(resources);
        for role in ["chain_drive", "chain_left"] {
            doc["geometry"]["rear_triangle"]["stays"][role]["end_offset_mm"] = json!([35., 0., 0.]);
        }
        doc["geometry"]["rear_triangle"]["dropouts"]["hoods"] = json!({
            "drive": {"diameter_mm":40., "center_x_mm":20.86, "center_z_mm":-14.14, "inward_limit_mm":-5., "outward_limit_mm":5.},
            "left": {"diameter_mm":40., "center_x_mm":49.14, "center_z_mm":14.14, "inward_limit_mm":-5., "outward_limit_mm":5.}
        });
        doc
    }

    #[test]
    fn paired_stay_diagonal_drag_through_tight_hoods() {
        let r = resources();
        let doc = hooded_stay_doc(&r);
        // Every full-size axis probe leaves one hood on the paired side, but
        // the diagonal target (35.2, -0.2) lies inside both hoods, so a
        // smaller probe must let the solver take it.
        let node = "stay:chain_drive:end";
        let delta = [0.2, 0.2];
        let dragged = drag_in(&doc, node, "side", delta, json!({}), &r)
            .unwrap_or_else(|e| panic!("diagonal drag refused: {}", e.message));
        assert_reached(
            &dragged,
            asked(&doc, node, "side", delta, &r),
            "diagonal drag",
        );
        let moved = stays(&dragged["document"])["chain_drive"]["end_offset_mm"].clone();
        let x = moved[0].as_f64().unwrap();
        let z = moved[2].as_f64().unwrap();
        assert!(
            (x - 35.2).abs() < 0.05 && (z + 0.2).abs() < 0.05,
            "diagonal target missed: {moved}"
        );
        assert_eq!(moved[1], json!(0.));
        let y = moved[1].as_f64().unwrap();
        let mirrored = json!([moved[0].clone(), json!(0. - y), moved[2].clone()]);
        assert_eq!(
            stays(&dragged["document"])["chain_left"]["end_offset_mm"],
            mirrored,
            "diagonal drag did not mirror"
        );
        let mut rear = open_rear(&doc);
        rear["stays"]["chain_drive"]["end_offset_mm"] = moved.clone();
        rear["stays"]["chain_left"]["end_offset_mm"] = mirrored;
        assert_eq!(
            dragged["document"],
            expected_document(&doc, &[("rear_triangle", rear)]),
            "diagonal document"
        );
        let mut edit = json!({"set_attachment":{}});
        edit["set_attachment"]["end_offset_mm"] = moved;
        let typed = type_stay(&doc, "chainstay_drive", edit, &r)
            .unwrap_or_else(|e| panic!("diagonal typed: {}", e.message));
        assert_eq!(typed["document"], dragged["document"], "diagonal typed");
    }

    #[test]
    fn stay_drag_link_comes_from_the_document() {
        let r = resources();
        let doc = linked_stay_doc(&r);
        let node = "stay:chain_drive:end";
        // A request cannot force linkage onto an independent pair.
        let mut independent = doc.clone();
        independent["geometry"]["rear_triangle"]["stays"]["chain_left"]["diameter_mm"] = json!(21.);
        let dragged = drag_in(
            &independent,
            node,
            "side",
            [2., -3.],
            json!({"link_stays":true}),
            &r,
        )
        .unwrap_or_else(|e| panic!("independent drag: {}", e.message));
        assert_ne!(
            stays(&dragged["document"])["chain_drive"]["end_offset_mm"],
            stays(&independent)["chain_drive"]["end_offset_mm"],
            "independent drag did not move"
        );
        assert_eq!(
            stays(&dragged["document"])["chain_left"],
            stays(&independent)["chain_left"],
            "link_stays forced a mirror onto an independent pair"
        );
        // Nor can it split a pair the document links.
        let dragged = drag_in(
            &doc,
            node,
            "side",
            [2., -3.],
            json!({"link_stays":false}),
            &r,
        )
        .unwrap_or_else(|e| panic!("linked drag: {}", e.message));
        let moved = stays(&dragged["document"])["chain_drive"]["end_offset_mm"].clone();
        let y = moved[1].as_f64().unwrap();
        assert_eq!(
            stays(&dragged["document"])["chain_left"]["end_offset_mm"],
            json!([moved[0].clone(), json!(0. - y), moved[2].clone()]),
            "link_stays split a document-linked pair"
        );
    }

    #[test]
    fn set_start_host_refuses_invalid_targets() {
        let r = resources();
        let longtail: Value = serde_json::from_str(include_str!(
            "../../../examples/longtail-wizard-project.json"
        ))
        .unwrap();
        let doc = linked_stay_doc(&r);
        // A start held by the shared seat stay joint follows the joint, so it
        // has no editable host station.
        let mut joint_held = longtail.clone();
        joint_held["geometry"]["seat_stay_drop"] = json!(20.);
        for role in ["seat_drive", "seat_left"] {
            joint_held["geometry"]["rear_triangle"]["stays"][role]["start_at_seat_stay_joint"] =
                json!(true);
        }
        let err = type_stay(
            &joint_held,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.8}}),
            &r,
        )
        .unwrap_err();
        assert!(err.message.contains("seat stay joint"), "{err:?}");
        // Attachment edits name a stay, before any bend code runs.
        for edit in [
            json!({"set_start_host":{"fraction":0.5}}),
            json!({"set_attachment":{"end_offset_mm":[20.,0.,0.]}}),
        ] {
            let err = type_stay(&doc, "seat_tube", edit, &r).unwrap_err();
            assert!(err.message.contains("apply to stays"), "{err:?}");
        }
        // The tube parameter is gone: only the fraction on the current host,
        // and a supplied tube of any shape is refused.
        for edit in [
            json!({"set_start_host":{"tube":"seat_tube","fraction":0.8}}),
            json!({"set_start_host":{"tube":42,"fraction":0.8}}),
        ] {
            let err = type_stay(&longtail, "seatstay_drive", edit, &r).unwrap_err();
            assert!(err.message.contains("host tube"), "{err:?}");
        }
        // A stay without a host is refused.
        let err = type_stay(
            &doc,
            "chainstay_drive",
            json!({"set_start_host":{"fraction":0.5}}),
            &r,
        )
        .unwrap_err();
        assert!(err.message.contains("no host tube"), "{err:?}");
        // A linked pair on a host that lies across the frame is refused,
        // typed and dragged; an independent pair may edit one side.
        let mut crossed = longtail.clone();
        for role in ["seat_drive", "seat_left"] {
            crossed["geometry"]["rear_triangle"]["stays"][role]["start_host"] =
                json!({"tube":"longtail-cross-front","fraction":0.6});
        }
        let err = type_stay(
            &crossed,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.7}}),
            &r,
        )
        .unwrap_err();
        assert!(err.message.contains("across the frame"), "{err:?}");
        let err = drag_in(
            &crossed,
            "stay:seat_drive:start",
            "side",
            [2., 5.],
            json!({}),
            &r,
        )
        .unwrap_err();
        assert!(err.message.contains("across the frame"), "{err:?}");
        let mut independent = crossed.clone();
        independent["geometry"]["rear_triangle"]["seat_stays_per_side"] = json!(true);
        let out = type_stay(
            &independent,
            "seatstay_drive",
            json!({"set_start_host":{"fraction":0.7}}),
            &r,
        )
        .unwrap_or_else(|e| panic!("independent host edit: {}", e.message));
        assert_eq!(
            stays(&out["document"])["seat_drive"]["start_host"]["fraction"],
            json!(0.7)
        );
        assert_eq!(
            stays(&out["document"])["seat_left"]["start_host"]["fraction"],
            json!(0.6),
            "independent host edit moved the other side"
        );
        let mut rear = open_rear(&independent);
        rear["stays"]["seat_drive"]["start_host"]["fraction"] = json!(0.7);
        assert_eq!(
            out["document"],
            expected_document(&independent, &[("rear_triangle", rear)]),
            "independent host document"
        );
        // Out-of-range fractions are refused by the core.
        for fraction in [1.5, -0.1] {
            assert!(
                type_stay(
                    &longtail,
                    "seatstay_drive",
                    json!({"set_start_host":{"fraction":fraction}}),
                    &r
                )
                .is_err(),
                "fraction {fraction} accepted"
            );
        }
    }

    #[test]
    fn stay_drag_edge_cases() {
        let r = resources();
        let doc = linked_stay_doc(&r);
        // A plan-view offset drag moves X and Y; the mirror reflects Y.
        let node = "stay:chain_drive:end";
        let delta = [2., 3.];
        let dragged = drag_in(&doc, node, "top", delta, json!({}), &r)
            .unwrap_or_else(|e| panic!("plan drag: {}", e.message));
        assert_reached(&dragged, asked(&doc, node, "top", delta, &r), "plan drag");
        let moved = stays(&dragged["document"])["chain_drive"]["end_offset_mm"].clone();
        let y = moved[1].as_f64().unwrap();
        assert!(y < -1., "plan drag did not move laterally: {moved}");
        let mirrored = json!([moved[0].clone(), json!(0. - y), moved[2].clone()]);
        assert_eq!(
            stays(&dragged["document"])["chain_left"]["end_offset_mm"],
            mirrored,
            "plan drag did not mirror"
        );
        let mut rear = open_rear(&doc);
        rear["stays"]["chain_drive"]["end_offset_mm"] = moved.clone();
        rear["stays"]["chain_left"]["end_offset_mm"] = mirrored;
        assert_eq!(
            dragged["document"],
            expected_document(&doc, &[("rear_triangle", rear)]),
            "plan document"
        );
        let mut edit = json!({"set_attachment":{}});
        edit["set_attachment"]["end_offset_mm"] = moved;
        let typed = type_stay(&doc, "chainstay_drive", edit, &r)
            .unwrap_or_else(|e| panic!("plan typed: {}", e.message));
        assert_eq!(typed["document"], dragged["document"], "plan typed");
        // A snapped drag rounds the drivers to whole millimetres and mirrors.
        let dragged = drag_in(&doc, node, "side", [2.4, -3.4], json!({"snap":true}), &r)
            .unwrap_or_else(|e| panic!("snapped drag: {}", e.message));
        let moved = stays(&dragged["document"])["chain_drive"]["end_offset_mm"].clone();
        for component in moved.as_array().unwrap() {
            let v = component.as_f64().unwrap();
            assert!(
                (v - v.round()).abs() < 1e-9,
                "snapped offset not whole: {v}"
            );
        }
        assert_ne!(
            moved,
            stays(&doc)["chain_drive"]["end_offset_mm"],
            "snapped drag did not move"
        );
        let y = moved[1].as_f64().unwrap();
        let mirrored = json!([moved[0].clone(), json!(0. - y), moved[2].clone()]);
        assert_eq!(
            stays(&dragged["document"])["chain_left"]["end_offset_mm"],
            mirrored,
            "snapped drag did not mirror"
        );
        let mut rear = open_rear(&doc);
        rear["stays"]["chain_drive"]["end_offset_mm"] = moved;
        rear["stays"]["chain_left"]["end_offset_mm"] = mirrored;
        assert_eq!(
            dragged["document"],
            expected_document(&doc, &[("rear_triangle", rear)]),
            "snapped document"
        );
        // A locked frame refuses the drag.
        let mut locked = doc.clone();
        locked["constraints"]["frame_locked"] = json!(true);
        let err = drag_in(&locked, node, "side", [2., -3.], json!({}), &r).unwrap_err();
        assert!(err.message.contains("Locked"), "{err:?}");
        // Only the reflected side meets the hood limit: the paired drag is
        // refused while the same one-sided move succeeds.
        let hooded = hooded_stay_doc(&r);
        let err = drag_in(&hooded, node, "side", [0., 0.2], json!({}), &r).unwrap_err();
        assert!(err.message.contains("chain_"), "{err:?}");
        let mut independent = hooded.clone();
        independent["geometry"]["rear_triangle"]["chain_stays_per_side"] = json!(true);
        let dragged = drag_in(&independent, node, "side", [0., 0.2], json!({}), &r)
            .unwrap_or_else(|e| panic!("one-sided hood move: {}", e.message));
        assert_ne!(
            stays(&dragged["document"])["chain_drive"]["end_offset_mm"],
            stays(&independent)["chain_drive"]["end_offset_mm"],
            "one-sided hood move did not move"
        );
        assert_eq!(
            stays(&dragged["document"])["chain_left"],
            stays(&independent)["chain_left"],
            "one-sided hood move touched the other side"
        );
        // A bound slider dropout with a drive-side bridge correction keeps
        // everything but the dragged stays untouched.
        let mut slider = linked_stay_doc(&r);
        slider["geometry"]["rear_triangle"]["dropouts"]["mode"] = json!("slider");
        slider["geometry"]["rear_triangle"]["dropouts"]["slider_min_mm"] = json!(-10.);
        slider["geometry"]["rear_triangle"]["dropouts"]["slider_max_mm"] = json!(10.);
        slider["geometry"]["rear_triangle"]["dropouts"]["slider_position_mm"] = json!(10.);
        slider["geometry"]["rear_triangle"]["bridges"] = json!({
            "chain_bridge": {"from_dropout_mm":150., "drive_offset_mm":5., "diameter_mm":10., "wall_mm":1.}
        });
        let delta = [2., -3.];
        let dragged = drag_in(&slider, node, "side", delta, json!({}), &r)
            .unwrap_or_else(|e| panic!("slider drag: {}", e.message));
        assert_reached(
            &dragged,
            asked(&slider, node, "side", delta, &r),
            "slider drag",
        );
        let moved = stays(&dragged["document"])["chain_drive"]["end_offset_mm"].clone();
        let y = moved[1].as_f64().unwrap();
        let mirrored = json!([moved[0].clone(), json!(0. - y), moved[2].clone()]);
        assert_eq!(
            stays(&dragged["document"])["chain_left"]["end_offset_mm"],
            mirrored,
            "slider drag did not mirror"
        );
        let mut rear = open_rear(&slider);
        rear["stays"]["chain_drive"]["end_offset_mm"] = moved;
        rear["stays"]["chain_left"]["end_offset_mm"] = mirrored;
        assert_eq!(
            dragged["document"],
            expected_document(&slider, &[("rear_triangle", rear)]),
            "slider document"
        );
        let opened = open_rear(&slider);
        assert_eq!(
            dragged["document"]["geometry"]["rear_triangle"]["dropouts"], opened["dropouts"],
            "slider dropouts changed"
        );
        assert_eq!(
            dragged["document"]["geometry"]["rear_triangle"]["bridges"], opened["bridges"],
            "bridge correction changed"
        );
    }
}
