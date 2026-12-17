//! The table of part kinds and the record-to-project mapping.
//!
//! One table drives the Studio form, the `part.kinds` operation (which the
//! CLI and MCP expose), the validator's required fields and plausibility
//! ranges, and [`reference_snapshots`], which turns a catalog or user record
//! into the `catalog_version: 1` snapshot that `component.catalog_apply` mounts.
use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::{CoreError, CoreResult};

/// One field of a kind. `path` uses the catalog's dotted form
/// (`dimensions_mm.offset`) or a tube record key (`od`, `thickness`).
pub struct Field {
    pub path: &'static str,
    /// `mm`, `deg`, `g` or `text`.
    pub unit: &'static str,
    /// Needed before the part can be marked ready.
    pub required: bool,
    /// Where the value is measured from and to.
    pub datum: &'static str,
    /// Values outside give a warning, never an error.
    pub range: Option<(f64, f64)>,
    pub hint: &'static str,
    /// The project field the value is applied to.
    pub maps_to: Option<&'static str>,
}

pub struct Kind {
    pub kind: &'static str,
    /// `tube` or `component`: the record the envelope carries.
    pub record: &'static str,
    /// Parts of this kind can be authored and applied now.
    pub authoring: bool,
    /// Phase of the parts library plan (#309) that enables authoring.
    pub phase: u8,
    /// The snapshot family that `component.catalog_apply` and Studio match.
    pub family: &'static str,
    pub slots: &'static [&'static str],
    pub fields: &'static [Field],
}

const fn mapped(path: &'static str, maps_to: &'static str) -> Field {
    Field {
        path,
        unit: "mm",
        required: false,
        datum: "",
        range: None,
        hint: "",
        maps_to: Some(maps_to),
    }
}

const fn text(path: &'static str, required: bool, hint: &'static str) -> Field {
    Field {
        path,
        unit: "text",
        required,
        datum: "",
        range: None,
        hint,
        maps_to: None,
    }
}

