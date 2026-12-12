use super::*;
use crate::{anthropometry, models, steering, workshop};

pub(super) fn clearances(spec: &models::FrameSpec, solved: &Value, warnings: &mut Vec<Value>) {
    let g = &solved["geometry"];
    for area in ["rear_triangle", "proxy_seat_stays"] {
        for row in g[area]["clearance"]["rows"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if row["status"] == "overlap" || row["status"] == "indeterminate" {
                warnings.push(json!({"code":"rear_clearance","path":format!("/geometry/{area}"),"detail":row}));
            }
        }
        if let Some(stays) = g[area]["stays"].as_object() {
            for (id, stay) in stays {
                if !stay["self_intersection_witness"].is_null() {
                    warnings.push(json!({"code":"tube_intersection","path":format!("/geometry/{area}/{id}"),"detail":stay["self_intersection_witness"]}));
                }
            }
        }
    }
    match steering::analyze(solved, 0., None, 1., true) {
        Ok(study) => {
            for (part, test) in study["front_clearances"].as_object().into_iter().flatten() {
                if test["status"] != "separated" {
                    warnings.push(json!({"code":"front_clearance","path":format!("/front_end/{part}"),"detail":test}));
                }
            }
        }
        Err(e) => warnings
            .push(json!({"code":"front_clearance_unchecked","path":"/front_end","detail":e})),
    }
    let gap = crate::rear_gap::measure(spec);
    if gap["rear_wheel_gap_mm"].as_f64().is_some_and(|v| v < 0.) {
        warnings
            .push(json!({"code":"rear_tire_overlap","path":"/geometry/chainstay","detail":gap}));
    }
    if gap["status"] == "unsupported" {
        warnings.push(
            json!({"code":"rear_clearance_unchecked","path":"/geometry/chainstay","detail":gap}),
        );
    }
    if let Some(sides) = solved["fenders"]["sides"].as_object() {
        for (id, side) in sides {
            if side["shell_clearance"]["status"] == "overlap" {
                warnings
                    .push(json!({"code":"fender_tire_overlap","path":format!("/fenders/{id}")}));
            }
        }
    }
    if let Err(e) = engineering::intersections(spec, g, warnings) {
        warnings.push(json!({"code":"intersections_unchecked","path":"/geometry","detail":e}));
    }
}

