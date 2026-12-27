//! Rear rack geometry with independently resolved axle, carrier and stay datums.
use crate::{
    interfaces::{add, cross, distance, scale, unit, vector, Vector},
    steering::{
        front_clearance::{bounded_prism, elliptical_prism},
        prism_clearance, signed_section_distance, status, Prism,
    },
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

const LEFT: Vector = [0., 1., 0.];

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RearRack {
    deck_length_mm: f64,
    deck_width_mm: f64,
    deck_height_mm: f64,
    deck_offset_mm: f64,
    deck_pitch_deg: f64,
    deck_thickness_mm: f64,
    upper_fraction: f64,
    upper_outboard_mm: f64,
    lower_reference: String,
    lower_radius_mm: f64,
    lower_angle_deg: f64,
    lower_outboard_mm: f64,
    rod_diameter_mm: f64,
}

impl Default for RearRack {
    fn default() -> Self {
        Self {
            deck_length_mm: 300.,
            deck_width_mm: 125.,
            deck_height_mm: 380.,
            deck_offset_mm: -55.,
            deck_pitch_deg: 0.,
            deck_thickness_mm: 6.,
            upper_fraction: 0.32,
            upper_outboard_mm: 5.,
            lower_reference: "dropout".into(),
            lower_radius_mm: 16.,
            lower_angle_deg: 135.,
            lower_outboard_mm: 4.,
            rod_diameter_mm: 10.,
        }
    }
}

impl RearRack {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if !matches!(self.lower_reference.as_str(), "dropout" | "axle") {
            return Err(CoreError::validation("Invalid rear rack parameters"));
        }
        for (field, value, min, max) in [
            ("deck_length_mm", self.deck_length_mm, 120., 500.),
            ("deck_width_mm", self.deck_width_mm, 70., 250.),
            ("deck_height_mm", self.deck_height_mm, 90., 650.),
            ("deck_offset_mm", self.deck_offset_mm, -300., 200.),
            ("deck_pitch_deg", self.deck_pitch_deg, -30., 30.),
            ("deck_thickness_mm", self.deck_thickness_mm, 2., 25.),
            ("upper_fraction", self.upper_fraction, 0.05, 0.95),
            ("upper_outboard_mm", self.upper_outboard_mm, 0., 35.),
            ("lower_radius_mm", self.lower_radius_mm, 0., 70.),
            ("lower_angle_deg", self.lower_angle_deg, -180., 180.),
            ("lower_outboard_mm", self.lower_outboard_mm, 0., 35.),
            ("rod_diameter_mm", self.rod_diameter_mm, 5., 18.),
        ] {
            if !(min..=max).contains(&value) {
                let unit = match field {
                    "deck_pitch_deg" | "lower_angle_deg" => "deg",
                    "upper_fraction" => "fraction",
                    _ => "mm",
                };
                return Err(CoreError::validation("Invalid rear rack parameters")
                    .range(field, min, max, true)
                    .unit(unit));
            }
        }
        Ok(())
    }

    pub(crate) fn apply(previous: Option<&Self>, changes: &Value) -> CoreResult<Option<Self>> {
        if changes.is_null() {
            return Ok(None);
        }
        let patch = changes
            .as_object()
            .ok_or_else(|| CoreError::validation("Expected rack changes or null"))?;
        let mut candidate = previous.map_or_else(|| json!({}), |rack| json!(rack));
        candidate.as_object_mut().unwrap().extend(patch.clone());
        let rack: Self = serde_json::from_value(candidate)
            .map_err(|err| CoreError::validation(err.to_string()))?;
        rack.validate()?;
        Ok(Some(rack))
    }
}

fn n(value: &Value) -> CoreResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved rear rack dimension"))
}
fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}
fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}

fn at_stay(stay: &Value, fraction: f64) -> CoreResult<(Vector, Vector)> {
    let station = n(&stay["length_mm"])? * fraction;
    let piece = stay["segments"]
        .as_array()
        .and_then(|rows| {
            rows.iter().find(|row| {
                row["s1_mm"]
                    .as_f64()
                    .is_some_and(|end| station <= end + 1e-9)
            })
        })
        .ok_or_else(|| CoreError::geometry("Missing resolved rear stay segment"))?;
    let s0 = n(&piece["s0_mm"])?;
    let t = ((station - s0) / (n(&piece["s1_mm"])? - s0)).clamp(0., 1.);
    let start = vector(&piece["start_mm"])?;
    if piece["kind"] == "arc" {
        let center = vector(&piece["center_mm"])?;
        let radial = sub(start, center);
        let normal = vector(&piece["normal"])?;
        let (sn, cs) = (t * n(&piece["angle_rad"])?).sin_cos();
        let v = add(scale(radial, cs), scale(cross(normal, radial), sn));
        Ok((add(center, v), unit(cross(normal, v))?))
    } else {
        let delta = sub(vector(&piece["end_mm"])?, start);
        Ok((add(start, scale(delta, t)), unit(delta)?))
    }
}

