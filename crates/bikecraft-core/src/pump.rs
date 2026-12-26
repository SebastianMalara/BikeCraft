//! Tube-relative frame pump with bounds over its complete axial stroke.
use crate::{
    accessories::{Host, TubeSample},
    interfaces::{add, cross, distance, scale, unit, Vector},
    models::FrameSpec,
    steering::front_clearance::cylinder_distance,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const LEFT: Vector = [0., 1., 0.];
const EPSILON: f64 = 1e-7;

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FramePump {
    tube: String,
    reference: String,
    distance_mm: f64,
    clock_deg: f64,
    offset_mm: f64,
    tilt_deg: f64,
    head_at_anchor: bool,
    head_roll_deg: f64,
    extended_length_mm: f64,
    travel_mm: f64,
    compression_mm: f64,
    barrel_diameter_mm: f64,
}

impl Default for FramePump {
    fn default() -> Self {
        Self {
            tube: "top_tube".into(),
            reference: "start".into(),
            distance_mm: 40.,
            clock_deg: -90.,
            offset_mm: 6.,
            tilt_deg: 0.,
            head_at_anchor: true,
            head_roll_deg: 0.,
            extended_length_mm: 390.,
            travel_mm: 30.,
            compression_mm: 10.,
            barrel_diameter_mm: 26.,
        }
    }
}

impl FramePump {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if !matches!(self.tube.as_str(), "top_tube" | "down_tube" | "seat_tube")
            || !matches!(self.reference.as_str(), "start" | "end")
        {
            return Err(CoreError::validation("Invalid frame pump parameters"));
        }
        for (field, value, min, max) in [
            ("distance_mm", self.distance_mm, 0., 1000.),
            ("clock_deg", self.clock_deg, -180., 180.),
            ("offset_mm", self.offset_mm, -20., 80.),
            ("tilt_deg", self.tilt_deg, -30., 30.),
            ("head_roll_deg", self.head_roll_deg, -180., 180.),
            ("extended_length_mm", self.extended_length_mm, 100., 650.),
            ("travel_mm", self.travel_mm, 0., 80.),
            ("compression_mm", self.compression_mm, 0., 80.),
            ("barrel_diameter_mm", self.barrel_diameter_mm, 16., 48.),
        ] {
            if !(min..=max).contains(&value) {
                let unit = if matches!(field, "clock_deg" | "tilt_deg" | "head_roll_deg") {
                    "deg"
                } else {
                    "mm"
                };
                return Err(CoreError::validation("Invalid frame pump parameters")
                    .range(field, min, max, true)
                    .unit(unit));
            }
        }
        if self.compression_mm > self.travel_mm || self.extended_length_mm - self.travel_mm < 80. {
            return Err(CoreError::validation(
                "Pump compression must fit its travel and leave at least 80 mm of length.",
            ));
        }
        Ok(())
    }

    pub(crate) fn apply(previous: Option<&Self>, changes: &Value) -> CoreResult<Option<Self>> {
        if changes.is_null() {
            return Ok(None);
        }
        let edits = changes
            .as_object()
            .ok_or_else(|| CoreError::validation("Expected pump changes or null"))?;
        let mut candidate = previous.map_or_else(|| json!({}), |pump| json!(pump));
        candidate.as_object_mut().unwrap().extend(edits.clone());
        let result: Self =
            serde_json::from_value(candidate).map_err(|e| CoreError::validation(e.to_string()))?;
        result.validate()?;
        Ok(Some(result))
    }
}

fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}
fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn number(value: &Value) -> CoreResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved pump host dimension"))
}

#[derive(Clone, Copy)]
struct Part {
    id: &'static str,
    begin: f64,
    end: f64,
    radius: f64,
    shift: Vector,
}
impl Part {
    fn base(self, start: Vector, axis: Vector) -> Vector {
        add(add(start, scale(axis, self.begin)), self.shift)
    }
}

fn parts(head_at_anchor: bool, length: f64, minimum: f64, r: f64, nozzle: Vector) -> [Part; 5] {
    let barrel_end = 14. + 0.52 * minimum;
    [
        ("head", 0., 14., r + 1., [0.; 3]),
        ("barrel", 14., barrel_end, r, [0.; 3]),
        ("shaft", barrel_end, length - 18., 0.55 * r, [0.; 3]),
        ("handle", length - 18., length, r + 2., [0.; 3]),
        ("nozzle", 2., 10., 4., nozzle),
    ]
    .map(|(id, begin, end, radius, shift)| {
        let (begin, end) = if head_at_anchor {
            (begin, end)
        } else {
            (length - end, length - begin)
        };
        Part {
            id,
            begin,
            end,
            radius,
            shift,
        }
    })
}

