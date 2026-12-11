//! A generic kickstand plate between the chain stays, behind the bottom
//! bracket (#246): a flat rectangular plate with a bolt-hole pair.
//!
//! The plate sits at one shared station, the same arc length from the start of
//! each chain stay, from its front edge (`front_edge_mm`) back over its length,
//! and spans the two stay centrelines, so its edges lie inside
//! the stays. Plate coordinates: `x` forward along the stays' mean direction,
//! `y` across from the drive stay to the left stay, the normal up (`x × y`).
//! The mid-plane passes through both centrelines; the two holes sit on the
//! plate's centreline at `x = ±spacing / 2`.
//!
//! The spec is kept as JSON on [`crate::rear_triangle::RearTriangle`] and read
//! by hand ([`Spec::read`]), which keeps the web build's startup module small.

use crate::geometry::{add, cross, dot, norm, scale, sub, unit};
use crate::{CoreError, CoreResult};
use serde_json::{json, Value};

/// The common bolt spacings, mm.
pub const SPACINGS_MM: [f64; 2] = [18., 40.];
/// Material kept beyond each hole along the plate when the length is derived, mm.
pub const MARGIN_MM: f64 = 6.;
/// Least web between a hole and the plate edge, mm.
pub const MIN_WEB_MM: f64 = 2.;
/// Larger offsets between the two stay attachment points flag the plate as asymmetric, mm.
pub const ASYMMETRY_MM: f64 = 0.5;
/// Shown in the editor and the resolved report: the plate is study geometry.
pub const GENERIC_NOTE: &str =
    "Generic kickstand plate: hole pair at a common spacing, not certified for any kickstand standard";
/// The spec the editor adds: 18 mm spacing, the front edge 8 mm along the
/// stays, just behind the bottom-bracket shell.
pub const DEFAULT_JSON: &str =
    r#"{"front_edge_mm":8.0,"hole_spacing_mm":18.0,"hole_diameter_mm":5.5,"thickness_mm":4.0}"#;

/// The declared plate.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// Arc length along each chain stay from its start to the plate's front edge, mm.
    pub front_edge_mm: f64,
    pub hole_spacing_mm: f64,
    pub hole_diameter_mm: f64,
    pub thickness_mm: f64,
    /// Plate length along the stays; absent: [`Spec::derived_length`].
    pub length_mm: Option<f64>,
}

const KEYS: [&str; 5] = [
    "front_edge_mm",
    "hole_spacing_mm",
    "hole_diameter_mm",
    "thickness_mm",
    "length_mm",
];

fn invalid<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::validation(message))
}

impl Spec {
    /// Read and check a declared plate: numbers only, unknown keys refused.
    pub fn read(value: &Value) -> CoreResult<Self> {
        let object = value
            .as_object()
            .filter(|o| o.keys().all(|k| KEYS.contains(&k.as_str())));
        let Some(object) = object else {
            return invalid("Invalid kickstand plate");
        };
        let number = |key: &str| -> CoreResult<Option<f64>> {
            match object.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(Some)
                    .ok_or_else(|| CoreError::validation("Invalid kickstand plate")),
            }
        };
        let required = |key: &str| {
            number(key)?.ok_or_else(|| CoreError::validation("Invalid kickstand plate"))
        };
        let spec = Self {
            front_edge_mm: required("front_edge_mm")?,
            hole_spacing_mm: required("hole_spacing_mm")?,
            hole_diameter_mm: required("hole_diameter_mm")?,
            thickness_mm: required("thickness_mm")?,
            length_mm: number("length_mm")?,
        };
        spec.validate()?;
        Ok(spec)
    }

    /// The shortest plate that keeps [`MIN_WEB_MM`] beyond both holes.
    pub fn min_length(&self) -> f64 {
        self.hole_spacing_mm + self.hole_diameter_mm + 2. * MIN_WEB_MM
    }

    /// The length used without a declared one: [`MARGIN_MM`] beyond both holes,
    /// in whole millimetres.
    pub fn derived_length(&self) -> f64 {
        (self.hole_spacing_mm + self.hole_diameter_mm + 2. * MARGIN_MM).ceil()
    }

    pub fn length(&self) -> f64 {
        self.length_mm.unwrap_or_else(|| self.derived_length())
    }

    fn validate(&self) -> CoreResult<()> {
        if !(0. ..=1000.).contains(&self.front_edge_mm) || self.front_edge_mm == 0. {
            return invalid("Kickstand plate station must lie along the chain stays");
        }
        if !(10. ..=80.).contains(&self.hole_spacing_mm)
            || !(3. ..=12.).contains(&self.hole_diameter_mm)
            || !(1. ..=12.).contains(&self.thickness_mm)
        {
            return invalid("Invalid kickstand plate dimensions");
        }
        if let Some(length) = self.length_mm {
            if !(length >= self.min_length() - 1e-9 && length <= 200.) {
                return invalid("Kickstand plate is too short for its hole pair");
            }
        }
        Ok(())
    }
}

