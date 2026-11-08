//! Postprocess a sampled round-tube miter into a LinuxCNC X/A backplot.
use crate::{
    geometry::{dot, norm, scale, sub},
    interfaces::vector,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt::Write;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Machine {
    dialect: String,
    x_origin_mm: f64,
    a_seam_deg: f64,
    x_direction: i8,
    a_direction: i8,
    x_range_mm: [f64; 2],
    a_range_deg: [f64; 2],
    surface_feed_mm_min: f64,
    x_max_mm_min: f64,
    a_max_deg_min: f64,
    tool_diameter_mm: f64,
    leave_stock_mm: f64,
}

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload/machine", message)
}

impl Machine {
    fn read(value: &Value) -> CoreResult<Self> {
        let config: Self = serde_json::from_value(value.clone())
            .map_err(|_| invalid("Profilo macchina incompleto o non valido."))?;
        if config.dialect != "linuxcnc_xa_v1"
            || !matches!(config.x_direction, -1 | 1)
            || !matches!(config.a_direction, -1 | 1)
            || !(-10_000. ..=10_000.).contains(&config.x_origin_mm)
            || !(-36_000. ..=36_000.).contains(&config.a_seam_deg)
            || !ordered(config.x_range_mm, 10_000.)
            || !ordered(config.a_range_deg, 36_000.)
            || ![
                config.surface_feed_mm_min,
                config.x_max_mm_min,
                config.a_max_deg_min,
            ]
            .into_iter()
            .all(|rate| (1. ..=100_000.).contains(&rate))
            || !(0. ..=20.).contains(&config.tool_diameter_mm)
            || !(0. ..=25.).contains(&config.leave_stock_mm)
        {
            return Err(invalid(
                "Controlla dialetto, versi, corsa, avanzamenti, utensile e sovrametallo.",
            ));
        }
        Ok(config)
    }
}

fn ordered([lo, hi]: [f64; 2], bound: f64) -> bool {
    lo >= -bound && hi <= bound && lo < hi
}

/// Deepest center position on the waste side for a disc in the developed plane.
/// Each straight boundary span contributes the minimum over its intersection
/// with the cutter's circumferential footprint.
fn cutter_limit(contour: &[[f64; 2]], at: f64, wrap: f64, radius: f64) -> f64 {
    let mut limit = f64::INFINITY;
    for shift in [-wrap, 0., wrap] {
        for pair in contour.windows(2) {
            let [[s0, x0], [s1, x1]] = [pair[0], pair[1]];
            let offset = s0 + shift - at;
            let lo = offset.max(-radius);
            let hi = (s1 + shift - at).min(radius);
            if lo <= hi {
                let slope = (x1 - x0) / (s1 - s0);
                let delta = (-radius * slope / slope.hypot(1.)).clamp(lo, hi);
                let x = x0 + slope * (delta - offset)
                    - (radius * radius - delta * delta).max(0.).sqrt();
                limit = limit.min(x);
            }
        }
    }
    limit
}

pub(crate) fn round_axis(value: f64) -> f64 {
    let rounded = (value * 1_000_000.).round() / 1_000_000.;
    if rounded == 0. {
        0.
    } else {
        rounded
    }
}

#[derive(Serialize)]
struct Point {
    wrap_mm: f64,
    cut_axial_mm: f64,
    center_axial_mm: f64,
    x_mm: f64,
    a_deg: f64,
}

