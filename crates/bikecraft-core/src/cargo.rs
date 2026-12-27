//! Parametric frame bags and deck loads with bounded study clearances.
use crate::{
    accessories::Host,
    interfaces::{add, distance, scale, unit, vector, Vector},
    models::FrameSpec,
    rack::fender_distance,
    steering::{
        front_clearance::cylinder_distance, prism_clearance, signed_section_distance, status, Prism,
    },
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod pannier;
use pannier::Pannier;

type Point = [f64; 2];
const EPSILON: f64 = 1e-7;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Cargo {
    frame_bag: Option<FrameBag>,
    rack_load: Option<RackLoad>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pannier_left: Option<Pannier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pannier_right: Option<Pannier>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct FrameBag {
    width_mm: f64,
    gap_mm: f64,
    offset_x_mm: f64,
    offset_z_mm: f64,
    outline_mm: Option<Vec<Point>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    area_percent: Option<f64>,
}

impl Default for FrameBag {
    fn default() -> Self {
        Self {
            width_mm: 64.,
            gap_mm: 12.,
            offset_x_mm: 0.,
            offset_z_mm: 0.,
            outline_mm: None,
            area_percent: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct RackLoad {
    length_mm: f64,
    width_mm: f64,
    height_mm: f64,
    offset_mm: f64,
    lateral_mm: f64,
}

impl Default for RackLoad {
    fn default() -> Self {
        Self {
            length_mm: 240.,
            width_mm: 100.,
            height_mm: 120.,
            offset_mm: 0.,
            lateral_mm: 0.,
        }
    }
}

fn within(values: &[(f64, f64, f64)]) -> bool {
    values.iter().all(|&(v, lo, hi)| (lo..=hi).contains(&v))
}

impl Cargo {
    pub(crate) fn apply(previous: Option<&Self>, changes: &Value) -> CoreResult<Option<Self>> {
        if changes.is_null() {
            return Ok(None);
        }
        let mut values = json!(previous.cloned().unwrap_or_default());
        let changes = changes
            .as_object()
            .ok_or_else(|| CoreError::validation("Expected cargo changes or null."))?;
        for (name, change) in changes {
            if let (Some(old), Some(patch)) = (values[name].as_object_mut(), change.as_object()) {
                old.extend(patch.clone());
            } else {
                values[name] = change.clone();
            }
        }
        let cargo: Self =
            serde_json::from_value(values).map_err(|e| CoreError::validation(e.to_string()))?;
        cargo.validate()?;
        Ok((cargo.frame_bag.is_some() || cargo.requires_rack()).then_some(cargo))
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        if let Some(b) = &self.frame_bag {
            for (field, value, min, max) in [
                ("width_mm", b.width_mm, 20., 220.),
                ("gap_mm", b.gap_mm, 0., 60.),
                ("offset_x_mm", b.offset_x_mm, -300., 300.),
                ("offset_z_mm", b.offset_z_mm, -300., 300.),
                ("area_percent", b.area_percent.unwrap_or(100.), 1., 100.),
            ] {
                if !within(&[(value, min, max)]) {
                    let unit = if field == "area_percent" { "pct" } else { "mm" };
                    return Err(CoreError::validation("Invalid frame bag dimensions.")
                        .range(field, min, max, true)
                        .unit(unit));
                }
            }
            if let Some(outline) = &b.outline_mm {
                if b.area_percent.is_some() {
                    return Err(CoreError::validation(
                        "A custom frame bag outline cannot use an area percentage.",
                    ));
                }
                if !(3..=12).contains(&outline.len())
                    || outline
                        .iter()
                        .flatten()
                        .any(|x| !(-1200. ..=1200.).contains(x))
                    || !convex(outline)
                {
                    return Err(CoreError::validation(
                        "Frame bag outline must be a strictly convex polygon.",
                    ));
                }
            }
        }
        if let Some(r) = &self.rack_load {
            for (field, value, min, max) in [
                ("length_mm", r.length_mm, 40., 550.),
                ("width_mm", r.width_mm, 40., 380.),
                ("height_mm", r.height_mm, 25., 400.),
                ("offset_mm", r.offset_mm, -350., 350.),
                ("lateral_mm", r.lateral_mm, -180., 180.),
            ] {
                if !within(&[(value, min, max)]) {
                    return Err(CoreError::validation("Invalid rack load dimensions.")
                        .range(field, min, max, true));
                }
            }
        }
        for pannier in self.pannier_left.iter().chain(self.pannier_right.iter()) {
            pannier.validate()?;
        }
        Ok(())
    }

    pub(crate) fn requires_rack(&self) -> bool {
        self.rack_load.is_some() || self.pannier_left.is_some() || self.pannier_right.is_some()
    }

    pub(crate) fn resolve(
        &self,
        geometry: &Value,
        spec: &FrameSpec,
        resolved: &Value,
    ) -> CoreResult<Value> {
        let bag = self
            .frame_bag
            .as_ref()
            .map(|bag| resolve_bag(bag, geometry, spec, &resolved["accessories"]))
            .transpose()?;
        let load = self
            .rack_load
            .as_ref()
            .map(|load| {
                resolve_load(
                    load,
                    &resolved["rack"],
                    &resolved["wheels"]["rear"],
                    &resolved["fenders"],
                )
            })
            .transpose()?;
        let mut result = json!({"frame_bag":bag,"rack_load":load});
        for (side, pannier) in [("left", &self.pannier_left), ("right", &self.pannier_right)] {
            if let Some(pannier) = pannier {
                result[format!("pannier_{side}")] =
                    pannier.resolve(side, resolved, &result["rack_load"])?;
            }
        }
        let primitives: Vec<_> = ["frame_bag", "rack_load", "pannier_left", "pannier_right"]
            .into_iter()
            .flat_map(|key| result[key]["primitives"].as_array().into_iter().flatten())
            .collect();
        result["primitives"] = json!(primitives);
        Ok(result)
    }
}

fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}

fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}

fn n(v: &Value) -> CoreResult<f64> {
    v.as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved cargo dimension."))
}

fn side(p: Point, a: Point, b: Point) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn edges(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    outline
        .iter()
        .copied()
        .zip(outline.iter().copied().cycle().skip(1))
}

fn convex(outline: &[Point]) -> bool {
    let distinct = outline
        .iter()
        .enumerate()
        .all(|(i, p)| !outline[i + 1..].contains(p));
    distinct
        && [1., -1.].into_iter().any(|sign| {
            edges(outline).all(|(a, b)| {
                outline
                    .iter()
                    .copied()
                    .filter(|&p| p != a && p != b)
                    .all(|p| sign * side(p, a, b) > EPSILON)
            })
        })
}

fn clip(outline: &[Point], a: Point, b: Point, margin: f64) -> Vec<Point> {
    let limit = margin * (b[0] - a[0]).hypot(b[1] - a[1]);
    let mut result = Vec::new();
    for (p, q) in edges(outline) {
        let x = side(p, a, b) - limit;
        let y = side(q, a, b) - limit;
        if x >= -EPSILON {
            result.push(p);
        }
        if x * y < 0. && x.abs().min(y.abs()) > EPSILON {
            result.push([0, 1].map(|i| p[i] + (q[i] - p[i]) * x / (x - y)));
        }
    }
    result
}

fn compact(report: Value, basis: &str) -> Value {
    json!({"lower_mm":report["lower_mm"],"upper_mm":report["upper_mm"],"status":report["status"],"basis":basis})
}

fn cylinder(prism: &Prism, start: Vector, end: Vector, radius: f64) -> CoreResult<Value> {
    let axis = unit(sub(end, start))?;
    let length = distance(start, end);
    Ok(compact(
        prism_clearance(
            prism,
            |p| cylinder_distance(p, start, axis, length, radius),
            0.5,
        ),
        "finite_cylinder",
    ))
}

pub(crate) fn shape_distance(p: Vector, prism: &Prism) -> f64 {
    let delta = sub(p, prism.origin);
    let [x, z, y] = prism.axes.map(|axis| dot(delta, axis));
    let section = signed_section_distance([x, z], &prism.outline);
    let cap = (-y).max(y - prism.height);
    section.max(0.).hypot(cap.max(0.)) + section.max(cap).min(0.)
}

struct Station {
    position: f64,
    center: Vector,
    radius: f64,
}

fn bounded_tube(prism: &Prism, stations: &[Station], vertices: &[Vector]) -> Value {
    let centers: Vec<_> = stations
        .iter()
        .map(|s| shape_distance(s.center, prism))
        .collect();
    let upper = centers
        .iter()
        .copied()
        .chain(vertices.iter().map(|&p| shape_distance(p, prism)))
        .fold(f64::INFINITY, f64::min)
        + EPSILON;
    let lower = stations
        .windows(2)
        .zip(centers.windows(2))
        .map(|(s, d)| {
            let span = s[1].position - s[0].position;
            (d[0] - span)
                .max(d[1] - span)
                .max((d[0] + d[1] - span) / 2.)
                - s[0].radius.max(s[1].radius)
        })
        .fold(f64::INFINITY, f64::min);
    let lower = ((lower - EPSILON) * 1e8).floor() / 1e8;
    json!({"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),"basis":"section_envelope"})
}

fn section_radius(section: &Value) -> CoreResult<f64> {
    let w = n(&section["width_mm"])? / 2.;
    let h = n(&section["height_mm"])? / 2.;
    Ok(
        if matches!(section["kind"].as_str(), Some("round" | "oval")) {
            w.max(h)
        } else {
            w.hypot(h)
        },
    )
}

pub(crate) fn tube_clearance(
    prism: &Prism,
    role: &str,
    radius: f64,
    geometry: &Value,
    spec: &FrameSpec,
) -> CoreResult<Value> {
    let points = &geometry["points"];
    if let Some(sections) = geometry["tubing"][role]["sections"].as_array() {
        let mut stations = Vec::new();
        let mut vertices = Vec::new();
        for s in sections {
            let center = vector(&s["origin_mm"])?;
            let u = vector(&s["axis_u"])?;
            let v = vector(&s["axis_v"])?;
            stations.push(Station {
                position: n(&s["s_mm"])?,
                center,
                radius: section_radius(&s["section"])?,
            });
            for p in s["section"]["outer"].as_array().unwrap() {
                vertices.push(add(center, add(scale(u, n(&p[0])?), scale(v, n(&p[1])?))));
            }
        }
        return Ok(bounded_tube(prism, &stations, &vertices));
    }
    let (start, end) = match role {
        "seat_tube" => {
            if !geometry["seat_curve"]["radius"].is_null() {
                let host = Host::for_tube(role, geometry, spec, &Value::Null)?;
                let length = host.length();
                let count = (length / 8.).ceil() as u32;
                let stations = (0..=count)
                    .map(|i| {
                        let position = length * f64::from(i) / f64::from(count);
                        Ok(Station {
                            position,
                            center: host.sample(position)?.origin,
                            radius,
                        })
                    })
                    .collect::<CoreResult<Vec<_>>>()?;
                return Ok(bounded_tube(prism, &stations, &[]));
            }
            (&points["bb"], &points["seat_top"])
        }
        "head_tube" => (&points["head_bottom"], &points["head_top"]),
        _ => (
            &geometry["tubes"][role]["start"],
            &geometry["tubes"][role]["end"],
        ),
    };
    cylinder(prism, vector(start)?, vector(end)?, radius)
}

fn polygon_area(outline: &[Point]) -> f64 {
    edges(outline)
        .map(|(a, b)| side(b, outline[0], a))
        .sum::<f64>()
        .abs()
        / 2.
}

fn resolve_bag(
    bag: &FrameBag,
    geometry: &Value,
    spec: &FrameSpec,
    accessories: &Value,
) -> CoreResult<Value> {
    let points = &geometry["points"];
    let seat = geometry["tubes"]["top_tube"]
        .get("start")
        .or_else(|| points.get("top_seat_joint"))
        .unwrap_or(&points["seat_top"]);
    let reference = [
        vector(&points["bb"])?,
        vector(&points["down_head_joint"])?,
        vector(&points["top_head_joint"])?,
        vector(seat)?,
    ]
    .map(|[x, _, z]| [x, z]);
    let auto = bag.outline_mm.is_none();
    if auto && (!spec.has_top_tube() || !spec.has_down_tube()) {
        return Err(CoreError::geometry(
            "An open frame requires a custom frame bag outline.",
        ));
    }
    let hosts = [
        (
            "down_tube",
            geometry["tubes"]["down_tube"]["stock"]["od"]
                .as_f64()
                .unwrap_or(0.)
                / 2.,
        ),
        ("head_tube", spec.head_od.max(spec.head_diameters()[1]) / 2.),
        (
            "top_tube",
            geometry["tubes"]["top_tube"]["stock"]["od"]
                .as_f64()
                .unwrap_or(0.)
                / 2.,
        ),
        ("seat_tube", spec.seat_od / 2.),
    ];
    let mut outline = bag.outline_mm.clone().unwrap_or_else(|| reference.to_vec());
    if auto {
        for ((role, radius), (a, b)) in hosts.into_iter().zip(edges(&reference)) {
            let bound = if let Some(sections) = geometry["tubing"][role]["sections"].as_array() {
                sections
                    .iter()
                    .map(|s| section_radius(&s["section"]))
                    .collect::<CoreResult<Vec<_>>>()?
                    .into_iter()
                    .fold(0., f64::max)
            } else {
                radius
            };
            outline = clip(&outline, a, b, bound + bag.gap_mm);
        }
        if outline.len() < 3 || !convex(&outline) {
            return Err(CoreError::geometry(
                "The requested inset leaves no frame bag outline.",
            ));
        }
    }
    let available_side_area = auto.then(|| polygon_area(&outline));
    if let Some(percent) = bag.area_percent.filter(|percent| *percent < 100.) {
        let count = outline.len() as f64;
        let center_x = outline.iter().map(|point| point[0]).sum::<f64>() / count;
        let center_z = outline.iter().map(|point| point[1]).sum::<f64>() / count;
        let factor = (percent / 100.).sqrt();
        for [x, z] in &mut outline {
            *x = center_x + (*x - center_x) * factor;
            *z = center_z + (*z - center_z) * factor;
        }
        if !convex(&outline) {
            return Err(CoreError::geometry(
                "The requested inset leaves no frame bag outline.",
            ));
        }
    }
    let side_area = polygon_area(&outline);
    for p in &mut outline {
        p[0] += bag.offset_x_mm;
        p[1] += bag.offset_z_mm;
    }
    let inside = outline
        .iter()
        .all(|&p| edges(&reference).all(|(a, b)| side(p, a, b) >= -EPSILON));
    let prism = Prism {
        origin: [0., bag.width_mm / 2., 0.],
        axes: [[1., 0., 0.], [0., 0., 1.], [0., -1., 0.]],
        outline,
        height: bag.width_mm,
    };
    let mut clearance = serde_json::Map::new();
    for (role, radius) in hosts {
        if (role == "top_tube" && !spec.has_top_tube())
            || (role == "down_tube" && !spec.has_down_tube())
        {
            continue;
        }
        clearance.insert(
            role.into(),
            tube_clearance(&prism, role, radius, geometry, spec)?,
        );
    }
    for tube in geometry["extra_tubes"].as_array().into_iter().flatten() {
        clearance.insert(
            format!("extra_tube_{}", tube["id"].as_str().unwrap()),
            cylinder(
                &prism,
                vector(&tube["start"])?,
                vector(&tube["end"])?,
                n(&tube["diameter_mm"])? / 2.,
            )?,
        );
    }
    for body in accessories["primitives"].as_array().into_iter().flatten() {
        let id = body["id"].as_str().unwrap_or("");
        if body["kind"] == "cylinder" && id.ends_with("_bottle") {
            clearance.insert(
                id.into(),
                cylinder(
                    &prism,
                    vector(&body["start_mm"])?,
                    vector(&body["end_mm"])?,
                    n(&body["diameter_mm"])? / 2.,
                )?,
            );
        }
    }
    Ok(
        json!({"outline_basis":if auto{"generated"}else{"custom"},"placement":if inside{"inside_reference"}else{"extends_beyond_reference"},
        "side_area_mm2":side_area,"available_side_area_mm2":available_side_area,
        "generated_side_area_percent":available_side_area.map(|area| 100. * side_area / area),
        "clearance":clearance,"primitives":[{"id":"frame_bag","kind":"extruded_outline","origin_mm":prism.origin,
        "x_axis":prism.axes[0],"y_axis":prism.axes[1],"z_axis":prism.axes[2],"outline_mm":prism.outline,"height_mm":prism.height}]}),
    )
}

pub(crate) fn frame_bag_template(
    document: &Value,
    resources: &crate::Resources,
) -> CoreResult<Value> {
    use std::fmt::Write;
    let missing_bag = || CoreError::geometry("Add a frame bag before exporting its template.");
    if document.get("assembly_version").is_none() {
        crate::documents::load_document(document)?;
        return Err(missing_bag());
    }
    let solved = crate::assembly::solve(document, resources)?;
    let bag = &solved["cargo"]["frame_bag"];
    let prism = bag["primitives"]
        .as_array()
        .and_then(|bodies| bodies.first())
        .ok_or_else(missing_bag)?;
    let outline = profile(&prism["outline_mm"])?;
    let bag_width = n(&prism["height_mm"])?;
    // Include the BB datum in the bounds, and invert Z for SVG coordinates.
    let mut min = [0.0_f64; 2];
    let mut max = [0.0_f64; 2];
    let mut points = String::new();
    for [x, z] in outline {
        let y = -z;
        min[0] = min[0].min(x);
        min[1] = min[1].min(y);
        max[0] = max[0].max(x);
        max[1] = max[1].max(y);
        write!(points, "{x:.6},{y:.6} ").unwrap();
    }
    let x = min[0] - 12.;
    let y = min[1] - 12.;
    let width = (max[0] - min[0] + 24.).max(124.);
    let height = max[1] - min[1] + 44.;
    let [start, end] = [min[0], min[0] + 100.];
    let ruler_y = max[1] + 17.;
    let middle = start + 50.;
    let footer = ruler_y + 9.;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.6}mm" height="{height:.6}mm" viewBox="{x:.6} {y:.6} {width:.6} {height:.6}">
  <polygon id="frame-bag-outline" points="{}" fill="none" stroke="black" stroke-width="0.35"/>
  <path id="bb-datum" d="M -4 0 H 4 M 0 -4 V 4" fill="none" stroke="black" stroke-width="0.25"/>
  <path id="scale-check" d="M {start:.6} {ruler_y:.6} h 100 M {start:.6} {:.6} v 4 M {end:.6} {:.6} v 4" fill="none" stroke="black" stroke-width="0.25"/>
  <g font-family="sans-serif" font-size="3.5">
    <text x="5" y="-2">BB</text>
    <text x="{middle:.6}" y="{:.6}" text-anchor="middle">100 mm</text>
    <text x="{start:.6}" y="{footer:.6}">1:1 · Y = {bag_width:.3} mm</text>
  </g>
</svg>"#,
        points.trim_end(),
        ruler_y - 2.,
        ruler_y - 2.,
        ruler_y - 4.,
    );
    Ok(json!({
        "svg": svg,
        "width_mm": width,
        "height_mm": height,
        "bag_width_mm": bag_width,
        "outline_basis": bag["outline_basis"],
        "scope": "nominal_outline",
    }))
}

fn profile(value: &Value) -> CoreResult<Vec<Point>> {
    serde_json::from_value(value.clone())
        .map_err(|_| CoreError::geometry("Missing cargo clearance target profile."))
}

pub(crate) struct RackDeck {
    pub(crate) center: Vector,
    pub(crate) axes: [Vector; 3],
    pub(crate) dimensions: Vector,
}

impl RackDeck {
    pub(crate) fn parse(rack: &Value) -> CoreResult<Self> {
        if rack.is_null() {
            return Err(CoreError::geometry(
                "Rack cargo requires a configured rear rack.",
            ));
        }
        let deck = &rack["primitives"][0];
        Ok(Self {
            center: vector(&deck["center_mm"])?,
            axes: [
                vector(&deck["x_axis"])?,
                vector(&deck["y_axis"])?,
                vector(&deck["z_axis"])?,
            ],
            dimensions: vector(&deck["dimensions_mm"])?,
        })
    }
}

pub(crate) fn box_prism(
    id: &str,
    base: Vector,
    axes: [Vector; 3],
    dimensions: Vector,
) -> (Value, Prism) {
    let [x, y, z] = axes;
    let [a, b, h] = dimensions;
    let (a, b) = (a / 2., b / 2.);
    let prism = Prism {
        origin: base,
        axes,
        outline: vec![[-a, -b], [a, -b], [a, b], [-a, b]],
        height: h,
    };
    let body = json!({"id":id,"kind":"oriented_box","center_mm":add(base,scale(z,h/2.)),
        "x_axis":x,"y_axis":y,"z_axis":z,"dimensions_mm":dimensions});
    (body, prism)
}

fn resolve_load(
    load: &RackLoad,
    rack: &Value,
    wheel: &Value,
    fenders: &Value,
) -> CoreResult<Value> {
    let deck = RackDeck::parse(rack)?;
    let [x, y, z] = deck.axes;
    let [length, width, thickness] = deck.dimensions;
    let base = add(
        add(
            add(deck.center, scale(x, load.offset_mm)),
            scale(y, load.lateral_mm),
        ),
        scale(z, thickness / 2.),
    );
    let (body, prism) = box_prism(
        "rack_load",
        base,
        deck.axes,
        [load.length_mm, load.width_mm, load.height_mm],
    );
    let (a, b) = (load.length_mm / 2., load.width_mm / 2.);
    let coverage = |offset: f64, half_load: f64, deck_size: f64| {
        ((deck_size / 2.).min(offset + half_load) - (-deck_size / 2.).max(offset - half_load))
            .max(0.)
    };
    let fraction =
        coverage(load.offset_mm, a, length) * coverage(load.lateral_mm, b, width) / (4. * a * b);
    let support = if fraction >= 1. - EPSILON {
        "contained"
    } else if fraction > EPSILON {
        "overhang"
    } else {
        "no_contact"
    };
    Ok(json!({"deck_coverage_fraction":fraction,"support":support,
        "clearance":wheel_clearance(&prism,wheel,fenders)?,"primitives":[body]}))
}

fn wheel_clearance(prism: &Prism, wheel: &Value, fenders: &Value) -> CoreResult<Value> {
    let axle = vector(&wheel["center_mm"])?;
    let tire = profile(&wheel["profiles"]["tire"])?;
    let mut clearance = json!({"rear_tire":compact(prism_clearance(prism,|p|{
        let [x,y,z]=sub(p,axle);
        signed_section_distance([y,x.hypot(z)],&tire)
    },0.5),"revolved_tire")});
    let shell = &fenders["sides"]["rear"]["primitives"][0];
    if !shell.is_null() {
        let center = vector(&shell["center_mm"])?;
        let shape = profile(&shell["profile_mm"])?;
        let start = n(&shell["start_deg"])?.to_radians();
        let sweep = n(&shell["sweep_deg"])?.to_radians();
        clearance["rear_fender"] = compact(
            prism_clearance(
                prism,
                |p| fender_distance(p, center, &shape, start, sweep),
                0.5,
            ),
            "fender_shell",
        );
    }
    Ok(clearance)
}
