//! #234: the nominal fillet or bead of a mitered joint, sized by the joint
//! method's `fillet_radius_mm`, and its filler mass. Geometry only: the CAD,
//! drawing, mass and BOM registration follow the shared body adapter (#231).
//!
//! The fillet is the region a ball of the fillet radius cannot reach while
//! it rolls along both tubes. Its centre runs where the two tubes, each grown
//! by the radius, meet. The volume is integrated along lines parallel to the
//! source tube, from the mating surface to where the ball first reaches; a
//! sweep of sections overlaps where the ball turns around an acute long point.
use serde_json::{json, Value};

use crate::{
    geometry::{add, dot, norm, scale, solve, sub, unit},
    interfaces::vector,
    joining::{Effective, Method},
    models::FrameSpec,
    Resources,
};

type Point = [f64; 3];

/// Filler alloy densities, g/cm³: typical values of the alloy classes on
/// supplier data sheets (the joint's filler table is in `joining.rs`).
pub const DENSITIES: &[(&str, f64, &str)] = &[
    ("er70s_2", 7.85, "Carbon steel wire, AWS A5.18 ER70S-2"),
    ("er4043", 2.68, "Aluminium–silicon wire AA 4043"),
    ("er5356", 2.64, "Aluminium–magnesium wire AA 5356"),
    ("erti_2", 4.51, "Commercially pure titanium, grade 2"),
    ("brass", 8.44, "Low-fuming bronze, UNS C68100 (RBCuZn-C)"),
    (
        "nickel_silver",
        8.69,
        "Nickel silver, UNS C77300 (RBCuZn-D)",
    ),
    ("silver_56", 9.40, "56 % silver brazing alloy, BAg-7"),
];

/// The modeled volume against the rolling-ball fillet it models (see `tests`).
pub const VOLUME_TOLERANCE: &str = "Within 3 % of the rolling-ball fillet of the nominal radius on round tubes (checked at 45–120° between the tubes); a real bead or fillet varies more.";

/// A finite, possibly conical, mating envelope of the miter study.
struct Envelope {
    start: Point,
    axis: Point,
    length: f64,
    diameters: [f64; 2],
}

impl Envelope {
    fn read(value: &Value) -> Option<Self> {
        let start = vector(&value["start_mm"]).ok()?;
        let along = sub(vector(&value["end_mm"]).ok()?, start);
        let diameters = [0, 1].map(|i| value["outside_diameters_mm"][i].as_f64().unwrap_or(0.));
        Some(Self {
            start,
            axis: unit(along).ok()?,
            length: norm(along),
            diameters,
        })
    }

    /// Outward normal at `p`, signed distance of `p` from the surface, radius.
    fn at(&self, p: Point) -> Option<(Point, f64, f64)> {
        let station = dot(sub(p, self.start), self.axis);
        let radial = sub(sub(p, self.start), scale(self.axis, station));
        let [d0, d1] = self.diameters;
        let radius = (d0 + (d1 - d0) * station / self.length) / 2.;
        Some((unit(radial).ok()?, norm(radial) - radius, radius))
    }
}

