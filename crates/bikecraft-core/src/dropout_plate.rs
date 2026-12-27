//! The 2D profile of the two generic dropout plates (#239): one outline and
//! its holes, shared by the 3D plate bodies and the 1:1 DXF for laser or
//! waterjet cutting.
//!
//! Plate coordinates are frame-relative and centred on the axle: `x` along the
//! plate's x axis (forward, towards the bottom bracket, on an unrotated plate),
//! `z` along its z axis (up). The outline stays the axle-centred
//! `plate_length_mm` × `plate_height_mm` rectangle every consumer already
//! reads; [`fit`] derives that size from the axle, the stay ends and the
//! fittings. Without fittings the plates are the legacy generic plates.

use crate::rear_triangle::RearTriangle;
use crate::{CoreError, CoreResult};
use serde_json::Value;
use std::fmt::Write;

/// Material the outline keeps around the axle, stay ends and eyelets when it
/// is fitted, mm.
pub const FIT_MARGIN_MM: f64 = 6.;
/// Least web between a fitting hole and the plate edge or another hole, mm.
pub const MIN_WEB_MM: f64 = 2.;
const MAX_EYELETS: usize = 4;
/// Shown in the DXF and the editor: the plate is study geometry.
pub const GENERIC_NOTE: &str =
    "Generic dropout plate: not certified for any axle, hanger or dropout standard";

/// Optional fittings on the dropout plates. Absent: the legacy generic plate.
///
/// JSON: `{"hanger": {x_mm, z_mm, length_mm, height_mm, hole_diameter_mm = 0},
/// "eyelets": [{x_mm, z_mm, diameter_mm}]}`, both optional, unknown keys
/// refused. Read and written by hand ([`TryFrom`] / [`From`] [`Value`]) rather
/// than derived, which
/// keeps the web build's startup module small.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlateFittings {
    /// The derailleur hanger area on the drive plate.
    pub hanger: Option<HangerArea>,
    /// Eyelet holes (rack, fender) on both plates.
    pub eyelets: Vec<FittingHole>,
}

/// A rectangular area of plate kept for a hanger, centred at `x_mm`, `z_mm`
/// from the axle, with an optional bolt hole at its centre (0 = none).
#[derive(Clone, Debug, PartialEq)]
pub struct HangerArea {
    pub x_mm: f64,
    pub z_mm: f64,
    pub length_mm: f64,
    pub height_mm: f64,
    pub hole_diameter_mm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FittingHole {
    pub x_mm: f64,
    pub z_mm: f64,
    pub diameter_mm: f64,
}

const INVALID_FITTINGS: &str = "Invalid dropout plate fittings";

/// The numbers of `keys` from a JSON object with no other keys; a key listed
/// in `optional` reads 0 when absent.
fn numbers<const N: usize>(
    value: &Value,
    keys: [&str; N],
    optional: &[&str],
) -> Result<[f64; N], String> {
    let object = value
        .as_object()
        .filter(|o| o.keys().all(|k| keys.contains(&k.as_str())));
    let object = object.ok_or(INVALID_FITTINGS)?;
    let mut out = [0.; N];
    for (slot, key) in out.iter_mut().zip(keys) {
        match object.get(key) {
            Some(v) => *slot = v.as_f64().ok_or(INVALID_FITTINGS)?,
            None if optional.contains(&key) => {}
            None => return Err(INVALID_FITTINGS.into()),
        }
    }
    Ok(out)
}

impl TryFrom<Value> for PlateFittings {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        let mut fittings = Self::default();
        for (key, item) in value.as_object().ok_or(INVALID_FITTINGS)? {
            match key.as_str() {
                "hanger" if item.is_null() => {}
                "hanger" => {
                    let keys = ["x_mm", "z_mm", "length_mm", "height_mm", "hole_diameter_mm"];
                    let [x_mm, z_mm, length_mm, height_mm, hole_diameter_mm] =
                        numbers(item, keys, &["hole_diameter_mm"])?;
                    fittings.hanger = Some(HangerArea {
                        x_mm,
                        z_mm,
                        length_mm,
                        height_mm,
                        hole_diameter_mm,
                    });
                }
                "eyelets" => {
                    for hole in item.as_array().ok_or(INVALID_FITTINGS)? {
                        let [x_mm, z_mm, diameter_mm] =
                            numbers(hole, ["x_mm", "z_mm", "diameter_mm"], &[])?;
                        fittings.eyelets.push(FittingHole {
                            x_mm,
                            z_mm,
                            diameter_mm,
                        });
                    }
                }
                _ => return Err(INVALID_FITTINGS.into()),
            }
        }
        Ok(fittings)
    }
}

