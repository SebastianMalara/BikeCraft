//! Studio's geometry rules, without window code: which fields exist, which
//! drive the frame, which are calculated, locked or unavailable, what an edit
//! or a drag sends to `project.geometry`, and the derived-change feedback.
//!
//! Every rule here follows `src/bikecraft/studio_assets/studio.js`
//! (`groups`, `modeOptions`, `activeControls`, `syncGeometry`, `canDrag`,
//! `previewPayload`, `syncDerivedDeltas`, `geometryErrorMessage`).

use serde_json::{json, Map, Value};

use crate::i18n::I18n;

/// Studio's field groups, in order (`studio.js` `groups`).
pub const GROUPS: [(&str, &[&str]); 6] = [
    (
        "position",
        &[
            "reach",
            "stack",
            "handlebar_x",
            "handlebar_z",
            "bb_to_handlebar",
            "saddle_to_handlebar",
            "bb_to_hands",
            "bb_to_hands_angle",
            "effective_top_tube",
            "top_tube_angle",
            "front_center",
            "head_angle",
            "head_length",
            "seat_angle",
            "seat_length",
        ],
    ),
    (
        "rear",
        &[
            "chainstay",
            "rear_horizontal",
            "rear_wheel_gap",
            "rear_axle_to_seat_tube",
            "bb_drop",
            "bb_height",
            "pedal_axle_height",
            "rear_old",
            "rear_tire_width",
            "bb_width",
            "bb_bore",
            "bb_od",
            "chainstay_layout",
        ],
    ),
    ("seat", &["seat_bend_height", "seat_bend_offset", "seat_od", "seat_wall"]),
    (
        "wheels",
        &[
            "front_bsd",
            "rear_bsd",
            "front_tire_height",
            "rear_tire_height",
            "fork_length",
            "fork_offset",
            "lower_headset_stack",
        ],
    ),
    ("head", &["head_od", "head_id", "head_upper_od", "top_joint_inset", "down_joint_inset", "seat_joint_inset"]),
    ("tubes", &["top_tube", "down_tube"]),
];

/// Front control modes and the two fields each one drives (`modeOptions`).
pub const FRONT_MODES: [(&str, [&str; 2]); 7] = [
    ("reach_stack", ["reach", "stack"]),
    ("effective_top_tube_stack", ["effective_top_tube", "stack"]),
    ("effective_top_tube_angle", ["effective_top_tube", "top_tube_angle"]),
    ("front_center_head_length", ["front_center", "head_length"]),
    (HANDLEBAR_MODE, ["handlebar_x", "handlebar_z"]),
    (BAR_DISTANCES_MODE, ["bb_to_handlebar", "saddle_to_handlebar"]),
    (HAND_MODE, ["bb_to_hands", "bb_to_hands_angle"]),
];

/// Rear control modes with their label keys.
pub const REAR_MODES: [(&str, &str); 5] = [
    ("chainstay", "metrics.chainstay"),
    ("rear_horizontal", "metrics.rearHorizontal"),
    (REAR_GAP, "geometry.field.rear_wheel_gap"),
    ("rear_axle_seat_direct", "geometry.axleSeatDirect"),
    ("rear_axle_seat_horizontal", "geometry.axleSeatHorizontal"),
];

/// Bottom-bracket control modes with their label keys.
pub const BB_MODES: [(&str, &str); 3] = [
    ("bb_drop", "geometry.field.bb_drop"),
    ("bb_height", "geometry.groundHeight"),
    (PEDAL_HEIGHT, "geometry.pedalLowest"),
];

pub const HANDLEBAR_MODE: &str = "handlebar_xy";
pub const BAR_DISTANCES_MODE: &str = "handlebar_distances";
pub const HAND_MODE: &str = "hand_polar";
pub const REAR_GAP: &str = "rear_wheel_gap";
pub const AXLE_SEAT: &str = "rear_axle_to_seat_tube";
pub const PEDAL_HEIGHT: &str = "pedal_axle_height";

const ANGLE_FIELDS: [&str; 4] = ["head_angle", "seat_angle", "top_tube_angle", "bb_to_hands_angle"];
const HAND_FIELDS: [&str; 2] = ["bb_to_hands", "bb_to_hands_angle"];
const BAR_DISTANCE_FIELDS: [&str; 2] = ["bb_to_handlebar", "saddle_to_handlebar"];
const HANDLEBAR_FIELDS: [(&str, &str); 2] = [("handlebar_x", "reach"), ("handlebar_z", "stack")];
const REAR_CONTROL_FIELDS: [&str; 7] =
    ["chainstay", "rear_horizontal", REAR_GAP, AXLE_SEAT, "bb_drop", "bb_height", PEDAL_HEIGHT];
pub const TUBE_FIELDS: [&str; 2] = ["top_tube", "down_tube"];
pub const WHEEL_DRIVEN: [&str; 5] =
    ["front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"];
const FRAME_LOCK_EXCEPTIONS: [&str; 8] = [
    "front_bsd",
    "rear_bsd",
    "front_tire_height",
    "rear_tire_height",
    "rear_tire_width",
    "fork_length",
    "fork_offset",
    "lower_headset_stack",
];
/// Number fields that may be left empty.
const OPTIONAL_FIELDS: [&str; 3] = ["rear_tire_width", "bb_bore", "head_upper_od"];
const SEAT_TUBE_FIELDS: [&str; 4] = ["seat_od", "seat_wall", "seat_bend_height", "seat_bend_offset"];

/// Studio's hard-coded texts (not in the catalogue).
pub const CONSTRAINTS_UPDATED: &str = "Vincoli geometrici aggiornati.";
pub const HEAD_UPPER_INVALID: &str =
    "Il diametro in sommità deve essere maggiore del foro interno e compreso tra 30 e 90 mm, estremi esclusi.";
pub const FULL_VALUE: &str = "Valore completo: ";

/// Calculated quantities: never locked from their own field.
fn derived_field(key: &str) -> bool {
    matches!(key, "effective_top_tube" | "top_tube_angle" | "front_center" | "rear_horizontal" | "bb_height")
        || key == REAR_GAP
        || key == AXLE_SEAT
        || key == PEDAL_HEIGHT
        || HANDLEBAR_FIELDS.iter().any(|(field, _)| *field == key)
        || BAR_DISTANCE_FIELDS.contains(&key)
        || HAND_FIELDS.contains(&key)
}

/// Fields that are either a driving control or calculated from one.
pub fn paired_field(key: &str) -> bool {
    matches!(key, "reach" | "stack" | "chainstay" | "bb_drop") || derived_field(key)
}

fn rear_control_field(key: &str) -> bool {
    REAR_CONTROL_FIELDS.contains(&key)
}

pub fn angle_field(key: &str) -> bool {
    ANGLE_FIELDS.contains(&key)
}

/// A select instead of a number: catalogue tubes and the chainstay layout.
pub fn choice_field(key: &str) -> bool {
    TUBE_FIELDS.contains(&key) || key == "chainstay_layout"
}

/// The static key of a choice field.
fn choice_key(key: &str) -> Option<&'static str> {
    ["top_tube", "down_tube", "chainstay_layout"].into_iter().find(|known| *known == key)
}

