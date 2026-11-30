//! Drawing commands only populate existing, CAD-backed geometry fields.
use super::{n, normalized, p, scaled, solve_drawing, sum, FrameSpec, SolvedDrawing};
use bikecraft_core::catalog_stay::{self, CatalogTube};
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
    let source = match stock.source_page {
        Some(page) => format!("{} · {} · p. {page}", stock.code, stock.source_id),
        None => format!("{} · {}", stock.code, stock.source_id),
    };
    Ok(
        json!({"stock_length_mm":stock.length,"trim_start_mm":assignment.trim_start,"roll_deg":0.,"reverse":assignment.reverse,
      "source":source,"stations":stations,"bends":[]}),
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

fn stay_role(id: &str) -> Option<&'static str> {
    match id {
        "chainstay_left" => Some("chain_left"),
        "chainstay_drive" => Some("chain_drive"),
        "seatstay_left" => Some("seat_left"),
        "seatstay_drive" => Some("seat_drive"),
        _ => None,
    }
}

// Adopt the implicit tubular stays on the first edit. Keep their front starts
// and bend vertices, using the standard rear attachment outside the axle slot.
// The legacy yoke has no equivalent circular path.
fn implicit_stays(base: &SolvedDrawing) -> CoreResult<Value> {
    if base.spec.chainstay_layout != "tubular" {
        return Err(CoreError::geometry(
            "Configure tubular stays before editing bends in a legacy yoke rear triangle",
        ));
    }
    let g = &base.geometry;
    let mut rear = bikecraft_core::rear_triangle::defaults(&base.spec)?;
    for (side, suffix) in [("Left", "left"), ("Drive", "drive")] {
        let path = &g["chainstay_paths"][side];
        let start = p(&path["points"][0]);
        let corner = p(&path["points"][1]);
        let chain = rear.stays.get_mut(&format!("chain_{suffix}")).unwrap();
        let end = sum(p(&path["points"][2]), chain.end_offset_mm);
        chain.start_offset_mm = start;
        if let Some(radius_mm) = path["radius"].as_f64() {
            let fraction = (corner[0] - start[0]) / (end[0] - start[0]);
            let offset = |i| corner[i] - (start[i] + (end[i] - start[i]) * fraction);
            chain.bends.push(bikecraft_core::rear_triangle::Bend {
                fraction,
                offset_y_mm: offset(1),
                offset_z_mm: offset(2),
                radius_mm,
            });
        }
        let seat = rear.stays.get_mut(&format!("seat_{suffix}")).unwrap();
        let seat_base = if seat.start_at_seat_stay_joint {
            p(&g["points"]["seat_stay_joint"])
        } else {
            p(&g["points"]["seat_top"])
        };
        seat.start_offset_mm = sum(
            p(&g["study_proxies"]["seatstays"][side]["start"]),
            scaled(seat_base, -1.),
        );
    }
    Ok(json!(rear))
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
    let role = stay_role(id);
    if replacement.is_some() && (remove.is_some() || role.is_none()) {
        return Err(CoreError::validation("Expected one stay bend edit"));
    }
    if input.get("set_catalog").is_some() || input["unlock_catalog"] == true {
        let role = role.ok_or_else(|| CoreError::validation("Catalogue tubes apply to stays"))?;
        let rear = catalog_change(&base, input, role, res)?;
        return commit(&base, input, json!({"rear_triangle": rear}), res);
    }
    // A catalogue shape is locked: only its slide and bend plane change.
    if let Some(role) = role {
        if geometry["rear_triangle"]["stays"][role]["catalog_tube"].is_object() {
            return Err(CoreError::geometry(
                "Unlock the catalogue tube before editing its bends",
            ));
        }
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
        if let Some(role) = role {
            if rear.is_null() {
                rear = implicit_stays(&base)?;
            }
            let plane = super::stay_plane::family(input["view"].as_str().unwrap_or("side"));
            let sign = if role.ends_with("_left") { 1. } else { -1. };
            let offsets = if plane.is_some() {
                [sign * 10., 0.]
            } else {
                [0., 10.]
            };
            if let Some(value) = replacement {
                let bends: Vec<bikecraft_core::rear_triangle::Bend> =
                    serde_json::from_value(value.clone())
                        .map_err(|_| CoreError::validation("Invalid stay bend parameters"))?;
                rear["stays"][role]["bends"] = json!(bends);
            } else {
                edit_bends(&mut rear["stays"][role]["bends"], remove, Some(offsets))?;
            }
            if input["link_stays"] == true && plane.is_some_and(|family| role.starts_with(family)) {
                super::stay_plane::mirror(&mut rear, role);
            }
        } else if rear["bridges"][id].is_object() {
            let rise = rear["bridges"][id]["rise_mm"].as_f64().unwrap_or(0.);
            rear["bridges"][id]["rise_mm"] = json!(single_bend(rise, remove, 8.)?);
        } else {
            return Err(CoreError::geometry("This member has no modeled bend"));
        }
        changes["rear_triangle"] = rear;
    }
    commit(&base, input, changes, res)
}

