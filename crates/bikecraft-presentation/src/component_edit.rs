//! Selectable assembly parts use the same validated transactions as their panel.
//! Handle positions are evaluated in the solved projection, including ground pitch.
use super::{preview_switchable, project};
use bikecraft_core::{assembly, ground, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

type Point = [f64; 3];

/// Coordinates in `rider::study()` are already placed into horizontal ground axes.
pub(super) fn rider_point(value: &Value) -> Option<Point> {
    let [x, z]: [f64; 2] = serde_json::from_value(value.clone()).ok()?;
    Some([x, 0., z])
}

pub(super) fn draw_rider(layer: &mut super::annotations::Layer, report: &Value) {
    if report["status"] != "ready" {
        return;
    }
    let pose = &report["pose"];
    let hip = &pose["hip_xz_mm"];
    let shoulder = &pose["shoulder_xz_mm"];
    let basis = report["avatar_source"]["basis"]
        .as_str()
        .unwrap_or("unknown");
    layer.svg.push_str(&format!(
        r##"<g data-rider="rider" data-rider-basis="{basis}" fill="none" stroke="#6a5164" stroke-width="9" stroke-linecap="round" stroke-linejoin="round">"##
    ));
    let mut limb = |joints: &[&Value], stroke: &str, dashed: bool| {
        let points: Option<Vec<_>> = joints.iter().map(|v| rider_point(v)).collect();
        if let Some(points) = points {
            for [x, _, z] in &points {
                layer.include([*x, -z]);
            }
            if dashed {
                layer.svg.push_str(r#"<g stroke-dasharray="14 10">"#);
                super::poly(&mut layer.svg, &points, true, stroke, 9.);
                layer.svg.push_str("</g>");
            } else {
                super::poly(&mut layer.svg, &points, true, stroke, 9.);
            }
        }
    };
    // Far (left) leg first, dashed and lighter so the near (right) leg reads clearly on top.
    let left = &pose["left"];
    limb(
        &[hip, &left["knee"]["joint_xz_mm"], &left["ankle_xz_mm"]],
        "#947f8f",
        true,
    );
    limb(&[&left["heel_xz_mm"], &left["toe_xz_mm"]], "#947f8f", true);
    // Torso, arm, and near (right) leg.
    limb(&[hip, shoulder], "#6a5164", false);
    limb(
        &[
            shoulder,
            &pose["arm"]["joint_xz_mm"],
            &report["contacts"]["hand_xz_mm"],
        ],
        "#6a5164",
        false,
    );
    let right = &pose["right"];
    limb(
        &[hip, &right["knee"]["joint_xz_mm"], &right["ankle_xz_mm"]],
        "#6a5164",
        false,
    );
    limb(
        &[&right["heel_xz_mm"], &right["toe_xz_mm"]],
        "#6a5164",
        false,
    );
    // Joint markers and a schematic head reference along the torso extension.
    for joint in [hip, shoulder] {
        if let Some([x, _, z]) = rider_point(joint) {
            layer.svg.push_str(&format!(
                r##"<circle cx="{x:.3}" cy="{:.3}" r="11" fill="#6a5164" stroke="none"/>"##,
                -z
            ));
        }
    }
    if let (Some([hx, _, hz]), Some([sx, _, sz])) = (rider_point(hip), rider_point(shoulder)) {
        let (dx, dz) = (sx - hx, sz - hz);
        let len = dx.hypot(dz);
        if len > 1e-6 {
            let head_x = sx + dx / len * 150.;
            let head_z = sz + dz / len * 150.;
            let r = 82.;
            layer.include([head_x - r, -(head_z + r)]);
            layer.include([head_x + r, -(head_z - r)]);
            layer.svg.push_str(&format!(
                r##"<circle data-rider-part="head" cx="{head_x:.3}" cy="{:.3}" r="{r:.1}" fill="none" stroke="#6a5164" stroke-width="7"/>"##,
                -head_z
            ));
        }
    }
    layer.svg.push_str("</g>");
}

fn point(value: &Value) -> Option<Point> {
    serde_json::from_value(value.clone()).ok()
}

fn item<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    list.as_array()?.iter().find(|v| v["id"] == id)
}

fn offset(mut p: Point, axis: usize, distance: f64) -> Point {
    p[axis] += distance;
    p
}

fn face(body: &Value, direction: usize, sign: f64) -> Option<Point> {
    let center = point(&body["center_mm"])?;
    let axis = point(&body[["x_axis", "y_axis", "z_axis"][direction]])?;
    let half = body["dimensions_mm"][direction].as_f64()? / 2.;
    Some([0, 1, 2].map(|i| center[i] + axis[i] * half * sign))
}

// Older applied tandem and Long John documents own their wheel and fork datums.
// Their drawing origin is the ground line rather than the bottom bracket.
pub(super) fn special_parts(r: &mut Value) {
    r["editable_parts"]
        .as_object_mut()
        .unwrap()
        .retain(|id, _| matches!(id.as_str(), "wheel.front" | "wheel.rear" | "fork"));
    for part in r["editable_parts"].as_object_mut().unwrap().values_mut() {
        part["nodes"] = json!([]);
        part["dimensions"] = json!([]);
    }
    if r["special_frame"]["family"] == "long_john" {
        for (id, keys) in [
            ("wheel.front", &["front_tire_radius_mm"][..]),
            ("fork", &["fork_length_mm", "fork_offset_mm"]),
            (
                "bucket",
                &["bucket_length_mm", "bucket_height_mm", "bucket_width_mm"],
            ),
        ] {
            let fields:Vec<_>=keys.iter().map(|key| json!({"key":key,"value":r["special_frame"]["configuration"][key],"control":format!("bakfiets-{key}")})).collect();
            r["editable_parts"][id] = json!({"component":true,"primary":fields,"dimensions":[],"nodes":[],"context":[],"destination":{"panel":"topology","field":format!("bakfiets-{}",keys[0])}});
        }
    }
    handles(r, "side", None);
}

fn special_anchor(r: &Value, id: &str, key: &str) -> Option<Point> {
    let spec = &r["special_frame"];
    let g = &spec["geometry"];
    let tandem = spec["family"] == "tandem";
    let end = if id == "wheel.rear" { "rear" } else { "front" };
    let axle = if tandem {
        point(&g["wheels"][end]["center_mm"])?
    } else {
        point(&g["neutral"][format!("{end}_axle_mm")])?
    };
    let pitch = r["metrics"]["pitch"].as_f64()?;
    let map = |p| {
        offset(
            ground::GroundPose::from_pitch(pitch.to_radians()).place(p),
            2,
            r["metrics"]["bb_height_mm"].as_f64().unwrap_or(0.),
        )
    };
    let center = map(axle);
    if id == "fork" {
        return Some(center);
    }
    if id == "bucket" {
        return if key == "bucket_width_mm" {
            None
        } else {
            point(&g["neutral"]["bucket_max_mm"]).map(map)
        };
    }
    let radius = if tandem {
        g["wheels"][end]["radius_mm"].as_f64()?
    } else if end == "rear" {
        g["neutral"]["rear_tire_radius_mm"].as_f64()?
    } else {
        spec["configuration"]["front_tire_radius_mm"].as_f64()?
    };
    Some(if key.ends_with("bsd") {
        offset(center, 0, r["effective_geometry"][key].as_f64()? / 2.)
    } else {
        offset(center, 2, radius)
    })
}

// Return a physical datum only in projections that show this dimension.
fn anchor(r: &Value, view: &str, id: &str, key: &str) -> Option<Point> {
    if r["special_frame"].is_object() {
        return special_anchor(r, id, key);
    }
    let side = view == "side";
    if view == "seat_plan" && id != "wheel.rear" {
        return None;
    }
    if view == "cockpit" && !matches!(id, "stem" | "handlebar" | "headset") {
        return None;
    }
    let doc = &r["document"];
    let front = &r["front_end"]["datums"];
    let seat = &r["seating"]["datums"];
    let drive = &r["drivetrain"];
    let mounts = &drive["datums"];
    let bodies = &drive["primitives"];
    if let Some(end) = id.strip_prefix("wheel.") {
        if !side && end == "front" {
            return None;
        }
        let center = point(&r["ground_points"][format!("{end}_axle")])?;
        let g = &r["effective_geometry"];
        let rim = g[format!("{end}_bsd")].as_f64()? / 2.;
        let tire = g[format!("{end}_tire_height")].as_f64()?;
        return Some(if key.ends_with("bsd") || key == "rim_bsd_mm" {
            offset(center, 0, rim)
        } else if key.ends_with("height") || key == "tire_height_mm" {
            if !side {
                return None;
            }
            offset(center, 2, rim + tire)
        } else if !side {
            offset(center, 1, doc["wheels"][end][key].as_f64()? / 2.)
        } else {
            return None;
        });
    }
    let pt = match (id, key) {
        ("fork", "fork_length" | "fork_offset") if side => {
            point(&r["ground_points"]["front_axle"])?
        }
        ("headset", "lower_headset_stack") if side => point(&r["ground_points"]["fork_crown"])?,
        ("headset" | "stem", "spacer_stack_mm") if side => point(&front["stem_center"])?,
        ("stem", "stem_length_mm" | "stem_angle_deg") if side || key == "stem_length_mm" => {
            point(&front["handlebar_center"])?
        }
        ("handlebar", "drop_width_mm" | "handlebar_width_mm") if view == "cockpit" => point(
            front
                .get("handlebar_left_shoulder")
                .unwrap_or(&front["handlebar_left"]),
        )?,
        ("handlebar", "drop_reach_mm") if side => point(&front["handlebar_left_nose"])?,
        ("handlebar", "drop_depth_mm") if side => point(&front["handlebar_left_drop"])?,
        ("handlebar", "handlebar_rise_mm") if side => point(&front["handlebar_left"])?,
        ("saddle", "saddle_fore_aft_mm" | "exposed_length_mm" | "x_mm" | "z_mm" | "height_mm")
            if side || key == "saddle_fore_aft_mm" =>
        {
            let datum = if matches!(key, "x_mm" | "z_mm")
                && doc["seating"]["position_control"]["mode"] == "clamp_xy"
            {
                "extended_clamp"
            } else {
                "extended_saddle_reference"
            };
            point(&seat[datum])?
        }
        ("post", "exposed_length_mm") if side => point(&seat["post_top"])?,
        ("post", "post_setback_mm") => point(&seat["clamp"])?,
        ("crankset", "crank_length_mm" | "crank_phase_deg") if side => {
            point(&mounts["pedal_mount_right"])?
        }
        ("crankset", "q_factor_mm") if !side => point(&mounts["pedal_mount_left"])?,
        ("pedals", "pedal_length_mm") => face(item(bodies, "pedal_right")?, 0, 1.)?,
        ("pedals", "pedal_width_mm") if !side => face(item(bodies, "pedal_left")?, 1, 1.)?,
        ("rear-derailleur", "cage_length_mm") if side => {
            point(&drive["rear_derailleur"]["tension_center_mm"])?
        }
        ("front-derailleur", "mount_height_mm") if side => {
            point(&drive["front_derailleur"]["mount"]["center_mm"])?
        }
        ("chain", "chain_pitch_mm") if side => offset(
            [0.; 3],
            2,
            drive["metrics"]["chainring_pitch_radii_mm"]
                [doc["drivetrain"]["selected_chainring"].as_u64()? as usize]
                .as_f64()?,
        ),
        ("rack", "deck_height_mm" | "deck_offset_mm") if side || key == "deck_offset_mm" => {
            point(&r["rack"]["deck_center_mm"])?
        }
        ("rack", "deck_length_mm") => face(item(&r["rack"]["primitives"], "deck")?, 0, 1.)?,
        ("pump", "distance_mm") => point(&r["pump"]["surface_anchor_mm"])?,
        ("pump", "extended_length_mm") => point(&r["pump"]["axis_mm"][1])?,
        ("frame_bag", "offset_x_mm" | "offset_z_mm") if side => {
            let body = item(&r["cargo"]["primitives"], id)?;
            let origin = point(&body["origin_mm"])?;
            let p = body["outline_mm"].get(0)?;
            let x = point(&body["x_axis"])?;
            let y = point(&body["y_axis"])?;
            [0, 1, 2].map(|i| {
                origin[i]
                    + x[i] * p[0].as_f64().unwrap_or_default()
                    + y[i] * p[1].as_f64().unwrap_or_default()
            })
        }
        (
            "rack_load" | "pannier_left" | "pannier_right",
            "length_mm" | "height_mm" | "width_mm",
        ) if side == (key != "width_mm") => face(
            item(&r["cargo"]["primitives"], id)?,
            match key {
                "length_mm" => 0,
                "width_mm" => 1,
                _ => 2,
            },
            if id.starts_with("pannier_")
                && (key == "height_mm" || (id == "pannier_right" && key == "width_mm"))
            {
                -1.
            } else {
                1.
            },
        )?,
        ("rider", "torso_deg" | "torso_mm") if side => point(&r["rider_shoulder"])?,
        _ => {
            if let Some((kind, index)) = id
                .split_once(':')
                .filter(|(k, _)| matches!(*k, "chainring" | "cassette"))
            {
                let index: usize = index.parse().ok()?;
                let prefix = if kind == "cassette" {
                    "cog"
                } else {
                    "chainring"
                };
                let center = point(&mounts[format!("{prefix}_centers")][index])?;
                match key {
                    "teeth" if side => offset(
                        center,
                        2,
                        drive["metrics"][format!("{prefix}_pitch_radii_mm")][index].as_f64()?,
                    ),
                    "chainline_mm" if !side => center,
                    _ => return None,
                }
            } else if let Some(end) = id.strip_prefix("brake:") {
                let b = &r["brakes"]["sides"][end];
                match key {
                    "rotor_diameter_mm" if side => offset(
                        point(&b["rotor_center_mm"])?,
                        2,
                        doc["brakes"][end][key].as_f64()? / 2.,
                    ),
                    "mount_radius_mm" if side && b["bridge_mount"]["status"] != "attached" => {
                        point(&b["mount_center_mm"])?
                    }
                    _ => return None,
                }
            } else if let Some(end) = id.strip_prefix("fender:") {
                let f = &r["fenders"]["sides"][end];
                let shell = &f["primitives"][0];
                let center = point(&shell["center_mm"])?;
                if side && matches!(key, "gap_mm" | "fixed_inner_radius_mm") {
                    let angle = (shell["start_deg"].as_f64()? + shell["sweep_deg"].as_f64()? / 2.)
                        .to_radians();
                    let radius = f["inner_radius_mm"].as_f64()?;
                    [
                        center[0] + radius * angle.cos(),
                        center[1],
                        center[2] + radius * angle.sin(),
                    ]
                } else if !side && key == "inner_width_mm" {
                    offset(center, 1, doc["fenders"][end][key].as_f64()? / 2.)
                } else {
                    return None;
                }
            } else if let Some(mount) = id.strip_prefix("accessory:") {
                let m = item(&r["accessories"]["mounts"], mount)?;
                match key {
                    "distance_mm" => point(&m["bosses"][0]["base_mm"])?,
                    "spacing_mm" => point(&m["bosses"].get(1)?["base_mm"])?,
                    "bottle_height_mm" => {
                        point(&item(&m["primitives"], &format!("{mount}_bottle"))?["end_mm"])?
                    }
                    _ => return None,
                }
            } else if let Some(route) = id.strip_prefix("route:") {
                if key != "diameter_mm" {
                    return None;
                }
                let cable = item(&r["cables"]["routes"], route)?;
                let a = point(&cable["points_mm"][0])?;
                let b = point(&cable["points_mm"][1])?;
                let axis = if side { 2 } else { 1 };
                let dx = b[0] - a[0];
                let dy = b[axis] - a[axis];
                let length = dx.hypot(dy);
                if length < 1e-6 {
                    return None;
                }
                let radius = cable["diameter_mm"].as_f64()? / 2.;
                let mut center = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.);
                center[0] -= dy / length * radius;
                center[axis] += dx / length * radius;
                center
            } else if let Some(guide) = id.strip_prefix("guide:") {
                if key != "distance_mm" {
                    return None;
                }
                point(&item(&r["cables"]["guides"], guide)?["surface_mm"])?
            } else if let Some(end) = id.strip_prefix("shoe_") {
                if key != "fore_aft_mm" {
                    return None;
                }
                let reference =
                    if doc["drivetrain"]["pedal_fit"][end]["fore_aft_reference"] == "heel" {
                        "heel_mm"
                    } else {
                        "toe_mm"
                    };
                point(&drive["pedal_fit"]["feet"][end][reference])?
            } else {
                return None;
            }
        }
    };
    Some(pt)
}

