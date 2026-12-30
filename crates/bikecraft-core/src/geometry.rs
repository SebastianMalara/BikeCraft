use crate::{
    catalog::{trimmed_profile, tube_volume},
    models::FrameSpec,
    CoreError, CoreResult, Resources,
};
use serde_json::{json, Value};
type P = [f64; 3];
pub(crate) fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn scale(a: P, s: f64) -> P {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(crate) fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
pub(crate) fn unit(a: P) -> CoreResult<P> {
    let n = norm(a);
    if !n.is_finite() || n < 1e-12 {
        return Err(CoreError::geometry("Degenerate path"));
    }
    Ok(scale(a, 1. / n))
}
pub(crate) fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn rounded_path(points: [P; 3], preferred: f64) -> CoreResult<Value> {
    let [start, corner, end] = points;
    let incoming = unit(sub(corner, start))?;
    let outgoing = unit(sub(end, corner))?;
    let normal = cross(incoming, outgoing);
    if norm(normal) < 1e-8 {
        return Ok(json!({"points":points,"samples":points,"radius":null}));
    }
    let normal = unit(normal)?;
    let angle = norm(cross(incoming, outgoing)).atan2(dot(incoming, outgoing));
    let half = (angle / 2.).tan();
    let radius = preferred.min(0.45 * norm(sub(corner, start)).min(norm(sub(end, corner))) / half);
    let tangent = radius * half;
    let entry = sub(corner, scale(incoming, tangent));
    let exit = add(corner, scale(outgoing, tangent));
    let centre = add(entry, scale(cross(normal, incoming), radius));
    let radial = sub(entry, centre);
    let mut samples = vec![start, entry];
    for i in 1..16 {
        let a = angle * i as f64 / 16.;
        samples.push(add(
            centre,
            add(scale(radial, a.cos()), scale(incoming, radius * a.sin())),
        ));
    }
    samples.extend([exit, end]);
    Ok(json!({"points":points,"samples":samples,"radius":radius}))
}
pub(crate) fn seat_points(spec: &FrameSpec) -> (P, P) {
    let sa = spec.seat_angle.to_radians();
    let st = [
        -spec.seat_length * sa.cos(),
        0.,
        spec.seat_length * sa.sin(),
    ];
    let bend = [
        -spec.seat_bend_height / sa.tan() + spec.seat_bend_offset,
        0.,
        spec.seat_bend_height,
    ];
    (st, bend)
}

/// Position and upward direction used by the saddle-fit model. This is a
/// datum, not evidence that a seatpost can be inserted into a physical tube.
pub(crate) fn seat_fit_datum(spec: &FrameSpec) -> CoreResult<(P, P)> {
    let (top, bend) = seat_points(spec);
    let corner = match spec.tube_overrides.get("seat_tube") {
        Some(tube) => crate::tubing::end_corner([0.; 3], top, &tube.bends)?,
        None => bend,
    };
    let leg = sub(top, corner);
    let length = norm(leg);
    if !length.is_finite() || length <= 1e-9 {
        return Err(CoreError::geometry("Invalid upper seat-tube tangent"));
    }
    Ok((top, scale(leg, 1. / length)))
}

pub fn top_seat_joint(spec: &FrameSpec) -> CoreResult<P> {
    seat_joint(
        spec,
        spec.seat_joint_inset,
        "Seat joint inset",
        "seat_joint_inset",
        0.,
    )
}

pub fn seat_stay_joint(spec: &FrameSpec) -> CoreResult<P> {
    seat_joint(
        spec,
        spec.seat_joint_inset + spec.seat_stay_drop,
        "Seat stay drop",
        "seat_stay_drop",
        spec.seat_joint_inset,
    )
}

fn seat_joint(
    spec: &FrameSpec,
    inset: f64,
    label: &str,
    field: &'static str,
    taken: f64,
) -> CoreResult<P> {
    let (cap, bend) = seat_points(spec);
    if inset == 0. {
        return Ok(cap);
    }
    let bb = [0.; 3];
    let start = if let Some(custom) = spec.tube_overrides.get("seat_tube") {
        crate::tubing::terminal_start(custom, bb, cap)?
    } else {
        let path = rounded_path([bb, bend, cap], 80.)?;
        let samples = path["samples"]
            .as_array()
            .expect("rounded path has samples");
        if path["radius"].is_null() {
            bb
        } else {
            serde_json::from_value(samples[samples.len() - 2].clone())
                .expect("rounded path samples are points")
        }
    };
    let tangent = sub(cap, start);
    if inset >= norm(tangent) {
        return Err(CoreError::geometry(format!(
            "{label} must keep the joint on the upper straight section of the seat tube"
        ))
        .limit("below", field, norm(tangent) - taken)
        // The stay's joint is measured from the seat joint's; the other way round not.
        .against(if field == "seat_stay_drop" {
            "seat_joint_inset"
        } else {
            "seat_stay_drop"
        }));
    }
    Ok(sub(cap, scale(unit(tangent)?, inset)))
}

/// The cargo rider member is material topology. Keep its saved attachment below
/// the collar, preserving lower or manually repositioned attachment stations.
pub(crate) fn follow_cargo_clamp(g: &mut Value, previous: Option<&Value>) {
    let tandem = previous.is_some() && g["tandem_variant"].is_string();
    if !tandem && !g["front_cargo"].is_object() && !g["longtail"].is_object() {
        return;
    }
    let station = |g: &Value| -> Option<f64> {
        Some(1. - g["seat_joint_inset"].as_f64()? / g["seat_length"].as_f64()?)
    };
    let Some(limit) = station(g) else {
        return;
    };
    if let Some(stays) = g
        .get_mut("rear_triangle")
        .and_then(|r| r.get_mut("stays"))
        .and_then(Value::as_object_mut)
    {
        for (key, stay) in stays {
            if !key.starts_with("seat_") || stay["start_at_seat_stay_joint"] == true {
                continue;
            }
            let host = &mut stay["start_host"];
            if host["tube"] == "seat_tube" && host["fraction"].as_f64().is_some_and(|v| v > limit) {
                host["fraction"] = json!(limit);
            }
        }
    }
    let old = previous.and_then(station);
    if let Some(tubes) = g
        .get_mut("topology")
        .and_then(|t| t.get_mut("extra_tubes"))
        .and_then(Value::as_array_mut)
    {
        for tube in tubes {
            if tandem && tube["id"] != "stoker-upper" {
                continue;
            }
            for end in ["start", "end"] {
                if tube[end]["tube"] != "seat_tube" {
                    continue;
                }
                if let Some(fraction) = tube[end]["fraction"].as_f64() {
                    if fraction > limit || old.is_some_and(|v| (fraction - v).abs() < 1e-9) {
                        tube[end]["fraction"] = json!(limit);
                    }
                }
            }
        }
    }
}

/// When a clamp allowance is introduced or edited, move only conflicting
/// seatstay attachments. Store the adjusted attachment in the document so CAD,
/// host fractions, the drawing and subsequent edits all see the same joint.
pub(crate) fn reserve_seat_stays(spec: &mut FrameSpec) -> CoreResult<()> {
    if spec.rear_triangle.is_none()
        || spec.topology.as_ref().is_some_and(|t| t.omit_seat_tube)
        || spec.seat_joint_inset == 0.
    {
        return Ok(());
    }
    let (_, axis) = seat_fit_datum(spec)?;
    for (key, stay) in &mut spec.rear_triangle.as_mut().unwrap().stays {
        if !key.starts_with("seat_") || stay.start_at_seat_stay_joint {
            continue;
        }
        if let Some(host) = &mut stay.start_host {
            if host.tube == "seat_tube" {
                // The chord is a lower bound on developed length for a bent host.
                host.fraction = host
                    .fraction
                    .min(1. - spec.seat_joint_inset / spec.seat_length);
            }
        } else {
            let excess = spec.seat_joint_inset + dot(stay.start_offset_mm, axis);
            if excess > 1e-8 {
                stay.start_offset_mm = sub(stay.start_offset_mm, scale(axis, excess));
            }
        }
    }
    Ok(())
}

pub fn hold_legacy_seat_stays(
    spec: &FrameSpec,
    geometry: &Value,
    new_inset: f64,
) -> CoreResult<Option<crate::rear_triangle::RearTriangle>> {
    let Some(mut rear) = spec.rear_triangle.clone() else {
        return Ok(None);
    };
    let travel = new_inset - spec.seat_joint_inset;
    let (_, axis) = seat_fit_datum(spec)?;
    let mut changed = false;
    for (role, stay) in &mut rear.stays {
        if !role.starts_with("seat_") || stay.start_at_seat_stay_joint {
            continue;
        }
        if let Some(host) = &mut stay.start_host {
            if host.tube != "seat_tube" {
                continue;
            }
            let seat =
                crate::accessories::Host::for_tube("seat_tube", geometry, spec, &Value::Null)?;
            host.fraction -= travel / seat.length();
            if !(0. ..=1.).contains(&host.fraction) {
                return Err(CoreError::geometry(
                    "Seat stay reference would leave its host",
                ));
            }
        } else {
            stay.start_offset_mm = sub(stay.start_offset_mm, scale(axis, travel));
        }
        changed = true;
    }
    Ok(changed.then_some(rear))
}

/// Intersect the parallel offset of the down-tube chord with the head axis
/// and the seat centreline. Positive joint offsets move upward along each host.
fn step_through_joints(
    spec: &FrameSpec,
    resources: &Resources,
    layout: &crate::topology::StepThrough,
    down: P,
    head_bottom: P,
    head_axis: P,
    seat_frame: &Value,
) -> CoreResult<(P, P)> {
    let od = if let Some(stock) = spec.tube_overrides.get("top_tube") {
        stock
            .stations
            .first()
            .map(|s| s.height_mm)
            .or_else(|| stock.centreline_stations.first().map(|s| s.height_mm))
            .ok_or_else(|| {
                CoreError::validation("Give a tube either stock stations or centreline stations")
            })?
    } else {
        crate::parts::stock(Some(&spec.parts_used), &spec.top_tube.code, resources)?.od
    };
    let axis = unit(down)?;
    let normal = [-axis[2], 0., axis[0]];
    let spacing = layout.spacing_diameters * od;
    let along_head =
        (spacing - dot(normal, head_bottom)) / dot(normal, head_axis) + layout.head_offset_mm;
    let error = || {
        CoreError::new(
            "geometry_error",
            "/payload/changes/topology/step_through",
            "Step-through joints must lie on the head and seat tubes, above the down tube",
        )
    };
    if !(0. ..=spec.head_length).contains(&along_head) {
        return Err(error());
    }
    let head = add(head_bottom, scale(head_axis, along_head));
    let seat = crate::accessories::Host::for_tube("seat_tube", seat_frame, spec, &Value::Null)?;
    let (mut lower, mut upper) = (0., seat.length());
    if dot(normal, seat.sample(upper)?.origin) < spacing {
        return Err(error());
    }
    for _ in 0..44 {
        let middle = (lower + upper) / 2.;
        if dot(normal, seat.sample(middle)?.origin) < spacing {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    let along_seat = (lower + upper) / 2. + layout.seat_offset_mm;
    if !(0. ..=seat.length()).contains(&along_seat) {
        return Err(error());
    }
    let seat = seat.sample(along_seat)?.origin;
    if dot(normal, seat).min(dot(normal, head)) <= 0. {
        return Err(error());
    }
    Ok((head, seat))
}

pub fn solve(spec: &FrameSpec, resources: &Resources) -> CoreResult<Value> {
    solve_with_seat_policy(spec, resources, false, true)
}

/// The frame under a Long-tail deck study: the study brings its own deck and
/// reports its own gap, so the frame's deck is not judged.
pub(crate) fn solve_for_deck_study(spec: &FrameSpec, resources: &Resources) -> CoreResult<Value> {
    solve_with_seat_policy(spec, resources, false, false)
}

/// The connectivity report may inspect a frame whose seat tube is a datum
/// only. Every ordinary geometry channel must use `solve` and reject it.
pub fn solve_connectivity(spec: &FrameSpec, resources: &Resources) -> CoreResult<Value> {
    solve_with_seat_policy(spec, resources, true, true)
}

fn solve_with_seat_policy(
    spec: &FrameSpec,
    resources: &Resources,
    allow_seatless: bool,
    judge_deck: bool,
) -> CoreResult<Value> {
    spec.validate()?;
    if !allow_seatless
        && spec
            .topology
            .as_ref()
            .is_some_and(|topology| topology.omit_seat_tube)
    {
        return Err(CoreError::new(
            "validation_error",
            "/payload/document/geometry/topology/omit_seat_tube",
            "Seat-tube-less topology is supported only by frame.connectivity and project.connectivity",
        ));
    }
    let ha = spec.head_angle.to_radians();
    let u = [-ha.cos(), 0., ha.sin()];
    let f = [ha.sin(), 0., ha.cos()];
    let ht = [spec.reach, 0., spec.stack];
    let hb = sub(ht, scale(u, spec.head_length));
    let (st, bend) = seat_points(spec);
    let bb = [0., 0., 0.];
    let rear = [
        -(spec.chainstay.powi(2) - spec.bb_drop.powi(2)).sqrt(),
        0.,
        spec.bb_drop,
    ];
    let crown = sub(hb, scale(u, spec.lower_headset_stack));
    let axle = add(
        sub(
            crown,
            scale(
                u,
                (spec.fork_length.powi(2) - spec.fork_offset.powi(2)).sqrt(),
            ),
        ),
        scale(f, spec.fork_offset),
    );
    let down = add(hb, scale(u, spec.down_joint_inset));
    let nominal_top_seat = top_seat_joint(spec)?;
    let stay_seat = if spec.seat_stay_drop == 0. {
        nominal_top_seat
    } else {
        seat_stay_joint(spec)?
    };
    let mut tubes = serde_json::Map::new();
    let mut tubing = serde_json::Map::new();
    let mut seat = rounded_path([bb, bend, st], 80.)?;
    let mut seat_path = json!([bb, bend, st]);
    if let Some(custom_spec) = spec.tube_overrides.get("seat_tube") {
        let custom = crate::tubing::resolve(custom_spec, bb, st)?;
        seat_path = custom["path"]["points"].clone();
        let samples: Vec<Value> = custom["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["origin_mm"].clone())
            .collect();
        seat = json!({"points":seat_path,"samples":samples,"radius":null});
        tubing.insert("seat_tube".into(), custom);
    }
    let step_through = spec.topology.as_ref().and_then(|t| t.step_through.as_ref());
    let (top, top_seat) = match step_through.filter(|_| spec.has_top_tube()) {
        Some(layout) => {
            let seat_frame =
                json!({"points":{"bb":bb,"seat_top":st},"seat_curve":seat,"tubing":tubing});
            step_through_joints(spec, resources, layout, down, hb, u, &seat_frame)?
        }
        None => (sub(ht, scale(u, spec.top_joint_inset)), nominal_top_seat),
    };
    for (name, start, end, assignment) in [
        ("top_tube", top_seat, top, &spec.top_tube),
        ("down_tube", bb, down, &spec.down_tube),
    ] {
        if (name == "top_tube" && !spec.has_top_tube())
            || (name == "down_tube" && !spec.has_down_tube())
        {
            continue;
        }
        let length = norm(sub(end, start));
        if let Some(override_tube) = spec.tube_overrides.get(name) {
            let custom = crate::tubing::resolve(override_tube, start, end)?;
            let profile: Vec<Value> = custom["stations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| json!([v["s_mm"], v["section"]["wall_mm"]]))
                .collect();
            let stock = json!({"code":"CUSTOM","family":"user-defined","od":custom["stations"][0]["section"]["height_mm"],"length":if override_tube.on_centreline() { custom["path"]["length_mm"].clone() } else { json!(override_tube.stock_length_mm) },"source_id":custom["source"]});
            tubes.insert(name.into(),json!({"start":start,"end":end,"length":length,"stock":stock,"profile":profile,"volume_mm3":custom["volume_mm3"],"trim_start":custom["trim_start_mm"],"trim_end":custom["trim_end_mm"]}));
            tubing.insert(name.into(), custom);
        } else {
            let stock = crate::parts::stock(Some(&spec.parts_used), &assignment.code, resources)?;
            let profile =
                trimmed_profile(&stock, length, assignment.trim_start, assignment.reverse)
                    .map_err(|mut err| {
                        let end = assignment.trim_start + length;
                        if err.message == "Tube stock is too short for this cut"
                            && stock.length.is_finite()
                            && end.is_finite()
                        {
                            let shown = crate::parts::tube_display_name(&spec.parts_used, &stock.code);
                            let trim = if assignment.trim_start > 0. { "trim" } else { "" };
                            err.refusal = Some(Box::new(crate::Refusal {
                                rule: "stock_short",
                                names: [name, "", ""],
                                nums: [Some(stock.length), Some(end)],
                                words: Some(Box::new([shown, trim.into()])),
                                unit: "mm",
                                whole: false,
                                sprocket: None,
                            }));
                        }
                        err
                    })?;
            let volume = tube_volume(&stock, &profile)?;
            tubes.insert(name.into(),json!({"start":start,"end":end,"length":length,"stock":stock,"profile":profile,"volume_mm3":volume,"trim_start":assignment.trim_start,"trim_end":stock.length-length-assignment.trim_start}));
        }
    }
    let rf = spec.front_bsd / 2. + spec.front_tire_height;
    let rr = spec.rear_bsd / 2. + spec.rear_tire_height;
    let pose = crate::ground::GroundPose::solve(axle, rear, rf, rr)?;
    let theta = pose.pitch;
    let ground_xz = |point| {
        let [x, _, z] = pose.place(point);
        [x, z]
    };
    let rear_ground = ground_xz(rear);
    let front_ground = ground_xz(axle);
    let ground_z = rear_ground[1] - rr;
    let [steering_x, _, steering_z] = pose.place(u);
    let head_ground = ground_xz(ht);
    let trail = if steering_z.abs() < 1e-12 {
        None
    } else {
        Some(
            head_ground[0] + steering_x * (ground_z - head_ground[1]) / steering_z
                - front_ground[0],
        )
    };
    let standover = if spec.has_top_tube() {
        let start_ground = ground_xz(top_seat);
        let end_ground = ground_xz(top);
        let (tube_dx, tube_dz) = (
            end_ground[0] - start_ground[0],
            end_ground[1] - start_ground[1],
        );
        let tube_length = tube_dx.hypot(tube_dz);
        let mut standover = (start_ground[1] + end_ground[1]) / 2. - ground_z
            + tubes["top_tube"]["stock"]["od"].as_f64().unwrap() / 2. * tube_dx.abs() / tube_length;
        if let Some(custom) = tubing.get("top_tube") {
            let midpoint = custom["path"]["length_mm"].as_f64().unwrap() / 2.;
            let section = custom["sections"]
                .as_array()
                .unwrap()
                .iter()
                .min_by(|a, b| {
                    (a["s_mm"].as_f64().unwrap() - midpoint)
                        .abs()
                        .total_cmp(&(b["s_mm"].as_f64().unwrap() - midpoint).abs())
                })
                .unwrap();
            let vector = |v: &Value| -> [f64; 3] {
                [
                    v[0].as_f64().unwrap(),
                    v[1].as_f64().unwrap(),
                    v[2].as_f64().unwrap(),
                ]
            };
            let vertical = |p: P| pose.place(p)[2];
            let u = vertical(vector(&section["axis_u"]));
            let v = vertical(vector(&section["axis_v"]));
            let support = section["section"]["outer"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p[0].as_f64().unwrap() * u + p[1].as_f64().unwrap() * v)
                .fold(f64::NEG_INFINITY, f64::max);
            standover = vertical(vector(&section["origin_mm"])) - ground_z + support;
        }
        Some(standover)
    } else {
        None
    };
    let ground_metrics = json!({"bb_height_mm":-ground_z,"standover_mm":standover,"trail_mm":trail,
        "effective_seat_angle_deg":spec.seat_angle-theta.to_degrees(),
        "reach_mm":head_ground[0], "stack_mm":head_ground[1], "bb_drop_mm":rear_ground[1],
        "wheelbase_mm":front_ground[0]-rear_ground[0],
        "effective_head_angle_deg":steering_z.atan2(-steering_x).to_degrees(),
        "front_center_ground_mm":front_ground[0],"rear_center_ground_mm":-rear_ground[0]});
    let mut stays = serde_json::Map::new();
    for (side, sign) in [("Left", 1.), ("Drive", -1.)] {
        let start = [-15., sign * (spec.bb_width / 2. - 8.), 0.];
        let end = [rear[0], sign * spec.rear_old / 2., rear[2]];
        let path = if spec.chainstay_layout == "tubular" {
            let flare = (spec.rear_tire_width.unwrap_or(50.) / 2. + 16.).max(start[1].abs() + 8.);
            let corner = [-0.27 * rear[0].abs(), sign * flare, rear[2] * 0.23];
            rounded_path([start, corner, end], 100.)?
        } else {
            let p = if side == "Drive" {
                vec![start, [-105., -48., 18.], end]
            } else {
                vec![start, end]
            };
            json!({"points":p,"samples":p,"radius":null})
        };
        stays.insert(side.into(), path);
    }
    // Construction proxies describe study envelopes, not qualified frame parts.
    let mut seatstays = serde_json::Map::new();
    for (side, sign) in [("Left", 1.), ("Drive", -1.)] {
        seatstays.insert(
            side.into(),
            json!({"start": [stay_seat[0], sign*spec.seat_od/2., stay_seat[2]],
            "end": [rear[0], sign*spec.rear_old/2., rear[2]], "od":16., "wall":0.8}),
        );
    }
    let proxies = json!({"seatstays":seatstays,"chainstay":{"od":19.,"wall":0.9},
        "legacy_yoke":{"diameter":18.},"bb_default_wall":2.,"seat_straight_radius_parameter":80.});
    let mut warnings = vec!["Any Columbus catalog assignment is illustrative, not Nordest OEM identification.","Seat bend, stay profiles, shell and tube junction insets are study dimensions. Tire and drivetrain clearance has not been verified.","Fork/headset/tire setup differs from Nordest nominal geometry; ground pitch is reported separately.","Fork length is interpreted as crown-to-axle straight distance; verify against a dimensioned drawing before fit decisions.","Butt transition interpolation is linear; actual mandrel profile is not specified."];
    if spec.source_id.starts_with("metal_") {
        warnings[0] = "Tube assignments are nominal study stock.";
        warnings[2] =
            "The nominal fork, headset and tyres set the ground reference for this study.";
    }
    let mut result = json!({"coordinates":"BB origin; X forward, Y left, Z up; millimetres","points":{"bb":bb,"head_top":ht,"head_bottom":hb,"seat_top":st,"seat_bend":bend,"rear_axle":rear,"fork_crown":crown,"front_axle":axle,"top_head_joint":top,"down_head_joint":down},"steering_axis":u,"tubes":tubes,"seat_path":seat_path,"seat_curve":seat,"chainstay_paths":stays,"study_proxies":proxies,"wheelbase_frame_coordinates":axle[0]-rear[0],"ground_pitch_deg":theta.to_degrees(),"ground_metrics":ground_metrics,"warnings":warnings});
    if !spec.topology.as_ref().is_some_and(|t| t.omit_seat_tube) {
        result["points"]["seat_stay_joint"] = json!(stay_seat);
    }
    let (fit_origin, fit_axis) = seat_fit_datum(spec)?;
    result["seat_fit_datum"] =
        json!({"origin_mm":fit_origin,"axis":fit_axis,"basis":"seat_parameters"});
    let custom_seat = tubing.get("seat_tube");
    for (key, sleeve, lower) in [
        ("seat_sleeve", &spec.seat_sleeve, false),
        ("seat_sleeve_lower", &spec.seat_sleeve_lower, true),
    ] {
        if let Some(sleeve) = sleeve {
            result[key] = sleeve.resolve(
                &result["seat_curve"],
                custom_seat,
                spec.seat_od,
                (rear, rr),
                lower,
            )?;
        }
    }
    if let (Some(upper), Some(lower)) = (&spec.seat_sleeve, &spec.seat_sleeve_lower) {
        let straight = custom_seat.map_or(result["seat_curve"]["radius"].is_null(), |tube| {
            tube["path"]["segments"].as_array().unwrap().len() == 1
        });
        if straight
            && upper.setback_mm + upper.length_mm + lower.setback_mm + lower.length_mm
                > norm(sub(st, bb)) + 1e-8
        {
            return Err(CoreError::geometry(
                "Seat sleeves overlap on the straight seat tube",
            ));
        }
    }
    if !tubing.is_empty() {
        result["tubing"] = Value::Object(tubing);
    }
    if !spec.has_down_tube() {
        result["theoretical_datums"] = json!(["down_head_joint"]);
    }
    if !spec.has_top_tube() || step_through.is_some() {
        result["points"]["top_seat_joint"] = json!(top_seat);
    }
    if let Some(custom) = &spec.rear_triangle {
        // Start hosts are modeled members that do not depend on the rear triangle itself.
        let axes = match (
            &spec.topology,
            custom.stays.values().any(|s| s.start_host.is_some()),
        ) {
            (Some(topology), true) => topology.independent_axes(&result, spec)?,
            _ => Default::default(),
        };
        let hosts = |tube: &str, fraction: f64| {
            resolve_stay_host_point(tube, fraction, &result, spec, &axes)
        };
        let rear_result = crate::rear_triangle::resolve(
            custom,
            bb,
            add(st, sub(stay_seat, nominal_top_seat)),
            stay_seat,
            rear,
            spec.rear_old,
            &hosts,
        )?;
        for (role, stay) in custom
            .stays
            .iter()
            .filter(|(role, _)| role.starts_with("seat_"))
        {
            if stay.start_at_seat_stay_joint
                || (spec.seat_stay_drop > 0.
                    && stay
                        .start_host
                        .as_ref()
                        .is_none_or(|host| host.tube == "seat_tube"))
            {
                let start = crate::interfaces::vector(&rear_result["stays"][role]["start_mm"])?;
                if dot(sub(st, start), fit_axis) + 1e-8 < spec.seat_joint_inset {
                    return Err(CoreError::geometry(
                        "Seat stay attachment enters the seat tube clamp allowance",
                    ));
                }
            }
        }
        result["rear_triangle"] = rear_result;
        // Catalogue stays: flag bends inside the dropout plate or the joint
        // cylinder (BB shell for chain stays, seat tube for seat stays).
        let dropouts = result["rear_triangle"]["dropouts"].clone();
        for role in ["chain_left", "chain_drive", "seat_left", "seat_drive"] {
            let joint = if role.starts_with("chain_") {
                crate::catalog_stay::Joint {
                    point: bb,
                    axis: [0., 1., 0.],
                    radius: spec.bb_od / 2.,
                }
            } else {
                crate::catalog_stay::Joint {
                    point: st,
                    axis: fit_axis,
                    radius: spec.seat_od / 2.,
                }
            };
            if let Some(stay) = result["rear_triangle"]["stays"].get_mut(role) {
                crate::catalog_stay::zone_issues(stay, &dropouts, &joint);
            }
        }
        result["rear_triangle"]["clearance"] =
            crate::rear_clearance::analyze(&result["rear_triangle"], None, None);
        if let Some(plate) = result["rear_triangle"].get_mut("kickstand_plate") {
            plate["clearance"] = crate::rear_clearance::kickstand(plate, None, None, None);
        }
    } else if spec.seat_stay_drop > 0. {
        let stays = crate::rear_triangle::proxy_seat_stays(&result)?;
        let wheel = crate::assembly::Wheel::assumed(
            spec.rear_bsd,
            spec.rear_tire_height,
            spec.rear_tire_width.unwrap_or(50.),
            spec.rear_old,
        )
        .resolve("rear", rear);
        result["proxy_seat_stays"] = json!({
            "clearance":crate::rear_clearance::seat_tire(&stays, &wheel),
            "stays":stays
        });
    }
    if let Some(topology) = &spec.topology {
        if !topology.extra_tubes.is_empty() {
            result["extra_tubes"] = json!(topology.resolve(&result, spec)?);
            crate::workshop::finish_members(spec, &mut result)?;
        }
    }
    // Estimate exposed shaft above the outer envelope where each member meets
    // the seat axis. Include both sides: declared stays may be asymmetric.
    let mut clearance = f64::INFINITY;
    // Each member's own clearance, for the seat slot (#243).
    let mut members: Vec<(String, f64)> = Vec::new();
    let mut measure = |name: &str, start: P, tangent: P, diameter: f64| -> CoreResult<()> {
        let sine = norm(cross(fit_axis, unit(tangent)?));
        let envelope = diameter / (2. * sine.max(1e-9));
        let exposed = dot(sub(st, start), fit_axis) - envelope;
        clearance = clearance.min(exposed);
        members.push((name.to_owned(), exposed));
        Ok(())
    };
    if spec.has_top_tube() {
        let tube = &result["tubes"]["top_tube"];
        let custom = &result["tubing"]["top_tube"]["sections"][0];
        let tangent = if custom.is_object() {
            crate::interfaces::vector(&custom["tangent"])?
        } else {
            sub(top, top_seat)
        };
        measure(
            "top_tube",
            top_seat,
            tangent,
            tube["stock"]["od"].as_f64().unwrap(),
        )?;
    }
    for (role, side) in [("seat_left", "Left"), ("seat_drive", "Drive")] {
        let stay = &result["rear_triangle"]["stays"][role];
        if stay.is_object() {
            let start = crate::interfaces::vector(&stay["start_mm"])?;
            let section = &stay["sections"][0];
            measure(
                role,
                start,
                crate::interfaces::vector(&section["tangent"])?,
                stay["diameter_mm"].as_f64().unwrap(),
            )?;
        } else {
            let stay = &result["study_proxies"]["seatstays"][side];
            let start = crate::interfaces::vector(&stay["start"])?;
            measure(
                role,
                start,
                sub(crate::interfaces::vector(&stay["end"])?, start),
                16.,
            )?;
        }
    }
    if let Some(topology) = spec
        .topology
        .as_ref()
        .filter(|_| spec.front_cargo.is_some() || spec.longtail.is_some())
    {
        for (i, a, b) in topology.seat_connections() {
            let member = &result["extra_tubes"][i];
            let start = crate::interfaces::vector(&member[a])?;
            measure(
                member["id"].as_str().unwrap_or("extra_tube"),
                start,
                sub(crate::interfaces::vector(&member[b])?, start),
                member["diameter_mm"].as_f64().unwrap(),
            )?;
        }
    }
    result["seat_clamp"] = json!({"clearance_mm":clearance,"minimum_mm":15.,
        "insufficient":clearance < 15.});
    if let Some(slot) = &spec.seat_slot {
        if result["tubing"]["seat_tube"].is_object() {
            return Err(CoreError::geometry(
                "The seat slot needs a standard round seat tube",
            ));
        }
        // The straight top segment starts at the bend's exit, or at the BB.
        let samples: Vec<P> =
            serde_json::from_value(result["seat_curve"]["samples"].clone()).unwrap_or_default();
        let from = samples.len().checked_sub(2).map_or(bb, |i| samples[i]);
        let path: f64 = samples.windows(2).map(|w| norm(sub(w[1], w[0]))).sum();
        let path = if path > 0. { path } else { norm(sub(st, bb)) };
        let od = result["tubes"]["seat_tube"]["stock"]["od"]
            .as_f64()
            .unwrap_or(spec.seat_od);
        let sleeve = spec
            .seat_sleeve
            .as_ref()
            .map(|s| [s.setback_mm, s.setback_mm + s.length_mm]);
        result["seat_slot"] = slot.resolve([from, st], path, od, &members, sleeve)?;
    }
    if !spec.gussets.is_empty() {
        result["gussets"] = crate::gusset::resolve(&spec.gussets, &result, spec)?;
    }
    if judge_deck {
        crate::longtail::validate_project_clearance(spec, &result)?;
    }
    result["ground_points"] = Value::Object(
        result["points"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, point)| {
                let point: P = serde_json::from_value(point.clone()).expect("frame datum");
                (name.clone(), json!(pose.place(point)))
            })
            .collect(),
    );
    Ok(result)
}
/// Endpoints of extra tubes already resolved in `geometry`.
fn solved_extra_axes(geometry: &Value) -> CoreResult<std::collections::BTreeMap<String, (P, P)>> {
    geometry["extra_tubes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let id = t["id"]
                .as_str()
                .ok_or_else(|| CoreError::geometry("Missing extra tube id"))?
                .to_owned();
            Ok((
                id,
                (
                    crate::interfaces::vector(&t["start"])?,
                    crate::interfaces::vector(&t["end"])?,
                ),
            ))
        })
        .collect()
}

fn resolve_stay_host_point(
    tube: &str,
    fraction: f64,
    geometry: &Value,
    spec: &FrameSpec,
    axes: &std::collections::BTreeMap<String, (P, P)>,
) -> CoreResult<P> {
    if tube == "seat_tube" && spec.seat_stay_drop > 0. {
        let host = crate::accessories::Host::for_tube(tube, geometry, spec, &Value::Null)?;
        let station = host.length() * fraction - spec.seat_stay_drop;
        if station <= 0. {
            return Err(CoreError::geometry(
                "Seat stay drop leaves its declared host",
            ));
        }
        return Ok(host.sample(station)?.origin);
    }
    crate::topology::host_point(tube, fraction, geometry, spec, axes)
}

/// Position of a stay start host at `fraction`, matching the frame solver
/// (including bent tubes and seat stay drop).
pub fn stay_host_point(
    tube: &str,
    fraction: f64,
    geometry: &Value,
    spec: &FrameSpec,
) -> CoreResult<P> {
    let axes = solved_extra_axes(geometry)?;
    resolve_stay_host_point(tube, fraction, geometry, spec, &axes)
}

/// Developed length of a stay start host tube, matching `stay_host_point`.
pub fn stay_host_length(tube: &str, geometry: &Value, spec: &FrameSpec) -> CoreResult<f64> {
    if tube == "bb_shell" {
        return Ok(spec.bb_width);
    }
    if tube == "rear_axle" {
        return Ok(spec.rear_old);
    }
    if let Some((start, end)) = solved_extra_axes(geometry)?.get(tube) {
        return Ok(norm(sub(*end, *start)));
    }
    Ok(crate::accessories::Host::for_tube(tube, geometry, spec, &Value::Null)?.length())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    #[test]
    fn legacy_seat_stays_keep_their_position_with_the_zero_default() {
        let resources = resources();
        for source in [
            include_str!("../../../examples/albarda-m.json"),
            include_str!("../../../examples/albarda-custom-m.json"),
            include_str!("../../../examples/albarda-custom-assembly.json"),
        ] {
            let raw: Value = serde_json::from_str(source).unwrap();
            let document =
                crate::documents::load_document(raw.get("frame").unwrap_or(&raw)).unwrap();
            let spec = crate::models::frame_spec(&document["geometry"]).unwrap();
            assert_eq!(spec.seat_stay_drop, 0.);
            let solved = solve(&spec, &resources).unwrap();
            let joint = top_seat_joint(&spec).unwrap();
            assert_eq!(solved["points"]["seat_stay_joint"], json!(joint));
            let rear = &solved["points"]["rear_axle"];
            for (side, sign) in [("Left", 1.), ("Drive", -1.)] {
                let stay = &solved["study_proxies"]["seatstays"][side];
                assert_eq!(
                    stay["start"],
                    json!([joint[0], sign * spec.seat_od / 2., joint[2]])
                );
                assert_eq!(
                    stay["end"],
                    json!([rear[0], json!(sign * spec.rear_old / 2.), rear[2]])
                );
            }
            let mut explicit = document["geometry"].clone();
            explicit["seat_stay_drop"] = json!(0.);
            assert_eq!(
                solved,
                solve(&crate::models::frame_spec(&explicit).unwrap(), &resources).unwrap()
            );
        }
    }

    #[test]
    fn gravel_drop_is_measured_on_the_upper_seat_axis_and_keeps_ground_pose() {
        let resources = resources();
        let document = crate::projects::new("gravel", None, &resources).unwrap();
        let mut spec = crate::models::frame_spec(&document["geometry"]).unwrap();
        let lowered = solve(&spec, &resources).unwrap();
        let a = top_seat_joint(&spec).unwrap();
        let b = seat_stay_joint(&spec).unwrap();
        assert!((norm(sub(a, b)) - 75.).abs() < 1e-9);
        assert!(b[2] < a[2]);
        assert!(lowered["ground_pitch_deg"].as_f64().unwrap().abs() < 0.05);
        spec.seat_stay_drop = 0.;
        let classic = solve(&spec, &resources).unwrap();
        assert_eq!(lowered["ground_metrics"], classic["ground_metrics"]);
        assert_eq!(lowered["tubes"], classic["tubes"]);
        assert_ne!(
            lowered["study_proxies"]["seatstays"],
            classic["study_proxies"]["seatstays"]
        );
        spec.seat_stay_drop = -1.;
        assert!(solve(&spec, &resources).is_err());
        spec.seat_stay_drop = spec.seat_length - spec.seat_joint_inset;
        assert!(solve(&spec, &resources)
            .unwrap_err()
            .message
            .contains("upper straight section"));
        spec.seat_bend_offset = 35.;
        spec.seat_stay_drop = spec.seat_length - spec.seat_joint_inset - 30.;
        assert!(solve(&spec, &resources)
            .unwrap_err()
            .message
            .contains("upper straight section"));
    }

    #[test]
    fn circular_blend_samples_and_degenerate_path() {
        let v = rounded_path([[0., 0., 0.], [10., 0., 0.], [10., 10., 0.]], 2.).unwrap();
        assert_eq!(v["samples"].as_array().unwrap().len(), 19);
        assert_eq!(v["radius"], 2.);
        assert!(rounded_path([[0., 0., 0.], [0., 0., 0.], [1., 0., 0.]], 2.).is_err());
    }

    fn centreline_override(od: f64) -> Value {
        let station = |at: f64| {
            json!({
                "at": at,
                "kind": "round",
                "width_mm": od,
                "height_mm": od,
                "wall_mm": 0.9,
                "corner_radius_mm": 0.0
            })
        };
        json!({
            "roll_deg": 0.0,
            "source": "test",
            "bends": [],
            "centreline_stations": [station(0.0), station(0.5), station(1.0)]
        })
    }

    fn command(operation: &str, payload: Value, resources: &Resources) -> CoreResult<Value> {
        crate::execute_typed(
            &json!({
                "contract_version": 1,
                "operation": operation,
                "payload": payload
            }),
            resources,
        )
    }

    fn step_through_doc(resources: &Resources) -> Value {
        let raw: Value = serde_json::from_str(include_str!("../../../examples/gravel-mass.json")).unwrap();
        let res = command(
            "project.geometry",
            json!({
                "document": raw,
                "changes": {
                    "topology": {
                        "omit_top_tube": false,
                        "step_through": {
                            "spacing_diameters": 1.5,
                            "head_offset_mm": 0.0,
                            "seat_offset_mm": 0.0
                        },
                        "extra_tubes": []
                    }
                }
            }),
            resources,
        )
        .unwrap();
        res["document"].clone()
    }

    #[test]
    fn double_tube_step_through_accepts_centreline_top_tube_override() {
        let resources = resources();
        let doc = step_through_doc(&resources);
        let apply = |od: f64| {
            let updated = command(
                "project.geometry",
                json!({
                    "document": doc,
                    "changes": {
                        "tube_overrides": {
                            "top_tube": centreline_override(od)
                        }
                    }
                }),
                &resources,
            )
            .unwrap()["document"]
                .clone();
            let spec = crate::models::frame_spec(&updated["frame"]["geometry"]).unwrap();
            solve(&spec, &resources).unwrap()
        };
        let narrow = apply(28.6);
        let wide = apply(38.0);
        assert_eq!(narrow["tubes"]["top_tube"]["stock"]["od"], json!(28.6));
        assert_eq!(wide["tubes"]["top_tube"]["stock"]["od"], json!(38.0));
        assert_ne!(
            narrow["tubes"]["top_tube"]["end"],
            wide["tubes"]["top_tube"]["end"]
        );
    }

    #[test]
    fn saved_project_with_empty_top_tube_stations_is_refused() {
        let resources = resources();
        for stock_length in [0.0, 600.0] {
            let mut doc = step_through_doc(&resources);
            doc["frame"]["geometry"]["tube_overrides"] = json!({
                "top_tube": {
                    "stock_length_mm": stock_length,
                    "source": "test",
                    "stations": [],
                    "bends": []
                }
            });
            for (operation, payload) in [
                ("frame.solve", json!({"document": doc["frame"]})),
                ("assembly.solve", json!({"document": doc})),
                ("project.geometry", json!({"document": doc, "changes": {}})),
            ] {
                let err = command(operation, payload, &resources).unwrap_err();
                assert_eq!(err.code, "validation_error", "{operation}: {err:?}");
                assert!(
                    err.message
                        .contains("Give a tube either stock stations or centreline stations"),
                    "{operation}: {}",
                    err.message
                );
            }
        }
    }

    #[test]
    fn every_tube_with_last_optional_station_removed() {
        let resources = resources();
        let step_through = step_through_doc(&resources);
        let mixte: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-mounted-assembly-study.json"
        ))
        .unwrap();
        let normal = crate::projects::new("gravel", None, &resources).unwrap();
        let stock_override = |od: f64| {
            let station = |s: f64| {
                json!({
                    "s_mm": s,
                    "kind": "round",
                    "width_mm": od,
                    "height_mm": od,
                    "wall_mm": 0.9,
                    "corner_radius_mm": 0.0
                })
            };
            json!({
                "stock_length_mm": 1200.0,
                "trim_start_mm": 0.0,
                "reverse": false,
                "roll_deg": 0.0,
                "source": "test",
                "bends": [],
                "stations": [station(0.0), station(1200.0)]
            })
        };
        for (label, doc, tubes) in [
            (
                "double-tube step-through",
                step_through,
                &["top_tube", "down_tube", "seat_tube"][..],
            ),
            (
                "mixte",
                mixte,
                &["down_tube", "seat_tube"][..],
            ),
            (
                "normal",
                normal,
                &["top_tube", "down_tube", "seat_tube"][..],
            ),
        ] {
            for tube in tubes {
                for (mode, override_value) in [
                    ("centreline", centreline_override(28.6)),
                    ("stock", stock_override(28.6)),
                ] {
                    let mut overrides = serde_json::Map::new();
                    overrides.insert((*tube).into(), override_value);
                    let res = command(
                        "project.geometry",
                        json!({
                            "document": doc,
                            "changes": { "tube_overrides": overrides }
                        }),
                        &resources,
                    );
                    assert!(
                        res.is_ok(),
                        "{label} {tube} ({mode}): {:?}",
                        res.unwrap_err()
                    );
                }
            }
        }
    }

    /// One sequence on the same project per frame family: a station added, edited and
    /// removed again leaves the frame as it was, for both kinds of station.
    #[test]
    fn a_station_added_edited_and_removed_leaves_the_frame_as_it_was() {
        let resources = resources();
        let mixte: Value = serde_json::from_str(include_str!("../../../examples/mixte-mounted-assembly-study.json")).unwrap();
        let normal = crate::projects::new("gravel", None, &resources).unwrap();
        for (family, mut doc, tube) in [
            ("double-tube step-through", step_through_doc(&resources), "top_tube"),
            ("mixte", mixte, "down_tube"),
            ("normal", normal, "top_tube"),
        ] {
            for (list, key, end) in [("centreline_stations", "at", 1.0), ("stations", "s_mm", 1200.0)] {
                let mut apply = |stations: &[(f64, f64)]| {
                    let rows: Vec<Value> = stations
                        .iter()
                        .map(|&(at, height)| {
                            let mut row = json!({"kind":"oval","width_mm":28.0,"height_mm":height,"wall_mm":0.9,"corner_radius_mm":0.0});
                            row[key] = json!(at);
                            row
                        })
                        .collect();
                    let mut stock = json!({"source":"test","roll_deg":0.0,"bends":[]});
                    stock[list] = json!(rows);
                    if list == "stations" {
                        stock["stock_length_mm"] = json!(end);
                        stock["trim_start_mm"] = json!(0.0);
                        stock["reverse"] = json!(false);
                    }
                    let mut overrides = serde_json::Map::new();
                    overrides.insert(tube.into(), stock);
                    let payload = json!({"document": doc, "changes": {"tube_overrides": overrides}});
                    let reply = command("project.geometry", payload, &resources)
                        .unwrap_or_else(|e| panic!("{family} {list} {stations:?}: {}", e.message));
                    doc = reply["document"].clone();
                    let frame = doc.get("frame").unwrap_or(&doc["geometry"]);
                    let solved = command("frame.solve", json!({"document": frame}), &resources).unwrap();
                    solved["tubes"].clone()
                };
                // Start, middle and end always stand; the added one is between them.
                let (start, middle, last) = ((0.0, 35.0), (end / 2.0, 33.0), (end, 30.0));
                let before = apply(&[start, middle, last]);
                let added = apply(&[start, (end / 4.0, 32.0), middle, last]);
                assert_ne!(added, before, "{family} {list}: the station changes the frame");
                assert_ne!(apply(&[start, (end / 4.0, 40.0), middle, last]), added, "{family} {list}: the edit changes it");
                assert_eq!(apply(&[start, middle, last]), before, "{family} {list}");
            }
        }
    }

    /// An optional station is added and taken away again on frames of three starters.
    /// The joints follow the first declared height, as they did before centreline
    /// stations were read here, whatever the rest of the profile does.
    #[test]
    fn step_through_stations_can_be_removed_and_the_first_height_places_the_joints() {
        let resources = resources();
        let topology = json!({"omit_top_tube":false,"extra_tubes":[],
            "step_through":{"spacing_diameters":1.5,"head_offset_mm":0.0,"seat_offset_mm":0.0}});
        let section = |height: f64| json!({"kind":"oval","width_mm":28.0,"height_mm":height,"wall_mm":0.9,"corner_radius_mm":0.0});
        let row = |key: &str, value: f64, height: f64| {
            let mut station = section(height);
            station[key] = json!(value);
            station
        };
        for preset in ["gravel", "road", "minivelo_451"] {
            let base = crate::projects::new(preset, None, &resources).unwrap();
            let change = |document: &Value, changes: Value| {
                command("project.geometry", json!({"document":document,"changes":changes}), &resources)
                    .unwrap_or_else(|e| panic!("{preset} {changes}: {}", e.message))["document"]
                    .clone()
            };
            let doc = change(&base, json!({"topology":topology}));
            let upper = |stations: Value| {
                let edited = change(&doc, json!({"tube_overrides":{"top_tube":stations}}));
                let frame = command("frame.solve", json!({"document":edited["geometry"]}), &resources).unwrap();
                (frame["tubes"]["top_tube"]["start"].clone(), frame["tubes"]["top_tube"]["end"].clone())
            };
            let centreline = |at: &[(f64, f64)]| {
                json!({"source":"test","roll_deg":0.0,"bends":[],
                    "centreline_stations":at.iter().map(|&(at, h)| row("at", at, h)).collect::<Vec<_>>()})
            };
            let stock = |at: &[(f64, f64)]| {
                json!({"source":"test","roll_deg":0.0,"bends":[],"stock_length_mm":1200.0,"trim_start_mm":0.0,"reverse":false,
                    "stations":at.iter().map(|&(s, h)| row("s_mm", s, h)).collect::<Vec<_>>()})
            };
            let four = upper(centreline(&[(0.0, 35.0), (0.25, 40.0), (0.5, 32.0), (1.0, 30.0)]));
            let removed = upper(centreline(&[(0.0, 35.0), (0.5, 32.0), (1.0, 30.0)]));
            assert_eq!(removed, four, "{preset}: the optional station places nothing");
            let uniform = upper(stock(&[(0.0, 35.0), (1200.0, 35.0)]));
            let tapered = upper(stock(&[(0.0, 35.0), (400.0, 40.0), (1200.0, 28.0)]));
            let trimmed = upper(stock(&[(0.0, 35.0), (1200.0, 28.0)]));
            assert_eq!((&tapered, &trimmed, &removed), (&uniform, &uniform, &uniform), "{preset}");
        }
    }

    #[test]
    fn short_tube_stock_attaches_display_refusal_without_changing_wire_error() {
        let resources = resources();
        let albarda: Value = serde_json::from_str(include_str!("../../../examples/albarda-m.json")).unwrap();
        let mut longtail = albarda.clone();
        for (k, v) in [
            ("front_bsd", 559.0),
            ("rear_bsd", 406.0),
            ("reach", 480.0),
            ("stack", 650.0),
            ("head_angle", 68.0),
            ("chainstay", 650.0),
            ("bb_drop", 45.0),
            ("fork_length", 440.0),
            ("fork_offset", 45.0),
            ("front_tire_height", 50.0),
            ("rear_tire_height", 50.0),
        ] {
            longtail[k] = json!(v);
        }
        let err = solve(&crate::models::frame_spec(&longtail).unwrap(), &resources).unwrap_err();
        assert_eq!(err.code, "geometry_error");
        assert_eq!(err.path, "/payload");
        assert_eq!(err.message, "Tube stock is too short for this cut");
        assert_eq!(err.subcode(), None);
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({"code":"geometry_error","path":"/payload","message":"Tube stock is too short for this cut"})
        );
        let r = err.refusal.as_deref().expect("stock_short refusal attached");
        assert_eq!(r.rule, "stock_short");
        assert_eq!(r.names, ["down_tube", "", ""]);
        assert_eq!(r.nums[0], Some(750.0));
        assert!(r.nums[1].is_some_and(|v| v > 762.2 && v < 762.3), "{:?}", r.nums);
        assert_eq!(r.words.as_deref().map(|w| w.as_slice()), Some(["ZONA12750".into(), "trim".into()].as_slice()));

        // Double-short frame reports top_tube first, and zero trim leaves words[1] empty.
        let mut both_short = longtail.clone();
        both_short["top_tube"] = json!({"code": "ZONL12670", "trim_start": 0.0, "reverse": false});
        both_short["reach"] = json!(690.0);
        let err = solve(&crate::models::frame_spec(&both_short).unwrap(), &resources).unwrap_err();
        let r = err.refusal.as_deref().expect("top_tube refusal");
        assert_eq!(r.names[0], "top_tube");
        assert_eq!(r.words.as_deref().map(|w| w[1].as_str()), Some(""));

        // Pinned own tube reports its shown display name and snapshot length.
        let part: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json"
        ))
        .unwrap();
        let digest = crate::parts::digest(&part).unwrap();
        let id = part["record"]["code"].as_str().unwrap();
        let pin_key = format!("user:{id}@{digest}");
        let mut pinned = longtail;
        pinned["down_tube"] = json!({"code": pin_key, "trim_start": 0.0, "reverse": false});
        pinned["parts_used"] = json!({
            pin_key: {
                "origin": "user",
                "part": part
            }
        });
        let err = solve(&crate::models::frame_spec(&pinned).unwrap(), &resources).unwrap_err();
        let r = err.refusal.as_deref().expect("pinned refusal");
        assert_eq!(r.names[0], "down_tube");
        assert_eq!(r.nums[0], Some(700.0));
        assert_eq!(
            r.words.as_deref().map(|w| w[0].as_str()),
            Some("Acme 4130 double-butted")
        );
        assert_eq!(r.words.as_deref().map(|w| w[1].as_str()), Some(""));
    }
}
