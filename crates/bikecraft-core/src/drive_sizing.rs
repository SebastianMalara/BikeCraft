//! Discrete chain and belt sizing in the frame reference.
use super::{Drivetrain, Sprocket};
use crate::{interfaces::Vector, models::FrameSpec, CoreError, CoreResult, Resources};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    f64::consts::{PI, TAU},
};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Derailleur,
    SingleSpeed,
    Belt,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GatesBeltConfig {
    pub(super) product_line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) belt_part_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) front_sprocket_part_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) rear_sprocket_part_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) front_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) rear_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) frame_test_passed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) frame_opening: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) tensioner_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) adjustment_shorter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) adjustment_longer_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) application: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) motor_torque_nm: Option<f64>,
}

impl GatesBeltConfig {
    fn validate(&self) -> CoreResult<()> {
        const LINES: &[&str] = &["CDX", "CDX:BLACK", "CDX:EXP", "CDX:SL", "CDC", "CDN", "ST"];
        if !LINES.contains(&self.product_line.as_str()) {
            return Err(CoreError::validation(
                "Gates product_line must be one of CDX, CDX:BLACK, CDX:EXP, CDX:SL, CDC, CDN, ST",
            ));
        }
        if let Some(opening) = &self.frame_opening {
            const OPENINGS: &[&str] = &[
                "none",
                "frame_split",
                "splittable_stay",
                "elevated_chainstay",
                "unknown",
            ];
            if !OPENINGS.contains(&opening.as_str()) {
                return Err(CoreError::validation(
                    "Unsupported Gates frame_opening value",
                ));
            }
        }
        if let Some(tensioner) = &self.tensioner_kind {
            const TENSIONERS: &[&str] = &[
                "none",
                "sliding_dropout",
                "horizontal_dropout",
                "eccentric_bb",
                "eccentric_hub",
                "unknown",
            ];
            if !TENSIONERS.contains(&tensioner.as_str()) {
                return Err(CoreError::validation(
                    "Unsupported Gates tensioner_kind value",
                ));
            }
        }
        if let Some(app) = &self.application {
            const APPS: &[&str] = &[
                "urban",
                "commuter",
                "mtb",
                "gravel",
                "trekking",
                "cargo",
                "tandem",
                "single_speed",
                "igh",
                "gearbox",
                "mid_motor_ebike",
                "hub_motor_ebike",
            ];
            if !APPS.contains(&app.as_str()) {
                return Err(CoreError::validation("Unsupported Gates application value"));
            }
        }
        for (value, label) in [
            (self.adjustment_shorter_mm, "adjustment_shorter_mm"),
            (self.adjustment_longer_mm, "adjustment_longer_mm"),
        ] {
            if let Some(v) = value {
                if !v.is_finite() || !(0. ..=200.).contains(&v) {
                    return Err(CoreError::validation(format!(
                        "Gates {label} must be in [0, 200] mm"
                    )));
                }
            }
        }
        if let Some(torque) = self.motor_torque_nm {
            if !torque.is_finite() || !(0. ..=300.).contains(&torque) {
                return Err(CoreError::validation(
                    "Gates motor_torque_nm must be in [0, 300] Nm",
                ));
            }
        }
        Ok(())
    }
}

/// Accepted belt pitch, both ends excluded.
pub const BELT_PITCH_MM: (f64, f64) = (5., 30.);
/// Accepted extra chain pairs, both ends included.
pub const EXTRA_PAIRS: (i32, i32) = (-10, 10);

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct DriveSizing {
    mode: Mode,
    extra_pairs: Option<i32>,
    belt_pitch_mm: f64,
    belt_teeth: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gates: Option<GatesBeltConfig>,
}

impl DriveSizing {
    /// The belt pitch when the drive is a belt.
    pub(super) fn belt_pitch(&self) -> Option<f64> {
        (self.mode == Mode::Belt).then_some(self.belt_pitch_mm)
    }
}

