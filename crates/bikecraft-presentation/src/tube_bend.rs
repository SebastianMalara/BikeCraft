//! Drawing commands only populate existing, CAD-backed geometry fields.
use super::{n, normalized, p, scaled, solve_drawing, sum, FrameSpec, SolvedDrawing};
use bikecraft_core::catalog_stay::{self, CatalogTube};
use bikecraft_core::rear_triangle::RearTriangle;
use bikecraft_core::{assembly, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

fn catalog_profile(spec: &FrameSpec, id: &str, res: &Resources) -> CoreResult<Value> {
    let assignment = if id == "top_tube" {
        &spec.top_tube
    } else {
        &spec.down_tube
    };
    // The slot's stock, a pinned part's copy included (#310).
    let stock = bikecraft_core::parts::stock(Some(&spec.parts_used), &assignment.code, res)?;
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
    let code = bikecraft_core::parts::label(&stock.code);
    let source = match stock.source_page {
        Some(page) => format!("{code} · {} · p. {page}", stock.source_id),
        None => format!("{code} · {}", stock.source_id),
    };
    let mut profile = json!({"stock_length_mm":stock.length,"trim_start_mm":assignment.trim_start,"roll_deg":0.,"reverse":assignment.reverse,
      "source":source,"stations":stations,"bends":[]});
    // A pinned part declares its material: the bent profile keeps it, so the
    // joining checks and the mass estimate survive the first bend.
    let pinned = spec.parts_used.get(&assignment.code);
    if let Some(material) =
        pinned.and_then(|pin| bikecraft_core::parts::tube_material(&pin["part"]["record"]))
    {
        profile["material"] = json!(material);
    }
    Ok(profile)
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

fn rear_model(rear: &Value) -> CoreResult<RearTriangle> {
    serde_json::from_value(rear.clone())
        .map_err(|_| CoreError::validation("Invalid rear triangle configuration"))
}

/// Whether an edit of `family` must keep both sides mirrored (#136/#137): an
/// explicit `link_stays` wins, otherwise the document decides. Implicit
/// stays (no declared rear triangle) are always symmetric.
pub(crate) fn linked(rear: &Value, family: &str, input: &Value) -> bool {
    if let Some(value) = input.get("link_stays").and_then(Value::as_bool) {
        return value;
    }
    rear.is_null() || rear_model(rear).is_ok_and(|model| !model.per_side(family))
}

/// Copy the stay of `role`, mirrored, onto the other side of its family.
pub(crate) fn mirror_stay_onto_other(rear: &mut Value, role: &str) -> CoreResult<()> {
    let mut model = rear_model(rear)?;
    model.mirror_onto_other(role)?;
    let (family, side) = role.split_once('_').unwrap();
    let other = format!("{family}_{}", if side == "left" { "drive" } else { "left" });
    rear["stays"][&other] = json!(model.stays[&other]);
    Ok(())
}

pub(crate) const OFF_CENTRE_HOST_MSG: &str =
    "This start host is off the centre plane; unlink the stays to edit the station";

/// Endpoints of a stay start host tube in construction coordinates.
pub(crate) fn stay_host_axis(
    geometry: &Value,
    spec: &FrameSpec,
    tube: &str,
) -> Option<([f64; 3], [f64; 3])> {
    let points = &geometry["points"];
    match tube {
        "bb_shell" => {
            let bb = p(&points["bb"]);
            Some((
                [bb[0], -spec.bb_width / 2., bb[2]],
                [bb[0], spec.bb_width / 2., bb[2]],
            ))
        }
        "rear_axle" => {
            let rear = p(&points["rear_axle"]);
            Some((
                [rear[0], -spec.rear_old / 2., rear[2]],
                [rear[0], spec.rear_old / 2., rear[2]],
            ))
        }
        "seat_tube" => Some((p(&points["bb"]), p(&points["seat_top"]))),
        "head_tube" => Some((p(&points["head_bottom"]), p(&points["head_top"]))),
        _ => geometry["tubes"]
            .as_object()
            .and_then(|tubes| tubes.get(tube))
            .map(|t| (p(&t["start"]), p(&t["end"])))
            .or_else(|| {
                geometry["extra_tubes"]
                    .as_array()
                    .and_then(|tubes| tubes.iter().find(|t| t["id"].as_str() == Some(tube)))
                    .map(|t| (p(&t["start"]), p(&t["end"])))
            }),
    }
}

/// Whether mirroring a start station onto the other side keeps the pair
/// mirrored. The bottom bracket shell host is reflected (station 1 - f); any
/// other host must lie in the bike's centre plane (Y = 0 along the whole tube)
/// and be resolvable by the drawing.
pub(crate) fn mirrored_host_station(geometry: &Value, spec: &FrameSpec, tube: &str) -> bool {
    if tube == "bb_shell" {
        return true;
    }
    stay_host_axis(geometry, spec, tube)
        .is_some_and(|(a, b)| a[1].abs() <= 1e-6 && b[1].abs() <= 1e-6)
}

fn number_field(value: &Value, key: &str) -> CoreResult<Option<f64>> {
    match value.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .map(Some)
            .ok_or_else(|| CoreError::validation(format!("Invalid {key}"))),
    }
}

fn vector_field(value: &Value, key: &str) -> CoreResult<Option<[f64; 3]>> {
    match value.get(key) {
        None => Ok(None),
        Some(v) => serde_json::from_value::<[f64; 3]>(v.clone())
            .ok()
            .filter(|x| x.iter().all(|c| c.is_finite()))
            .map(Some)
            .ok_or_else(|| CoreError::validation(format!("Invalid {key}"))),
    }
}

fn replace_stay_bends(stay: &mut Value, value: &Value) -> CoreResult<()> {
    if stay["catalog_tube"].is_object() {
        return Err(CoreError::geometry(
            "Unlock the catalogue tube before editing its bends",
        ));
    }
    let bends: Vec<bikecraft_core::rear_triangle::Bend> = serde_json::from_value(value.clone())
        .map_err(|_| CoreError::validation("Invalid stay bend parameters"))?;
    stay["bends"] = json!(bends);
    Ok(())
}

/// Per-side stay edits: the linkage, section, attachments, host station and
/// catalogue fit. A section and its custom bends can be validated together.
/// Without the option the result is mirrored onto the other side.
fn side_change(base: &SolvedDrawing, input: &Value, role: &str) -> CoreResult<Option<Value>> {
    let keys = [
        "set_per_side",
        "set_section",
        "set_deformations",
        "set_attachment",
        "set_start_host",
        "set_catalog_fit",
    ];
    let present: Vec<_> = keys.iter().filter(|k| input.get(**k).is_some()).collect();
    if present.is_empty() {
        return Ok(None);
    }
    if present.len() > 1
        || (input.get("set_bends").is_some() && input.get("set_section").is_none())
        || input.get("remove").is_some()
    {
        return Err(CoreError::validation("Expected one stay edit"));
    }
    let family = role.split('_').next().unwrap();
    let mut rear = base.effective["rear_triangle"].clone();
    if let Some(value) = input.get("set_per_side") {
        let value = value
            .as_bool()
            .ok_or_else(|| CoreError::validation("Invalid set_per_side"))?;
        if rear.is_null() {
            if !value {
                return Ok(Some(Value::Null));
            }
            rear = implicit_stays(base)?;
        }
        let key = format!("{family}_stays_per_side");
        if value {
            rear[&key] = json!(true);
        } else {
            mirror_stay_onto_other(&mut rear, role)?;
            if let Some(object) = rear.as_object_mut() {
                object.remove(&key);
            }
        }
        return Ok(Some(rear));
    }
    // Like stay attachment drags, set_start_host takes linkage from the
    // document only and ignores link_stays in the request.
    let link = if input.get("set_start_host").is_some() {
        linked(&rear, family, &Value::Null)
    } else {
        linked(&rear, family, input)
    };
    if rear.is_null() {
        rear = implicit_stays(base)?;
    }
    let other = format!(
        "{family}_{}",
        if role.ends_with("_left") {
            "drive"
        } else {
            "left"
        }
    );
    let other_host_tube = rear["stays"][&other]["start_host"]["tube"]
        .as_str()
        .map(str::to_owned);
    let stay = &mut rear["stays"][role];
    if !stay.is_object() {
        return Err(CoreError::validation("Unknown stay"));
    }
    if let Some(section) = input.get("set_section") {
        let diameter = number_field(section, "diameter_mm")?
            .ok_or_else(|| CoreError::validation("Invalid diameter_mm"))?;
        let wall = number_field(section, "wall_mm")?
            .ok_or_else(|| CoreError::validation("Invalid wall_mm"))?;
        stay["diameter_mm"] = json!(diameter);
        stay["wall_mm"] = json!(wall);
        if let Some(bends) = input.get("set_bends") {
            replace_stay_bends(stay, bends)?;
        }
        // An explicit `profile` replaces the non-round section (#166); null
        // returns the stay to its round diameter. Absent keeps it.
        match section.get("profile") {
            None => {}
            Some(Value::Null) => {
                stay.as_object_mut().unwrap().remove("section");
            }
            Some(profile) => {
                let parsed: bikecraft_core::stay_section::StaySection =
                    serde_json::from_value(profile.clone())
                        .map_err(|_| CoreError::validation("Invalid stay section"))?;
                parsed.validate(wall)?;
                stay["section"] = json!(parsed);
            }
        }
    } else if let Some(list) = input.get("set_deformations") {
        // The whole list of local crimps and dimples (#167); empty removes them.
        let parsed: Vec<bikecraft_core::stay_deformation::Deformation> =
            serde_json::from_value(list.clone())
                .map_err(|_| CoreError::validation("Invalid stay deformations"))?;
        bikecraft_core::stay_deformation::validate_all(&parsed)?;
        if parsed.is_empty() {
            stay.as_object_mut().unwrap().remove("deformations");
        } else {
            stay["deformations"] = json!(parsed);
        }
    } else if let Some(attachment) = input.get("set_attachment") {
        let start = vector_field(attachment, "start_offset_mm")?;
        let end = vector_field(attachment, "end_offset_mm")?;
        if start.is_none() && end.is_none() {
            return Err(CoreError::validation("Expected an attachment offset"));
        }
        if let Some(start) = start {
            stay["start_offset_mm"] = json!(start);
        }
        if let Some(end) = end {
            stay["end_offset_mm"] = json!(end);
        }
    } else if let Some(host) = input.get("set_start_host") {
        // The station along the stay's current host tube; the tube itself
        // never changes here. A start held by the shared seat stay joint
        // follows the joint, so it has no editable station.
        if stay["start_at_seat_stay_joint"] == true {
            return Err(CoreError::geometry(
                "The seat stay joint holds this start, so it has no host station to edit",
            ));
        }
        if host.get("tube").is_some() {
            return Err(CoreError::validation(
                "The stay keeps its host tube; only the position along it can change",
            ));
        }
        let fraction = number_field(host, "fraction")?
            .ok_or_else(|| CoreError::validation("Expected a start host fraction"))?;
        let tube = stay["start_host"]["tube"]
            .as_str()
            .ok_or_else(|| CoreError::validation("This stay has no host tube"))?
            .to_owned();
        if link {
            if other_host_tube.as_deref() != Some(tube.as_str()) {
                return Err(CoreError::geometry(
                    "Linked stays must share a start host tube to edit the station",
                ));
            }
            if !mirrored_host_station(&base.geometry, &base.spec, &tube) {
                return Err(CoreError::geometry(OFF_CENTRE_HOST_MSG));
            }
        }
        stay["start_host"]["fraction"] = json!(fraction);
    } else if let Some(fit) = input.get("set_catalog_fit") {
        let tube = &mut stay["catalog_tube"];
        if !tube.is_object() {
            return Err(CoreError::validation("This stay has no catalogue tube"));
        }
        if let Some(cut) = number_field(fit, "tip_cut_mm")? {
            tube["tip_cut_mm"] = json!(cut);
        }
        if let Some(plane) = number_field(fit, "plane_deg")? {
            tube["plane_deg"] = json!(plane);
        }
    }
    if link {
        mirror_stay_onto_other(&mut rear, role)?;
    }
    Ok(Some(rear))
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
    if role.is_none() {
        if input.get("set_attachment").is_some() || input.get("set_start_host").is_some() {
            return Err(CoreError::validation("Attachment edits apply to stays"));
        }
        if [
            "set_per_side",
            "set_section",
            "set_deformations",
            "set_catalog_fit",
        ]
        .iter()
        .any(|k| input.get(*k).is_some())
        {
            return Err(CoreError::validation("Stay edits apply to stays"));
        }
    }
    if let Some(role) = role {
        if let Some(rear) = side_change(&base, input, role)? {
            let changes = if rear.is_null() {
                json!({})
            } else {
                json!({"rear_triangle": rear})
            };
            return commit(&base, input, changes, res);
        }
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
            let link = linked(&rear, role.split('_').next().unwrap(), input);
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
                replace_stay_bends(&mut rear["stays"][role], value)?;
            } else {
                edit_bends(&mut rear["stays"][role]["bends"], remove, Some(offsets))?;
            }
            if link {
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

/// Apply a catalogue tube to the member stay, or unlock it into the custom
/// vertex bends it currently produces. Without "different stays per side"
/// both stays of the family receive the same, mirrored shape.
fn catalog_change(
    base: &SolvedDrawing,
    input: &Value,
    role: &str,
    res: &Resources,
) -> CoreResult<Value> {
    let family = role.split('_').next().unwrap();
    let mut rear = base.effective["rear_triangle"].clone();
    let link = linked(&rear, family, input);
    let roles: Vec<String> = if link {
        vec![format!("{family}_left"), format!("{family}_drive")]
    } else {
        vec![role.to_owned()]
    };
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
        // The two fits mirror; copy the member so rounding cannot split them.
        if link {
            mirror_stay_onto_other(&mut rear, role)?;
        }
        return Ok(rear);
    }
    let value = &input["set_catalog"];
    let tube: CatalogTube = serde_json::from_value(value["tube"].clone())
        .map_err(|_| CoreError::validation("Invalid catalogue tube"))?;
    tube.validate()?;
    let mut diameter = value["diameter_mm"].as_f64();
    let wall = value["wall_mm"].as_f64();
    // The record's published section (#166): the core builds the profile so
    // both editions apply the same shape and the same declared assumptions.
    let mut section = None;
    if value["published"].is_object() {
        let (nominal, profile) = bikecraft_core::stay_section::published(&value["published"])?;
        diameter = Some(nominal);
        section = profile;
    }
    for r in &roles {
        let stay = &mut rear["stays"][r];
        stay["bends"] = json!([]);
        stay.as_object_mut().unwrap().remove("catalog_tube");
        if let (Some(d), Some(w)) = (diameter, wall) {
            stay["diameter_mm"] = json!(d);
            stay["wall_mm"] = json!(w);
            match &section {
                Some(profile) => stay["section"] = json!(profile),
                None => {
                    stay.as_object_mut().unwrap().remove("section");
                }
            }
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
    let mut spans = vec![];
    for r in &roles {
        let stay = &solved.geometry["rear_triangle"]["stays"][r];
        let (start, end) = (p(&stay["start_mm"]), p(&stay["end_mm"]));
        let (geometric, stock) = catalog_stay::ranges(&tube, start, end)?;
        let range = match (stock, geometric) {
            (Some(range), _) => range,
            (None, Some([lo, hi])) => [0f64.clamp(lo, hi); 2],
            _ => {
                return Err(CoreError::geometry(
                    "This catalogue tube cannot span the stay",
                ))
            }
        };
        spans.push((start, end, range));
    }
    // Round up to a workshop tenth when it stays inside the interval.
    let choose = |spans: &[([f64; 3], [f64; 3], [f64; 2])]| -> Option<f64> {
        let lo = spans
            .iter()
            .map(|s| s.2[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let hi = spans.iter().map(|s| s.2[1]).fold(f64::INFINITY, f64::min);
        if lo > hi {
            return None;
        }
        let rounded = (lo * 10.).ceil() / 10.;
        let fits = |cut| {
            spans.iter().all(|(start, end, _)| {
                catalog_stay::fit(&tube_with(&tube, cut), *start, *end, 1.).is_ok()
            })
        };
        Some(if rounded <= hi && fits(rounded) {
            rounded
        } else {
            lo
        })
    };
    // Linked sides share one cut so they keep mirroring each other; when
    // asymmetric dropouts leave no common interval each side keeps its own.
    match choose(&spans) {
        Some(cut) => {
            for r in &roles {
                rear["stays"][r]["catalog_tube"] = json!(tube_with(&tube, cut));
            }
        }
        None => {
            for (r, span) in roles.iter().zip(&spans) {
                let cut = choose(std::slice::from_ref(span)).unwrap();
                rear["stays"][r]["catalog_tube"] = json!(tube_with(&tube, cut));
            }
        }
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

pub(super) fn projects_as_curve(arc: &Value, side: bool) -> bool {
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
        let mut doc = bikecraft_core::projects::new("road", None, &res).unwrap();
        // Exercise the butt transitions even when the starter has a plain tube.
        doc["geometry"]["top_tube"]["code"] = json!("nominal/28.6x0.9/0.6/0.9x650");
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

    #[test]
    fn a_pinned_tube_bends_from_its_own_stock() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let part: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json"
        ))
        .unwrap();
        let road = bikecraft_core::projects::new("road", None, &res).unwrap();
        let doc = bikecraft_core::parts::apply(
            &road,
            "top_tube",
            &part,
            bikecraft_core::parts::Origin::User,
            &json!({}),
            &res,
        )
        .unwrap()["document"]
            .clone();
        let values = json!({"reach":doc["geometry"]["reach"],"stack":doc["geometry"]["stack"],"chainstay":doc["geometry"]["chainstay"],"bb_drop":doc["geometry"]["bb_drop"]});
        let mut command = json!({"document":doc,"view":"side","values":values,"member":"top_tube"});
        let curved = change(&command, &res).unwrap();
        let profile = &curved["document"]["geometry"]["tube_overrides"]["top_tube"];
        assert_eq!(profile["stock_length_mm"], 700.);
        assert_eq!(profile["stations"][0]["width_mm"], 28.6);
        assert_eq!(profile["stations"][2]["wall_mm"], 0.5);
        assert!(profile["source"]
            .as_str()
            .unwrap()
            .starts_with("user:acme-tt-286-08-05-08-x7p4 · acme-2025"));
        // Removing the bend recognises the faithful copy and returns to the stock.
        command["document"] = curved["document"].clone();
        command["remove"] = json!(0);
        let straight = change(&command, &res).unwrap();
        assert!(straight["document"]["geometry"]["tube_overrides"]["top_tube"].is_null());
    }

    #[test]
    fn a_bent_pinned_tube_keeps_unknown_material_diagnostics() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let mut part: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json"
        ))
        .unwrap();
        part["record"]["material"] = json!("Mystery alloy");
        let road = bikecraft_core::projects::new("road", None, &res).unwrap();
        let applied = bikecraft_core::parts::apply(
            &road,
            "top_tube",
            &part,
            bikecraft_core::parts::Origin::User,
            &json!({}),
            &res,
        )
        .unwrap();
        let brazed = json!({"default":{"method":"fillet_brazed"}});
        let joined =
            bikecraft_core::joining::apply(&applied["document"], Some(&brazed), &res).unwrap();
        let doc = &joined["document"];
        let values = json!({"reach":doc["geometry"]["reach"],"stack":doc["geometry"]["stack"],"chainstay":doc["geometry"]["chainstay"],"bb_drop":doc["geometry"]["bb_drop"]});
        let command = json!({"document":doc,"view":"side","values":values,"member":"top_tube"});
        let curved = change(&command, &res).unwrap();
        let doc = &curved["document"];
        assert_eq!(doc["geometry"]["top_tube"]["code"], applied["pin"]);
        assert!(doc["geometry"]["tube_overrides"]["top_tube"]["material"].is_null());
        let joined_after = bikecraft_core::joining::apply(doc, Some(&brazed), &res).unwrap();
        let before = &joined["joining"]["diagnostics"];
        assert_eq!(before.as_array().unwrap().len(), 2);
        assert!(before
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["code"] == "unknown_material"));
        assert_eq!(joined_after["joining"]["diagnostics"], *before);
    }

    #[test]
    fn a_bent_pinned_tube_keeps_its_declared_material() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let mut part: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json"
        ))
        .unwrap();
        part["record"]["material"] = json!("Titanium 3Al-2.5V");
        let road = bikecraft_core::projects::new("road", None, &res).unwrap();
        let options = json!({});
        let origin = bikecraft_core::parts::Origin::User;
        let doc = bikecraft_core::parts::apply(&road, "top_tube", &part, origin, &options, &res)
            .unwrap()["document"]
            .clone();
        let values = json!({"reach":doc["geometry"]["reach"],"stack":doc["geometry"]["stack"],"chainstay":doc["geometry"]["chainstay"],"bb_drop":doc["geometry"]["bb_drop"]});
        let mut command = json!({"document":doc,"view":"side","values":values,"member":"top_tube"});
        let brazed = json!({"default": {"method": "fillet_brazed"}});
        let refuses_brazing = |doc: &Value| {
            let err = bikecraft_core::joining::apply(doc, Some(&brazed), &res).unwrap_err();
            assert!(
                err.message.contains("fillet_brazed cannot join titanium"),
                "{}",
                err.message
            );
        };
        // The first bend copies the declared titanium into the profile: brazing
        // is still refused and the mass is still estimated with titanium.
        let curved = change(&command, &res).unwrap()["document"].clone();
        assert_eq!(
            curved["geometry"]["tube_overrides"]["top_tube"]["material"],
            "titanium"
        );
        refuses_brazing(&curved);
        let tubing = &crate::preview(&curved, "side", &res).unwrap()["tubing"]["top_tube"];
        assert_eq!(
            (
                tubing["material"].as_str(),
                tubing["assumed_density_g_cm3"].as_f64()
            ),
            (Some("titanium"), Some(4.51))
        );
        assert!(
            tubing["estimated_mass_g"].as_f64().is_some_and(|g| g > 0.),
            "{tubing}"
        );
        // Removing the last bend still recognises the faithful copy.
        command["document"] = curved;
        command["remove"] = json!(0);
        let straight = change(&command, &res).unwrap()["document"].clone();
        assert!(straight["geometry"]["tube_overrides"]["top_tube"].is_null());
        refuses_brazing(&straight);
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