pub(super) fn inspect(doc: &Value, fit: &Value, res: &Resources) -> CoreResult<Value> {
    let assembly = assembly::promote_document(doc)?;
    let spec = models::frame_spec(&assembly::effective_geometry(&assembly)?)?;
    let solved = assembly::solve(&assembly, res)?;
    let g = &solved["geometry"];
    let mut toe = steering::toe_samples(&solved)?;
    toe["crank_phase_deg"] = assembly["drivetrain"]["crank_phase_deg"].clone();
    let mut warnings = Vec::new();
    if toe["status"] != "no_contact_in_samples" {
        warnings.push(json!({"code":format!("toe_{}",toe["status"].as_str().unwrap()),"path":"/drivetrain","detail":toe}));
    }
    clearances(&spec, &solved, &mut warnings);
    let post = engineering::seating(&spec, &solved, &mut warnings)?;
    let mut fit = crate::fit::size_targets(&assembly, &solved, fit, res)?;
    for item in &mut fit {
        let target = item["id"].as_str().unwrap().to_owned();

        if let (Some(height), Some(range)) = (
            item["target_mm"][0]
                .as_f64()
                .filter(|_| target == "saddle_height"),
            post["saddle_range_mm"].as_array(),
        ) {
            if height < range[0].as_f64().unwrap() || height > range[1].as_f64().unwrap() {
                item["status"] = json!("unmet");
            }
        }
        if item["status"] == "unmet"
            || item["status"] == "incomplete"
            || item["suggestion"]["frame_change"] == true
        {
            warnings
                .push(json!({"code":"fit_target","path":format!("/fit/{target}"),"detail":item}));
        }
    }
    match workshop::analyze(&spec, res, workshop::Setup::default(), None, &Value::Null) {
        Ok(report) => {
            for joint in report["joints"]["joints"].as_array().into_iter().flatten() {
                for note in joint["notes"].as_array().into_iter().flatten() {
                    warnings.push(json!({"code":note["code"],"path":format!("/geometry/joining/{}",joint["id"].as_str().unwrap_or_default()),"detail":note}));
                }
            }
            let incomplete = incomplete_cuts(&report);
            for d in report["cutlist"]["diagnostics"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(&incomplete)
            {
                warnings.push(json!({"code":d["code"],"path":format!("/geometry/{}",d["member"].as_str().unwrap_or("tubes")),"detail":d}));
            }
        }
        Err(e) => warnings.push(json!({"code":"workshop_unchecked","path":"/geometry","detail":e})),
    }
    let mut readings = controls(doc, res)?;
    readings["head_length"] = json!(spec.head_length);
    readings["chainstay"] = json!(spec.chainstay);
    readings["front_bsd"] = json!(spec.front_bsd);
    readings["rear_bsd"] = json!(spec.rear_bsd);
    for key in ["standover", "trail", "wheelbase", "pedal_axle_height"] {
        readings[key] = solved["ground"][format!("{key}_mm")].clone();
    }
    let mut pts = g["ground_points"].clone();
    if spec.has_top_tube() {
        let tube = &g["tubes"]["top_tube"];
        readings["top_tube"] = tube["length"].clone();
        let start = serde_json::from_value(tube["start"].clone()).unwrap();
        pts["top_seat_joint"] = json!(ground::GroundPose::for_geometry(g).place(start));
        let host = crate::accessories::Host::for_tube("top_tube", g, &spec, &Value::Null)?;
        let mut station =
            ground::GroundPose::for_geometry(g).place(host.sample(host.length() / 2.)?.origin);
        station[2] = number(&readings, "standover")? - number(&readings, "bb_height")?;
        pts["standover"] = json!(station);
        if spec.tube_overrides.contains_key("top_tube")
            || spec
                .topology
                .as_ref()
                .is_some_and(|t| t.step_through.is_some())
        {
            warnings.push(json!({"code":"check_station","path":"/geometry/top_tube"}));
        }
    } else {
        readings["top_tube_angle"] = Value::Null;
    }
    let mut review = vec!["load_and_use", "sampled_envelopes"];
    if post["status"] == "unchecked" {
        review.push("post_insertion");
    }
    if fit.iter().all(|t| t["status"] == "unchecked") {
        review.push("rider_fit");
    }
    if solved["front_end"].is_null() {
        review.push("headset");
    }
    if solved["fenders"].is_null() {
        review.push("mudguards");
    }
    let hands = &solved["front_end"]["datums"]["hand_left"];
    let saddle = &solved["seating"]["datums"]["extended_saddle_reference"];
    readings["effective_reach"] = json!(hands[0]
        .as_f64()
        .zip(saddle[0].as_f64())
        .map(|(h, s)| h - s));
    Ok(
        json!({"solved":readings,"toe":toe,"warnings":warnings,"outline":pts,
        "review":review,"post":post,"fit":fit}),
    )
}

pub(super) fn rider(out: &mut Value, r: &Rules, id: i32, previous: Option<f64>) {
    let row = &r.rows[&id];
    let h = r.height.and_then(|v| {
        if id == 0 {
            Some(v)
        } else {
            r.height_step.map(|step| v + step * f64::from(id))
        }
    });
    let stand = out["solved"]["standover"].as_f64();
    let check = |height: Option<f64>, centre: bool| {
        let estimate = height
            .zip(r.group)
            .and_then(|(v, g)| anthropometry::estimate_body_from_height(v, g).ok());
        let mut data = json!({"height":height,"estimate":estimate});
        for (key, value) in [
            ("inseam", row.inseam),
            ("torso", row.torso),
            ("arm", row.arm),
            ("foot", row.foot),
        ] {
            let estimated = data["estimate"][format!("{key}_mm")].as_f64();
            let manual = value.filter(|_| centre);
            data[key] = json!(manual.or(estimated));
            data["origins"][key] = json!(if manual.is_some() {
                "entered"
            } else if estimated.is_some() {
                "ansur2"
            } else {
                "missing"
            });
        }
        let room = stand.zip(data["inseam"].as_f64()).map(|(s, i)| i - s);
        data["room"] = json!(room);
        data["shortfall"] = json!(room.zip(r.clearance).map(|(v, c)| (c - v).max(0.)));
        data["status"] = json!(if stand.is_none() {
            "not_applicable"
        } else if room.is_none() {
            "unchecked"
        } else if room.is_some_and(|v| v < r.clearance.unwrap_or(0.)) {
            "shortfall"
        } else {
            "measured_clearance"
        });
        data
    };
    let mut rider = check(h, true);
    let warnings = out["warnings"].as_array_mut().unwrap();
    let mut warn = |code: &str, field: &str| {
        warnings.push(json!({"code":code,"path":format!("/rules/rows/{id}/{field}")}))
    };
    if previous.zip(row.lower).is_some_and(|(a, b)| a < b) {
        warn("band_gap", "lower")
    }
    if row.lower.zip(row.upper).is_some_and(|(a, b)| a > b)
        || h.is_some_and(|v| {
            row.lower.is_some_and(|lo| v < lo) || row.upper.is_some_and(|hi| v > hi)
        })
    {
        warn("invalid_band", "lower")
    }
    for (field, height) in [("lower", row.lower), ("upper", row.upper)] {
        if height.is_some() {
            let end = check(height, false);
            if end["status"] == "shortfall" {
                warn("standover_shortfall", field)
            }
            if end["status"] == "unchecked" {
                warn("rider_unchecked", field)
            }
            rider[field] = end;
        }
    }
    if rider["status"] == "shortfall" {
        warn("standover_shortfall", "inseam")
    }
    if rider["status"] == "unchecked" {
        warn("rider_unchecked", "inseam")
    }
    if h.is_some() && r.group.is_some() && rider["estimate"].is_null() {
        warn("height_out_of_range", "height")
    }
    out["rider"] = rider;
}