impl Default for DriveSizing {
    fn default() -> Self {
        Self {
            mode: Mode::Derailleur,
            extra_pairs: None,
            belt_pitch_mm: 11.,
            belt_teeth: vec![],
            gates: None,
        }
    }
}

impl DriveSizing {
    pub(super) fn validate(&self) -> CoreResult<()> {
        let (min, max) = BELT_PITCH_MM;
        if !(min < self.belt_pitch_mm && self.belt_pitch_mm < max) {
            return Err(CoreError::validation("Belt pitch is out of bounds").range(
                "belt_pitch_mm",
                min,
                max,
                false,
            ));
        }
        let (min, max) = EXTRA_PAIRS;
        if self.extra_pairs.is_some_and(|n| !(min..=max).contains(&n)) {
            return Err(
                CoreError::validation("Extra chain pairs must be between -10 and 10").range(
                    "extra_pairs",
                    min.into(),
                    max.into(),
                    true,
                ),
            );
        }
        if self.belt_teeth.len() > 30
            || self.belt_teeth.iter().any(|n| !(8..=1000).contains(n))
            || self.belt_teeth.iter().collect::<BTreeSet<_>>().len() != self.belt_teeth.len()
        {
            return Err(CoreError::validation(
                "Belt tooth counts must be distinct integers from 8 to 1000",
            ));
        }
        if let Some(gates) = &self.gates {
            if self.mode != Mode::Belt {
                return Err(CoreError::validation(
                    "Gates selection requires belt sizing mode",
                ));
            }
            gates.validate()?;
        }
        Ok(())
    }
}

fn largest(list: &[Sprocket]) -> usize {
    // Preserve the first index on ties, as in the Python reference.
    list.iter()
        .enumerate()
        .max_by_key(|(i, part)| (part.teeth, std::cmp::Reverse(*i)))
        .unwrap()
        .0
}

fn travel(frame: &FrameSpec, axle: Vector, distance: f64) -> (&'static str, f64, f64) {
    if let Some(d) = frame
        .rear_triangle
        .as_ref()
        .map(|r| &r.dropouts)
        .filter(|d| d.mode == "slider")
    {
        let lo = -axle[0] + d.slider_min_mm - d.slider_position_mm;
        let hi = -axle[0] + d.slider_max_mm - d.slider_position_mm;
        if lo > 0. {
            return ("slider", lo.hypot(axle[2]), hi.hypot(axle[2]));
        }
    }
    ("fixed", distance, distance)
}

pub(super) fn pitches(
    distance: f64,
    teeth: (f64, f64),
    radii: (f64, f64),
    pitch: f64,
    offset: f64,
) -> f64 {
    let difference = radii.0 - radii.1;
    let angle = (difference / distance).asin();
    let tangent = ((distance - difference) * (distance + difference)).sqrt();
    2. * tangent.hypot(offset) / pitch + (teeth.0 + teeth.1) / 2. + (teeth.0 - teeth.1) * angle / PI
}