/// A JSON object of numbers.
fn object<const N: usize>(pairs: [(&str, f64); N]) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_string(), Value::from(v)))
            .collect(),
    )
}

impl From<PlateFittings> for Value {
    fn from(fittings: PlateFittings) -> Self {
        let mut out = serde_json::Map::new();
        if let Some(h) = fittings.hanger {
            let hanger = [
                ("x_mm", h.x_mm),
                ("z_mm", h.z_mm),
                ("length_mm", h.length_mm),
                ("height_mm", h.height_mm),
            ];
            let mut hanger = object(hanger);
            hanger["hole_diameter_mm"] = Value::from(h.hole_diameter_mm);
            out.insert("hanger".into(), hanger);
        }
        if !fittings.eyelets.is_empty() {
            let eyelets = fittings.eyelets.iter().map(|e| {
                object([
                    ("x_mm", e.x_mm),
                    ("z_mm", e.z_mm),
                    ("diameter_mm", e.diameter_mm),
                ])
            });
            out.insert("eyelets".into(), Value::Array(eyelets.collect()));
        }
        Value::Object(out)
    }
}

/// A through-hole of one plate, centred at `x_mm`, `z_mm` from the axle.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub role: &'static str,
    pub x_mm: f64,
    pub z_mm: f64,
    pub diameter_mm: f64,
}

/// One plate's 2D profile.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub side: &'static str,
    pub length_mm: f64,
    pub height_mm: f64,
    /// The axle hole first.
    pub holes: Vec<Hole>,
}

impl Profile {
    /// The outline corners, counter-clockwise from the lower rear corner.
    pub fn outline(&self) -> [[f64; 2]; 4] {
        let (x, z) = (self.length_mm / 2., self.height_mm / 2.);
        [[-x, -z], [x, -z], [x, z], [-x, z]]
    }
}

fn invalid<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::validation(message))
}

impl PlateFittings {
    pub fn is_empty(&self) -> bool {
        self.hanger.is_none() && self.eyelets.is_empty()
    }

    /// The fitting holes of one side.
    pub fn holes(&self, side: &str) -> Vec<Hole> {
        let mut holes: Vec<Hole> = self
            .eyelets
            .iter()
            .map(|e| Hole {
                role: "eyelet",
                x_mm: e.x_mm,
                z_mm: e.z_mm,
                diameter_mm: e.diameter_mm,
            })
            .collect();
        if side == "drive" {
            if let Some(h) = self.hanger.as_ref().filter(|h| h.hole_diameter_mm > 0.) {
                holes.push(Hole {
                    role: "hanger",
                    x_mm: h.x_mm,
                    z_mm: h.z_mm,
                    diameter_mm: h.hole_diameter_mm,
                });
            }
        }
        holes
    }

    /// Checks against a fixed plate of `length` × `height` with an axle hole.
    pub(crate) fn validate(&self, length: f64, height: f64, axle: f64) -> CoreResult<()> {
        let finite = |values: &[f64]| values.iter().all(|v| v.is_finite() && v.abs() <= 200.);
        if self.eyelets.len() > MAX_EYELETS {
            return invalid("At most four eyelet holes per dropout plate");
        }
        if let Some(h) = &self.hanger {
            if !finite(&[h.x_mm, h.z_mm, h.length_mm, h.height_mm, h.hole_diameter_mm])
                || !(2. ..=100.).contains(&h.length_mm)
                || !(2. ..=100.).contains(&h.height_mm)
                || h.hole_diameter_mm < 0.
                || h.hole_diameter_mm >= h.length_mm.min(h.height_mm)
            {
                return invalid("Invalid hanger area dimensions");
            }
            if h.x_mm.abs() + h.length_mm / 2. > length / 2. + 1e-9
                || h.z_mm.abs() + h.height_mm / 2. > height / 2. + 1e-9
            {
                return invalid("Hanger area must lie on the dropout plate");
            }
        }
        if self.eyelets.iter().any(|e| {
            !finite(&[e.x_mm, e.z_mm, e.diameter_mm]) || !(1. ..=30.).contains(&e.diameter_mm)
        }) {
            return invalid("Invalid eyelet hole dimensions");
        }
        for side in ["left", "drive"] {
            let holes = self.holes(side);
            for (i, a) in holes.iter().enumerate() {
                let r = a.diameter_mm / 2. + MIN_WEB_MM;
                if a.x_mm.abs() + r > length / 2. + 1e-9 || a.z_mm.abs() + r > height / 2. + 1e-9 {
                    return invalid("Fitting hole must lie inside the dropout plate");
                }
                if a.x_mm.hypot(a.z_mm) < r + axle / 2. - 1e-9 {
                    return invalid("Fitting hole must clear the axle hole");
                }
                if holes[i + 1..].iter().any(|b| {
                    (a.x_mm - b.x_mm).hypot(a.z_mm - b.z_mm) < r + b.diameter_mm / 2. - 1e-9
                }) {
                    return invalid("Fitting holes must not overlap");
                }
            }
        }
        Ok(())
    }
}

