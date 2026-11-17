//! Draft, bounds and payload rules from rear-triangle.js. Geometry is solved only by the core.
use super::{
    construction::{self as c, frame},
    form::{self, Field},
    model::Snapshot,
};
use crate::{i18n::I18n, project::Project};
use serde_json::{json, Value};

pub const STAYS: [&str; 4] = ["chain_left", "chain_drive", "seat_left", "seat_drive"];
pub const PARTS: [&str; 8] = [
    "chain_left",
    "chain_drive",
    "seat_left",
    "seat_drive",
    "dropout_left",
    "dropout_drive",
    "chain_bridge",
    "seat_bridge",
];
pub const DROP_FIELDS: [Field; 7] = [
    Field("left_reference_y_mm", "rear.field.leftY", 0.0, 200.0, false),
    Field("drive_reference_y_mm", "rear.field.driveY", -200.0, 0.0, false),
    Field("plate_length_mm", "rear.field.plateLength", 5.0, 200.0, false),
    Field("plate_height_mm", "rear.field.plateHeight", 5.0, 200.0, false),
    Field("plate_thickness_mm", "rear.field.plateThickness", 0.0, 40.0, false),
    Field("axle_diameter_mm", "rear.field.axleHole", 1.0, 40.0, false),
    Field("hub_seat_diameter_mm", "rear.field.hubSeat", 1.0, 100.0, true),
];
pub const LIMITS: [Field; 2] = [
    Field("slider_min_mm", "rear.field.forwardLimit", -100.0, 100.0, false),
    Field("slider_max_mm", "rear.field.rearwardLimit", -100.0, 100.0, false),
];
pub const HOOD: [Field; 5] = [
    Field("diameter_mm", "rear.field.hoodDiameter", 2.0, 160.0, false),
    Field("center_x_mm", "rear.field.centerX", -100.0, 100.0, false),
    Field("center_z_mm", "rear.field.centerZ", -100.0, 100.0, false),
    Field("inward_limit_mm", "rear.field.inward", -100.0, 100.0, false),
    Field("outward_limit_mm", "rear.field.outward", -100.0, 100.0, false),
];
pub const FLANGE: [Field; 3] = [
    Field("center_angle_deg", "rear.field.flangeAngle", -180.0, 180.0, false),
    Field("sweep_deg", "rear.field.flangeSweep", 0.0, 360.0, false),
    Field("wall_mm", "rear.field.flangeWall", 0.0, 80.0, true),
];
pub const SIZE: [Field; 2] = [
    Field("diameter_mm", "rear.field.stayDiameter", 2.0, 80.0, false),
    Field("wall_mm", "rear.field.stayWall", 0.0, 20.0, false),
];
pub const BEND: [Field; 3] = [
    Field("offset_y_mm", "rear.field.bendY", -200.0, 200.0, false),
    Field("offset_z_mm", "rear.field.bendZ", -200.0, 200.0, false),
    Field("radius_mm", "rear.field.bendRadius", 0.0, 2000.0, false),
];
pub const BRIDGE_SIZE: [Field; 2] = [
    Field("diameter_mm", "rear.field.bridgeDiameter", 4.0, 60.0, false),
    Field("wall_mm", "rear.field.bridgeWall", 0.01, 30.0, false),
];
pub const BRIDGE_CURVE: [Field; 2] = [
    Field("rise_mm", "rear.field.rise", -100.0, 100.0, false),
    Field("drive_offset_mm", "rear.field.driveCorrection", -500.0, 500.0, false),
];
pub const NUT: [Field; 2] = [
    Field("diameter_mm", "rear.field.seatDiameter", 0.01, 60.0, false),
    Field("depth_mm", "rear.field.seatDepth", 0.01, 30.0, false),
];

pub fn allowed(project: &Project) -> bool {
    let s = Snapshot::new(project.preview(), project.document());
    !s.applied_special()
        && !s.constraints.is_locked("rear_triangle")
        && (!s.constraints.frame_locked
            || (project.preview()["rear_triangle"]["dropouts"]["mode"] == "slider"
                && !s.constraints.is_locked("chainstay")))
}
pub fn label(role: &str, tr: &I18n) -> String {
    tr.t(&format!("rear.part.{role}"))
}

