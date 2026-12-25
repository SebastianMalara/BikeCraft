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
use std::borrow::Cow;
use std::f64::consts::TAU;

type Point = [f64; 2];

pub(crate) fn pairs(solved: &Value) -> impl Iterator<Item = &Value> {
    solved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["trunnions"].is_object())
}

/// Only the templates combine the two lists. A braze mark has no hole
/// diameter and never goes to a drill schedule or a machine tool.
pub(crate) fn rows(solved: &Value, name: &str, params: &Value) -> Vec<Value> {
    let mut rows = crate::bb_shell::drill_rows(solved);
    let revision = params["template_revision"]
        .as_str()
        .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or("-");
    let project: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " ._-".contains(*c))
        .take(24)
        .collect();
    for m in pairs(solved) {
        for b in m["bosses"].as_array().into_iter().flatten() {
            if !b["developed_mm"].is_array() {
                continue;
            }
            let mut row = b["placement"].clone();
            row["id"] = row["feature_id"].clone();
            row["side"] = b["side"].clone();
            row["developed_mm"] = b["developed_mm"].clone();
            row["flat_deg"] = m["trunnions"]["flat_deg"].clone();

            row["braze"] = json!(format!(
                "{project} / Rev {:.10} / {}",
                revision,
                m["id"].as_str().unwrap_or_default()
            ));
            rows.push(row);
        }
    }
    rows
}

/// A hole or braze mark drawn on a wrap.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct WrapHole {
    pub(crate) id: String,
    pub(crate) braze: Option<String>,
    pub(crate) drive_first: bool,
    pub(crate) head_at_top: bool,
    pub(crate) center: Point,
    /// Closed developed outlines; a hole across the seam is drawn on both sides.
    pub(crate) outlines: Vec<Vec<Point>>,
    pub(crate) radius: f64,
    angle_deg: f64,
    /// Unicode caption for SVG, ASCII caption for PDF and DXF.
    pub(crate) caption: [String; 2],
}

impl WrapHole {
    /// Keep a long ID with its size and angle inside portrait paper,
    /// even for a hole right beside the seam or the top datum.
    pub(crate) fn label(&self, seam: f64) -> Point {
        let width = 2. * self.caption[1].len() as f64;
        let mut x = self.center[0] + self.radius + 2.;
        if x + width >= seam - 1. {
            // Keep the text clear of the bold TOP line on small stays.
            x = if seam + 2. + width <= 165. {
                x.max(seam + 2.)
            } else {
                seam - width - 2.
            };
        }
        let x = x.min(165. - width).max(0.);
        let y = self.center[1] - self.radius - 1.;
        [
            x,
            if y < 4. {
                self.center[1] + self.radius + 4.
            } else {
                y
            },
        ]
    }
    pub(crate) fn sides(&self) -> [&'static str; 2] {
        if self.drive_first {
            ["DRIVE", "LEFT"]
        } else {
            ["LEFT", "DRIVE"]
        }
    }
    pub(crate) fn direction(&self) -> &'static str {
        if self.head_at_top {
            "HT > BB"
        } else {
            "BB > HT"
        }
    }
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
fn caption(row: &Value, ascii: bool, language: Language) -> String {
    if row["braze"].is_string() {
        let side = if row["side"] == "right" { "R" } else { "L" };
        return format!(
            "{side} {:+.1}{}",
            number(&row["flat_deg"]),
            if ascii { " deg" } else { "°" }
        );
    }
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
    if row["length_mm"] != row["width_mm"] {
        if let Some(rotation) = row["slot_angle_deg"].as_f64() {
            let slot = language.choose("asola", "slot", "Langloch", "ranura", "fente", "rasgo");
            text += &format!(" {slot} {rotation:.1}{degree}");
        }
    }
    if let Some(clock) = row["angle_deg"].as_f64() {
        text += &format!(" {clock:.1}{degree}");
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
pub(crate) fn place(
    rows: &[&Value],
    wrap: &Wrap,
    from_start: bool,
    language: Language,
) -> Vec<WrapHole> {
    let mut out = Vec::new();
    for row in rows {
        let (Ok(at), Some((t, top))) = (vector(&row["surface_mm"]), top(row)) else {
            continue;
        };
        // On a bent stay use each hole's own 0° line and distance along
        // the centreline. Projecting it on the first tangent shortens it.
        let (sense, along, y) = if from_start {
            (-1., 1., number(&row["station_mm"]))
        } else {
            if dot(top, wrap.seam) < 0.9999 {
                continue;
            }
            (
                dot(cross(t, top), wrap.side).signum(),
                dot(t, wrap.inward).signum(),
                dot(sub(at, wrap.origin), wrap.inward),
            )
        };
        let perimeter = number(&row["perimeter_mm"]);
        let x = if sense > 0. {
            perimeter
        } else {
            wrap.length - perimeter
        }
        .rem_euclid(wrap.length);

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
        if ring.is_empty() {
            continue;
        }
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
            braze: row["braze"].as_str().map(str::to_owned),
            drive_first: sense > 0.,
            head_at_top: along < 0.,
            id: row["id"].as_str().unwrap_or_default().to_owned(),
            center: [x, y],
            angle_deg: number(&row["angle_deg"]),
            outlines,
            radius,
            caption: [caption(row, false, language), caption(row, true, language)],
        });
    }
    out
}