pub(super) fn handles(result: &mut Value, view: &str, projection: Option<ground::GroundPose>) {
    let control = result["document"]["seating"]["position_control"].clone();
    if let Some(mode) = control["mode"]
        .as_str()
        .filter(|_| !result["special_frame"].is_object())
    {
        let prefix = if mode == "clamp_xy" {
            "clamp"
        } else {
            "saddle"
        };
        let targets: Vec<_> = if mode == "height" {
            vec![
                json!({"key":"height_mm","control":"seating-position-height","value":control["height_mm"]}),
            ]
        } else {
            ["x","z"].into_iter().map(|axis|json!({"key":format!("{axis}_mm"),"control":format!("seating-position-{axis}"),"value":result["ground_controls"][format!("{prefix}_{axis}")]})).collect()
        };
        for id in ["saddle", "post"] {
            let rows = result["editable_parts"][id]["primary"]
                .as_array_mut()
                .unwrap();
            rows.retain(|row| row["key"] != "exposed_length_mm");
            if id == "saddle" {
                rows.splice(0..0, targets.clone());
                rows.truncate(3);
            }
            if let Some(row) = rows.first().cloned() {
                result["editable_parts"][id]["destination"]["field"] = row["control"].clone();
            }
        }
    }
    let mut additions = vec![];
    for (id, part) in result["editable_parts"].as_object().unwrap() {
        if part["component"] != true {
            continue;
        }
        for field in part["primary"].as_array().unwrap() {
            let key = field["key"].as_str().unwrap();
            if let Some(pt) = anchor(result, view, id, key) {
                let name = format!("component/{id}/{key}");
                let xy = project(projection.map_or(pt, |axes| axes.place(pt)), view == "side");
                additions.push((
                    id.clone(),
                    name.clone(),
                    json!({"xy":[xy.0,xy.1],"point":pt,"component":id,"key":key,"drivers":[name]}),
                ));
            }
        }
    }
    for (id, name, node) in additions {
        result["editable_parts"][&id]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
        result["editable_parts"][&id]["dimensions"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
        result["drawing_nodes"][name] = node;
    }
}

fn invalid() -> CoreError {
    CoreError::validation("Unknown component dimension")
}

fn replace_item(list: &Value, id: &str, key: &str, value: &Value) -> CoreResult<Value> {
    let mut next = list.clone();
    next.as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|v| v["id"] == id))
        .ok_or_else(invalid)?[key] = value.clone();
    Ok(next)
}

