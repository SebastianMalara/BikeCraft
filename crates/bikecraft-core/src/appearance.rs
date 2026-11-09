//! Portable frame paint and inert, tube-relative artwork.
use crate::{
    accessories::Host, assembly, documents, interfaces::Vector, models::FrameSpec, CoreError,
    CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const TUBES: &[&str] = &["top_tube", "down_tube", "seat_tube", "head_tube"];
const PAINT: &[&str] = &[
    "top_tube",
    "down_tube",
    "seat_tube",
    "head_tube",
    "seat_stays",
    "chain_stays",
    "bb_shell",
    "fork",
];

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub id: String,
    pub tube: String,
    pub station_pct: f64,
    pub offset_mm: f64,
    pub size_mm: f64,
    pub rotation_deg: f64,
    pub color: String,
    pub art: Art,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Art {
    Text { text: String },
    Vector { polygons: Vec<Vec<[f64; 2]>> },
}

pub struct ResolvedMark<'a> {
    pub mark: &'a Mark,
    pub origin: Vector,
    pub tangent: Vector,
}

fn valid_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload/appearance", message)
}

impl Appearance {
    pub fn is_empty(&self) -> bool {
        self.base.is_none() && self.colors.is_empty() && self.marks.is_empty()
    }

    pub fn color<'a>(&'a self, part: &str, fallback: &'a str) -> &'a str {
        self.colors
            .get(part)
            .map(String::as_str)
            .or_else(|| {
                if part == "fork" {
                    None
                } else {
                    self.base.as_deref()
                }
            })
            .unwrap_or(fallback)
    }

    pub fn resolve_marks(
        &self,
        geometry: &Value,
        spec: &FrameSpec,
    ) -> CoreResult<Vec<ResolvedMark<'_>>> {
        self.marks
            .iter()
            .filter(|mark| {
                (mark.tube != "top_tube" || spec.has_top_tube())
                    && (mark.tube != "down_tube" || spec.has_down_tube())
            })
            .map(|mark| {
                let host = Host::for_tube(&mark.tube, geometry, spec, &Value::Null)?;
                let sample = host.sample(host.length() * mark.station_pct / 100.)?;
                Ok(ResolvedMark {
                    mark,
                    origin: sample.origin,
                    tangent: sample.tangent,
                })
            })
            .collect()
    }
}

pub fn read(value: &Value) -> CoreResult<Appearance> {
    let mut look: Appearance = serde_json::from_value(value.clone())
        .map_err(|_| invalid("Invalid paint or artwork configuration"))?;
    if look
        .base
        .as_deref()
        .is_some_and(|color| !valid_color(color))
        || look
            .colors
            .iter()
            .any(|(part, color)| !PAINT.contains(&part.as_str()) || !valid_color(color))
        || look.marks.len() > 12
    {
        return Err(invalid("Invalid color, part or number of decals"));
    }
    if let Some(base) = &mut look.base {
        base.make_ascii_lowercase();
    }
    for color in look.colors.values_mut() {
        color.make_ascii_lowercase();
    }
    let mut ids = BTreeSet::new();
    for mark in &mut look.marks {
        if mark.id.is_empty()
            || mark.id.len() > 32
            || !mark
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !ids.insert(mark.id.clone())
            || !TUBES.contains(&mark.tube.as_str())
            || !valid_color(&mark.color)
            || !(0. ..=100.).contains(&mark.station_pct)
            || !(-60. ..=60.).contains(&mark.offset_mm)
            || !(4. ..=120.).contains(&mark.size_mm)
            || !(-180. ..=180.).contains(&mark.rotation_deg)
        {
            return Err(invalid(
                "Invalid decal identifier, tube, placement or color",
            ));
        }
        mark.color.make_ascii_lowercase();
        match &mark.art {
            Art::Text { text }
                if text.trim().is_empty()
                    || text.chars().count() > 40
                    || text.chars().any(char::is_control) =>
            {
                return Err(invalid(
                    "Text decals require one line of up to 40 characters",
                ));
            }
            Art::Vector { polygons }
                if polygons.is_empty()
                    || polygons.len() > 24
                    || polygons.iter().any(|poly| {
                        !(3..=64).contains(&poly.len())
                            || poly.iter().flatten().any(|n| !(-0.5..=0.5).contains(n))
                    }) =>
            {
                return Err(invalid(
                    "Vector logos require 1–24 normalized polygons of 3–64 points",
                ));
            }
            _ => (),
        }
    }
    Ok(look)
}

pub fn apply(document: &Value, appearance: &Value) -> CoreResult<Value> {
    let look = read(appearance)?;
    let is_assembly = document.get("assembly_version").is_some();
    let mut normalized = if is_assembly {
        assembly::normalize(document)?
    } else {
        documents::load_document(document)?
    };
    let frame = if is_assembly {
        &mut normalized["frame"]
    } else {
        &mut normalized
    };
    if frame["geometry"]["topology"]["omit_down_tube"] == true
        && look.marks.iter().any(|m| m.tube == "down_tube")
    {
        return Err(CoreError::geometry(
            "The standard down tube is absent from this topology",
        ));
    }
    if look.is_empty() {
        frame.as_object_mut().unwrap().remove("appearance");
    } else {
        frame["appearance"] = json!(look);
    }
    Ok(json!({"document":normalized}))
}