fn upper_anchor(
    geometry: &Value,
    triangle: &Value,
    side: &str,
    sign: f64,
    rack: &RearRack,
) -> CoreResult<Vector> {
    let (origin, tangent, radius) = if triangle.is_null() {
        let name = if side == "left" { "Left" } else { "Drive" };
        let stay = &geometry["study_proxies"]["seatstays"][name];
        let start = vector(&stay["start"])?;
        let delta = sub(vector(&stay["end"])?, start);
        (
            add(start, scale(delta, rack.upper_fraction)),
            unit(delta)?,
            n(&stay["od"])? / 2.,
        )
    } else {
        let stay = &triangle["stays"][format!("seat_{side}")];
        let (origin, tangent) = at_stay(stay, rack.upper_fraction)?;
        (origin, tangent, n(&stay["diameter_mm"])? / 2.)
    };
    let normal = unit(sub(LEFT, scale(tangent, dot(tangent, LEFT))))?;
    Ok(add(
        origin,
        scale(normal, sign * (radius + rack.upper_outboard_mm)),
    ))
}

pub(crate) fn fender_distance(
    point: Vector,
    center: Vector,
    profile: &[[f64; 2]],
    start: f64,
    sweep: f64,
) -> f64 {
    let [x, y, z] = sub(point, center);
    let r = x.hypot(z);
    let angle = z.atan2(x);
    let delta = (angle - start).rem_euclid(std::f64::consts::TAU);
    let section = signed_section_distance([y, r], profile);
    if delta <= sweep && section >= 0. {
        return section;
    }
    let cap = |end: f64| {
        let (sn, cs) = (angle - end).sin_cos();
        let planar = signed_section_distance([y, r * cs], profile).max(0.);
        (r * sn).hypot(planar)
    };
    let caps = cap(start).min(cap(start + sweep));
    if delta <= sweep {
        section.max(-caps)
    } else {
        caps
    }
}

