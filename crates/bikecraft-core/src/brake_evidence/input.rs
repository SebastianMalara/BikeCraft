//! Argument types of the brake checks, with the limits the Python models enforce.
//!
//! Serialising a value gives what `model_dump(mode="json")` gave, so the checks
//! can echo their datums. Deserialising rejects what pydantic rejected; the
//! caller reports every such failure with the same generic public message.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::num::{hypot, V3};

/// A `Literal[...]` integer: pydantic also accepts a float with no fraction (160.0) and keeps the integer.
pub(super) fn literal_int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    let value = f64::deserialize(deserializer)?;
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Ok(value as i64)
    } else {
        Err(D::Error::custom("not an integer"))
    }
}

/// A float constrained to a range, as `Field(ge=.., le=..)` on a `StrictFloat`.
macro_rules! ranged {
    ($name:ident, $low:expr, $high:expr, open_low = $open:expr) => {
        #[derive(Clone, Copy, Debug, Serialize)]
        #[serde(transparent)]
        pub struct $name(pub f64);

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = f64::deserialize(deserializer)?;
                let inside = ($low..=$high).contains(&value) && !($open && value == $low);
                if inside {
                    Ok(Self(value))
                } else {
                    Err(D::Error::custom("number out of range"))
                }
            }
        }
    };
}

ranged!(Uncertainty, 0.0, 1000.0, open_low = false);
ranged!(RotorMm, 0.0, 1000.0, open_low = true);
ranged!(AngleDeg, 0.0, 360.0, open_low = false);
ranged!(UncertaintyDeg, 0.0, 180.0, open_low = false);

/// Python's `str.isspace`, which free-text evidence uses and which also counts the ASCII separators U+001C to U+001F.
pub(super) fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `StringConstraints(strip_whitespace=True, min_length=1, max_length=500)`. Pydantic strips Unicode
/// whitespace only, so U+001C to U+001F stay (unlike `str.strip`, see `is_py_space`).
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Evidence(pub String);

impl<'de> Deserialize<'de> for Evidence {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let stripped = text.trim();
        match stripped.chars().count() {
            1..=500 => Ok(Evidence(stripped.to_owned())),
            _ => Err(D::Error::custom("evidence length")),
        }
    }
}

/// An optional note of at most 500 characters, kept as written.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Note(pub String);

impl<'de> Deserialize<'de> for Note {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.chars().count() <= 500 {
            Ok(Note(text))
        } else {
            Err(D::Error::custom("note length"))
        }
    }
}

/// A point or direction with every coordinate inside +-10000 mm.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(transparent)]
pub struct Vec3(pub V3);

impl<'de> Deserialize<'de> for Vec3 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = V3::deserialize(deserializer)?;
        if value.iter().all(|c| (-10_000.0..=10_000.0).contains(c)) {
            Ok(Vec3(value))
        } else {
            Err(D::Error::custom("coordinate out of range"))
        }
    }
}