pub struct Bridge {
    pub enabled: bool,
    pub reference: String,
    pub oval: bool,
    pub drill: bool,
    pub nut: bool,
    pub values: Value,
}
impl Bridge {
    fn read(prior: &Value, resolved: &Value) -> Self {
        let mut values = json!({"from_dropout_mm":340.0,"axle_to_center_xz_mm":340.0,"axle_to_hole_face_xz_mm":340.0,"diameter_mm":14.0,"normal_diameter_mm":12.0,"brake_hole_diameter_mm":6.0,"wall_mm":1.0,"drive_offset_mm":0.0,"rise_mm":0.0,"brake_nut_recess":{"side":"negative","diameter_mm":null,"depth_mm":null}});
        for source in [resolved, prior] {
            for (key, value) in source.as_object().into_iter().flatten() {
                if values.get(key).is_some() && !value.is_null() {
                    values[key] = value.clone();
                }
            }
        }
        if prior["axle_to_hole_face_xz_mm"].is_null() {
            values["axle_to_hole_face_xz_mm"] = resolved["brake_hole"]["axle_to_face_xz_mm"]
                .as_f64()
                .or(resolved["axle_to_center_xz_mm"].as_f64())
                .map_or(json!(340.0), |number| json!(number));
        }
        Self {
            enabled: prior.is_object(),
            reference: if prior["axle_to_hole_face_xz_mm"].is_number() {
                "axle_to_hole_face_xz_mm"
            } else if prior["axle_to_center_xz_mm"].is_number() {
                "axle_to_center_xz_mm"
            } else {
                "from_dropout_mm"
            }
            .into(),
            oval: prior["normal_diameter_mm"].is_number(),
            drill: prior["brake_hole_diameter_mm"].is_number(),
            nut: prior["brake_nut_recess"].is_object(),
            values,
        }
    }
    fn value(&self) -> Result<Value, &'static str> {
        form::validate(&self.values, &BRIDGE_SIZE)?;
        form::validate(&self.values, &BRIDGE_CURVE)?;
        let reference = if !self.drill && self.reference == "axle_to_hole_face_xz_mm" {
            "axle_to_center_xz_mm"
        } else {
            &self.reference
        };
        if !["from_dropout_mm", "axle_to_center_xz_mm", "axle_to_hole_face_xz_mm"].contains(&reference)
            || !self.values[reference].as_f64().is_some_and(|n| c::bounded(n, 0.01, 1000.0))
        {
            return Err("geometry.invalid");
        }
        let mut value = json!({});
        for key in [reference, "diameter_mm", "wall_mm", "rise_mm", "drive_offset_mm"] {
            value[key] = self.values[key].clone();
        }
        if self.oval {
            if !self.values["normal_diameter_mm"].as_f64().is_some_and(|n| c::bounded(n, 4.0, 60.0)) {
                return Err("geometry.invalid");
            }
            value["normal_diameter_mm"] = self.values["normal_diameter_mm"].clone();
        }
        if self.drill {
            if !self.values["brake_hole_diameter_mm"].as_f64().is_some_and(|n| c::bounded(n, 1.0, 30.0)) {
                return Err("geometry.invalid");
            }
            value["brake_hole_diameter_mm"] = self.values["brake_hole_diameter_mm"].clone();
            if self.nut {
                form::validate(&self.values["brake_nut_recess"], &NUT)?;
                if !["positive", "negative"]
                    .contains(&self.values["brake_nut_recess"]["side"].as_str().unwrap_or_default())
                {
                    return Err("geometry.invalid");
                }
                value["brake_nut_recess"] = self.values["brake_nut_recess"].clone();
            }
        }
        Ok(value)
    }
}

