//! Index nominal accessory bosses in the datum of a paired X/A backplot.
use crate::{
    geometry::{dot, norm, scale, sub},
    interfaces::{vector, Vector},
    miter_cnc::round_axis,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{f64::consts::TAU, fmt::Write};

const EPS: f64 = 1e-6;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    surface_z_mm: f64,
    retract_z_mm: f64,
    depth_mm: f64,
    z_range_mm: [f64; 2],
    feed_mm_min: f64,
    tool_diameter_mm: f64,
}

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload/machine/drill", message)
}

impl Settings {
    fn read(settings: &Value) -> CoreResult<Self> {
        let values: Self = serde_json::from_value(settings.clone())
            .map_err(|_| invalid("Profilo di foratura incompleto o non valido."))?;
        let [min, max] = values.z_range_mm;
        if !(-10_000. ..=10_000.).contains(&min)
            || !(-10_000. ..=10_000.).contains(&max)
            || min >= max
            || !(0.001..=100.).contains(&values.depth_mm)
            || !(1. ..=100_000.).contains(&values.feed_mm_min)
            || !(0.1..=20.).contains(&values.tool_diameter_mm)
            || values.retract_z_mm < values.surface_z_mm + 0.001
            || !(min..=max).contains(&round_axis(values.retract_z_mm))
            || !(min..=max).contains(&round_axis(values.surface_z_mm - values.depth_mm))
        {
            return Err(invalid("Controlla corsa Z, quota di rientro, profondità, diametro e avanzamento della foratura."));
        }
        Ok(values)
    }
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("resolved CNC geometry")
}

fn maximum_wall(source: &Value, lo: f64, hi: f64) -> f64 {
    let stations = source["wall_stations_from_joint_mm"].as_array().unwrap();
    let mut thick: f64 = 0.;
    for pair in stations.windows(2) {
        let a = number(&pair[0][0]);
        let b = number(&pair[1][0]);
        if b < lo || a > hi {
            continue;
        }
        let wa = number(&pair[0][1]);
        let wb = number(&pair[1][1]);
        for s in [a.max(lo), b.min(hi)] {
            thick = thick.max(wa + (wb - wa) * (s - a) / (b - a));
        }
    }
    thick
}

fn angle(source: &Value, normal: Vector) -> CoreResult<f64> {
    Ok(dot(normal, vector(&source["quarter_turn_direction"])?)
        .atan2(dot(normal, vector(&source["seam_direction"])?))
        .rem_euclid(TAU))
}

// Maximise the sampled trim over the angular footprint, including the seam.
fn edge_depth(program: &Value, radians: f64, half_angle: f64) -> f64 {
    let wrap = number(&program["wrap_mm"]);
    let [lo, hi] = [radians - half_angle, radians + half_angle].map(|a| a * wrap / TAU);
    let mut maximum: f64 = 0.;
    for segment in program["points"].as_array().unwrap().windows(2) {
        let a = number(&segment[0]["wrap_mm"]);
        let b = number(&segment[1]["wrap_mm"]);
        let da = number(&segment[0]["cut_axial_mm"]);
        let db = number(&segment[1]["cut_axial_mm"]);
        for shift in [-wrap, 0., wrap] {
            let lower = (lo - shift).max(a);
            let upper = (hi - shift).min(b);
            if lower <= upper {
                for s in [lower, upper] {
                    maximum = maximum.max(da + (db - da) * (s - a) / (b - a));
                }
            }
        }
    }
    maximum
}

#[derive(Serialize)]
struct Hole<'a> {
    mount_id: &'a str,
    boss: usize,
    thread: &'a str,
    station_mm: f64,
    clock_deg: f64,
    x_mm: f64,
    a_deg: f64,
    minimum_depth_mm: f64,
    opposite_wall_depth_mm: f64,
    miter_clearance_mm: f64,
}