fn apply(
    base: &SolvedDrawing,
    input: &Value,
    changes: Value,
    res: &Resources,
) -> CoreResult<Value> {
    let frame = base.doc.get("frame").unwrap_or(&base.doc);
    let payload =
        json!({"changes":changes,"mode":frame["constraints"]["mode"],"values":input["values"]});
    assembly::apply_geometry(&base.doc, &payload, res)
}

fn commit(
    base: &SolvedDrawing,
    input: &Value,
    changes: Value,
    res: &Resources,
) -> CoreResult<Value> {
    let updated = apply(base, input, changes, res)?;
    super::preview_switchable(&updated, input["view"].as_str().unwrap_or("side"), res)
}

/// Apply a catalogue tube to both stays of a family, or unlock it into the
/// custom vertex bends it currently produces. Both sides keep the same shape.
fn catalog_change(
    base: &SolvedDrawing,
    input: &Value,
    role: &str,
    res: &Resources,
) -> CoreResult<Value> {
    let family = role.split('_').next().unwrap();
    let roles = [format!("{family}_left"), format!("{family}_drive")];
    let mut rear = base.effective["rear_triangle"].clone();
    if rear.is_null() {
        rear = implicit_stays(base)?;
    }
    if input["unlock_catalog"] == true {
        for r in &roles {
            let report = &base.geometry["rear_triangle"]["stays"][r]["catalog_tube"];
            if !report.is_object() {
                return Err(CoreError::validation("This stay has no catalogue tube"));
            }
            rear["stays"][r]["bends"] = report["bends"].clone();
            rear["stays"][r]
                .as_object_mut()
                .unwrap()
                .remove("catalog_tube");
        }
        return Ok(rear);
    }
    let value = &input["set_catalog"];
    let mut tube: CatalogTube = serde_json::from_value(value["tube"].clone())
        .map_err(|_| CoreError::validation("Invalid catalogue tube"))?;
    tube.validate()?;
    let diameter = value["diameter_mm"].as_f64();
    let wall = value["wall_mm"].as_f64();
    for r in &roles {
        let stay = &mut rear["stays"][r];
        stay["bends"] = json!([]);
        stay.as_object_mut().unwrap().remove("catalog_tube");
        if let (Some(d), Some(w)) = (diameter, wall) {
            stay["diameter_mm"] = json!(d);
            stay["wall_mm"] = json!(w);
        }
    }
    if tube.stock_length_mm.is_none() {
        for r in &roles {
            rear["stays"][r]["catalog_tube"] = json!(tube);
        }
        return Ok(rear);
    }
    // Solve the straight stays once to read their end points, then pick the
    // smallest tip cut that keeps both cuts in stock (or the geometric slide
    // nearest an uncut tip when the stock cannot reach both ends).
    let provisional = apply(base, input, json!({"rear_triangle": rear.clone()}), res)?;
    let solved = solve_drawing(&provisional, res)?;
    for r in &roles {
        let stay = &solved.geometry["rear_triangle"]["stays"][r];
        let (start, end) = (p(&stay["start_mm"]), p(&stay["end_mm"]));
        let (geometric, stock) = catalog_stay::ranges(&tube, start, end)?;
        let [lo, hi] = match (stock, geometric) {
            (Some(range), _) => range,
            (None, Some([lo, hi])) => [0f64.clamp(lo, hi); 2],
            _ => {
                return Err(CoreError::geometry(
                    "This catalogue tube cannot span the stay",
                ))
            }
        };
        // Round up to a workshop tenth when it stays inside the interval.
        let rounded = (lo * 10.).ceil() / 10.;
        tube.tip_cut_mm = if rounded <= hi
            && catalog_stay::fit(&tube_with(&tube, rounded), start, end, 1.).is_ok()
        {
            rounded
        } else {
            lo
        };
        rear["stays"][r]["catalog_tube"] = json!(tube);
    }
    Ok(rear)
}