/// The axle-to-seat rear modes and the rear length each one keeps.
fn axle_seat_mode(mode: &str) -> Option<&'static str> {
    match mode {
        "rear_axle_seat_direct" => Some("chainstay"),
        "rear_axle_seat_horizontal" => Some("rear_horizontal"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Constraints {
    pub mode: String,
    pub rear_mode: String,
    pub bb_mode: String,
    pub locked_fields: Vec<String>,
    pub frame_locked: bool,
}

impl Default for Constraints {
    fn default() -> Self {
        Self {
            mode: "reach_stack".into(),
            rear_mode: "chainstay".into(),
            bb_mode: "bb_drop".into(),
            locked_fields: Vec::new(),
            frame_locked: false,
        }
    }
}

impl Constraints {
    pub fn from_value(value: &Value) -> Self {
        let defaults = Self::default();
        let text = |key: &str, fallback: String| value[key].as_str().map_or(fallback, str::to_string);
        Self {
            mode: text("mode", defaults.mode),
            rear_mode: text("rear_mode", defaults.rear_mode),
            bb_mode: text("bb_mode", defaults.bb_mode),
            locked_fields: value["locked_fields"]
                .as_array()
                .map(|fields| fields.iter().filter_map(|field| field.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
            frame_locked: value["frame_locked"].as_bool().unwrap_or(false),
        }
    }

    pub fn is_locked(&self, key: &str) -> bool {
        self.locked_fields.iter().any(|field| field == key)
    }

    /// The frame lock covers every frame field except wheel and fork inputs.
    pub fn frame_field_locked(&self, key: &str) -> bool {
        self.frame_locked && !FRAME_LOCK_EXCEPTIONS.contains(&key)
    }

    /// Fields that drive the frame in the current modes (`activeControls`).
    pub fn active(&self) -> Vec<&'static str> {
        let mut active: Vec<&'static str> =
            FRONT_MODES.iter().find(|(mode, _)| *mode == self.mode).map(|(_, keys)| keys.to_vec()).unwrap_or_default();
        match axle_seat_mode(&self.rear_mode) {
            Some(rear) => active.extend([rear, AXLE_SEAT]),
            None => active.extend(REAR_MODES.iter().map(|(mode, _)| *mode).find(|mode| *mode == self.rear_mode)),
        }
        active.extend(BB_MODES.iter().map(|(mode, _)| *mode).find(|mode| *mode == self.bb_mode));
        active
    }

    /// The payload that toggles one field's lock.
    pub fn toggle_lock(&self, key: &str) -> Value {
        let fields: Vec<&str> = if self.is_locked(key) {
            self.locked_fields.iter().map(String::as_str).filter(|field| *field != key).collect()
        } else {
            self.locked_fields.iter().map(String::as_str).chain([key]).collect()
        };
        json!({ "constraints": { "locked_fields": fields } })
    }
}

/// The three mode selectors of the geometry panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector {
    Front,
    Rear,
    Bb,
}

impl Selector {
    pub const ALL: [Self; 3] = [Self::Front, Self::Rear, Self::Bb];

    /// Constraint key and label key.
    pub fn key(self) -> (&'static str, &'static str) {
        match self {
            Self::Front => ("mode", "geometry.frontMode"),
            Self::Rear => ("rear_mode", "geometry.rearMode"),
            Self::Bb => ("bb_mode", "geometry.bbMode"),
        }
    }

    /// The geometry group the selector belongs to.
    pub fn group(self) -> &'static str {
        match self {
            Self::Front => "position",
            Self::Rear | Self::Bb => "rear",
        }
    }
}

/// Handles the user can drag in the side view (`data-drag` in Studio).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    Head,
    Rear,
}

/// How one geometry field looks and behaves now.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldState {
    pub key: &'static str,
    pub hidden: bool,
    pub disabled: bool,
    pub read_only: bool,
    /// Shown among the calculated dimensions of the "advanced" section.
    pub calculated: bool,
    pub indicator: Option<&'static str>,
    /// `geometry.field.<key>` or `geometry.extendedFork`.
    pub label: String,
    pub unit: &'static str,
    /// The full value; `None` when empty.
    pub value: Option<f64>,
    /// The value in the field (rounded to 3 decimals when read-only or calculated).
    pub displayed: Option<f64>,
    /// Studio draws a lock button next to the field.
    pub lockable: bool,
    pub lock_pressed: bool,
    pub lock_disabled: bool,
}

/// The current project as the geometry panel sees it.
pub struct Snapshot<'a> {
    pub constraints: Constraints,
    pub controls: &'a Value,
    /// `effective_geometry` of the preview.
    pub spec: &'a Value,
    pub document: &'a Value,
}

fn finite(value: &Value) -> Option<f64> {
    value.as_f64().filter(|value| value.is_finite())
}

fn round(value: f64, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (value * scale).round() / scale
}

impl<'a> Snapshot<'a> {
    /// Applied family projects expose reference geometry, not ordinary frame controls.
    pub fn applied_special(&self) -> bool {
        self.document.get("special_frame").is_some_and(|value| !value.is_null() && value != &json!(false))
    }
    /// `preview` is the core's preview result of `document`.
    pub fn new(preview: &'a Value, document: &'a Value) -> Self {
        let frame = document.get("frame").unwrap_or(document);
        let constraints = if preview["constraints"].is_object() {
            Constraints::from_value(&preview["constraints"])
        } else {
            Constraints::from_value(&frame["constraints"])
        };
        Self { constraints, controls: &preview["controls"], spec: &preview["effective_geometry"], document }
    }