/// Every kind with a project mapping. Only tubes and forks are authorable in
/// phase 1; the other rows keep the existing catalog slots working.
pub const KINDS: &[Kind] = &[
    Kind {
        kind: "tube",
        record: "tube",
        authoring: true,
        phase: 1,
        family: "tube",
        slots: &["top_tube", "down_tube"],
        fields: &[
            text("maker", true, "Free text, as printed on the tube or the label. A document source may give it as tube_supplier instead."),
            text("family", true, "The series, for example 4130 double-butted."),
            text("end_a", true, "The physical mark of end A, for example the printed end. Zone 1 starts at end A."),
            Field { path: "od", unit: "mm", required: true, datum: "Outside diameter of the round section", range: Some((10., 60.)), hint: "Read with calipers at named stations in two perpendicular directions on clean, round stock.", maps_to: Some("stock od") },
            Field { path: "length", unit: "mm", required: true, datum: "Stock length end to end", range: Some((100., 2000.)), hint: "Read end to end with a rule.", maps_to: Some("stock length") },
            Field { path: "thickness", unit: "mm", required: true, datum: "Walls of zone 1 (end A), the centre and zone 3 (end B)", range: Some((0.3, 3.)), hint: "Read the wall at each accessible end. The centre wall needs a document or a thickness survey; equal ends do not prove a plain tube.", maps_to: Some("wall profile") },
            Field { path: "lengths", unit: "mm", required: true, datum: "End A butt, transition, centre, transition, end B butt; they add up to the stock length", range: None, hint: "Plain stock is [0, 0, length, 0, 0] with three equal walls.", maps_to: Some("butt positions") },
            text("material", false, "Used for the mass estimate."),
        ],
    },
    Kind {
        kind: "fork",
        record: "component",
        authoring: true,
        phase: 1,
        family: "fork",
        slots: &["fork"],
        fields: &[
            text("brand", true, "Own build is allowed for a local part."),
            text("name", true, ""),
            Field { path: "dimensions_mm.axle_to_crown", unit: "mm", required: true, datum: "Direct line from the axle centre to the steerer axis at the crown race seat (A)", range: Some((300., 600.)), hint: "Not the length along the steerer axis. A sheet that prints the axial length needs an explicit conversion.", maps_to: Some("fork_length") },
            Field { path: "dimensions_mm.offset", unit: "mm", required: true, datum: "Axle centre to the steerer axis, perpendicular to the axis (B)", range: Some((0., 80.)), hint: "", maps_to: Some("fork_offset") },
            Field { path: "dimensions_mm.steerer_upper", unit: "mm", required: true, datum: "Outside diameter of the steerer at the stem clamp (C)", range: Some((20., 40.)), hint: "Typing 1 1/8 in keeps 28.575 mm; the nominal size is 28.6 mm.", maps_to: Some("steerer_diameter_mm") },
            Field { path: "dimensions_mm.hub_spacing", unit: "mm", required: false, datum: "Inside spacing of the dropouts (hub over-locknut width)", range: Some((70., 160.)), hint: "", maps_to: Some("fork_hub_old_mm") },
            Field { path: "dimensions_mm.axle_diameter", unit: "mm", required: false, datum: "Axle or dropout slot diameter", range: Some((5., 20.)), hint: "", maps_to: Some("fork_axle_diameter_mm") },
            Field { path: "dimensions_mm.crown_race_seat", unit: "mm", required: false, datum: "Outside diameter of the crown race seat", range: Some((25., 60.)), hint: "", maps_to: None },
            Field { path: "dimensions_mm.uncut_steerer", unit: "mm", required: false, datum: "Steerer length from the crown race seat", range: Some((100., 400.)), hint: "", maps_to: None },
            Field { path: "mass_g", unit: "g", required: false, datum: "", range: Some((200., 3000.)), hint: "Say whether the steerer is cut in mass_conditions.", maps_to: None },
        ],
    },
    Kind { kind: "headset", record: "component", authoring: false, phase: 5, family: "headset", slots: &["headset"], fields: &[
        mapped("dimensions_mm.upper_stack_height", "upper_headset_stack_mm"),
        mapped("dimensions_mm.lower_stack_height", "lower_headset_stack"),
    ] },
    Kind { kind: "stem", record: "component", authoring: false, phase: 5, family: "stem", slots: &["stem"], fields: &[
        mapped("dimensions_mm.length", "stem_length_mm"),
        mapped("dimensions_mm.clamp_height", "stem_clamp_height_mm"),
        mapped("dimensions_mm.clamp_diameter", "stem_bar_clamp_diameter_mm"),
        mapped("dimensions_mm.steerer_upper", "stem_steerer_clamp_diameter_mm"),
    ] },
    Kind { kind: "handlebar", record: "component", authoring: false, phase: 5, family: "handlebar", slots: &["handlebar"], fields: &[
        mapped("dimensions_mm.clamp_diameter", "handlebar_clamp_diameter_mm"),
        mapped("dimensions_mm.reach", "drop_reach_mm"),
        mapped("dimensions_mm.drop", "drop_depth_mm"),
        mapped("dimensions_mm.width_at_initial_bend", "drop_width_mm"),
    ] },
    Kind { kind: "seatpost", record: "component", authoring: false, phase: 5, family: "seatpost", slots: &["seatpost"], fields: &[
        mapped("dimensions_mm.diameter", "post_diameter_mm"),
        mapped("dimensions_mm.setback", "post_setback_mm"),
        mapped("dimensions_mm.minimum_insertion", "minimum_insertion_mm"),
    ] },
    Kind { kind: "brake_rotor", record: "component", authoring: false, phase: 8, family: "rotor", slots: &["rotor_front", "rotor_rear"], fields: &[
        mapped("dimensions_mm.rotor_diameter", "rotor_diameter_mm"),
        mapped("dimensions_mm.rotor_thickness", "rotor_thickness_mm"),
    ] },
    Kind { kind: "dropout", record: "component", authoring: false, phase: 6, family: "rear_dropout", slots: &["rear_dropout"], fields: &[
        Field { path: "dimensions_mm.travel", unit: "mm", required: false, datum: "Horizontal axle travel between stops", range: None, hint: "", maps_to: None },
        mapped("dimensions_mm.hub_spacing", "hub_old_mm"),
        mapped("dimensions_mm.axle_diameter", "axle_diameter_mm"),
        mapped("dimensions_mm.rotor_diameter", "rotor_diameter_mm"),
    ] },
    Kind { kind: "hub", record: "component", authoring: false, phase: 6, family: "hub", slots: &["hub_front", "hub_rear"], fields: &[
        mapped("dimensions_mm.hub_spacing", "hub_old_mm"),
        mapped("dimensions_mm.axle_diameter", "axle_diameter_mm"),
    ] },
    Kind { kind: "disc_brake_caliper", record: "component", authoring: false, phase: 8, family: "caliper", slots: &["caliper_front", "caliper_rear"], fields: &[] },
    Kind { kind: "crankset", record: "component", authoring: false, phase: 7, family: "crankset", slots: &["crankset"], fields: &[
        mapped("dimensions_mm.crank_length", "crank_length_mm"),
        mapped("dimensions_mm.chainline", "chainline_mm"),
        mapped("dimensions_mm.q_factor", "q_factor_mm"),
        mapped("dimensions_mm.spindle_diameter", "spindle_diameter_mm"),
    ] },
    Kind { kind: "cassette", record: "component", authoring: false, phase: 7, family: "cassette", slots: &["cassette"], fields: &[] },
];

