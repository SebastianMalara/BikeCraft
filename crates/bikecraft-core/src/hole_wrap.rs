//! Feature holes on wrap templates (#230): each hole the workshop drills
//! (`bb_shell::drill_rows`) as a centre cross, its developed outline on the
//! wall and a caption with its size, thread and tool angle, in a wrap's
//! coordinates: x around the outline from the wrap's seam in its own
//! quarter-turn sense, y along the member from the wrap's datum.
use crate::family_names::FamilyTubes;
use crate::{
    geometry::{dot, sub},
    interfaces::{cross, scale, vector, Vector},
    miter_exports::{Language, Options, Template},
    CoreError, CoreResult,
};
use serde_json::{json, Value};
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
    crate::family_names::with_ends(&mut rows, solved);
    let revision = params["template_revision"]
        .as_str()
        .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or("-");
    // The whole name: only one too long for a DXF text line (255) is cut, and says so.
    let mut project: String = plain(name).chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
    if project.len() > 180 {
        project.truncate(177);
        project.push_str("...");
    }
    for m in pairs(solved) {
        for b in m["bosses"].as_array().into_iter().flatten() {
            if !b["developed_mm"].is_array() {
                continue;
            }
            let mut row = b["placement"].clone();
            row["id"] = row["feature_id"].clone();
            row["feature"] = m["id"].clone();
            row["side"] = b["side"].clone();
            row["developed_mm"] = b["developed_mm"].clone();
            row["flat_deg"] = m["trunnions"]["flat_deg"].clone();

            row["several_pairs"] = json!(pairs(solved).count() > 1);
            row["braze"] = json!(format!("{project} / Rev {revision:.10}"));
            rows.push(row);
        }
    }
    rows
}

/// A hole or braze mark drawn on a wrap.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct WrapHole {
    pub(crate) id: String,
    /// The hole's number on its tube, printed where its words have no room.
    pub(crate) number: usize,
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
    /// The left and drive sides, in the order they cross the paper.
    pub(crate) fn sides(&self, language: Language) -> [&'static str; 2] {
        let drive = language.choose("DESTRA", "RIGHT", "RECHTS", "DERECHA", "DROITE", "DIREITA");
        let left = language.choose("SINISTRA", "LEFT", "LINKS", "IZQUIERDA", "GAUCHE", "ESQUERDA");
        if self.drive_first {
            [drive, left]
        } else {
            [left, drive]
        }
    }
    /// Which way the wrap reads, with the shared short term for the shell.
    pub(crate) fn direction(&self, language: Language) -> &'static str {
        Self::way(language, self.head_at_top)
    }
    fn way(language: Language, head_at_top: bool) -> &'static str {
        if head_at_top {
            language.choose(
                "Sterzo > MC",
                "HT > BB",
                "Steuerrohr > TL",
                "Dirección > Ped.",
                "Douille > Péd.",
                "Direção > MC",
            )
        } else {
            language.choose(
                "MC > Sterzo",
                "BB > HT",
                "TL > Steuerrohr",
                "Ped. > Dirección",
                "Péd. > Douille",
                "MC > Direção",
            )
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

/// A printed number with the language's decimal mark, never a negative zero.
fn decimal(text: String, language: Language) -> String {
    let text = no_negative_zero(text);
    if matches!(language, Language::En) {
        text
    } else {
        text.replace('.', ",")
    }
}

/// "-0.0" is what a tiny negative rounds to: it is written without its sign.
pub fn no_negative_zero(text: String) -> String {
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|b| matches!(b, b'0' | b'.')) => rest.to_owned(),
        _ => text,
    }
}

/// The fitting a row belongs to, in words; the plain-letter caption drops the
/// accents its fonts lack.
fn name(named: &str, ascii: bool) -> String {
    if !ascii {
        return named.to_owned();
    }
    plain(named)
}