pub(crate) fn postprocess(pair: &Value, mounts: &[Value], settings: &Value) -> CoreResult<Value> {
    let settings = Settings::read(settings)?;
    if mounts.is_empty() {
        return Err(CoreError::geometry(
            "Aggiungi almeno un attacco filettato sul tubo selezionato.",
        ));
    }
    let programs = pair["programs"].as_array().unwrap();
    let first = &programs[0];
    let source = &first["source"];
    let origin = vector(&source["origin_mm"])?;
    let axis = vector(&source["inward_axis"])?;
    let span = number(&pair["datum_span_mm"]);
    let radius = number(&first["diameter_mm"]) / 2.;
    let tool = settings.tool_diameter_mm / 2.;
    let machine = &first["machine"];
    let mut holes: Vec<Hole<'_>> = Vec::new();
    let mut occupied: Vec<(f64, f64, f64)> = Vec::new();
    for mount in mounts {
        let id = mount["id"].as_str().unwrap();
        for (index, boss) in mount["bosses"].as_array().unwrap().iter().enumerate() {
            let failure =
                |reason: &str| CoreError::geometry(format!("{id}, foro {}. {reason}", index + 1));
            let base = vector(&boss["base_mm"])?;
            let normal = vector(&boss["axis"])?;
            let relative = sub(base, origin);
            let station = dot(relative, axis);
            if norm(sub(
                sub(relative, scale(axis, station)),
                scale(normal, radius),
            )) > EPS
                || dot(normal, axis).abs() > EPS
            {
                return Err(failure("L’attacco non è radiale sul tubo tondo scelto."));
            }
            let wall = maximum_wall(source, station - tool, station + tool);
            let inner = radius - wall;
            if tool >= inner || wall <= 0. {
                return Err(failure(
                    "Il diametro utensile è incompatibile con il foro interno del tubo.",
                ));
            }
            let radians = angle(source, normal)?;
            let half_angle = (tool / inner).asin();
            let mut clearance = f64::INFINITY;
            for (program, distance) in programs.iter().zip([station, span - station]) {
                let clock = angle(&program["source"], normal)?;
                clearance = clearance.min(distance - tool - edge_depth(program, clock, half_angle));
            }
            if clearance <= EPS {
                return Err(failure("L’impronta del foro raggiunge una sgolatura."));
            }
            let bore = ((inner - tool) * (inner + tool)).sqrt();
            let minimum = radius - bore;
            let opposite = radius + bore;
            if settings.depth_mm <= minimum + EPS || settings.depth_mm >= opposite - EPS {
                return Err(failure("La profondità Z deve attraversare la prima parete e fermarsi prima di quella opposta."));
            }
            if occupied.iter().any(|&(x, a, r)| {
                (x - station).hypot(2. * r.min(inner) * ((a - radians) / 2.).sin())
                    < 2. * tool + EPS
            }) {
                return Err(failure(
                    "L’impronta del foro si sovrappone a un altro foro.",
                ));
            }
            occupied.push((station, radians, inner));
            let clock = radians.to_degrees();
            let x = round_axis(
                number(&machine["x_origin_mm"]) + number(&machine["x_direction"]) * station,
            );
            let a = round_axis(
                number(&machine["a_seam_deg"]) + number(&machine["a_direction"]) * clock,
            );
            if !(number(&machine["x_range_mm"][0])..=number(&machine["x_range_mm"][1])).contains(&x)
                || !(number(&machine["a_range_deg"][0])..=number(&machine["a_range_deg"][1]))
                    .contains(&a)
            {
                return Err(failure("Il foro supera la corsa dichiarata di X o A."));
            }
            holes.push(Hole {
                mount_id: id,
                boss: index + 1,
                thread: mount["thread"].as_str().unwrap(),
                station_mm: station,
                clock_deg: clock,
                x_mm: x,
                a_deg: a,
                minimum_depth_mm: minimum,
                opposite_wall_depth_mm: opposite,
                miter_clearance_mm: clearance,
            });
        }
    }
    let safe = round_axis(settings.retract_z_mm);
    let bottom = round_axis(settings.surface_z_mm - settings.depth_mm);
    let feed = (settings.feed_mm_min * 1_000_000.).floor() / 1_000_000.;
    let mut program = String::from(concat!(
        "(BIKECRAFT BOSS DRILL SIMULATION ONLY - VERIFY FIXTURE AND OFFSETS)\n",
        "(No spindle start, tool selection or work offset setup)\n",
        "G21 G90 G54 G40 G49 G80 G61 G94\n",
        "M0\n",
    ));
    writeln!(program, "G0 Z{safe:.6}").unwrap();
    for hole in &holes {
        writeln!(
            program,
            "G0 X{:.6} A{:.6}\nG1 Z{bottom:.6} F{feed:.6}\nG0 Z{safe:.6}",
            hole.x_mm, hole.a_deg
        )
        .unwrap();
    }
    program.push_str("M2\n");
    Ok(
        json!({"scope":"simulation_only","datum_joint":first["joint"],"settings":settings,"holes":holes,
              "gcode":program,"filename":format!("bikecraft-{}-boss-drill-sim.ngc",source["role"].as_str().unwrap()),
              "limitations":["Verificare punta, profondità, offset, serraggio e ingombri sull’attrezzaggio reale.",
                             "La profondità è riferita alla geometria cilindrica della parete, senza la forma della punta o la filettatura.",
                             "La distanza dalle sgolature usa i contorni campionati."]}),
    )
}