/// The placed holes as report rows.
pub(crate) fn report(holes: &[WrapHole], braze: bool) -> Value {
    json!(holes
        .iter()
        .filter(|h| h.braze.is_some() == braze)
        .map(
            |h| json!({"id":h.id, "angle_deg":h.angle_deg, "wrap_mm":h.center, "radius_mm":h.radius,
            "spans_seam":h.outlines.len() > 1, "caption":h.caption[0]})
        )
        .collect::<Vec<_>>())
}

/// Syntax only. Host::for_member resolves extra IDs against this frame.
pub(crate) fn valid_host(host: &str) -> bool {
    matches!(
        host,
        "top_tube"
            | "down_tube"
            | "seat_tube"
            | "head_tube"
            | "bb_shell"
            | "chain_left"
            | "chain_drive"
            | "seat_left"
            | "seat_drive"
    ) || crate::topology::valid_member_id(host.strip_prefix("extra_tube_").unwrap_or(host))
}

pub(crate) fn host_name(language: Language, host: &str) -> Cow<'_, str> {
    crate::family_names::numbered_name(host, language as usize)
        .map_or_else(|| Cow::Borrowed(named_host(language, host)), Cow::Owned)
}

fn named_host(language: Language, host: &str) -> &str {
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
            "Tubo sterzo",
            "Head tube",
            "Steuerrohr",
            "Tubo de dirección",
            "Douille de direction",
            "Tubo da direção",
        ),
        "chain_drive" => language.choose(
            "Fodero basso destro",
            "Right chainstay",
            "Rechte Kettenstrebe",
            "Vaina derecha",
            "Base droite",
            "Escora inferior direita",
        ),
        "chain_left" => language.choose(
            "Fodero basso sinistro",
            "Left chainstay",
            "Linke Kettenstrebe",
            "Vaina izquierda",
            "Base gauche",
            "Escora inferior esquerda",
        ),
        "seat_drive" => language.choose(
            "Fodero alto destro",
            "Right seatstay",
            "Rechte Sitzstrebe",
            "Tirante derecho",
            "Hauban droit",
            "Escora superior direita",
        ),
        "seat_left" => language.choose(
            "Fodero alto sinistro",
            "Left seatstay",
            "Linke Sitzstrebe",
            "Tirante izquierdo",
            "Hauban gauche",
            "Escora superior esquerda",
        ),
        "stoker-upper" => language.choose(
            "Orizzontale posteriore",
            "Stoker top tube",
            "Stoker-Oberrohr",
            "Tubo superior trasero",
            "Tube supérieur arrière",
            "Tubo superior traseiro",
        ),
        "timing-boom" => language.choose(
            "Tubo di sincronizzazione",
            "Timing boom",
            "Synchronrohr",
            "Tubo de sincronización",
            "Tube de synchronisation",
            "Tubo de sincronização",
        ),
        "output-arm" => language.choose(
            "Braccio di sterzo",
            "Steering arm",
            "Lenkhebel",
            "Brazo de dirección",
            "Bras de direction",
            "Braço de direção",
        ),
        "steering-rod" => language.choose(
            "Asta di sterzo",
            "Steering rod",
            "Lenkstange",
            "Barra de dirección",
            "Biellette de direction",
            "Barra de direção",
        ),
        "captain-seat" => language.choose(
            "Piantone anteriore",
            "Captain seat tube",
            "Kapitän-Sitzrohr",
            "Tubo de sillín delantero",
            "Tube de selle avant",
            "Tubo do selim dianteiro",
        ),
        "stoker-seat" => language.choose(
            "Piantone posteriore",
            "Stoker seat tube",
            "Stoker-Sitzrohr",
            "Tubo de sillín trasero",
            "Tube de selle arrière",
            "Tubo do selim traseiro",
        ),
        "captain-bb" => language.choose(
            "Movimento anteriore",
            "Captain BB",
            "Vorderes Tretlager",
            "Pedalier delantero",
            "Pédalier avant",
            "Movimento dianteiro",
        ),
        "steering-column" => language.choose(
            "Colonna sterzo",
            "Steering column",
            "Lenksäule",
            "Columna de dirección",
            "Colonne de direction",
            "Coluna de direção",
        ),
        "cargo-spine" => language.choose(
            "Trave di carico",
            "Cargo spine",
            "Lastenträger",
            "Viga de carga",
            "Poutre de charge",
            "Viga de carga",
        ),
        "brace" => language.choose(
            "Rinforzo", "Brace", "Strebe", "Refuerzo", "Renfort", "Reforço",
        ),
        "bb_shell" => language.choose(
            "Scatola movimento",
            "BB shell",
            "Tretlagergehäuse",
            "Caja del pedalier",
            "Boîtier de pédalier",
            "Caixa do pedaleiro",
        ),
        _ => crate::family_names::family_name(host, language as usize)
            .unwrap_or_else(|| host.strip_prefix("extra_tube_").unwrap_or(host)),
    }
}