struct TubeStudy {
    samples: Vec<TubeSample>,
    radius_bound: f64,
    step: f64,
}
impl TubeStudy {
    fn new(host: &Host, geometry: &Value, tube: &str) -> CoreResult<Self> {
        let length = host.length();
        let count = ((length / 4.).ceil() as u32).max(1);
        let samples = (0..=count)
            .map(|i| host.sample(f64::from(i) * length / f64::from(count)))
            .collect::<CoreResult<Vec<_>>>()?;
        let radius_bound = match host {
            Host::Standard(_, radius) => *radius,
            Host::ProfiledStay(_, profile, _) => profile.envelope() / 2.,
            Host::TaperedHead(_, [lower, upper]) => lower.max(*upper),
            Host::Custom(..) => {
                let sections = geometry["tubing"][tube]["sections"]
                    .as_array()
                    .ok_or_else(|| CoreError::geometry("Missing pump host sections"))?;
                let mut bound: f64 = 0.;
                for row in sections {
                    let section = &row["section"];
                    let (w, h) = (
                        number(&section["width_mm"])? / 2.,
                        number(&section["height_mm"])? / 2.,
                    );
                    let radius = if matches!(section["kind"].as_str(), Some("round" | "oval")) {
                        w.max(h)
                    } else {
                        w.hypot(h)
                    };
                    bound = bound.max(radius);
                }
                bound
            }
        };
        Ok(Self {
            samples,
            radius_bound,
            step: length / f64::from(count),
        })
    }

    fn clearance(&self, parts: &[Part], start: Vector, axis: Vector) -> CoreResult<Value> {
        let (mut lower, mut upper) = (f64::INFINITY, f64::INFINITY);
        for &part in parts {
            let base = part.base(start, axis);
            let length = part.end - part.begin;
            let sdf = |point| cylinder_distance(point, base, axis, length, part.radius);
            let mut previous = None;
            for sample in &self.samples {
                let point = sample.origin;
                let tangent = sample.tangent;
                let value = sdf(point);
                if let Some(a) = previous {
                    let a: f64 = a;
                    let bound = (a - self.step)
                        .max(value - self.step)
                        .max((a + value - self.step) / 2.);
                    lower = lower.min(bound - self.radius_bound - EPSILON);
                }
                previous = Some(value);
                let axial = dot(sub(point, base), axis).clamp(0., length);
                let toward = sub(add(base, scale(axis, axial)), point);
                let normal = sub(toward, scale(tangent, dot(toward, tangent)));
                let direction = if distance(normal, [0.; 3]) > 1e-9 {
                    unit(normal)?
                } else {
                    LEFT
                };
                let witness = add(point, scale(direction, sample.surface_radius(direction)?));
                upper = upper.min(value + EPSILON).min(sdf(witness) + EPSILON);
            }
        }
        let status = if lower > 0. {
            "separated"
        } else if upper < 0. {
            "overlap"
        } else {
            "indeterminate"
        };
        Ok(json!({"lower_mm":lower,"upper_mm":upper,"status":status}))
    }
}

pub(crate) fn resolve(pump: &FramePump, geometry: &Value, spec: &FrameSpec) -> CoreResult<Value> {
    let host = Host::for_tube(&pump.tube, geometry, spec, &Value::Null)?;
    let length = host.length();
    if pump.distance_mm > length {
        return Err(CoreError::geometry(
            "Pump anchor lies beyond the end of the selected tube.",
        ));
    }
    let (station, sign) = if pump.reference == "start" {
        (pump.distance_mm, 1.)
    } else {
        (length - pump.distance_mm, -1.)
    };
    let (surface, tangent, outward) = host.anchor(station, pump.clock_deg.to_radians())?;
    let (sn, cs) = pump.tilt_deg.to_radians().sin_cos();
    let axis = add(scale(tangent, sign * cs), scale(outward, sn));
    let radius = pump.barrel_diameter_mm / 2.;
    let lift = (radius + 2.).max(0.85 * radius + 4.);
    let start = add(surface, scale(outward, lift + pump.offset_mm));
    let base = unit(sub(outward, scale(axis, dot(outward, axis))))?;
    let (sn, cs) = pump.head_roll_deg.to_radians().sin_cos();
    let nozzle = scale(
        add(scale(base, cs), scale(cross(axis, base), sn)),
        0.85 * radius,
    );
    let minimum = pump.extended_length_mm - pump.travel_mm;
    let installed = pump.extended_length_mm - pump.compression_mm;
    let at = |length| parts(pump.head_at_anchor, length, minimum, radius, nozzle);
    let current = at(installed);
    let extended = at(pump.extended_length_mm);
    let shortest = at(minimum);
    let sweep: [Part; 5] = std::array::from_fn(|i| Part {
        begin: extended[i].begin.min(shortest[i].begin),
        end: extended[i].end.max(shortest[i].end),
        ..extended[i]
    });
    let tube = TubeStudy::new(&host, geometry, &pump.tube)?;
    let primitives: Vec<_> = current
        .iter()
        .map(|&p| {
            let base = p.base(start, axis);
            json!({"id":p.id,"kind":"cylinder","start_mm":base,
               "end_mm":add(base,scale(axis,p.end-p.begin)),"diameter_mm":2.*p.radius})
        })
        .collect();
    Ok(
        json!({"tube":pump.tube,"tube_length_mm":length,"station_mm":station,
        "surface_anchor_mm":surface,"axis_mm":[start,add(start,scale(axis,installed))],
        "extended_length_mm":pump.extended_length_mm,"installed_length_mm":installed,
        "minimum_length_mm":minimum,"clearance":{
            "installed":tube.clearance(&current,start,axis)?,
            "extended":tube.clearance(&extended,start,axis)?,
            "travel":tube.clearance(&sweep,start,axis)?},
        "primitives":primitives}),
    )
}