/// The catalog's component kinds (schema v1). A part of another kind is refused.
pub const CATALOG_KINDS: &[&str] = &[
    "frame",
    "fork",
    "handlebar",
    "headset",
    "yoke",
    "dropout",
    "brake_lever",
    "brake_rotor",
    "rim_brake_caliper",
    "disc_brake_caliper",
    "hub",
    "crankset",
    "bb_shell",
    "stem",
    "seatpost",
    "cassette",
    "internal_drive",
    "front_derailleur",
    "rear_derailleur",
    "belt",
    "belt_sprocket",
    "chain",
];

pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.kind == name)
}

/// The table as JSON, for the CLI, MCP and Studio. `None` lists every kind.
pub fn kinds_json(only: Option<&str>) -> CoreResult<Value> {
    let rows: Vec<Value> = KINDS
        .iter()
        .filter(|k| only.is_none_or(|name| k.kind == name))
        .map(|k| {
            let fields: Vec<Value> = k
                .fields
                .iter()
                .map(|f| {
                    let mut row = json!({"path":f.path,"unit":f.unit,"required":f.required});
                    for (key, value) in [("datum", f.datum), ("hint", f.hint)] {
                        if !value.is_empty() {
                            row[key] = json!(value);
                        }
                    }
                    if let Some((low, high)) = f.range {
                        row["plausible"] = json!([low, high]);
                    }
                    if let Some(target) = f.maps_to {
                        row["maps_to"] = json!(target);
                    }
                    row
                })
                .collect();
            json!({"kind":k.kind,"record":k.record,"authoring":k.authoring,"phase":k.phase,
                   "family":k.family,"slots":k.slots,"fields":fields})
        })
        .collect();
    if rows.is_empty() {
        return Err(CoreError::new(
            "validation_error",
            "/payload/kind",
            "Unknown part kind",
        ));
    }
    Ok(json!({"kinds": rows}))
}

/// Direct axle-to-crown span from a length read along the steerer axis.
pub fn fork_direct_from_axial(axial_mm: f64, offset_mm: f64) -> f64 {
    axial_mm.hypot(offset_mm)
}

/// The steerer-axis projection that geometry uses: `sqrt(A² − B²)`.
pub fn fork_axial_from_direct(direct_mm: f64, offset_mm: f64) -> f64 {
    (direct_mm.powi(2) - offset_mm.powi(2)).sqrt()
}

fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