fn report_clearance(
    prisms: &[(String, Prism, f64)],
    target: impl Fn(Vector) -> f64,
) -> CoreResult<Value> {
    let mut parts = Map::new();
    let (mut lower, mut upper) = (f64::INFINITY, f64::INFINITY);
    for (id, prism, radius) in prisms {
        let row = if *radius > 0. {
            bounded_prism(prism, &target, 0.5, *radius)
        } else {
            prism_clearance(prism, &target, 0.5)
        };
        let (a, b) = (n(&row["lower_mm"])?, n(&row["upper_mm"])?);
        lower = lower.min(a);
        upper = upper.min(b);
        parts.insert(
            id.clone(),
            json!({"lower_mm":a,"upper_mm":b,"status":status(a,b)}),
        );
    }
    Ok(json!({"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),"parts":parts}))
}

fn profile(value: &Value) -> CoreResult<Vec<[f64; 2]>> {
    serde_json::from_value(value.clone())
        .map_err(|_| CoreError::geometry("Missing rack clearance target profile"))
}

pub(crate) fn resolve(
    rack: &RearRack,
    geometry: &Value,
    wheel: &Value,
    fenders: &Value,
) -> CoreResult<Value> {
    let axle = vector(&wheel["center_mm"])?;
    let triangle = &geometry["rear_triangle"];
    let dropout = &triangle["dropouts"];
    let carrier_basis = !dropout.is_null() && rack.lower_reference == "dropout";
    let carrier = if carrier_basis {
        vector(&dropout["carrier_origin_mm"])?
    } else {
        axle
    };
    let theta = n(&geometry["ground_pitch_deg"])?.to_radians();
    let (sin, cos) = theta.sin_cos();
    let (forward, up) = ([cos, 0., -sin], [sin, 0., cos]);
    let center = add(
        add(axle, scale(forward, rack.deck_offset_mm)),
        scale(up, rack.deck_height_mm),
    );
    let (sn, cs) = (rack.deck_pitch_deg.to_radians() - theta).sin_cos();
    let rail = [cs, 0., sn];
    let normal = cross(rail, LEFT);
    let (l, w, t) = (
        rack.deck_length_mm / 2.,
        rack.deck_width_mm / 2.,
        rack.deck_thickness_mm / 2.,
    );
    let underside = sub(center, scale(normal, t));
    let mut primitives = vec![json!({"id":"deck","kind":"oriented_box","center_mm":center,
        "x_axis":rail,"y_axis":LEFT,"z_axis":normal,"dimensions_mm":[2.*l,2.*w,2.*t]})];
    let mut prisms = vec![(
        "deck".into(),
        Prism {
            origin: underside,
            axes: [rail, LEFT, normal],
            outline: vec![[-l, -w], [l, -w], [l, w], [-l, w]],
            height: 2. * t,
        },
        0.,
    )];
    let mut anchors = Map::new();
    let (lower_sin, lower_cos) = rack.lower_angle_deg.to_radians().sin_cos();
    let (lower_x, lower_z) = (
        rack.lower_radius_mm * lower_cos,
        rack.lower_radius_mm * lower_sin,
    );
    let plate_site = if carrier_basis {
        let edge = (n(&dropout["plate_length_mm"])? / 2. - lower_x.abs())
            .min(n(&dropout["plate_height_mm"])? / 2. - lower_z.abs());
        let slot_x = lower_x.clamp(
            -n(&dropout["slider_max_mm"])?,
            -n(&dropout["slider_min_mm"])?,
        );
        let slot = (lower_x - slot_x).hypot(lower_z) - n(&dropout["axle_diameter_mm"])? / 2.;
        let status = if edge < 0. {
            "outside_outline"
        } else if slot <= 0. {
            "inside_axle_opening"
        } else {
            "inside_outline"
        };
        json!({"status":status,"edge_margin_mm":edge,"slot_margin_mm":slot})
    } else {
        Value::Null
    };

    let radius = rack.rod_diameter_mm / 2.;
    for (side, sign) in [("left", 1.), ("drive", -1.)] {
        let upper = upper_anchor(geometry, triangle, side, sign, rack)?;
        let base_y = if carrier_basis {
            n(&dropout[format!("{side}_reference_y_mm")])?
                + sign * n(&dropout["plate_thickness_mm"])?
        } else {
            axle[1] + sign * n(&wheel["parameters"]["hub_old_mm"])? / 2.
        };
        let lower = [
            carrier[0] + lower_x,
            base_y + sign * rack.lower_outboard_mm,
            carrier[2] + lower_z,
        ];
        let lateral = scale(LEFT, sign * w);
        let upper_deck = add(add(underside, lateral), scale(rail, 0.66 * l));
        let lower_deck = add(add(underside, lateral), scale(rail, -0.5 * l));
        anchors.insert(
            side.into(),
            json!({"upper_mm":upper,"lower_mm":lower,
            "upper_deck_mm":upper_deck,"lower_deck_mm":lower_deck}),
        );
        for (role, start, end) in [("upper", upper, upper_deck), ("lower", lower, lower_deck)] {
            if distance(start, end) <= 1e-6 {
                return Err(CoreError::geometry(
                    "Rear rack support needs a nonzero length.",
                ));
            }
            let id = format!("{role}_{side}");
            let axis = unit(sub(end, start))?;
            let u = if axis[1].abs() > 0.9 {
                unit(sub([1., 0., 0.], scale(axis, axis[0])))?
            } else {
                unit(cross(axis, LEFT))?
            };
            primitives.push(json!({"id":id,"kind":"cylinder","start_mm":start,"end_mm":end,"diameter_mm":2.*radius}));
            prisms.push((
                id,
                elliptical_prism(start, end, u, cross(axis, u), radius, radius),
                radius,
            ));
        }
    }
    let tire = profile(&wheel["profiles"]["tire"])?;
    let mut clearance = json!({"tire":report_clearance(&prisms,|point| {
        let [x,y,z]=sub(point,axle);
        signed_section_distance([y,x.hypot(z)],&tire)
    })?});
    let shell = &fenders["sides"]["rear"]["primitives"][0];
    if !shell.is_null() {
        let center = vector(&shell["center_mm"])?;
        let shape = profile(&shell["profile_mm"])?;
        let start = n(&shell["start_deg"])?.to_radians();
        let sweep = n(&shell["sweep_deg"])?.to_radians();
        clearance["fender"] = report_clearance(&prisms, |p| {
            fender_distance(p, center, &shape, start, sweep)
        })?;
    }
    Ok(
        json!({"mount_basis":{"lower":if carrier_basis{"dropout_carrier"}else{"axle_proxy"},
        "upper":if triangle.is_null(){"legacy_seatstay_proxy"}else{"resolved_seatstays"}},
        "deck_center_mm":center,"anchors":anchors,"lower_plate_site":plate_site,"clearance":clearance,"primitives":primitives}),
    )
}
