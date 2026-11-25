//! Drawing commands only populate existing, CAD-backed geometry fields.
use super::{n, normalized, p, scaled, solve_drawing, sum, FrameSpec};
use bikecraft_core::{assembly, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

fn catalog_profile(spec: &FrameSpec, id: &str, res: &Resources) -> CoreResult<Value> {
    let assignment = if id == "top_tube" {
        &spec.top_tube
    } else {
        &spec.down_tube
    };
    let stock = res.tube(&assignment.code)?;
    let [a, b, c] = stock.thickness;
    let [l1, t1, lc, t2, _] = stock.lengths;
    let mut stations = vec![];
    for (s, wall) in [
        (0., a),
        (l1, a),
        (l1 + t1, b),
        (l1 + t1 + lc, b),
        (l1 + t1 + lc + t2, c),
        (stock.length, c),
    ] {
        if let Some(last) = stations.last() {
            let last: &Value = last;
            if last["s_mm"] == s {
                if last["wall_mm"] != wall {
                    return Err(CoreError::geometry(
                        "Coincident material stations require different wall thicknesses",
                    ));
                }
                continue;
            }
        }
        stations.push(json!({"s_mm":s,"kind":"round","width_mm":stock.od,"height_mm":stock.od,"wall_mm":wall,"corner_radius_mm":0.}));
    }
    Ok(
        json!({"stock_length_mm":stock.length,"trim_start_mm":assignment.trim_start,"roll_deg":0.,"reverse":assignment.reverse,
      "source":format!("{} · {} · p. {}",stock.code,stock.source_id,stock.source_page),"stations":stations,"bends":[]}),
    )
}

fn edit_bends(
    bends: &mut Value,
    remove: Option<usize>,
    offsets: Option<[f64; 2]>,
) -> CoreResult<()> {
    let rows = bends
        .as_array_mut()
        .ok_or_else(|| CoreError::geometry("Missing tube bend list"))?;
    if let Some(i) = remove {
        if i >= rows.len() {
            return Err(CoreError::validation("Unknown bend"));
        }
        rows.remove(i);
        return Ok(());
    }
    if rows.len() >= 3 {
        return Err(CoreError::geometry("Maximum of three bends per tube"));
    }
    // Split the longest free interval, preserving the order of existing vertices.
    let mut gaps = vec![0.];
    gaps.extend(rows.iter().map(|b| b["fraction"].as_f64().unwrap()));
    gaps.push(1.);
    let (i, span) = gaps
        .windows(2)
        .enumerate()
        .max_by(|a, b| (a.1[1] - a.1[0]).total_cmp(&(b.1[1] - b.1[0])))
        .unwrap();
    let mut bend = json!({"fraction":(span[0]+span[1])/2.,"radius_mm":80.});
    if let Some([y, z]) = offsets {
        bend["offset_z_mm"] = json!(z);
        // Alternate the side of the chord when splitting a planar interval.
        let neighbour = rows.get(i).or_else(|| rows.last());
        let previous = neighbour
            .and_then(|b| b["offset_y_mm"].as_f64())
            .unwrap_or(0.);
        bend["offset_y_mm"] = json!(if y != 0. && previous != 0. {
            -previous.signum() * y.abs()
        } else {
            y
        });
    } else {
        bend["offset_mm"] = json!(10.);
    }
    rows.insert(i, bend);
    Ok(())
}

fn single_bend(current: f64, remove: Option<usize>, initial: f64) -> CoreResult<f64> {
    match (current != 0., remove) {
        (false, None) => Ok(initial),
        (true, Some(0)) => Ok(0.),
        (true, None) => Err(CoreError::geometry("This member already has a bend")),
        _ => Err(CoreError::validation("Unknown bend")),
    }
}

pub fn change(input: &Value, res: &Resources) -> CoreResult<Value> {
    let doc = &input["document"];
    let base = solve_drawing(doc, res)?;
    let geometry = &base.effective;
    let id = input["member"]
        .as_str()
        .ok_or_else(|| CoreError::validation("Missing tube"))?;
    let remove = match input.get("remove") {
        Some(v) => Some(
            v.as_u64()
                .ok_or_else(|| CoreError::validation("Invalid bend index"))? as usize,
        ),
        None => None,
    };
    let replacement = input.get("set_bends");
    if replacement.is_some()
        && (remove.is_some()
            || !matches!(
                id,
                "chainstay_left" | "chainstay_drive" | "seatstay_left" | "seatstay_drive"
            ))
    {
        return Err(CoreError::validation("Expected one stay bend edit"));
    }
    let mut changes = json!({});
    if id == "seat_tube" && !geometry["tube_overrides"][id].is_object() {
        changes["seat_bend_offset"] = json!(single_bend(base.spec.seat_bend_offset, remove, 10.)?);
    } else if ["seat_tube", "top_tube", "down_tube"].contains(&id) {
        let mut overrides = geometry
            .get("tube_overrides")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if overrides[id].is_null() {
            overrides[id] = catalog_profile(&base.spec, id, res)?;
        }
        edit_bends(&mut overrides[id]["bends"], remove, None)?;
        // Removing the last bend restores the catalogue only if the complete
        // profile is still the faithful copy produced from that assignment.
        if id != "seat_tube"
            && remove.is_some()
            && overrides[id] == catalog_profile(&base.spec, id, res)?
        {
            overrides.as_object_mut().unwrap().remove(id);
        }
        changes["tube_overrides"] = overrides;
    } else {
        let mut rear = geometry["rear_triangle"].clone();
        let role = id.replace("stay_", "_");
        if rear["stays"][&role].is_object() {
            let planar = super::stay_plane::family(input["view"].as_str().unwrap_or("side"))
                .is_some_and(|family| role.starts_with(family));
            let sign = if role.ends_with("_left") { 1. } else { -1. };
            let offsets = if planar { [sign * 10., 0.] } else { [0., 10.] };
            if let Some(value) = replacement {
                let bends: Vec<bikecraft_core::rear_triangle::Bend> =
                    serde_json::from_value(value.clone())
                        .map_err(|_| CoreError::validation("Invalid stay bend parameters"))?;
                rear["stays"][&role]["bends"] = json!(bends);
            } else {
                edit_bends(&mut rear["stays"][&role]["bends"], remove, Some(offsets))?;
            }
            if planar && input["link_stays"] == true {
                super::stay_plane::mirror(&mut rear, &role);
            }
        } else if rear["bridges"][id].is_object() {
            let rise = rear["bridges"][id]["rise_mm"].as_f64().unwrap_or(0.);
            rear["bridges"][id]["rise_mm"] = json!(single_bend(rise, remove, 8.)?);
        } else {
            return Err(CoreError::geometry("This member has no modeled bend"));
        }
        changes["rear_triangle"] = rear;
    }
    let frame = base.doc.get("frame").unwrap_or(&base.doc);
    let payload =
        json!({"changes":changes,"mode":frame["constraints"]["mode"],"values":input["values"]});
    let updated = assembly::apply_geometry(&base.doc, &payload, res)?;
    super::preview_switchable(&updated, input["view"].as_str().unwrap_or("side"), res)
}

// For a minor circular arc the sum of the end radials bisects the arc.
fn arc_midpoint(arc: &Value) -> [f64; 3] {
    let center = p(&arc["center_mm"]);
    let bisector = sum(
        sum(p(&arc["start_mm"]), p(&arc["end_mm"])),
        scaled(center, -2.),
    );
    sum(center, scaled(normalized(bisector), n(&arc["radius_mm"])))
}

fn projects_as_curve(arc: &Value, side: bool) -> bool {
    let start = p(&arc["start_mm"]);
    let end = p(&arc["end_mm"]);
    let middle = arc_midpoint(arc);
    let (dx, dy, mx, my) = if side {
        (
            end[0] - start[0],
            end[2] - start[2],
            middle[0] - start[0],
            middle[2] - start[2],
        )
    } else {
        (
            end[0] - start[0],
            end[1] - start[1],
            middle[0] - start[0],
            middle[1] - start[1],
        )
    };
    dx.hypot(dy) > 1e-8 && (dx * my - dy * mx).abs() / dx.hypot(dy) > 1e-5
}

pub(super) fn handles(
    spec: &FrameSpec,
    g: &Value,
    side: bool,
    add: &mut impl FnMut(String, [f64; 3], Vec<String>),
) {
    if side {
        if !spec.tube_overrides.contains_key("seat_tube") && spec.seat_bend_offset != 0. {
            let samples = g["seat_curve"]["samples"].as_array().unwrap();
            add(
                "bend:seat_tube:0".into(),
                p(&samples[samples.len() / 2]),
                vec!["seat_bend_height".into(), "seat_bend_offset".into()],
            );
        }
        for (id, tube) in &spec.tube_overrides {
            for i in 0..tube.bends.len() {
                if let Some(arc) = g["tubing"][id]["path"]["segments"].get(2 * i + 1) {
                    let base = format!("tube_overrides/{id}/bends/{i}");
                    add(
                        format!("bend:{id}:{i}"),
                        arc_midpoint(arc),
                        vec![format!("{base}/fraction"), format!("{base}/offset_mm")],
                    );
                }
            }
        }
    }
    for (role, stay) in g["rear_triangle"]["stays"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let segments = stay["segments"].as_array().unwrap();
        for (i, arc) in segments.iter().filter(|s| s["kind"] == "arc").enumerate() {
            if !projects_as_curve(arc, side) {
                continue;
            }
            let base = format!("rear_triangle/stays/{role}/bends/{i}");
            add(
                format!("bend:{}:{i}", role.replacen('_', "stay_", 1)),
                arc_midpoint(arc),
                vec![
                    format!("{base}/fraction"),
                    format!("{base}/offset_{}_mm", if side { "z" } else { "y" }),
                ],
            );
        }
    }
    for (id, bridge) in g["rear_triangle"]["bridges"]
        .as_object()
        .into_iter()
        .flatten()
    {
        if bridge["segments"][0]["kind"] == "arc" {
            add(
                format!("bend:{id}:0"),
                p(&bridge["center_mm"]),
                vec![format!("rear_triangle/bridges/{id}/rise_mm")],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_bend_preserves_stock_and_obeys_locks() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let doc = bikecraft_core::projects::new("road", None, &res).unwrap();
        let values = json!({"reach":doc["geometry"]["reach"],"stack":doc["geometry"]["stack"],"chainstay":doc["geometry"]["chainstay"],"bb_drop":doc["geometry"]["bb_drop"]});
        let mut command = json!({"document":doc,"view":"side","values":values,"member":"top_tube"});
        let curved = change(&command, &res).unwrap();
        assert_eq!(
            curved["document"]["geometry"]["top_tube"],
            doc["geometry"]["top_tube"]
        );
        let tube = &curved["tubing"]["top_tube"];
        assert_eq!(tube["path"]["segments"].as_array().unwrap().len(), 3);
        assert!(tube["stations"].as_array().unwrap().len() > 2);
        command["document"] = curved["document"].clone();
        command["remove"] = json!(0);
        let straight = change(&command, &res).unwrap();
        assert!(straight["document"]["geometry"]["tube_overrides"]["top_tube"].is_null());
        command["document"]["constraints"]["frame_locked"] = json!(true);
        assert!(change(&command, &res)
            .unwrap_err()
            .message
            .contains("tube_overrides"));
        command["document"]["constraints"]["frame_locked"] = json!(false);
        command["remove"] = json!(4);
        assert!(change(&command, &res).is_err());
    }
}

#[cfg(test)]
mod rear_tests {
    use super::*;
    #[test]
    fn stays_and_bridges_use_declared_paths() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        doc["rear_triangle"]["bridges"] =
            json!({"chain_bridge":{"from_dropout_mm":340,"diameter_mm":14,"wall_mm":1}});
        let preview = super::super::preview(&doc, "top", &res).unwrap();
        let controls = &preview["controls"];
        let values = json!({"reach":controls["reach"],"stack":controls["stack"],"chainstay":controls["chainstay"],"bb_drop":controls["bb_drop"]});
        for (member, group, role) in [
            ("chain_bridge", "bridges", "chain_bridge"),
            ("chainstay_drive", "stays", "chain_drive"),
            ("seatstay_left", "stays", "seat_left"),
        ] {
            let mut input = json!({"document":doc,"view":"top","member":member,"values":values});
            let curved = change(&input, &res).unwrap();
            assert!(curved["rear_triangle"][group][role]["segments"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["kind"] == "arc"));
            if member == "seatstay_left" {
                assert!(curved["drawing_nodes"]["bend:seatstay_left:0"].is_null());
                let side = super::super::preview(&curved["document"], "side", &res).unwrap();
                assert!(side["drawing_nodes"]["bend:seatstay_left:0"].is_object());
            } else {
                assert!(
                    curved["drawing_nodes"][format!("bend:{member}:0")].is_object(),
                    "missing bend handle for {member}"
                );
            }
            if member == "chainstay_drive" {
                let side = super::super::preview(&curved["document"], "side", &res).unwrap();
                if side["drawing_nodes"]["bend:chainstay_drive:0"].is_object() {
                    let drivers = &side["drawing_nodes"]["bend:chainstay_drive:0"]["drivers"];
                    assert!(drivers
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|driver| { driver.as_str().unwrap().ends_with("offset_z_mm") }));
                    assert!(!drivers
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|driver| { driver.as_str().unwrap().ends_with("offset_y_mm") }));
                }

                let side_add =
                    json!({"document":doc,"view":"side","member":member,"values":values});
                let side_curve = change(&side_add, &res).unwrap();
                assert!(side_curve["drawing_nodes"]["bend:chainstay_drive:0"].is_object());
            }
            input["document"] = curved["document"].clone();
            input["remove"] = json!(0);
            let straight = change(&input, &res).unwrap();
            assert_eq!(
                straight["rear_triangle"][group][role]["segments"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        }
    }
}