    fn frame(&self) -> &'a Value {
        self.document.get("frame").unwrap_or(self.document)
    }

    /// The stored frame geometry (not the solved one).
    fn stored(&self) -> &'a Value {
        &self.frame()["geometry"]
    }

    fn control(&self, key: &str) -> Option<f64> {
        finite(&self.controls[key])
    }

    fn available(&self, key: &str) -> bool {
        self.control(key).is_some()
    }

    fn bar_available(&self) -> bool {
        self.available("handlebar_x") && self.available("handlebar_z")
    }

    fn distances_available(&self) -> bool {
        self.available("bb_to_handlebar") && self.available("saddle_to_handlebar")
    }

    fn hands_available(&self) -> bool {
        self.control("bb_to_hands").is_some_and(|value| value > 1e-8) && self.available("bb_to_hands_angle")
    }

    fn gap_available(&self) -> bool {
        self.available(REAR_GAP)
    }

    fn axle_seat_available(&self) -> bool {
        self.available(AXLE_SEAT)
    }

    fn pedal_available(&self) -> bool {
        self.available(PEDAL_HEIGHT)
    }

    fn wheels_mounted(&self) -> bool {
        self.document.get("wheels").is_some_and(|wheels| !wheels.is_null())
    }

    fn has(&self, member: &str) -> bool {
        self.document.get(member).is_some_and(|value| !value.is_null())
    }

    /// The saddle position drives the seat angle (`seatingControlsSeatAngle`).
    pub fn seating_controls_seat_angle(&self) -> bool {
        matches!(self.document["seating"]["position_control"]["mode"].as_str(), Some("saddle_xy" | "clamp_xy"))
    }

    /// A tube override replaces the catalogue tube of this role (`customizedTubeRole`).
    pub fn customized_tube(&self, key: &str) -> bool {
        let role = if SEAT_TUBE_FIELDS.contains(&key) { "seat_tube" } else { key };
        let value = &self.spec["tube_overrides"][role];
        !value.is_null() && value != &json!(false)
    }

    /// Value of a field in a geometry object (`geometryFieldValue`).
    fn field_value(geometry: &Value, key: &str) -> Option<f64> {
        match key {
            "seat_joint_inset" => Some(geometry[key].as_f64().unwrap_or(0.0)),
            _ => geometry[key].as_f64(),
        }
    }

    /// Studio's "edit the grip point" link under the position group: shown
    /// only in the hand mode, when the hands have a position.
    pub fn hand_contact_visible(&self) -> bool {
        self.hands_available() && self.constraints.mode == HAND_MODE
    }

    /// Whether a mode can be chosen now.
    pub fn mode_enabled(&self, selector: Selector, mode: &str) -> bool {
        match (selector, mode) {
            (Selector::Front, HANDLEBAR_MODE) => self.bar_available(),
            (Selector::Front, BAR_DISTANCES_MODE) => self.distances_available(),
            (Selector::Front, HAND_MODE) => self.hands_available(),
            (Selector::Rear, REAR_GAP) => self.constraints.rear_mode == REAR_GAP || self.gap_available(),
            (Selector::Rear, mode) if axle_seat_mode(mode).is_some() => {
                axle_seat_mode(&self.constraints.rear_mode).is_some() || self.axle_seat_available()
            }
            (Selector::Bb, PEDAL_HEIGHT) => self.pedal_available(),
            _ => true,
        }
    }

    /// The choices of a selector: value, label key, enabled.
    pub fn choices(&self, selector: Selector) -> Vec<(&'static str, String, bool)> {
        let pairs: Vec<(&'static str, String)> = match selector {
            Selector::Front => FRONT_MODES.iter().map(|(mode, _)| (*mode, format!("geometry.mode.{mode}"))).collect(),
            Selector::Rear => REAR_MODES.iter().map(|(mode, label)| (*mode, label.to_string())).collect(),
            Selector::Bb => BB_MODES.iter().map(|(mode, label)| (*mode, label.to_string())).collect(),
        };
        pairs.into_iter().map(|(mode, label)| (mode, label, self.mode_enabled(selector, mode))).collect()
    }

    pub fn selected(&self, selector: Selector) -> &str {
        match selector {
            Selector::Front => &self.constraints.mode,
            Selector::Rear => &self.constraints.rear_mode,
            Selector::Bb => &self.constraints.bb_mode,
        }
    }

    /// The help under a selector for its current value.
    pub fn mode_help(&self, selector: Selector, tr: &I18n) -> String {
        let value = self.selected(selector);
        let parts: Vec<String> = match selector {
            Selector::Front => [
                Some(tr.t(&format!("geometry.modeHelp.{value}"))),
                (!self.has("front_end")).then(|| tr.t("geometry.needsCockpit")),
                (value != HAND_MODE && !self.has("seating")).then(|| tr.t("geometry.needsSaddle")),
            ]
            .into_iter()
            .flatten()
            .collect(),
            Selector::Rear if axle_seat_mode(value).is_some() => vec![tr.t("geometry.axleSeatHelp")],
            Selector::Rear if value == REAR_GAP => vec![tr.t("geometry.rearGapHelp")],
            Selector::Rear => {
                let mut help = tr.t("geometry.rearModeHelp");
                if !self.axle_seat_available() {
                    help = format!("{help} {}", tr.t("geometry.needsSeatReference"));
                }
                vec![help]
            }
            Selector::Bb if value == PEDAL_HEIGHT => vec![tr.t("geometry.pedalHeightHelp")],
            Selector::Bb => {
                let mut help = tr.t("geometry.bbModeHelp");
                if !self.has("drivetrain") {
                    help = format!("{help} {}", tr.t("geometry.needsDrivetrain"));
                }
                vec![help]
            }
        };
        tr.f("geometry.modeHelp", &[("help", &parts.join(" "))])
    }

    /// The explanation under the rear wheel gap field.
    pub fn rear_gap_hint(&self, tr: &I18n) -> String {
        let detail = &self.controls["rear_wheel_gap_detail"];
        let available = self.gap_available();
        let drives = self.constraints.rear_mode == REAR_GAP;
        let body = match detail["limiting_body"].as_str() {
            Some("seat_tube") => Some("geometry.clearance.seatTube"),
            Some("bb_shell") => Some("geometry.clearance.bbShell"),
            _ => None,
        };
        let reason = detail["reason"].as_str().and_then(rear_gap_reason).unwrap_or("geometry.clearance.unavailable");
        let approx = detail["outline_error_bound_mm"].as_f64().is_some_and(|bound| bound > 0.0);
        let parts = [
            Some(tr.t("geometry.clearance.study")),
            body.filter(|_| available).map(|body| tr.f("geometry.clearance.nearest", &[("body", &tr.t(body))])),
            approx.then(|| {
                tr.f("geometry.clearance.approx", &[("value", &format_number(tr.language(), 0.01, 2, 2, false))])
            }),
            (available && self.control(REAR_GAP).is_some_and(|gap| gap < 0.0))
                .then(|| tr.t("geometry.clearance.overlap")),
            (!available).then(|| tr.t(reason)),
            (drives && available && self.constraints.bb_mode != "bb_drop").then(|| tr.t("geometry.clearance.coupled")),
            (drives && available).then(|| tr.t("geometry.clearance.drag")),
            (drives && !available).then(|| tr.t("geometry.clearance.edit")),
        ];
        let content: Vec<String> = parts.into_iter().flatten().collect();
        tr.f("geometry.clearance.hint", &[("content", &content.join(" "))])
    }

    /// The state of one field (`syncGeometry`).
    pub fn field(&self, key: &'static str, tr: &I18n) -> FieldState {
        let c = &self.constraints;
        let active = c.active();
        let mounted_wheel = self.wheels_mounted() && WHEEL_DRIVEN.contains(&key);
        let driven = HANDLEBAR_FIELDS.iter().find(|(field, _)| *field == key).map_or(
            match key {
                PEDAL_HEIGHT => "bb_drop",
                AXLE_SEAT => "seat_bend_offset",
                _ => key,
            },
            |(_, driven)| *driven,
        );
        let locked = self.applied_special()
            || c.frame_field_locked(driven)
            || c.is_locked(driven)
            || ((BAR_DISTANCE_FIELDS.contains(&key) || HAND_FIELDS.contains(&key))
                && ["reach", "stack"].iter().any(|field| c.is_locked(field)));
        let customized = self.customized_tube(key)
            || (key == "chainstay_layout"
                && !self.spec["rear_triangle"].is_null()
                && self.spec.get("rear_triangle").is_some());
        let missing_component = (key == PEDAL_HEIGHT && !self.pedal_available())
            || (HANDLEBAR_FIELDS.iter().any(|(field, _)| *field == key) && !self.bar_available())
            || (BAR_DISTANCE_FIELDS.contains(&key) && !self.distances_available())
            || (HAND_FIELDS.contains(&key) && !self.hands_available());
        let hidden = customized || missing_component;
        let label = tr.t(&format!("geometry.field.{key}"));
        let lockable = !choice_field(key) && !derived_field(key);
        let lock_pressed = c.is_locked(key);
        let lock_disabled = self.applied_special() || c.frame_field_locked(key) || self.customized_tube(key);
        if choice_field(key) {
            return FieldState {
                key,
                hidden,
                disabled: locked || customized,
                read_only: false,
                calculated: false,
                indicator: None,
                label,
                unit: "",
                value: None,
                displayed: None,
                lockable,
                lock_pressed,
                lock_disabled,
            };
        }
        let unavailable = missing_component
            || (key == REAR_GAP && !self.gap_available())
            || (key == AXLE_SEAT && !self.axle_seat_available());
        let calculated = paired_field(key) && !active.contains(&key);
        let fixed_stack = calculated && key == "stack" && c.mode == "front_center_head_length";
        let seat_driven = (key == "seat_angle" && self.seating_controls_seat_angle())
            || (key == "seat_bend_offset" && axle_seat_mode(&c.rear_mode).is_some());
        let unit = if angle_field(key) { "°" } else { "mm" };
        let indicator = if unavailable {
            Some("unavailable")
        } else if locked {
            Some("locked")
        } else if mounted_wheel {
            Some("wheel")
        } else if fixed_stack {
            Some("fixed")
        } else if calculated || seat_driven {
            Some("derived")
        } else if key == REAR_GAP {
            Some("driven")
        } else {
            None
        };
        let nominal_fork = (key == "fork_length" && self.has("front_end") && self.front_suspension())
            .then(|| self.stored()["fork_length"].as_f64())
            .flatten();
        let label = if nominal_fork.is_some() { tr.t("geometry.extendedFork") } else { label };
        let read_only = locked || calculated || mounted_wheel || seat_driven;
        let value = self.control(key).or(nominal_fork).or_else(|| Self::field_value(self.spec, key));
        let displayed = value.map(|value| if read_only || derived_field(key) { round(value, 3) } else { value });
        FieldState {
            key,
            hidden,
            disabled: customized || unavailable,
            read_only,
            calculated,
            indicator,
            label,
            unit,
            value,
            displayed,
            lockable,
            lock_pressed,
            lock_disabled,
        }
    }

    fn front_suspension(&self) -> bool {
        let suspension = &self.document["front_end"]["suspension"];
        !suspension.is_null() && suspension != &json!(false)
    }

    /// The full label: `{label} ({unit}){indicator}`.
    pub fn field_label(state: &FieldState, tr: &I18n) -> String {
        let indicator =
            state.indicator.map_or(String::new(), |indicator| format!(" · {}", tr.t(&format!("geometry.{indicator}"))));
        tr.f("geometry.dimension", &[("label", &state.label), ("unit", state.unit), ("indicator", &indicator)])
    }

    /// The current string value of a choice field.
    pub fn choice_value(&self, key: &str) -> Option<String> {
        if TUBE_FIELDS.contains(&key) {
            self.spec[key]["code"].as_str().map(str::to_string)
        } else {
            self.spec[key].as_str().map(str::to_string)
        }
    }

    /// The stored value of a choice field, as Studio compares it (`frame[key].code`).
    fn stored_choice(&self, key: &str) -> Option<String> {
        let stored = &self.stored()[key];
        if TUBE_FIELDS.contains(&key) {
            stored["code"].as_str().map(str::to_string)
        } else {
            stored.as_str().map(str::to_string)
        }
    }

    /// The `project.geometry` payload for edited number fields (`previewPayload`).
    ///
    /// `edits` are the fields the user changed, with their new text value
    /// (`None` = empty). Every other field keeps what it shows; the driving
    /// controls are always sent, unchanged ones with full precision.
    pub fn edit_payload(&self, edits: &[(&str, Option<f64>)], tr: &I18n) -> Result<Value, EditError> {
        self.payload(edits, None, tr)
    }

    /// The payload that picks a catalogue tube or the chainstay layout. Like
    /// any other frame change it keeps the driving dimensions (`previewPayload`).
    pub fn choice_payload(&self, key: &str, value: &str, tr: &I18n) -> Result<Value, EditError> {
        self.payload(&[], Some((key, value)), tr)
    }

    fn payload(
        &self,
        edits: &[(&str, Option<f64>)],
        choice: Option<(&str, &str)>,
        tr: &I18n,
    ) -> Result<Value, EditError> {
        let edited = |key: &str| edits.iter().find(|(field, _)| *field == key).map(|(_, value)| *value);
        let states: Vec<FieldState> = GROUPS
            .iter()
            .flat_map(|(_, keys)| keys.iter())
            .filter(|key| !choice_field(key))
            .map(|key| self.field(key, tr))
            .collect();
        let input = |state: &FieldState| edited(state.key).unwrap_or(state.displayed);
        // Number validity: required fields cannot be empty; the seat joint inset cannot be negative.
        for state in &states {
            if state.disabled || !edits.iter().any(|(key, _)| *key == state.key) {
                continue;
            }
            let value = input(state);
            let invalid = match value {
                None => !OPTIONAL_FIELDS.contains(&state.key),
                Some(value) => !value.is_finite() || (state.key == "seat_joint_inset" && value < 0.0),
            };
            if invalid {
                return Err(EditError { field: state.key, message: tr.t("geometry.invalid") });
            }
        }
        let state = |key: &str| states.iter().find(|state| state.key == key);
        if let (Some(upper), Some(head_id)) = (state("head_upper_od"), state("head_id")) {
            if let Some(diameter) = input(upper) {
                let bore = input(head_id).unwrap_or(f64::NAN);
                if diameter <= 30.0 || diameter >= 90.0 || diameter <= bore {
                    return Err(EditError { field: "head_upper_od", message: HEAD_UPPER_INVALID.into() });
                }
            }
        }
        let active = self.constraints.active();
        let stored = self.stored();
        let mut changes = Map::new();
        for state in &states {
            if state.disabled || state.read_only || active.contains(&state.key) {
                continue;
            }
            let value = input(state);
            if value != Self::field_value(stored, state.key) {
                changes.insert(state.key.into(), value.map_or(Value::Null, |value| json!(value)));
            }
        }
        if let Some((key, value)) = choice {
            let state = self.field(
                choice_key(key)
                    .ok_or_else(|| EditError { field: "top_tube", message: format!("Unknown choice {key}") })?,
                tr,
            );
            let current = self.stored_choice(key);
            if !state.disabled && current.as_deref() != Some(value) {
                let change = if TUBE_FIELDS.contains(&key) {
                    json!({ "code": value, "trim_start": 0, "reverse": false })
                } else {
                    json!(value)
                };
                changes.insert(key.into(), change);
            }
        }
        let mut values = Map::new();
        let mut controls_changed = false;
        for key in &active {
            let current = self.controls[*key].clone();
            let value = match (state(key), edited(key)) {
                (Some(state), Some(Some(value))) if !state.read_only && Some(value) != state.displayed => {
                    controls_changed |= Some(value) != current.as_f64();
                    json!(value)
                }
                (Some(state), Some(None)) if !state.read_only => {
                    return Err(EditError { field: state.key, message: tr.t("geometry.invalid") });
                }
                _ => current,
            };
            values.insert((*key).into(), value);
        }
        let solve = !self.constraints.frame_locked && (!changes.is_empty() || controls_changed);
        let mut payload = json!({ "changes": changes, "wheel_changes": {} });
        if solve {
            payload["mode"] = json!(self.constraints.mode);
            payload["values"] = Value::Object(values);
        }
        Ok(payload)
    }

    /// Whether a handle can be dragged now (`canDrag`).
    pub fn can_drag(&self, handle: Drag) -> bool {
        let c = &self.constraints;
        let (keys, supported): (Vec<&str>, bool) = match handle {
            Drag::Head => {
                (vec!["reach", "stack"], ["reach_stack", "effective_top_tube_stack"].contains(&c.mode.as_str()))
            }
            Drag::Rear => {
                let mut keys = vec!["chainstay", "bb_drop"];
                if axle_seat_mode(&c.rear_mode).is_some() {
                    keys.push("seat_bend_offset");
                }
                (keys, c.bb_mode == "bb_drop" && c.rear_mode != REAR_GAP)
            }
        };
        !self.applied_special() && supported && !keys.iter().any(|key| c.frame_field_locked(key) || c.is_locked(key))
    }

    /// The fields a drag to (x, y) millimetres sets (x forward, y up from the
    /// bottom bracket), rounded to 0.1 mm as Studio's inputs hold them.
    /// `None` when the rear axle would pass the bottom bracket.
    pub fn drag_edits(&self, handle: Drag, x: f64, y: f64, tr: &I18n) -> Option<Vec<(&'static str, Option<f64>)>> {
        match handle {
            Drag::Head => {
                let driving = FRONT_MODES.iter().find(|(mode, _)| *mode == self.constraints.mode)?.1[0];
                let stack = round(y, 1);
                let seat_angle = self.field("seat_angle", tr).displayed?.to_radians();
                let horizontal = if driving == "reach" { x } else { x + stack / seat_angle.tan() };
                Some(vec![(driving, Some(round(horizontal, 1))), ("stack", Some(round(stack, 1)))])
            }
            Drag::Rear => {
                if x >= 0.0 {
                    return None;
                }
                let rear =
                    axle_seat_mode(&self.constraints.rear_mode).unwrap_or(match self.constraints.rear_mode.as_str() {
                        "rear_horizontal" => "rear_horizontal",
                        REAR_GAP => REAR_GAP,
                        _ => "chainstay",
                    });
                let length = if rear == "chainstay" { x.hypot(y) } else { -x };
                Some(vec![(rear, Some(round(length, 1))), ("bb_drop", Some(round(y, 1)))])
            }
        }
    }
}

