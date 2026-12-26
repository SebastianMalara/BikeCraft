//! Front derailleur mounting and cage study solids.
use super::Sprocket;
use crate::{
    interfaces::{add, distance, scale, vector, Vector},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const LATERAL: Vector = [0., 1., 0.];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MountFamily {
    BrazeOn,
    Clamp,
    Direct,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Swing {
    RadialAndLateral,
    Lateral,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FrontDerailleur {
    mount_family: MountFamily,
    mount_height_mm: f64,
    direct_spacing_mm: f64,
    show_cage: bool,
    swing: Swing,
    pitch_gap_mm: f64,
    cage_length_mm: f64,
    cage_width_mm: f64,
    cage_angle_deg: f64,
    cage_yaw_deg: f64,
}
impl Default for FrontDerailleur {
    fn default() -> Self {
        Self {
            mount_family: MountFamily::BrazeOn,
            mount_height_mm: 105.,
            direct_spacing_mm: 22.,
            show_cage: true,
            swing: Swing::RadialAndLateral,
            pitch_gap_mm: 4.,
            cage_length_mm: 65.,
            cage_width_mm: 12.,
            cage_angle_deg: 20.,
            cage_yaw_deg: 0.,
        }
    }
}
impl FrontDerailleur {
    pub(super) fn validate(&self) -> CoreResult<()> {
        let bounds = [
            ("mount_height_mm", self.mount_height_mm, 25., 300.),
            ("direct_spacing_mm", self.direct_spacing_mm, 12., 50.),
            ("pitch_gap_mm", self.pitch_gap_mm, 0., 40.),
            ("cage_length_mm", self.cage_length_mm, 25., 120.),
            ("cage_width_mm", self.cage_width_mm, 5., 35.),
            ("cage_angle_deg", self.cage_angle_deg, -15., 60.),
            ("cage_yaw_deg", self.cage_yaw_deg, -20., 20.),
        ];
        for (field, value, min, max) in bounds {
            if !(min..=max).contains(&value) {
                let unit = if matches!(field, "cage_angle_deg" | "cage_yaw_deg") {
                    "deg"
                } else {
                    "mm"
                };
                return Err(
                    CoreError::validation("Front derailleur dimensions are out of bounds")
                        .range(field, min, max, true)
                        .unit(unit),
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Section {
    origin: Vector,
    half_width: f64,
    round: bool,
}

fn seat_samples(geometry: &Value, seat_od: f64) -> CoreResult<Vec<Section>> {
    if let Some(sections) = geometry["tubing"]["seat_tube"]["sections"].as_array() {
        sections
            .iter()
            .map(|section| {
                let profile = &section["section"];
                let round = profile["kind"] == "round";
                let half_width = if round {
                    profile["width_mm"].as_f64().unwrap() / 2.
                } else {
                    let u = vector(&section["axis_u"])?[1];
                    let v = vector(&section["axis_v"])?[1];
                    let contour: Vec<[f64; 2]> = serde_json::from_value(profile["outer"].clone())
                        .map_err(|_| {
                        CoreError::geometry("Expected seat-tube section contour")
                    })?;
                    contour
                        .iter()
                        .map(|[a, b]| -(a * u + b * v))
                        .fold(0., f64::max)
                };
                Ok(Section {
                    origin: vector(&section["origin_mm"])?,
                    half_width,
                    round,
                })
            })
            .collect()
    } else {
        let points: Vec<Vector> = serde_json::from_value(geometry["seat_curve"]["samples"].clone())
            .map_err(|_| CoreError::geometry("Expected seat-tube centerline"))?;
        Ok(points
            .into_iter()
            .map(|origin| Section {
                origin,
                half_width: seat_od / 2.,
                round: true,
            })
            .collect())
    }
}

fn at_height(samples: &[Section], height: f64) -> Option<(Section, Vector)> {
    let mut candidates = samples.windows(2).filter_map(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let (za, zb) = (a.origin[2], b.origin[2]);
        if !(za.min(zb)..za.max(zb)).contains(&height) {
            return None;
        }
        let delta = add(b.origin, scale(a.origin, -1.));
        let fraction = (height - za) / delta[2];
        let axis = scale(delta, 1. / distance(a.origin, b.origin));
        Some((
            Section {
                origin: add(a.origin, scale(delta, fraction)),
                half_width: a.half_width + fraction * (b.half_width - a.half_width),
                round: a.round && b.round,
            },
            axis,
        ))
    });
    let candidate = candidates.next()?;
    candidates.next().is_none().then_some(candidate)
}

fn box_primitive(id: &str, center: Vector, axes: [Vector; 3], dimensions: Vector) -> Value {
    json!({"id":format!("front_derailleur_{id}"),"kind":"oriented_box","center_mm":center,
        "x_axis":axes[0],"y_axis":axes[1],"z_axis":axes[2],"dimensions_mm":dimensions})
}

fn mount(spec: &FrontDerailleur, samples: &[Section], solids: &mut Vec<Value>) -> Value {
    let height = spec.mount_height_mm;
    let mut result =
        json!({"status":"outside_seat_tube","center_mm":null,"clamp_diameter_mm":null});
    let Some((section, axis)) = at_height(samples, height) else {
        return result;
    };
    result["center_mm"] = json!(section.origin);

    match spec.mount_family {
        MountFamily::Clamp => {
            let half_height = 6. * axis[2].abs();
            let (lo, hi) = (height - half_height, height + half_height);
            let (Some((low, _)), Some((high, _))) =
                (at_height(samples, lo), at_height(samples, hi))
            else {
                return result;
            };
            let stations = samples
                .iter()
                .copied()
                .filter(|p| lo < p.origin[2] && p.origin[2] < hi)
                .chain([low, high]);
            let radius = section.half_width;
            if !section.round
                || stations.into_iter().any(|p| {
                    let expected = add(
                        section.origin,
                        scale(axis, (p.origin[2] - height) / axis[2]),
                    );
                    !p.round
                        || (p.half_width - radius).abs() > 0.01
                        || distance(expected, p.origin) > 0.02
                })
            {
                result["status"] = json!("clamp_requires_straight_round_tube");
                return result;
            }
            result["clamp_diameter_mm"] = json!(2. * radius);
            solids.push(json!({"id":"front_derailleur_clamp","kind":"annulus","center_mm":section.origin,
                "axis":axis,"outer_radius_mm":radius+3.,"inner_radius_mm":radius,"thickness_mm":12}));
        }
        MountFamily::BrazeOn | MountFamily::Direct => {
            let (name, heights, size) = match spec.mount_family {
                MountFamily::BrazeOn => ("braze_on", vec![height], [16., 4., 36.]),
                _ => (
                    "direct",
                    vec![
                        height - spec.direct_spacing_mm / 2.,
                        height + spec.direct_spacing_mm / 2.,
                    ],
                    [14., 6., 10.],
                ),
            };
            let Some(contacts) = heights
                .into_iter()
                .map(|z| at_height(samples, z))
                .collect::<Option<Vec<_>>>()
            else {
                return result;
            };
            for (index, (point, tangent)) in contacts.into_iter().enumerate() {
                let x = [tangent[2], 0., -tangent[0]];
                let center = add(point.origin, [0., -point.half_width - size[1] / 2., 0.]);
                solids.push(box_primitive(
                    &format!("{name}_{index}"),
                    center,
                    [x, LATERAL, tangent],
                    size,
                ));
            }
        }
    }
    result["status"] = json!("resolved");
    result
}

pub(super) fn resolve(
    spec: &FrontDerailleur,
    geometry: &Value,
    seat_od: f64,
    chainrings: &[Sprocket],
    selected: usize,
    pitch_radius: impl Fn(u32) -> f64,
    solids: &mut Vec<Value>,
) -> CoreResult<Value> {
    let mount = mount(spec, &seat_samples(geometry, seat_od)?, solids);
    let largest = (0..chainrings.len())
        .max_by_key(|&i| (chainrings[i].teeth, std::cmp::Reverse(i)))
        .unwrap();
    let mut result = json!({"mount":mount,"largest_chainring_index":largest,"active_chainring_index":selected,
        "cage_status":"hidden","cage_center_mm":null,"active_pitch_gap_mm":null});
    if !spec.show_cage {
        return Ok(result);
    }
    if chainrings.len() < 2 {
        result["cage_status"] = json!("requires_multiple_chainrings");
        return Ok(result);
    }
    let active = &chainrings[selected];
    let active_radius = pitch_radius(active.teeth);
    let base = match spec.swing {
        Swing::RadialAndLateral => active_radius,
        Swing::Lateral => pitch_radius(chainrings[largest].teeth),
    };
    let (sn, cs) = spec.cage_angle_deg.to_radians().sin_cos();
    let (yaw_sn, yaw_cs) = spec.cage_yaw_deg.to_radians().sin_cos();
    let forward = [cs, 0., sn];
    let radial = [-sn, 0., cs];
    let axes = [
        add(scale(forward, yaw_cs), scale(LATERAL, yaw_sn)),
        add(scale(LATERAL, yaw_cs), scale(forward, -yaw_sn)),
        radial,
    ];
    let center = add(
        scale(radial, base + spec.pitch_gap_mm + 7.),
        [0., -active.chainline_mm, 0.],
    );
    for (name, sign) in [("inner", 1.), ("outer", -1.)] {
        let plate = add(
            center,
            scale(axes[1], sign * (spec.cage_width_mm / 2. + 0.75)),
        );
        solids.push(box_primitive(
            name,
            plate,
            axes,
            [spec.cage_length_mm, 1.5, 14.],
        ));
    }
    solids.push(box_primitive(
        "bridge",
        add(center, scale(radial, 6.25)),
        axes,
        [10., spec.cage_width_mm, 1.5],
    ));
    result["cage_status"] = json!("resolved");
    result["cage_center_mm"] = json!(center);
    result["active_pitch_gap_mm"] = json!(base - active_radius + spec.pitch_gap_mm);
    Ok(result)
}
