//! Material longtail layout layered on the existing rear-deck clearance study.
use crate::{
    connectivity, documents, geometry, longtail, models, CoreError, CoreResult, Resources,
};
use serde_json::{json, Value};

const PREFIX: &str = "longtail-";
pub(crate) const GEOMETRY_FIELDS: &[&str] = &[
    "reach",
    "stack",
    "head_angle",
    "chainstay",
    "bb_drop",
    "fork_length",
    "fork_offset",
    "front_bsd",
    "rear_bsd",
    "front_tire_height",
    "rear_tire_height",
];

fn layout(configuration: &Value) -> CoreResult<Value> {
    let n = |key: &str| configuration[key].as_f64().unwrap();
    let front = n("deck_front_from_axle_mm");
    let back = front - n("deck_length_mm");
    let half = n("deck_width_mm") / 2.;
    let diameter = n("deck_thickness_mm").min(25.);
    if diameter < 6. {
        return Err(CoreError::new(
            "validation_error",
            "/payload/configuration/deck_thickness_mm",
            "A longtail project requires at least 6 mm deck thickness for its tubular deck members",
        ));
    }
    let z = n("deck_top_from_axle_mm") - diameter / 2.;
    let joints: Vec<Value> = [("front-left", front, half), ("front-drive", front, -half),
        ("back-left", back, half), ("back-drive", back, -half)].into_iter().map(|(id,x,y)|
        json!({"id":format!("{PREFIX}{id}"), "reference":"rear_axle", "position_mm":[x,y,z]})).collect();
    let joint = |name: &str| json!({"tube":format!("joint:{PREFIX}{name}"),"fraction":0.});
    let member = |id: &str, start: Value, end: Value, od: f64| {
        json!({
        "id":format!("{PREFIX}{id}"),"start":start,"end":end,"diameter_mm":od,"wall_mm":1.})
    };
    Ok(json!({"joints":joints,"extra_tubes":[
        member("rail-left",joint("front-left"),joint("back-left"),diameter),
        member("rail-drive",joint("front-drive"),joint("back-drive"),diameter),
        member("cross-front",joint("front-left"),joint("front-drive"),diameter),
        member("cross-back",joint("back-left"),joint("back-drive"),diameter),
        member("brace-left",json!({"tube":"rear_chain_left","fraction":0.8}),json!({"tube":"longtail-rail-left","fraction":0.65}),19.),
        member("brace-drive",json!({"tube":"rear_chain_drive","fraction":0.8}),json!({"tube":"longtail-rail-drive","fraction":0.65}),19.),
    ]}))
}

/// The four corners share a rectangular deck. Moving its trailing edge changes
/// length, moving its leading edge translates the deck relative to the axle.
impl longtail::Configuration {
    pub fn joint_drivers(&self, id: &str, side_view: bool) -> Option<Vec<String>> {
        let x = match id {
            "longtail-front-left" | "longtail-front-drive" => "deck_front_from_axle_mm",
            "longtail-back-left" | "longtail-back-drive" => "deck_length_mm",
            _ => return None,
        };
        let other = if side_view {
            "deck_top_from_axle_mm"
        } else {
            "deck_width_mm"
        };
        Some(vec![format!("longtail/{x}"), format!("longtail/{other}")])
    }
}

// Wall gauges and the stations of the two sliding braces belong to the saved
// members. Deck geometry determines the outside diameters and the brace hosts.
fn preserve_member_settings(expected: &mut Value, saved: &Value) {
    if let Some(wall) = saved.get("wall_mm") {
        expected["wall_mm"] = wall.clone();
    }
    if matches!(
        expected["id"].as_str(),
        Some("longtail-brace-left" | "longtail-brace-drive")
    ) {
        for end in ["start", "end"] {
            expected[end]["fraction"] = saved[end]["fraction"].clone();
        }
    }
}

pub(crate) fn resize(geometry: &mut Value) -> CoreResult<()> {
    let config: longtail::Configuration = serde_json::from_value(geometry["longtail"].clone())
        .map_err(|e| CoreError::validation(e.to_string()))?;
    config.validate()?;
    let wanted = layout(&serde_json::to_value(config).unwrap())?;
    for field in ["joints", "extra_tubes"] {
        let members = geometry["topology"][field]
            .as_array_mut()
            .ok_or_else(|| CoreError::validation("Longtail project requires its tail topology"))?;
        for generated in wanted[field].as_array().unwrap() {
            let saved = members
                .iter_mut()
                .find(|m| m["id"] == generated["id"])
                .ok_or_else(|| CoreError::validation("Missing generated longtail member"))?;
            let mut next = generated.clone();
            preserve_member_settings(&mut next, saved);
            *saved = next;
        }
    }
    Ok(())
}