fn nonzero(vector: &Vec3, what: &'static str) -> Result<(), &'static str> {
    if hypot(&vector.0) < 1e-12 {
        Err(what)
    } else {
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AxisRaw {
    point_mm: Vec3,
    direction: Vec3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "AxisRaw")]
pub struct Axis {
    pub point_mm: Vec3,
    pub direction: Vec3,
}

impl TryFrom<AxisRaw> for Axis {
    type Error = &'static str;
    fn try_from(raw: AxisRaw) -> Result<Self, Self::Error> {
        nonzero(&raw.direction, "Axis direction must be nonzero")?;
        Ok(Axis {
            point_mm: raw.point_mm,
            direction: raw.direction,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaneRaw {
    point_mm: Vec3,
    outward_normal: Vec3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "PlaneRaw")]
pub struct Plane {
    pub point_mm: Vec3,
    pub outward_normal: Vec3,
}

impl TryFrom<PlaneRaw> for Plane {
    type Error = &'static str;
    fn try_from(raw: PlaneRaw) -> Result<Self, Self::Error> {
        nonzero(&raw.outward_normal, "Plane normal must be nonzero")?;
        Ok(Plane {
            point_mm: raw.point_mm,
            outward_normal: raw.outward_normal,
        })
    }
}

/// One declared reading: value, symmetric uncertainty and evidence.
pub trait Reading {
    fn parts(&self) -> (Option<f64>, Option<f64>, Option<&str>);
}

macro_rules! reading {
    ($name:ident, $value:ident) => {
        #[derive(Clone, Debug, Default, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub $value: Option<f64>,
            pub uncertainty_mm: Option<f64>,
            pub evidence: Option<String>,
        }

        impl Reading for $name {
            fn parts(&self) -> (Option<f64>, Option<f64>, Option<&str>) {
                (self.$value, self.uncertainty_mm, self.evidence.as_deref())
            }
        }
    };
}

reading!(Dimension, value_mm);
reading!(BoltProjection, projection_mm);
reading!(ThreadDepth, depth_mm);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IsLug {
    pub bore: Option<Dimension>,
    pub axle_radius: Option<Dimension>,
    pub thickness: Option<Dimension>,
    pub hub_face_offset: Option<Dimension>,
}

/// A choice of value is a string (`Literal`). Serde would also read `{"seat_stay": null}` as an enum
/// variant, which pydantic refuses, so these are read from text only.
macro_rules! choice {
    ($name:ident { $($variant:ident = $text:literal),+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Serialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $text),+
                }
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                match String::deserialize(deserializer)?.as_str() {
                    $($text => Ok($name::$variant),)+
                    _ => Err(D::Error::custom("not one of the allowed values")),
                }
            }
        }
    };
}

choice!(Mount { SeatStay = "seat_stay", Chainstay = "chainstay" });
choice!(Hub { Qr135 = "135_qr", EThru142 = "142_e_thru", EThru148 = "148_e_thru" });

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clocking {
    pub rotor_diameter_mm: RotorMm,
    pub angle_i_deg: AngleDeg,
    pub uncertainty_deg: Option<UncertaintyDeg>,
    pub evidence: Option<Note>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RearIsRequest {
    pub mount: Mount,
    pub hub: Hub,
    pub spacing: Option<Dimension>,
    pub lug_m: Option<IsLug>,
    pub lug_n: Option<IsLug>,
    pub clocking: Option<Clocking>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotDimensions {
    pub overall_width: Option<Dimension>,
    pub minor_dimension: Option<Dimension>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontFlatThruSlots {
    pub upper_slot: Option<SlotDimensions>,
    pub lower_slot: Option<SlotDimensions>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IsForkAxleDatums {
    pub axle: Axis,
    pub upper_hole: Axis,
    pub lower_hole: Axis,
    pub upper_uncertainty_mm: Uncertainty,
    pub lower_uncertainty_mm: Uncertainty,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightDatums {
    pub axle: Axis,
    pub forward_face: Plane,
    pub rear_face: Plane,
    pub uncertainty_mm: Uncertainty,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossThickness {
    pub caliper_face: Plane,
    pub washer_seat: Plane,
    pub uncertainty_mm: Uncertainty,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThicknessDatums {
    pub forward_boss: Option<BossThickness>,
    pub rear_boss: Option<BossThickness>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LateralDatums {
    pub dropout_face: Plane,
    pub forward_slot: Option<Axis>,
    pub rear_slot: Option<Axis>,
    pub uncertainty_mm: Uncertainty,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontLateral {
    pub dropout_face: Plane,
    pub upper_bore: Option<Axis>,
    pub uncertainty_mm: Uncertainty,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadDepths {
    pub upper_bore: Option<ThreadDepth>,
    pub lower_bore: Option<ThreadDepth>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BracketDatums {
    pub axle: Axis,
    pub upper_face: Plane,
    pub lower_face: Plane,
    pub lower_bore: Option<Axis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lateral: Option<FrontLateral>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complete_thread_depth: Option<ThreadDepths>,
    pub uncertainty_mm: Uncertainty,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RearFlatReport {
    #[serde(deserialize_with = "literal_int")]
    pub rotor_diameter_mm: i64,
    #[serde(deserialize_with = "literal_int")]
    pub hub_spacing_mm: i64,
    #[serde(deserialize_with = "literal_int")]
    pub nominal_thickness_mm: i64,
    pub evidence: Evidence,
    pub axle: Option<Axis>,
    pub dropout_face: Option<Plane>,
    pub forward_face: Option<Plane>,
    pub rear_face: Option<Plane>,
    pub forward_slot: Option<Axis>,
    pub rear_slot: Option<Axis>,
    pub forward_washer_seat: Option<Plane>,
    pub rear_washer_seat: Option<Plane>,
    pub height_uncertainty_mm: Option<Uncertainty>,
    pub lateral_uncertainty_mm: Option<Uncertainty>,
    pub spacing_uncertainty_mm: Option<Uncertainty>,
    pub forward_thickness_uncertainty_mm: Option<Uncertainty>,
    pub rear_thickness_uncertainty_mm: Option<Uncertainty>,
}
