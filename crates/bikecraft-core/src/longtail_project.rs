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

/// Move a deck corner through the ordinary topology transaction. Crossbars stay
/// square and the two rails share a plane so the load and tyre envelope stays valid.
pub(crate) fn edit_deck(original: &Value, edited: &mut Value) -> CoreResult<()> {
    if original["longtail"].is_null() || edited["longtail"] != original["longtail"] {
        return Ok(());
    }
    let config = &original["longtail"];
    let mut coordinates: [Option<f64>; 4] = [None; 4]; // front, back, half width, rail height
    let Some(joints) = edited["topology"]["joints"].as_array() else {
        return Ok(());
    };
    for point in layout(config)?["joints"].as_array().unwrap() {
        let Some(new) = joints.iter().find(|j| j["id"] == point["id"]) else {
            continue;
        };
        let id = point["id"].as_str().unwrap();
        for (axis, index) in [(0, usize::from(id.contains("-back-"))), (1, 2), (2, 3)] {
            let old = point["position_mm"][axis].as_f64().unwrap();
            let Some(n) = new["position_mm"][axis].as_f64() else {
                continue;
            };
            if (n - old).abs() < 1e-8 {
                continue;
            }
            let value = if axis == 1 && id.ends_with("-drive") {
                -n
            } else {
                n
            };
            if coordinates[index].is_some_and(|other| (other - value).abs() > 1e-8) {
                return Err(CoreError::validation(
                    "Longtail deck corners must define a rectangular platform",
                ));
            }
            coordinates[index] = Some(value);
        }
    }
    if coordinates.iter().all(Option::is_none) {
        return Ok(());
    }
    let old_front = config["deck_front_from_axle_mm"].as_f64().unwrap();
    let front = coordinates[0].unwrap_or(old_front);
    let back = coordinates[1].unwrap_or(old_front - config["deck_length_mm"].as_f64().unwrap());
    let config = &mut edited["longtail"];
    config["deck_front_from_axle_mm"] = json!(front);
    config["deck_length_mm"] = json!(front - back);
    if let Some(half) = coordinates[2] {
        config["deck_width_mm"] = json!(2. * half);
    }
    if let Some(z) = coordinates[3] {
        config["deck_top_from_axle_mm"] =
            json!(z + config["deck_thickness_mm"].as_f64().unwrap().min(25.) / 2.);
    }
    let shape = layout(config)?;
    for joint in edited["topology"]["joints"].as_array_mut().unwrap() {
        if let Some(new) = shape["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == joint["id"])
        {
            joint["position_mm"] = new["position_mm"].clone();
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
            let valid = actual
                .iter()
                .find(|item| item["id"] == member["id"])
                .is_some_and(|item| {
                    if field == "joints" {
                        return item == member;
                    }
                    // Section walls and brace stations may change independently.
                    // The platform OD sets its outer height; the support stays on its side.
                    let brace = member["id"]
                        .as_str()
                        .unwrap()
                        .starts_with("longtail-brace-");
                    item["diameter_mm"] == member["diameter_mm"]
                        && ["start", "end"].iter().all(|end| {
                            item[*end]["tube"] == member[*end]["tube"]
                                && (brace || item[*end]["fraction"] == member[*end]["fraction"])
                        })
                });
            if !valid {
                return Err(CoreError::validation(format!(
                    "Longtail member {} is missing or no longer supports its declared platform",
                    member["id"]
                )));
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
    if document["constraints"]["frame_locked"] == true {
        return Err(CoreError::validation(
            "Unlock the frame before changing its longtail layout",
        ));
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
    let generated = layout(&configuration)?;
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
        list.retain(|item| !item["id"].as_str().unwrap_or("").starts_with(PREFIX));
        list.extend(generated[key].as_array().unwrap().clone());
    }
    // Ordinary mixte rails must meet declared material, rather than an axle datum.
    for member in topology["extra_tubes"].as_array_mut().unwrap() {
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
                )));
            }
            g.insert(key.clone(), value.clone());
        }
    }
    material_rear(g);
    g.insert("topology".into(), topology);
    g.insert("longtail".into(), configuration.clone());
    document = documents::load_document(&document)?;
    let study = longtail::study(
        &json!({"document":document,"configuration":configuration}),
        resources,
    )?;
    if matches!(study["checks"]["state"].as_str(), Some("overlap" | "tight")) {
        return Err(CoreError::new(
            "validation_error",
            "/payload/configuration/deck_top_from_axle_mm",
            "Longtail deck does not provide the requested rear tyre clearance",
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