/// An edit refused before reaching the core.
#[derive(Debug, Clone, PartialEq)]
pub struct EditError {
    pub field: &'static str,
    pub message: String,
}

/// Changes of the calculated dimensions after an edit (`syncDerivedDeltas`).
/// `None` when nothing changed, so the previous list stays.
pub fn derived_deltas(previous: &Value, current: &Value) -> Option<Vec<(&'static str, f64)>> {
    let changed: Vec<(&'static str, f64)> = GROUPS
        .iter()
        .flat_map(|(_, keys)| keys.iter().copied())
        .filter(|key| paired_field(key))
        .filter_map(|key| {
            let before = finite(&previous[key])?;
            let after = finite(&current[key])?;
            ((after - before).abs() >= 0.0005).then_some((key, after - before))
        })
        .collect();
    (!changed.is_empty()).then_some(changed)
}

/// The delta rows one geometry section shows: calculated (not driving) fields of that section.
pub fn delta_rows(deltas: &[(&'static str, f64)], group: &str, snapshot: &Snapshot, tr: &I18n) -> Vec<String> {
    let active = snapshot.constraints.active();
    deltas
        .iter()
        .filter(|(key, _)| (if rear_control_field(key) { "rear" } else { "position" }) == group)
        .filter(|(key, _)| !active.contains(key) && snapshot.control(key).is_some())
        .map(|(key, delta)| {
            let unit = if angle_field(key) { "°" } else { " mm" };
            format!(
                "{} {}{unit}",
                tr.t(&format!("geometry.field.{key}")),
                format_number(tr.language(), *delta, 0, 3, true)
            )
        })
        .collect()
}

/// Which section a paired field goes to: rear controls or position.
pub fn section_of(key: &str) -> &'static str {
    if rear_control_field(key) {
        "rear"
    } else {
        "position"
    }
}

fn rear_gap_reason(message: &str) -> Option<&'static str> {
    Some(match message {
        "Seat tube outline exceeds the rear gap resolution limit" => "geometry.clearance.resolution",
        "Seat tube bend radius must exceed its radius" => "geometry.clearance.bendRadius",
        "Rear axle must remain behind the complete seat tube and BB" => "geometry.clearance.axleBehind",
        "Rear axle is inside modeled seat tube or BB" => "geometry.clearance.axleInside",
        "Rear wheel gap and ground height have no unique valid solution" => "geometry.clearance.noUniqueGap",
        "Chainstay and BB drop are derived from rear gap and ground height" => "geometry.clearance.coupledGap",
        "Axle-to-seat control requires an available reference on a standard seat tube" => {
            "geometry.clearance.standardReference"
        }
        "Axle-to-seat control requires the standard seat tube" => "geometry.clearance.standardTube",
        "Axle-to-seat control conflicts with top tube angle when the seat joint is inset" => {
            "geometry.clearance.topAngleConflict"
        }
        "Combined axle-to-seat and saddle XY require an independent front control" => "geometry.clearance.frontControl",
        "Axle-to-seat and saddle XY have no unique valid solution" => "geometry.clearance.noUniqueBend",
        "Changing the seat bend conflicts with saddle-to-handlebar distance control" => "geometry.clearance.barControl",
        "Axle-to-seat distance has no unique offset in the supported range" => "geometry.clearance.noUniqueOffset",
        "Seat bend offset is derived when axle-to-seat distance drives the geometry" => {
            "geometry.clearance.derivedOffset"
        }
        "Chainstay is derived when rear wheel gap drives the geometry" => "geometry.clearance.derivedChainstay",
        "Pedal axle height requires a mounted drivetrain" => "geometry.clearance.pedalDrivetrain",
        "Rear wheel gap must be finite" => "geometry.clearance.finiteGap",
        "Rear wheel gap is outside the supported branch" => "geometry.clearance.gapBranch",
        "Rear wheel gap has no solution on the supported branch" => "geometry.clearance.noGapSolution",
        _ => return None,
    })
}

/// Saddle position refusals (`seatingPositionErrors`).
fn seating_position_error(message: &str) -> Option<&'static str> {
    Some(match message {
        "Independent seat fit datum requires bounded coordinates and an upward XZ axis" => "seat.independentInvalid",
        "Saddle position control is unavailable with an independent fit datum" => "seat.independentControl",
        "Saddle position has no unique valid solution" => "seat.noSolution",
        "Saddle position control does not match resolved geometry" => "seat.incompatible",
        "Cannot edit exposed length while saddle position control is active" => "seat.exposureLocked",
        "Cannot edit seat angle while saddle XY control is active" => "seat.angleCalculated",
        _ => return None,
    })
}