fn apply(
    base: &Value,
    id: &str,
    key: &str,
    v: f64,
    values: &Value,
    res: &Resources,
) -> CoreResult<Value> {
    let doc = &base["document"];
    let value = if key == "teeth" {
        json!(v.round() as i64)
    } else {
        json!(v)
    };
    let edit = json!({key:value});
    if doc["special_frame"].is_object() {
        let mut original = bikecraft_core::special_frames::bare(doc);
        let mut marker = doc["special_frame"].clone();
        if marker["family"] == "long_john" && marker["configuration"].get(key).is_some() {
            marker["configuration"][key] = value;
        } else {
            let mut payload = json!({"changes":edit});
            if values.is_object() {
                payload["values"] = values.clone();
                payload["mode"] = base["constraints"]["mode"].clone();
            }
            original = assembly::apply_geometry(&original, &payload, res)?;
        }
        original["special_frame"] = marker;
        ground::check_locks(
            &bikecraft_core::special_frames::bare(doc),
            &bikecraft_core::special_frames::bare(&original),
            res,
        )?;
        return Ok(original); // preview resolves the marker and validates its linkage
    }
    let drive = &doc["drivetrain"];
    let mut payload = json!({});
    let updated = match id.split_once(':').unwrap_or((id, "")) {
        ("rack", _) => assembly::set_rack(doc, &edit, res)?,
        ("pump", _) => assembly::set_pump(doc, &edit, res)?,
        ("rider", _) => {
            let mut config = doc["rider"].clone();
            config[key] = value;
            if matches!(
                key,
                "thigh_mm" | "shank_mm" | "torso_mm" | "upper_arm_mm" | "forearm_mm"
            ) {
                config["avatar_basis"] = json!("entered");
            }
            assembly::set_rider(doc, &config)?
        }
        ("fender", side) => assembly::set_fenders(doc, &json!({side:edit}), res)?,
        ("pannier_left" | "pannier_right" | "frame_bag" | "rack_load", _) => {
            assembly::set_cargo(doc, &json!({id:edit}), res)?
        }
        ("accessory", mount) => assembly::set_accessories(
            doc,
            replace_item(&doc["accessories"], mount, key, &value)?
                .as_array()
                .unwrap(),
            res,
        )?,
        (kind @ ("guide" | "route"), item) => {
            let group = if kind == "guide" { "guides" } else { "routes" };
            assembly::set_cables(
                doc,
                &json!({group:replace_item(&doc["cables"][group],item,key,&value)?}),
                res,
            )?
        }
        (part, side) => {
            if !doc["wheels"].is_null() && part.starts_with("wheel.") {
                let side = &part[6..];
                payload["wheel_changes"][side] = edit;
                if key == "rim_bsd_mm" {
                    payload["wheel_changes"][side]["tire_bsd_mm"] = value;
                }
            } else if part == "fork" || key == "lower_headset_stack" || part.starts_with("wheel.") {
                payload["changes"] = edit;
            } else if matches!(part, "headset" | "stem" | "handlebar") {
                payload["front_end_changes"] = edit;
            } else if matches!(part, "saddle" | "post") {
                if matches!(key, "height_mm" | "x_mm" | "z_mm") {
                    let mut control = doc["seating"]["position_control"].clone();
                    if key == "height_mm" {
                        control[key] = value;
                    } else {
                        let prefix = if control["mode"] == "clamp_xy" {
                            "clamp"
                        } else {
                            "saddle"
                        };
                        payload["ground_targets"][format!("{prefix}_{}", &key[..1])] = value;
                    }
                    payload["seating_changes"]["position_control"] = control;
                } else {
                    payload["seating_changes"] = edit;
                }
            } else if part == "brake" {
                payload["brake_changes"][side] = edit;
            } else {
                payload["drivetrain_changes"] = match part {
                    "crankset" | "pedals" | "chain" => edit,
                    "chainring" | "cassette" => {
                        let group = if part == "chainring" {
                            "chainrings"
                        } else {
                            "cassette"
                        };
                        let mut rows = drive[group].clone();
                        let index: usize = side.parse().map_err(|_| invalid())?;
                        rows[index][key] = value;
                        json!({group:rows})
                    }
                    "front-derailleur" | "rear-derailleur" => {
                        let name = part.replace('-', "_");
                        let mut config = drive[&name].clone();
                        config[key] = value;
                        json!({name:config})
                    }
                    "shoe_left" | "shoe_right" => {
                        let mut fit = drive["pedal_fit"].clone();
                        fit[&part[5..]][key] = value;
                        json!({"pedal_fit":fit})
                    }
                    _ => return Err(invalid()),
                };
            }
            if values.is_object() {
                payload["values"] = values.clone();
                payload["mode"] = base["constraints"]["mode"].clone();
                for k in ["handlebar_x", "handlebar_z", "bb_to_hands_angle"] {
                    if values.get(k).is_some() && base["ground_controls"][k].is_number() {
                        payload["ground_targets"][k] = base["ground_controls"][k].clone();
                    }
                }
            }
            assembly::apply_geometry(doc, &payload, res)?
        }
    };
    ground::check_locks(doc, &updated, res)?;
    Ok(updated)
}