fn number(value: &Value, key: &str) -> CoreResult<f64> {
    value[key]
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| CoreError::validation(format!("Missing dropout value {key}")))
}

/// The two plates' profiles from resolved dropouts (`rear_triangle.dropouts`
/// of a solved geometry), left first.
pub fn profiles(dropouts: &Value) -> CoreResult<[Profile; 2]> {
    let fittings: PlateFittings = match dropouts.get("fittings").filter(|v| !v.is_null()) {
        Some(v) => PlateFittings::try_from(v.clone()).map_err(CoreError::validation)?,
        None => PlateFittings::default(),
    };
    let length = number(dropouts, "plate_length_mm")?;
    let height = number(dropouts, "plate_height_mm")?;
    let axle = number(dropouts, "axle_diameter_mm")?;
    let plate = |side| {
        let mut holes = vec![Hole {
            role: "axle",
            x_mm: 0.,
            z_mm: 0.,
            diameter_mm: axle,
        }];
        holes.extend(fittings.holes(side));
        Profile {
            side,
            length_mm: length,
            height_mm: height,
            holes,
        }
    };
    Ok([plate("left"), plate("drive")])
}

/// The axle-centred plate size that covers the axle hole (and slider
/// travel), the stay ends and the fittings with [`FIT_MARGIN_MM`] of material.
pub fn fit(rear: &RearTriangle) -> (f64, f64) {
    let d = &rear.dropouts;
    let axle = d.axle_diameter_mm.max(d.hub_seat_diameter_mm.unwrap_or(0.)) / 2.;
    let travel = d.slider_min_mm.abs().max(d.slider_max_mm.abs());
    let mut x: f64 = travel + axle + FIT_MARGIN_MM;
    let mut z: f64 = axle + FIT_MARGIN_MM;
    for stay in rear.stays.values() {
        let [sx, _, sz] = stay.end_offset_mm;
        let r = stay.envelope_mm() / 2. + FIT_MARGIN_MM;
        x = x.max(sx.abs() + r);
        z = z.max(sz.abs() + r);
    }
    if let Ok(Some(f)) = d.plate_fittings() {
        if let Some(h) = &f.hanger {
            x = x.max(h.x_mm.abs() + h.length_mm / 2.);
            z = z.max(h.z_mm.abs() + h.height_mm / 2.);
        }
        for e in &f.eyelets {
            x = x.max(e.x_mm.abs() + e.diameter_mm / 2. + FIT_MARGIN_MM);
            z = z.max(e.z_mm.abs() + e.diameter_mm / 2. + FIT_MARGIN_MM);
        }
    }
    // Whole tenths of a millimetre, never smaller than what was covered.
    let up = |v: f64| (v * 20.).ceil() / 10.;
    (up(x), up(z))
}

/// Gap between the two plates in the DXF, mm.
const DXF_GAP_MM: f64 = 20.;

/// Where a plate's axle sits in the DXF: the left plate at the origin, the
/// drive plate to its right.
pub fn dxf_origin(profiles: &[Profile; 2], side: &str) -> [f64; 2] {
    if side == "left" {
        [0., 0.]
    } else {
        [
            profiles[0].length_mm / 2. + DXF_GAP_MM + profiles[1].length_mm / 2.,
            0.,
        ]
    }
}