#[cfg(test)]
mod per_side_tests {
    use super::*;

    fn res() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }

    fn rear(out: &Value) -> Value {
        let mut d = &out["document"];
        d = d.get("frame").unwrap_or(d);
        d = d.get("geometry").unwrap_or(d);
        d["rear_triangle"].clone()
    }

    fn tube(code: &str, first: f64) -> Value {
        json!({"code":code,"source":"columbus-2023-bent-stays p. 28","stock_length_mm":425.,
            "bends":[{"from_tip_mm":first,"radius_mm":230.,"angle_deg":8.,"turn":1,"angle_label":"Y"},
                     {"from_tip_mm":310.,"radius_mm":230.,"angle_deg":12.,"turn":-1,"angle_label":"X"}]})
    }

    struct Session {
        res: Resources,
        values: Value,
        doc: Value,
    }

    impl Session {
        fn new(doc: Value) -> Self {
            let res = res();
            let preview = super::super::preview(&doc, "side", &res).unwrap();
            let c = &preview["controls"];
            let values = json!({"reach":c["reach"],"stack":c["stack"],"chainstay":c["chainstay"],"bb_drop":c["bb_drop"]});
            Self { res, values, doc }
        }

        fn edit(&mut self, member: &str, view: &str, edit: Value) -> Value {
            let mut input =
                json!({"document":self.doc,"view":view,"member":member,"values":self.values});
            for (key, value) in edit.as_object().unwrap() {
                input[key] = value.clone();
            }
            let out = change(&input, &self.res)
                .unwrap_or_else(|e| panic!("{member} {edit}: {}", e.message));
            self.doc = out["document"].clone();
            out
        }
    }

    fn mirrored(rear: &Value, family: &str) -> bool {
        let model: RearTriangle = serde_json::from_value(rear.clone()).unwrap();
        bikecraft_core::rear_triangle::sides_mirror(&model, family)
    }

    #[test]
    fn without_the_option_every_stay_edit_reaches_both_sides() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        let mut s = Session::new(doc);
        let out = s.edit(
            "chainstay_drive",
            "side",
            json!({"set_section":{"diameter_mm":21.,"wall_mm":0.8}}),
        );
        let r = rear(&out);
        assert_eq!(r["stays"]["chain_left"]["diameter_mm"], 21.);
        assert!(mirrored(&r, "chain"));
        assert_eq!(out["stay_sides"]["chain"]["per_side"], false);
        // A bend added in the side view is mirrored too (any view).
        let out = s.edit("chainstay_drive", "side", json!({}));
        let r = rear(&out);
        assert_eq!(
            r["stays"]["chain_left"]["bends"].as_array().unwrap().len(),
            1
        );
        assert!(mirrored(&r, "chain"));
        s.edit("chainstay_drive", "side", json!({"remove":0}));
        let out = s.edit(
            "seatstay_left",
            "side",
            json!({"set_attachment":{"end_offset_mm":[16.,0.,2.]}}),
        );
        let r = rear(&out);
        assert_eq!(
            r["stays"]["seat_drive"]["end_offset_mm"],
            json!([16., 0., 2.])
        );
        let out = s.edit("chainstay_drive", "top", json!({"set_catalog":{"tube":tube("ZON114OV425133",150.),"diameter_mm":24.,"wall_mm":0.6}}));
        let r = rear(&out);
        assert!(r["stays"]["chain_left"]["catalog_tube"].is_object());
        assert!(mirrored(&r, "chain"));
        let cut = r["stays"]["chain_drive"]["catalog_tube"]["tip_cut_mm"]
            .as_f64()
            .unwrap();
        let out = s.edit(
            "chainstay_drive",
            "top",
            json!({"set_catalog_fit":{"tip_cut_mm":cut+1.,"plane_deg":90.}}),
        );
        let r = rear(&out);
        assert_eq!(r["stays"]["chain_left"]["catalog_tube"]["plane_deg"], 90.);
        assert!(mirrored(&r, "chain"));
        let out = s.edit("chainstay_left", "top", json!({"unlock_catalog":true}));
        let r = rear(&out);
        assert!(r["stays"]["chain_drive"].get("catalog_tube").is_none());
        assert!(mirrored(&r, "chain"));
        assert!(r.get("chain_stays_per_side").is_none());
    }

    #[test]
    fn chain_bends_and_equal_sides_keep_the_bb_joints() {
        let resources = res();
        let longtail = bikecraft_core::execute(
            &json!({"contract_version":1,"operation":"project.longtail.apply","payload":{}}),
            &resources,
        );
        assert_eq!(longtail["ok"], true, "{longtail}");
        let road = bikecraft_core::projects::new("road", None, &resources).unwrap();
        // The road preset starts with an implicit bend that is adopted on the first edit.
        for (document, initial) in [(longtail["result"]["document"].clone(), 0), (road, 1)] {
            let count = |rear: &Value, role: &str| {
                rear["stays"][role]["bends"].as_array().map_or(0, Vec::len)
            };
            let mut session = Session::new(document);
            let member = "chainstay_drive";
            for (index, view) in ["side", "top"].into_iter().enumerate() {
                let out = session.edit(member, view, json!({}));
                let rear = rear(&out);
                assert!(mirrored(&rear, "chain"));
                assert_eq!(count(&rear, "chain_left"), initial + index + 1);
                assert_eq!(count(&rear, "chain_drive"), initial + index + 1);
            }
            session.edit(member, "top", json!({"set_per_side":true}));
            let different = session.edit(member, "top", json!({"remove":initial + 1}));
            assert_eq!(count(&rear(&different), "chain_left"), initial + 2);
            assert_eq!(count(&rear(&different), "chain_drive"), initial + 1);
            let equal = session.edit(member, "top", json!({"set_per_side":false}));
            let stays = &equal["rear_triangle"]["stays"];
            let left = &stays["chain_left"]["start_mm"];
            let drive = &stays["chain_drive"]["start_mm"];
            assert_eq!(
                left,
                &different["rear_triangle"]["stays"]["chain_left"]["start_mm"]
            );
            assert_eq!(
                drive,
                &different["rear_triangle"]["stays"]["chain_drive"]["start_mm"]
            );
            assert!(left[1].as_f64().unwrap() > 0. && drive[1].as_f64().unwrap() < 0.);
            let rear = rear(&equal);
            assert!(mirrored(&rear, "chain"));
            assert_eq!(count(&rear, "chain_left"), initial + 1);
            assert_eq!(equal["stay_sides"]["chain"]["per_side"], false);
        }
    }

    #[test]
    fn deformations_mirror_when_linked_and_stay_on_one_side_otherwise() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        let mut s = Session::new(doc);
        let dimple = json!([{"from_tip_mm":200.,"length_mm":60.,"depth_mm":2.,"shape":"dimple","radius_mm":20.}]);
        let out = s.edit("chainstay_left", "top", json!({"set_deformations":dimple}));
        let r = rear(&out);
        assert_eq!(r["stays"]["chain_drive"]["deformations"], dimple);
        assert!(mirrored(&r, "chain"));
        // The drawings mark the pressed stretch on both stays.
        let svg = out["svg"].as_str().unwrap_or_default();
        assert!(
            svg.contains("data-stay-deformation=\"chain_left-0\""),
            "{}",
            &svg[..svg.len().min(200)]
        );
        assert!(svg.contains("data-stay-deformation=\"chain_drive-0\""));
        let input = json!({"document":s.doc,"view":"top","member":"chainstay_left","values":s.values,
            "set_deformations":[{"from_tip_mm":200.,"length_mm":60.,"depth_mm":2.,"shape":"flat","radius_mm":20.}]});
        assert!(change(&input, &s.res).is_err());
        s.edit("chainstay_drive", "side", json!({"set_per_side":true}));
        let out = s.edit("chainstay_left", "top", json!({"set_deformations":[]}));
        let r = rear(&out);
        assert!(r["stays"]["chain_left"].get("deformations").is_none());
        assert_eq!(r["stays"]["chain_drive"]["deformations"], dimple);
    }

    #[test]
    fn with_the_option_each_side_is_chosen_independently_and_reverts_by_mirroring() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        let mut s = Session::new(doc);
        let before = s.edit("chainstay_drive", "side", json!({"set_per_side":true}));
        let r = rear(&before);
        assert_eq!(r["chain_stays_per_side"], true);
        assert!(r.get("seat_stays_per_side").is_none());
        assert_eq!(
            before["stay_sides"]["chain"],
            json!({"per_side":true,"declared":true,"mirrored":true})
        );
        let out = s.edit(
            "chainstay_drive",
            "side",
            json!({"set_section":{"diameter_mm":22.,"wall_mm":0.9}}),
        );
        let r = rear(&out);
        assert_eq!(r["stays"]["chain_drive"]["diameter_mm"], 22.);
        assert_ne!(r["stays"]["chain_left"]["diameter_mm"], 22.);
        // The left stay geometry is untouched by drive-side edits.
        let left_before = before["rear_triangle"]["stays"]["chain_left"]["points"].clone();
        let out = s.edit("chainstay_drive", "top", json!({}));
        assert_eq!(
            out["rear_triangle"]["stays"]["chain_left"]["points"],
            left_before
        );
        let out = s.edit("chainstay_left", "top", json!({"set_catalog":{"tube":tube("ZON114OV425133",150.),"diameter_mm":24.,"wall_mm":0.6}}));
        let r = rear(&out);
        assert!(r["stays"]["chain_left"]["catalog_tube"].is_object());
        assert!(r["stays"]["chain_drive"].get("catalog_tube").is_none());
        assert_eq!(
            r["stays"]["chain_drive"]["bends"].as_array().unwrap().len(),
            1
        );
        let left_cut = r["stays"]["chain_left"]["catalog_tube"]["tip_cut_mm"]
            .as_f64()
            .unwrap();
        s.edit("chainstay_drive", "top", json!({"remove":0}));
        let out = s.edit("chainstay_drive", "top", json!({"set_catalog":{"tube":tube("ZON114OV425133",140.),"diameter_mm":24.,"wall_mm":0.6}}));
        let out_rear = &out["rear_triangle"]["stays"];
        assert_eq!(
            out_rear["chain_left"]["catalog_tube"]["tip_cut_mm"]
                .as_f64()
                .unwrap(),
            left_cut
        );
        let out = s.edit(
            "chainstay_drive",
            "top",
            json!({"set_catalog_fit":{"tip_cut_mm":left_cut+2.}}),
        );
        let r = rear(&out);
        assert_eq!(
            r["stays"]["chain_left"]["catalog_tube"]["tip_cut_mm"]
                .as_f64()
                .unwrap(),
            left_cut
        );
        assert_eq!(
            r["stays"]["chain_drive"]["catalog_tube"]["tip_cut_mm"]
                .as_f64()
                .unwrap(),
            left_cut + 2.
        );
        let out = s.edit("chainstay_drive", "top", json!({"set_attachment":{"start_offset_mm":r["stays"]["chain_drive"]["start_offset_mm"],"end_offset_mm":[20.,-1.,0.]}}));
        let r = rear(&out);
        assert_eq!(
            r["stays"]["chain_drive"]["end_offset_mm"],
            json!([20., -1., 0.])
        );
        assert_ne!(
            r["stays"]["chain_left"]["end_offset_mm"],
            json!([20., 1., 0.])
        );
        // Clearances and brake gaps are reported for each side.
        assert!(out["stay_brake_clearance"].is_object());
        for role in ["chain_left", "chain_drive"] {
            assert!(out["rear_triangle"]["clearance"]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["stay_id"] == role));
        }
        // Turning it off keeps the member side and mirrors it onto the other.
        let out = s.edit("chainstay_drive", "side", json!({"set_per_side":false}));
        let r = rear(&out);
        assert!(r.get("chain_stays_per_side").is_none());
        assert!(mirrored(&r, "chain"));
        assert_eq!(
            r["stays"]["chain_left"]["catalog_tube"]["tip_cut_mm"]
                .as_f64()
                .unwrap(),
            left_cut + 2.
        );
        assert_eq!(
            r["stays"]["chain_left"]["end_offset_mm"],
            json!([20., 1., 0.])
        );
        assert_eq!(out["stay_sides"]["chain"]["per_side"], false);
    }

    #[test]
    fn a_document_with_different_sides_opens_per_side_and_stays_unchanged() {
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        doc["rear_triangle"]["stays"]["seat_drive"]["diameter_mm"] = json!(18.);
        let res = res();
        let preview = super::super::preview(&doc, "side", &res).unwrap();
        assert_eq!(
            preview["stay_sides"]["seat"],
            json!({"per_side":true,"declared":false,"mirrored":false})
        );
        assert_eq!(preview["stay_sides"]["chain"]["per_side"], false);
        let mut s = Session::new(doc.clone());
        let out = s.edit(
            "seatstay_left",
            "side",
            json!({"set_section":{"diameter_mm":15.,"wall_mm":0.7}}),
        );
        let r = rear(&out);
        assert_eq!(r["stays"]["seat_drive"]["diameter_mm"], 18.);
        assert_eq!(r["stays"]["seat_left"]["diameter_mm"], 15.);
        // An explicit link still overrides the derived state for one edit.
        let out = s.edit("seatstay_left", "side", json!({"link_stays":true}));
        let r = rear(&out);
        assert_eq!(
            r["stays"]["seat_drive"]["bends"].as_array().unwrap().len(),
            1
        );
    }

    #[test]
    fn side_view_bend_drags_follow_the_option() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-hosted-joint-study.json"
        ))
        .unwrap();
        for per_side in [false, true] {
            let mut s = Session::new(doc.clone());
            if per_side {
                s.edit("chainstay_drive", "side", json!({"set_per_side":true}));
            }
            let out = s.edit("chainstay_drive", "side", json!({}));
            let id = "bend:chainstay_drive:0";
            let xy = &out["drawing_nodes"][id]["xy"];
            let drag = json!({"document":s.doc,"view":"side","values":s.values,"node":id,
                "target":[n(&xy[0])+5.,n(&xy[1])+4.]});
            let moved = crate::direct_edit::preview(&drag, &s.res).unwrap();
            let r = rear(&moved);
            assert_ne!(
                r["stays"]["chain_drive"]["bends"],
                rear(&out)["stays"]["chain_drive"]["bends"]
            );
            assert_eq!(mirrored(&r, "chain"), !per_side, "per side {per_side}");
        }
    }

    /// Dedacciai pair-axis partial rows (#165) follow "different stays per
    /// side" (#136/#137): each side gets its own row and rotation, linked
    /// sides stay mirrored, and turning the option off copies the chosen side.
    #[test]
    fn pair_axis_catalogue_stays_follow_the_per_side_option() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let row = |code: &str| {
            let row = catalog["bent_stays"]["records"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["code"] == code)
                .unwrap()
                .clone();
            assert!(row["length_mm"].is_null());
            let source = format!(
                "{} p. {}",
                row["source_id"].as_str().unwrap(),
                row["bend_page"]
            );
            json!({"set_catalog":{"tube":{"code":code,"source":source,"stock_length_mm":null,
                "pair_axis":row["pair_axis"]},"diameter_mm":row["od_mm"],"wall_mm":row["wall_mm"]}})
        };
        let stays = |out: &Value| rear(out)["stays"].clone();

        // Linked: one edit reaches both stays, mirrored, rotation included.
        let mut s = Session::new(doc.clone());
        s.edit("seatstay_drive", "side", row("MPV160B207"));
        let out = s.edit(
            "seatstay_left",
            "side",
            json!({"set_catalog_fit":{"plane_deg":90.}}),
        );
        let r = rear(&out);
        assert_eq!(r["stays"]["seat_drive"]["catalog_tube"]["plane_deg"], 90.);
        assert!(mirrored(&r, "seat"));
        let report = &out["rear_triangle"]["stays"]["seat_left"]["catalog_tube"];
        assert_eq!(report["angle_reference"], "pair_axis");
        assert!(report["stock_length_mm"].is_null() && report["tip_cut_mm"].is_null());

        // Per side: each side has its own row and rotation.
        let mut s = Session::new(doc);
        s.edit("seatstay_drive", "side", json!({"set_per_side":true}));
        let out = s.edit("seatstay_drive", "side", row("MPV160B207"));
        assert_eq!(
            stays(&out)["seat_drive"]["catalog_tube"]["code"],
            "MPV160B207"
        );
        assert!(stays(&out)["seat_left"].get("catalog_tube").is_none());
        let out = s.edit(
            "seatstay_drive",
            "seat_plan",
            json!({"set_catalog_fit":{"plane_deg":90.}}),
        );
        assert_eq!(stays(&out)["seat_drive"]["catalog_tube"]["plane_deg"], 90.);
        assert!(stays(&out)["seat_left"].get("catalog_tube").is_none());
        let out = s.edit("seatstay_left", "side", row("MPV160B206"));
        let r = stays(&out);
        assert_eq!(r["seat_left"]["catalog_tube"]["code"], "MPV160B206");
        assert_eq!(r["seat_drive"]["catalog_tube"]["code"], "MPV160B207");
        assert_eq!(r["seat_drive"]["catalog_tube"]["plane_deg"], 90.);
        let solved = &out["rear_triangle"]["stays"];
        assert_ne!(
            solved["seat_left"]["length_mm"],
            solved["seat_drive"]["length_mm"]
        );
        assert_eq!(out["stay_sides"]["seat"]["per_side"], true);
        assert_eq!(out["stay_sides"]["seat"]["mirrored"], false);

        // Off from the drive side: its row and rotation are copied, mirrored.
        let out = s.edit("seatstay_drive", "side", json!({"set_per_side":false}));
        let r = rear(&out);
        assert!(mirrored(&r, "seat"));
        assert_eq!(
            r["stays"]["seat_left"]["catalog_tube"]["code"],
            "MPV160B207"
        );
        assert_eq!(r["stays"]["seat_left"]["catalog_tube"]["plane_deg"], 90.);
        assert!(r.get("seat_stays_per_side").is_none());
    }

    #[test]
    fn implicit_stays_are_adopted_when_the_option_is_turned_on() {
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/rear_clearance_assumed_29.json"
        ))
        .unwrap();
        for path in ["/frame/geometry", "/geometry"] {
            if let Some(object) = doc.pointer_mut(path).and_then(Value::as_object_mut) {
                object.remove("rear_triangle");
            }
        }
        let mut s = Session::new(doc.clone());
        let off = s.edit("seatstay_drive", "side", json!({"set_per_side":false}));
        assert!(rear(&off).is_null());
        let on = s.edit("seatstay_drive", "side", json!({"set_per_side":true}));
        let r = rear(&on);
        assert_eq!(r["seat_stays_per_side"], true);
        assert!(mirrored(&r, "seat") && mirrored(&r, "chain"));
    }

    fn published_row(code: &str) -> Value {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let row = catalog["bent_stays"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["code"] == code)
            .unwrap()
            .clone();
        let source = format!(
            "{} p. {}",
            row["source_id"].as_str().unwrap(),
            row["bend_page"]
        );
        let mut tube = json!({"code":code,"source":source,"stock_length_mm":row["length_mm"]});
        if row["pair_axis"].is_object() {
            tube["pair_axis"] = row["pair_axis"].clone();
        } else {
            tube["bends"] = row["bends"].clone();
        }
        json!({"set_catalog":{"tube":tube,"diameter_mm":row["od_mm"],"wall_mm":row["wall_mm"],
            "published":row}})
    }

    /// Both Dedacciai ovals (#166) resolve their printed 30 × 16 mm section
    /// with the side axis drawn vertical, tapered from Ø12.5 mm over 270 mm.
    #[test]
    fn dedacciai_ovals_apply_their_published_section() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        // The MPO240C2022 bends do not fit this fixture's stays; its
        // published section is the same as MPO240C2024's.
        let section = |code| {
            bikecraft_core::stay_section::published(
                &published_row(code)["set_catalog"]["published"],
            )
            .unwrap()
            .1
            .unwrap()
            .stations
        };
        assert_eq!(section("MPO240C2022"), section("MPO240C2024"));
        {
            let mut s = Session::new(doc.clone());
            let out = s.edit("chainstay_drive", "side", published_row("MPO240C2024"));
            let declared = &rear(&out)["stays"]["chain_left"];
            assert_eq!(declared["diameter_mm"], 30.);
            assert_eq!(
                declared["section"],
                json!({"stations":[{"from_tip_mm":0.,"side_mm":12.5,"plan_mm":12.5},
                    {"from_tip_mm":270.,"side_mm":30.,"plan_mm":16.}],
                    "source":"dedacciai-steel-2025 p. 11"})
            );
            let stay = &out["rear_triangle"]["stays"]["chain_left"];
            let profile = &stay["section_profile"];
            assert_eq!(profile["kind"], "oval");
            assert_eq!(profile["assumed"], json!([]));
            assert_eq!(profile["start_section_mm"], json!([30., 16.]));
            // The joint end is oval; the dropout end tapers towards the tip.
            let first = &stay["sections"][0];
            assert_eq!(first["section"]["width_mm"], 30.);
            let u = p(&first["axis_u"]);
            assert!(u[2].abs() > 0.95, "side axis vertical: {u:?}");
            let last = stay["sections"].as_array().unwrap().last().unwrap();
            assert!(last["section"]["width_mm"].as_f64().unwrap() < 30.);
            // The left stay mirrors the drive stay's profile.
            assert!(mirrored(&rear(&out), "chain"));
        }
    }

    /// Columbus ovals print the round OD and the oval separately; the model
    /// applies the oval and declares orientation, transition and extent
    /// assumed. Round tapers apply exactly as printed.
    #[test]
    fn columbus_sections_declare_unpublished_properties() {
        let (_, section) = bikecraft_core::stay_section::published(
            &published_row("ZON114OV425133")["set_catalog"]["published"],
        )
        .unwrap();
        let section = section.unwrap();
        assert_eq!(section.assumed, ["orientation", "transition", "extent"]);
        assert_eq!(section.stations.len(), 2);
        assert_eq!(section.stations[1].side_mm, 30.);
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        for row in catalog["bent_stays"]["records"].as_array().unwrap() {
            let (diameter, section) = bikecraft_core::stay_section::published(row).unwrap();
            assert!(diameter > 0.);
            if let Some(section) = section {
                section.validate(row["wall_mm"].as_f64().unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn non_stay_members_refuse_stay_only_edits() {
        let res = res();
        let doc = bikecraft_core::projects::new("road", None, &res).unwrap();
        let c = &super::super::preview(&doc, "side", &res).unwrap()["controls"];
        let values = json!({"reach":c["reach"],"stack":c["stack"],"chainstay":c["chainstay"],"bb_drop":c["bb_drop"]});
        let cases = [
            ("set_section", json!({"diameter_mm":28.6,"wall_mm":0.8})),
            ("set_per_side", json!(true)),
            ("set_deformations", json!([])),
            ("set_catalog_fit", json!({"tip_cut_mm":10.})),
        ];
        let mut accepted = Vec::new();
        for (key, value) in cases {
            let mut input =
                json!({"document":doc,"view":"side","member":"seat_tube","values":values});
            input[key] = value;
            match change(&input, &res) {
                Ok(out) => accepted.push(format!(
                    "{key} (seat_bend_offset={})",
                    out["document"]["geometry"]["seat_bend_offset"]
                )),
                Err(err) => assert!(err.message.contains("apply to stays"), "{key}: {err:?}"),
            }
        }
        assert!(accepted.is_empty(), "non-stay edits accepted: {accepted:?}");
    }
}
