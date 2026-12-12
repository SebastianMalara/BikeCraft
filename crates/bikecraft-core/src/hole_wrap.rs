//! Feature holes on wrap templates (#230): each hole the workshop drills
//! (`bb_shell::drill_rows`) as a centre cross, its developed outline on the
//! wall and a caption with its size, thread and tool angle, in a wrap's
//! coordinates: x around the outline from the wrap's seam in its own
//! quarter-turn sense, y along the member from the wrap's datum.
use crate::{
    geometry::{dot, sub},
    interfaces::{cross, scale, vector, Vector},
    miter_exports::{Language, Options, Template},
    CoreError, CoreResult,
};
use serde_json::{json, Value};
use std::f64::consts::TAU;

type Point = [f64; 2];

/// A hole drawn on a wrap.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct WrapHole {
    pub(crate) id: String,
    pub(crate) center: Point,
    /// Closed developed outlines; a hole across the seam is drawn on both sides.
    pub(crate) outlines: Vec<Vec<Point>>,
    pub(crate) radius: f64,
    /// Unicode caption for SVG, ASCII caption for PDF and DXF.
    pub(crate) caption: [String; 2],
}

/// Where a wrap sits on its member: the datum point and inward axis (y),
/// the seam direction (x = 0), the quarter-turn direction and the length
/// around.
pub(crate) struct Wrap {
    pub(crate) origin: Vector,
    pub(crate) inward: Vector,
    pub(crate) seam: Vector,
    pub(crate) side: Vector,
    pub(crate) length: f64,
}

fn rotate(v: Vector, axis: Vector, degrees: f64) -> Vector {
    let (s, c) = degrees.to_radians().sin_cos();
    let k = cross(axis, v);
    let d = dot(axis, v) * (1. - c);
    std::array::from_fn(|i| v[i] * c + k[i] * s + axis[i] * d)
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

/// The size, thread and tool angle a hole's caption shows.
fn caption(row: &Value, ascii: bool) -> String {
    let mut text = row["id"].as_str().unwrap_or_default().to_owned();
    let (diameter, by, angle, degree) = if ascii {
        ("D", "x", " tool ", "deg")
    } else {
        ("Ø", "×", " ∠", "°")
    };
    match row["diameter_mm"].as_f64() {
        Some(d) => text += &format!(" {diameter}{d}"),
        None => {
            text += &format!(
                " {}{by}{}",
                number(&row["length_mm"]),
                number(&row["width_mm"])
            )
        }
    }
    if let Some(thread) = row["thread"].as_str() {
        text += &format!(" {}", thread.replace('_', " "));
    }
    if let Some(a) = row["tool_angle_deg"].as_f64().filter(|a| *a > 0.05) {
        text += &format!("{angle}{a:.1}{degree}");
    }
    text
}

/// The row's wall top: the direction its angle is measured from.
fn top(row: &Value) -> Option<(Vector, Vector)> {
    let (Ok(t), Ok(radial)) = (vector(&row["tangent"]), vector(&row["radial"])) else {
        return None;
    };
    Some((t, rotate(radial, t, -number(&row["angle_deg"]))))
}

/// Place the rows on `wrap`; rows whose seam does not match the wrap's
/// (a host whose top seam differs, such as a near-vertical one) are skipped.
pub(crate) fn place(rows: &[&Value], wrap: &Wrap) -> Vec<WrapHole> {
    let mut out = Vec::new();
    for row in rows {
        let (Ok(at), Some((t, top))) = (vector(&row["surface_mm"]), top(row)) else {
            continue;
        };
        if dot(top, wrap.seam) < 0.9999 {
            continue;
        }
        let sense = dot(cross(t, top), wrap.side).signum();
        let along = dot(t, wrap.inward).signum();
        let perimeter = number(&row["perimeter_mm"]);
        let x = if sense > 0. {
            perimeter
        } else {
            wrap.length - perimeter
        }
        .rem_euclid(wrap.length);
        let y = dot(sub(at, wrap.origin), wrap.inward);
        // Developed [along, around] offsets: a port's opening, a drilled
        // circle on the local round wall for a boss.
        let developed: Vec<Point> = match row["developed_mm"].as_array() {
            Some(points) => points
                .iter()
                .map(|p| [number(&p[0]), number(&p[1])])
                .collect(),
            None => {
                let r = number(&row["diameter_mm"]) / 2.;
                let big = number(&row["perimeter_length_mm"]) / TAU;
                (0..36)
                    .map(|i| {
                        let (s, c) = (TAU * f64::from(i) / 36.).sin_cos();
                        [r * c, big * (r * s / big).clamp(-1., 1.).asin()]
                    })
                    .collect()
            }
        };
        if developed.iter().flatten().any(|v| !v.is_finite()) || !(x + y).is_finite() {
            continue;
        }
        let mut ring: Vec<Point> = developed
            .iter()
            .map(|[a, b]| [x + sense * b, y + along * a])
            .collect();
        ring.push(ring[0]);
        let radius = developed
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(0., f64::max);
        let mut outlines = vec![ring.clone()];
        for shift in [wrap.length, -wrap.length] {
            if ring.iter().any(|p| !(0.0..=wrap.length).contains(&p[0])) {
                let copy: Vec<Point> = ring.iter().map(|p| [p[0] + shift, p[1]]).collect();
                if copy.iter().any(|p| (0.0..=wrap.length).contains(&p[0])) {
                    outlines.push(copy);
                }
            }
        }
        out.push(WrapHole {
            id: row["id"].as_str().unwrap_or_default().to_owned(),
            center: [x, y],
            outlines,
            radius,
            caption: [caption(row, false), caption(row, true)],
        });
    }
    out
}

/// The placed holes as report rows.
pub(crate) fn report(holes: &[WrapHole]) -> Value {
    json!(holes
        .iter()
        .map(
            |h| json!({"id":h.id, "wrap_mm":h.center, "radius_mm":h.radius,
            "spans_seam":h.outlines.len() > 1, "caption":h.caption[0]})
        )
        .collect::<Vec<_>>())
}

const HOSTS: [&str; 5] = [
    "top_tube",
    "down_tube",
    "seat_tube",
    "head_tube",
    "bb_shell",
];

fn host_name(language: Language, host: &str) -> &'static str {
    match host {
        "top_tube" => language.choose(
            "Orizzontale",
            "Top tube",
            "Oberrohr",
            "Tubo superior",
            "Tube supérieur",
            "Tubo superior",
        ),
        "down_tube" => language.choose(
            "Obliquo",
            "Down tube",
            "Unterrohr",
            "Tubo diagonal",
            "Tube diagonal",
            "Tubo diagonal",
        ),
        "seat_tube" => language.choose(
            "Piantone",
            "Seat tube",
            "Sitzrohr",
            "Tubo del sillín",
            "Tube de selle",
            "Tubo do selim",
        ),
        "head_tube" => language.choose(
            "Sterzo",
            "Head tube",
            "Steuerrohr",
            "Tubo de dirección",
            "Douille de direction",
            "Tubo de direção",
        ),
        _ => language.choose(
            "Scatola movimento",
            "BB shell",
            "Tretlagergehäuse",
            "Caja del pedalier",
            "Boîtier de pédalier",
            "Caixa do pedaleiro",
        ),
    }
}