pub struct Draft {
    pub configuration: Value,
    pub bridges: [Bridge; 2],
    pub position_only: bool,
    pub existing: bool,
    pub witness: (u64, u64),
}
impl Draft {
    pub fn load(project: &Project) -> Result<Self, String> {
        let prior = &frame(project.document())["geometry"]["rear_triangle"];
        let configuration = if prior.is_object() {
            prior.clone()
        } else {
            let seeded = project.query("project.rear_triangle", json!({"document":project.document()}))?;
            frame(&seeded["document"])["geometry"]["rear_triangle"].clone()
        };
        let bridges = ["chain_bridge", "seat_bridge"].map(|role| {
            Bridge::read(&configuration["bridges"][role], &project.preview()["rear_triangle"]["bridges"][role])
        });
        Ok(Self {
            configuration,
            bridges,
            position_only: Snapshot::new(project.preview(), project.document()).constraints.frame_locked,
            existing: prior.is_object(),
            witness: (project.generation(), project.revision()),
        })
    }
    pub fn set_slider(&mut self) {
        self.configuration["dropouts"]["mode"] = json!("slider");
        let d = &mut self.configuration["dropouts"];
        if c::num(d, "slider_min_mm", 0.0) == 0.0 && c::num(d, "slider_max_mm", 0.0) == 0.0 {
            d["slider_min_mm"] = json!(-10.0);
            d["slider_max_mm"] = json!(10.0);
        }
    }
    pub fn add_bend(&mut self, role: &str) {
        let stay = &mut self.configuration["stays"][role];
        let mut bends = stay["bends"].as_array().cloned().unwrap_or_default();
        if bends.len() >= 3 {
            return;
        }
        let mut values = vec![0.0];
        values.extend(bends.iter().map(|bend| c::num(bend, "fraction", 0.0)));
        values.push(1.0);
        let mut best = (0, 0.0, 0.0);
        for (index, pair) in values.windows(2).enumerate() {
            if pair[1] - pair[0] > best.1 {
                best = (index, pair[1] - pair[0], (pair[1] + pair[0]) / 2.0);
            }
        }
        if best.1 <= 0.0 {
            return;
        }
        bends.insert(best.0,json!({"fraction":best.2,"offset_y_mm":if role.ends_with("_left"){12.0}else{-12.0},"offset_z_mm":0.0,"radius_mm":60.0}));
        stay["bends"] = json!(bends);
    }
    pub fn value(&self) -> Result<Value, &'static str> {
        let mut value = self.configuration.clone();
        let d = &mut value["dropouts"];
        let slider = d["mode"] == "slider";
        if !slider && d["mode"] != "fixed" {
            return Err("geometry.invalid");
        }
        if !d["slider_position_mm"].as_f64().is_some_and(|n| c::bounded(n, -100.0, 100.0)) {
            return Err("geometry.invalid");
        }
        if self.position_only {
            return Ok(value);
        }
        form::validate(d, &DROP_FIELDS)?;
        if slider {
            form::validate(d, &LIMITS)?;
        } else {
            for key in ["slider_min_mm", "slider_max_mm", "slider_position_mm"] {
                d[key] = json!(0.0);
            }
        }
        for hood in d["hoods"].as_object().into_iter().flatten().map(|(_, value)| value) {
            form::validate(hood, &HOOD)?;
        }
        for role in STAYS {
            validate_stay(&value["stays"][role])?;
        }
        let mut bridges = serde_json::Map::new();
        for (role, bridge) in ["chain_bridge", "seat_bridge"].into_iter().zip(&self.bridges) {
            if bridge.enabled {
                bridges.insert(role.into(), bridge.value()?);
            }
        }
        value.as_object_mut().unwrap().remove("bridges");
        if !bridges.is_empty() {
            value["bridges"] = json!(bridges);
        }
        Ok(value)
    }
    pub fn apply(&self, project: &mut Project) -> Result<(), String> {
        if self.witness != (project.generation(), project.revision()) {
            return Err("rear.error.projectChanged".into());
        }
        let value = self.value().map_err(str::to_string)?;
        if self.existing {
            project.edit("project.geometry", json!({"changes":{"rear_triangle":value}}), None)
        } else {
            project.edit("project.rear_triangle", json!({"configuration":value}), None)
        }
    }
}

pub fn validate_stay(stay: &Value) -> Result<(), &'static str> {
    form::validate(stay, &SIZE)?;
    for key in ["start_offset_mm", "end_offset_mm"] {
        if !stay[key]
            .as_array()
            .is_some_and(|v| v.len() == 3 && v.iter().all(|v| v.as_f64().is_some_and(|n| c::bounded(n, -500.0, 500.0))))
        {
            return Err("geometry.invalid");
        }
    }
    let bends = stay["bends"].as_array().ok_or("geometry.invalid")?;
    if bends.len() > 3 {
        return Err("geometry.invalid");
    }
    for bend in bends {
        form::validate(bend, &BEND)?;
        if !bend["fraction"].as_f64().is_some_and(|n| c::bounded(n, 0.0, 1.0)) {
            return Err("geometry.invalid");
        }
    }
    if stay["dropout_flange"].is_object() {
        form::validate(&stay["dropout_flange"]["cylinder"], &HOOD)?;
        form::validate(&stay["dropout_flange"], &FLANGE)?;
    }
    Ok(())
}