/// The nearest envelope at `p`: normal, signed distance, radius and axis.
fn nearest(envelopes: &[Envelope], p: Point) -> Option<(Point, f64, f64, Point)> {
    envelopes
        .iter()
        .filter_map(|e| e.at(p).map(|(n, d, r)| (n, d, r, e.axis)))
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// One source generator: its corner on the miter curve, outward normal and
/// radius, and the ball centre on it.
struct Generator {
    corner: Point,
    normal: Point,
    radius: f64,
    station: f64,
    centre: Option<Point>,
}

/// The nominal fillet of a complete miter `study` at radius `r` (mm), or
/// `None` when the radius is zero or the study has no complete outer cut.
pub fn bead(study: &Value, r: f64) -> Option<Value> {
    modelled(study, r, true)
}

/// [`bead`], with its volume integral (most of the cost) only when `volume`
/// is set; without it the volume is 0 and only the geometry is useful.
fn modelled(study: &Value, r: f64, volume: bool) -> Option<Value> {
    // Oval sources (no sample step) have no radial normal: not modeled.
    if r <= 0. || study["status"] == "incomplete" || study["sample_step_deg"].is_null() {
        return None;
    }
    let origin = vector(&study["source"]["origin_mm"]).ok()?;
    let axis = vector(&study["source"]["inward_axis"]).ok()?;
    let envelopes: Vec<Envelope> = ["target", "additional_target"]
        .iter()
        .filter(|key| study[**key].is_object())
        .map(|key| Envelope::read(&study[*key]))
        .collect::<Option<_>>()?;
    let target = |p: Point| nearest(&envelopes, p);
    let on =
        |g: &Generator, s: f64, rho: f64| add(add(origin, scale(axis, s)), scale(g.normal, rho));
    // The first station from the tube side where `inside` holds, along the
    // generator at radius `rho`, or `None` within 40 radii of the corner.
    let first = |g: &Generator, rho: f64, inside: &dyn Fn(Point) -> bool| {
        let step = r / 8.;
        let mut hi = g.station + 40. * r;
        if inside(on(g, hi, rho)) {
            return None;
        }
        while !inside(on(g, hi - step, rho)) {
            hi -= step;
            if hi < g.station - 40. * r {
                return None;
            }
        }
        let mut lo = hi - step;
        for _ in 0..50 {
            let mid = (lo + hi) / 2.;
            if inside(on(g, mid, rho)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(hi)
    };
    let mut generators: Vec<Generator> = study["samples"]
        .as_array()?
        .iter()
        .map(|sample| {
            let corner = vector(&sample["outer"]["point_mm"]).ok()?;
            let relative = sub(corner, origin);
            let station = dot(relative, axis);
            let radial = sub(relative, scale(axis, station));
            Some(Generator {
                corner,
                normal: unit(radial).ok()?,
                radius: norm(radial),
                station,
                centre: None,
            })
        })
        .collect::<Option<_>>()?;
    // The ball centre: on the tube grown by `r`, where the mating tube grown
    // by `r` begins, seen from the tube side.
    for g in &mut generators {
        let grown = g.radius + r;
        let s = first(g, grown, &|p| target(p).is_none_or(|t| t.1 < r));
        g.centre = s.map(|s| on(g, s, grown));
    }
    let centres: Vec<Point> = generators.iter().filter_map(|g| g.centre).collect();
    if centres.len() < 8 {
        return None;
    }
    // Distance from `p` to the region a ball centre can reach (both tubes at
    // least `r` away): its edge, the ball-centre curve, or the grown surface
    // of one tube where it lies outside the other grown tube.
    let reach = |g: &Generator, p: Point| {
        let coarse = (0..centres.len())
            .step_by(8)
            .min_by(|a, b| norm(sub(centres[*a], p)).total_cmp(&norm(sub(centres[*b], p))))?;
        let mut best = (coarse + centres.len() - 8..coarse + centres.len() + 9)
            .map(|j| norm(sub(centres[j % centres.len()], p)))
            .fold(f64::INFINITY, f64::min);
        let relative = sub(p, origin);
        let station = dot(relative, axis);
        let rho = norm(sub(relative, scale(axis, station)));
        if target(on(g, station, g.radius + r)).is_some_and(|t| t.1 >= r - 1e-9) {
            best = best.min((rho - g.radius - r).abs());
        }
        let (normal, distance, ..) = target(p)?;
        let q = add(p, scale(normal, r - distance));
        let q_relative = sub(q, origin);
        let q_rho = norm(sub(q_relative, scale(axis, dot(q_relative, axis))));
        if q_rho >= g.radius + r - 1e-9 && target(q).is_some_and(|t| t.1 >= r - 1e-9) {
            best = best.min((r - distance).abs());
        }
        Some(best)
    };
    // Volume in the source tube's cylindrical coordinates: on each line along
    // the tube at radius `rho`, the fillet runs from the mating surface to
    // where the ball first reaches. No fillet point is more than 2r from the
    // tube.
    const RINGS: usize = 32;
    let every = (generators.len() / 240).max(1);
    let wrap = std::f64::consts::TAU / generators.len() as f64 * every as f64;
    let integrate = volume;
    let mut volume = 0.;
    for g in generators.iter().step_by(every).filter(|_| integrate) {
        for k in 0..RINGS {
            // Rings close together at the tube, where the fillet height falls
            // off as a square root: rho = radius + 2r u², d rho = 4r u du.
            let u = (k as f64 + 0.5) / RINGS as f64;
            let rho = g.radius + 2. * r * u * u;
            let Some(surface) = first(g, rho, &|p| target(p).is_none_or(|t| t.1 < 0.)) else {
                continue;
            };
            let fillet = |s: f64| reach(g, on(g, s, rho)).is_some_and(|d| d > r);
            if !fillet(surface + 1e-6) {
                continue;
            }
            let (mut lo, mut hi) = (surface, surface + r / 16.);
            while fillet(hi) {
                lo = hi;
                hi += r / 16.;
                if hi > surface + 40. * r {
                    break;
                }
            }
            for _ in 0..30 {
                let mid = (lo + hi) / 2.;
                if fillet(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            volume += (lo - surface) * rho * (4. * r * u / RINGS as f64) * wrap;
        }
    }
    let profiles = profiles(&generators, r, &target);
    let curve: f64 = (0..generators.len())
        .map(|i| {
            norm(sub(
                generators[(i + 1) % generators.len()].corner,
                generators[i].corner,
            ))
        })
        .sum();
    let shown: Vec<Value> = generators
        .iter()
        .step_by(8)
        .filter_map(|g| {
            let c = g.centre?;
            let (n2, ..) = target(c)?;
            Some(json!({"corner_mm":g.corner, "center_mm":c, "source_contact_mm":sub(c, scale(g.normal, r)),
                "target_contact_mm":sub(c, scale(n2, r)), "opening_deg":180. - dot(g.normal, n2).clamp(-1., 1.).acos().to_degrees()}))
        })
        .collect();
    Some(json!({
        "joint": study["joint"], "radius_mm": r, "volume_mm3": volume, "curve_length_mm": curve,
        "sections": shown, "volume_tolerance": VOLUME_TOLERANCE, "profiles": profiles,
    }))
}

/// Where the source tube runs along the profile, as fractions of the way from
/// the corner to the ball's contact; close together at the sharp corner.
const ALONG: [f64; 5] = [0., 0.03, 0.12, 0.35, 0.7];
/// Points on the ball between its two contacts, both included.
const ARC: usize = 7;

/// The CAD sections of the fillet (#234), about every 3° round the joint: a
/// closed outline from the corner along the tube to the ball's contact, round
/// the ball to its contact on the mating tube, and back to the corner on that
/// tube's surface. `None` when the ball does not reach round the whole joint.
fn profiles(
    generators: &[Generator],
    r: f64,
    target: &dyn Fn(Point) -> Option<(Point, f64, f64, Point)>,
) -> Option<Vec<Vec<Point>>> {
    let every = (generators.len() / 120).max(1);
    generators
        .iter()
        .step_by(every)
        .map(|g| {
            let c = g.centre?;
            let (n2, ..) = target(c)?;
            let (from, to) = (scale(g.normal, -1.), scale(n2, -1.));
            let (source, mating) = (add(c, scale(from, r)), add(c, scale(to, r)));
            let mut outline: Vec<Point> = ALONG
                .iter()
                .map(|f| add(g.corner, scale(sub(source, g.corner), *f)))
                .collect();
            let angle = dot(from, to).clamp(-1., 1.).acos();
            for k in 0..ARC {
                let t = k as f64 / (ARC - 1) as f64;
                let (a, b) = if angle < 1e-6 {
                    (1. - t, t)
                } else {
                    let sin = angle.sin();
                    (((1. - t) * angle).sin() / sin, (t * angle).sin() / sin)
                };
                outline.push(add(c, scale(add(scale(from, a), scale(to, b)), r)));
            }
            for f in ALONG[1..].iter().rev() {
                let q = add(g.corner, scale(sub(mating, g.corner), *f));
                let (n, distance, ..) = target(q)?;
                outline.push(sub(q, scale(n, distance)));
            }
            Some(outline)
        })
        .collect()
}

/// The fillet and filler of every joint whose method has a nominal radius
/// (`fillet_radius_mm` > 0): TIG beads and brazed fillets. Joints without a
/// complete straight miter are listed with `status` `unsupported`.
pub fn beads(spec: &FrameSpec, resources: &Resources, rows: &[Effective]) -> Vec<Value> {
    fillets(spec, resources, rows, true)
}

/// The modelled fillets' geometry (`profiles`) for drawing, without their
/// volume and filler: a fraction of [`beads`]' cost.
pub fn outlines(spec: &FrameSpec, resources: &Resources, rows: &[Effective]) -> Vec<Value> {
    fillets(spec, resources, rows, false)
}

fn fillets(
    spec: &FrameSpec,
    resources: &Resources,
    rows: &[Effective],
    volume: bool,
) -> Vec<Value> {
    let Ok(frame) = solve(spec, resources) else {
        return Vec::new();
    };
    rows.iter()
        .filter(|row| matches!(row.method, Some(Method::Tig | Method::FilletBrazed)))
        .filter_map(|row| {
            let r = row.number("fillet_radius_mm").filter(|r| *r > 0.)?;
            let alloy = row
                .parameters
                .get("filler_alloy")
                .and_then(|p| p["value"].as_str())
                .map(str::to_owned);
            // The miter study names the down tube's BB joint `down_bb`.
            let joint = if row.id == "down_bb_seat" {
                "down_bb"
            } else {
                &row.id
            };
            let study = crate::miters::study_resolved(
                spec,
                &frame,
                joint,
                None,
                false,
                Default::default(),
                false,
            );
            let Some(mut fillet) = study.ok().and_then(|s| modelled(&s, r, volume)) else {
                let mut row_val = json!({"joint":row.id, "radius_mm":r, "status":"unsupported"});
                if volume && alloy.is_none() {
                    row_val["filler"] = Value::Null;
                    row_val["filler_unavailable_reason"] = json!("filler_alloy_suppressed");
                }
                return Some(row_val);
            };
            fillet["joint"] = json!(row.id);
            fillet["status"] = json!("modeled");
            if !volume {
                return Some(fillet);
            }
            let Some(alloy) = alloy else {
                fillet["filler"] = Value::Null;
                fillet["filler_unavailable_reason"] = json!("filler_alloy_suppressed");
                return Some(fillet);
            };
            let (_, density, basis) = DENSITIES.iter().find(|d| d.0 == alloy)?;
            let volume = fillet["volume_mm3"].as_f64()?;
            fillet["filler"] = json!({"alloy":alloy, "density_g_cm3":density, "density_basis":basis,
                "mass_g":volume * density / 1000.});
            Some(fillet)
        })
        .collect()
}

/// The workshop's filler rows (#234): each joint's fillet without its
/// geometry, and the total filler mass of the modelled fillets. The filler
/// lies outside both tubes, so it adds to their material.
pub fn fillers(spec: &FrameSpec, resources: &Resources) -> Value {
    let rows = crate::joining::resolve(spec, resources);
    let mut joints = beads(spec, resources, &rows);
    for row in &mut joints {
        if let Some(object) = row.as_object_mut() {
            object.remove("profiles");
            object.remove("sections");
        }
    }
    let mass: f64 = joints
        .iter()
        .filter_map(|j| j["filler"]["mass_g"].as_f64())
        .sum();
    let missing = joints
        .iter()
        .filter(|j| j.get("filler_unavailable_reason").is_some())
        .count();
    let mut out = json!({"joints": joints, "mass_g": mass, "volume_tolerance": VOLUME_TOLERANCE});
    if missing > 0 {
        out["missing_count"] = json!(missing);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// The study of a tube of radius `rs` whose axis, through the origin at
    /// `angle` degrees to z, meets a cylinder of radius `rt` along z.
    fn crossing(rs: f64, rt: f64, angle: f64) -> Value {
        let (sin, cos) = angle.to_radians().sin_cos();
        let (a, u, v) = ([sin, 0., cos], [cos, 0., -sin], [0., 1., 0.]);
        let samples: Vec<Value> = (0..720)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 720.;
                let off = add(scale(u, rs * t.cos()), scale(v, rs * t.sin()));
                let qa = a[0] * a[0] + a[1] * a[1];
                let qb = 2. * (a[0] * off[0] + a[1] * off[1]);
                let qc = off[0] * off[0] + off[1] * off[1] - rt * rt;
                let s = (-qb + (qb * qb - 4. * qa * qc).sqrt()) / (2. * qa);
                json!({"outer": {"point_mm": add(scale(a, s), off)}})
            })
            .collect();
        json!({"joint":"t", "status":"lateral_contact", "sample_step_deg":0.5,
            "source":{"origin_mm":[0.,0.,0.], "inward_axis":a},
            "target":{"start_mm":[0.,0.,-500.], "end_mm":[0.,0.,500.], "outside_diameters_mm":[2.*rt, 2.*rt]},
            "samples":samples})
    }

    fn volume(rs: f64, rt: f64, angle: f64, r: f64) -> f64 {
        bead(&crossing(rs, rt, angle), r).unwrap()["volume_mm3"]
            .as_f64()
            .unwrap()
    }

    #[test]
    fn a_fillet_around_a_tube_on_a_plane_matches_pappus() {
        // A huge target is a plane: the fillet is a ring with a quarter-round
        // section, centroid (10 − 3π) / (3 (4 − π)) r from each surface.
        let (rs, r) = (15.9, 6.);
        let fillet = bead(&crossing(rs, 1e6, 90.), r).unwrap();
        let area = r * r * (1. - PI / 4.);
        let offset = r * (10. - 3. * PI) / (3. * (4. - PI));
        let expected = 2. * PI * (rs + offset) * area;
        let volume = fillet["volume_mm3"].as_f64().unwrap();
        assert!(
            (volume - expected).abs() / expected < 2e-3,
            "{volume} vs {expected}"
        );
        assert!((fillet["sections"][0]["opening_deg"].as_f64().unwrap() - 90.).abs() < 1e-3);
        assert!(bead(&crossing(rs, 1e6, 90.), 0.).is_none());
        // The CAD sections: 120 closed quarter-round outlines from the corner.
        let profiles = fillet["profiles"].as_array().unwrap();
        assert_eq!(profiles.len(), 120);
        for profile in profiles {
            let p: Vec<Point> = profile
                .as_array()
                .unwrap()
                .iter()
                .map(|q| vector(q).unwrap())
                .collect();
            assert_eq!(p.len(), 2 * ALONG.len() - 1 + ARC);
            let twice = (0..p.len())
                .map(|i| crate::geometry::cross(p[i], p[(i + 1) % p.len()]))
                .fold([0.; 3], add);
            // The polygon adds the segments its chords cut off the quarter arc.
            let chord = PI / 2. / (ARC - 1) as f64;
            let polygon = area + (ARC - 1) as f64 * r * r / 2. * (chord - chord.sin());
            let section = norm(twice) / 2.;
            assert!(
                (section - polygon).abs() / polygon < 0.01,
                "{section} vs {polygon}"
            );
        }
    }

    #[test]
    fn oblique_fillets_match_a_rolling_ball_reference() {
        // Rolling-ball Monte Carlo volumes (scripts/fillet_rolling_ball_reference.py,
        // 6 million points each, about 1 % standard error): source radius, target
        // radius, angle between the axes, fillet radius, volume mm³.
        let cases = [
            (14.3, 18., 73., 6., 364.0),
            (14.3, 18., 73., 2., 41.4),
            (11., 17., 73., 2., 36.0),
            (15.9, 17., 60., 8., 877.5),
            (14.3, 17., 45., 6., 745.7),
            (12.7, 17., 120., 6., 447.5),
            (14.3, 14.3, 90., 3., 69.3),
        ];
        for (rs, rt, angle, r, reference) in cases {
            let modeled = volume(rs, rt, angle, r);
            let error = (modeled - reference) / reference;
            assert!(
                error.abs() < 0.03,
                "{rs} on {rt} at {angle}°, r {r}: {modeled} vs {reference}"
            );
        }
    }

    #[test]
    fn joints_with_a_radius_get_a_fillet_and_filler_mass() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let spec = crate::models::frame_spec(&json!({"joining": {"default": {"method": "tig"},
            "joints": {"top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8},
                       "down_head": {"method": "tig", "fillet_radius_mm": 0}}}}))
        .unwrap();
        let rows = crate::joining::resolve(&spec, &resources);
        let fillets = beads(&spec, &resources, &rows);
        let find = |id: &str| fillets.iter().find(|f| f["joint"] == id);
        let head = find("top_head").unwrap();
        assert_eq!(head["status"], "modeled");
        assert_eq!(head["filler"]["alloy"], "brass");
        let volume = head["volume_mm3"].as_f64().unwrap();
        let mass = head["filler"]["mass_g"].as_f64().unwrap();
        assert!((mass - volume * 8.44 / 1000.).abs() < 1e-12);
        // The top tube on the head tube: an 8 mm fillet of about a cm³ (the
        // fillet thins out where the two tube surfaces turn tangent).
        assert!((500. ..3000.).contains(&volume), "{volume}");
        // Zero radius: no fillet. TIG default 2 mm bead elsewhere, ER70S-2 wire.
        assert!(find("down_head").is_none());
        let bead = find("down_bb_seat").unwrap();
        assert_eq!(bead["radius_mm"], 2.);
        if bead["status"] == "modeled" {
            assert_eq!(bead["filler"]["alloy"], "er70s_2");
            assert!(bead["volume_mm3"].as_f64().unwrap() < volume / 4.);
        }
        // The drawing and CAD outlines are the same sections, without the
        // volume and filler.
        let drawn = outlines(&spec, &resources, &rows);
        let outline = drawn.iter().find(|f| f["joint"] == "top_head").unwrap();
        assert_eq!(outline["profiles"], head["profiles"]);
        assert!(outline.get("filler").is_none());
        // The workshop's fillers: the same joints and their total mass,
        // without the CAD sections.
        let fillers = fillers(&spec, &resources);
        let total: f64 = fillets
            .iter()
            .filter_map(|f| f["filler"]["mass_g"].as_f64())
            .sum();
        assert!((fillers["mass_g"].as_f64().unwrap() - total).abs() < 1e-9);
        let rows = fillers["joints"].as_array().unwrap();
        assert_eq!(rows.len(), fillets.len());
        assert!(rows.iter().all(|r| r.get("profiles").is_none()));
    }
}