fn tube_with(tube: &CatalogTube, cut: f64) -> CatalogTube {
    CatalogTube {
        tip_cut_mm: cut,
        ..tube.clone()
    }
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
        // Catalogue shapes are locked; their bends have no drawing handles.
        if stay["catalog_tube"].is_object() {
            continue;
        }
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
    fn material_special_frames_accept_stay_bends_in_each_view() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        for family in ["longtail", "tandem", "long_john", "wheel_deck"] {
            let applied = bikecraft_core::special_frames::apply(
                &json!({"family":family,"variant":"branched"}),
                &res,
            )
            .unwrap();
            let summary = super::super::preview(&applied["document"], "side", &res).unwrap();
            let controls = &summary["controls"];
            let values = json!({"reach":controls["reach"],"stack":controls["stack"],
                "chainstay":controls["chainstay"],"bb_drop":controls["bb_drop"]});
            for (view, roles, axis) in [
                ("side", ["chain_left", "seat_drive"], "offset_z_mm"),
                ("top", ["chain_left", "chain_drive"], "offset_y_mm"),
                ("seat_plan", ["seat_left", "seat_drive"], "offset_y_mm"),
            ] {
                for role in roles {
                    let member = role.replacen('_', "stay_", 1);
                    let out = change(
                        &json!({"document":applied["document"],"view":view,"member":member,"values":values}),
                        &res,
                    )
                    .unwrap_or_else(|error| panic!("{family}/{view}/{role}: {}", error.message));
                    let frame = out["document"].get("frame").unwrap_or(&out["document"]);
                    let bends = frame["geometry"]["rear_triangle"]["stays"][role]["bends"]
                        .as_array()
                        .unwrap();
                    assert!(bends.iter().any(|b| n(&b[axis]).abs() == 10.));
                }
            }
        }
    }

    #[test]
    fn adopting_implicit_stays_preserves_their_seat_tube_attachment() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        for (preset, drop) in [("gravel", 75.), ("blank", 0.)] {
            let doc = bikecraft_core::projects::new(preset, None, &res).unwrap();
            let base = solve_drawing(&doc, &res).unwrap();
            assert!(base.geometry["rear_triangle"].is_null());
            let controls = &super::super::preview(&doc, "seat_plan", &res).unwrap()["controls"];
            let values = json!({"reach":controls["reach"],"stack":controls["stack"],
                "chainstay":controls["chainstay"],"bb_drop":controls["bb_drop"]});
            let edited = change(
                &json!({"document":doc,"view":"seat_plan","member":"seatstay_drive","link_stays":true,"values":values}),
                &res,
            )
            .unwrap();
            let solved = solve_drawing(&edited["document"], &res).unwrap();
            assert_eq!(solved.spec.seat_stay_drop, drop);
            assert_eq!(
                solved.geometry["points"]["seat_stay_joint"],
                base.geometry["points"]["seat_stay_joint"]
            );
            for (side, role) in [("Left", "seat_left"), ("Drive", "seat_drive")] {
                let stay = &solved.geometry["rear_triangle"]["stays"][role];
                let before = p(&base.geometry["study_proxies"]["seatstays"][side]["start"]);
                let after = p(&stay["start_mm"]);
                assert!(
                    before.iter().zip(after).all(|(a, b)| (a - b).abs() < 1e-8),
                    "{preset}/{role}: {before:?} → {after:?}"
                );
                assert!(stay["segments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|segment| segment["kind"] == "arc"));
            }
        }
    }

    #[test]
    fn catalogue_stays_lock_their_shape_and_unlock_to_the_same_bends() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        let preview = super::super::preview(&doc, "top", &res).unwrap();
        let controls = &preview["controls"];
        let values = json!({"reach":controls["reach"],"stack":controls["stack"],"chainstay":controls["chainstay"],"bb_drop":controls["bb_drop"]});
        let tube = json!({"code":"ZON114OV425133","source":"columbus-2023-bent-stays p. 28","stock_length_mm":425.,
            "bends":[{"from_tip_mm":150.,"radius_mm":230.,"angle_deg":8.,"turn":1,"angle_label":"Y"},
                     {"from_tip_mm":310.,"radius_mm":230.,"angle_deg":12.,"turn":-1,"angle_label":"X"}]});
        let input = json!({"document":doc,"view":"top","member":"chainstay_drive","values":values,
            "set_catalog":{"tube":tube,"diameter_mm":24.,"wall_mm":0.6}});
        let applied = change(&input, &res).unwrap();
        let stays = &applied["rear_triangle"]["stays"];
        for role in ["chain_left", "chain_drive"] {
            let report = &stays[role]["catalog_tube"];
            assert_eq!(report["code"], "ZON114OV425133");
            assert_eq!(stays[role]["diameter_mm"], 24.);
            let cut = report["tip_cut_mm"].as_f64().unwrap();
            if let Some(range) = report["stock_range_mm"].as_array() {
                assert!(cut >= range[0].as_f64().unwrap() - 1e-9);
                assert!(cut <= range[1].as_f64().unwrap() + 1e-9);
            }
            assert_eq!(stays[role]["segments"].as_array().unwrap().len(), 5);
        }
        assert!(!applied["drawing_nodes"]["bend:chainstay_drive:0"].is_object());
        let locked = json!({"document":applied["document"],"view":"top","member":"chainstay_drive","values":values});
        assert!(change(&locked, &res)
            .unwrap_err()
            .message
            .contains("Unlock"));
        let mut unlock = locked.clone();
        unlock["unlock_catalog"] = json!(true);
        let custom = change(&unlock, &res).unwrap();
        let mut d = &custom["document"];
        d = d.get("frame").unwrap_or(d);
        d = d.get("geometry").unwrap_or(d);
        let config = &d["rear_triangle"]["stays"]["chain_drive"];
        assert!(config.get("catalog_tube").is_none());
        assert_eq!(config["bends"].as_array().unwrap().len(), 2);
        let before = &stays["chain_drive"]["points"];
        let after = &custom["rear_triangle"]["stays"]["chain_drive"]["points"];
        for (a, b) in before
            .as_array()
            .unwrap()
            .iter()
            .zip(after.as_array().unwrap())
        {
            for i in 0..3 {
                assert!((a[i].as_f64().unwrap() - b[i].as_f64().unwrap()).abs() < 1e-9);
            }
        }
    }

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
            assert!(
                curved["drawing_nodes"][format!("bend:{member}:0")].is_object(),
                "missing bend handle for {member}"
            );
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