/// Keep a saved declaration and its generated members together. Ordinary frames are unaffected.
pub(crate) fn validate(spec: &models::FrameSpec) -> CoreResult<()> {
    let Some(configuration) = &spec.longtail else {
        return Ok(());
    };
    configuration.validate()?;
    let wanted = layout(&serde_json::to_value(configuration).unwrap())?;
    let topology = serde_json::to_value(&spec.topology).unwrap();
    for field in ["joints", "extra_tubes"] {
        let actual = topology[field]
            .as_array()
            .ok_or_else(|| CoreError::validation("Longtail project requires its tail topology"))?;
        for member in wanted[field].as_array().unwrap() {
            let saved = actual.iter().find(|item| item["id"] == member["id"]);
            if !saved.is_some_and(|item| {
                let mut expected = member.clone();
                preserve_member_settings(&mut expected, item);
                *item == expected
            }) {
                return Err(CoreError::validation(format!("Longtail member {} is missing or changed; regenerate with project.longtail.apply",member["id"])));
            }
        }
    }
    let rear = serde_json::to_value(&spec.rear_triangle).unwrap();
    for role in ["chain_left", "chain_drive", "seat_left", "seat_drive"] {
        let stay = &rear["stays"][role];
        if !stay["start_host"].is_object() || stay["end_on_dropout"] != true {
            return Err(CoreError::validation(
                "Longtail rear stays require material start hosts and declared dropout endpoints",
            ));
        }
    }
    Ok(())
}

pub(crate) fn material_rear(g: &mut serde_json::Map<String, Value>) {
    let old = g["rear_old"].as_f64().unwrap();
    let mut stays = serde_json::Map::new();
    for (role, tube, fraction, diameter, wall) in [
        ("chain_left", "bb_shell", 0.85, 19., 0.9),
        ("chain_drive", "bb_shell", 0.15, 19., 0.9),
        ("seat_left", "seat_tube", 0.9, 16., 0.8),
        ("seat_drive", "seat_tube", 0.9, 16., 0.8),
    ] {
        stays.insert(role.into(),json!({"diameter_mm":diameter,"wall_mm":wall,"start_offset_mm":[0.,0.,0.],
            "start_host":{"tube":tube,"fraction":fraction},"end_offset_mm":[18.,0.,0.],"end_on_dropout":true,"bends":[]}));
    }
    g.insert("rear_triangle".into(),json!({"dropouts":{"left_reference_y_mm":old/2.,"drive_reference_y_mm":-old/2.},"stays":stays}));
}