/// The `catalog_version: 1` snapshots of one catalog or user record, ready for
/// `component.catalog_apply`: published dimensions mapped to project fields,
/// with the record's sources. A crankset gives one snapshot per crank length.
/// Records without a mapped value give none.
pub fn reference_snapshots(row: &Value, sources: &BTreeMap<&str, &Value>) -> Vec<Value> {
    let Some(entry) = kind(string(row, "kind")).filter(|k| k.record == "component") else {
        return Vec::new();
    };
    let family = entry.family;
    if row["model"].is_null()
        && !matches!(
            family,
            "fork" | "headset" | "handlebar" | "rotor" | "crankset"
        )
    {
        return Vec::new();
    }
    let mm = &row["dimensions_mm"];
    let angles = &row["angles_deg"];
    let spec = &row["interfaces"];
    let mut params: Map<_, _> = entry
        .fields
        .iter()
        .filter_map(|f| Some((f.path.strip_prefix("dimensions_mm.")?, f.maps_to?)))
        .filter_map(|(from, to)| mm.get(from).map(|v| (to.into(), v.clone())))
        .collect();
    let teeth = |key| {
        string(spec, key)
            .split(|ch: char| !ch.is_ascii_digit())
            .filter_map(|v| v.parse::<u64>().ok())
            .collect::<Vec<_>>()
    };
    match family {
        "rear_dropout" => {
            let Some(travel) = mm["travel"].as_f64() else {
                return Vec::new();
            };
            params.insert("slider_min_mm".into(), json!(-travel / 2.));
            params.insert("slider_max_mm".into(), json!(travel / 2.));
        }
        "stem" => {
            if let Some(angle) = angles["rise"]
                .as_f64()
                .or_else(|| angles["included_angle"].as_f64().map(|v| 90.0 - v))
            {
                params.insert("stem_angle_deg".into(), json!(angle));
            }
        }
        "handlebar" => {
            params.insert("handlebar_kind".into(), json!("drop"));
            if let Some(flare) = angles.get("flare") {
                params.insert("drop_flare_deg".into(), flare.clone());
            }
        }
        "seatpost" => {
            params.insert("post_kind".into(), json!("rigid"));
        }
        "caliper" => {
            if let Some(mount) = spec.get("brake_mount") {
                params.insert("mount_family".into(), mount.clone());
            }
        }
        "crankset" if spec["chainring_combination"].is_string() => {
            params.insert(
                "chainring_teeth".into(),
                json!(teeth("chainring_combination")),
            );
        }
        "cassette" => {
            let teeth = row["drivetrain"]["cassette_teeth"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| {
                    teeth("sprocket_teeth")
                        .into_iter()
                        .map(|v| json!(v))
                        .collect()
                });
            if !teeth.is_empty() {
                params.insert("cassette_teeth".into(), json!(teeth));
            }
        }
        _ => {}
    }
    if params.is_empty() {
        return Vec::new();
    }
    let mut interfaces = Map::new();
    for key in ["upper_shis", "lower_shis", "rotor_mount", "brake_mount"] {
        if let Some(v) = spec.get(key) {
            interfaces.insert(key.into(), v.clone());
        }
    }
    for (from, to) in [
        ("upper_steerer_nominal", "upper_steerer"),
        ("crown_race_seat", "crown_race_seat"),
        ("crown_race_seat_nominal", "headset_crown_race"),
    ] {
        if let Some(v) = mm.get(from) {
            interfaces.insert(to.into(), v.clone());
        }
    }
    // The labels are Studio message keys, kept as saved in existing projects.
    let other_fields: &[(&str, &str)] = match family {
        "fork" => &[
            ("uncut_steerer", "catalogPreset.uncut"),
            ("tire_clearance", "catalogPreset.clearance"),
        ],
        "seatpost" => &[("stock_length", "catalogPreset.stock")],
        "handlebar" => &[
            ("width_outside_to_outside", "catalogPreset.outside"),
            ("width_at_tails", "catalogPreset.tails"),
        ],
        _ => &[],
    };
    let mut other: Map<_, _> = other_fields
        .iter()
        .map(|(key, label)| ((*label).into(), mm[key].clone()))
        .collect();
    if let Some(value) = spec.get("steerer_standard") {
        other.insert("catalogPreset.taper".into(), value.clone());
    }
    if let Some(value) = spec.get("brake_mount") {
        other.insert(
            "catalogPreset.mount".into(),
            if value == "flat_mount" {
                json!("Flat Mount")
            } else {
                value.clone()
            },
        );
    }
    let sources: Vec<_> = row["source_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| sources.get(id.as_str()?).copied())
        .collect();
    let model = row["model"].as_str().unwrap_or_else(|| string(row, "name"));
    let variant = row["variant"]
        .as_str()
        .or(row["sku"].as_str())
        .unwrap_or("");
    let mut base = json!({"catalog_version":1,"id":row["id"],"brand":row["brand"],"model":model,
        "variant":if variant.is_empty() { string(row,"name") } else { variant },
        "parameters":params,"interfaces":interfaces,"other":other,"family":family,"sources":sources});
    if family == "rear_dropout" {
        for key in [
            "interfaces",
            "dimensions_mm",
            "field_sources",
            "unofficial_values",
            "material",
            "mass_g",
            "mass_conditions",
        ] {
            if let Some(value) = row.get(key) {
                base[key] = value.clone();
            }
        }
        if super::validate_slider(&base).is_err() {
            return Vec::new();
        }
    }
    if let Some(position) = spec.get("position") {
        base["position"] = position.clone();
    }
    if family == "hub" && variant.is_empty() {
        return Vec::new();
    }
    if family == "crankset" && spec["crank_arm_lengths"].is_string() {
        return string(spec, "crank_arm_lengths")
            .split(" / ")
            .filter_map(|v| v.trim().trim_end_matches("mm").trim().parse::<f64>().ok())
            .map(|length| {
                let mut value = base.clone();
                value["variant"] = json!(format!(
                    "{length} mm · {}",
                    string(spec, "chainring_combination")
                ));
                value["parameters"]["crank_length_mm"] = json!(length);
                value
            })
            .collect();
    }
    vec![base]
}