fn geometry<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::geometry(message))
}

type P = [f64; 3];

/// A point and the unit tangent (towards the dropout) at `station` mm along
/// a resolved stay.
fn station(stay: &Value, station: f64) -> CoreResult<(P, P)> {
    let length = stay["length_mm"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved stay station"))?;
    let at = |s: f64| crate::rear_triangle::centerline_point(stay, (s / length).clamp(0., 1.));
    let step = 0.5_f64.min(length / 4.);
    let point = at(station)?;
    let tangent = unit(sub(at(station + step)?, at(station - step)?))?;
    Ok((point, tangent))
}

/// The resolved plate from the resolved chain stays and the bottom-bracket
/// centre: centre, axes, size, the two holes and the asymmetry flag.
pub fn resolve(spec: &Spec, stays: &Value, bb: P) -> CoreResult<Value> {
    let (left, drive) = (&stays["chain_left"], &stays["chain_drive"]);
    let length = spec.length();
    let shortest = [left, drive]
        .iter()
        .map(|s| s["length_mm"].as_f64().unwrap_or(0.))
        .fold(f64::INFINITY, f64::min);
    let middle = spec.front_edge_mm + length / 2.;
    if spec.front_edge_mm + length >= shortest {
        return geometry("Kickstand plate must lie along the chain stays");
    }
    let (l, tl) = station(left, middle)?;
    let (d, td) = station(drive, middle)?;
    let across = sub(l, d);
    let width = norm(across);
    if across[1] <= 0. || width / 2. < spec.hole_diameter_mm / 2. + MIN_WEB_MM {
        return geometry("Chain stays are too close at the kickstand plate station");
    }
    let y_axis = scale(across, 1. / width);
    // Forward: against the stays' mean direction, square to the y axis.
    let mean = add(tl, td);
    let x_axis = unit(sub(scale(y_axis, dot(mean, y_axis)), mean))?;
    let normal = cross(x_axis, y_axis);
    let center = scale(add(l, d), 0.5);
    let holes: Vec<Value> = [1., -1.]
        .iter()
        .map(|sign| {
            let x = sign * spec.hole_spacing_mm / 2.;
            json!({"x_mm":x,"y_mm":0.,"diameter_mm":spec.hole_diameter_mm,
                "center_mm":add(center, scale(x_axis, x))})
        })
        .collect();
    let offset = sub(l, d);
    let asymmetric = offset[0].abs() > ASYMMETRY_MM || offset[2].abs() > ASYMMETRY_MM;
    Ok(json!({
        "front_edge_mm":spec.front_edge_mm,"station_mm":middle,"center_mm":center,"x_axis":x_axis,"y_axis":y_axis,"normal":normal,
        "length_mm":length,"width_mm":width,"thickness_mm":spec.thickness_mm,
        "hole_spacing_mm":spec.hole_spacing_mm,"hole_diameter_mm":spec.hole_diameter_mm,"holes":holes,
        "attachments_mm":{"left":l,"drive":d},
        "bb_to_center_xz_mm":(center[0]-bb[0]).hypot(center[2]-bb[2]),
        "asymmetric":asymmetric,"note":GENERIC_NOTE,
    }))
}

/// The plate's eight corners: mid-plane ± half the thickness.
pub fn corners(plate: &Value) -> Option<[P; 8]> {
    let v = |key: &str| -> Option<P> {
        let a = plate[key].as_array()?;
        Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
    };
    let (c, x, y, n) = (v("center_mm")?, v("x_axis")?, v("y_axis")?, v("normal")?);
    let half = [
        plate["length_mm"].as_f64()? / 2.,
        plate["width_mm"].as_f64()? / 2.,
        plate["thickness_mm"].as_f64()? / 2.,
    ];
    let mut out = [[0.; 3]; 8];
    for (i, corner) in out.iter_mut().enumerate() {
        let s = |bit: usize| if i >> bit & 1 == 0 { -1. } else { 1. };
        *corner = add(
            add(add(c, scale(x, s(0) * half[0])), scale(y, s(1) * half[1])),
            scale(n, s(2) * half[2]),
        );
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_reads_defaults_and_refuses_bad_input() {
        let spec = Spec::read(&serde_json::from_str(DEFAULT_JSON).unwrap()).unwrap();
        assert_eq!(spec.hole_spacing_mm, 18.);
        assert_eq!(spec.length(), (18. + 5.5 + 12_f64).ceil());
        let forty = Spec {
            hole_spacing_mm: 40.,
            ..spec.clone()
        };
        assert_eq!(forty.length(), 58.);
        for bad in [
            json!({"front_edge_mm":70,"hole_spacing_mm":18,"hole_diameter_mm":5.5,"thickness_mm":4,"colour":1}),
            json!({"front_edge_mm":70,"hole_spacing_mm":18,"hole_diameter_mm":5.5}),
            json!({"front_edge_mm":"70","hole_spacing_mm":18,"hole_diameter_mm":5.5,"thickness_mm":4}),
            json!({"front_edge_mm":70,"hole_spacing_mm":90,"hole_diameter_mm":5.5,"thickness_mm":4}),
            json!({"front_edge_mm":70,"hole_spacing_mm":40,"hole_diameter_mm":5.5,"thickness_mm":4,"length_mm":30}),
            json!([]),
        ] {
            assert!(Spec::read(&bad).is_err(), "{bad}");
        }
    }

    fn resources() -> crate::Resources {
        crate::Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }

    /// The mounted mixte study (rear disc brake, double chainring) with a plate.
    fn mixte(plate: Value) -> Value {
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-mounted-assembly-study.json"
        ))
        .unwrap();
        doc["frame"]["geometry"]["rear_triangle"]["kickstand_plate"] = plate;
        doc
    }

    fn plate_json(spacing: f64) -> Value {
        let mut plate: Value = serde_json::from_str(DEFAULT_JSON).unwrap();
        plate["hole_spacing_mm"] = json!(spacing);
        plate
    }

    fn solved(doc: &Value) -> Value {
        let doc = crate::assembly::normalize(doc).unwrap();
        crate::assembly::solve(&doc, &resources()).unwrap()
    }

    fn statuses(plate: &Value) -> Vec<(String, String)> {
        plate["clearance"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["target_id"].as_str().unwrap().to_string(),
                    r["status"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn both_spacings_resolve_between_the_stays_and_the_3d_plate_cuts_the_holes() {
        for spacing in SPACINGS_MM {
            let solved = solved(&mixte(plate_json(spacing)));
            let rear = &solved["geometry"]["rear_triangle"];
            let plate = &rear["kickstand_plate"];
            assert_eq!(plate["hole_spacing_mm"], spacing);
            assert_eq!(plate["asymmetric"], false);
            assert_eq!(
                plate["length_mm"].as_f64().unwrap(),
                (spacing + 5.5 + 12_f64).ceil()
            );
            // Centred between the two stay attachment points, square to them.
            let v = |value: &Value| -> P { std::array::from_fn(|i| value[i].as_f64().unwrap()) };
            let (l, d) = (
                v(&plate["attachments_mm"]["left"]),
                v(&plate["attachments_mm"]["drive"]),
            );
            let center = v(&plate["center_mm"]);
            assert!(norm(sub(scale(add(l, d), 0.5), center)) < 1e-9);
            assert!((norm(sub(l, d)) - plate["width_mm"].as_f64().unwrap()).abs() < 1e-9);
            assert!(v(&plate["x_axis"])[0] > 0.9 && v(&plate["normal"])[2] > 0.9);
            let holes = plate["holes"].as_array().unwrap();
            let [a, b] = [v(&holes[0]["center_mm"]), v(&holes[1]["center_mm"])];
            assert!((norm(sub(a, b)) - spacing).abs() < 1e-9);
            // The 3D body: the tessellated plate keeps a rim of vertices on each
            // hole circle and none inside it, and spans the declared size.
            let body = crate::cad::rear::kickstand_plate(plate).unwrap();
            assert_eq!(body.name, "rear_kickstand_plate");
            let mesh = bikecraft_cad::mesh::tessellate_body(&body).unwrap();
            let (x, y, n) = (
                v(&plate["x_axis"]),
                v(&plate["y_axis"]),
                v(&plate["normal"]),
            );
            let local: Vec<P> = mesh
                .vertices
                .iter()
                .map(|p| {
                    let q = sub([0, 1, 2].map(|i| f64::from(p[i])), center);
                    [dot(q, x), dot(q, y), dot(q, n)]
                })
                .collect();
            for (axis, size) in [("length_mm", 0), ("width_mm", 1), ("thickness_mm", 2)] {
                let half = plate[axis].as_f64().unwrap() / 2.;
                let hi = local
                    .iter()
                    .map(|p| p[size])
                    .fold(f64::NEG_INFINITY, f64::max);
                let lo = local.iter().map(|p| p[size]).fold(f64::INFINITY, f64::min);
                assert!(
                    (hi - half).abs() < 0.05 && (lo + half).abs() < 0.05,
                    "{axis}"
                );
            }
            for hole in holes {
                let hx = hole["x_mm"].as_f64().unwrap();
                let r = hole["diameter_mm"].as_f64().unwrap() / 2.;
                let distance = |p: &P| (p[0] - hx).hypot(p[1]);
                assert!(
                    local
                        .iter()
                        .filter(|p| (distance(p) - r).abs() < 0.05)
                        .count()
                        >= 8
                );
                assert!(local.iter().all(|p| distance(p) > r - 0.05));
            }
        }
    }

    #[test]
    fn fitted_tyre_chainring_and_rotor_are_checked_and_missing_ones_unevaluated() {
        // The mixte's 420 mm stays leave the 700 × 48 tyre about 50 mm behind
        // the bottom bracket: the short 18 mm plate close to the shell clears it.
        let mounted = solved(&mixte(plate_json(18.)));
        let rows = statuses(&mounted["geometry"]["rear_triangle"]["kickstand_plate"]);
        assert!(
            rows.iter().any(|(id, s)| id == "rear_tire" && s == "clear"),
            "{rows:?}"
        );
        assert!(
            rows.iter()
                .any(|(id, s)| id.starts_with("chainring_") && s == "clear"),
            "{rows:?}"
        );
        assert!(
            rows.iter()
                .any(|(id, s)| id == "rear_rotor" && s == "clear"),
            "{rows:?}"
        );
        // The 40 mm pair's longer plate reaches it.
        let back = solved(&mixte(plate_json(40.)));
        let rows = statuses(&back["geometry"]["rear_triangle"]["kickstand_plate"]);
        assert!(
            rows.iter()
                .any(|(id, s)| id == "rear_tire" && s == "overlap"),
            "{rows:?}"
        );
        // The frame alone has no wheel, drivetrain or brake: every row unevaluated.
        let frame = crate::documents::load_document(&mixte(plate_json(40.))["frame"]).unwrap();
        let spec = crate::models::frame_spec(&frame["geometry"]).unwrap();
        let geometry = crate::geometry::solve(&spec, &resources()).unwrap();
        let rows = statuses(&geometry["rear_triangle"]["kickstand_plate"]);
        assert_eq!(
            rows,
            [
                ("rear_tire", "unevaluated"),
                ("chainrings", "unevaluated"),
                ("rear_rotor", "unevaluated")
            ]
            .map(|(a, b)| (a.to_string(), b.to_string()))
        );
    }

    #[test]
    fn each_target_passes_or_fails_on_its_own() {
        let solved = solved(&mixte(plate_json(18.)));
        let plate = solved["geometry"]["rear_triangle"]["kickstand_plate"].clone();
        let center: P = std::array::from_fn(|i| plate["center_mm"][i].as_f64().unwrap());
        // Solids around the plate centre: a tyre whose tread reaches it, a
        // chainring annulus through it and a rotor annulus through it, each
        // against a far copy of the others.
        let tire = |dx: f64| {
            json!({"center_mm":[center[0]-dx,0.,center[2]],
            "profiles":{"tire":[[-20.,200.],[-20.,260.],[20.,260.],[20.,200.]]}})
        };
        let ring = |dy: f64| {
            json!({"id":"chainring_0","kind":"annulus","center_mm":[center[0],center[1]+dy,center[2]],
            "axis":[0.,1.,0.],"inner_radius_mm":0.,"outer_radius_mm":30.,"thickness_mm":3.})
        };
        let rotor = |dy: f64| {
            json!({"primitives":[{"id":"rear_rotor","kind":"annulus","center_mm":[center[0],center[1]+dy,center[2]],
            "axis":[0.,1.,0.],"inner_radius_mm":0.,"outer_radius_mm":30.,"thickness_mm":2.}]})
        };
        let check = |t: f64, r: f64, b: f64| {
            let drive = json!({"primitives":[ring(r)]});
            let report = crate::rear_clearance::kickstand(
                &plate,
                Some(&tire(t)),
                Some(&drive),
                Some(&rotor(b)),
            );
            statuses(&json!({"clearance":report}))
                .into_iter()
                .map(|(_, s)| s)
                .collect::<Vec<_>>()
        };
        let (near, far) = (230., 600.);
        assert_eq!(check(far, 500., 500.), ["clear", "clear", "clear"]);
        assert_eq!(check(near, 500., 500.), ["overlap", "clear", "clear"]);
        assert_eq!(check(far, 0., 500.), ["clear", "overlap", "clear"]);
        assert_eq!(check(far, 500., 0.), ["clear", "clear", "overlap"]);
        // A declared outside diameter is checked too, not only the pitch circle.
        let mut envelope = ring(0.);
        envelope["id"] = json!("chainring_0_outer");
        envelope["kind"] = json!("axial_cylinder");
        envelope["radius_mm"] = json!(30.);
        let drive = json!({"primitives":[ring(500.)],"sprocket_outer_envelopes":[envelope]});
        let report = crate::rear_clearance::kickstand(&plate, None, Some(&drive), None);
        let rows = statuses(&json!({ "clearance": report }));
        assert!(
            rows.iter()
                .any(|(id, s)| id == "chainring_0_outer" && s == "overlap"),
            "{rows:?}"
        );
    }

    #[test]
    fn asymmetric_stays_are_flagged() {
        let mut doc = mixte(plate_json(18.));
        let stays = &mut doc["frame"]["geometry"]["rear_triangle"]["stays"];
        stays["chain_drive"]["start_offset_mm"] = json!([-15., -26., 6.]);
        doc["frame"]["geometry"]["rear_triangle"]["chain_stays_per_side"] = json!(true);
        let solved = solved(&doc);
        let rear = &solved["geometry"]["rear_triangle"];
        assert_eq!(rear["kickstand_plate"]["asymmetric"], true);
        assert!(rear["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("kickstand plate station")));
    }

    #[test]
    fn a_plate_beyond_the_stays_is_refused() {
        let mut plate = plate_json(18.);
        plate["front_edge_mm"] = json!(400.);
        let doc = crate::assembly::normalize(&mixte(plate)).unwrap();
        let error = crate::assembly::solve(&doc, &resources()).unwrap_err();
        assert!(
            error
                .message
                .contains("kickstand_plate: Kickstand plate must lie along the chain stays"),
            "{}",
            error.message
        );
    }

    #[test]
    fn an_assembly_without_a_rear_triangle_gains_no_rear_triangle_key() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/albarda-custom-assembly.json"
        ))
        .unwrap();
        assert!(doc["frame"]["geometry"].get("rear_triangle").is_none());
        let geometry = &solved(&doc)["geometry"];
        assert!(geometry.get("rear_triangle").is_none());
    }
}
