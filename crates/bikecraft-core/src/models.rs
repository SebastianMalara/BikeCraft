use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tube {
    pub code: String,
    pub family: String,
    pub od: f64,
    pub length: f64,
    pub thickness: [f64; 3],
    pub lengths: [f64; 5],
    pub source_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_page: Option<u32>,
    #[serde(default = "transition")]
    pub transition_model: String,
}
fn transition() -> String {
    "linear_assumption".into()
}
impl Tube {
    pub fn validate(&self) -> CoreResult<()> {
        if !self.od.is_finite()
            || self.od <= 0.0
            || !self.length.is_finite()
            || self.length <= 0.0
            || self.source_page == Some(0)
            || self.transition_model != "linear_assumption"
            || self
                .thickness
                .iter()
                .any(|&x| !x.is_finite() || x <= 0.0 || 2.0 * x >= self.od)
            || self.lengths.iter().any(|&x| !x.is_finite() || x < 0.0)
            || (self.lengths.iter().sum::<f64>() - self.length).abs() > 0.01
        {
            return Err(CoreError::validation("Invalid tube dimensions"));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TubeAssignment {
    pub code: String,
    #[serde(default)]
    pub trim_start: f64,
    #[serde(default)]
    pub reverse: bool,
    /// The library revision this slot was set from, for a pinned part. Two
    /// revisions with one digest share the pinned copy; each slot keeps its
    /// own revision (#310 review).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

fn is_zero(value: &f64) -> bool {
    *value == 0.
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FrameSpec {
    pub name: String,
    pub reach: f64,
    pub stack: f64,
    pub head_angle: f64,
    pub head_length: f64,
    pub seat_angle: f64,
    pub seat_length: f64,
    pub chainstay: f64,
    pub bb_drop: f64,
    pub rear_old: f64,
    pub bb_width: f64,
    pub bb_od: f64,
    pub bb_bore: Option<f64>,
    /// The chosen bottom bracket shell standard (#228): an id from
    /// `bb_standards.json`, or `custom`; absent for the generic shell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb_standard: Option<String>,
    pub chainstay_layout: String,
    pub head_od: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_upper_od: Option<f64>,
    pub head_id: f64,
    pub seat_od: f64,
    pub seat_wall: f64,
    pub seat_bend_height: f64,
    pub seat_bend_offset: f64,
    pub seat_joint_inset: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub seat_stay_drop: f64,
    pub top_joint_inset: f64,
    pub down_joint_inset: f64,
    pub fork_length: f64,
    pub fork_offset: f64,
    pub lower_headset_stack: f64,
    pub front_bsd: f64,
    pub front_tire_height: f64,
    pub rear_bsd: f64,
    pub rear_tire_height: f64,
    pub rear_tire_width: Option<f64>,
    pub top_tube: TubeAssignment,
    pub down_tube: TubeAssignment,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tube_overrides: std::collections::BTreeMap<String, crate::tubing::TubeOverride>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat_sleeve: Option<crate::seat_sleeve::SeatSleeve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat_sleeve_lower: Option<crate::seat_sleeve::SeatSleeve>,
    /// #243: the slot, relief hole and clamp at the seat tube's top end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat_slot: Option<crate::seat_slot::SeatSlot>,
    /// #244: plate or wrap gussets at the head-tube and BB joints.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gussets: Vec<crate::gusset::Gusset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rear_triangle: Option<crate::rear_triangle::RearTriangle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topology: Option<crate::topology::FrameTopology>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longtail: Option<crate::longtail::Configuration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub front_cargo: Option<FrontCargo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tandem_variant: Option<String>,
    /// How the joints are made (#232); absent means "method not set".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joining: Option<crate::joining::Joining>,
    /// Per-member material choices for the head tube and the stays.
    /// A sparse map outside `FIELDS`: absent when empty, never in evidence.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub member_materials: std::collections::BTreeMap<String, crate::tubing::TubeMaterial>,
    /// Parts the project pins (#310), `<reference>@<digest>` → `{origin, part}`.
    /// A tube assignment whose code is a pin key is cut from that copy
    /// ([`crate::parts::stock`]), so the project needs no library.
    #[serde(skip_serializing_if = "serde_json::Map::is_empty")]
    pub parts_used: serde_json::Map<String, Value>,
    pub source_id: String,
}

/// The stable member keys `member_materials` accepts.
pub const MEMBER_MATERIAL_KEYS: &[&str] = &[
    "head_tube",
    "chain_left",
    "chain_drive",
    "seat_left",
    "seat_drive",
    "chain_bridge",
    "seat_bridge",
    "steering_column",
];

/// Whether the frame of this frame document has the member. The head tube
/// always exists. A frame without a `rear_triangle` block still has its four
/// stays; a block has the stays and bridges it names. `steering_column` exists
/// on a Long John only, material or legacy (a `wheel_deck` extra named
/// `steering-column` is outside this feature).
pub(crate) fn has_member(document: &Value, key: &str) -> bool {
    let geometry = &document["geometry"];
    let rear = &geometry["rear_triangle"];
    match key {
        "head_tube" => true,
        "steering_column" => match geometry["front_cargo"]["family"].as_str() {
            Some(family) => {
                family == "long_john"
                    && geometry["topology"]["extra_tubes"]
                        .as_array()
                        .is_some_and(|t| t.iter().any(|t| t["id"] == "steering-column"))
            }
            None => document["special_frame"]["family"] == "long_john",
        },
        "chain_bridge" | "seat_bridge" => !rear["bridges"][key].is_null(),
        _ => rear.is_null() || !rear["stays"][key].is_null(),
    }
}

/// The member id the interface names the material `key`'s tube by.
fn tube_name(key: &str) -> &'static str {
    match key {
        "head_tube" => "head_tube",
        "chain_left" => "chainstay_left",
        "chain_drive" => "chainstay_drive",
        "seat_left" => "seatstay_left",
        "seat_drive" => "seatstay_drive",
        "chain_bridge" => "chain_bridge",
        "seat_bridge" => "seat_bridge",
        _ => "steering_column",
    }
}

/// An edit may only name tubes the resulting frame has.
pub fn check_member_materials(payload: &Value, result: &Value) -> CoreResult<()> {
    let frame = result.get("frame").unwrap_or(result);
    let named = payload["member_materials"].as_object();
    match named.and_then(|map| map.keys().find(|key| !has_member(frame, key))) {
        Some(key) => Err(CoreError::validation(format!(
            "This frame has no {key} tube: leave it out of member_materials."
        ))
        .refused("no_tube", tube_name(key), "", None, None)),
        None => Ok(()),
    }
}

/// Copy the source document's `member_materials` to the target, keeping only the
/// members that exist both before and after the change. Every route that can
/// remove or replace a member calls it, with the loaded source.
pub fn retain_member_materials(source: &Value, target_document: &mut Value) {
    let Some(mut map) = source["geometry"]["member_materials"].as_object().cloned() else {
        return;
    };
    for &key in MEMBER_MATERIAL_KEYS {
        if !(has_member(source, key) && has_member(target_document, key)) {
            map.remove(key);
        }
    }
    if let Some(geometry) = target_document["geometry"].as_object_mut() {
        if map.is_empty() {
            geometry.remove("member_materials");
        } else {
            geometry.insert("member_materials".into(), map.into());
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontCargo {
    pub family: String,
    pub variant: String,
}

impl Default for FrameSpec {
    fn default() -> Self {
        Self {
            name: "Albarda 3 M - reference".into(),
            reach: 382.,
            stack: 600.,
            head_angle: 69.5,
            head_length: 155.,
            seat_angle: 74.,
            seat_length: 500.,
            chainstay: 420.,
            bb_drop: 85.,
            rear_old: 142.,
            bb_width: 68.,
            bb_od: 40.,
            bb_bore: None,
            bb_standard: None,
            chainstay_layout: "legacy_yoke".into(),
            head_od: 52.,
            head_upper_od: None,
            head_id: 44.,
            seat_od: 28.6,
            seat_wall: 0.8,
            seat_bend_height: 130.,
            seat_bend_offset: 18.,
            seat_joint_inset: 40.,
            seat_stay_drop: 0.,
            top_joint_inset: 25.,
            down_joint_inset: 35.,
            fork_length: 410.,
            fork_offset: 53.,
            lower_headset_stack: 12.,
            front_bsd: 622.,
            front_tire_height: 55.88,
            rear_bsd: 622.,
            rear_tire_height: 48.,
            rear_tire_width: None,
            top_tube: TubeAssignment {
                code: "ZONL12670".into(),
                trim_start: 15.,
                reverse: false,
                revision: None,
            },
            down_tube: TubeAssignment {
                code: "ZONA12750".into(),
                trim_start: 10.,
                reverse: false,
                revision: None,
            },
            tube_overrides: Default::default(),
            seat_sleeve: None,
            seat_sleeve_lower: None,
            seat_slot: None,
            gussets: Vec::new(),
            rear_triangle: None,
            topology: None,
            longtail: None,
            front_cargo: None,
            tandem_variant: None,
            joining: None,
            member_materials: Default::default(),
            parts_used: Default::default(),
            source_id: "nordest-albarda3".into(),
        }
    }
}
impl FrameSpec {
    pub fn head_diameters(&self) -> [f64; 2] {
        [self.head_od, self.head_upper_od.unwrap_or(self.head_od)]
    }

    pub fn has_top_tube(&self) -> bool {
        !self
            .topology
            .as_ref()
            .is_some_and(|topology| topology.omit_top_tube)
    }

    pub fn has_down_tube(&self) -> bool {
        !self
            .topology
            .as_ref()
            .is_some_and(|topology| topology.omit_down_tube)
    }

    pub fn validate(&self) -> CoreResult<()> {
        crate::longtail_project::validate(self)?;
        for key in self.member_materials.keys() {
            if !MEMBER_MATERIAL_KEYS.contains(&key.as_str()) {
                return Err(CoreError::validation(format!(
                    "Unknown member material key: {key}"
                )));
            }
        }
        if let Some(variant) = &self.tandem_variant {
            if !matches!(
                variant.as_str(),
                "diamond" | "step-through" | "mixte" | "branched"
            ) || self.longtail.is_some()
                || self.front_cargo.is_some()
                || self.topology.is_none()
            {
                return Err(CoreError::validation("Invalid tandem declaration"));
            }
        }
        if let Some(cargo) = &self.front_cargo {
            if !crate::front_cargo::is_family(&cargo.family)
                || !matches!(
                    cargo.variant.as_str(),
                    "diamond" | "step-through" | "mixte" | "branched"
                )
                || self.longtail.is_some()
            {
                return Err(CoreError::validation(
                    "Unknown or conflicting front cargo declaration",
                ));
            }
        }
        if let Some(joining) = &self.joining {
            joining.validate()?;
        }
        crate::bb_shell::check_standard(self)?;
        for (name, sleeve) in [
            ("seat_sleeve", &self.seat_sleeve),
            ("seat_sleeve_lower", &self.seat_sleeve_lower),
        ] {
            if let Some(sleeve) = sleeve {
                sleeve.validate(name)?;
            }
        }
        if let Some(slot) = &self.seat_slot {
            slot.validate()?;
        }
        crate::gusset::validate(&self.gussets)?;
        if let Some(topology) = &self.topology {
            topology.validate()?;
            if topology.omit_seat_tube
                && (self.seat_sleeve.is_some()
                    || self.seat_slot.is_some()
                    || self.seat_sleeve_lower.is_some()
                    || self.tube_overrides.contains_key("seat_tube"))
            {
                return Err(CoreError::validation(
                    "Seat-tube-less topology does not support sleeves or a seat tube override",
                ));
            }
        }
        if let Some(rear) = &self.rear_triangle {
            rear.validate()?;
            for (role, stay) in &rear.stays {
                let Some(host) = &stay.start_host else {
                    continue;
                };
                let Some(topology) = self.topology.as_ref().filter(|t| {
                    t.omit_seat_tube
                        || self.longtail.is_some()
                        || self.front_cargo.is_some()
                        || self.tandem_variant.is_some()
                }) else {
                    return Err(CoreError::validation(format!(
                        "{role}: A stay start host requires a seat-tube-less topology"
                    )));
                };
                if (host.tube.starts_with("rear_") && host.tube != "rear_axle")
                    || (topology.has_extra_tube(&host.tube) && topology.depends_on_rear(&host.tube))
                {
                    return Err(CoreError::validation(format!(
                        "{role}: A stay start host cannot depend on a declared rear stay"
                    )));
                }
                let supported = match host.tube.as_str() {
                    "head_tube" | "bb_shell" => true,
                    "down_tube" => self.has_down_tube(),
                    "seat_tube" => {
                        (self.longtail.is_some()
                            || self.front_cargo.is_some()
                            || self.tandem_variant.is_some())
                            && !topology.omit_seat_tube
                    }
                    id => topology.has_extra_tube(id),
                };
                if !supported {
                    return Err(CoreError::validation(format!(
                        "{role}: Stay start host must be head_tube, bb_shell, down_tube or a declared extra tube"
                    )));
                }
            }
        }
        for (key, tube) in &self.tube_overrides {
            if !["top_tube", "down_tube", "seat_tube"].contains(&key.as_str()) {
                return Err(CoreError::validation("Unknown custom tube role"));
            }
            tube.validate()?;
        }
        let reach_max = if self.front_cargo.is_some() || self.tandem_variant.is_some() {
            2400.
        } else {
            700.
        };
        let ranges = [
            ("reach", self.reach, 100., reach_max),
            ("stack", self.stack, 200., 1000.),
            ("head_angle", self.head_angle, 45., 90.),
            ("head_length", self.head_length, 30., 400.),
            ("seat_angle", self.seat_angle, 45., 90.),
            ("seat_length", self.seat_length, 200., 800.),
            ("chainstay", self.chainstay, 200., 700.),
            ("rear_old", self.rear_old, 50., 250.),
            ("bb_width", self.bb_width, 30., 150.),
            ("bb_od", self.bb_od, 20., 80.),
            ("head_od", self.head_od, 30., 90.),
            ("head_id", self.head_id, 20., 80.),
            ("seat_od", self.seat_od, 20., 50.),
            ("seat_wall", self.seat_wall, 0., 5.),
            ("seat_bend_height", self.seat_bend_height, 20., 300.),
            ("fork_length", self.fork_length, 200., 700.),
            ("front_bsd", self.front_bsd, 100., 900.),
            ("front_tire_height", self.front_tire_height, 10., 150.),
            ("rear_bsd", self.rear_bsd, 100., 900.),
            ("rear_tire_height", self.rear_tire_height, 10., 150.),
        ];
        let inclusive_zero = [
            ("seat_joint_inset", self.seat_joint_inset, 100.),
            ("top_joint_inset", self.top_joint_inset, 100.),
            ("down_joint_inset", self.down_joint_inset, 100.),
            ("fork_offset", self.fork_offset, 100.),
            ("lower_headset_stack", self.lower_headset_stack, 50.),
        ];
        if !self.seat_stay_drop.is_finite() || self.seat_stay_drop < 0. {
            return Err(
                CoreError::validation("Seat stay drop cannot be negative").limit(
                    "above",
                    "seat_stay_drop",
                    0.,
                ),
            );
        }
        if self.seat_stay_drop > 0. && self.topology.as_ref().is_some_and(|t| t.omit_seat_tube) {
            return Err(CoreError::geometry("Seat stay drop requires a seat tube"));
        }
        // Every refusal below keeps the historical message; the data names the rule.
        let invalid = || CoreError::validation("Invalid frame specification");
        let below = |field: &'static str, limit: f64| invalid().limit("below", field, limit);
        let above = |field: &'static str, limit: f64| invalid().limit("above", field, limit);
        for (field, x, min, max) in ranges {
            if !x.is_finite() || x <= min || x >= max {
                let unit = if matches!(field, "head_angle" | "seat_angle") {
                    "deg"
                } else {
                    "mm"
                };
                return Err(invalid().range(field, min, max, false).unit(unit));
            }
        }
        for (field, x, max) in inclusive_zero {
            if !x.is_finite() || x < 0. || x >= max {
                return Err(invalid().range(field, 0., max, false).half_open(true));
            }
        }
        if !self.seat_bend_offset.is_finite() || self.seat_bend_offset.abs() >= 70. {
            return Err(invalid().range("seat_bend_offset", -70., 70., false));
        }
        if !self.bb_drop.is_finite() || self.bb_drop < -100. || self.bb_drop > 150. {
            return Err(invalid().range("bb_drop", -100., 150., true));
        }
        if self
            .bb_bore
            .is_some_and(|v| !v.is_finite() || v <= 0. || v >= self.bb_od)
        {
            return Err(invalid()
                .range("bb_bore", 0., self.bb_od, false)
                .against("bb_od"));
        }
        if self
            .rear_tire_width
            .is_some_and(|v| !v.is_finite() || v <= 10. || v >= 150.)
        {
            return Err(invalid().range("rear_tire_width", 10., 150., false));
        }
        if !["legacy_yoke", "tubular"].contains(&self.chainstay_layout.as_str()) {
            return Err(invalid());
        }
        if self.head_id >= self.head_od {
            return Err(below("head_id", self.head_od).against("head_od"));
        }
        if let Some(v) = self.head_upper_od {
            if !v.is_finite() || v <= 30. || v >= 90. || v <= self.head_id {
                return Err(invalid()
                    .range("head_upper_od", self.head_id.max(30.), 90., false)
                    .against("head_id"));
            }
        }
        if self.seat_wall * 2. >= self.seat_od {
            return Err(below("seat_wall", self.seat_od / 2.).against("seat_od"));
        }
        if self.chainstay <= self.bb_drop.abs() {
            return Err(above("chainstay", self.bb_drop.abs()).against("bb_drop"));
        }
        if self.seat_bend_height >= self.seat_length * 0.7 {
            return Err(below("seat_bend_height", self.seat_length * 0.7).against("seat_length"));
        }
        if self.top_joint_inset + self.down_joint_inset >= self.head_length {
            // Both insets set the limit: `joint_inset` stands for their two boxes.
            return Err(
                above("head_length", self.top_joint_inset + self.down_joint_inset)
                    .against("joint_inset"),
            );
        }
        if self.fork_offset >= self.fork_length {
            return Err(below("fork_offset", self.fork_length).against("fork_length"));
        }
        if [&self.top_tube, &self.down_tube]
            .iter()
            .any(|a| !a.trim_start.is_finite() || a.trim_start < 0.)
        {
            return Err(invalid());
        }
        Ok(())
    }
}
pub fn frame_spec(value: &Value) -> CoreResult<FrameSpec> {
    // Legacy FrameSpec accepts numeric strings and booleans through Pydantic.
    let mut value = value.clone();
    if let Some(fields) = value.as_object_mut() {
        for key in [
            "reach",
            "stack",
            "head_angle",
            "head_length",
            "seat_angle",
            "seat_length",
            "chainstay",
            "bb_drop",
            "rear_old",
            "bb_width",
            "bb_od",
            "bb_bore",
            "head_od",
            "head_upper_od",
            "head_id",
            "seat_od",
            "seat_wall",
            "seat_bend_height",
            "seat_bend_offset",
            "seat_joint_inset",
            "seat_stay_drop",
            "top_joint_inset",
            "down_joint_inset",
            "fork_length",
            "fork_offset",
            "lower_headset_stack",
            "front_bsd",
            "front_tire_height",
            "rear_bsd",
            "rear_tire_height",
            "rear_tire_width",
        ] {
            if let Some(v) = fields.get_mut(key) {
                coerce_number(v);
            }
        }
        for key in ["top_tube", "down_tube"] {
            if let Some(a) = fields.get_mut(key).and_then(Value::as_object_mut) {
                if let Some(v) = a.get_mut("trim_start") {
                    coerce_number(v);
                }
                if let Some(v) = a.get_mut("reverse") {
                    coerce_bool(v);
                }
            }
        }
    }
    let missing_inset = value.get("seat_joint_inset").is_none();
    let mut spec: FrameSpec =
        serde_json::from_value(value).map_err(|e| CoreError::validation(e.to_string()))?;
    spec.validate()?;
    crate::parts::check_used(&spec.parts_used)?;
    for assignment in [&spec.top_tube, &spec.down_tube] {
        crate::parts::tube_pin(Some(&spec.parts_used), &assignment.code)?;
    }
    if let Some(custom) = spec
        .tube_overrides
        .get("seat_tube")
        .filter(|_| missing_inset)
    {
        let cap = crate::geometry::seat_points(&spec).0;
        let start = crate::tubing::terminal_start(custom, [0.; 3], cap)?;
        let available = crate::geometry::norm(crate::geometry::sub(cap, start));
        spec.seat_joint_inset = spec.seat_joint_inset.min((available - 0.01).max(0.));
    }
    Ok(spec)
}

pub(crate) fn coerce_number(v: &mut Value) {
    let n = match v {
        Value::Bool(b) => Some(if *b { 1. } else { 0. }),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    };
    if let Some(n) = n.and_then(serde_json::Number::from_f64) {
        *v = Value::Number(n);
    }
}
fn coerce_bool(v: &mut Value) {
    let b = match v {
        Value::Number(n) if n.as_f64() == Some(0.) => Some(false),
        Value::Number(n) if n.as_f64() == Some(1.) => Some(true),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "0" | "off" | "f" | "false" | "n" | "no" => Some(false),
            "1" | "on" | "t" | "true" | "y" | "yes" => Some(true),
            _ => None,
        },
        _ => None,
    };
    if let Some(b) = b {
        *v = Value::Bool(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_and_physical_constraints() {
        let spec = frame_spec(&json!({})).unwrap();
        assert_eq!(spec.reach, 382.);
        assert_eq!(spec.top_tube.trim_start, 15.);
        assert!(frame_spec(&json!({"head_od": 44, "head_id": 44})).is_err());
        assert!(frame_spec(&json!({"unexpected": true})).is_err());
        let coerced =
            frame_spec(&json!({"reach":"382", "top_tube":{"code":"x","reverse":"yes"}})).unwrap();
        assert_eq!(coerced.reach, 382.);
        assert!(coerced.top_tube.reverse);
        assert!(frame_spec(&json!({"seat_bend_height": 290, "seat_length": 300})).is_err());
    }

    #[test]
    fn member_materials_accepts_only_the_eight_keys_and_four_materials() {
        // All eight keys with all four materials are accepted.
        let all_keys = MEMBER_MATERIAL_KEYS;
        assert_eq!(all_keys.len(), 8);
        for key in all_keys {
            for material in ["steel", "aluminium", "titanium", "carbon"] {
                let spec = frame_spec(&json!({"member_materials": {(*key): material}})).unwrap();
                assert_eq!(spec.member_materials.len(), 1);
            }
        }
        // A sparse map with a subset is accepted.
        let spec = frame_spec(&json!({
            "member_materials": {"head_tube": "steel", "chain_left": "carbon"}
        }))
        .unwrap();
        assert_eq!(spec.member_materials.len(), 2);
        // Unknown keys are refused with a clear message.
        let err = frame_spec(&json!({"member_materials": {"top_tube": "steel"}}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown member material key"), "{err}");
        // Unknown materials are refused by Serde's enum deserialization.
        assert!(frame_spec(&json!({"member_materials": {"head_tube": "unobtainium"}})).is_err());
        // Non-string values are refused.
        assert!(frame_spec(&json!({"member_materials": {"head_tube": 42}})).is_err());
        // Empty map deserializes to an empty BTreeMap.
        let spec = frame_spec(&json!({"member_materials": {}})).unwrap();
        assert!(spec.member_materials.is_empty());
        // Absent field deserializes to an empty BTreeMap.
        let spec = frame_spec(&json!({})).unwrap();
        assert!(spec.member_materials.is_empty());
    }

    #[test]
    fn member_materials_is_absent_from_serialized_spec_when_empty() {
        let spec = frame_spec(&json!({})).unwrap();
        let value = serde_json::to_value(&spec).unwrap();
        assert!(value.get("member_materials").is_none());
        let spec = frame_spec(&json!({"member_materials": {"head_tube": "steel"}})).unwrap();
        let value = serde_json::to_value(&spec).unwrap();
        assert_eq!(value["member_materials"], json!({"head_tube": "steel"}));
    }
}
