//! Generic rear-triangle envelopes and frame-relative dropout datums.
use crate::{models::FrameSpec, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f64::consts::PI;

pub use crate::catalog_stay::{CatalogBend, CatalogTube};

type P = [f64; 3];
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: P) -> CoreResult<P> {
    let n = norm(a);
    if n < 1e-8 {
        Err(CoreError::geometry("Degenerate stay path"))
    } else {
        Ok(mul(a, 1. / n))
    }
}
fn invalid<T>(msg: &str) -> CoreResult<T> {
    Err(CoreError::validation(msg))
}
fn geometry<T>(msg: &str) -> CoreResult<T> {
    Err(CoreError::geometry(msg))
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropoutHood {
    pub diameter_mm: f64,
    pub center_x_mm: f64,
    pub center_z_mm: f64,
    pub inward_limit_mm: f64,
    pub outward_limit_mm: f64,
}
impl DropoutHood {
    fn valid(&self) -> bool {
        self.diameter_mm > 2.
            && self.diameter_mm < 160.
            && [
                self.center_x_mm,
                self.center_z_mm,
                self.inward_limit_mm,
                self.outward_limit_mm,
            ]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 100.)
            && self.outward_limit_mm - self.inward_limit_mm > 0.1
    }

    fn contains(&self, x: f64, outward: f64, z: f64) -> bool {
        (self.inward_limit_mm..=self.outward_limit_mm).contains(&outward)
            && (x - self.center_x_mm).hypot(z - self.center_z_mm) < self.diameter_mm / 2.
    }

    fn envelope(&self, carrier: P, reference_y: f64, sign: f64) -> Value {
        let point = |offset| {
            [
                carrier[0] + self.center_x_mm,
                reference_y + sign * offset,
                carrier[2] + self.center_z_mm,
            ]
        };
        json!({"start_mm":point(self.inward_limit_mm), "end_mm":point(self.outward_limit_mm),
            "diameter_mm":self.diameter_mm})
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropoutFlange {
    pub cylinder: DropoutHood,
    pub center_angle_deg: f64,
    pub sweep_deg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_mm: Option<f64>,
}
impl DropoutFlange {
    fn valid(&self) -> bool {
        self.cylinder.valid()
            && (-180. ..=180.).contains(&self.center_angle_deg)
            && self.sweep_deg > 0.
            && self.sweep_deg <= 360.
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Dropouts {
    pub mode: String,
    pub left_reference_y_mm: f64,
    pub drive_reference_y_mm: f64,
    pub plate_length_mm: f64,
    pub plate_height_mm: f64,
    pub plate_thickness_mm: f64,
    pub axle_diameter_mm: f64,
    pub hub_seat_diameter_mm: Option<f64>,
    pub slider_min_mm: f64,
    pub slider_max_mm: f64,
    pub slider_position_mm: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hoods: BTreeMap<String, DropoutHood>,
    /// Hanger area and eyelet holes of the plate profile (#239), as JSON
    /// ([`crate::dropout_plate::PlateFittings`]); absent on the legacy generic
    /// plates. Kept as JSON and read by [`Dropouts::plate_fittings`], which keeps
    /// the web build's startup module small.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fittings: Option<Value>,
}
impl Default for Dropouts {
    fn default() -> Self {
        Self {
            mode: "fixed".into(),
            left_reference_y_mm: 67.5,
            drive_reference_y_mm: -67.5,
            plate_length_mm: 45.,
            plate_height_mm: 30.,
            plate_thickness_mm: 8.,
            axle_diameter_mm: 12.,
            hub_seat_diameter_mm: None,
            slider_min_mm: 0.,
            slider_max_mm: 0.,
            slider_position_mm: 0.,
            hoods: BTreeMap::new(),
            fittings: None,
        }
    }
}
impl Dropouts {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        let in_open = |x: f64, lo: f64, hi: f64| x.is_finite() && x > lo && x < hi;
        if !["fixed", "slider"].contains(&self.mode.as_str())
            || !in_open(self.left_reference_y_mm, 0., 200.)
            || !in_open(self.drive_reference_y_mm, -200., 0.)
            || !in_open(self.plate_length_mm, 5., 200.)
            || !in_open(self.plate_height_mm, 5., 200.)
            || !in_open(self.plate_thickness_mm, 0., 40.)
            || !in_open(self.axle_diameter_mm, 1., 40.)
            || self
                .hub_seat_diameter_mm
                .is_some_and(|x| !in_open(x, 1., 100.))
            || [
                self.slider_min_mm,
                self.slider_max_mm,
                self.slider_position_mm,
            ]
            .iter()
            .any(|x| !x.is_finite() || x.abs() > 100.)
        {
            let mut refused = invalid("Invalid dropout dimensions");
            for (field, x, lo, hi) in [
                ("left_reference_y_mm", self.left_reference_y_mm, 0., 200.),
                ("drive_reference_y_mm", self.drive_reference_y_mm, -200., 0.),
                ("plate_length_mm", self.plate_length_mm, 5., 200.),
                ("plate_height_mm", self.plate_height_mm, 5., 200.),
                ("plate_thickness_mm", self.plate_thickness_mm, 0., 40.),
                ("axle_diameter_mm", self.axle_diameter_mm, 1., 40.),
            ] {
                if !in_open(x, lo, hi) {
                    refused = refused.map_err(|error| error.range(field, lo, hi, false));
                    break;
                }
            }
            return refused;
        }
        if self.slider_min_mm > self.slider_max_mm
            || self.slider_position_mm < self.slider_min_mm
            || self.slider_position_mm > self.slider_max_mm
        {
            return invalid("Slider position must lie within its travel");
        }
        if self.mode == "fixed"
            && (self.slider_min_mm != 0.
                || self.slider_max_mm != 0.
                || self.slider_position_mm != 0.)
        {
            return invalid("Fixed dropout cannot have slider travel");
        }
        if self
            .hub_seat_diameter_mm
            .is_some_and(|x| x <= self.axle_diameter_mm + 1e-8)
        {
            return invalid("Hub seat diameter must exceed axle diameter");
        }
        let d = self
            .axle_diameter_mm
            .max(self.hub_seat_diameter_mm.unwrap_or(0.));
        if d >= self.plate_height_mm
            || 2. * self.slider_min_mm.abs().max(self.slider_max_mm.abs()) + d
                >= self.plate_length_mm
        {
            return invalid("Axle slot must remain inside the plate");
        }
        if self
            .hoods
            .iter()
            .any(|(side, hood)| !["left", "drive"].contains(&side.as_str()) || !hood.valid())
        {
            return invalid("Invalid dropout hood cylinder");
        }
        if let Some(fittings) = self.plate_fittings()? {
            if self.mode != "fixed" || self.hub_seat_diameter_mm.is_some() {
                return invalid(
                    "Plate fittings require a fixed dropout plate without a hub recess",
                );
            }
            fittings.validate(
                self.plate_length_mm,
                self.plate_height_mm,
                self.axle_diameter_mm,
            )?;
        }
        Ok(())
    }

    /// The plate fittings read from [`Dropouts::fittings`].
    pub fn plate_fittings(&self) -> CoreResult<Option<crate::dropout_plate::PlateFittings>> {
        let parsed = self
            .fittings
            .clone()
            .map(crate::dropout_plate::PlateFittings::try_from);
        parsed.transpose().map_err(CoreError::validation)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bend {
    pub fraction: f64,
    #[serde(default)]
    pub offset_y_mm: f64,
    #[serde(default)]
    pub offset_z_mm: f64,
    pub radius_mm: f64,
}
/// Optional, explicit attachment of a seat stay start to a modeled member of a
/// seat-tube-less frame. Without it the start is an offset from a datum only.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StayHost {
    pub tube: String,
    pub fraction: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stay {
    pub diameter_mm: f64,
    pub wall_mm: f64,
    pub start_offset_mm: P,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_host: Option<StayHost>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub start_at_seat_stay_joint: bool,
    pub end_offset_mm: P,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub end_on_dropout: bool,
    #[serde(default)]
    pub bends: Vec<Bend>,
    /// A pre-bent catalogue tube. Its bends are derived from this locked
    /// shape, the tip cut and the bend plane; `bends` must then stay empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_tube: Option<CatalogTube>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dropout_flange: Option<DropoutFlange>,
    /// A non-round or tapered outer section (#166); `diameter_mm` then only
    /// names the nominal round stock and the section owns the shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<crate::stay_section::StaySection>,
    /// Local crimps and dimples (#167), pressed into the resolved section.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deformations: Vec<crate::stay_deformation::Deformation>,
}
impl Stay {
    /// Largest outer dimension of the stay: its round diameter or the
    /// envelope of its declared section.
    pub fn envelope_mm(&self) -> f64 {
        self.section
            .as_ref()
            .map_or(self.diameter_mm, |section| section.envelope())
    }

    fn validate(&self) -> CoreResult<()> {
        for (field, value, min, max) in [
            ("diameter_mm", self.diameter_mm, 2., 80.),
            ("wall_mm", self.wall_mm, 0., 20.),
        ] {
            if !(value.is_finite() && min < value && value < max) {
                return Err(
                    CoreError::validation("Invalid stay dimensions").range(field, min, max, false)
                );
            }
        }
        if 2. * self.wall_mm >= self.diameter_mm {
            return Err(CoreError::validation("Invalid stay dimensions")
                .limit("below", "wall_mm", self.diameter_mm / 2.)
                .against("diameter_mm"));
        }
        if self
            .start_offset_mm
            .iter()
            .chain(self.end_offset_mm.iter())
            .any(|x| !x.is_finite() || x.abs() > 500.)
            || self.bends.len() > 3
        {
            return invalid("Invalid stay dimensions");
        }
        if self.start_at_seat_stay_joint
            && self
                .start_host
                .as_ref()
                .is_some_and(|host| host.tube != "seat_tube")
        {
            return invalid("A seat stay joint requires the seat tube as its host");
        }
        if let Some(host) = &self.start_host {
            if host.tube.is_empty()
                || host.tube.len() > 24
                || !host.fraction.is_finite()
                || !(0. ..=1.).contains(&host.fraction)
            {
                return invalid("Invalid stay start host");
            }
            if self.start_offset_mm != [0., 0., 0.] {
                return invalid("A stay with a start host must keep a zero start offset");
            }
        }
        if self.bends.iter().any(|b| {
            !b.fraction.is_finite()
                || b.fraction <= 0.
                || b.fraction >= 1.
                || !b.offset_y_mm.is_finite()
                || b.offset_y_mm.abs() > 200.
                || !b.offset_z_mm.is_finite()
                || b.offset_z_mm.abs() > 200.
                || !b.radius_mm.is_finite()
                || b.radius_mm <= 0.
                || b.radius_mm > 2000.
        }) || self
            .bends
            .windows(2)
            .any(|v| v[0].fraction >= v[1].fraction)
        {
            return invalid("Invalid or unordered stay bends");
        }
        if let Some(tube) = &self.catalog_tube {
            if !self.bends.is_empty() {
                return invalid("A catalogue stay takes its bends from the catalogue shape");
            }
            tube.validate()?;
        }
        if let Some(section) = &self.section {
            section.validate(self.wall_mm)?;
        }
        crate::stay_deformation::validate_all(&self.deformations)?;
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RecessSide {
    Positive,
    Negative,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BridgeNutRecess {
    diameter_mm: f64,
    depth_mm: f64,
    side: RecessSide,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from_dropout_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    axle_to_center_xz_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    axle_to_hole_face_xz_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brake_hole_diameter_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brake_nut_recess: Option<BridgeNutRecess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    locked_slider_reference_mm: Option<f64>,
    #[serde(default)]
    drive_offset_mm: f64,
    diameter_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    normal_diameter_mm: Option<f64>,
    wall_mm: f64,
    #[serde(default)]
    rise_mm: f64,
}

impl Bridge {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        let normal = self.normal_diameter_mm.unwrap_or(self.diameter_mm);
        let valid = matches!((self.from_dropout_mm, self.axle_to_center_xz_mm, self.axle_to_hole_face_xz_mm),
            (Some(x), None, None) | (None, Some(x), None) | (None, None, Some(x)) if x > 0. && x <= 1000.)
            && (self.axle_to_hole_face_xz_mm.is_none() || self.brake_hole_diameter_mm.is_some())
            && self
                .brake_hole_diameter_mm
                .is_none_or(|x| (1. ..=30.).contains(&x))
            && self
                .locked_slider_reference_mm
                .is_none_or(|x| self.from_dropout_mm.is_none() && (-100. ..=100.).contains(&x))
            && (-500. ..=500.).contains(&self.drive_offset_mm)
            && (4. ..=60.).contains(&self.diameter_mm)
            && self
                .normal_diameter_mm
                .is_none_or(|x| (4. ..=60.).contains(&x))
            && 0. < self.wall_mm
            && self.wall_mm < self.diameter_mm.min(normal) / 2.
            && (self.rise_mm == 0. || (0.01..=100.).contains(&self.rise_mm.abs()));
        if !valid {
            return invalid("Invalid bridge dimensions");
        }
        if self
            .brake_hole_diameter_mm
            .is_some_and(|diameter| diameter / 2. + 0.05 >= self.diameter_mm / 2. - self.wall_mm)
        {
            return invalid("Bridge brake hole is too large for the radial bore");
        }
        if let Some(recess) = &self.brake_nut_recess {
            let Some(hole) = self.brake_hole_diameter_mm else {
                return invalid("Bridge nut recess requires a through hole");
            };
            if recess.diameter_mm <= hole + 0.1 || recess.diameter_mm >= self.diameter_mm {
                return invalid(
                    "Bridge nut recess diameter must exceed the hole and fit the bridge",
                );
            }
            let ratio = recess.diameter_mm / self.diameter_mm;
            // At the largest disk radius the outer skin is lowest. The
            // inner skin is highest at the axis, at half height minus wall.
            let sag = normal / 2. * (1. - (1. - ratio * ratio).sqrt());
            if !(recess.depth_mm > sag + 0.02 && recess.depth_mm < self.wall_mm - 0.02) {
                return invalid("Bridge nut recess needs a complete seat within one wall");
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RearTriangle {
    pub dropouts: Dropouts,
    pub stays: BTreeMap<String, Stay>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bridges: BTreeMap<String, Bridge>,
    /// Declared intent: the chain stays may differ per side (#136). Only
    /// edits read it; the solver always resolves the four stays as declared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chain_stays_per_side: bool,
    /// Declared intent: the seat stays may differ per side (#137).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seat_stays_per_side: bool,
    /// A kickstand plate between the chain stays (#246), as JSON
    /// ([`crate::kickstand_plate::Spec`]); kept as JSON to keep the web
    /// build's startup module small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kickstand_plate: Option<Value>,
}

/// Reflect a stay about the bicycle centre plane. A BB shell host is measured
/// across the shell, so its station is reflected too. Flanges and catalogue
/// fits already use side-relative coordinates.
pub fn mirror_stay(stay: &Stay) -> Stay {
    let mut copy = stay.clone();
    // `0 - y` keeps a zero offset positive instead of writing -0.
    copy.start_offset_mm[1] = 0. - copy.start_offset_mm[1];
    copy.end_offset_mm[1] = 0. - copy.end_offset_mm[1];
    if let Some(host) = copy
        .start_host
        .as_mut()
        .filter(|host| host.tube == "bb_shell")
    {
        host.fraction = 1. - host.fraction;
    }
    for bend in &mut copy.bends {
        bend.offset_y_mm = 0. - bend.offset_y_mm;
    }
    if let Some(section) = &mut copy.section {
        section.clock_deg = 0. - section.clock_deg;
    }
    copy
}

fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs() <= 1e-9
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same_value(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, a)| y.get(key).is_some_and(|b| same_value(a, b)))
        }
        _ => a == b,
    }
}

/// Whether the two stays of `family` ("chain" or "seat") mirror each other.
pub fn sides_mirror(rear: &RearTriangle, family: &str) -> bool {
    match (
        rear.stays.get(&format!("{family}_left")),
        rear.stays.get(&format!("{family}_drive")),
    ) {
        (Some(left), Some(drive)) => same_value(&json!(left), &json!(mirror_stay(drive))),
        _ => true,
    }
}

impl RearTriangle {
    pub fn declared_per_side(&self, family: &str) -> bool {
        match family {
            "chain" => self.chain_stays_per_side,
            "seat" => self.seat_stays_per_side,
            _ => false,
        }
    }

    pub fn set_per_side(&mut self, family: &str, value: bool) {
        match family {
            "chain" => self.chain_stays_per_side = value,
            "seat" => self.seat_stays_per_side = value,
            _ => {}
        }
    }

    /// Edits keep the two sides mirrored unless the family is declared per
    /// side or its stays already differ (a document saved before #136/#137).
    pub fn per_side(&self, family: &str) -> bool {
        self.declared_per_side(family) || !sides_mirror(self, family)
    }

    /// Copy the stay of `role`, mirrored, onto the other side of its family.
    pub fn mirror_onto_other(&mut self, role: &str) -> CoreResult<()> {
        let (family, side) = role
            .split_once('_')
            .ok_or_else(|| CoreError::validation("Unknown stay"))?;
        let other = match side {
            "left" => format!("{family}_drive"),
            "drive" => format!("{family}_left"),
            _ => return invalid("Unknown stay"),
        };
        let stay = self
            .stays
            .get(role)
            .ok_or_else(|| CoreError::validation("Unknown stay"))?;
        let mirrored = mirror_stay(stay);
        self.stays.insert(other, mirrored);
        Ok(())
    }

    /// Summary of both families for previews and clients.
    pub fn sides_report(&self) -> Value {
        let family = |name: &str| {
            json!({"per_side":self.per_side(name),"declared":self.declared_per_side(name),
                "mirrored":sides_mirror(self, name)})
        };
        json!({"chain":family("chain"),"seat":family("seat")})
    }
}

impl RearTriangle {
    pub fn validate(&self) -> CoreResult<()> {
        self.dropouts.validate()?;
        if let Some(plate) = &self.kickstand_plate {
            crate::kickstand_plate::Spec::read(plate)?;
        }
        for (role, bridge) in &self.bridges {
            if !["chain_bridge", "seat_bridge"].contains(&role.as_str()) {
                return invalid("Unknown bridge position");
            }
            bridge.validate()?;
        }
        if self.stays.len() != 4
            || ["chain_left", "chain_drive", "seat_left", "seat_drive"]
                .iter()
                .any(|s| !self.stays.contains_key(*s))
        {
            return invalid("Four stays are required");
        }
        let d = &self.dropouts;
        for (role, s) in &self.stays {
            s.validate()?;
            if role.starts_with("chain_") && s.start_at_seat_stay_joint {
                return invalid("Chainstays cannot attach to the seat stay joint");
            }
            if let Some(host) = &s.start_host {
                if role.starts_with("chain_") && host.tube != "bb_shell" {
                    return invalid(&format!(
                        "{role}: A chain stay can declare a start host only on bb_shell"
                    ));
                }
            }
            if s.dropout_flange
                .as_ref()
                .is_some_and(|flange| !flange.valid())
            {
                return invalid(&format!(
                    "{role}: Invalid dropout flange dimensions or sector"
                ));
            }
            if s.dropout_flange.as_ref().is_some_and(|flange| {
                flange
                    .wall_mm
                    .is_some_and(|wall| !(wall > 0. && wall < flange.cylinder.diameter_mm / 2.))
            }) {
                return invalid(&format!(
                    "{role}: Dropout flange wall must be below its radius"
                ));
            }
            let [x, y, z] = s.end_offset_mm;
            let (side, outward) = if role.ends_with("_left") {
                ("left", y)
            } else {
                ("drive", -y)
            };
            let plate = x.abs() < d.plate_length_mm / 2.
                && z.abs() < d.plate_height_mm / 2.
                && (0. ..=d.plate_thickness_mm).contains(&outward);
            if s.end_on_dropout && (d.mode != "fixed" || d.hub_seat_diameter_mm.is_some() || !plate)
            {
                return invalid(&format!(
                    "{role}: Declared dropout endpoint requires a fixed plate without a hub recess and an endpoint on the plate"
                ));
            }
            let hood = s
                .dropout_flange
                .as_ref()
                .map(|f| &f.cylinder)
                .or_else(|| d.hoods.get(side));
            if !plate && !hood.is_some_and(|h| h.contains(x, outward, z)) {
                let reason = if hood.is_some() {
                    "Stay endpoint must lie within the dropout plate or declared hood"
                } else if x.abs() >= d.plate_length_mm / 2. || z.abs() >= d.plate_height_mm / 2. {
                    "Stay endpoint must lie on the dropout plate"
                } else {
                    "Stay endpoint must lie within the dropout thickness"
                };
                return invalid(&format!("{role}: {reason}"));
            }
            let nearest = x.clamp(-d.slider_max_mm, -d.slider_min_mm);
            if plate && (x - nearest).hypot(z) <= d.axle_diameter_mm / 2. + 1e-8 {
                return invalid(&format!(
                    "{role}: Stay endpoint must not lie in the axle slot"
                ));
            }
        }
        Ok(())
    }
}
pub fn defaults(spec: &FrameSpec) -> CoreResult<RearTriangle> {
    let offset = if spec.seat_stay_drop == 0. {
        sub(
            crate::geometry::top_seat_joint(spec)?,
            crate::geometry::seat_points(spec).0,
        )
    } else {
        [0.; 3]
    };
    let refy = spec.rear_old / 2.;
    let d = Dropouts {
        left_reference_y_mm: refy,
        drive_reference_y_mm: -refy,
        ..Default::default()
    };
    let mut stays = BTreeMap::new();
    for (role, start, diameter, wall) in [
        ("chain_left", [-15., spec.bb_width / 2. - 8., 0.], 19., 0.9),
        (
            "chain_drive",
            [-15., -(spec.bb_width / 2. - 8.), 0.],
            19.,
            0.9,
        ),
        (
            "seat_left",
            [offset[0], spec.seat_od / 2., offset[2]],
            16.,
            0.8,
        ),
        (
            "seat_drive",
            [offset[0], -spec.seat_od / 2., offset[2]],
            16.,
            0.8,
        ),
    ] {
        stays.insert(
            role.into(),
            Stay {
                diameter_mm: diameter,
                wall_mm: wall,
                start_offset_mm: start,
                start_host: None,
                start_at_seat_stay_joint: role.starts_with("seat_") && spec.seat_stay_drop > 0.,
                end_offset_mm: [18., 0., 0.],
                end_on_dropout: false,
                bends: vec![],
                catalog_tube: None,
                dropout_flange: None,
                section: None,
                deformations: vec![],
            },
        );
    }
    Ok(RearTriangle {
        dropouts: d,
        stays,
        bridges: BTreeMap::new(),
        chain_stays_per_side: false,
        seat_stays_per_side: false,
        kickstand_plate: None,
    })
}

pub(crate) fn proxy_seat_stays(frame: &Value) -> CoreResult<Value> {
    let mut stays = json!({});
    for (role, side) in [("seat_left", "Left"), ("seat_drive", "Drive")] {
        let tube = &frame["study_proxies"]["seatstays"][side];
        let stay = Stay {
            diameter_mm: tube["od"].as_f64().unwrap(),
            wall_mm: tube["wall"].as_f64().unwrap(),
            start_offset_mm: [0.; 3],
            start_host: None,
            start_at_seat_stay_joint: true,
            end_offset_mm: [0.; 3],
            end_on_dropout: false,
            bends: Vec::new(),
            catalog_tube: None,
            dropout_flange: None,
            section: None,
            deformations: vec![],
        };
        let point = crate::interfaces::vector;
        stays[role] = resolve_stay(&stay, point(&tube["start"])?, point(&tube["end"])?, 1.)?.0;
    }
    Ok(stays)
}

#[derive(Clone)]
struct Segment {
    start: P,
    end: P,
    s0: f64,
    s1: f64,
    center: Option<P>,
    normal: P,
    radius: f64,
    angle: f64,
}

impl Segment {
    fn radial(&self, center: P, angle: f64) -> P {
        let radial = sub(self.start, center);
        add(
            mul(radial, angle.cos()),
            mul(cross(self.normal, radial), angle.sin()),
        )
    }

    fn point(&self, fraction: f64) -> P {
        match self.center {
            Some(center) => add(center, self.radial(center, self.angle * fraction)),
            None => add(self.start, mul(sub(self.end, self.start), fraction)),
        }
    }
}
/// Search for a strict, positive witness; absence never certifies separation.
fn stay_wall_intersection(segments: &[Segment], diameter: f64, wall: f64) -> Option<Value> {
    const MARGIN: f64 = 1e-5;
    let radius = segments
        .iter()
        .filter(|s| s.center.is_some())
        .map(|s| s.radius)
        .reduce(f64::min)?;
    let length = segments.last()?.s1;
    let (outer, inner) = (diameter / 2., diameter / 2. - wall);
    let section = |s: f64| -> Option<(P, P)> {
        let segment = segments.iter().find(|v| s <= v.s1)?;
        if (s - segment.s0).abs().min((segment.s1 - s).abs()) < MARGIN {
            return None;
        }
        let fraction = (s - segment.s0) / (segment.s1 - segment.s0);
        let point = segment.point(fraction);
        let direction = match segment.center {
            Some(center) => cross(
                segment.normal,
                segment.radial(center, segment.angle * fraction),
            ),
            None => sub(segment.end, segment.start),
        };
        Some((point, unit(direction).ok()?))
    };
    let samples: Vec<_> = (1..50)
        .map(|i| {
            let s = length * f64::from(i) / 50.;
            (s, section(s))
        })
        .collect();
    for (i, (s, first)) in samples.iter().enumerate() {
        let Some((p, a)) = first else { continue };
        for (t, second) in &samples[i + 1..] {
            let Some((q, b)) = second else { continue };
            if t - s <= PI * radius {
                continue;
            }
            let n = cross(*a, *b);
            let n2 = dot(n, n);
            if n2 < 1e-8 {
                continue;
            }
            let direction = mul(n, 1. / n2.sqrt());
            let line = add(*p, mul(cross(n, *a), dot(*b, sub(*q, *p)) / n2));
            let mut ranges = Vec::new();
            for center in [*p, *q] {
                let delta = sub(center, line);
                let station = dot(delta, direction);
                let distance = norm(sub(delta, mul(direction, station)));
                if distance >= outer - MARGIN {
                    break;
                }
                let high = (outer * outer - distance * distance).sqrt();
                let low = (inner * inner - distance * distance).max(0.).sqrt();
                ranges.push([
                    (station - high, station - low),
                    (station + low, station + high),
                ]);
            }
            if ranges.len() != 2 {
                continue;
            }
            for (a0, a1) in ranges[0] {
                for (b0, b1) in ranges[1] {
                    let lo = a0.max(b0);
                    let hi = a1.min(b1);
                    if hi - lo <= 2. * MARGIN {
                        continue;
                    }
                    let point = add(line, mul(direction, (lo + hi) / 2.));
                    let radial = [norm(sub(point, *p)), norm(sub(point, *q))];
                    let e1 = dot(sub(point, *p), *a).abs();
                    let e2 = dot(sub(point, *q), *b).abs();
                    let correction = 2. * (e1 + e2) / n2.sqrt();
                    if e1 < 1e-7
                        && e2 < 1e-7
                        && radial.iter().all(|r| {
                            *r > inner + MARGIN + correction && *r < outer - MARGIN - correction
                        })
                    {
                        return Some(
                            json!({"stations_mm":[s,t],"point_mm":point,"radial_mm":radial}),
                        );
                    }
                }
            }
        }
    }
    None
}

fn stay_envelope(segments: &[Segment], diameter: f64) -> Value {
    const EPS: f64 = 1e-7;
    const MAX_BOXES: usize = 8192;
    let report = |reason: Option<&str>, intervals: Option<[[f64; 2]; 2]>| {
        json!({"status":if reason.is_none() {"separated"} else {"inconclusive"},
            "method":"curvature_and_distance_bounds","reason":reason,"intervals_mm":intervals})
    };
    let Some(radius) = segments
        .iter()
        .filter(|s| s.center.is_some())
        .map(|s| s.radius)
        .reduce(f64::min)
    else {
        return report(None, None);
    };
    let length = segments.last().unwrap().s1;
    // For arc separation L <= pi*r, projecting on the midpoint tangent
    // gives center advance >= 2*r*sin(L/(2*r)). The normal disks can
    // close that gap by at most diameter*sin(L/(2*r)).
    let local_limit = PI * radius - EPS;
    let center = |s: f64| {
        let segment = segments
            .iter()
            .find(|segment| s <= segment.s1)
            .unwrap_or_else(|| segments.last().unwrap());
        segment.point((s - segment.s0) / (segment.s1 - segment.s0))
    };
    let mut pending = vec![([0., length], [0., length])];
    let mut examined = 0;
    while let Some((a, b)) = pending.pop() {
        if b[1] - a[0] <= local_limit {
            continue;
        }
        examined += 1;
        let spans = [a[1] - a[0], b[1] - b[0]];
        let [m, n] = [a[0] + spans[0] / 2., b[0] + spans[1] / 2.];
        let distance = norm(sub(center(m), center(n)));
        // By unit speed each center stays within half its interval length
        // of the midpoint. A strict lower bound proves the disks are disjoint.
        if distance - (spans[0] + spans[1]) / 2. > diameter + EPS {
            continue;
        }
        if n - m > local_limit && distance <= diameter + EPS {
            return report(Some("envelopes_may_overlap"), Some([a, b]));
        }
        if spans[0].max(spans[1]) <= 0.01 || examined >= MAX_BOXES {
            return report(Some("subdivision_limit"), Some([a, b]));
        }
        if spans[0] >= spans[1] {
            pending.extend([([m, a[1]], b), ([a[0], m], b)]);
        } else {
            pending.extend([(a, [n, b[1]]), (a, [b[0], n])]);
        }
    }
    report(None, None)
}

fn section(point: P, tangent: P, s: f64) -> CoreResult<Value> {
    let reference = if tangent[1].abs() < 0.9 {
        [0., 1., 0.]
    } else {
        [0., 0., 1.]
    };
    let u = unit(cross(reference, tangent))?;
    let v = cross(tangent, u);
    Ok(json!({"s_mm":s,"origin_mm":point,"tangent":tangent,"axis_u":u,"axis_v":v}))
}
fn resolve_stay(spec: &Stay, start: P, end: P, side: f64) -> CoreResult<(Value, Vec<Segment>)> {
    let (bends, catalog) = match &spec.catalog_tube {
        Some(tube) => {
            let fit = crate::catalog_stay::fit(tube, start, end, side)?;
            (fit.bends.clone(), Some(fit.report()))
        }
        None => (spec.bends.clone(), None),
    };
    let chord = sub(end, start);
    let mut points = vec![start];
    for b in &bends {
        points.push(add(
            add(start, mul(chord, b.fraction)),
            [0., b.offset_y_mm, b.offset_z_mm],
        ));
    }
    points.push(end);
    let directions: Vec<P> = points
        .windows(2)
        .map(|v| unit(sub(v[1], v[0])))
        .collect::<CoreResult<_>>()?;
    let mut fillets = vec![];
    for (i, b) in bends.iter().enumerate() {
        if b.radius_mm <= spec.envelope_mm() / 2. + 1e-8 {
            return geometry("Stay bend radius is too small for its section");
        }
        let a = directions[i];
        let c = directions[i + 1];
        let axis = cross(a, c);
        let sine = norm(axis);
        if sine < 1e-8 {
            return geometry("Stay bend has no definable angle");
        }
        let normal = mul(axis, 1. / sine);
        let angle = sine.atan2(dot(a, c));
        let distance = b.radius_mm * (angle / 2.).tan();
        if !distance.is_finite() {
            return geometry("Invalid stay bend angle");
        }
        let entry = sub(points[i + 1], mul(a, distance));
        let exit = add(points[i + 1], mul(c, distance));
        let center = add(entry, mul(cross(normal, a), b.radius_mm));
        fillets.push((entry, exit, center, normal, angle, distance));
    }
    for (i, w) in points.windows(2).enumerate() {
        let before = if i > 0 { fillets[i - 1].5 } else { 0. };
        let after = if i < fillets.len() { fillets[i].5 } else { 0. };
        if before + after >= norm(sub(w[1], w[0])) - 1e-7 {
            return geometry("Stay bends overlap or leave no tangent length");
        }
    }
    let mut segments = vec![];
    let mut current = start;
    let mut s = 0.;
    for (i, (entry, exit, center, normal, angle, _)) in fillets.iter().enumerate() {
        let l = norm(sub(*entry, current));
        segments.push(Segment {
            start: current,
            end: *entry,
            s0: s,
            s1: s + l,
            center: None,
            normal: [0.; 3],
            radius: 0.,
            angle: 0.,
        });
        s += l;
        let l = bends[i].radius_mm * angle;
        segments.push(Segment {
            start: *entry,
            end: *exit,
            s0: s,
            s1: s + l,
            center: Some(*center),
            normal: *normal,
            radius: bends[i].radius_mm,
            angle: *angle,
        });
        s += l;
        current = *exit;
    }
    let l = norm(sub(end, current));
    segments.push(Segment {
        start: current,
        end,
        s0: s,
        s1: s + l,
        center: None,
        normal: [0.; 3],
        radius: 0.,
        angle: 0.,
    });
    let mut resolved = circular_path(&segments, spec.diameter_mm, spec.wall_mm)?;
    resolved["points"] = json!(points);
    if spec.section.is_some() || !spec.deformations.is_empty() {
        let tip_cut = spec
            .catalog_tube
            .as_ref()
            .map_or(0., |tube| tube.tip_cut_mm);
        // A round stay with deformations (#167) is pressed from its round section.
        let round = crate::stay_section::StaySection::round(spec.diameter_mm);
        let section = spec.section.as_ref().unwrap_or(&round);
        crate::stay_section::apply(
            &mut resolved,
            section,
            spec.wall_mm,
            tip_cut,
            &spec.deformations,
        )?;
    }
    let envelope = stay_envelope(&segments, spec.envelope_mm());
    // The annulus witness models a round section; a profiled stay keeps the
    // conservative envelope report only.
    let witness = if envelope["status"] == "inconclusive" && spec.section.is_none() {
        stay_wall_intersection(&segments, spec.diameter_mm, spec.wall_mm)
    } else {
        None
    };
    resolved["self_intersection_status"] = json!(if witness.is_some() {
        "overlap"
    } else {
        "not_certified"
    });
    if let Some(witness) = witness {
        resolved["self_intersection_witness"] = witness;
    }
    resolved["continuous_envelope"] = envelope;
    if let Some(catalog) = catalog {
        resolved["catalog_tube"] = catalog;
    }
    Ok((resolved, segments))
}

fn circular_path(segments: &[Segment], diameter: f64, wall: f64) -> CoreResult<Value> {
    let mut sections: Vec<Value> = vec![];
    for seg in segments {
        let length = seg.s1 - seg.s0;
        let count = ((length / 2.).ceil() as usize).max(1);
        if sections.is_empty() {
            let tangent = match seg.center {
                Some(center) => cross(seg.normal, sub(seg.start, center)),
                None => sub(seg.end, seg.start),
            };
            sections.push(section(seg.start, unit(tangent)?, seg.s0)?);
        }
        if let Some(center) = seg.center {
            for i in 1..=count {
                let a = seg.angle * i as f64 / count as f64;
                let r = seg.radial(center, a);
                sections.push(section(
                    add(center, r),
                    unit(cross(seg.normal, r))?,
                    seg.s0 + length * i as f64 / count as f64,
                )?);
            }
        } else {
            let t = unit(sub(seg.end, seg.start))?;
            for i in 1..=count {
                sections.push(section(
                    add(
                        seg.start,
                        mul(sub(seg.end, seg.start), i as f64 / count as f64),
                    ),
                    t,
                    seg.s0 + length * i as f64 / count as f64,
                )?);
            }
        }
    }
    if sections.len() > 5000 {
        return geometry("Stay needs too many section planes");
    }
    let interval = sections
        .windows(2)
        .map(|w| w[1]["s_mm"].as_f64().unwrap() - w[0]["s_mm"].as_f64().unwrap())
        .fold(0., f64::max);
    let samples: Vec<Value> = sections.iter().map(|x| x["origin_mm"].clone()).collect();
    let segs:Vec<Value>=segments.iter().map(|v|if let Some(c)=v.center{json!({"kind":"arc","start_mm":v.start,"end_mm":v.end,"center_mm":c,"normal":v.normal,"radius_mm":v.radius,"angle_rad":v.angle,"s0_mm":v.s0,"s1_mm":v.s1})}else{json!({"kind":"line","start_mm":v.start,"end_mm":v.end,"s0_mm":v.s0,"s1_mm":v.s1})}).collect();
    Ok(
        json!({"start_mm":segments[0].start,"end_mm":segments.last().unwrap().end,"diameter_mm":diameter,"wall_mm":wall,
            "segments":segs,"samples":samples,"sections":sections,"length_mm":segments.last().unwrap().s1,"sample_max_interval_mm":interval}),
    )
}

/// Resolve an attachment on the developed centerline, not its endpoint chord.
pub(crate) fn centerline_point(stay: &Value, fraction: f64) -> CoreResult<P> {
    use crate::interfaces::vector;
    let number = |value: &Value| {
        value
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing resolved stay station"))
    };
    let length = number(&stay["length_mm"])?;
    let station = fraction * length;
    let segment = stay["segments"]
        .as_array()
        .and_then(|segments| {
            segments
                .iter()
                .find(|segment| segment["s1_mm"].as_f64().is_some_and(|end| station <= end))
        })
        .ok_or_else(|| CoreError::geometry("Missing resolved stay segment"))?;
    let (s0, s1) = (number(&segment["s0_mm"])?, number(&segment["s1_mm"])?);
    let arc = segment["kind"] == "arc";
    let piece = Segment {
        start: vector(&segment["start_mm"])?,
        end: vector(&segment["end_mm"])?,
        s0,
        s1,
        center: if arc {
            Some(vector(&segment["center_mm"])?)
        } else {
            None
        },
        normal: if arc {
            vector(&segment["normal"])?
        } else {
            [0.; 3]
        },
        radius: if arc {
            number(&segment["radius_mm"])?
        } else {
            0.
        },
        angle: if arc {
            number(&segment["angle_rad"])?
        } else {
            0.
        },
    };
    let local = if s0 == 0. && s1 == length {
        fraction
    } else {
        ((station - s0) / (s1 - s0)).clamp(0., 1.)
    };
    Ok(piece.point(local))
}

fn point_from_dropout(segments: &[Segment], distance: f64) -> CoreResult<P> {
    let station = segments.last().unwrap().s1 - distance;
    if distance <= 0. || station <= 0. {
        return geometry("Bridge attachment lies outside the stay");
    }
    let segment = segments
        .iter()
        .find(|segment| station <= segment.s1)
        .unwrap();
    Ok(segment.point((station - segment.s0) / (segment.s1 - segment.s0)))
}

fn bridge_segment(
    spec: &Bridge,
    left: &[Segment],
    drive: &[Segment],
    carrier: P,
    distance: f64,
) -> CoreResult<Segment> {
    let start = point_from_dropout(drive, distance + spec.drive_offset_mm)?;
    let end = point_from_dropout(left, distance)?;
    let chord = sub(end, start);
    let length = norm(chord);
    if chord[1] <= 0.
        || length
            <= spec
                .diameter_mm
                .max(spec.normal_diameter_mm.unwrap_or(spec.diameter_mm))
    {
        return geometry("Bridge needs separated left and drive attachment points");
    }
    let mut segment = Segment {
        start,
        end,
        s0: 0.,
        s1: length,
        center: None,
        normal: [0.; 3],
        radius: 0.,
        angle: 0.,
    };
    let rise = spec.rise_mm.abs();
    if rise > 0. {
        if rise >= length / 2. {
            return geometry("Bridge rise must be less than half its span");
        }
        let midpoint = add(start, mul(chord, 0.5));
        let axis = mul(chord, 1. / length);
        let radial = [midpoint[0] - carrier[0], 0., midpoint[2] - carrier[2]];
        let direction = unit(sub(radial, mul(axis, dot(radial, axis))))?;
        let direction = mul(direction, spec.rise_mm.signum());
        let radius = length * length / (8. * rise) + rise / 2.;
        segment.center = Some(add(midpoint, mul(direction, rise - radius)));
        segment.normal = unit(cross(direction, axis))?;
        segment.radius = radius;
        segment.angle = 4. * (2. * rise / length).atan();
        segment.s1 = radius * segment.angle;
    }
    Ok(segment)
}

fn bridge_axes(segment: &Segment, carrier: P, point: P) -> CoreResult<(P, P)> {
    let (tangent, radial) = if let Some(center) = segment.center {
        let u = unit(sub(point, center))?;
        (cross(segment.normal, u), u)
    } else {
        let tangent = unit(sub(segment.end, segment.start))?;
        let point = segment.point(0.5);
        let radial = [point[0] - carrier[0], 0., point[2] - carrier[2]];
        let projected = sub(radial, mul(tangent, dot(radial, tangent)));
        let reference = if tangent[1].abs() < 0.9 {
            [0., 1., 0.]
        } else {
            [0., 0., 1.]
        };
        let u = if norm(projected) >= 1e-8 {
            unit(projected)?
        } else {
            unit(cross(reference, tangent))?
        };
        (tangent, u)
    };
    Ok((radial, cross(tangent, radial)))
}

fn bridge_datum(spec: &Bridge, segment: &Segment, carrier: P) -> CoreResult<P> {
    let center = segment.point(0.5);
    if spec.axle_to_hole_face_xz_mm.is_some() {
        let (_, axis) = bridge_axes(segment, carrier, center)?;
        let half = spec.normal_diameter_mm.unwrap_or(spec.diameter_mm) / 2.;
        return Ok(add(center, mul(axis, half)));
    }
    Ok(center)
}

fn axle_bridge_station(
    spec: &Bridge,
    left: &[Segment],
    drive: &[Segment],
    carrier: P,
    reference: P,
    target: f64,
) -> CoreResult<f64> {
    let low = 0_f64.max(-spec.drive_offset_mm) + 1e-7;
    let high = left
        .last()
        .unwrap()
        .s1
        .min(drive.last().unwrap().s1 - spec.drive_offset_mm)
        - 1e-7;
    if high <= low {
        return geometry("Bridge axle distance is unreachable on these stays");
    }
    let residual = |station| {
        bridge_segment(spec, left, drive, carrier, station)
            .ok()
            .and_then(|s| bridge_datum(spec, &s, carrier).ok())
            .map(|datum| {
                let [x, _, z] = sub(datum, reference);
                x.hypot(z) - target
            })
    };
    let count = ((high - low).ceil() as usize).max(1);
    let mut previous = None;
    for i in 0..=count {
        let station = low + (high - low) * i as f64 / count as f64;
        let value = residual(station);
        if let Some(error) = value {
            if error.abs() <= 1e-8 {
                return Ok(station);
            }
            if let Some((mut a, first)) = previous {
                if (first < 0.) != (error < 0.) {
                    let mut b = station;
                    for _ in 0..48 {
                        let mid = (a + b) / 2.;
                        let Some(v) = residual(mid) else { break };
                        if v.abs() <= 1e-8 {
                            return Ok(mid);
                        }
                        if (v < 0.) == (first < 0.) {
                            a = mid;
                        } else {
                            b = mid;
                        }
                    }
                }
            }
        }
        previous = value.map(|error| (station, error));
    }
    geometry("Bridge axle distance is unreachable on these stays")
}

fn resolve_bridge(
    spec: &Bridge,
    left: &[Segment],
    drive: &[Segment],
    carrier: P,
    rear: P,
) -> CoreResult<Value> {
    let station = if let Some(distance) = spec.from_dropout_mm {
        distance
    } else {
        let mut reference = rear;
        if let Some(slider) = spec.locked_slider_reference_mm {
            reference[0] = carrier[0] - slider;
        }
        axle_bridge_station(
            spec,
            left,
            drive,
            carrier,
            reference,
            spec.axle_to_center_xz_mm
                .or(spec.axle_to_hole_face_xz_mm)
                .unwrap(),
        )?
    };
    let segment = bridge_segment(spec, left, drive, carrier, station)?;
    let middle = segment.point(0.5);
    let mut bridge = circular_path(
        std::slice::from_ref(&segment),
        spec.diameter_mm,
        spec.wall_mm,
    )?;
    if let Some(normal_diameter) = spec.normal_diameter_mm {
        for station in bridge["sections"].as_array_mut().unwrap() {
            let (u, v) = bridge_axes(
                &segment,
                carrier,
                crate::interfaces::vector(&station["origin_mm"])?,
            )?;
            station["axis_u"] = json!(u);
            station["axis_v"] = json!(v);
        }
        bridge["normal_diameter_mm"] = json!(normal_diameter);
    }
    bridge["center_mm"] = json!(middle);
    bridge["from_dropout_mm"] = json!(station);
    bridge["axle_to_center_xz_mm"] = json!((middle[0] - rear[0]).hypot(middle[2] - rear[2]));
    if let Some(diameter) = spec.brake_hole_diameter_mm {
        let (_, axis) = bridge_axes(&segment, carrier, middle)?;
        let half = spec.normal_diameter_mm.unwrap_or(spec.diameter_mm) / 2.;
        let positive = add(middle, mul(axis, half));
        let [x, _, z] = sub(positive, rear);
        bridge["brake_hole"] = json!({
            "diameter_mm":diameter, "center_mm":middle, "axis":axis,
            "start_face_mm":sub(middle,mul(axis,half)), "end_face_mm":positive,
            "axle_to_face_xz_mm":x.hypot(z)
        });
        if let Some(recess) = &spec.brake_nut_recess {
            let outward = match recess.side {
                RecessSide::Positive => axis,
                RecessSide::Negative => mul(axis, -1.),
            };
            let floor = add(middle, mul(outward, half - recess.depth_mm));
            let [x, _, z] = sub(floor, rear);
            bridge["brake_hole"]["nut_recess"] = json!({
                "diameter_mm":recess.diameter_mm,"depth_mm":recess.depth_mm,"side":recess.side,
                "axis":outward,"floor_center_mm":floor,"mouth_center_mm":add(middle,mul(outward,half)),
                "axle_to_floor_xz_mm":x.hypot(z)
            });
        }
    }
    Ok(bridge)
}
pub fn interface_check(hole: f64, wheel_axle: Option<f64>) -> Value {
    json!({"axle_hole_diameter_mm":hole,"wheel_axle_diameter_mm":wheel_axle,
        "axle_status":match wheel_axle {None=>"unknown",Some(x) if x>hole+1e-6=>"diameter_mismatch",Some(_)=>"diameter_only"},
        "hub_seat_fit":"unknown","note":"Diameter comparison only; axle standard, threads and hub endcap fit are not certified."})
}
impl Dropouts {
    fn carrier_origin(&self, rear: P) -> P {
        [rear[0] + self.slider_position_mm, 0., rear[2]]
    }

    fn seat_depths(&self, old: f64) -> [f64; 2] {
        [
            old / 2. - self.left_reference_y_mm,
            old / 2. + self.drive_reference_y_mm,
        ]
    }
}

/// Resolve dropout plates independently of stay bodies.
pub(crate) fn resolve_dropouts(d: &Dropouts, rear: P, old: f64) -> CoreResult<Value> {
    let carrier = d.carrier_origin(rear);
    let [left, drive] = d.seat_depths(old);
    if d.hub_seat_diameter_mm.is_some()
        && (left >= d.plate_thickness_mm - 1e-8 || drive >= d.plate_thickness_mm - 1e-8)
    {
        return geometry("Hub seat recess exceeds dropout thickness");
    }
    let mut dropouts = json!({
        "carrier_origin_mm":carrier,"rear_axle_mm":rear,"old_mm":old,
        "left_reference_y_mm":d.left_reference_y_mm,"drive_reference_y_mm":d.drive_reference_y_mm,
        "reference_spacing_mm":d.left_reference_y_mm-d.drive_reference_y_mm,
        "slider_position_mm":d.slider_position_mm,"slider_min_mm":d.slider_min_mm,"slider_max_mm":d.slider_max_mm,
        "mode":d.mode,"plate_length_mm":d.plate_length_mm,"plate_height_mm":d.plate_height_mm,
        "plate_thickness_mm":d.plate_thickness_mm,"axle_diameter_mm":d.axle_diameter_mm,
        "hub_seat_diameter_mm":d.hub_seat_diameter_mm,
        "hub_seat_status":if d.hub_seat_diameter_mm.is_none(){"unknown"}else{"declared_not_certified"},
        "hub_seat_recess_depth_mm":{"left":d.hub_seat_diameter_mm.map(|_|left.max(0.)),"drive":d.hub_seat_diameter_mm.map(|_|drive.max(0.))},
        "hub_seat_plane_gap_mm":{"left":(-left).max(0.),"drive":(-drive).max(0.)},
        "interface_check":interface_check(d.axle_diameter_mm, None),
    });
    if !d.hoods.is_empty() {
        let hoods: BTreeMap<_, _> = d
            .hoods
            .iter()
            .map(|(side, hood)| {
                let (reference, sign) = if side == "left" {
                    (d.left_reference_y_mm, 1.)
                } else {
                    (d.drive_reference_y_mm, -1.)
                };
                (side, hood.envelope(carrier, reference, sign))
            })
            .collect();
        dropouts["hood_envelopes"] = json!(hoods);
    }
    if let Some(fittings) = d.plate_fittings()?.filter(|f| !f.is_empty()) {
        dropouts["fittings"] = Value::from(fittings);
    }
    Ok(dropouts)
}

/// Position of a declared stay start host: a modeled member axis point.
pub type StartHosts<'a> = &'a dyn Fn(&str, f64) -> CoreResult<P>;

pub fn resolve(
    spec: &RearTriangle,
    bb: P,
    seat_base: P,
    seat_stay_joint: P,
    rear: P,
    old: f64,
    hosts: StartHosts,
) -> CoreResult<Value> {
    spec.validate()?;
    let d = &spec.dropouts;
    let dropouts = resolve_dropouts(d, rear, old)?;
    let carrier = d.carrier_origin(rear);
    let [left, drive] = d.seat_depths(old);
    let mut stays = serde_json::Map::new();
    let mut paths = BTreeMap::new();
    for (role, stay) in &spec.stays {
        let is_left = role.ends_with("_left");
        if let Some(diameter) = d.hub_seat_diameter_mm {
            let depth = if is_left { left } else { drive };
            let [x, y, z] = stay.end_offset_mm;
            let outward = if is_left { y } else { -y };
            let nearest = x.clamp(-d.slider_max_mm, -d.slider_min_mm);
            if depth > 0.
                && outward <= depth + 1e-8
                && (x - nearest).hypot(z) <= diameter / 2. + 1e-8
            {
                return geometry(&format!(
                    "{role}: Stay endpoint falls within the declared hub seat recess"
                ));
            }
        }
        let ref_y = if is_left {
            d.left_reference_y_mm
        } else {
            d.drive_reference_y_mm
        };
        let base = if role.starts_with("chain_") {
            bb
        } else {
            seat_base
        };
        let reference = [carrier[0], ref_y, carrier[2]];
        let start = if stay.start_at_seat_stay_joint {
            add(seat_stay_joint, stay.start_offset_mm)
        } else {
            match &stay.start_host {
                Some(host) => hosts(&host.tube, host.fraction).map_err(|mut e| {
                    e.message = format!("{role}: {}", e.message);
                    e
                })?,
                None => add(base, stay.start_offset_mm),
            }
        };
        let (mut resolved, segments) = resolve_stay(
            stay,
            start,
            add(reference, stay.end_offset_mm),
            if is_left { 1. } else { -1. },
        )
        .map_err(|mut e| {
            e.message = format!("{role}: {}", e.message);
            e
        })?;
        if !spec.bridges.is_empty() {
            paths.insert(role.as_str(), segments);
        }
        if let Some(flange) = &stay.dropout_flange {
            let mut envelope =
                flange
                    .cylinder
                    .envelope(carrier, ref_y, if is_left { 1. } else { -1. });
            envelope["center_angle_deg"] = json!(flange.center_angle_deg);
            envelope["sweep_deg"] = json!(flange.sweep_deg);
            if let Some(wall) = flange.wall_mm {
                envelope["wall_mm"] = json!(wall);
            }
            resolved["dropout_flange"] = envelope;
        }
        stays.insert(role.clone(), resolved);
    }
    let mut result = json!({"dropouts":dropouts,"stays":stays,"warnings":["Generic initial face positions are assumptions, not a dropout-standard inference.","Generic rear triangle and dropouts are study geometry; no manufacturer interface, brake or strength qualification.","Dropout reference planes and OLD are separately declared; no hub compatibility is certified.","The stay envelope report concerns the analytic path. Sampled lofts and complete component clearance are not certified."]});
    if !spec.bridges.is_empty() {
        let bridges = spec
            .bridges
            .iter()
            .map(|(role, bridge)| {
                let (left, drive) = if role == "chain_bridge" {
                    ("chain_left", "chain_drive")
                } else {
                    ("seat_left", "seat_drive")
                };
                let resolved = resolve_bridge(bridge, &paths[left], &paths[drive], carrier, rear)
                    .map_err(|mut error| {
                    error.message = format!("{role}: {}", error.message);
                    error
                })?;
                Ok((role.clone(), resolved))
            })
            .collect::<CoreResult<serde_json::Map<_, _>>>()?;
        result["bridges"] = json!(bridges);
        result["warnings"].as_array_mut().unwrap().push(json!(
            "Bridge tubes are uncoped stock envelopes between stay centerlines. Their ends and joint overlap require trimming."
        ));
    }
    if !d.hoods.is_empty()
        || spec.stays.values().any(|s| {
            s.dropout_flange
                .as_ref()
                .is_some_and(|f| f.wall_mm.is_none())
        })
    {
        result["warnings"].as_array_mut().unwrap().push(json!(
            "Dropout hood cylinders are miter study envelopes; CAD plates and clearance exclude their material."
        ));
    }
    if spec.stays.values().any(|s| {
        s.dropout_flange
            .as_ref()
            .is_some_and(|f| f.wall_mm.is_some())
    }) {
        result["warnings"].as_array_mut().unwrap().push(json!(
            "Declared flange walls are separate CAD solids. Clearance checks exclude the flanges."
        ));
    }
    if let Some(plate) = &spec.kickstand_plate {
        let plate = crate::kickstand_plate::Spec::read(plate)?;
        let resolved = crate::kickstand_plate::resolve(&plate, &result["stays"], bb).map_err(
            |mut error| {
                error.message = format!("kickstand_plate: {}", error.message);
                error
            },
        )?;
        if resolved["asymmetric"] == true {
            result["warnings"].as_array_mut().unwrap().push(json!(
                "The chain stays are not mirrored at the kickstand plate station: the plate spans unequal attachment points."
            ));
        }
        result["kickstand_plate"] = resolved;
    }
    Ok(result)
}

#[cfg(test)]
mod wall_witness_tests {
    use super::*;

    #[test]
    fn near_tangent_sections_remain_uncertified() {
        // Synthetic, disjoint parameter intervals isolate the section test;
        // the far-away arc is not a physical stay fixture.
        let mut segments = vec![
            Segment {
                start: [0., 0., -50.],
                end: [0., 0., 50.],
                s0: 0.,
                s1: 100.,
                center: None,
                normal: [0.; 3],
                radius: 0.,
                angle: 0.,
            },
            Segment {
                start: [1_000_100., 1_000_000., 1_000_000.],
                end: [0.; 3],
                s0: 100.,
                s1: 400.,
                center: Some([1_000_000.; 3]),
                normal: [0., 0., 1.],
                radius: 100.,
                angle: 3.,
            },
            Segment {
                start: [-50., 69.999999, 0.],
                end: [50., 69.999999, 0.],
                s0: 400.,
                s1: 500.,
                center: None,
                normal: [0.; 3],
                radius: 0.,
                angle: 0.,
            },
        ];
        assert!(stay_wall_intersection(&segments, 70., 2.).is_none());
        segments[2].start[1] = 69.9;
        segments[2].end[1] = 69.9;
        let witness = stay_wall_intersection(&segments, 70., 2.).expect("strict interior witness");
        let radii = witness["radial_mm"].as_array().unwrap();
        assert!(radii
            .iter()
            .all(|value| (value.as_f64().unwrap() - 34.95).abs() < 1e-8));
    }
}

#[cfg(test)]
mod per_side_tests {
    use super::*;

    fn fixture() -> (Value, RearTriangle) {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let raw = doc["geometry"]["rear_triangle"].clone();
        let rear = serde_json::from_value(raw.clone()).unwrap();
        (raw, rear)
    }

    #[test]
    fn mirrored_sides_round_trip_without_flags() {
        let (raw, rear) = fixture();
        assert!(sides_mirror(&rear, "chain") && sides_mirror(&rear, "seat"));
        assert!(!rear.per_side("chain") && !rear.per_side("seat"));
        // Documents saved before keep their bytes: false flags are omitted.
        assert_eq!(serde_json::to_value(&rear).unwrap(), raw);
    }

    #[test]
    fn material_chain_stays_mirror_their_bb_shell_hosts() {
        let mut geometry = json!({"rear_old":135.});
        crate::longtail_project::material_rear(geometry.as_object_mut().unwrap());
        let mut rear: RearTriangle =
            serde_json::from_value(geometry["rear_triangle"].clone()).unwrap();

        assert!(!rear.per_side("chain") && !rear.per_side("seat"));
        rear.stays
            .get_mut("chain_left")
            .unwrap()
            .start_host
            .as_mut()
            .unwrap()
            .fraction = 0.15;
        assert!(rear.per_side("chain") && !rear.declared_per_side("chain"));
        rear.mirror_onto_other("chain_drive").unwrap();
        assert_eq!(
            rear.stays["chain_left"]
                .start_host
                .as_ref()
                .unwrap()
                .fraction,
            0.85
        );
        assert_eq!(
            rear.stays["chain_drive"]
                .start_host
                .as_ref()
                .unwrap()
                .fraction,
            0.15
        );
        assert!(!rear.per_side("chain"));
    }

    #[test]
    fn a_different_side_is_per_side_until_mirrored_back() {
        let (_, mut rear) = fixture();
        let drive = rear.stays.get_mut("chain_drive").unwrap();
        drive.bends.push(Bend {
            fraction: 0.4,
            offset_y_mm: -9.,
            offset_z_mm: 2.,
            radius_mm: 80.,
        });
        drive.diameter_mm = 22.;
        assert!(!sides_mirror(&rear, "chain"));
        assert!(rear.per_side("chain") && !rear.declared_per_side("chain"));
        assert!(!rear.per_side("seat"));
        rear.mirror_onto_other("chain_drive").unwrap();
        assert!(sides_mirror(&rear, "chain"));
        let left = &rear.stays["chain_left"];
        assert_eq!(left.diameter_mm, 22.);
        assert_eq!(left.bends[0].offset_y_mm, 9.);
        assert_eq!(left.bends[0].offset_z_mm, 2.);
        assert_eq!(left.end_offset_mm[1].to_bits(), 0f64.to_bits());
        rear.set_per_side("chain", true);
        assert!(rear.per_side("chain") && sides_mirror(&rear, "chain"));
        let saved = serde_json::to_value(&rear).unwrap();
        assert_eq!(saved["chain_stays_per_side"], true);
        assert!(saved.get("seat_stays_per_side").is_none());
        let reopened: RearTriangle = serde_json::from_value(saved).unwrap();
        assert!(reopened.declared_per_side("chain"));
        assert_eq!(
            reopened.sides_report(),
            json!({"chain":{"per_side":true,"declared":true,"mirrored":true},
                "seat":{"per_side":false,"declared":false,"mirrored":true}})
        );
    }

    #[test]
    fn tiny_numeric_noise_still_mirrors() {
        let (_, mut rear) = fixture();
        rear.stays.get_mut("seat_left").unwrap().start_offset_mm[0] += 1e-12;
        assert!(sides_mirror(&rear, "seat"));
        rear.stays.get_mut("seat_left").unwrap().wall_mm += 1e-6;
        assert!(!sides_mirror(&rear, "seat"));
    }
}