pub(crate) fn postprocess(study: &Value, profile: &Value) -> CoreResult<Value> {
    let machine = Machine::read(profile)?;
    if study["source"]["path_kind"] == "arc" {
        return Err(CoreError::geometry(
            "La simulazione CNC X/A richiede un asse rettilineo sul tratto da sgolare.",
        ));
    }
    let diameter = study["source"]["diameter_mm"].as_f64().ok_or_else(|| {
        CoreError::geometry(
            "La simulazione CNC X/A richiede una sezione circolare a diametro costante.",
        )
    })?;
    if study["status"] != "lateral_contact" {
        return Err(CoreError::geometry(
            "Serve una sgolatura completa senza contatti con i bordi del tubo bersaglio.",
        ));
    }
    let wrap = study["wrap_mm"].as_f64().expect("resolved miter wrap");
    let radius = machine.tool_diameter_mm / 2.;
    if radius >= wrap / 2. {
        return Err(invalid(
            "Il raggio utensile supera il semisviluppo del tubo.",
        ));
    }
    let samples = study["samples"].as_array().expect("resolved miter samples");
    let mut contour = samples
        .iter()
        .map(|sample| {
            let outer = sample["outer"]["axial_mm"].as_f64();
            let inner = sample["inner"]["axial_mm"].as_f64();
            Some([sample["wrap_mm"].as_f64()?, outer?.max(inner?)])
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| CoreError::geometry("Contorno di sgolatura incompleto."))?;
    // Force the identical cylindrical seam at both ends of the developed contour.
    let seam = contour[0][1].min(contour.last().unwrap()[1]);
    contour[0][1] = seam;
    contour.last_mut().unwrap()[1] = seam;

    let max_slope = contour
        .windows(2)
        .map(|p| ((p[1][1] - p[0][1]) / (p[1][0] - p[0][0])).abs())
        .fold(0., f64::max);
    let max_step = contour
        .windows(2)
        .map(|p| p[1][0] - p[0][0])
        .fold(0., f64::max);
    // The offset envelope is Lipschitz with the contour's maximum slope.
    // A chord can sit up to L * step / 2 deeper than that envelope.
    let interpolation_margin = if radius > 0. {
        max_slope * max_step / 2. + 0.0001
    } else {
        0.
    };
    let mut points = Vec::with_capacity(contour.len());
    for [s, cut] in contour.iter().copied() {
        let center = if radius > 0. {
            let at = if s == wrap { 0. } else { s };
            cutter_limit(&contour, at, wrap, radius)
        } else {
            cut
        } - machine.leave_stock_mm
            - interpolation_margin;
        let x = round_axis(machine.x_origin_mm + f64::from(machine.x_direction) * center);
        let a = round_axis(machine.a_seam_deg + f64::from(machine.a_direction) * 360. * s / wrap);
        let [x_min, x_max] = machine.x_range_mm;
        let [a_min, a_max] = machine.a_range_deg;
        if !(x_min..=x_max).contains(&x) || !(a_min..=a_max).contains(&a) {
            return Err(invalid("Il percorso supera la corsa dichiarata di X o A."));
        }
        points.push(Point {
            wrap_mm: s,
            cut_axial_mm: cut,
            center_axial_mm: center,
            x_mm: x,
            a_deg: a,
        });
    }
    let mut program = String::from(
        "(BIKECRAFT X/A SIMULATION ONLY - VERIFY FIXTURE AND OFFSETS)\n\
         (No Z motion, spindle start, tool selection or work offset setup)\n",
    );
    let joint = study["joint"].as_str().expect("resolved joint");
    let scope = study["source"]["study_scope"].as_str();
    if scope.is_some() {
        writeln!(
            program,
            "(Joint {joint} - align the straight terminal segment with X)"
        )
        .unwrap();
    }
    program.push_str("G21 G90 G54 G40 G49 G80 G61 G94\nM0\n");
    let first = &points[0];
    writeln!(program, "G0 X{:.6} A{:.6}\nG93", first.x_mm, first.a_deg).unwrap();
    let mut minutes = 0.;
    for pair in points.windows(2) {
        let [from, to] = [&pair[0], &pair[1]];
        let dx = (to.x_mm - from.x_mm).abs();
        let da = (to.a_deg - from.a_deg).abs();
        let developed = dx.hypot(da * wrap / 360.);
        let time = (developed / machine.surface_feed_mm_min)
            .max(dx / machine.x_max_mm_min)
            .max(da / machine.a_max_deg_min);
        let feed = ((1. / time).min(99_999.) * 1_000_000.).floor() / 1_000_000.;
        if !feed.is_finite() || feed <= 0. {
            return Err(invalid(
                "Avanzamento non rappresentabile nel postprocessor.",
            ));
        }
        minutes += 1. / feed;
        writeln!(program, "G1 X{:.6} A{:.6} F{feed:.6}", to.x_mm, to.a_deg).unwrap();
    }
    program.push_str("G94\nM2\n");
    Ok(json!({
        "joint":joint,"scope":"simulation_only","machine":machine,
        "source":study["source"],"diameter_mm":diameter,"wrap_mm":wrap,
        "interpolation_margin_mm":interpolation_margin,"contour_feed_minutes":minutes,
        "points":points,"gcode":program,"filename":format!("bikecraft-{joint}-sim.ngc"),
        "limitations":[
            if scope.is_some() {"Riferimento locale sul tratto rettilineo terminale. La simulazione non verifica l’ingombro in rotazione del resto del fodero."}
            else {"Una sola estremità di un tubo tondo rettilineo."},
            "Compensazione nel piano sviluppato su un contorno campionato.",
            "Serve una simulazione con attrezzaggio, utensile, macchina e offset reali prima di produrre."
        ]
    }))
}

pub(crate) fn postprocess_pair(
    first: &Value,
    second: &Value,
    profile: &Value,
) -> CoreResult<Value> {
    let a = &first["source"];
    let b = &second["source"];
    if a["role"] != b["role"] || first["joint"] == second["joint"] {
        return Err(CoreError::geometry(
            "Scegli due estremità opposte dello stesso tubo.",
        ));
    }
    for source in [a, b] {
        if let (Some(segment), Some(length)) = (
            source["straight_span_mm"].as_f64(),
            source["declared_stay_length_mm"].as_f64(),
        ) {
            if segment < length - 1e-6 {
                return Err(CoreError::geometry(
                    "Per un fodero curvo simula le due estremità separatamente, con riferimenti locali.",
                ));
            }
        }
    }
    let axis = vector(&a["inward_axis"])?;
    let delta = sub(vector(&b["origin_mm"])?, vector(&a["origin_mm"])?);
    let span = dot(delta, axis);
    let same_seam = dot(vector(&a["seam_direction"])?, vector(&b["seam_direction"])?);
    let clock = dot(
        vector(&a["quarter_turn_direction"])?,
        vector(&b["quarter_turn_direction"])?,
    );
    if span <= 0.
        || norm(sub(delta, scale(axis, span))) > 1e-6
        || dot(axis, vector(&b["inward_axis"])?) > -1. + 1e-8
        || same_seam < 1. - 1e-8
        || clock.abs() < 1. - 1e-8
    {
        return Err(CoreError::geometry(
            "Le due estremità non condividono asse e cucitura di un tubo diritto.",
        ));
    }
    let start = postprocess(first, profile)?;
    let machine = Machine::read(profile)?;
    let mut end_profile = profile.clone();
    end_profile["x_origin_mm"] = json!(machine.x_origin_mm + f64::from(machine.x_direction) * span);
    end_profile["x_direction"] = json!(-machine.x_direction);
    if clock < 0. {
        end_profile["a_direction"] = json!(-machine.a_direction);
    }
    let end = postprocess(second, &end_profile)?;
    if (start["diameter_mm"].as_f64().unwrap() - end["diameter_mm"].as_f64().unwrap()).abs() > 1e-8
    {
        return Err(CoreError::geometry(
            "Le due estremità devono avere lo stesso diametro esterno.",
        ));
    }
    let first_points = start["points"].as_array().unwrap();
    let last_points = end["points"].as_array().unwrap();
    for (index, point) in first_points.iter().enumerate() {
        let other = &last_points[if clock < 0. {
            last_points.len() - 1 - index
        } else {
            index
        }];
        if point["cut_axial_mm"].as_f64().unwrap() + other["cut_axial_mm"].as_f64().unwrap()
            >= span - 1e-6
        {
            return Err(CoreError::geometry(
                "I due profili si sovrappongono sul tubo.",
            ));
        }
    }
    Ok(json!({
        "scope":"simulation_only", "joint":first["joint"], "end_joint":second["joint"],
        "datum_span_mm":span, "programs":[start,end],
        "limitations":["Due programmi separati con riferimenti X/A comuni.",
            "Verificare serraggio, rotazione, corsa e riposizionamento sull’attrezzaggio reale."]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cutter_envelope_accounts_for_slope_and_wrap() {
        let flat = [[0., 10.], [50., 10.], [100., 10.]];
        assert_eq!(cutter_limit(&flat, 0., 100., 2.), 8.);
        assert_eq!(cutter_limit(&flat, 100., 100., 2.), 8.);
        let ramp = [[0., 0.], [50., 50.], [100., 0.]];
        assert!((cutter_limit(&ramp, 25., 100., 2.) - (25. - 2. * 2_f64.sqrt())).abs() < 1e-10);
    }
}