pub(crate) fn apply(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut document = match payload.get("document") {
        Some(value) => documents::load_document(value)?,
        None => serde_json::from_str(include_str!(
            "../../../examples/longtail-559-406-frame.json"
        ))
        .unwrap(),
    };
    let source = document.clone();
    if document["constraints"]["frame_locked"] == true {
        return Err(
            CoreError::validation("Unlock the frame before changing its longtail layout").refused(
                "frame_locked",
                "",
                "",
                None,
                None,
            ),
        );
    }
    let mut configuration: Value = serde_json::from_str(include_str!(
        "../../../examples/longtail-559-406-study.json"
    ))
    .unwrap();
    if let Some(saved) = document["geometry"]
        .get("longtail")
        .and_then(Value::as_object)
    {
        configuration.as_object_mut().unwrap().extend(saved.clone());
    }
    if let Some(patch) = payload.get("configuration") {
        let values = patch
            .as_object()
            .ok_or_else(|| CoreError::validation("Longtail configuration must be an object"))?;
        configuration
            .as_object_mut()
            .unwrap()
            .extend(values.clone());
    }
    let parsed: longtail::Configuration = serde_json::from_value(configuration)
        .map_err(|e| CoreError::new("validation_error", "/payload/configuration", e.to_string()))?;
    parsed.validate()?;
    let configuration = serde_json::to_value(parsed).unwrap();
    // On a frame that is already a Long-tail, what was changed by hand stays.
    let own = payload.get("document").is_some() && source["geometry"]["longtail"].is_object();
    let mut generated = layout(&configuration)?;
    if own {
        for member in generated["extra_tubes"].as_array_mut().unwrap() {
            let saved = source["geometry"]["topology"]["extra_tubes"].as_array();
            if let Some(saved) = saved
                .into_iter()
                .flatten()
                .find(|m| m["id"] == member["id"])
            {
                preserve_member_settings(member, saved);
            }
        }
    }
    let mut topology = payload
        .get("topology")
        .cloned()
        .unwrap_or_else(|| document["geometry"]["topology"].clone());
    if topology.is_null() {
        topology = json!({"omit_top_tube":false,"extra_tubes":[]});
    }
    if !topology.is_object() {
        return Err(CoreError::validation(
            "Longtail front topology must be an object",
        ));
    }
    for key in ["joints", "extra_tubes"] {
        let list = topology
            .as_object_mut()
            .unwrap()
            .entry(key)
            .or_insert(json!([]));
        let list = list
            .as_array_mut()
            .ok_or_else(|| CoreError::validation("Invalid longtail topology members"))?;
        let generated = generated[key].as_array().unwrap();
        if own {
            // Only the generator's own members change; hand-made ones may share the prefix.
            for next in generated {
                match list.iter_mut().find(|item| item["id"] == next["id"]) {
                    Some(item) => *item = next.clone(),
                    None => list.push(next.clone()),
                }
            }
        } else {
            list.retain(|item| !item["id"].as_str().unwrap_or("").starts_with(PREFIX));
            list.extend(generated.clone());
        }
    }
    // Ordinary mixte rails must meet declared material, rather than an axle datum.
    // A Long-tail's own members stay as saved.
    let rails = topology["extra_tubes"].as_array_mut().unwrap();
    for member in rails.iter_mut().filter(|_| !own) {
        for end in ["start", "end"] {
            if member[end]["tube"] == "rear_axle" {
                let left = member[end]["fraction"].as_f64().unwrap_or(0.) >= 0.5;
                member[end] = json!({"tube":if left {"rear_chain_left"} else {"rear_chain_drive"},"fraction":1.});
            }
        }
    }
    let locks = document["constraints"]["locked_fields"].clone();
    let g = document["geometry"].as_object_mut().unwrap();
    if let Some(changes) = payload.get("geometry") {
        for (key, value) in changes
            .as_object()
            .ok_or_else(|| CoreError::validation("Longtail geometry must be an object"))?
        {
            if !GEOMETRY_FIELDS.contains(&key.as_str()) || !value.is_number() {
                return Err(CoreError::validation(format!(
                    "Unsupported longtail geometry field: {key}"
                )));
            }
            if locks
                .as_array()
                .is_some_and(|fields| fields.contains(&json!(key)))
            {
                return Err(CoreError::validation(format!(
                    "Longtail geometry field is locked: {key}"
                ))
                .refused("field_locked", "", "", None, None));
            }
            g.insert(key.clone(), value.clone());
        }
    }
    let mut evidence = Vec::new();
    // A number that moves is a frame edit too: what that refuses is refused here,
    // and what it derives comes with it.
    let moved: serde_json::Map<String, Value> = payload
        .get("geometry")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(key, value)| source["geometry"][key.as_str()].as_f64() != value.as_f64())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if payload.get("document").is_some() && !moved.is_empty() {
        let edited = crate::projects::driven_geometry(&source, moved, resources)?;
        // The frame edit's numbers, with the evidence it wrote for them.
        for (key, value) in edited["geometry"].as_object().into_iter().flatten() {
            if value.is_number() && g.get(key).and_then(Value::as_f64) != value.as_f64() {
                g.insert(key.clone(), value.clone());
            }
            if value.is_number() && source["geometry"][key.as_str()].as_f64() != value.as_f64() {
                evidence.push((key.clone(), edited["evidence"][key.as_str()].clone()));
            }
        }
    }
    if payload.get("document").is_none() && topology["step_through"].is_object() {
        // The default low chord needs the catalog blank's full usable length.
        g.get_mut("top_tube").expect("longtail stock assignment")["trim_start"] = json!(0.);
    }
    if !(own && g.get("rear_triangle").is_some_and(Value::is_object)) {
        material_rear(g);
    }
    g.insert("topology".into(), topology);
    g.insert("longtail".into(), configuration.clone());
    for (key, entry) in evidence {
        document["evidence"][key] = entry;
    }
    // The rebuilt rear has no bridges.
    models::retain_member_materials(&source, &mut document);
    // A Long-tail's own collar station cannot move here (seat length and inset are
    // not among GEOMETRY_FIELDS), so its saved ends stay, wherever they were put.
    // Passing the old geometry would still pull those above the station down.
    if !own {
        geometry::follow_cargo_clamp(&mut document["geometry"], None);
    }
    document = documents::load_document(&document)?;
    let study = longtail::study(
        &json!({"document":document,"configuration":configuration}),
        resources,
    )?;
    if matches!(study["checks"]["state"].as_str(), Some("overlap" | "tight")) {
        return Err(longtail::deck_tyre_refusal(
            "/payload/configuration/deck_top_from_axle_mm",
            configuration["min_tire_clearance_mm"].as_f64(),
        ));
    }
    let spec = models::frame_spec(&document["geometry"])?;
    let frame = geometry::solve(&spec, resources)?;
    let frame = crate::ground::GroundPose::for_geometry(&frame).geometry(frame);
    let graph = connectivity::report(&spec)?;
    if graph["status"] != "nominal_connected" {
        return Err(CoreError::geometry(
            "Longtail members are not nominally connected",
        ));
    }
    let inputs: serde_json::Map<String, Value> = GEOMETRY_FIELDS
        .iter()
        .map(|key| ((*key).into(), document["geometry"][*key].clone()))
        .chain(configuration.as_object().unwrap().clone())
        .collect();
    Ok(
        json!({"document":document,"launch_drawing":{"points":frame["points"],"members":frame["extra_tubes"]},"longtail":{"inputs":inputs,"configuration":configuration,
        "connectivity_status":graph["status"],"member_ids":generated["extra_tubes"].as_array().unwrap().iter().map(|v|v["id"].clone()).collect::<Vec<_>>(),
        "clearance_mm":study["checks"]["tire_deck_clearance_mm"],"wheelbase_mm":study["ground"]["wheelbase_mm"]}}),
    )
}