/// A 1:1 drill-only wrap for a host without a miter template (#230): the
/// datum is the host's start (the seat tube's top end, the end that stays
/// open). With the paper face out, x runs from TOP towards seam × inward.
pub(crate) fn drill_study(
    host: &str,
    rows: &[Value],
    geometry: &Value,
    output: &Options,
) -> CoreResult<Value> {
    if !valid_host(host) {
        return Err(CoreError::validation("Unknown drilling host"));
    }
    let rows: Vec<&Value> = rows.iter().filter(|r| r["host"] == host).collect();
    let first = rows
        .first()
        .ok_or_else(|| CoreError::validation("This host has no holes to drill"))?;
    let (mut t, mut seam) = top(first).ok_or_else(|| CoreError::geometry("Unplaced hole"))?;
    let at = vector(&first["surface_mm"])?;
    let stay = &geometry["rear_triangle"]["stays"][host];
    let tube = geometry["extra_tubes"].as_array().and_then(|rows| {
        rows.iter()
            .find(|row| row["id"] == host.strip_prefix("extra_tube_").unwrap_or(host))
    });
    let start = if let Some(first) = stay["sections"].get(0) {
        t = vector(&first["tangent"])?;
        seam = crate::placement::top(t)?;
        vector(&first["origin_mm"])?
    } else if let Some(tube) = tube {
        vector(&tube["start"])?
    } else {
        sub(at, scale(t, number(&first["station_mm"])))
    };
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
        side: cross(seam, inward),
        length,
    };
    // A tapered or changing section has another wrap length at the hole.
    let (fits, skipped): (Vec<&Value>, Vec<&Value>) = rows
        .iter()
        .partition(|r| (number(&r["perimeter_length_mm"]) - length).abs() <= 0.5);
    let holes = place(&fits, &wrap, datum == "start", output.language);
    let language = output.language;
    let braze = holes.iter().any(|h| h.braze.is_some());
    let label = if braze {
        host_name(language, host).into_owned()
    } else {
        format!(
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
        )
    };
    let template = Template::drill(&label, language, length, datum == "end")
        .with_guides(wrap.side, "", None, false)
        .with_holes(holes.clone())
        .identified(
            output,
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
        "wrap_mm": length, "holes": report(&holes,false),
        "skipped_holes": skipped.iter().map(|r| json!({"id": r["id"], "reason": "wrap_length"})).collect::<Vec<_>>(),
        "template_svg": template.svg(),
        "limitations": ["Hole centres and outlines are developed on the outer wall at the resolved positions; mark and check them on the actual tube."],
    });
    if output.geometry {
        result["template_geometry"] = template.geometry();
    }
    if braze {
        result["placements"] = report(&holes, true);
        result["status"] = json!("placement_wrap");
    }
    if let Some(format) = output.format {
        result["template_export"] =
            template.export(format, &format!("drill-{host}"), "", [diameter; 2]);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_tube_host_has_the_app_name() {
        assert_eq!(host_name(Language::It, "head_tube"), "Tubo sterzo");
        assert_eq!(host_name(Language::Pt, "head_tube"), "Tubo da direção");
        assert_eq!(
            host_name(Language::De, "extra_tube_aggiuntivo-2"),
            "Zusatzrohr 2"
        );
    }
}