/// Text in plain letters: how the PDF captions, the DXF and file names write
/// what their faces and names cannot hold. A letter with no plain form keeps
/// its number, "[U+4E2D]": none is lost and none reads "?".
pub fn plain(text: &str) -> String {
    // `letters=replacement` groups in one string: the smallest form in the web module.
    const LETTERS: &str = "\
        ÄÁÀÂÃÅĄĂĀ=A äáàâãåąăā=a ÉÈÊËĘĚĒĖ=E éèêëęěēė=e ÍÌÎÏİĪ=I íìîïıī=i ÖÓÒÔÕØŐŌ=O \
        öóòôõøőō=o ÜÚÙÛŰŮŪ=U üúùûűůū=u ÇĆČ=C çćč=c ĎĐÐ=D ďđð=d Ğ=G ğ=g ŁĹĽ=L łĺľ=l ÑŃŇ=N \
        ñńň=n ŘŔ=R řŕ=r ŚŠŞȘ=S śšşș=s ŤŢȚ=T ťţț=t ÝŸ=Y ýÿ=y ŹŻŽ=Z źżž=z Æ=AE æ=ae Œ=OE \
        œ=oe Þ=TH þ=th ßẞ=ss ’‘=' “”«»=\" ·–—−=- ×=x →=> \
        ĈĊ=C ĉċ=c ĜĠĢ=G ĝġģ=g ĤĦ=H ĥħ=h ĨĬ=I ĩĭ=i Ĳ=IJ ĳ=ij Ĵ=J ĵ=j Ķ=K ķĸ=k ĻĿ=L ļŀ=l Ŋ=N ŉŋ=n \
        ŎƠ=O ŏơ=o Ŗ=R ŗ=r Ŝ=S ŝſ=s Ŧ=T ŧ=t ŬƯ=U ŭư=u Ŵ=W ŵ=w Ŷ=Y ŷ=y ½=1/2 ¼=1/4 ¾=3/4 ¹=1 ²=2 ³=3 \
        ª=a º=o µ=u ©=(c) ®=(r) ™=TM €=EUR £=GBP ±=+- ÷=/ …=... •=* ‚=, „=\" ‹›=' ¿=? ¡=! §=S \
        ";
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else if c == '°' {
            out.push_str(" deg");
        } else {
            let found = LETTERS.split(' ').filter_map(|group| group.split_once('=')).find(|(from, _)| from.contains(c));
            match found {
                Some((_, to)) => out.push_str(to),
                // A mark on a letter, or a joiner: the letter itself is kept.
                None if matches!(c, '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}') => {}
                None if c.is_whitespace() => out.push(' '),
                None => out.push_str(&format!("[U+{:04X}]", u32::from(c))),
            }
        }
    }
    out
}

/// Plain letters for a printed sheet. The degree sign stays: the sheet's faces
/// have it, and the DXF writer spells it "deg".
fn printed(text: &str) -> String {
    text.split('°').map(plain).collect::<Vec<_>>().join("°")
}