/// Fields named by "Locked geometry fields cannot change: a, b".
fn locked_change(message: &str, field: &str) -> bool {
    message.split_once("Locked geometry fields cannot change: ").is_some_and(|(_, fields)| fields.contains(field))
}

/// A core refusal of a geometry edit in the words Studio uses (`geometryErrorMessage`).
pub fn error_message(message: &str, snapshot: &Snapshot, tr: &I18n) -> String {
    let c = &snapshot.constraints;
    let axle_seat = axle_seat_mode(&c.rear_mode).is_some();
    let key = match message {
        "Longtail deck does not provide the requested rear tyre clearance" => Some("longtail.edit.clearance"),
        "A deck ahead of the bottom bracket is a long-john layout; use project.bakfiets"
        | "The deck underside must stay above the frame origin" => Some("longtail.edit.position"),
        "Extra tube attachments contain a cycle" => Some("topology.cycle"),
        "An open frame requires a custom frame bag outline." => Some("topology.customBagRequired"),
        "Adjacent chainring bolt heads overlap or touch" => Some("geometry.error.boltHeads"),
        "Sprocket outer diameter must cover its pitch circle" => Some("geometry.error.sprocketDiameter"),
        "Handlebar distances have no stable solution on the current side of the saddle line" => {
            Some("geometry.error.barDistances")
        }
        _ if rear_stay_required(message) => Some("topology.rearStayRequired"),
        _ if message.contains("Bridge axle distance is unreachable on these stays") => {
            Some(if c.frame_locked { "geometry.error.lockedBridge" } else { "geometry.error.bridgeDistance" })
        }
        _ if message.starts_with("Fork travel must be positive") => Some("geometry.error.forkCompression"),
        _ if message.starts_with("Fork travel exceeds") => Some("geometry.error.forkTravel"),
        _ if message.starts_with("Seat joint inset must keep") => Some("geometry.error.seatInset"),
        _ if axle_seat && snapshot.seating_controls_seat_angle() && locked_change(message, "seat_angle") => {
            Some("geometry.error.lockedSeatAngle")
        }
        _ if axle_seat && locked_change(message, "seat_bend_offset") => Some("geometry.error.lockedBendOffset"),
        _ if c.rear_mode == REAR_GAP && locked_change(message, "bb_drop") => Some("geometry.error.lockedDrop"),
        _ if c.rear_mode == REAR_GAP && locked_change(message, "chainstay") => Some("geometry.error.lockedChainstay"),
        _ if message.starts_with("Hand distance must be positive")
            || message.starts_with("Hand position must be away") =>
        {
            Some("geometry.error.handDistance")
        }
        _ if [HANDLEBAR_MODE, BAR_DISTANCES_MODE, HAND_MODE].contains(&c.mode.as_str())
            && (locked_change(message, "reach") || locked_change(message, "stack")) =>
        {
            Some("geometry.error.lockedBar")
        }
        _ => rear_gap_reason(message).or_else(|| seating_position_error(message)),
    };
    key.map_or_else(|| message.to_string(), |key| tr.t(key))
}

/// `rear_(chain|seat)_(drive|left) requires a declared stay`.
fn rear_stay_required(message: &str) -> bool {
    ["rear_chain_drive", "rear_chain_left", "rear_seat_drive", "rear_seat_left"]
        .iter()
        .any(|stay| message == format!("{stay} requires a declared stay"))
}