pub fn error(message: &str, project: &Project, tr: &I18n) -> String {
    if let Some((role, detail)) = message.split_once(": ").filter(|(role, _)| PARTS.contains(role)) {
        return format!("{} · {}", label(role, tr), error(detail, project, tr));
    }
    if I18n::has(message) {
        return tr.t(message);
    }
    if let Some(key) = error_key(message) {
        return tr.t(key);
    }
    super::model::error_message(message, &Snapshot::new(project.preview(), project.document()), tr)
}
fn error_key(message: &str) -> Option<&'static str> {
    match message {
        "Declared dropout endpoint requires a fixed plate without a hub recess and an endpoint on the plate" => {
            Some("rear.error.dropoutLink")
        }
        "Slider position must lie within its travel" => Some("rear.error.sliderTravel"),
        "Axle slot must remain inside the plate" => Some("rear.error.axleSlot"),
        "Invalid dropout hood cylinder" => Some("rear.error.hood"),
        "Invalid dropout flange dimensions or sector" => Some("rear.error.flange"),
        "Dropout flange wall must be below its radius" => Some("rear.error.flangeWall"),
        "Stay endpoint must lie within the dropout plate or declared hood" => Some("rear.error.stayEndpoint"),
        "Hub seat recess exceeds dropout thickness" => Some("rear.error.hubDepth"),
        "Hub seat diameter must exceed axle diameter" => Some("rear.error.hubDiameter"),
        "Stay endpoint falls within the declared hub seat recess" => Some("rear.error.stayHubRecess"),
        "Stay bend radius is too small for its section" => Some("rear.error.bendRadius"),
        "Stay bends overlap or leave no tangent length" => Some("rear.error.bendOverlap"),
        "Stay bend has no definable angle" => Some("rear.error.bendOffset"),
        "Stay bends must be ordered" => Some("rear.error.bendOrder"),
        "Stay wall must be below its radius" => Some("rear.error.stayWall"),
        "Invalid bridge dimensions" => Some("rear.error.bridgeDimensions"),
        "Bridge attachment lies outside the stay" => Some("rear.error.bridgeAttachment"),
        "Bridge needs separated left and drive attachment points" => Some("rear.error.bridgeSpacing"),
        "Bridge rise must be less than half its span" => Some("rear.error.bridgeRise"),
        "Bridge axle distance is unreachable on these stays" => Some("rear.error.bridgeUnreachable"),
        "Bridge brake hole is too large for the radial bore" => Some("rear.error.bridgeHole"),
        "Bridge nut recess requires a through hole" => Some("rear.error.bridgeNutThrough"),
        "Bridge nut recess diameter must exceed the hole and fit the bridge" => Some("rear.error.bridgeNutDiameter"),
        "Bridge nut recess needs a complete seat within one wall" => Some("rear.error.bridgeNutWall"),
        "Invalid dropout dimensions" => Some("rear.error.dropoutDimensions"),
        "Fixed dropout cannot have slider travel" => Some("rear.error.fixedTravel"),
        "Invalid stay dimensions" => Some("rear.error.stayDimensions"),
        "Invalid or unordered stay bends" => Some("rear.error.bendDimensions"),
        "Stay endpoint must lie on the dropout plate" => Some("rear.error.stayOnPlate"),
        "Stay endpoint must lie within the dropout thickness" => Some("rear.error.stayInPlate"),
        "Stay endpoint must not lie in the axle slot" => Some("rear.error.stayAxleSlot"),
        "Invalid stay bend angle" => Some("rear.error.bendAngle"),
        "Degenerate stay path" => Some("rear.error.stayPath"),
        "Stay needs too many section planes" => Some("rear.error.staySections"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::LANGUAGES, project::road};
    #[test]
    fn rear_draft_seed_is_local_and_complex_configuration_roundtrips_with_one_undo() {
        let mut p = road();
        let before = p.document().clone();
        let mut draft = Draft::load(&p).unwrap();
        assert!(!draft.existing);
        assert_eq!(p.document(), &before);
        draft.configuration["dropouts"]["hoods"] = json!({"left":{"diameter_mm":30,"center_x_mm":18,"center_z_mm":3,"inward_limit_mm":-12,"outward_limit_mm":20}});
        draft.configuration["stays"]["seat_left"]["dropout_flange"] = json!({"cylinder":{"diameter_mm":34,"center_x_mm":19,"center_z_mm":4,"inward_limit_mm":-12,"outward_limit_mm":20},"center_angle_deg":71,"sweep_deg":90,"wall_mm":2});
        draft.add_bend("chain_left");
        let bridge = &mut draft.bridges[0];
        bridge.enabled = true;
        bridge.oval = true;
        bridge.drill = true;
        bridge.nut = true;
        bridge.reference = "axle_to_center_xz_mm".into();
        bridge.values = json!({"axle_to_center_xz_mm":310,"diameter_mm":14,"normal_diameter_mm":12,"wall_mm":1.8,"brake_hole_diameter_mm":5,"brake_nut_recess":{"side":"negative","diameter_mm":7,"depth_mm":1.3},"drive_offset_mm":0,"rise_mm":0});
        let value = draft.value().unwrap();
        assert!(!value["bridges"]["chain_bridge"].as_object().unwrap().contains_key("from_dropout_mm"));
        draft.apply(&mut p).unwrap();
        assert_eq!(p.value("rear_old"), Some(142.0));
        assert!(p.preview()["rear_triangle"]["dropouts"]["hood_envelopes"]["left"].is_object());
        assert!(p.preview()["rear_triangle"]["stays"]["seat_left"]["dropout_flange"].is_object());
        assert!(p.preview()["rear_triangle"]["bridges"]["chain_bridge"]["brake_hole"]["nut_recess"].is_object());
        let after = p.document().clone();
        let path = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
        )
        .join("rear-complete.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        p.save(&path).unwrap();
        let mut reopened = road();
        reopened.open(&path).unwrap();
        assert_eq!(reopened.document(), &after);
        assert_eq!(reopened.preview()["rear_triangle"], p.preview()["rear_triangle"]);
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
    }
    #[test]
    fn locked_slider_moves_only_axle_and_honours_chainstay_lock() {
        let mut p = road();
        let mut draft = Draft::load(&p).unwrap();
        draft.set_slider();
        draft.apply(&mut p).unwrap();
        p.edit("project.geometry", json!({"constraints":{"frame_locked":true}}), None).unwrap();
        assert!(allowed(&p));
        let mut slider = Draft::load(&p).unwrap();
        assert!(slider.position_only);
        let before = p.document().clone();
        let stay = p.preview()["rear_triangle"]["stays"]["chain_left"].clone();
        let axle = p.datum("rear_axle").unwrap();
        slider.configuration["dropouts"]["slider_position_mm"] = json!(5.0);
        slider.apply(&mut p).unwrap();
        assert_eq!(p.preview()["rear_triangle"]["stays"]["chain_left"], stay);
        assert_ne!(p.datum("rear_axle").unwrap(), axle);
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
        p.edit("project.geometry", json!({"constraints":{"locked_fields":["chainstay"]}}), None).unwrap();
        assert!(!allowed(&p));
    }
    #[test]
    fn rear_bounds_stale_drafts_and_invalid_geometry_preserve_history() {
        let mut p = road();
        let mut draft = Draft::load(&p).unwrap();
        let before = p.document().clone();
        draft.configuration["dropouts"]["left_reference_y_mm"] = json!(201);
        assert_eq!(draft.value().unwrap_err(), "geometry.invalid");
        draft = Draft::load(&p).unwrap();
        draft.configuration["stays"]["chain_drive"]["wall_mm"] = json!(19);
        let error = draft.apply(&mut p).unwrap_err();
        assert_eq!(p.document(), &before);
        assert!(!p.can_undo());
        assert_eq!(error, "Invalid stay dimensions");
        assert_eq!(super::error(&error, &p, &I18n::new("en")), I18n::new("en").t("rear.error.stayDimensions"));
        let draft = Draft::load(&p).unwrap();
        p.apply(json!({"reach":390.0}), None).unwrap();
        assert_eq!(draft.apply(&mut p).unwrap_err(), "rear.error.projectChanged");
    }
    #[test]
    fn rear_bends_use_widest_intervals_and_keep_original_fractions() {
        let p = road();
        let mut d = Draft::load(&p).unwrap();
        for _ in 0..4 {
            d.add_bend("chain_drive");
        }
        let bends = d.configuration["stays"]["chain_drive"]["bends"].as_array().unwrap();
        assert_eq!(bends.iter().map(|b| c::num(b, "fraction", 0.0)).collect::<Vec<_>>(), [0.25, 0.5, 0.75]);
        assert!(bends.iter().all(|b| b["offset_y_mm"].as_f64() == Some(-12.0)));
        d.configuration["stays"]["chain_drive"]["bends"][0]["fraction"] = json!(0.123456789012345);
        assert_eq!(d.value().unwrap()["stays"]["chain_drive"]["bends"][0]["fraction"], 0.123456789012345);
    }
    #[test]
    fn rear_field_labels_exist_in_all_six_languages() {
        for fields in [&DROP_FIELDS[..], &LIMITS, &HOOD, &FLANGE, &SIZE, &BEND, &BRIDGE_SIZE, &BRIDGE_CURVE, &NUT] {
            for Field(_, key, _, _, _) in fields {
                for (language, _) in LANGUAGES {
                    let tr = I18n::new(language);
                    assert_ne!(tr.t(key), *key);
                }
            }
        }
    }
}