/// The size, thread and tool angle a hole's caption shows.
fn caption(row: &Value, named: &str, ascii: bool, language: Language) -> String {
    if row["braze"].is_string() {
        let side = short_sides(language)[usize::from(row["side"] == "right")];
        // With more than one pair on the frame, each mark says which.
        let pair = if row["several_pairs"] == true {
            let mount = row["feature"].as_str().unwrap_or_default();
            let mount = crate::family_names::Named::Mount(mount);
            format!("{} {side}", crate::family_names::record_name(language as usize, mount))
        } else {
            side.to_owned()
        };
        return format!(
            "{pair} {}{}",
            decimal(
                format!("{:+.1}", number(&row["flat_deg"])),
                language
            ),
            "°"
        );
    }
    let mut text = name(named, ascii);
    let (diameter, by, angle) = if ascii { ("D", "x", " tool ") } else { ("Ø", "×", " ∠") };
    let degree = "°";
    match row["diameter_mm"].as_f64() {
        Some(d) => text += &format!(" {diameter}{}", decimal(d.to_string(), language)),
        None => {
            text += &format!(
                " {}{by}{}",
                decimal(number(&row["length_mm"]).to_string(), language),
                decimal(number(&row["width_mm"]).to_string(), language)
            )
        }
    }
    if let Some(thread) = row["thread"].as_str() {
        text += &format!(" {}", thread.replace('_', " "));
    }
    if let Some(a) = row["tool_angle_deg"].as_f64().filter(|a| *a > 0.05) {
        text += &format!("{angle}{}{degree}", decimal(format!("{a:.1}"), language));
    }
    if row["length_mm"] != row["width_mm"] {
        if let Some(rotation) = row["slot_angle_deg"].as_f64() {
            let slot = language.choose("asola", "slot", "Langloch", "ranura", "fente", "rasgo");
            text += &format!(" {slot} {}{degree}", decimal(format!("{rotation:.1}"), language));
        }
    }
    if let Some(clock) = row["angle_deg"].as_f64() {
        text += &format!(" {}{degree}", decimal(format!("{clock:.1}"), language));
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

/// Each hole's number: its place among all the holes of its tube, along the
/// tube and then around it. It does not depend on which sheet shows the hole,
/// nor on the size of that sheet.
fn number_on_tube(all: &[Value], row: &Value) -> usize {
    let tube = |r: &Value| r["host"].as_str().map(|h| h.strip_prefix("extra_tube_").unwrap_or(h).to_owned());
    let at = |r: &Value| [number(&r["station_mm"]), number(&r["angle_deg"])];
    let mut same: Vec<&Value> = all.iter().filter(|r| tube(r) == tube(row)).collect();
    same.sort_by(|a, b| {
        let (one, two) = (at(a), at(b));
        one[0].total_cmp(&two[0]).then(one[1].total_cmp(&two[1])).then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
    });
    1 + same.iter().position(|r| std::ptr::eq(*r, row)).unwrap_or(0)
}

/// Place the rows on `wrap`; rows whose seam does not match the wrap's
/// (a host whose top seam differs, such as a near-vertical one) are skipped.
pub(crate) fn place(
    all: &[Value],
    rows: &[&Value],
    wrap: &Wrap,
    from_start: bool,
    language: Language,
) -> Vec<WrapHole> {
    let mut out = Vec::new();
    let names = crate::family_names::row_names(language as usize, rows);
    for (row, named) in rows.iter().zip(&names) {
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
            // The sheet carries both sides, so its header names the mount.
            braze: row["braze"].as_str().map(|mark| {
                let mount = row["feature"].as_str().unwrap_or_default();
                let mount = crate::family_names::Named::Mount(mount);
                let mount = crate::family_names::record_name(language as usize, mount);
                format!("{mark} / {}", plain(&mount))
            }),
            drive_first: sense > 0.,
            head_at_top: along < 0.,
            id: row["id"].as_str().unwrap_or_default().to_owned(),
            number: number_on_tube(all, row),
            center: [x, y],
            angle_deg: number(&row["angle_deg"]),
            outlines,
            radius,
            caption: [caption(row, named, false, language), printed(&caption(row, named, true, language))],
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

/// The short side terms, left then right, as the miter templates print them.
pub(crate) fn short_sides(language: Language) -> [&'static str; 2] {
    [
        language.choose("SX", "LEFT", "LINKS", "IZQ", "GAUCHE", "ESQ"),
        language.choose("DX", "RIGHT", "RECHTS", "DER", "DROITE", "DIR"),
    ]
}

/// The wraps' short words by language number, for the app's drawings: top,
/// bottom bracket, head tube, left, right.
pub fn short_terms(language: usize) -> [&'static str; 5] {
    use Language::*;
    let language = [It, En, De, Es, Fr, Pt][language];
    let shell = Template::drill("", language, 1., false).quarter_top();
    let way = WrapHole::way(language, false);
    let (bb, head) = way.split_once(" > ").unwrap_or((way, way));
    let [left, right] = short_sides(language);
    [shell, bb, head, left, right]
}

/// A host's name on paper: a standard member, a tube a family made, a numbered
/// one, or else the id the person typed.
/// [`host_name`] by language number, for the drawing's tables.
pub fn tube_name(language: usize, tubes: &FamilyTubes, host: &str) -> String {
    use Language::*;
    host_name([It, En, De, Es, Fr, Pt][language], tubes, host)
}

pub(crate) fn host_name(language: Language, tubes: &FamilyTubes, host: &str) -> String {
    let bare = host.strip_prefix("extra_tube_");
    // An added tube may take a standard member's id: it stays its own.
    let added = bare.is_some() || tubes.added(host);
    tubes.distinct(bare.unwrap_or(host), |id| {
        crate::family_names::numbered_name(id, language as usize)
            .unwrap_or_else(|| named_host(language, tubes, id, added).to_owned())
    })
}

fn named_host<'a>(
    language: Language,
    tubes: &FamilyTubes,
    host: &'a str,
    added: bool,
) -> &'a str {
    match if added { "" } else { host } {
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
        "bb_shell" => language.choose(
            "Scatola movimento",
            "BB shell",
            "Tretlagergehäuse",
            "Caja del pedalier",
            "Boîtier de pédalier",
            "Caixa do pedaleiro",
        ),
        _ => tubes
            .made(host)
            .then(|| crate::family_names::family_name(host, language as usize))
            .flatten()
            .unwrap_or(host),
    }
}

/// A 1:1 drill-only wrap for a host without a miter template (#230): the
/// datum is the host's start (the seat tube's top end, the end that stays
/// open). With the paper face out, x runs from TOP towards seam × inward.
pub(crate) fn drill_study(
    host: &str,
    all: &[Value],
    geometry: &Value,
    tubes: &FamilyTubes,
    output: &Options,
) -> CoreResult<Value> {
    if !valid_host(host) {
        return Err(CoreError::validation("Unknown drilling host"));
    }
    let rows: Vec<&Value> = all.iter().filter(|r| r["host"] == host).collect();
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
    let holes = place(all, &fits, &wrap, datum == "start", output.language);
    let language = output.language;
    let braze = holes.iter().any(|h| h.braze.is_some());
    let label = if braze {
        host_name(language, tubes, host)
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
            host_name(language, tubes, host)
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
    let (svg, unavailable) = template.svg_unless_refused(output)?;
    let diameter = length / std::f64::consts::PI;
    let mut result = json!({
        "joint": format!("drill:{host}"), "status": "drill_only",
        "source": {"role": host, "datum": datum, "origin_mm": origin, "inward_axis": inward,
            "seam_direction": seam, "quarter_turn_direction": wrap.side},
        "wrap_mm": length, "holes": report(&holes,false),
        "skipped_holes": skipped.iter().map(|r| json!({"id": r["id"], "reason": "wrap_length"})).collect::<Vec<_>>(),
        "template_svg": svg,
        "limitations": ["Hole centres and outlines are developed on the outer wall at the resolved positions; mark and check them on the actual tube."],
    });
    if let Some(why) = unavailable {
        result["template_unavailable"] = why;
    }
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

    /// R13-04: every writer of plain letters replaces, and never drops.
    #[test]
    fn plain_letters_replace_and_never_drop() {
        assert_eq!(plain("Contrôle Fixação Öse ß"), "Controle Fixacao Ose ss");
        assert_eq!(plain("å æ ø œ ł š č ž ë ï û"), "a ae o oe l s c z e i u");
        assert_eq!(plain("Å Æ Ø Œ Ł Š Č Ž Ë Ï Û"), "A AE O OE L S C Z E I U");
        assert_eq!(plain("a中b"), "a[U+4E2D]b");
        // A hole keeps its tube's number whatever other holes a sheet shows:
        // the second end's wrap holds only the far one.
        let hole = |id: &str, host: &str, station: f64| json!({"id":id,"host":host,"station_mm":station,"angle_deg":0.});
        let all = [hole("far", "extra_tube_x", 320.), hole("other", "down_tube", 10.), hole("near", "x", 55.), hole("same", "x", 55.)];
        assert_eq!([0, 2, 3].map(|i| number_on_tube(&all, &all[i])), [3, 1, 2]);
        for (given, written) in [("-0.0", "0.0"), ("-0", "0"), ("-0.1", "-0.1"), ("-10.0", "-10.0"), ("0.0", "0.0")] {
            assert_eq!(no_negative_zero(given.into()), written);
        }
    }

    /// F-R15-03: no letter of a project name turns into "?".
    #[test]
    fn no_letter_of_a_name_becomes_a_question_mark() {
        assert_eq!(plain("Łódź Ångström Ærø – ČŽŠ ß ñ \"½\""), "Lodz Angstrom AEro - CZS ss n \"1/2\"");
        for code in 0xC0..=0x24F_u32 {
            let c = char::from_u32(code).unwrap();
            assert!(!plain(&c.to_string()).contains('?'), "{c} U+{code:04X}");
        }
        assert_eq!(plain("¼ ¾ ² µ ª º … • € Ħ ŋ ŵ"), "1/4 3/4 2 u a o ... * EUR H n w");
        // What has no plain letter keeps its number; a mark on a letter is dropped.
        assert_eq!(plain("Ω e\u{301} a\u{a0}b"), "[U+03A9] e a b");
        assert!(!plain("👨\u{200d}👩 Ελλάδα Москва").contains('?'));
    }

    #[test]
    fn the_head_tube_host_has_the_app_name() {
        let none = FamilyTubes::default();
        assert_eq!(host_name(Language::It, &none, "head_tube"), "Tubo sterzo");
        assert_eq!(host_name(Language::Pt, &none, "head_tube"), "Tubo da direção");
        assert_eq!(
            host_name(Language::De, &none, "extra_tube_aggiuntivo-2"),
            "Zusatzrohr 2"
        );
    }
}