pub fn change(input: &Value, res: &Resources) -> CoreResult<Value> {
    let view = input["view"].as_str().unwrap_or("side");
    let base = preview_switchable(&input["document"], view, res)?;
    if base["constraints"]["frame_locked"] == true {
        return Err(CoreError::geometry(
            "Locked geometry fields cannot change: frame",
        ));
    }
    let node = input["node"].as_str().unwrap_or("");
    let (id, key) = if let Some(path) = node.strip_prefix("component/") {
        path.rsplit_once('/').ok_or_else(invalid)?
    } else {
        (
            input["part"].as_str().ok_or_else(invalid)?,
            input["field"].as_str().ok_or_else(invalid)?,
        )
    };
    let part = &base["editable_parts"][id];
    let original = part["primary"]
        .as_array()
        .filter(|_| part["component"] == true)
        .and_then(|fields| fields.iter().find(|row| row["key"] == key))
        .and_then(|row| row["value"].as_f64())
        .ok_or_else(invalid)?;
    let trial = |v| {
        apply(&base, id, key, v, &input["values"], res)
            .and_then(|doc| preview_switchable(&doc, view, res))
    };
    let mut value = if node.is_empty() {
        input["value"].as_f64().ok_or_else(invalid)?
    } else if let Some(step) = input["increment"].as_i64().filter(|v| matches!(v, -1 | 1)) {
        if base["drawing_nodes"].get(node).is_none() {
            return Err(invalid());
        }
        original + step as f64
    } else {
        let target: [f64; 2] =
            serde_json::from_value(input["target"].clone()).map_err(|_| invalid())?;
        let xy = |r: &Value| -> CoreResult<[f64; 2]> {
            let mut pt: [f64; 2] = serde_json::from_value(r["drawing_nodes"][node]["xy"].clone())
                .map_err(|_| invalid())?;
            if view == "side" && !r["special_frame"].is_object() {
                pt[1] += base["ground_controls"]["bb_height"].as_f64().unwrap_or(0.)
                    - r["ground_controls"]["bb_height"].as_f64().unwrap_or(0.);
            }
            Ok(pt)
        };
        let start = xy(&base)?;
        // Probe both signs at bounds. The derivative includes wheel pitch, constraints
        // and the selected projection, even for stations on curved host tubes.
        let step = if key == "teeth" { 1. } else { 0.1 };
        let (probe, h) = trial(original + step)
            .map(|v| (v, step))
            .or_else(|_| trial(original - step).map(|v| (v, -step)))?;
        let end = xy(&probe)?;
        let axis = [(end[0] - start[0]) / h, (end[1] - start[1]) / h];
        let length = axis[0] * axis[0] + axis[1] * axis[1];
        if length < 1e-8 {
            return Err(CoreError::geometry(
                "Node is fixed in this projection by its attachment",
            ));
        }
        let delta = ((target[0] - start[0]) * axis[0] + (target[1] - start[1]) * axis[1]) / length;
        if delta.abs() < 1e-7 {
            return Err(CoreError::geometry(
                "Motion is perpendicular to the active driving dimension",
            ));
        }
        original + delta
    };
    if input["snap"] == true || key == "teeth" {
        value = value.round();
    }
    let mut result = trial(value)?;
    result["handle_scales"] = json!({node:1});
    result["handle_values"] = json!({node:value});
    result["handle_position"] = result["drawing_nodes"][node]["xy"].clone();
    Ok(result)
}

#[cfg(test)]
mod tests;
