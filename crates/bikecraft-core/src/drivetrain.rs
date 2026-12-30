//! Generic crank, sprocket and pedal study envelopes and gearing metrics.
use crate::{
    interfaces::{vector, Vector},
    models::{coerce_number, FrameSpec},
    CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[path = "drive_sizing.rs"]
mod drive_sizing;
pub use drive_sizing::{BELT_PITCH_MM, EXTRA_PAIRS};
/// Accepted chainring bolt count, both ends included.
pub const CHAINRING_BOLTS: (u32, u32) = (2, 8);
/// Accepted chain pitch, both ends excluded.
pub const CHAIN_PITCH_MM: (f64, f64) = (5., 30.);
/// Every check key emitted by catalogue, drive-system and Gates reports.
pub const DRIVE_CHECK_KEYS: [&str; 49] = [
    // Old 17 (Studio `driveWizard.*` labels)
    "rear_speeds",
    "crankset_rear_speeds",
    "front_speeds",
    "largest_ring",
    "largest_cog",
    "smallest_cog",
    "capacity",
    "front_difference",
    "chainline",
    "mount",
    "clamp_diameter",
    "shift_ecosystem",
    "chain_speeds",
    "cassette_chain",
    "crankset_chain",
    "front_derailleur_chain",
    "rear_derailleur_chain",
    // New 32 (shell `driveCheck.*` labels)
    "external_sprockets",
    "primary_ratio",
    "gearbox_mount",
    "gearbox_clearance",
    "rear_old",
    "rear_dropout",
    "rear_axle",
    "rear_axle_diameter",
    "rear_torque_reaction",
    "drive_line",
    "axle_interface",
    "cassette_pairing",
    "front_chainring_min",
    "cassette_range_and_ebike",
    "motor_torque",
    "ebike_application",
    "brake_and_torque_support",
    "shell_standard",
    "shell_width",
    "shell_bore",
    "chamfer_diameter",
    "mount_mode",
    "torque_reaction",
    "chainring_interface",
    "belt",
    "front_sprocket",
    "rear_sprocket",
    "frame_opening",
    "beltline",
    "application",
    "tensioner",
    "center_distance_and_travel",
];
#[cfg(debug_assertions)]
pub(super) fn assert_drive_check_keys(checks: &serde_json::Map<String, Value>) {
    for key in checks.keys() {
        debug_assert!(
            DRIVE_CHECK_KEYS.contains(&key.as_str()),
            "unlisted drivetrain check key: {key}"
        );
    }
}
#[cfg(not(debug_assertions))]
#[inline]
pub(super) fn assert_drive_check_keys(_checks: &serde_json::Map<String, Value>) {}
#[path = "drivetrain_catalog.rs"]
pub(crate) mod drivetrain_catalog;
#[path = "front_derailleur.rs"]
mod front_derailleur;
#[path = "pedal_fit.rs"]
mod pedal_fit;
#[path = "rear_derailleur.rs"]
mod rear_derailleur;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainringBoltHeads {
    count: u32,
    bolt_circle_mm: f64,
    head_diameter_mm: f64,
    inward_projection_mm: f64,
    #[serde(default)]
    phase_offset_deg: f64,
}
impl ChainringBoltHeads {
    fn validate(&self) -> CoreResult<()> {
        let dimensions = [
            ("bolts/bolt_circle_mm", self.bolt_circle_mm, 200.),
            ("bolts/head_diameter_mm", self.head_diameter_mm, 30.),
            ("bolts/inward_projection_mm", self.inward_projection_mm, 30.),
        ];
        let out = || CoreError::validation("Chainring bolt dimensions are out of bounds");
        if !(CHAINRING_BOLTS.0..=CHAINRING_BOLTS.1).contains(&self.count) {
            return Err(out()
                .range(
                    "bolts/count",
                    CHAINRING_BOLTS.0.into(),
                    CHAINRING_BOLTS.1.into(),
                    true,
                )
                .count());
        }
        if !(-360. ..=360.).contains(&self.phase_offset_deg) {
            return Err(out()
                .range("bolts/phase_offset_deg", -360., 360., true)
                .unit("deg"));
        }
        for (field, value, max) in dimensions {
            if !(0.1 <= value && value <= max) {
                return Err(out().range(field, 0.1, max, true));
            }
        }
        if self.head_diameter_mm + 1e-9
            >= self.bolt_circle_mm * (std::f64::consts::PI / f64::from(self.count)).sin()
        {
            return Err(CoreError::validation(
                "Adjacent chainring bolt heads overlap or touch",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sprocket {
    teeth: u32,
    chainline_mm: f64,
    thickness_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    outer_diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bolt_heads: Option<ChainringBoltHeads>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InternalDrive {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    gear_index: Option<usize>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CatalogSelection {
    #[serde(skip_serializing_if = "Option::is_none")]
    internal_drive: Option<InternalDrive>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cassette_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chain_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_derailleur_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_derailleur_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_derailleur_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_derailleur_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_clamp_diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frame_fit: Option<drivetrain_catalog::FrameFit>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Drivetrain {
    pub(crate) crank_length_mm: f64,
    q_factor_mm: f64,
    crank_arm_width_mm: f64,
    crank_arm_thickness_mm: f64,
    spindle_diameter_mm: f64,
    crank_phase_deg: f64,
    chain_pitch_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    sizing: Option<drive_sizing::DriveSizing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_derailleur: Option<rear_derailleur::RearDerailleur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_derailleur: Option<front_derailleur::FrontDerailleur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pedal_fit: Option<pedal_fit::PedalFit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    catalog: Option<CatalogSelection>,
    chainrings: Vec<Sprocket>,
    cassette: Vec<Sprocket>,
    selected_chainring: usize,
    selected_cog: usize,
    cadence_rpm: f64,
    pedal_length_mm: f64,
    pedal_width_mm: f64,
    pedal_thickness_mm: f64,
}
impl Default for Drivetrain {
    fn default() -> Self {
        Self {
            crank_length_mm: 170.,
            q_factor_mm: 150.,
            crank_arm_width_mm: 25.,
            crank_arm_thickness_mm: 15.,
            spindle_diameter_mm: 24.,
            crank_phase_deg: 0.,
            chain_pitch_mm: 12.7,
            sizing: None,
            rear_derailleur: None,
            front_derailleur: None,
            pedal_fit: None,
            catalog: None,
            chainrings: vec![
                Sprocket {
                    teeth: 40,
                    chainline_mm: 47.5,
                    thickness_mm: 3.,
                    outer_diameter_mm: None,
                    bolt_heads: None,
                },
                Sprocket {
                    teeth: 24,
                    chainline_mm: 42.5,
                    thickness_mm: 3.,
                    outer_diameter_mm: None,
                    bolt_heads: None,
                },
            ],
            cassette: [11, 13, 15, 17, 19, 21, 24, 28, 32, 36]
                .into_iter()
                .zip([58., 54., 50., 46., 42., 38., 34., 30., 26., 22.])
                .map(|(teeth, chainline_mm)| Sprocket {
                    teeth,
                    chainline_mm,
                    thickness_mm: 2.,
                    outer_diameter_mm: None,
                    bolt_heads: None,
                })
                .collect(),
            selected_chainring: 0,
            selected_cog: 4,
            cadence_rpm: 90.,
            pedal_length_mm: 90.,
            pedal_width_mm: 90.,
            pedal_thickness_mm: 18.,
        }
    }
}
pub(crate) fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
    let fields = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Drivetrain must be an object or null"))?;
    for (key, v) in fields {
        if key == "chainrings" || key == "cassette" {
            if let Some(items) = v.as_array_mut() {
                for item in items {
                    if let Some(fields) = item.as_object_mut() {
                        for (name, number) in fields {
                            if name == "bolt_heads" {
                                if let Some(fields) = number.as_object_mut() {
                                    for (field, value) in fields {
                                        if field == "count" {
                                            continue;
                                        }
                                        if value.is_boolean() {
                                            return Err(CoreError::validation(
                                                "Bolt head dimensions must not be boolean",
                                            ));
                                        }
                                        coerce_number(value);
                                    }
                                }
                            } else if name != "teeth" {
                                if number.is_boolean() {
                                    return Err(CoreError::validation(
                                        "Dimensions must not be boolean",
                                    ));
                                }
                                coerce_number(number);
                            }
                        }
                    }
                }
            }
        } else if key == "sizing" {
            if let Some(data) = v.as_object_mut() {
                if let Some(pitch) = data.get_mut("belt_pitch_mm") {
                    if pitch.is_boolean() {
                        return Err(CoreError::validation("Belt pitch must be numeric"));
                    }
                    coerce_number(pitch);
                }
                if let Some(gates) = data.get_mut("gates").and_then(Value::as_object_mut) {
                    for name in [
                        "adjustment_shorter_mm",
                        "adjustment_longer_mm",
                        "motor_torque_nm",
                    ] {
                        if let Some(val) = gates.get_mut(name) {
                            if val.is_boolean() {
                                return Err(CoreError::validation(
                                    "Gates belt numeric parameters must not be boolean",
                                ));
                            }
                            if !val.is_null() {
                                coerce_number(val);
                            }
                        }
                    }
                }
            }
        } else if key == "catalog" {
            if let Some(fit) = v
                .as_object_mut()
                .and_then(|cat| cat.get_mut("frame_fit"))
                .and_then(Value::as_object_mut)
            {
                for name in [
                    "rear_axle_diameter_mm",
                    "bb_shell_chamfer_od_mm",
                    "motor_torque_nm",
                    "bb_shell_id_mm",
                    "chainring_bcd_mm",
                    "installed_chainline_mm",
                ] {
                    if let Some(val) = fit.get_mut(name) {
                        if val.is_boolean() {
                            return Err(CoreError::validation(
                                "Frame fit numeric dimensions must not be boolean",
                            ));
                        }
                        if !val.is_null() {
                            coerce_number(val);
                        }
                    }
                }
            }
        } else if key == "pedal_fit" {
            pedal_fit::PedalFit::coerce(v)?;
        } else if key == "front_derailleur" {
            if let Some(pose) = v.as_object_mut() {
                for name in [
                    "mount_height_mm",
                    "direct_spacing_mm",
                    "pitch_gap_mm",
                    "cage_length_mm",
                    "cage_width_mm",
                    "cage_angle_deg",
                    "cage_yaw_deg",
                ] {
                    if let Some(number) = pose.get_mut(name) {
                        if number.is_boolean() {
                            return Err(CoreError::validation(
                                "Front derailleur dimensions must not be boolean",
                            ));
                        }
                        coerce_number(number);
                    }
                }
            }
        } else if key == "rear_derailleur" {
            if let Some(pose) = v.as_object_mut() {
                for (name, number) in pose {
                    if name == "guide_teeth" || name == "tension_teeth" {
                        continue;
                    }
                    if number.is_boolean() {
                        return Err(CoreError::validation(
                            "Derailleur dimensions must not be boolean",
                        ));
                    }
                    coerce_number(number);
                }
            }
        } else if !["catalog", "selected_chainring", "selected_cog"].contains(&key.as_str()) {
            if v.is_boolean() {
                return Err(CoreError::validation(
                    "Drivetrain numbers must not be boolean",
                ));
            }
            coerce_number(v);
        }
    }
    Ok(())
}
impl Drivetrain {
    pub(crate) fn has_rear_derailleur(&self) -> bool {
        self.rear_derailleur.is_some()
            || self
                .catalog
                .as_ref()
                .is_some_and(|c| c.rear_derailleur_id.is_some())
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        if self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.front_clamp_diameter_mm)
            .is_some_and(|diameter| diameter <= 0.)
        {
            return Err(CoreError::validation(
                "Front derailleur clamp diameter must be positive",
            ));
        }
        if self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.frame_fit.as_ref())
            .and_then(|fit| fit.rear_axle_diameter_mm)
            .is_some_and(|diameter| diameter <= 0.)
        {
            return Err(CoreError::validation("Rear axle diameter must be positive"));
        }
        if let Some(sizing) = &self.sizing {
            sizing.validate()?;
        }
        if let Some(derailleur) = &self.rear_derailleur {
            derailleur.validate()?;
        }
        if let Some(derailleur) = &self.front_derailleur {
            derailleur.validate()?;
        }
        if let Some(fit) = &self.pedal_fit {
            fit.validate()?;
        }
        if let Some(fit) = self.catalog.as_ref().and_then(|c| c.frame_fit.as_ref()) {
            if fit
                .rear_axle_diameter_mm
                .is_some_and(|d| !d.is_finite() || d <= 0.)
            {
                return Err(CoreError::validation("Rear axle diameter must be positive"));
            }
            if fit
                .motor_torque_nm
                .is_some_and(|d| !d.is_finite() || d <= 0.)
            {
                return Err(CoreError::validation("Motor torque must be positive"));
            }
            if [
                fit.bb_shell_id_mm,
                fit.chainring_bcd_mm,
                fit.installed_chainline_mm,
            ]
            .into_iter()
            .flatten()
            .any(|d| !d.is_finite() || d <= 0.)
            {
                return Err(CoreError::validation(
                    "Bottom bracket fit dimensions must be positive",
                ));
            }
            if fit
                .bb_shell_chamfer_od_mm
                .is_some_and(|d| !d.is_finite() || !(20. ..=80.).contains(&d))
            {
                return Err(CoreError::validation(
                    "BB shell chamfer OD is out of bounds",
                ));
            }
        }
        let exclusive = [
            ("crank_length_mm", self.crank_length_mm, 50., 260.),
            ("q_factor_mm", self.q_factor_mm, 40., 300.),
            ("crank_arm_width_mm", self.crank_arm_width_mm, 5., 80.),
            (
                "crank_arm_thickness_mm",
                self.crank_arm_thickness_mm,
                2.,
                50.,
            ),
            ("spindle_diameter_mm", self.spindle_diameter_mm, 5., 50.),
            (
                "chain_pitch_mm",
                self.chain_pitch_mm,
                CHAIN_PITCH_MM.0,
                CHAIN_PITCH_MM.1,
            ),
            ("pedal_length_mm", self.pedal_length_mm, 20., 200.),
            ("pedal_width_mm", self.pedal_width_mm, 20., 200.),
            ("pedal_thickness_mm", self.pedal_thickness_mm, 5., 80.),
        ];
        let out = || CoreError::validation("Drivetrain dimensions or selection are out of bounds");
        for (field, x, min, max) in exclusive {
            if !(min < x && x < max) {
                return Err(out().range(field, min, max, false));
            }
        }
        if !(-360. ..=360.).contains(&self.crank_phase_deg) {
            return Err(out()
                .range("crank_phase_deg", -360., 360., true)
                .unit("deg"));
        }
        if !(0. ..=300.).contains(&self.cadence_rpm) {
            return Err(out().range("cadence_rpm", 0., 300., true).unit("rpm"));
        }
        if !(1..=3).contains(&self.chainrings.len())
            || !(1..=14).contains(&self.cassette.len())
            || self.selected_chainring >= self.chainrings.len()
            || self.selected_cog >= self.cassette.len()
        {
            return Err(out());
        }
        if self.q_factor_mm <= 2. * self.crank_arm_thickness_mm {
            return Err(out()
                .limit("above", "q_factor_mm", 2. * self.crank_arm_thickness_mm)
                .against("crank_arm_thickness_mm"));
        }
        if self.cassette.iter().any(|cog| cog.bolt_heads.is_some()) {
            return Err(CoreError::validation(
                "Bolt heads are supported only on chainrings",
            ));
        }
        for (cassette, list) in [(false, &self.chainrings), (true, &self.cassette)] {
            for (i, a) in list.iter().enumerate() {
                if let Some(heads) = &a.bolt_heads {
                    heads.validate()?;
                }
                let out = || CoreError::validation("Sprocket dimensions are out of bounds");
                if !(8..=100).contains(&a.teeth) {
                    return Err(out()
                        .range("teeth_count", 8., 100., true)
                        .count()
                        .sprocket(cassette, i));
                }
                if !(0. ..150.).contains(&a.chainline_mm) {
                    return Err(out()
                        .range("chainline_mm", 0., 150., false)
                        .half_open(true)
                        .sprocket(cassette, i));
                }
                if !(0. < a.thickness_mm && a.thickness_mm < 20.) {
                    return Err(out()
                        .range("thickness_mm", 0., 20., false)
                        .sprocket(cassette, i));
                }
                if let Some(diameter) = a.outer_diameter_mm {
                    if !(0. < diameter && diameter <= 1200.) {
                        return Err(
                            CoreError::validation("Sprocket dimensions are out of bounds")
                                .range("outer_diameter_mm", 0., 1200., true)
                                .half_open(false)
                                .sprocket(cassette, i),
                        );
                    }
                    if diameter + 1e-9 < 2. * pitch_radius(self.chain_pitch_mm, a.teeth) {
                        return Err(CoreError::validation(
                            "Sprocket outer diameter must cover its pitch circle",
                        ));
                    }
                }
                if list.iter().skip(i + 1).any(|b| {
                    (a.chainline_mm - b.chainline_mm).abs() < (a.thickness_mm + b.thickness_mm) / 2.
                }) {
                    return Err(CoreError::validation("Sprocket envelopes overlap axially"));
                }
            }
        }
        Ok(())
    }
}
/// Pitches a coplanar belt or chain needs at a centre distance (the sizing model).
pub(crate) fn belt_pitches(distance: f64, teeth: (f64, f64), radii: (f64, f64), pitch: f64) -> f64 {
    drive_sizing::pitches(distance, teeth, radii, pitch, 0.)
}
pub(crate) fn pitch_radius(pitch_mm: f64, teeth: u32) -> f64 {
    pitch_mm / (2. * (std::f64::consts::PI / f64::from(teeth)).sin())
}

pub(crate) fn open_loop_length(distance: f64, r1: f64, r2: f64) -> f64 {
    let diff = r1 - r2;
    2. * (distance * distance - diff * diff).sqrt()
        + std::f64::consts::PI * (r1 + r2)
        + 2. * diff * (diff / distance).asin()
}

pub(crate) struct DriveFitContext<'a> {
    pub(crate) component_presets: &'a std::collections::BTreeMap<String, Value>,
    pub(crate) rear_hub_old_mm: Option<f64>,
    pub(crate) rear_axle_diameter_mm: Option<f64>,
    pub(crate) rear_brake_kind: Option<&'static str>,
    pub(crate) rear_brake_mount: Option<&'static str>,
}

fn str_list(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn check_entry(status: &str, reason: impl Into<String>) -> Value {
    json!({"status": status, "reason": reason.into()})
}

fn summarize_checks(checks: &serde_json::Map<String, Value>) -> &'static str {
    if checks.is_empty() {
        return "unknown";
    }
    if checks.values().any(|v| v["status"] == "incompatible") {
        "incompatible"
    } else if checks.values().any(|v| v["status"] == "unknown") {
        "unknown"
    } else {
        "compatible"
    }
}

fn evaluate_hub_fit(
    s: &Drivetrain,
    record: &Value,
    cassette_record: Option<&Value>,
    frame_fit: Option<&drivetrain_catalog::FrameFit>,
    ctx: Option<&DriveFitContext<'_>>,
) -> serde_json::Map<String, Value> {
    let mut checks = serde_json::Map::new();
    let fit = &record["drivetrain"]["fit"];
    let dims = &record["dimensions_mm"];

    // 1. Rear O.L.D.
    if let Some(req_old) = dims["hub_spacing"].as_f64() {
        match ctx.and_then(|c| c.rear_hub_old_mm) {
            Some(obs) if (obs - req_old).abs() <= 1e-6 => {
                checks.insert(
                    "rear_old".into(),
                    check_entry(
                        "compatible",
                        format!("Rear hub O.L.D. {obs:.1} mm matches {req_old:.1} mm."),
                    ),
                );
            }
            Some(obs) => {
                checks.insert(
                    "rear_old".into(),
                    check_entry(
                        "incompatible",
                        format!(
                            "Rear hub O.L.D. {obs:.1} mm does not match required {req_old:.1} mm."
                        ),
                    ),
                );
            }
            None => {
                checks.insert(
                    "rear_old".into(),
                    check_entry(
                        "unknown",
                        format!("Rear hub O.L.D. not specified; hub requires {req_old:.1} mm."),
                    ),
                );
            }
        }
    }

    // 2. Axle and dropout interface
    let req_axle = dims["axle_diameter"].as_f64();
    let req_dropouts = str_list(&fit["rear_dropout"]);
    let req_axles = str_list(&fit["rear_axle"]);
    if req_axle.is_some() || !req_dropouts.is_empty() || !req_axles.is_empty() {
        let frame_axle = frame_fit.and_then(|f| f.rear_axle_diameter_mm);
        let wheel_axle = ctx.and_then(|c| c.rear_axle_diameter_mm);
        let obs_axle = frame_axle.or(wheel_axle);
        let obs_dropout = frame_fit.and_then(|f| f.rear_dropout.as_deref());
        let obs_rear_axle = frame_fit.and_then(|f| f.rear_axle.as_deref());
        if frame_axle
            .zip(wheel_axle)
            .is_some_and(|(frame, wheel)| (frame - wheel).abs() > 1e-6)
        {
            checks.insert(
                "axle_interface".into(),
                check_entry(
                    "incompatible",
                    "Declared frame and modeled rear wheel axle diameters disagree.",
                ),
            );
        } else if let (Some(req), Some(obs)) = (req_axle, obs_axle) {
            if (obs - req).abs() > 1e-6 {
                checks.insert(
                    "axle_interface".into(),
                    check_entry(
                        "incompatible",
                        format!(
                            "Rear axle diameter {obs:.1} mm does not match required {req:.1} mm."
                        ),
                    ),
                );
            }
        }
        if !checks.contains_key("axle_interface") {
            if !req_dropouts.is_empty() && obs_dropout.is_some_and(|d| !req_dropouts.contains(&d)) {
                let d = obs_dropout.unwrap();
                checks.insert(
                    "axle_interface".into(),
                    check_entry(
                        "incompatible",
                        format!(
                            "Rear dropout '{d}' is incompatible; requires {}.",
                            req_dropouts.join(", ")
                        ),
                    ),
                );
            } else if !req_axles.is_empty()
                && obs_rear_axle.is_some_and(|a| !req_axles.contains(&a))
            {
                let a = obs_rear_axle.unwrap();
                checks.insert(
                    "axle_interface".into(),
                    check_entry(
                        "incompatible",
                        format!(
                            "Rear axle '{a}' is incompatible; requires {}.",
                            req_axles.join(", ")
                        ),
                    ),
                );
            } else if (req_axle.is_none() || obs_axle.is_some())
                && (req_dropouts.is_empty() || obs_dropout.is_some())
                && (req_axles.is_empty() || obs_rear_axle.is_some())
            {
                checks.insert(
                    "axle_interface".into(),
                    check_entry(
                        "compatible",
                        "Rear dropout and axle interface match hub requirements.",
                    ),
                );
            } else {
                checks.insert(
                    "axle_interface".into(),
                    check_entry(
                        "unknown",
                        "Rear dropout or axle retention standard is not specified in frame_fit.",
                    ),
                );
            }
        }
    }

    // 3. Cassette / sprocket driver pairing
    let single_sprocket = fit["single_sprocket_pair"].as_bool() == Some(true);
    let hub_driver = fit["driver_interface"].as_str().unwrap_or("hub driver");
    let compat_drivers = str_list(&fit["compatible_cassette_drivers"]);
    if single_sprocket {
        if let Some(cass) = cassette_record {
            let cid = cass["id"].as_str().unwrap_or("");
            checks.insert(
                "cassette_pairing".into(),
                check_entry(
                    "incompatible",
                    format!("{hub_driver} accepts a single sprocket only; cassette {cid} is incompatible."),
                ),
            );
        } else if s.cassette.len() > 1 {
            checks.insert(
                "cassette_pairing".into(),
                check_entry(
                    "incompatible",
                    format!("{hub_driver} accepts a single rear sprocket only, not a {}-speed cassette.", s.cassette.len()),
                ),
            );
        } else {
            let status = match frame_fit.and_then(|f| f.rear_sprocket_interface.as_deref()) {
                Some("9_spline") => "compatible",
                Some(_) => "incompatible",
                None => "unknown",
            };
            checks.insert(
                "cassette_pairing".into(),
                check_entry(
                    status,
                    "A single rear sprocket must have the 9-spline interface.",
                ),
            );
        }
    } else if !compat_drivers.is_empty() {
        match cassette_record {
            None => {
                checks.insert(
                    "cassette_pairing".into(),
                    check_entry(
                        "unknown",
                        format!(
                            "No catalog cassette selected; verify compatibility with {hub_driver}."
                        ),
                    ),
                );
            }
            Some(cass) => {
                let cid = cass["id"].as_str().unwrap_or("");
                let cass_drivers = str_list(&cass["drivetrain"]["cassette_drivers"]);
                if cass_drivers.is_empty() {
                    checks.insert(
                        "cassette_pairing".into(),
                        check_entry(
                            "incompatible",
                            format!("Cassette {cid} does not support {hub_driver}."),
                        ),
                    );
                } else if compat_drivers.iter().any(|d| cass_drivers.contains(d)) {
                    let mut modeled: Vec<_> =
                        s.cassette.iter().map(|c| u64::from(c.teeth)).collect();
                    let mut published: Vec<_> = cass["drivetrain"]["cassette_teeth"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_u64)
                        .collect();
                    modeled.sort_unstable();
                    published.sort_unstable();
                    let check = if modeled == published {
                        check_entry(
                            "compatible",
                            format!("Cassette {cid} matches {hub_driver}."),
                        )
                    } else {
                        check_entry(
                            "incompatible",
                            "Modeled teeth differ from the selected catalog cassette.",
                        )
                    };
                    checks.insert("cassette_pairing".into(), check);
                } else {
                    checks.insert(
                        "cassette_pairing".into(),
                        check_entry(
                            "incompatible",
                            format!(
                                "Cassette {cid} requires {}, incompatible with {hub_driver}.",
                                cass_drivers.join(" / ")
                            ),
                        ),
                    );
                }
            }
        }
    }

    // 4. Minimum front chainring teeth
    if let Some(min_ring_req) = fit["min_chainring_teeth"].as_u64() {
        let min_ring = s
            .chainrings
            .iter()
            .map(|r| u64::from(r.teeth))
            .min()
            .unwrap_or(0);
        if min_ring < min_ring_req {
            checks.insert(
                "front_chainring_min".into(),
                check_entry(
                    "incompatible",
                    format!("Smallest chainring {min_ring}T is below minimum {min_ring_req}T."),
                ),
            );
        } else {
            checks.insert(
                "front_chainring_min".into(),
                check_entry(
                    "compatible",
                    format!("Smallest chainring {min_ring}T meets minimum {min_ring_req}T."),
                ),
            );
        }
    }

    // 5. Rear cog maximum and e-bike suitability
    let max_cog = s
        .cassette
        .iter()
        .map(|c| u64::from(c.teeth))
        .max()
        .unwrap_or(0);
    let ebike = frame_fit.and_then(|f| f.ebike);
    let ebike_supported = fit["ebike_supported"].as_bool();
    if ebike == Some(true) && ebike_supported == Some(false) {
        checks.insert(
            "cassette_range_and_ebike".into(),
            check_entry("incompatible", "Hub is not approved for electric bicycles."),
        );
    } else if single_sprocket {
        if let Some(max_sprocket) = fit["max_rear_sprocket_teeth"].as_u64() {
            if max_cog > max_sprocket {
                checks.insert(
                    "cassette_range_and_ebike".into(),
                    check_entry(
                        "incompatible",
                        format!("Rear sprocket {max_cog}T exceeds maximum {max_sprocket}T."),
                    ),
                );
            } else {
                checks.insert(
                    "cassette_range_and_ebike".into(),
                    check_entry(
                        "compatible",
                        format!("Rear sprocket {max_cog}T is within maximum {max_sprocket}T."),
                    ),
                );
            }
        }
    } else if let Some(max_cass) = fit["max_cassette_teeth"].as_u64() {
        let max_ebike = fit["max_cassette_teeth_ebike"].as_u64();
        if let (Some(true), Some(lim)) = (ebike, max_ebike) {
            if max_cog > lim {
                checks.insert(
                    "cassette_range_and_ebike".into(),
                    check_entry(
                        "incompatible",
                        format!("Largest rear cog {max_cog}T exceeds e-bike limit {lim}T."),
                    ),
                );
            } else {
                checks.insert(
                    "cassette_range_and_ebike".into(),
                    check_entry(
                        "compatible",
                        format!("Largest rear cog {max_cog}T is within e-bike limit {lim}T."),
                    ),
                );
            }
        } else if max_cog > max_cass {
            checks.insert(
                "cassette_range_and_ebike".into(),
                check_entry(
                    "incompatible",
                    format!("Largest rear cog {max_cog}T exceeds maximum {max_cass}T."),
                ),
            );
        } else if ebike.is_none() && max_ebike.is_some_and(|lim| max_cog > lim) {
            let lim = max_ebike.unwrap();
            checks.insert(
                "cassette_range_and_ebike".into(),
                check_entry(
                    "unknown",
                    format!("Largest rear cog {max_cog}T fits non-electric limit ({max_cass}T) but exceeds e-bike limit ({lim}T); specify frame_fit.ebike."),
                ),
            );
        } else {
            checks.insert(
                "cassette_range_and_ebike".into(),
                check_entry(
                    "compatible",
                    format!("Largest rear cog {max_cog}T is within maximum {max_cass}T."),
                ),
            );
        }
    }

    if let Some(limit) = fit["max_motor_torque_nm"]
        .as_f64()
        .filter(|_| ebike != Some(false))
    {
        let status = match frame_fit.and_then(|f| f.motor_torque_nm) {
            Some(torque) if torque <= limit => "compatible",
            Some(_) => "incompatible",
            None => "unknown",
        };
        checks.insert(
            "motor_torque".into(),
            check_entry(
                status,
                format!("Mid-drive motor torque limit is {limit} Nm."),
            ),
        );
    }
    if ebike == Some(true) && ebike_supported.is_none() {
        checks.insert(
            "ebike_application".into(),
            check_entry(
                "unknown",
                "Electric compatibility is unconfirmed for this hub variant.",
            ),
        );
    } else if ebike.is_none() && ebike_supported == Some(false) {
        checks.insert(
            "ebike_application".into(),
            check_entry(
                "unknown",
                "Specify whether the frame is for an electric bicycle.",
            ),
        );
    }

    if fit["brake_compatibility"] == "disc_only" {
        let rear_brake = ctx.and_then(|c| c.rear_brake_kind);
        let mount = ctx.and_then(|c| c.rear_brake_mount);
        let requirements = str_list(&fit["rear_torque_reaction"]);
        let support = frame_fit.and_then(|f| f.rear_torque_reaction.as_deref());
        let status =
            if rear_brake == Some("rim") || support.is_some_and(|tr| !requirements.contains(&tr)) {
                "incompatible"
            } else if rear_brake == Some("disc") && support.is_some() {
                match (support, mount) {
                    (Some("classified_flat_mount"), Some("flat_mount"))
                    | (Some("classified_post_mount"), Some("post_mount"))
                    | (Some("classified_its"), _) => "compatible",
                    _ => "incompatible",
                }
            } else {
                "unknown"
            };
        checks.insert("brake_and_torque_support".into(),
            check_entry(status, "Confirm the rear disc brake and a matching Classified external arm or internal torque support."));
    }

    checks
}

fn evaluate_bottom_bracket_fit(
    spec: &Drivetrain,
    frame: &FrameSpec,
    fit: &Value,
    obs: Option<&drivetrain_catalog::FrameFit>,
) -> serde_json::Map<String, Value> {
    let absent = drivetrain_catalog::FrameFit::default();
    let obs = obs.unwrap_or(&absent);
    let mut checks = serde_json::Map::new();
    let mut check = |key: &str, status: Option<bool>, reason: &str| {
        let status = match status {
            Some(true) => "compatible",
            Some(false) => "incompatible",
            None => "unknown",
        };
        checks.insert(key.into(), check_entry(status, reason));
    };
    check(
        "shell_standard",
        obs.bb_shell_standard
            .as_deref()
            .map(|v| str_list(&fit["bb_shell_standard"]).contains(&v)),
        "The drive requires a BSA bottom bracket shell.",
    );
    for (key, measured, requirement) in [
        ("shell_width", Some(frame.bb_width), "bb_shell_width_mm"),
        ("shell_bore", obs.bb_shell_id_mm, "bb_shell_id_mm"),
        (
            "chamfer_diameter",
            obs.bb_shell_chamfer_od_mm,
            "bb_chamfer_od_mm",
        ),
    ] {
        if let (Some(low), Some(high)) =
            (fit[requirement][0].as_f64(), fit[requirement][1].as_f64())
        {
            check(
                key,
                measured.map(|v| (low..=high).contains(&v)),
                &format!("Required dimension is {low}–{high} mm."),
            );
        }
    }
    let modes = str_list(&fit["bb_mount_modes"]);
    check(
        "mount_mode",
        obs.bb_mount_mode.as_deref().map(|v| modes.contains(&v)),
        "Confirm the selected torque-reaction mount.",
    );
    if modes.contains(&"toothed_cone") {
        check(
            "torque_reaction",
            obs.bb_shell_chamfered,
            "The toothed cone requires a right-side shell chamfer.",
        );
    }
    if modes.contains(&"torque_arm") {
        check(
            "torque_reaction",
            obs.bb_torque_arm_attached,
            "The torque arm requires an attachment on the frame.",
        );
    }
    if let Some(bcd) = fit["chainring_bcd_mm"].as_f64() {
        check(
            "chainring_interface",
            obs.chainring_bcd_mm.map(|v| (v - bcd).abs() <= 1e-6),
            "The mounted chainring must match the published spider BCD.",
        );
    }
    if let Some(expected) = fit["chainring_teeth"].as_u64() {
        check(
            "chainring_interface",
            Some(spec.chainrings.len() == 1 && u64::from(spec.chainrings[0].teeth) == expected),
            &format!("The selected drive has a single integrated {expected}T ring."),
        );
    }
    let chainline = spec.chainrings[spec.selected_chainring].chainline_mm;
    check(
        "chainline",
        obs.installed_chainline_mm
            .map(|v| (v - chainline).abs() <= 1e-6),
        "Match the modeled chainline to the fitted drive with its axle, ring and spacers.",
    );
    checks
}

pub(crate) fn resolve(
    s: &Drivetrain,
    geometry: &Value,
    frame: &FrameSpec,
    resources: &Resources,
    fit_ctx: Option<&DriveFitContext<'_>>,
) -> CoreResult<Value> {
    s.validate()?;
    let rear = vector(&geometry["points"]["rear_axle"])?;
    let radius = frame.rear_bsd / 2. + frame.rear_tire_height;
    let pitch_radius = |teeth: u32| pitch_radius(s.chain_pitch_mm, teeth);
    let rings: Vec<Vector> = s
        .chainrings
        .iter()
        .map(|part| [0., -part.chainline_mm, 0.])
        .collect();
    let cogs: Vec<Vector> = s
        .cassette
        .iter()
        .map(|part| [rear[0], -part.chainline_mm, rear[2]])
        .collect();
    let mut primitives = vec![
        json!({"id":"spindle","kind":"cylinder","start_mm":[0.,-(s.q_factor_mm-s.crank_arm_thickness_mm)/2.,0.],"end_mm":[0.,(s.q_factor_mm-s.crank_arm_thickness_mm)/2.,0.],"diameter_mm":s.spindle_diameter_mm}),
    ];
    let mut outer_envelopes = Vec::new();
    for (prefix, list, centers) in [
        ("chainring", &s.chainrings, &rings),
        ("cog", &s.cassette, &cogs),
    ] {
        for (i, (part, center)) in list.iter().zip(centers).enumerate() {
            let outer = pitch_radius(part.teeth);
            primitives.push(json!({"id":format!("{prefix}_{i}"),"kind":"annulus","center_mm":center,"axis":[0,1,0],"outer_radius_mm":outer,"inner_radius_mm":0.55*outer,"thickness_mm":part.thickness_mm}));
            if let Some(diameter) = part.outer_diameter_mm {
                outer_envelopes.push(
                    json!({"id":format!("{prefix}_{i}_outer"),"kind":"axial_cylinder",
                    "center_mm":center,"radius_mm":diameter/2.,"thickness_mm":part.thickness_mm}),
                );
            }
        }
    }
    let mut bolt_sweeps = Vec::new();
    for (index, ring) in s.chainrings.iter().enumerate() {
        let Some(heads) = &ring.bolt_heads else {
            continue;
        };
        let face_y = -ring.chainline_mm + ring.thickness_mm / 2.;
        let tip_y = face_y + heads.inward_projection_mm;
        let radius = heads.bolt_circle_mm / 2.;
        let head_radius = heads.head_diameter_mm / 2.;
        for bolt in 0..heads.count {
            let (sin, cos) = (s.crank_phase_deg
                + heads.phase_offset_deg
                + 360. * f64::from(bolt) / f64::from(heads.count))
            .to_radians()
            .sin_cos();
            let (x, z) = (radius * cos, radius * sin);
            primitives.push(
                json!({"id":format!("chainring_bolt_{index}_{bolt}"),"kind":"cylinder",
                "start_mm":[x,face_y,z],"end_mm":[x,tip_y,z],"diameter_mm":heads.head_diameter_mm}),
            );
        }
        bolt_sweeps.push(
            json!({"id":format!("chainring_{index}_bolt_sweep"),"kind":"annulus",
            "center_mm":[0.,(face_y+tip_y)/2.,0.],"inner_radius_mm":radius-head_radius,
            "outer_radius_mm":radius+head_radius,"thickness_mm":heads.inward_projection_mm}),
        );
    }
    let (sn, cs) = s.crank_phase_deg.to_radians().sin_cos();
    let mut mounts = Vec::new();
    for (side, sign, radial) in [("left", 1., [-cs, 0., -sn]), ("right", -1., [cs, 0., sn])] {
        let mount = [
            radial[0] * s.crank_length_mm,
            sign * s.q_factor_mm / 2.,
            radial[2] * s.crank_length_mm,
        ];
        mounts.push(mount);
        primitives.push(json!({"id":format!("crank_{side}"),"kind":"oriented_box","center_mm":[mount[0]/2.,sign*(s.q_factor_mm/2.-s.crank_arm_thickness_mm/2.),mount[2]/2.],"x_axis":radial,"y_axis":[0,1,0],"z_axis":[-radial[2],0.,radial[0]],"dimensions_mm":[s.crank_length_mm,s.crank_arm_thickness_mm,s.crank_arm_width_mm]}));
        primitives.push(json!({"id":format!("pedal_{side}"),"kind":"oriented_box","center_mm":[mount[0],mount[1]+sign*s.pedal_width_mm/2.,mount[2]],"x_axis":[1,0,0],"y_axis":[0,1,0],"z_axis":[0,0,1],"dimensions_mm":[s.pedal_length_mm,s.pedal_width_mm,s.pedal_thickness_mm]}));
    }
    let internal = s
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.internal_drive.as_ref());
    let internal_record = internal
        .map(|drive| resources.drivetrain_component(&drive.id, "internal_drive"))
        .transpose()?;
    let cassette_id = s
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.cassette_id.as_deref());
    // Manufacturer sources disagree on this cassette's progression. Existing
    // projects retain the binding and use their saved teeth for calculations.
    let retired_cassette = cassette_id
        .filter(|id| *id == "sram-xg-1099-11-32")
        .map(|id| json!({"id": id}));
    let cassette_record = cassette_id
        .map(|id| {
            resources
                .drivetrain_component(id, "cassette")
                .or_else(|error| retired_cassette.as_ref().ok_or(error))
        })
        .transpose()?;
    let ratios = match internal_record {
        None => vec![1.],
        Some(record) => record["drivetrain"]["ratios"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| {
                value
                    .as_f64()
                    .filter(|v| v.is_finite() && *v > 0.)
                    .ok_or_else(|| CoreError::validation("Invalid catalog internal gear ratio"))
            })
            .collect::<CoreResult<Vec<_>>>()?,
    };
    let gear = internal
        .and_then(|drive| drive.gear_index)
        .unwrap_or_default();
    if internal.and_then(|drive| drive.gear_index).is_some() && gear >= ratios.len() {
        return Err(CoreError::validation(
            "Selected internal gear index is out of range",
        ));
    }
    let input_over_output = internal_record
        .is_some_and(|record| record["drivetrain"]["ratio_convention"] == "input_over_output");
    let mut combinations = Vec::new();
    let mut selected = Value::Null;
    for (i, ring) in s.chainrings.iter().enumerate() {
        for (j, cog) in s.cassette.iter().enumerate() {
            for (g, &published_ratio) in ratios.iter().enumerate() {
                let internal_ratio = if input_over_output {
                    published_ratio.recip()
                } else {
                    published_ratio
                };
                let ratio = f64::from(ring.teeth) / f64::from(cog.teeth) * internal_ratio;
                let rollout = 2. * std::f64::consts::PI * radius * ratio;
                let mut combination = json!({"chainring_index":i,"cog_index":j,"ratio":ratio,"rollout_mm":rollout,"gear_inches":2.*radius/25.4*ratio,"gain_ratio":crate::drive_config::gain_ratio(ratio,radius,s.crank_length_mm),"speed_kph":rollout*s.cadence_rpm*60./1e6});
                if internal.is_some() {
                    combination["internal_gear_index"] = json!(g);
                    combination["internal_ratio"] = json!(internal_ratio);
                    if internal_record.is_some_and(|record| {
                        drivetrain_catalog::unofficial(record, "drivetrain.ratios")
                    }) {
                        combination["internal_ratio_provenance"] = json!("third_party");
                    }
                }
                if (i, j, g) == (s.selected_chainring, s.selected_cog, gear) {
                    selected = combination.clone();
                }
                combinations.push(combination);
            }
        }
    }
    let ring = &s.chainrings[s.selected_chainring];
    let cog = &s.cassette[s.selected_cog];
    let offset = ring.chainline_mm - cog.chainline_mm;
    let distance = rear[0].hypot(rear[2]);
    let r1 = pitch_radius(ring.teeth);
    let r2 = pitch_radius(cog.teeth);
    let diff = r1 - r2;
    let ideal = if offset.abs() <= 1e-6 && distance > diff.abs() {
        Some(open_loop_length(distance, r1, r2))
    } else {
        None
    };
    let mean =
        |list: &Vec<Sprocket>| list.iter().map(|p| p.chainline_mm).sum::<f64>() / list.len() as f64;
    let pose = s.rear_derailleur.as_ref().map(|spec| {
        rear_derailleur::resolve(
            spec,
            rings[s.selected_chainring],
            cogs[s.selected_cog],
            r1,
            r2,
            pitch_radius,
            &mut primitives,
        )
    });
    let front = s
        .front_derailleur
        .as_ref()
        .map(|spec| {
            front_derailleur::resolve(
                spec,
                geometry,
                frame.seat_od,
                &s.chainrings,
                s.selected_chainring,
                pitch_radius,
                &mut primitives,
            )
        })
        .transpose()?;
    let fit = s.pedal_fit.as_ref().map(|spec| {
        spec.resolve(
            &mounts,
            s.pedal_width_mm,
            s.pedal_thickness_mm,
            &mut primitives,
        )
    });
    let mut result = json!({"parameters":s,"datums":{"bb_origin":[0,0,0],"spindle_axis":[0,1,0],"rear_axle":rear,"chainring_centers":rings,"cog_centers":cogs,"pedal_mount_left":mounts[0],"pedal_mount_right":mounts[1]},"primitives":primitives,
        "metrics":{"selected":selected,"combinations":combinations,"chainring_pitch_radii_mm":s.chainrings.iter().map(|x|pitch_radius(x.teeth)).collect::<Vec<_>>(),"cog_pitch_radii_mm":s.cassette.iter().map(|x|pitch_radius(x.teeth)).collect::<Vec<_>>(),"front_chainline_mean_mm":mean(&s.chainrings),"rear_chainline_mean_mm":mean(&s.cassette),"front_chainline_selected_mm":ring.chainline_mm,"rear_chainline_selected_mm":cog.chainline_mm,"chainline_offset_mm":offset,"ideal_loop_length_mm":ideal,"sizing":drive_sizing::resolve(s, frame, rear, resources)},
        "warnings":["Generic drivetrain envelopes are study geometry, not manufacturer or compatibility data.","Ideal loop is a coplanar two-sprocket geometric estimate, not chain sizing, derailleur routing or belt specification.","Sprocket annuli show pitch circles, not toothed outer envelopes; spindle bearing fit is unknown."]});
    let uses_drive_system_fit = internal_record.is_some_and(|record| {
        let fit = &record["drivetrain"]["fit"];
        fit["driver_interface"].is_string() || fit["bb_mount_modes"].is_array()
    });
    let gear_preset = |kind: &str| {
        let id = fit_ctx?.component_presets.get(kind)?["id"].as_str()?;
        resources.drivetrain_component(id, kind).ok()
    };
    let surroundings = drivetrain_catalog::SurroundingDrive::from_gears(
        s.chainrings
            .iter()
            .map(|item| (item.teeth, item.chainline_mm)),
        s.cassette.iter().map(|item| item.teeth),
    )?;
    if internal_record.is_none() {
        if let Some(record) = gear_preset("crankset") {
            result["catalog"]["crankset"] =
                drivetrain_catalog::crankset_fit(record, surroundings.cog_count);
        }
    }
    if let Some(catalog) = &s.catalog {
        if let Some(record) = internal_record.filter(|_| !uses_drive_system_fit) {
            result["catalog"]["internal_drive"] = drivetrain_catalog::internal_drive(
                record,
                catalog.frame_fit.as_ref().unwrap_or(&Default::default()),
                frame,
                cog.chainline_mm,
                surroundings,
                !ratios.is_empty(),
            );
        }
        if let Some(id) = catalog.chain_id.as_deref() {
            let chain = resources.drivetrain_component(id, "chain")?;
            let component = |id: Option<&str>, kind| {
                id.and_then(|id| resources.drivetrain_component(id, kind).ok())
            };
            result["catalog"]["chain"] = drivetrain_catalog::chain_fit(
                chain,
                surroundings.cog_count,
                [
                    (
                        "cassette_chain",
                        cassette_record.or_else(|| gear_preset("cassette")),
                    ),
                    ("crankset_chain", gear_preset("crankset")),
                    (
                        "front_derailleur_chain",
                        component(catalog.front_derailleur_id.as_deref(), "front_derailleur"),
                    ),
                    (
                        "rear_derailleur_chain",
                        component(catalog.rear_derailleur_id.as_deref(), "rear_derailleur"),
                    ),
                ],
            );
        }
        for (kind, id, mount, diameter) in [
            (
                "front_derailleur",
                &catalog.front_derailleur_id,
                &catalog.front_derailleur_mount,
                catalog.front_clamp_diameter_mm,
            ),
            (
                "rear_derailleur",
                &catalog.rear_derailleur_id,
                &catalog.rear_derailleur_mount,
                None,
            ),
        ] {
            if let Some(id) = id {
                let record = resources.drivetrain_component(id, kind)?;
                result["catalog"][kind] = drivetrain_catalog::derailleur(
                    record,
                    mount.as_deref(),
                    diameter,
                    surroundings,
                    kind == "front_derailleur",
                    cassette_record.or_else(|| gear_preset("cassette")),
                );
            }
        }
    }
    if let Some(record) = internal_record.filter(|_| uses_drive_system_fit) {
        let mut entry = json!({
            "id": record["id"],
            "gearing_status": if ratios.is_empty() { "unknown" } else { "published" }
        });
        if let Some(family) = record["drivetrain"]["family"].as_str() {
            entry["family"] = json!(family);
        }
        if let Some(system_type) = record["drivetrain"]["system_type"].as_str() {
            entry["system_type"] = json!(system_type);
        }
        if !combinations.is_empty() {
            let mut min_r = f64::INFINITY;
            let mut max_r = 0.0_f64;
            for c in &combinations {
                if let Some(r) = c["ratio"].as_f64() {
                    min_r = min_r.min(r);
                    max_r = max_r.max(r);
                }
            }
            if min_r > 0. && min_r.is_finite() {
                entry["calculated_range_percent"] =
                    json!(((max_r / min_r) * 10000.).round() / 100.);
            }
        }
        let frame_fit = s.catalog.as_ref().and_then(|cat| cat.frame_fit.as_ref());
        let fit = &record["drivetrain"]["fit"];
        let checks = match record["drivetrain"]["system_type"].as_str() {
            Some("hub") if fit.is_object() => {
                evaluate_hub_fit(s, record, cassette_record, frame_fit, fit_ctx)
            }
            Some("bottom_bracket") if fit["bb_mount_modes"].is_array() => {
                evaluate_bottom_bracket_fit(s, frame, fit, frame_fit)
            }
            _ => Default::default(),
        };
        if !checks.is_empty() {
            assert_drive_check_keys(&checks);
            entry["status"] = json!(summarize_checks(&checks));
            entry["checks"] = json!(checks);
        }
        result["catalog"]["internal_drive"] = entry;
    }
    if let Some(cass) = cassette_record {
        result["catalog"]["cassette"] = json!({"id": cass["id"]});
    }
    if !bolt_sweeps.is_empty() {
        result["chainring_bolt_sweeps"] = json!(bolt_sweeps);
    }
    if !outer_envelopes.is_empty() {
        result["sprocket_outer_envelopes"] = json!(outer_envelopes);
    }
    // A belt runs straight between the selected front and rear sprockets: a
    // closed loop on the two belt pitch circles, so the drawing shows it.
    if let Some(pitch) = s
        .sizing
        .as_ref()
        .and_then(|sizing| sizing.belt_pitch())
        .filter(|_| pose.is_none())
    {
        let mut route = rear_derailleur::pair_route(
            rings[s.selected_chainring],
            crate::drivetrain::pitch_radius(pitch, ring.teeth),
            cogs[s.selected_cog],
            crate::drivetrain::pitch_radius(pitch, cog.teeth),
        );
        route["kind"] = json!("belt");
        result["drive_loop"] = route;
    }
    if let Some(pose) = pose {
        result["rear_derailleur"] = pose;
    }
    if let Some(front) = front {
        result["front_derailleur"] = front;
    }
    if let Some(fit) = fit {
        result["pedal_fit"] = fit;
    }
    Ok(result)
}

#[cfg(test)]
mod check_key_tests {
    use super::*;
    use std::collections::BTreeSet;

    fn resources() -> Resources {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn base_doc() -> Value {
        serde_json::from_str(include_str!("../../../examples/gravel-drivetrain.json")).unwrap()
    }

    fn keys_of(checks: &Value) -> BTreeSet<String> {
        checks
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect()
    }

    #[test]
    fn focused_fixtures_emit_expected_drive_check_keys_and_record_gaps() {
        let res = resources();
        let mut seen = BTreeSet::new();

        // 1. Derailleur drivetrain with crankset, cassette, chain and both derailleurs.
        let mut doc = base_doc();
        doc["component_presets"]["crankset"] = json!({"id": "shimano-fc-rx820-2"});
        doc["component_presets"]["cassette"] = json!({"id": "shimano-cs-hg710-12"});
        doc["drivetrain"]["catalog"] = json!({
            "chain_id": "shimano-cn-hg54",
            "cassette_id": "shimano-cs-hg710-12",
            "front_derailleur_id": "campagnolo-athena-11s-front-derailleur-double-2013",
            "front_derailleur_mount": "clamp_band",
            "front_clamp_diameter_mm": 35.0,
            "rear_derailleur_id": "shimano-rd-m5130-gs",
            "rear_derailleur_mount": "direct_mount"
        });
        let solved = crate::assembly::solve(&doc, &res).unwrap();
        let cat = &solved["drivetrain"]["catalog"];
        let crank_keys = keys_of(&cat["crankset"]["checks"]);
        assert_eq!(crank_keys, BTreeSet::from(["crankset_rear_speeds".into()]));
        let chain_keys = keys_of(&cat["chain"]["checks"]);
        assert_eq!(
            chain_keys,
            BTreeSet::from([
                "chain_speeds".into(),
                "cassette_chain".into(),
                "rear_derailleur_chain".into(),
            ])
        );
        let fd_keys = keys_of(&cat["front_derailleur"]["checks"]);
        assert_eq!(
            fd_keys,
            BTreeSet::from([
                "mount".into(),
                "rear_speeds".into(),
                "front_speeds".into(),
                "largest_ring".into(),
                "capacity".into(),
                "chainline".into(),
                "clamp_diameter".into(),
            ])
        );
        let rd_keys = keys_of(&cat["rear_derailleur"]["checks"]);
        assert_eq!(
            rd_keys,
            BTreeSet::from([
                "mount".into(),
                "rear_speeds".into(),
                "shift_ecosystem".into(),
                "largest_cog".into(),
                "smallest_cog".into(),
                "capacity".into(),
                "front_difference".into(),
            ])
        );
        seen.extend(crank_keys);
        seen.extend(chain_keys);
        seen.extend(fd_keys);
        seen.extend(rd_keys);

        // Front derailleur with chain_systems for front_derailleur_chain.
        let mut fd_chain_doc = doc.clone();
        fd_chain_doc["drivetrain"]["catalog"]["front_derailleur_id"] = json!("shimano-fd-rx820");
        fd_chain_doc["drivetrain"]["catalog"]["front_derailleur_mount"] = json!("braze_on");
        let solved = crate::assembly::solve(&fd_chain_doc, &res).unwrap();
        let fd_chain_keys = keys_of(&solved["drivetrain"]["catalog"]["chain"]["checks"]);
        assert!(fd_chain_keys.contains("front_derailleur_chain"), "{fd_chain_keys:?}");
        seen.extend(fd_chain_keys);

        // 2. Legacy internal hub path (with primary_ratio).
        let mut hub_doc = base_doc();
        hub_doc["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
        hub_doc["drivetrain"]["selected_chainring"] = json!(0);
        hub_doc["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
        hub_doc["drivetrain"]["selected_cog"] = json!(0);
        hub_doc["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "kindernay-vii-135-integrated"}
        });
        let solved = crate::assembly::solve(&hub_doc, &res).unwrap();
        let legacy_hub_keys = keys_of(&solved["drivetrain"]["catalog"]["internal_drive"]["checks"]);
        assert_eq!(
            legacy_hub_keys,
            BTreeSet::from([
                "external_sprockets".into(),
                "primary_ratio".into(),
                "rear_old".into(),
                "rear_dropout".into(),
                "rear_axle".into(),
                "rear_torque_reaction".into(),
                "rear_axle_diameter".into(),
                "drive_line".into(),
            ])
        );
        seen.extend(legacy_hub_keys);

        // 3. Drive-system hub path: Classified 142 (motor_torque, brake_and_torque_support) and 148 (ebike_application).
        let mut cls_doc = base_doc();
        cls_doc["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "classified-powershift-hub-142-cd27"}
        });
        let solved = crate::assembly::solve(&cls_doc, &res).unwrap();
        let cls_keys = keys_of(&solved["drivetrain"]["catalog"]["internal_drive"]["checks"]);
        assert_eq!(
            cls_keys,
            BTreeSet::from([
                "rear_old".into(),
                "axle_interface".into(),
                "cassette_pairing".into(),
                "front_chainring_min".into(),
                "cassette_range_and_ebike".into(),
                "motor_torque".into(),
                "brake_and_torque_support".into(),
            ])
        );
        seen.extend(cls_keys);

        let mut cls148 = base_doc();
        cls148["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "classified-powershift-hub-148-cd27"}
        });
        let solved = crate::assembly::solve(&cls148, &res).unwrap();
        let cls148_keys = keys_of(&solved["drivetrain"]["catalog"]["internal_drive"]["checks"]);
        assert!(cls148_keys.contains("ebike_application"), "{cls148_keys:?}");
        seen.extend(cls148_keys);

        // 4. Gearbox path (Effigear MIMIC Evo 6, no frame_fit).
        let mut gb_doc = hub_doc.clone();
        gb_doc["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "effigear-mimic-evo-6"}
        });
        let solved = crate::assembly::solve(&gb_doc, &res).unwrap();
        let gb_keys = keys_of(&solved["drivetrain"]["catalog"]["internal_drive"]["checks"]);
        assert_eq!(
            gb_keys,
            BTreeSet::from([
                "external_sprockets".into(),
                "gearbox_mount".into(),
                "gearbox_clearance".into(),
                "drive_line".into(),
            ])
        );
        seen.extend(gb_keys);

        // 5. Bottom-bracket drive (Schlumpf dimensions + toothed_cone + torque_arm + bcd).
        let mut bb_doc = hub_doc.clone();
        bb_doc["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "schlumpf-speed-drive-34t"}
        });
        let solved = crate::assembly::solve(&bb_doc, &res).unwrap();
        let bb_keys = keys_of(&solved["drivetrain"]["catalog"]["internal_drive"]["checks"]);
        assert_eq!(
            bb_keys,
            BTreeSet::from([
                "shell_standard".into(),
                "shell_width".into(),
                "shell_bore".into(),
                "chamfer_diameter".into(),
                "mount_mode".into(),
                "torque_reaction".into(),
                "chainring_interface".into(),
                "chainline".into(),
            ])
        );
        seen.extend(bb_keys);

        let mut bb_arm = hub_doc.clone();
        bb_arm["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "schlumpf-mountain-drive-arm-110"}
        });
        let solved = crate::assembly::solve(&bb_arm, &res).unwrap();
        let bb_arm_keys = keys_of(&solved["drivetrain"]["catalog"]["internal_drive"]["checks"]);
        assert!(bb_arm_keys.contains("torque_reaction") && bb_arm_keys.contains("chainring_interface"));

        // 6. Gates belt sizing with both sprockets.
        let mut gates_doc = hub_doc.clone();
        gates_doc["drivetrain"]["chainrings"] = json!([{"teeth": 39, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
        gates_doc["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
        gates_doc["drivetrain"]["catalog"] = Value::Null;
        gates_doc["drivetrain"]["sizing"] = json!({
            "mode": "belt",
            "belt_pitch_mm": 11.0,
            "gates": {
                "product_line": "CDX",
                "belt_part_number": "11M-108T-12CTS BLUE",
                "front_sprocket_part_number": "CT11394AA",
                "rear_sprocket_part_number": "CT1119SMN"
            }
        });
        let solved = crate::assembly::solve(&gates_doc, &res).unwrap();
        let gates_keys = keys_of(&solved["drivetrain"]["metrics"]["sizing"]["gates"]["checks"]);
        assert_eq!(
            gates_keys,
            BTreeSet::from([
                "belt".into(),
                "front_sprocket".into(),
                "rear_sprocket".into(),
                "frame_opening".into(),
                "beltline".into(),
                "application".into(),
                "tensioner".into(),
                "center_distance_and_travel".into(),
            ])
        );
        seen.extend(gates_keys);

        // Zero shipped catalog cranksets publish interfaces.chain_systems, so crankset_chain stays source-only.
        let all: BTreeSet<String> = DRIVE_CHECK_KEYS.iter().map(|s| (*s).to_owned()).collect();
        let missing: Vec<_> = all.difference(&seen).cloned().collect();
        assert_eq!(missing, vec!["crankset_chain".to_owned()]);
    }
}