fn fit(
    count: f64,
    pitch: f64,
    minimum_center: f64,
    at: impl Fn(f64) -> f64,
    distance: f64,
    bounds: (f64, f64),
) -> Value {
    let (mut lo, mut hi) = (minimum_center, count * pitch);
    let target = (count > at(lo)).then(|| {
        for _ in 0..60 {
            let mid = (lo + hi) / 2.;
            if at(mid) < count {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.
    });
    let (min, max) = bounds;
    json!({"center_distance_mm":target,"delta_mm":target.map(|c|c-distance),
        "within_travel":target.is_some_and(|c|(min-1e-7..=max+1e-7).contains(&c)),
        "shorter_travel_mm":target.map(|c|c-min),"longer_travel_mm":target.map(|c|max-c)})
}

pub(super) fn resolve(
    spec: &Drivetrain,
    frame: &FrameSpec,
    axle: Vector,
    resources: &Resources,
) -> Value {
    let defaults = DriveSizing::default();
    let settings = spec.sizing.as_ref().unwrap_or(&defaults);
    let mode = settings.mode;
    let (front, rear) = if mode == Mode::Derailleur {
        (largest(&spec.chainrings), largest(&spec.cassette))
    } else {
        (spec.selected_chainring, spec.selected_cog)
    };
    let ring = &spec.chainrings[front];
    let cog = &spec.cassette[rear];
    let teeth = (f64::from(ring.teeth), f64::from(cog.teeth));
    let offset = ring.chainline_mm - cog.chainline_mm;
    let distance = axle[0].hypot(axle[2]);
    let (kind, min, max) = travel(frame, axle, distance);
    let mut base = json!({"mode":mode,"chainring_index":front,"cog_index":rear,
        "front_teeth":ring.teeth,"rear_teeth":cog.teeth,"center_distance_mm":distance,
        "chainline_offset_mm":offset,"travel":{"kind":kind,"min_mm":min,"max_mm":max}});
    if let Some(config) = &settings.gates {
        return resolve_gates(config, frame, base, resources);
    }
    let outcome = if mode != Mode::Belt {
        let pitch = spec.chain_pitch_mm;
        let radius = |n: f64| pitch / (2. * (PI / n).sin());
        let radii = (radius(teeth.0), radius(teeth.1));
        if distance <= radii.0 + radii.1 {
            json!({"status":"overlapping_sprockets"})
        } else {
            let at = |c| pitches(c, teeth, radii, pitch, offset);
            let estimate = at(distance);
            let minimum = 2 * ((estimate - 1e-10) / 2.).ceil() as i32;
            let extra = settings
                .extra_pairs
                .unwrap_or(i32::from(mode == Mode::Derailleur));
            let count = minimum + 2 * extra;
            let status = if count < minimum {
                "below_minimum"
            } else {
                "estimate"
            };
            let mut result = json!({"status":status,"pitch_mm":pitch,"estimated_pitches":estimate,
                "minimum_links":minimum,"extra_pairs":extra,"links":count,"length_mm":f64::from(count)*pitch});
            if mode == Mode::SingleSpeed {
                result["fixed_chain_fit"] = if offset.abs() <= 1e-6 {
                    fit(
                        f64::from(count),
                        pitch,
                        radii.0 + radii.1,
                        at,
                        distance,
                        (min, max),
                    )
                } else {
                    Value::Null
                };
            }
            result
        }
    } else {
        let pitch = settings.belt_pitch_mm;
        let radii = (teeth.0 * pitch / TAU, teeth.1 * pitch / TAU);
        if offset.abs() > 1e-6 {
            json!({"status":"not_coplanar","candidates":[]})
        } else if distance <= radii.0 + radii.1 {
            json!({"status":"overlapping_sprockets","candidates":[]})
        } else {
            let at = |c| pitches(c, teeth, radii, pitch, 0.);
            let nominal = at(distance);
            let (counts, basis) = if settings.belt_teeth.is_empty() {
                let rounded = nominal.round();
                let counts = if (nominal - rounded).abs() <= 1e-10 {
                    BTreeSet::from([rounded as u32])
                } else {
                    BTreeSet::from([nominal.floor() as u32, nominal.ceil() as u32])
                };
                (counts, "theoretical")
            } else {
                (settings.belt_teeth.iter().copied().collect(), "supplied")
            };
            let candidates: Vec<Value> = counts
                .into_iter()
                .map(|n| {
                    let mut candidate = fit(
                        f64::from(n),
                        pitch,
                        radii.0 + radii.1,
                        at,
                        distance,
                        (min, max),
                    );
                    candidate["teeth"] = json!(n);
                    candidate["length_mm"] = json!(f64::from(n) * pitch);
                    candidate
                })
                .collect();
            json!({"status":"estimate","pitch_mm":pitch,"nominal_teeth":nominal,
                "candidate_basis":basis,"candidates":candidates})
        }
    };
    base.as_object_mut()
        .unwrap()
        .extend(outcome.as_object().unwrap().clone());
    base
}

fn gates_application(
    config: &GatesBeltConfig,
    rear_teeth: u64,
    uses_cdn_sprocket: bool,
) -> Option<bool> {
    let app = config.application.as_deref()?;
    let pedal = matches!(
        app,
        "urban" | "commuter" | "single_speed" | "igh" | "hub_motor_ebike"
    );
    if matches!(app, "gravel" | "tandem" | "cargo") {
        return None;
    }
    if uses_cdn_sprocket {
        return Some(pedal && rear_teeth >= 22);
    }
    match config.product_line.as_str() {
        "CDN" | "ST" => Some(pedal && rear_teeth >= 22),
        "CDC" if rear_teeth < 20 => Some(false),
        "CDC" if app == "mid_motor_ebike" => {
            if config.motor_torque_nm.is_some_and(|torque| torque > 75.)
                || config.frame_test_passed == Some(false)
            {
                Some(false)
            } else {
                config.motor_torque_nm.and(config.frame_test_passed)
            }
        }
        "CDC" => Some(pedal || app == "gearbox"),
        _ if rear_teeth < 19 => Some(false),
        _ if app == "mid_motor_ebike" => config
            .motor_torque_nm
            .filter(|torque| *torque <= 100.)
            .map(|_| true),
        _ => Some(true),
    }
}

fn resolve_gates(
    config: &GatesBeltConfig,
    frame: &FrameSpec,
    mut base: Value,
    resources: &Resources,
) -> Value {
    let line = config.product_line.as_str();
    let belt_line = if line.starts_with("CDX") { "CDX" } else { line };
    let allowed_line = |part| {
        part == line
            || part == belt_line
            || matches!((belt_line, part), ("CDX", "CDN") | ("CDN", "CDX"))
    };
    let profile = if line == "ST" {
        "side_track"
    } else {
        "center_track"
    };
    let distance = base["center_distance_mm"].as_f64().unwrap();
    let offset = base["chainline_offset_mm"].as_f64().unwrap();
    let f = base["front_teeth"].as_u64().unwrap();
    let r = base["rear_teeth"].as_u64().unwrap();
    let catalog = || {
        resources
            .drivetrain_components
            .values()
            .filter(|row| row["brand"] == "Gates")
    };
    let mut belts: Vec<_> = catalog()
        .filter(|row| {
            row["kind"] == "belt"
                && row["drivetrain"]["product_line"] == belt_line
                && config
                    .belt_part_number
                    .as_deref()
                    .is_none_or(|sku| row["sku"] == sku)
        })
        .collect();
    belts.sort_by_key(|row| row["drivetrain"]["teeth"].as_u64());
    let mut checks = serde_json::Map::new();
    let mut check = |key: &str, passed: Option<bool>, reason: &str| {
        let status = match passed {
            Some(true) => "compatible",
            Some(false) => "incompatible",
            None => "unknown",
        };
        checks.insert(key.into(), json!({"status":status,"reason":reason}));
    };
    check(
        "belt",
        Some(!belts.is_empty()),
        "Belt part number must belong to the selected line.",
    );
    let mut selected = serde_json::Map::new();
    let mut uses_cdn_sprocket = false;
    for (position, sku, observed, teeth) in [
        (
            "front",
            &config.front_sprocket_part_number,
            &config.front_mount,
            f,
        ),
        (
            "rear",
            &config.rear_sprocket_part_number,
            &config.rear_mount,
            r,
        ),
    ] {
        let row = sku.as_ref().and_then(|sku| {
            catalog().find(|row| {
                row["kind"] == "belt_sprocket"
                    && row["sku"] == sku.as_str()
                    && row["interfaces"]["position"] == position
            })
        });
        let passed = if let Some(row) = row {
            selected.insert(position.into(), row["id"].clone());
            let metadata = &row["drivetrain"];
            uses_cdn_sprocket |= metadata["product_line"] == "CDN";
            if !metadata["product_line"].as_str().is_some_and(allowed_line)
                || metadata["tracking_profile"] != profile
                || metadata["teeth"] != teeth
                || row["dimensions_mm"]["bb_width"]
                    .as_f64()
                    .is_some_and(|width| width != frame.bb_width)
            {
                Some(false)
            } else {
                observed
                    .as_ref()
                    .map(|mount| row["interfaces"]["mount"] == mount.as_str())
            }
        } else {
            sku.as_ref().map(|_| false)
        };
        check(
            &format!("{position}_sprocket"),
            passed,
            "Confirm the Gates sprocket, modeled tooth count and mounting interface.",
        );
    }
    let opening = match config.frame_opening.as_deref() {
        Some("frame_split" | "splittable_stay") => Some(true),
        Some("none") => Some(false),
        _ => None,
    };
    check(
        "frame_opening",
        opening,
        "The continuous belt requires a confirmed opening in the rear triangle.",
    );
    check(
        "beltline",
        Some(offset.abs() <= 1e-6),
        "Modeled front and rear beltlines must be coplanar.",
    );
    check(
        "application",
        gates_application(config, r, uses_cdn_sprocket),
        "Check the selected product line against Gates application limits.",
    );

    let slider = base["travel"]["kind"] == "slider";
    let mechanism = config
        .tensioner_kind
        .as_deref()
        .or(slider.then_some("sliding_dropout"));
    let bounds = match mechanism {
        Some("none") => Some((distance, distance)),
        Some("sliding_dropout") if slider => Some((
            base["travel"]["min_mm"].as_f64().unwrap(),
            base["travel"]["max_mm"].as_f64().unwrap(),
        )),
        Some(kind) if kind != "unknown" => config
            .adjustment_shorter_mm
            .zip(config.adjustment_longer_mm)
            .map(|(shorter, longer)| (distance - shorter, distance + longer)),
        _ => None,
    };
    check(
        "tensioner",
        bounds.map(|_| mechanism != Some("none")),
        "Confirm a tensioning mechanism and its usable center-distance range.",
    );

    let pitch = 11.;
    let teeth = (f as f64, r as f64);
    let radii = (teeth.0 * pitch / TAU, teeth.1 * pitch / TAU);
    let minimum = radii.0 + radii.1;
    let mut candidates = Vec::new();
    if offset.abs() <= 1e-6 && distance > minimum {
        for row in belts {
            let Some(n) = row["drivetrain"]["teeth"].as_u64() else {
                continue;
            };
            let at = |center| pitches(center, teeth, radii, pitch, 0.);
            let mut candidate = fit(
                n as f64,
                pitch,
                minimum,
                at,
                distance,
                bounds.unwrap_or((distance, distance)),
            );
            let target = candidate["center_distance_mm"].as_f64();
            let adequate = bounds.map(|(lo, hi)| {
                target.is_some_and(|c| lo <= c - 10. + 1e-7 && hi >= c + 2. - 1e-7)
            });
            if bounds.is_none() {
                for key in ["within_travel", "shorter_travel_mm", "longer_travel_mm"] {
                    candidate[key] = Value::Null;
                }
            }
            candidate["teeth"] = json!(n);
            candidate["length_mm"] = row["dimensions_mm"]["pitch_length"].clone();
            candidate["id"] = row["id"].clone();
            candidate["part_number"] = row["sku"].clone();
            candidate["tensioning_range_ok"] = json!(adequate);
            candidates.push(candidate);
        }
    }
    let travel_fit = match bounds {
        _ if distance <= minimum => Some(false),
        Some(_) if !candidates.is_empty() => {
            Some(candidates.iter().any(|c| c["tensioning_range_ok"] == true))
        }
        _ => None,
    };
    check("center_distance_and_travel", travel_fit,
          "At nominal center distance, allow 10 mm shorter for installation and 2 mm longer for tensioning.");
    base["status"] = json!(match super::summarize_checks(&checks) {
        "compatible" => "verified",
        status => status,
    });
    base["pitch_mm"] = json!(pitch);
    base["candidate_basis"] = json!("gates_catalog");
    base["candidates"] = json!(candidates);
    base["gates"] =
        json!({"product_line":line,"belt_line":belt_line,"sprockets":selected,"checks":checks});
    base
}