/// A 1:1 drill-only wrap for a host without a miter template (#230): the
/// datum is the host's start (the seat tube's top end, the end that stays
/// open), the seam is the wall top at angle 0 and x runs in the positive
/// angle sense.
pub(crate) fn drill_study(
    host: &str,
    rows: &[Value],
    geometry: &Value,
    output: &Options,
) -> CoreResult<Value> {
    if !HOSTS.contains(&host) {
        return Err(CoreError::validation("Unknown drilling host"));
    }
    let rows: Vec<&Value> = rows.iter().filter(|r| r["host"] == host).collect();
    let first = rows
        .first()
        .ok_or_else(|| CoreError::validation("This host has no holes to drill"))?;
    let (t, seam) = top(first).ok_or_else(|| CoreError::geometry("Unplaced hole"))?;
    let at = vector(&first["surface_mm"])?;
    let start = sub(at, scale(t, number(&first["station_mm"])));
    let (origin, inward, datum) = if host == "seat_tube" {
        (
            vector(&geometry["points"]["seat_top"])?,
            scale(t, -1.),
            "end",
        )
    } else {
        (start, t, "start")
    };
    let length = number(&first["perimeter_length_mm"]);
    let wrap = Wrap {
        origin,
        inward,
        seam,
        side: cross(t, seam),
        length,
    };
    // A tapered or changing section has another wrap length at the hole.
    let (fits, skipped): (Vec<&Value>, Vec<&Value>) = rows
        .iter()
        .partition(|r| (number(&r["perimeter_length_mm"]) - length).abs() <= 0.5);
    let holes = place(&fits, &wrap);
    let language = output.language;
    let label = format!(
        "{} · {}",
        language.choose(
            "Dima di foratura",
            "Drill wrap",
            "Bohrschablone",
            "Plantilla de taladrado",
            "Gabarit de perçage",
            "Molde de furação",
        ),
        host_name(language, host)
    );
    let template = Template::drill(&label, language, length)
        .with_holes(holes.clone())
        .identified(
            &output.project,
            host,
            crate::bench::EndView {
                left_on_right: dot(cross(inward, seam), wrap.side) > 0.,
                ..Default::default()
            },
        );
    let diameter = length / std::f64::consts::PI;
    let mut result = json!({
        "joint": format!("drill:{host}"), "status": "drill_only",
        "source": {"role": host, "datum": datum, "origin_mm": origin, "inward_axis": inward,
            "seam_direction": seam, "quarter_turn_direction": wrap.side},
        "wrap_mm": length, "holes": report(&holes),
        "skipped_holes": skipped.iter().map(|r| json!({"id": r["id"], "reason": "wrap_length"})).collect::<Vec<_>>(),
        "template_svg": template.svg(),
        "limitations": ["Hole centres and outlines are developed on the outer wall at the resolved positions; mark and check them on the actual tube."],
    });
    if output.geometry {
        result["template_geometry"] = template.geometry();
    }
    if let Some(format) = output.format {
        result["template_export"] =
            template.export(format, &format!("drill-{host}"), "", [diameter; 2]);
    }
    Ok(result)
}