/// Both plates, 1:1 in millimetres, seen from the drive side (forward to the
/// right): outlines on `OUTLINE`, holes on `HOLES`, side names and the generic
/// note on `TEXT`.
/// `words` are the lines a person reads, in their language: the left plate's
/// caption, the right one's and the note. They are written in plain letters.
pub fn dxf(dropouts: &Value, words: [&str; 3]) -> CoreResult<String> {
    let plates = profiles(dropouts)?;
    let mut out = format!("999\nBikeCraft dropout plates / mm / 1:1 / {GENERIC_NOTE}\n");
    out.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n9\n$MEASUREMENT\n70\n1\n0\nENDSEC\n");
    out.push_str(
        "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n5\n1\n330\n0\n100\nAcDbSymbolTable\n70\n4\n",
    );
    for (layer, color) in [("0", 7), ("OUTLINE", 7), ("HOLES", 1), ("TEXT", 3)] {
        let _ = write!(
            out,
            "0\nLAYER\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\n{layer}\n70\n0\n62\n{color}\n6\nCONTINUOUS\n"
        );
    }
    out.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let text = |out: &mut String, [x, y]: [f64; 2], height: f64, value: &str| {
        let _ = write!(
            out,
            "0\nTEXT\n100\nAcDbEntity\n8\nTEXT\n100\nAcDbText\n10\n{x:.6}\n20\n{y:.6}\n30\n0.0\n40\n{height:.3}\n1\n{value}\n100\nAcDbText\n"
        );
    };
    let mut bottom: f64 = 0.;
    for plate in &plates {
        let [ox, oy] = dxf_origin(&plates, plate.side);
        out.push_str(
            "0\nLWPOLYLINE\n100\nAcDbEntity\n8\nOUTLINE\n100\nAcDbPolyline\n90\n4\n70\n1\n",
        );
        for [x, z] in plate.outline() {
            let _ = write!(out, "10\n{:.6}\n20\n{:.6}\n", ox + x, oy + z);
        }
        for hole in &plate.holes {
            let _ = write!(
                out,
                "0\nCIRCLE\n100\nAcDbEntity\n8\nHOLES\n100\nAcDbCircle\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n",
                ox + hole.x_mm,
                oy + hole.z_mm,
                hole.diameter_mm / 2.
            );
        }
        let label = words[usize::from(plate.side != "left")];
        let base = oy - plate.height_mm / 2. - 6.;
        text(
            &mut out,
            [ox - plate.length_mm / 2., base],
            3.5,
            &crate::hole_wrap::plain(label),
        );
        bottom = bottom.min(base);
    }
    text(
        &mut out,
        [-plates[0].length_mm / 2., bottom - 6.],
        2.5,
        &crate::hole_wrap::plain(words[2]),
    );
    out.push_str("0\nENDSEC\n0\nEOF\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn resolved(fittings: Value) -> Value {
        let mut d = json!({
            "carrier_origin_mm": [-400., 0., 300.], "mode": "fixed",
            "left_reference_y_mm": 67.5, "drive_reference_y_mm": -67.5,
            "plate_length_mm": 60., "plate_height_mm": 70., "plate_thickness_mm": 6.,
            "axle_diameter_mm": 12., "slider_min_mm": 0., "slider_max_mm": 0.,
            "hub_seat_diameter_mm": null,
        });
        if !fittings.is_null() {
            d["fittings"] = fittings;
        }
        d
    }

    /// Parse the entities this writer emits: closed LWPOLYLINEs and CIRCLEs
    /// per layer, plus the layer table and TEXT values.
    pub(crate) struct Decoded {
        pub layers: Vec<String>,
        pub outlines: Vec<Vec<[f64; 2]>>,
        pub circles: Vec<[f64; 3]>,
        pub texts: Vec<String>,
        pub units: i64,
    }

    pub(crate) fn decode(dxf: &str) -> Decoded {
        let lines: Vec<&str> = dxf.lines().collect();
        let pairs: Vec<(i32, &str)> = lines
            .chunks(2)
            .map(|c| (c[0].trim().parse().unwrap(), c[1].trim()))
            .collect();
        let mut out = Decoded {
            layers: vec![],
            outlines: vec![],
            circles: vec![],
            texts: vec![],
            units: 0,
        };
        for (i, &(code, value)) in pairs.iter().enumerate() {
            if (code, value) == (9, "$INSUNITS") {
                out.units = pairs[i + 1].1.parse().unwrap();
            }
            if code != 0 {
                continue;
            }
            // The entity's own group codes, up to the next 0.
            let end = pairs[i + 1..]
                .iter()
                .position(|p| p.0 == 0)
                .map_or(pairs.len(), |n| i + 1 + n);
            let body = &pairs[i + 1..end];
            let get = |code: i32| body.iter().find(|p| p.0 == code).map(|p| p.1);
            let num = |code: i32| get(code).unwrap().parse::<f64>().unwrap();
            // R2000 (AC1015) readers need the subclass markers.
            let subclass = |name: &str| {
                assert!(
                    body.contains(&(100, "AcDbEntity")),
                    "{value} without AcDbEntity"
                );
                assert!(body.contains(&(100, name)), "{value} without {name}");
            };
            match value {
                "LAYER" => {
                    assert!(body.contains(&(100, "AcDbLayerTableRecord")));
                    out.layers.push(get(2).unwrap().to_string());
                }
                "LWPOLYLINE" => {
                    subclass("AcDbPolyline");
                    assert_eq!(get(8), Some("OUTLINE"));
                    assert_eq!(get(70), Some("1"), "closed");
                    let xs = body
                        .iter()
                        .filter(|p| p.0 == 10)
                        .map(|p| p.1.parse().unwrap());
                    let ys = body
                        .iter()
                        .filter(|p| p.0 == 20)
                        .map(|p| p.1.parse().unwrap());
                    out.outlines.push(xs.zip(ys).map(|(x, y)| [x, y]).collect());
                }
                "CIRCLE" => {
                    subclass("AcDbCircle");
                    assert_eq!(get(8), Some("HOLES"));
                    out.circles.push([num(10), num(20), num(40)]);
                }
                "TEXT" => {
                    subclass("AcDbText");
                    assert_eq!(get(8), Some("TEXT"));
                    out.texts.push(get(1).unwrap().to_string());
                }
                _ => {}
            }
        }
        out
    }

    const WORDS: [&str; 3] = [
        "Piastra SINISTRA, spessore 6,0 mm",
        "Piastra DESTRA, spessore 6,0 mm",
        "non certificata, uno studio",
    ];

    /// R14-08: the captions are the words given, in plain letters.
    #[test]
    fn dxf_captions_are_the_readers_words_in_plain_letters() {
        let d = resolved(Value::Null);
        let text = dxf(&d, WORDS).unwrap();
        assert!(
            text.contains("\nPiastra SINISTRA, spessore 6,0 mm\n")
                && text.contains("\nPiastra DESTRA")
        );
        assert!(!text.contains("LEFT plate") && text.is_ascii());
    }

    #[test]
    fn legacy_plates_keep_one_axle_hole() {
        let [left, drive] = profiles(&resolved(Value::Null)).unwrap();
        for p in [&left, &drive] {
            assert_eq!(p.holes.len(), 1);
            assert_eq!(p.holes[0].role, "axle");
            assert_eq!(
                p.outline(),
                [[-30., -35.], [30., -35.], [30., 35.], [-30., 35.]]
            );
        }
    }

    #[test]
    fn dxf_matches_the_profiles_in_millimetres_with_layers_and_sides() {
        let fittings = json!({
            "hanger": {"x_mm": -8., "z_mm": -22., "length_mm": 16., "height_mm": 18., "hole_diameter_mm": 10.},
            "eyelets": [{"x_mm": 14., "z_mm": 20., "diameter_mm": 5.}],
        });
        let d = resolved(fittings);
        let plates = profiles(&d).unwrap();
        assert_eq!(plates[0].holes.len(), 2, "left: axle and eyelet");
        assert_eq!(plates[1].holes.len(), 3, "drive: axle, eyelet, hanger");
        let text = dxf(&d, WORDS).unwrap();
        let decoded = decode(&text);
        assert_eq!(decoded.units, 4, "millimetres");
        for layer in ["OUTLINE", "HOLES", "TEXT"] {
            assert!(decoded.layers.iter().any(|l| l == layer), "{layer}");
        }
        assert_eq!(decoded.outlines.len(), 2);
        assert_eq!(decoded.circles.len(), 5);
        for (plate, outline) in plates.iter().zip(&decoded.outlines) {
            let [ox, oy] = dxf_origin(&plates, plate.side);
            for (a, b) in plate.outline().iter().zip(outline) {
                assert!((a[0] + ox - b[0]).abs() < 0.05 && (a[1] + oy - b[1]).abs() < 0.05);
            }
            for hole in &plate.holes {
                assert!(decoded.circles.iter().any(|c| {
                    (c[0] - ox - hole.x_mm).abs() < 0.05
                        && (c[1] - oy - hole.z_mm).abs() < 0.05
                        && (c[2] * 2. - hole.diameter_mm).abs() < 0.05
                }));
            }
        }
        assert!(decoded.texts.iter().any(|t| t == WORDS[0]));
        assert!(decoded.texts.iter().any(|t| t == WORDS[1]));
        assert!(decoded.texts.iter().any(|t| t == WORDS[2]));
    }

    #[test]
    fn dxf_matches_the_3d_plate_bodies_within_0_05_mm() {
        use bikecraft_cad::Shape;
        let fittings = json!({
            "hanger": {"x_mm": -8., "z_mm": -22., "length_mm": 16., "height_mm": 18., "hole_diameter_mm": 10.},
            "eyelets": [{"x_mm": 14., "z_mm": 20., "diameter_mm": 5.}],
        });
        for d in [resolved(Value::Null), resolved(fittings)] {
            let plates = profiles(&d).unwrap();
            let decoded = decode(&dxf(&d, WORDS).unwrap());
            let bodies = crate::cad::rear::plates(&d, false).unwrap();
            for (body, plate) in bodies.iter().zip(&plates) {
                assert_eq!(body.name, format!("rear_dropout_{}", plate.side));
                let sign = if plate.side == "left" { -1. } else { 1. };
                // The body's own holes, back in plate coordinates.
                let holes: Vec<[f64; 3]> = match &body.shape {
                    Shape::DropoutPlate { hole_diameter, .. } => vec![[0., 0., *hole_diameter]],
                    Shape::MountingPlate { holes, .. } => holes
                        .iter()
                        .map(|h| [h.x_mm, h.y_mm * sign, h.diameter_mm])
                        .collect(),
                    other => panic!("{other:?}"),
                };
                let [ox, oy] = dxf_origin(&plates, plate.side);
                let circles: Vec<[f64; 3]> = decoded
                    .circles
                    .iter()
                    .filter(|c| (c[0] - ox).abs() < plate.length_mm / 2.)
                    .map(|c| [c[0] - ox, c[1] - oy, c[2] * 2.])
                    .collect();
                assert_eq!(circles.len(), holes.len(), "{}", plate.side);
                for h in &holes {
                    assert!(
                        circles
                            .iter()
                            .any(|c| (0..3).all(|i| (c[i] - h[i]).abs() < 0.05)),
                        "{h:?} in {circles:?}"
                    );
                }
                // The tessellated solid: its extent is the DXF outline and every
                // hole has a rim of vertices on the DXF circle and none inside.
                let mesh = bikecraft_cad::mesh::tessellate_body(body).unwrap();
                let points: Vec<[f64; 2]> = mesh
                    .vertices
                    .iter()
                    .map(|v| [f64::from(v[0]) + 400., f64::from(v[2]) - 300.])
                    .collect();
                let outline = &decoded.outlines[usize::from(plate.side == "drive")];
                for axis in 0..2 {
                    let lo = points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
                    let hi = points
                        .iter()
                        .map(|p| p[axis])
                        .fold(f64::NEG_INFINITY, f64::max);
                    let shift = [ox, oy][axis];
                    let dlo = outline
                        .iter()
                        .map(|p| p[axis] - shift)
                        .fold(f64::INFINITY, f64::min);
                    let dhi = outline
                        .iter()
                        .map(|p| p[axis] - shift)
                        .fold(f64::NEG_INFINITY, f64::max);
                    assert!(
                        (lo - dlo).abs() < 0.05 && (hi - dhi).abs() < 0.05,
                        "{lo} {hi} vs {dlo} {dhi}"
                    );
                }
                for c in &circles {
                    let r = c[2] / 2.;
                    let distance = |p: &[f64; 2]| (p[0] - c[0]).hypot(p[1] - c[1]);
                    assert!(
                        points
                            .iter()
                            .filter(|p| (distance(p) - r).abs() < 0.05)
                            .count()
                            >= 8
                    );
                    assert!(points.iter().all(|p| distance(p) > r - 0.05));
                }
            }
        }
    }

    #[test]
    fn fit_covers_axle_stays_and_fittings() {
        let spec = crate::models::FrameSpec::default();
        let mut rear = crate::rear_triangle::defaults(&spec).unwrap();
        // Default stays end 18 mm forward on the axle line, 19 mm chain stays.
        let (length, height) = fit(&rear);
        close(length, 2. * (18. + 9.5 + FIT_MARGIN_MM));
        close(height, 2. * (9.5 + FIT_MARGIN_MM));
        rear.dropouts.fittings = Some(Value::from(PlateFittings {
            hanger: Some(HangerArea {
                x_mm: -6.,
                z_mm: -30.,
                length_mm: 16.,
                height_mm: 18.,
                hole_diameter_mm: 10.,
            }),
            eyelets: vec![],
        }));
        let (length, height) = fit(&rear);
        close(length, 2. * (18. + 9.5 + FIT_MARGIN_MM));
        close(height, 2. * (30. + 9.));
        rear.dropouts.plate_length_mm = length;
        rear.dropouts.plate_height_mm = height;
        rear.validate().unwrap();
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 0.11, "{a} vs {b}");
    }

    #[test]
    fn fittings_json_round_trips_and_refuses_unknown_keys() {
        let text = json!({"hanger": {"x_mm": -8., "z_mm": -22., "length_mm": 16., "height_mm": 18.},
                          "eyelets": [{"x_mm": 14., "z_mm": 20., "diameter_mm": 5.}]});
        let fittings = PlateFittings::try_from(text).unwrap();
        assert_eq!(
            fittings.hanger.as_ref().unwrap().hole_diameter_mm,
            0.,
            "the bolt hole is optional"
        );
        let back = Value::from(fittings.clone());
        assert_eq!(back["hanger"]["hole_diameter_mm"], 0.);
        assert_eq!(PlateFittings::try_from(back).unwrap(), fittings);
        let empty = Value::from(PlateFittings::default());
        assert_eq!(empty, json!({}), "empty parts are left out");
        for bad in [
            json!({"hanger": {"x_mm": 0., "z_mm": 0., "length_mm": 4., "height_mm": 4., "colour": 1}}),
            json!({"eyelets": [{"x_mm": 0., "z_mm": 0.}]}),
            json!({"eyelets": [{"x_mm": 0., "z_mm": 0., "diameter_mm": "5"}]}),
            json!({"bosses": []}),
            json!([]),
        ] {
            let err = PlateFittings::try_from(bad.clone()).unwrap_err();
            assert!(err.contains(INVALID_FITTINGS), "{bad}: {err}");
        }
    }

    #[test]
    fn fittings_are_checked_against_the_plate() {
        let ok = PlateFittings {
            hanger: Some(HangerArea {
                x_mm: -8.,
                z_mm: -22.,
                length_mm: 16.,
                height_mm: 18.,
                hole_diameter_mm: 10.,
            }),
            eyelets: vec![FittingHole {
                x_mm: 14.,
                z_mm: 20.,
                diameter_mm: 5.,
            }],
        };
        ok.validate(60., 70., 12.).unwrap();
        let err = |f: &PlateFittings| f.validate(60., 70., 12.).unwrap_err().to_string();
        let mut out = ok.clone();
        out.hanger.as_mut().unwrap().z_mm = -30.;
        assert!(err(&out).contains("Hanger area must lie on the dropout plate"));
        let mut axle = ok.clone();
        axle.eyelets[0] = FittingHole {
            x_mm: 6.,
            z_mm: 0.,
            diameter_mm: 5.,
        };
        assert!(err(&axle).contains("clear the axle hole"));
        let mut edge = ok.clone();
        edge.eyelets[0].x_mm = 27.;
        assert!(err(&edge).contains("inside the dropout plate"));
        let mut overlap = ok.clone();
        overlap.eyelets[0] = FittingHole {
            x_mm: -8.,
            z_mm: -22.,
            diameter_mm: 5.,
        };
        assert!(err(&overlap).contains("must not overlap"));
    }
}