/// A number as Studio's `Intl.NumberFormat` writes it for the interface
/// language: no grouping, comma decimals except in English, optional sign.
pub fn format_number(language: &str, value: f64, min_digits: usize, max_digits: usize, signed: bool) -> String {
    let mut text = format!("{:.*}", max_digits, value.abs());
    if max_digits > min_digits && text.contains('.') {
        let keep = text.find('.').unwrap() + 1 + min_digits;
        while text.len() > keep && text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    let zero = text.chars().all(|c| c == '0' || c == '.');
    if language != "en" {
        text = text.replace('.', ",");
    }
    let sign = if value < 0.0 && !zero {
        "-"
    } else if signed {
        "+"
    } else {
        ""
    };
    format!("{sign}{text}")
}

/// A field value as the input shows it (JavaScript number to string).
pub fn input_text(value: Option<f64>) -> String {
    value.map_or(String::new(), |value| {
        let text = format!("{value}");
        if text == "-0" {
            "0".into()
        } else {
            text
        }
    })
}

/// Parse what the user typed: empty is `None`; comma decimals are accepted.
pub fn parse_input(text: &str) -> Result<Option<f64>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.replace(',', ".").parse::<f64>().ok().filter(|value| value.is_finite()).map(Some).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;

    fn tr() -> I18n {
        I18n::new("it")
    }

    #[test]
    fn groups_and_modes_follow_studio() {
        let counts: Vec<usize> = GROUPS.iter().map(|(_, keys)| keys.len()).collect();
        assert_eq!(counts, [15, 13, 4, 7, 6, 2]);
        for (group, keys) in GROUPS {
            assert!(I18n::has(&format!("geometry.group.{group}")));
            for key in keys {
                assert!(I18n::has(&format!("geometry.field.{key}")), "{key}");
            }
        }
        for selector in Selector::ALL {
            assert!(I18n::has(selector.key().1));
        }
        for (mode, _) in FRONT_MODES {
            assert!(I18n::has(&format!("geometry.mode.{mode}")) && I18n::has(&format!("geometry.modeHelp.{mode}")));
        }
        for (_, label) in REAR_MODES.iter().chain(BB_MODES.iter()) {
            assert!(I18n::has(label), "{label}");
        }
        for indicator in ["unavailable", "locked", "wheel", "fixed", "derived", "driven"] {
            assert!(I18n::has(&format!("geometry.{indicator}")));
        }
    }

    #[test]
    fn active_controls_follow_the_three_modes() {
        let mut c = Constraints::default();
        assert_eq!(c.active(), ["reach", "stack", "chainstay", "bb_drop"]);
        c.mode = "front_center_head_length".into();
        c.rear_mode = "rear_axle_seat_horizontal".into();
        c.bb_mode = PEDAL_HEIGHT.into();
        assert_eq!(c.active(), ["front_center", "head_length", "rear_horizontal", AXLE_SEAT, PEDAL_HEIGHT]);
        c.frame_locked = true;
        assert!(
            c.frame_field_locked("reach") && !c.frame_field_locked("fork_length") && !c.frame_field_locked("rear_bsd")
        );
        c.locked_fields = vec!["reach".into()];
        assert_eq!(c.toggle_lock("reach"), json!({ "constraints": { "locked_fields": [] } }));
        assert_eq!(c.toggle_lock("stack"), json!({ "constraints": { "locked_fields": ["reach", "stack"] } }));
    }

    #[test]
    fn fields_are_driving_calculated_or_unavailable_as_in_studio() {
        let project = road();
        let s = Snapshot::new(project.preview(), project.document());
        let tr = tr();
        let reach = s.field("reach", &tr);
        assert!(!reach.read_only && !reach.calculated && reach.indicator.is_none() && reach.lockable);
        assert_eq!(reach.displayed, Some(385.0));
        assert_eq!(Snapshot::field_label(&reach, &tr), "Reach (mm)");
        let ett = s.field("effective_top_tube", &tr);
        assert!(ett.read_only && ett.calculated && !ett.lockable && ett.indicator == Some("derived"));
        assert_eq!(ett.displayed, ett.value.map(|v| round(v, 3)));
        assert!(Snapshot::field_label(&ett, &tr).ends_with(" · calcolato"));
        let head = s.field("head_angle", &tr);
        assert!(!head.read_only && !head.calculated && head.unit == "°");
        // A bare frame has no cockpit: handlebar fields are hidden and their modes unavailable.
        let bar = s.field("handlebar_x", &tr);
        assert!(bar.hidden && bar.disabled && bar.indicator == Some("unavailable"));
        assert!(!s.mode_enabled(Selector::Front, HANDLEBAR_MODE));
        assert!(!s.mode_enabled(Selector::Bb, PEDAL_HEIGHT), "no drivetrain");
        assert!(s.mode_enabled(Selector::Front, "effective_top_tube_angle"));
        let help = s.mode_help(Selector::Front, &tr);
        assert!(help.contains(&tr.t("geometry.modeHelp.reach_stack")) && help.contains(&tr.t("geometry.needsCockpit")));
        assert!(s.mode_help(Selector::Bb, &tr).ends_with(&tr.t("geometry.needsDrivetrain")));
        assert!(s.rear_gap_hint(&tr).starts_with(&tr.t("geometry.clearance.study")));
        assert_eq!(s.field("seat_joint_inset", &tr).displayed, Some(0.0));
        assert_eq!(s.choice_value("top_tube").as_deref(), s.spec["top_tube"]["code"].as_str());
    }

    #[test]
    fn editing_a_free_field_keeps_the_driving_controls() {
        let mut project = road();
        let tr = tr();
        let payload = {
            let s = Snapshot::new(project.preview(), project.document());
            s.edit_payload(&[("head_angle", Some(72.0))], &tr).unwrap()
        };
        assert_eq!(payload["changes"], json!({ "head_angle": 72.0 }));
        assert_eq!(payload["mode"], "reach_stack");
        assert_eq!(payload["values"]["reach"], json!(385.0));
        project.edit("project.geometry", payload, Some("head_angle")).unwrap();
        assert_eq!(project.value("head_angle"), Some(72.0));
        assert_eq!(project.datum("head_top"), Some((385.0, 555.0)), "reach and stack stay where they were");
    }

    #[test]
    fn a_calculated_mode_drives_the_frame_from_its_own_fields() {
        let mut project = road();
        let tr = tr();
        project
            .edit("project.geometry", json!({ "constraints": { "mode": "effective_top_tube_angle" } }), None)
            .unwrap();
        let (payload, before) = {
            let s = Snapshot::new(project.preview(), project.document());
            assert_eq!(s.constraints.mode, "effective_top_tube_angle");
            let reach = s.field("reach", &tr);
            assert!(reach.calculated && reach.read_only && reach.lockable, "reach is now calculated");
            let ett = s.field("effective_top_tube", &tr);
            assert!(!ett.read_only && !ett.calculated);
            let before = ett.value.unwrap();
            (
                s.edit_payload(&[("effective_top_tube", Some(before + 10.0))], &tr).unwrap(),
                project.preview()["controls"].clone(),
            )
        };
        assert!(payload["changes"].as_object().unwrap().is_empty());
        assert_eq!(payload["mode"], "effective_top_tube_angle");
        // The unchanged control keeps full precision.
        assert_eq!(payload["values"]["top_tube_angle"], before["top_tube_angle"]);
        project.edit("project.geometry", payload, None).unwrap();
        let after = project.preview()["controls"].clone();
        let ett = after["effective_top_tube"].as_f64().unwrap();
        assert!((ett - before["effective_top_tube"].as_f64().unwrap() - 10.0).abs() < 1e-6);
        let deltas = derived_deltas(&before, &after).unwrap();
        assert!(deltas.iter().any(|(key, delta)| *key == "reach" && *delta > 5.0));
        let s = Snapshot::new(project.preview(), project.document());
        let rows = delta_rows(&deltas, "position", &s, &tr);
        assert!(rows.iter().any(|row| row.starts_with("Reach +")), "{rows:?}");
        assert!(
            rows.iter().all(|row| !row.starts_with(&tr.t("geometry.field.effective_top_tube"))),
            "driving fields have no delta"
        );
        assert!(derived_deltas(&after, &after).is_none());
    }

    #[test]
    fn locks_make_fields_read_only_and_stop_drags() {
        let mut project = road();
        let tr = tr();
        let toggle = Snapshot::new(project.preview(), project.document()).constraints.toggle_lock("reach");
        project.edit("project.geometry", toggle, None).unwrap();
        {
            let s = Snapshot::new(project.preview(), project.document());
            let reach = s.field("reach", &tr);
            assert!(reach.read_only && reach.lock_pressed && reach.indicator == Some("locked"));
            assert!(!s.can_drag(Drag::Head) && s.can_drag(Drag::Rear));
        }
        project.edit("project.geometry", json!({ "constraints": { "frame_locked": true } }), None).unwrap();
        let s = Snapshot::new(project.preview(), project.document());
        assert!(!s.can_drag(Drag::Rear));
        let head = s.field("head_angle", &tr);
        assert!(head.read_only && head.lock_disabled && head.indicator == Some("locked"));
        let fork = s.field("fork_length", &tr);
        assert!(!fork.read_only, "the frame lock leaves fork and wheels editable");
        let payload = s.edit_payload(&[("fork_length", Some(380.0))], &tr).unwrap();
        assert!(payload.get("mode").is_none(), "a locked frame is not solved again");
        assert_eq!(payload["changes"], json!({ "fork_length": 380.0 }));
    }

    #[test]
    fn invalid_inputs_are_refused_before_the_core() {
        let project = road();
        let tr = tr();
        let s = Snapshot::new(project.preview(), project.document());
        assert_eq!(s.edit_payload(&[("head_od", None)], &tr).unwrap_err().field, "head_od");
        assert_eq!(
            s.edit_payload(&[("seat_joint_inset", Some(-1.0))], &tr).unwrap_err().message,
            tr.t("geometry.invalid")
        );
        let error = s.edit_payload(&[("head_upper_od", Some(95.0))], &tr).unwrap_err();
        assert_eq!((error.field, error.message.as_str()), ("head_upper_od", HEAD_UPPER_INVALID));
        assert!(s.edit_payload(&[("head_upper_od", None)], &tr).unwrap()["changes"].as_object().unwrap().is_empty());
        assert!(s.edit_payload(&[("bb_bore", None)], &tr).is_ok(), "the bore is optional");
    }

    #[test]
    fn drags_follow_studio_modes() {
        let mut project = road();
        let tr = tr();
        {
            let s = Snapshot::new(project.preview(), project.document());
            assert!(s.can_drag(Drag::Head) && s.can_drag(Drag::Rear));
            assert_eq!(
                s.drag_edits(Drag::Head, 400.04, 570.06, &tr).unwrap(),
                [("reach", Some(400.0)), ("stack", Some(570.1))]
            );
            assert!(s.drag_edits(Drag::Rear, 5.0, 70.0, &tr).is_none(), "the axle cannot pass the BB");
            let edits = s.drag_edits(Drag::Rear, -400.0, 70.0, &tr).unwrap();
            assert_eq!(edits, [("chainstay", Some(406.1)), ("bb_drop", Some(70.0))]);
            let payload = s.edit_payload(&edits, &tr).unwrap();
            assert_eq!(
                payload["values"],
                json!({ "reach": 385.0, "stack": 555.0, "chainstay": 406.1, "bb_drop": 70.0 })
            );
            project.edit("project.geometry", payload, None).unwrap();
        }
        assert_eq!(project.value("bb_drop"), Some(70.0));
        project
            .edit(
                "project.geometry",
                json!({ "constraints": { "mode": "effective_top_tube_stack", "rear_mode": "rear_horizontal" } }),
                None,
            )
            .unwrap();
        let s = Snapshot::new(project.preview(), project.document());
        assert!(s.can_drag(Drag::Head));
        let seat = s.field("seat_angle", &tr).displayed.unwrap().to_radians();
        let edits = s.drag_edits(Drag::Head, 390.0, 560.0, &tr).unwrap();
        assert_eq!(edits[0], ("effective_top_tube", Some(round(390.0 + 560.0 / seat.tan(), 1))));
        assert_eq!(s.drag_edits(Drag::Rear, -398.0, 70.0, &tr).unwrap()[0], ("rear_horizontal", Some(398.0)));
        let mut project = road();
        project
            .edit("project.geometry", json!({ "constraints": { "mode": "effective_top_tube_angle" } }), None)
            .unwrap();
        assert!(!Snapshot::new(project.preview(), project.document()).can_drag(Drag::Head));
    }

    #[test]
    fn catalogue_tubes_are_chosen_with_studio_payload_and_keep_the_driving_dimensions() {
        let mut project = road();
        let tr = tr();
        // A calculated mode: the tube change must keep effective top tube and its angle.
        project
            .edit("project.geometry", json!({ "constraints": { "mode": "effective_top_tube_angle" } }), None)
            .unwrap();
        let before = project.preview()["controls"].clone();
        let current = project.preview()["effective_geometry"]["top_tube"]["code"].as_str().unwrap().to_string();
        let code =
            project.engine().resources().tubes.iter().map(|tube| tube.code.clone()).find(|code| *code != current);
        let code = code.unwrap();
        let payload =
            Snapshot::new(project.preview(), project.document()).choice_payload("top_tube", &code, &tr).unwrap();
        assert_eq!(payload["changes"], json!({ "top_tube": { "code": code, "trim_start": 0, "reverse": false } }));
        assert_eq!(payload["mode"], "effective_top_tube_angle");
        assert_eq!(payload["values"]["effective_top_tube"], before["effective_top_tube"]);
        assert_eq!(payload["values"]["top_tube_angle"], before["top_tube_angle"]);
        project.edit("project.geometry", payload, None).unwrap();
        let s = Snapshot::new(project.preview(), project.document());
        assert_eq!(s.choice_value("top_tube"), Some(code));
        assert!(!s.field("top_tube", &tr).hidden);
        let after = &project.preview()["controls"];
        for key in ["effective_top_tube", "top_tube_angle", "chainstay", "bb_drop"] {
            let (a, b) = (after[key].as_f64().unwrap(), before[key].as_f64().unwrap());
            assert!((a - b).abs() < 1e-6, "{key}: {b} -> {a}");
        }
        // The chainstay layout goes through the same path.
        assert_eq!(s.choice_value("chainstay_layout").as_deref(), Some("tubular"));
        let payload = s.choice_payload("chainstay_layout", "legacy_yoke", &tr).unwrap();
        assert_eq!(payload["changes"], json!({ "chainstay_layout": "legacy_yoke" }));
        assert_eq!(payload["mode"], "effective_top_tube_angle");
        // Choosing the current value changes nothing and solves nothing.
        assert!(s.choice_payload("chainstay_layout", "tubular", &tr).unwrap().get("mode").is_none());
        // A locked frame keeps the change but does not solve the controls again.
        project.edit("project.geometry", json!({ "constraints": { "frame_locked": true } }), None).unwrap();
        let s = Snapshot::new(project.preview(), project.document());
        assert!(s.field("top_tube", &tr).disabled, "the frame lock disables the tube choice");
    }

    /// A road project with fork and cockpit, saddle and drivetrain mounted.
    fn assembled() -> crate::project::Project {
        let mut project = road();
        for operation in ["assembly.front_end", "assembly.seating", "assembly.drivetrain"] {
            project.edit(operation, json!({}), None).unwrap();
        }
        project
    }

    fn constraints(project: &mut crate::project::Project, constraints: Value) {
        project.edit("project.geometry", json!({ "constraints": constraints }), None).unwrap();
    }

    #[test]
    fn cockpit_modes_drive_the_frame_from_the_handlebar_and_hands() {
        let mut project = assembled();
        let tr = tr();
        {
            let s = Snapshot::new(project.preview(), project.document());
            for mode in [HANDLEBAR_MODE, BAR_DISTANCES_MODE, HAND_MODE] {
                assert!(s.mode_enabled(Selector::Front, mode), "{mode}");
            }
            let bar = s.field("handlebar_x", &tr);
            assert!(!bar.hidden && bar.calculated && bar.read_only && bar.indicator == Some("derived"));
            assert!(!s.mode_help(Selector::Front, &tr).contains(&tr.t("geometry.needsCockpit")));
        }
        constraints(&mut project, json!({ "mode": HANDLEBAR_MODE }));
        let (payload, x, reach) = {
            let s = Snapshot::new(project.preview(), project.document());
            let bar = s.field("handlebar_x", &tr);
            assert!(!bar.calculated && !bar.read_only && bar.indicator.is_none());
            let reach = s.field("reach", &tr);
            assert!(reach.calculated && reach.read_only);
            assert!(!s.can_drag(Drag::Head), "the head tube follows the handlebar");
            let x = bar.value.unwrap();
            (s.edit_payload(&[("handlebar_x", Some(x + 10.0))], &tr).unwrap(), x, reach.value.unwrap())
        };
        assert_eq!(payload["mode"], HANDLEBAR_MODE);
        assert_eq!(payload["values"]["handlebar_x"], json!(x + 10.0));
        project.edit("project.geometry", payload, None).unwrap();
        assert!((project.value("reach").unwrap() - reach - 10.0).abs() < 1e-6, "reach follows the handlebar");
        // Locking reach locks the handlebar field that moves it, and both distances.
        let toggle = Snapshot::new(project.preview(), project.document()).constraints.toggle_lock("reach");
        project.edit("project.geometry", toggle, None).unwrap();
        {
            let s = Snapshot::new(project.preview(), project.document());
            let bar = s.field("handlebar_x", &tr);
            assert!(bar.read_only && bar.indicator == Some("locked"));
            assert!(!s.field("handlebar_z", &tr).read_only, "stack is still free");
            let distance = s.field("bb_to_handlebar", &tr);
            assert!(distance.indicator == Some("locked"));
            assert_eq!(
                error_message("Locked geometry fields cannot change: reach", &s, &tr),
                tr.t("geometry.error.lockedBar")
            );
        }
        let toggle = Snapshot::new(project.preview(), project.document()).constraints.toggle_lock("reach");
        project.edit("project.geometry", toggle, None).unwrap();
        constraints(&mut project, json!({ "mode": BAR_DISTANCES_MODE }));
        {
            let s = Snapshot::new(project.preview(), project.document());
            assert_eq!(s.constraints.active()[..2], ["bb_to_handlebar", "saddle_to_handlebar"]);
            let distance = s.field("saddle_to_handlebar", &tr);
            assert!(!distance.read_only && !distance.calculated);
            let value = distance.value.unwrap();
            let payload = s.edit_payload(&[("saddle_to_handlebar", Some(value + 5.0))], &tr).unwrap();
            project.edit("project.geometry", payload, None).unwrap();
        }
        constraints(&mut project, json!({ "mode": HAND_MODE }));
        let s = Snapshot::new(project.preview(), project.document());
        assert!(s.hand_contact_visible());
        let hands = s.field("bb_to_hands_angle", &tr);
        assert!(!hands.read_only && hands.unit == "°");
        assert!(!s.mode_help(Selector::Front, &tr).contains(&tr.t("geometry.needsSaddle")));
        let payload = s.edit_payload(&[("bb_to_hands", Some(hands.value.unwrap() * 0.0 + 700.0))], &tr).unwrap();
        assert_eq!(payload["mode"], HAND_MODE);
        assert_eq!(payload["values"]["bb_to_hands"], json!(700.0));
    }

    #[test]
    fn pedal_height_needs_a_drivetrain_and_drives_the_bottom_bracket() {
        let mut project = road();
        let tr = tr();
        project.edit("assembly.front_end", json!({}), None).unwrap();
        {
            let s = Snapshot::new(project.preview(), project.document());
            assert!(!s.mode_enabled(Selector::Bb, PEDAL_HEIGHT));
            assert!(s.field(PEDAL_HEIGHT, &tr).hidden);
        }
        project.edit("assembly.drivetrain", json!({}), None).unwrap();
        {
            let s = Snapshot::new(project.preview(), project.document());
            assert!(s.mode_enabled(Selector::Bb, PEDAL_HEIGHT));
            let pedal = s.field(PEDAL_HEIGHT, &tr);
            assert!(!pedal.hidden && pedal.calculated);
            assert!(!s.mode_help(Selector::Bb, &tr).contains(&tr.t("geometry.needsDrivetrain")));
        }
        constraints(&mut project, json!({ "bb_mode": PEDAL_HEIGHT }));
        let s = Snapshot::new(project.preview(), project.document());
        assert_eq!(s.mode_help(Selector::Bb, &tr), tr.t("geometry.pedalHeightHelp"));
        let pedal = s.field(PEDAL_HEIGHT, &tr);
        assert!(!pedal.read_only && !pedal.calculated);
        let drop = s.field("bb_drop", &tr);
        assert!(drop.calculated && drop.read_only);
        assert!(!s.can_drag(Drag::Rear), "the rear axle drags only with BB drop");
        // Locking BB drop locks the pedal height that moves it.
        let toggle = s.constraints.toggle_lock("bb_drop");
        project.edit("project.geometry", toggle, None).unwrap();
        let s = Snapshot::new(project.preview(), project.document());
        assert_eq!(s.field(PEDAL_HEIGHT, &tr).indicator, Some("locked"));
    }

    #[test]
    fn mounted_wheels_make_tyre_fields_read_only() {
        let project = assembled();
        let tr = tr();
        assert!(project.document()["wheels"].is_object(), "an assembly mounts wheels");
        let s = Snapshot::new(project.preview(), project.document());
        for key in WHEEL_DRIVEN.iter().filter(|key| **key != "rear_tire_width") {
            let state = s.field(key, &tr);
            assert!(state.read_only && state.indicator == Some("wheel"), "{key}");
        }
        let payload = s.edit_payload(&[("head_angle", Some(72.5))], &tr).unwrap();
        let changes = payload["changes"].as_object().unwrap();
        assert!(WHEEL_DRIVEN.iter().all(|key| !changes.contains_key(*key)), "{changes:?}");
        let mut project = project;
        project.edit("project.geometry", payload, None).unwrap();
        assert_eq!(project.value("head_angle"), Some(72.5));
    }

    #[test]
    fn saddle_and_clamp_position_drive_the_seat_angle() {
        let mut project = assembled();
        let tr = tr();
        assert!(!Snapshot::new(project.preview(), project.document()).field("seat_angle", &tr).read_only);
        for mode in ["saddle_xy", "clamp_xy"] {
            let datum = if mode == "clamp_xy" { "extended_clamp" } else { "extended_saddle_reference" };
            let point = project.preview()["seating"]["datums"][datum].clone();
            let control = json!({ "mode": mode, "x_mm": point[0], "z_mm": point[2] });
            project
                .edit("project.geometry", json!({ "seating_changes": { "position_control": control } }), None)
                .unwrap();
            let s = Snapshot::new(project.preview(), project.document());
            assert!(s.seating_controls_seat_angle(), "{mode}");
            let seat = s.field("seat_angle", &tr);
            assert!(seat.read_only && seat.indicator == Some("derived"), "{mode}");
            let payload = s.edit_payload(&[("head_angle", Some(72.0))], &tr).unwrap();
            assert!(payload["changes"].get("seat_angle").is_none());
        }
    }

    #[test]
    fn axle_to_seat_modes_derive_the_bend_offset_and_respect_its_lock() {
        let mut project = road();
        let tr = tr();
        let available =
            Snapshot::new(project.preview(), project.document()).mode_enabled(Selector::Rear, "rear_axle_seat_direct");
        assert!(available, "the road seat tube has an axle-to-seat reference");
        constraints(&mut project, json!({ "rear_mode": "rear_axle_seat_direct" }));
        {
            let s = Snapshot::new(project.preview(), project.document());
            assert_eq!(s.constraints.active(), ["reach", "stack", "chainstay", AXLE_SEAT, "bb_drop"]);
            assert_eq!(s.mode_help(Selector::Rear, &tr), tr.t("geometry.axleSeatHelp"));
            let offset = s.field("seat_bend_offset", &tr);
            assert!(offset.read_only && offset.indicator == Some("derived"));
            let axle = s.field(AXLE_SEAT, &tr);
            assert!(!axle.read_only && !axle.lockable);
            assert!(s.can_drag(Drag::Rear));
            let edits = s.drag_edits(Drag::Rear, -400.0, 70.0, &tr).unwrap();
            assert_eq!(edits[0].0, "chainstay");
            let payload = s.edit_payload(&edits, &tr).unwrap();
            assert_eq!(payload["values"][AXLE_SEAT], project.preview()["controls"][AXLE_SEAT]);
        }
        let toggle = Snapshot::new(project.preview(), project.document()).constraints.toggle_lock("seat_bend_offset");
        project.edit("project.geometry", toggle, None).unwrap();
        let s = Snapshot::new(project.preview(), project.document());
        assert!(!s.can_drag(Drag::Rear), "a locked bend offset stops the rear drag");
        let axle = s.field(AXLE_SEAT, &tr);
        assert!(axle.read_only && axle.indicator == Some("locked"));
        assert_eq!(
            error_message("Locked geometry fields cannot change: seat_bend_offset", &s, &tr),
            tr.t("geometry.error.lockedBendOffset")
        );
        constraints(&mut project, json!({ "rear_mode": "rear_axle_seat_horizontal", "locked_fields": [] }));
        let s = Snapshot::new(project.preview(), project.document());
        assert_eq!(s.drag_edits(Drag::Rear, -398.0, 70.0, &tr).unwrap()[0], ("rear_horizontal", Some(398.0)));
    }

    #[test]
    fn core_refusals_use_studio_words() {
        let project = road();
        let tr = I18n::new("en");
        let s = Snapshot::new(project.preview(), project.document());
        assert_eq!(error_message("Extra tube attachments contain a cycle", &s, &tr), tr.t("topology.cycle"));
        assert_eq!(
            error_message("rear_seat_left requires a declared stay", &s, &tr),
            tr.t("topology.rearStayRequired")
        );
        assert_eq!(error_message("Fork travel exceeds 120 mm", &s, &tr), tr.t("geometry.error.forkTravel"));
        assert_eq!(error_message("Rear wheel gap must be finite", &s, &tr), tr.t("geometry.clearance.finiteGap"));
        assert_eq!(
            error_message("Cannot edit seat angle while saddle XY control is active", &s, &tr),
            tr.t("seat.angleCalculated")
        );
        assert_eq!(error_message("Saddle position has no unique valid solution", &s, &tr), tr.t("seat.noSolution"));
        assert_eq!(error_message("Something else", &s, &tr), "Something else");
    }

    #[test]
    fn numbers_are_written_like_studio() {
        assert_eq!(format_number("it", 385.04, 1, 1, false), "385,0");
        assert_eq!(format_number("en", 0.01, 2, 2, false), "0.01");
        assert_eq!(format_number("de", 12.5, 0, 3, true), "+12,5");
        assert_eq!(format_number("en", -0.25, 0, 3, true), "-0.25");
        assert_eq!(format_number("fr", 3.0, 0, 3, true), "+3");
        assert_eq!(input_text(Some(385.0)), "385");
        assert_eq!(input_text(Some(72.75)), "72.75");
        assert_eq!(input_text(None), "");
        assert_eq!(parse_input(" 72,5 "), Ok(Some(72.5)));
        assert_eq!(parse_input(""), Ok(None));
        assert!(parse_input("abc").is_err());
    }
}
