//! Workshop tube drawings. Compiled into the native encoder and the lazy web worker.
use std::fmt::Write;
use std::sync::OnceLock;

use bikecraft_core::{
    assembly,
    bench::{self, EndView},
    bench_profile, documents, geometry, joining,
    models::frame_spec,
    resolved_workshop_members, FamilyTubes, Resources,
};
use serde_json::Value;

use crate::{miter_pack::esc, Sheet};

struct End {
    joint: String,
    /// Depth and height in the end's profile view.
    profile: Vec<[f64; 2]>,
    report: Value,
    view: EndView,
}

impl End {
    fn is_square(&self) -> bool {
        self.joint.is_empty() || self.report["cut_profile"]["kind"] == "square"
    }
}

impl End {
    fn trace(&self, svg: &mut String, x: f64, y: f64, direction: f64, scale: f64) {
        let half = &self.profile[..=self.profile.len() / 2];
        let deepest = self.profile.iter().map(|p| p[0]).fold(0., f64::max);
        let back = x + direction * (deepest + 14.) * scale;
        write!(svg, r##"<path fill="none" stroke="#1c292f" stroke-width=".6" stroke-linejoin="round" data-cope="" d="M {back:.3} {:.3}"##, y - half[0][1] * scale).unwrap();
        for [axial, height] in half {
            write!(
                svg,
                " L {:.3} {:.3}",
                x + direction * axial * scale,
                y - height * scale
            )
            .unwrap();
        }
        write!(
            svg,
            " L {back:.3} {:.3}\"/>",
            y - half.last().unwrap()[1] * scale
        )
        .unwrap();
    }
}

const CODES: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];

fn language_index(language: &str) -> usize {
    CODES.iter().position(|code| *code == language).unwrap_or(1)
}

/// A member's printed name: a numbered or standard one, a family's own where
/// the family made the tube, else the id the person typed.
fn member_label(tubes: &FamilyTubes, id: &str, language: usize) -> String {
    let bare = id.strip_prefix("extra_tube_");
    // The column's workshop role and the tube its family made are one part.
    let id = match id {
        "steering_column" if tubes.made("steering-column") => "steering-column",
        other => other,
    };
    // An added tube may take a standard word as its id: it stays its own.
    let added = bare.is_some() || tubes.added(id);
    tubes.distinct(bare.unwrap_or(id), |id| {
        bikecraft_core::numbered_name(id, language).unwrap_or_else(|| {
            match fixed_label(id, language) {
                fixed if fixed != id && !added => fixed,
                _ => tubes
                    .made(id)
                    .then(|| bikecraft_core::family_name(id, language))
                    .flatten()
                    .unwrap_or(id),
            }
            .to_owned()
        })
    })
}

fn fixed_label(id: &str, language: usize) -> &str {
    let labels = match id {
        "top_tube" => [
            "Tubo orizzontale",
            "Top tube",
            "Oberrohr",
            "Tubo superior",
            "Tube supérieur",
            "Tubo superior",
        ],
        "down_tube" => [
            "Tubo obliquo",
            "Down tube",
            "Unterrohr",
            "Tubo diagonal",
            "Tube diagonal",
            "Tubo diagonal",
        ],
        "seat_tube" => [
            "Piantone",
            "Seat tube",
            "Sitzrohr",
            "Tubo del sillín",
            "Tube de selle",
            "Tubo do selim",
        ],
        "head_tube" => [
            "Tubo sterzo",
            "Head tube",
            "Steuerrohr",
            "Tubo de dirección",
            "Douille de direction",
            "Tubo da direção",
        ],
        "bb" | "bb_shell" => [
            "Movimento centrale",
            "Bottom bracket",
            "Tretlager",
            "Pedalier",
            "Boîtier de pédalier",
            "Movimento pedaleiro",
        ],
        "bb_seat" => [
            "Movimento centrale e piantone",
            "Bottom bracket and seat tube",
            "Tretlager und Sitzrohr",
            "Pedalier y tubo del sillín",
            "Boîtier de pédalier et tube de selle",
            "Movimento pedaleiro e tubo do selim",
        ],
        "chain_left" => [
            "Fodero basso sinistro",
            "Left chainstay",
            "Linke Kettenstrebe",
            "Vaina izquierda",
            "Base gauche",
            "Escora inferior esquerda",
        ],
        "chain_drive" => [
            "Fodero basso destro",
            "Right chainstay",
            "Rechte Kettenstrebe",
            "Vaina derecha",
            "Base droite",
            "Escora inferior direita",
        ],
        "seat_left" => [
            "Fodero alto sinistro",
            "Left seatstay",
            "Linke Sitzstrebe",
            "Tirante izquierdo",
            "Hauban gauche",
            "Escora superior esquerda",
        ],
        "seat_drive" => [
            "Fodero alto destro",
            "Right seatstay",
            "Rechte Sitzstrebe",
            "Tirante derecho",
            "Hauban droit",
            "Escora superior direita",
        ],
        "chain_bridge" => [
            "Ponticello foderi bassi",
            "Chainstay bridge",
            "Kettenstrebenbrücke",
            "Puente de vainas",
            "Pontet de bases",
            "Ponte das escoras inferiores",
        ],
        "seat_bridge" => [
            "Ponticello foderi alti",
            "Seatstay bridge",
            "Sitzstrebenbrücke",
            "Puente de tirantes",
            "Pontet de haubans",
            "Ponte das escoras superiores",
        ],
        "steering_column" => [
            "Colonna sterzo",
            "Steering column",
            "Lenksäule",
            "Columna de dirección",
            "Colonne de direction",
            "Coluna de direção",
        ],
        "dropout" => [
            "Forcellino",
            "Dropout",
            "Ausfallende",
            "Puntera",
            "Patte",
            "Ponteira",
        ],
        "steel" => ["Acciaio", "Steel", "Stahl", "Acero", "Acier", "Aço"],
        "aluminium" => [
            "Alluminio",
            "Aluminium",
            "Aluminium",
            "Aluminio",
            "Aluminium",
            "Alumínio",
        ],
        "titanium" => [
            "Titanio", "Titanium", "Titan", "Titanio", "Titane", "Titânio",
        ],
        "carbon" => [
            "Carbonio", "Carbon", "Carbon", "Carbono", "Carbone", "Carbono",
        ],
        _ => return id,
    };
    labels[language]
}

fn ends(role: &str, frame: &Value, spec: &bikecraft_core::models::FrameSpec) -> Option<[End; 2]> {
    let rear = &frame["rear_triangle"];
    let profile = |id: &str, name: String| {
        let report = bench_profile(spec, frame, id).unwrap_or(Value::Null);
        let source = &report["source"];
        let point = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap_or(0.));
        let origin = point(&source["origin_mm"]);
        let axis = point(&source["inward_axis"]);
        let seam = point(&source["seam_direction"]);
        let sample = |depth: f64, xyz: [f64; 3]| {
            let radial: [f64; 3] = [0, 1, 2].map(|i| xyz[i] - origin[i] - depth * axis[i]);
            let dot = |other: [f64; 3]| radial.iter().zip(other).map(|(a, b)| a * b).sum::<f64>();
            [depth, dot(seam)]
        };
        let profile = if report["status"] == "incomplete" {
            Vec::new()
        } else {
            // The core's curved bridge study already supplies a closed rim.
            // A circular arc transports the radial section around its centre.
            let radius = rear["bridges"][role]["diameter_mm"].as_f64().unwrap_or(0.) / 2.;
            report["samples"]
                .as_array()
                .and_then(|samples| samples.split_last())
                .into_iter()
                .flat_map(|(_, unique)| unique)
                .step_by(6)
                .filter_map(|s| {
                    let outer = &s["outer"];
                    let depth = outer["axial_mm"].as_f64()?;
                    if let Some(angle) = s["section_parameter_deg"].as_f64().map(f64::to_radians) {
                        Some([depth, radius * angle.cos()])
                    } else {
                        Some(sample(depth, point(&outer["point_mm"])))
                    }
                })
                .collect()
        };
        End {
            joint: name,
            profile,
            view: serde_json::from_value(report["end_view"].clone()).unwrap_or_default(),
            report,
        }
    };
    if let Some(id) = role.strip_prefix("extra_tube_") {
        let extra = frame["extra_tubes"].as_array()?.iter().find(|t| {
            t["id"] == id
                && (t["material"].is_string()
                    || (id == "steering-column"
                        && bikecraft_core::member_mass::is_long_john_spec(spec)
                        && spec.member_materials.contains_key("steering_column")))
        })?;
        return Some(["start", "end"].map(|end| {
            let host = extra[format!("{end}_host")].as_str().unwrap_or("—");
            profile(&format!("extra:{id}:{end}"), host.to_owned())
        }));
    }
    let ids = match role {
        "top_tube" if frame["tubes"][role].is_object() => ["top_head", "top_seat"],
        "down_tube" if frame["tubes"][role].is_object() => ["down_head", "down_bb_seat"],
        "seat_tube" => {
            let base = profile("seat_bb", "bb".into());
            if base.profile.is_empty() {
                return None;
            }
            return Some([
                base,
                End {
                    joint: String::new(),
                    profile: Vec::new(),
                    report: Value::Null,
                    view: EndView::default(),
                },
            ]);
        }
        "chain_left" if rear["stays"][role].is_object() => ["chain_left_bb", "chain_left_dropout"],
        "chain_drive" if rear["stays"][role].is_object() => {
            ["chain_drive_bb", "chain_drive_dropout"]
        }
        "seat_left" if rear["stays"][role].is_object() => ["seat_left_dropout", "seat_left_seat"],
        "seat_drive" if rear["stays"][role].is_object() => {
            ["seat_drive_dropout", "seat_drive_seat"]
        }
        "chain_bridge" => ["chain_bridge_drive", "chain_bridge_left"],
        "seat_bridge" => ["seat_bridge_drive", "seat_bridge_left"],
        _ => return None,
    };
    Some(ids.map(|id| {
        let name = match id {
            "top_seat" | "seat_left_seat" | "seat_drive_seat" => "seat_tube",
            "top_head" | "down_head" => "head_tube",
            "down_bb_seat" => "bb_seat",
            "chain_left_bb" | "chain_drive_bb" => "bb",
            "seat_bridge_left" => "seat_left",
            "seat_bridge_drive" => "seat_drive",
            "chain_bridge_left" => "chain_left",
            "chain_bridge_drive" => "chain_drive",
            _ => "dropout",
        };
        profile(id, name.to_owned())
    }))
}

struct StockSize {
    ends: [[f64; 2]; 2],
    wall: [f64; 2],
}

fn section_spec(
    role: &str,
    frame: &Value,
    spec: &bikecraft_core::models::FrameSpec,
) -> Option<StockSize> {
    let resolved = [
        &frame["tubing"][role],
        &frame["rear_triangle"]["stays"][role],
        &frame["rear_triangle"]["bridges"][role],
    ];
    let wall_range = |walls: &[f64]| {
        walls
            .iter()
            .fold([f64::INFINITY, 0_f64], |[min, max], &wall| {
                [min.min(wall), max.max(wall)]
            })
    };
    if let Some(tube) = resolved.into_iter().find(|tube| tube.is_object()) {
        let sections = tube["sections"].as_array()?;
        let section = |index: usize| &sections[index]["section"];
        let dimensions = |value: &Value| {
            let width = value["width_mm"]
                .as_f64()
                .or_else(|| tube["diameter_mm"].as_f64())?;
            let height = value["height_mm"]
                .as_f64()
                .or_else(|| tube["normal_diameter_mm"].as_f64())
                .unwrap_or(width);
            Some([width, height])
        };
        let walls: Vec<_> = (0..sections.len())
            .filter_map(|i| {
                section(i)["wall_mm"]
                    .as_f64()
                    .or_else(|| tube["wall_mm"].as_f64())
            })
            .collect();
        return Some(StockSize {
            ends: [
                dimensions(section(0))?,
                dimensions(section(sections.len() - 1))?,
            ],
            wall: wall_range(&walls),
        });
    }
    let round = |diameter, wall| StockSize {
        ends: [[diameter; 2]; 2],
        wall,
    };
    if let Some(id) = role.strip_prefix("extra_tube_") {
        let tube = frame["extra_tubes"]
            .as_array()?
            .iter()
            .find(|tube| tube["id"] == id)?;
        return Some(round(
            tube["diameter_mm"].as_f64()?,
            [tube["wall_mm"].as_f64()?; 2],
        ));
    }
    if role == "seat_tube" {
        return Some(round(spec.seat_od, [spec.seat_wall; 2]));
    }
    let tube = &frame["tubes"][role];
    let walls: Vec<_> = tube["profile"]
        .as_array()?
        .iter()
        .filter_map(|p| p[1].as_f64())
        .collect();
    Some(round(tube["stock"]["od"].as_f64()?, wall_range(&walls)))
}

fn decimal(n: f64, lang: usize) -> String {
    let v = bikecraft_core::no_negative_zero(format!("{n:.1}"));
    if lang == 1 {
        v
    } else {
        v.replace('.', ",")
    }
}

fn half(n: f64) -> f64 {
    (n * 2.).round() / 2.
}

/// The sheet's words in the order of [`CODES`].
#[derive(Clone, Copy)]
struct CopyText(usize);
impl CopyText {
    fn t(self, words: [&str; 6]) -> &str {
        words[self.0]
    }
    fn mm(self, n: f64) -> String {
        format!("{} mm", decimal(n, self.0))
    }
    fn angle(self, n: f64) -> String {
        let v = decimal(half(n.abs()), self.0);
        format!("{}°", v.trim_end_matches('0').trim_end_matches([',', '.']))
    }
    /// The quarter-line words of the 1:1 wrap: the sheet and the paper on the
    /// tube name the same line.
    fn top(self) -> &'static str {
        ["ALTO", "TOP", "OBEN", "ARRIBA", "HAUT", "CIMA"][self.0]
    }
    fn bottom(self) -> &'static str {
        ["BASSO", "BOTTOM", "UNTEN", "ABAJO", "BAS", "BAIXO"][self.0]
    }
    fn left(self) -> &'static str {
        [
            "SINISTRA",
            "LEFT",
            "LINKS",
            "IZQUIERDA",
            "GAUCHE",
            "ESQUERDA",
        ][self.0]
    }
    fn side(self, value: f64) -> &'static str {
        if value > 0. {
            self.left()
        } else {
            ["DESTRA", "RIGHT", "RECHTS", "DERECHA", "DROITE", "DIREITA"][self.0]
        }
    }
    fn toward(self) -> &'static str {
        ["verso", "toward", "nach", "hacia", "vers", "para"][self.0]
    }
    fn phase(self, n: f64, wrap: f64, relative: bool) -> String {
        let angle = self.angle(n);
        if n.abs() < 0.25 {
            return if relative {
                self.t([
                    "In fase (0°)",
                    "In phase (0°)",
                    "In Phase (0°)",
                    "En fase (0°)",
                    "En phase (0°)",
                    "Em fase (0°)",
                ])
            } else {
                self.t([
                    "Taglio centrato sulla linea ALTO",
                    "Cut centred on the TOP line",
                    "Schnitt mittig auf der OBEN-Linie",
                    "Corte centrado en la línea ARRIBA",
                    "Coupe centrée sur la ligne HAUT",
                    "Corte centrado na linha CIMA",
                ])
            }
            .into();
        }
        let reference = if relative {
            self.t(["dalla 1", "of End 1", "ggü. 1", "del 1", "de la 1", "da 1"])
        } else {
            self.t([
                "da ALTO",
                "of TOP",
                "von OBEN",
                "desde ARRIBA",
                "depuis HAUT",
                "de CIMA",
            ])
        };
        let direction = if half(n.abs()) == 90. {
            self.t([
                "(indifferente)",
                "(either side)",
                "(egal welche Seite)",
                "(cualquier lado)",
                "(sens indifférent)",
                "(qualquer lado)",
            ])
            .into()
        } else {
            format!("{} {}", self.toward(), self.side(n))
        };
        format!(
            "{angle} {direction} {reference} · {}",
            self.mm(half(wrap * n.abs() / 360.))
        )
    }
    fn joining(self, end: &End) -> String {
        let cut = &end.report["cut_profile"];
        let method = self.t(match cut["method"].as_str() {
            Some("tig") => ["TIG", "TIG", "WIG", "TIG", "TIG", "TIG"],
            Some("fillet_brazed") => [
                "Saldobrasatura",
                "Fillet brazed",
                "Hartlöten mit Kehlnaht",
                "Soldadura fuerte en filete",
                "Brasage à congé",
                "Brasagem em filete",
            ],
            Some("lugged_brazed") => [
                "Congiunzione brasata",
                "Brazed lug",
                "Gelötete Muffe",
                "Racor soldado",
                "Raccord brasé",
                "Luva brasada",
            ],
            Some("bonded") => [
                "Incollaggio",
                "Bonded",
                "Geklebt",
                "Pegado",
                "Collé",
                "Colado",
            ],
            Some("sleeved") => [
                "Manicotto",
                "Sleeved",
                "Hülse",
                "Manguito",
                "Manchon",
                "Manga",
            ],
            _ => [
                "Metodo non specificato",
                "Method unspecified",
                "Verfahren nicht angegeben",
                "Método sin especificar",
                "Méthode non précisée",
                "Método não indicado",
            ],
        });
        let gap = cut["gap_mm"].as_f64().unwrap_or_default();
        let value = if gap == 0. {
            self.t([
                "stretto (gioco 0 mm)",
                "tight fit (gap 0 mm)",
                "satt anliegend (Spalt 0 mm)",
                "ajustado (holgura 0 mm)",
                "ajusté (jeu 0 mm)",
                "justo (folga 0 mm)",
            ])
            .to_string()
        } else {
            let n = format!("{gap:.3}");
            let n = n.trim_end_matches('0').trim_end_matches('.');
            let n = if self.0 == 1 {
                n.to_string()
            } else {
                n.replace('.', ",")
            };
            let word = self.t(["gioco", "gap", "Spalt", "holgura", "jeu", "folga"]);
            format!("{word} {n} mm")
        };
        format!("{method} · {value}")
    }
}

/// The face the PDF embeds, parsed once. A browser that has not fetched it yet
/// gets `None` now and the face later.
fn face() -> Option<&'static ttf_parser::Face<'static>> {
    static FACE: OnceLock<ttf_parser::Face<'static>> = OnceLock::new();
    if FACE.get().is_none() {
        let (sans, _) = crate::fonts().ok()?;
        let _ = FACE.set(ttf_parser::Face::parse(sans, 0).ok()?);
    }
    FACE.get()
}

/// Advance in ems. `drawings` refuses to lay a sheet out without the face, so
/// the estimate only stands in for a glyph the face lacks.
fn advance(c: char) -> f64 {
    face()
        .and_then(|face| {
            let advance = face.glyph_hor_advance(face.glyph_index(c)?)?;
            Some(f64::from(advance) / f64::from(face.units_per_em()))
        })
        .unwrap_or(0.65)
}

/// Width in millimetres.
fn measure(value: &str, size: f64) -> f64 {
    value.chars().map(advance).sum::<f64>() * size
}

/// A letter with the accents that sit on it (they have no advance of their own).
fn clusters(mut rest: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        let end = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| advance(*c) > 0.)
            .map_or(rest.len(), |(i, _)| i);
        let (head, tail) = rest.split_at(end);
        rest = tail;
        (!head.is_empty()).then_some(head)
    })
}

fn text(svg: &mut String, x: f64, y: f64, size: f64, value: &str) {
    // DejaVu Sans is distributed as a single face. Stroke key figures too,
    // so the PDF keeps the weight when the renderer lacks a bold face.
    let bold = if size >= 5. {
        r##" font-weight="bold" stroke="#18282b" stroke-width=".14" stroke-linejoin="round""##
    } else {
        ""
    };
    write!(
        svg,
        r#"<text x="{x:.2}" y="{y:.2}" font-size="{size}"{bold}>{}</text>"#,
        esc(value)
    )
    .unwrap();
}

/// Greedy wrap by the real advances; a word wider than the column is split.
fn fit(value: &str, width: f64, size: f64) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in value.split_whitespace() {
        let line = lines.last_mut().expect("never empty");
        let kept = line.len();
        if kept > 0 {
            line.push(' ');
        }
        line.push_str(word);
        if measure(line, size) <= width {
            continue;
        }
        if kept > 0 {
            line.truncate(kept);
            lines.push(String::new());
        }
        for cluster in clusters(word) {
            let line = lines.last_mut().expect("never empty");
            line.push_str(cluster);
            if measure(line, size) > width && line.len() > cluster.len() {
                line.truncate(line.len() - cluster.len());
                lines.push(cluster.to_owned());
            }
        }
    }
    lines.retain(|line| !line.is_empty());
    lines
}

/// The project name in two lines at most, "…" wherever it is cut. `tail`
/// follows it and is always whole.
fn name_lines(name: &str, tail: &str, width: f64, size: f64) -> Vec<String> {
    let name = name.trim();
    if name.is_empty() {
        return fit(tail.trim_start_matches([' ', '·']), width, size);
    }
    // No two lines of any sheet hold 1000 letters: the cap bounds a huge
    // imported name, and reaching it counts as cut.
    let kept: Vec<&str> = clusters(name).take(1000).collect();
    let lines = |n: usize| {
        let head = kept[..n].concat();
        let mark = if head.len() < name.len() { "…" } else { "" };
        fit(&format!("{}{mark}{tail}", head.trim_end()), width, size)
    };
    let (mut fits, mut over) = (0, kept.len() + 1);
    if lines(kept.len()).len() <= 2 {
        fits = kept.len();
    }
    while over - fits > 1 && fits < kept.len() {
        let middle = (fits + over) / 2;
        if lines(middle).len() <= 2 {
            fits = middle;
        } else {
            over = middle;
        }
    }
    lines(fits)
}

fn stack(svg: &mut String, x: f64, y: f64, size: f64, lines: &[String]) -> f64 {
    let mut next = y;
    for line in lines {
        text(svg, x, next, size, line);
        next += size * 1.3;
    }
    next
}

fn lines(svg: &mut String, x: f64, y: f64, width: f64, size: f64, value: &str) -> f64 {
    stack(svg, x, y, size, &fit(value, width, size))
}

fn end_view(svg: &mut String, view: &EndView, x: f64, y: f64, copy: CopyText) {
    for (points, ghost) in view.lines(x, y) {
        crate::miter_pack::path(
            svg,
            &points,
            "#18282b",
            if ghost { 0.35 } else { 0.52 },
            if ghost { "1.5 1" } else { "" },
        );
    }
    text(svg, x - 4.5, y - 11.5, 3.2, copy.top());
    text(
        svg,
        if view.left_on_right {
            x + 11.5
        } else {
            x - 11.5 - measure(copy.left(), 3.2)
        },
        y + 1.,
        3.2,
        copy.left(),
    );
}

struct TubeSheet<'a> {
    project: &'a str,
    member: &'a str,
    tubes: &'a FamilyTubes,
    specification: String,
    row: &'a Value,
    ends: [End; 2],
}

impl TubeSheet<'_> {
    fn end_block(&self, svg: &mut String, copy: CopyText, index: usize, x: f64, width: f64) {
        let end = &self.ends[index];
        let t = |words| copy.t(words);
        let heading = if index == 0 {
            t([
                "3   ESTREMITÀ 1 · TAGLIA PER PRIMA",
                "3   END 1 · CUT FIRST",
                "3   ENDE 1 · ZUERST SCHNEIDEN",
                "3   EXTREMO 1 · CORTAR PRIMERO",
                "3   EXTRÉMITÉ 1 · COUPER EN PREMIER",
                "3   EXTREMIDADE 1 · CORTAR PRIMEIRO",
            ])
        } else if self.row["phase_deg"].is_null() && self.ends.iter().any(End::is_square) {
            // Nothing to phase: the heading must not ask for it.
            t([
                "5   ESTREMITÀ 2 · TAGLIA DOPO",
                "5   END 2 · CUT SECOND",
                "5   ENDE 2 · DANACH",
                "5   EXTREMO 2 · DESPUÉS",
                "5   EXTRÉMITÉ 2 · APRÈS",
                "5   EXTREMIDADE 2 · DEPOIS",
            ])
        } else {
            t([
                "5   ESTREMITÀ 2 · TAGLIA DOPO, IN FASE CON LA 1",
                "5   END 2 · CUT SECOND, PHASE TO END 1",
                "5   ENDE 2 · DANACH, PHASE ZU ENDE 1",
                "5   EXTREMO 2 · DESPUÉS, EN FASE CON EL 1",
                "5   EXTRÉMITÉ 2 · APRÈS, CALÉE SUR LA 1",
                "5   EXTREMIDADE 2 · DEPOIS, EM FASE COM A 1",
            ])
        };
        text(svg, x, 48., 4.4, heading);
        let joint = member_label(self.tubes, &end.joint, copy.0);
        let timing = match end.report["joint"].as_str() {
            Some("down_bb_seat") => t([
                " · Dopo aver montato il piantone",
                " · Cut after the seat tube is fitted",
                " · Erst nach dem Einbau des Sitzrohrs",
                " · Con el tubo del sillín ya montado",
                " · Tube de selle monté",
                " · Tubo do selim montado",
            ]),
            Some("seat_left_seat" | "seat_drive_seat") => t([
                " · Per ultima, dopo i foderi bassi",
                " · Fit last, after the chainstays",
                " · Zuletzt, nach den Kettenstreben",
                " · Al final, después de las vainas",
                " · En dernier, après les bases",
                " · Por último, depois das escoras inferiores",
            ]),
            _ => "",
        };
        let mut y = lines(svg, x, 54., width, 3.6, &format!("{joint}{timing}")) + 1.;
        let cut = &end.report["cut_profile"];
        let square = end.is_square();
        let mut view = end.view;
        if index == 1 {
            view.first_deg = self.ends[0].view.centre_deg;
        }
        if end.profile.is_empty() && !square {
            let reason = if end.joint == "dropout" && end.report.is_null() {
                t([
                    "Non calcolata · verifica la sede del forcellino",
                    "Not computed · check the dropout hood",
                    "Nicht berechnet · Sitz am Ausfallende prüfen",
                    "Sin calcular · comprueba el alojamiento de la puntera",
                    "Non calculé · vérifiez le logement de la patte",
                    "Não calculado · verifique o alojamento da ponteira",
                ])
            } else {
                t([
                    "Non calcolata · profilo incompleto",
                    "Not computed · incomplete profile",
                    "Nicht berechnet · Profil unvollständig",
                    "Sin calcular · perfil incompleto",
                    "Non calculé · profil incomplet",
                    "Não calculado · perfil incompleto",
                ])
            };
            lines(svg, x, y, width, 3.6, reason);
            return;
        }
        if square || cut["kind"] == "partial" {
            let mut s = t([
                "Taglio dritto",
                "Square cut",
                "Gerader Schnitt",
                "Corte recto",
                "Coupe droite",
                "Corte reto",
            ])
            .to_owned();
            if let Some(depth) = cut["depth_mm"].as_f64() {
                let kind = if cut["depth_kind"] == "overlap" {
                    t([
                        "sovrapposizione",
                        "overlap",
                        "Überlappung",
                        "solape",
                        "recouvrement",
                        "sobreposição",
                    ])
                } else {
                    t([
                        "innesto",
                        "socket",
                        "Muffentiefe",
                        "encaje",
                        "emboîtement",
                        "encaixe",
                    ])
                };
                write!(s, " · {kind} {}", copy.mm(depth)).unwrap();
            }
            text(svg, x, y, 5., &s);
            y += 6.;
        }
        if !square {
            let cutters = cut["cutters"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            if cutters.is_empty() {
                text(
                    svg,
                    x,
                    y,
                    3.2,
                    t([
                        "Giunto curvo · usa il profilo 3D",
                        "Curved joint · use the 3D profile",
                        "Gebogener Anschluss · 3D-Profil verwenden",
                        "Unión curva · usa el perfil 3D",
                        "Jonction courbe · utilisez le profil 3D",
                        "Junção curva · use o perfil 3D",
                    ]),
                );
                y += 5.;
            }
            for (i, c) in cutters.iter().enumerate() {
                if c["diameter_basis"] == "socket_square_cut" {
                    continue;
                }
                let angle = half(c["angle_deg"].as_f64().unwrap());
                let setup = &end.report["head_setup"];
                let gap = cut["gap_mm"].as_f64().unwrap_or_default();
                let mut saw = c["outside_diameters_mm"][0].as_f64().unwrap();
                let edges = setup["outer_top"]["target_diameter_mm"]
                    .as_f64()
                    .zip(setup["outer_bottom"]["target_diameter_mm"].as_f64())
                    .filter(|(a, b)| (a - b).abs() > 1e-6);
                if let Some((a, b)) = edges {
                    saw = setup["precut_reference"]["sampled_target_diameter_range_mm"][0]
                        .as_f64()
                        .unwrap_or(a.min(b))
                        + 2. * gap;
                }
                let offset = [
                    c["offset_left_mm"].as_f64().unwrap(),
                    c["offset_top_mm"].as_f64().unwrap(),
                ];
                let offset = if offset[0].hypot(offset[1]) < 0.05 {
                    t(["nessuno", "none", "keiner", "ninguno", "aucun", "nenhum"]).to_string()
                } else {
                    let mut parts = Vec::new();
                    for (n, dir) in [
                        (offset[0], copy.side(offset[0])),
                        (
                            offset[1],
                            if offset[1] > 0. {
                                copy.top()
                            } else {
                                copy.bottom()
                            },
                        ),
                    ] {
                        if n.abs() >= 0.05 {
                            parts.push(format!("{} {} {dir}", copy.mm(n.abs()), copy.toward()));
                        }
                    }
                    parts.join(" · ")
                };
                // What is left to 90°, printed as a sum: no preposition to misread.
                let rest = format!("90° − {} = {}", copy.angle(angle), copy.angle(90. - angle));
                if cutters.len() > 1 {
                    let name = if i == 0 {
                        t([
                            "1  Movimento",
                            "1  BB shell",
                            "1  Tretlager",
                            "1  Pedalier",
                            "1  Pédalier",
                            "1  Pedaleiro",
                        ])
                    } else {
                        t([
                            "2  Piantone",
                            "2  Seat tube",
                            "2  Sitzrohr",
                            "2  Tubo sillín",
                            "2  Tube selle",
                            "2  Tubo selim",
                        ])
                    };
                    text(svg, x, y, 3.3, name);
                    text(svg, x + 30., y, 5., &format!("Ø {}", copy.mm(saw)));
                    text(svg, x + 61., y, 5., &format!("∠ {}", copy.angle(angle)));
                    text(svg, x + 82., y, 3.2, &rest);
                    y += 4.5;
                } else {
                    text(
                        svg,
                        x,
                        y,
                        3.4,
                        t([
                            "Angolo fra i tubi",
                            "Angle between tubes",
                            "Winkel der Rohre",
                            "Ángulo entre tubos",
                            "Angle entre tubes",
                            "Ângulo entre tubos",
                        ]),
                    );
                    text(svg, x + 40., y, 5., &copy.angle(angle));
                    text(svg, x + 60., y, 3.4, &rest);
                    y += 6.;
                    let saw_word = t([
                        "Sega a tazza",
                        "Hole saw",
                        "Lochsäge",
                        "Sierra de corona",
                        "Scie cloche",
                        "Serra craniana",
                    ]);
                    text(svg, x, y, 3.4, saw_word);
                    text(svg, x + 40., y, 5., &format!("Ø {}", copy.mm(saw)));
                    text(
                        svg,
                        x + 72.,
                        y,
                        3.2,
                        t([
                            "o più piccola, poi lima",
                            "or smaller, then file",
                            "oder kleiner, dann feilen",
                            "o menor, y limar",
                            "ou moins, puis limer",
                            "ou menor, e limar",
                        ]),
                    );
                    y += 5.;
                }
                if let Some((a, b)) = edges {
                    text(
                        svg,
                        x,
                        y,
                        3.2,
                        &format!(
                            "{} Ø {} · {} Ø {}",
                            copy.top(),
                            copy.mm(a),
                            copy.bottom(),
                            copy.mm(b)
                        ),
                    );
                    y += 4.4;
                }
                y = lines(
                    svg,
                    x,
                    y,
                    width,
                    3.2,
                    &format!(
                        "{}  {offset}",
                        t([
                            "Disassamento",
                            "Offset",
                            "Versatz",
                            "Descentrado",
                            "Décalage",
                            "Desvio",
                        ])
                    ),
                ) + 1.;
            }
            if cutters.len() > 1 {
                text(
                    svg,
                    x,
                    y,
                    3.2,
                    t([
                        "Seghe a tazza in ordine · uguali o più piccole, poi lima",
                        "Hole saws in order · these sizes or smaller, then file",
                        "Lochsägen der Reihe nach · so groß oder kleiner, dann feilen",
                        "Coronas en orden · iguales o menores, y limar",
                        "Scies cloches dans l’ordre · égales ou moins, puis limer",
                        "Serras cranianas por ordem · iguais ou menores, e limar",
                    ]),
                );
                y += 4.;
            }
        }
        if !end.joint.is_empty() {
            text(svg, x, y, 3.2, &copy.joining(end));
            y += 4.7;
        }
        let wrap = end.report["wrap_mm"].as_f64().unwrap_or_default();
        if let Some(a) = view.centre_deg {
            let s = copy.phase(a, wrap, false);
            let centre = if a.abs() >= 0.25 {
                let word = t([
                    "Taglio centrato",
                    "Cut centred",
                    "Schnittmitte",
                    "Corte centrado",
                    "Coupe centrée",
                    "Corte centrado",
                ]);
                format!("{word} {s}")
            } else {
                s
            };
            text(svg, x, y, 3.2, &centre);
            y += 5.5;
        }
        if index == 1 {
            if let Some(delta) = self.row["phase_deg"].as_f64() {
                let phase = format!(
                    "{}  {}",
                    t(["FASE", "PHASE", "PHASE", "FASE", "PHASE", "FASE"]),
                    copy.phase(delta, wrap, true)
                );
                // One line where it can: a second one pushes into the diagram.
                // Never under the 4 mm of a number read at the bench.
                let size = (5. * width / measure(&phase, 5.)).clamp(4., 5.);
                y = lines(svg, x, y, width, size, &phase);
            } else {
                text(
                    svg,
                    x,
                    y,
                    3.2,
                    if self.ends.iter().any(End::is_square) {
                        t([
                            "Fase non necessaria · meno di due sgolature",
                            "Phase not needed · fewer than two copes",
                            "Keine Phase nötig · weniger als zwei Ausklinkungen",
                            "Fase no necesaria · menos de dos entallados",
                            "Phase inutile · moins de deux grugeages",
                            "Fase desnecessária · menos de dois entalhes",
                        ])
                    } else {
                        t([
                            "Fase non calcolata · manca un profilo",
                            "Phase not computed · missing profile",
                            "Phase nicht berechnet · ein Profil fehlt",
                            "Fase sin calcular · falta un perfil",
                            "Phase non calculée · il manque un profil",
                            "Fase não calculada · falta um perfil",
                        ])
                    },
                );
                y += 4.5;
            }
        }
        if view.asymmetric {
            lines(
                svg,
                x,
                y,
                width,
                3.2,
                t([
                    "Taglio asimmetrico · allinea la dima ad ALTO. Fase indicativa.",
                    "Asymmetric cut · align wrap to TOP. Phase is a guide only.",
                    "Asymmetrisch · Schablone an OBEN ausrichten. Phase nur Richtwert.",
                    "Corte asimétrico · alinea la plantilla con ARRIBA. Fase orientativa.",
                    "Coupe asymétrique · alignez le gabarit sur HAUT. Phase indicative.",
                    "Corte assimétrico · alinhe o molde com a linha CIMA. Fase indicativa.",
                ]),
            );
        }
        let cy = 117.;
        if square {
            write!(svg,r##"<path d="M{x} {} h35 v16 h-35 Z" fill="none" stroke="#18282b" stroke-width=".45"/>"##,cy-8.).unwrap();
        } else {
            let max = end
                .profile
                .iter()
                .fold([0_f64; 2], |[a, h], p| [a.max(p[0]), h.max(p[1].abs())]);
            let scale = (35. / (max[0] + 14.)).min(10. / max[1].max(1.));
            if index == 0 {
                end.trace(svg, x + 17., cy, 1., scale)
            } else {
                end.trace(svg, x + 49., cy, -1., scale)
            }
        }

        end_view(svg, &view, x + width - 32., cy, copy);

        text(
            svg,
            x,
            131.,
            3.2,
            t([
                "Solo forma · NON IN SCALA",
                "Shape only · NOT TO SCALE",
                "Nur Form · OHNE MASSSTAB",
                "Solo forma · SIN ESCALA",
                "Forme seule · HORS ÉCHELLE",
                "Só a forma · SEM ESCALA",
            ]),
        );
        let seen = t([
            "Vista dentro questa estremità",
            "Seen looking into this end",
            "Blick in dieses Rohrende",
            "Visto mirando dentro de este extremo",
            "Vu en regardant dans cette extrémité",
            "Visto olhando para dentro desta extremidade",
        ]);
        let left = x + width - measure(seen, 3.2).max(64.);
        text(svg, left, 131., 3.2, seen);
    }

    fn butts(&self, svg: &mut String, copy: CopyText, x: f64, width: f64) {
        let [a, b] = self.ends.each_ref().map(|end| bench::butt(&end.report));
        let Some([w1, l1]) = a else { return };
        let [w2, l2] = b.unwrap_or_default();
        let t = |words| copy.t(words);
        // "wall × length mm": the unit once per pair, so six languages fit.
        let pair = |w, l| format!("{} × {}", decimal(w, copy.0), copy.mm(l));
        let word = t([
            "Rinforzi",
            "Butts",
            "Verstärk.",
            "Refuerzos",
            "Renforts",
            "Reforços",
        ]);
        let mut info = format!("{word} · 1: {}", pair(w1, l1));
        if b.is_some() {
            write!(info, " · 2: {}", pair(w2, l2)).unwrap();
        }
        text(svg, x, 26., 3.2, &info);
        let mut warnings = Vec::new();
        for d in self.row["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["code"] == "butt_short")
        {
            if let Some(short) = d["shortfall_mm"].as_f64() {
                let end = bench::order(d["joint"].as_str().unwrap_or_default()).1;
                warnings.push((end, format!("{end}: {}", copy.mm(short))));
            }
        }
        if !warnings.is_empty() {
            // The cut list may report end 2 first; a reader expects 1, then 2.
            warnings.sort_by_key(|(end, _)| *end);
            let warnings: Vec<String> = warnings.into_iter().map(|(_, text)| text).collect();
            write!(svg,r##"<rect x="{x}" y="28" width="{width}" height="10" stroke="#18282b" stroke-width=".6" fill="none"/>"##).unwrap();
            let label = t([
                "RINFORZO CORTO",
                "BUTT SHORT",
                "VERSTÄRK. ZU KURZ",
                "REFUERZO CORTO",
                "RENFORT TROP COURT",
                "REFORÇO CURTO",
            ]);
            let ends = warnings.join(" · ");
            let whole = format!("{label} · {ends}");
            // A safety warning takes a second line before it takes small print.
            if measure(&whole, 3.6) <= width - 4. {
                text(svg, x + 2., 34., 3.6, &whole);
            } else {
                text(svg, x + 2., 32., 3.6, label);
                text(svg, x + 2., 36.5, 3.6, &ends);
            }
        } else if a.is_some() && b.is_some() {
            let trim = if (l1 - l2).abs() < 0.05 {
                t([
                    "Accorcia da entrambe le estremità",
                    "Trim equally from both ends",
                    "An beiden Enden gleich viel kürzen",
                    "Recorta igual en ambos extremos",
                    "Recoupez autant aux deux extrémités",
                    "Corte o mesmo nas duas extremidades",
                ])
                .to_owned()
            } else {
                t([
                    "Accorcia dall’estremità {n} · rinforzo lungo",
                    "Trim from End {n} · long butt",
                    "Von Ende {n} kürzen · lange Verstärkung",
                    "Recorta desde el extremo {n} · refuerzo largo",
                    "Recoupez côté extrémité {n} · renfort long",
                    "Corte pela extremidade {n} · reforço longo",
                ])
                .replace("{n}", if l1 > l2 { "1" } else { "2" })
            };
            text(svg, x, 33., 3.6, &trim);
        }
    }

    fn page(self, lang: usize, page_mm: [f32; 2], stamp: &str) -> Sheet {
        let copy = CopyText(lang);
        let t = |words| copy.t(words);
        let [w, h] = page_mm.map(f64::from);
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="white"/><g fill="#18282b" font-family="DejaVu Sans">"##
        );
        let x = 17.;
        let mid = w / 2.;
        let width = mid - 21.;
        write!(svg,r##"<path d="M{x} 40 H{} M{mid} 40 V134 M{x} 134 H{} M{x} 161 H{}" fill="none" stroke="#667477" stroke-width=".34"/>"##,w-12.,w-12.,w-12.).unwrap();
        let name = member_label(self.tubes, self.member, lang).to_uppercase();
        // The project name starts at mid + 43: only a long tube id reaches it.
        let size = (7.1 * (mid + 24.) / measure(&name, 7.1)).min(7.1);
        text(&mut svg, x, 14., size, &name);
        let name = name_lines(self.project, "", mid - 55., 3.2);
        stack(&mut svg, mid + 43., 11., 3.2, &name);
        text(&mut svg, mid + 43., 21., 3.2, stamp);
        lines(&mut svg, x, 21., mid + 30., 3.6, &self.specification);
        self.butts(&mut svg, copy, mid + 35., mid - 47.);
        let lengths = &self.row["lengths"];
        let missing = if self.row["developed_length_mm"]
            .as_f64()
            .zip(self.row["center_to_center_mm"].as_f64())
            .is_some_and(|(a, b)| a - b > 0.001)
        {
            t([
                "Non calcolata · tubo curvo, verifica in maschera",
                "Not computed · bent tube, check in jig",
                "Nicht berechnet · gebogenes Rohr, in der Lehre prüfen",
                "Sin calcular · tubo curvado, comprueba en el útil",
                "Non calculé · tube cintré, vérifiez au montage",
                "Não calculado · tubo curvo, verifique no gabarito",
            ])
        } else {
            t([
                "Non calcolata · profilo incompleto nella lista di taglio",
                "Not computed · incomplete profile in cut list",
                "Nicht berechnet · Profil in der Zuschnittliste unvollständig",
                "Sin calcular · perfil incompleto en la lista de corte",
                "Non calculé · profil incomplet dans la liste de coupe",
                "Não calculado · perfil incompleto na lista de corte",
            ])
        };
        text(
            &mut svg,
            x,
            30.,
            4.,
            t([
                "1   TAGLIO GREZZO",
                "1   ROUGH CUT",
                "1   ROHZUSCHNITT",
                "1   CORTE BRUTO",
                "1   DÉBIT BRUT",
                "1   CORTE BRUTO",
            ]),
        );
        if let (Some(rough), Some(cut), Some(allowance)) = (
            lengths["rough_cut_mm"].as_f64(),
            lengths["cut_mm"].as_f64(),
            lengths["filing_allowance_mm"].as_f64(),
        ) {
            text(&mut svg, x + 42., 30., 5., &format!("{rough:.0} mm"));
            let extra = if allowance == 10. {
                "2 × 5 mm".to_owned()
            } else {
                copy.mm(allowance)
            };
            text(
                &mut svg,
                x + 69.,
                30.,
                3.6,
                &format!(
                    "{} {} + {extra} {}",
                    t([
                        "Punta-punta",
                        "Tip to tip",
                        "Spitzenmaß",
                        "Punta a punta",
                        "Pointe à pointe",
                        "Ponta a ponta",
                    ]),
                    copy.mm(cut),
                    t([
                        "da limare",
                        "to file",
                        "Feilmaß",
                        "a limar",
                        "à limer",
                        "a limar"
                    ])
                ),
            );
        } else {
            text(&mut svg, x + 42., 30., 3.6, missing);
        }
        text(
            &mut svg,
            x,
            37.,
            3.6,
            t([
                "2   TRACCIA una linea ALTO dritta lungo tutto il tubo, fino alle due estremità",
                "2   SCRIBE one straight TOP line along the whole tube, both ends",
                "2   REISS eine gerade OBEN-Linie über das ganze Rohr an, bis zu beiden Enden",
                "2   TRAZA una línea ARRIBA recta en todo el tubo, hasta los dos extremos",
                "2   TRACEZ une ligne HAUT droite sur tout le tube, jusqu’aux deux extrémités",
                "2   TRACE uma linha CIMA reta em todo o tubo, até às duas extremidades",
            ]),
        );
        for i in 0..2 {
            self.end_block(&mut svg, copy, i, x + i as f64 * (mid - 11.), width);
        }
        text(
            &mut svg,
            x,
            139.,
            3.6,
            t([
                "4   SEGNA L’ESTREMITÀ 2 · misura dall’estremità 1, sull’esterno del tubo",
                "4   MARK END 2 · measure from End 1, on the outside of the tube",
                "4   ENDE 2 ANZEICHNEN · ab Ende 1 außen am Rohr messen",
                "4   MARCA EL EXTREMO 2 · mide desde el extremo 1, por fuera del tubo",
                "4   TRACEZ L’EXTRÉMITÉ 2 · mesurez depuis l’extrémité 1, à l’extérieur du tube",
                "4   MARQUE A EXTREMIDADE 2 · meça desde a extremidade 1, por fora do tubo",
            ]),
        );
        let left = mid - 60.;
        let right = mid + 60.;
        // A square end is drawn straight, a coped one with its notch.
        let [first, second] = [0, 1].map(|i| self.ends[i].is_square());
        let near = if first { "v-5" } else { "q6 -2 0 -5" };
        let far = if second { "v5" } else { "q-6 2 0 5" };
        write!(svg,r##"<path d="M{left} 148 H{right} {far} H{left} {near} Z M{left} 143 v16 M{right} 143 v16" stroke="#18282b" stroke-width=".35" fill="none"/>"##).unwrap();
        for (i, y, label) in [
            (
                0,
                145.,
                t([
                    "Lungo la linea ALTO",
                    "Along TOP line",
                    "Auf der OBEN-Linie",
                    "En la línea ARRIBA",
                    "Sur la ligne HAUT",
                    "Na linha CIMA",
                ]),
            ),
            (
                1,
                157.,
                t([
                    "Lungo la linea BASSO",
                    "Along BOTTOM line",
                    "Auf der UNTEN-Linie",
                    "En la línea ABAJO",
                    "Sur la ligne BAS",
                    "Na linha BAIXO",
                ]),
            ),
        ] {
            write!(svg,r##"<path d="M{left} {y} h26 m68 0 h26 m-3 -1 l3 1 -3 1 M{left} {y} l3 -1 m-3 1 l3 1" stroke="#18282b" fill="none" stroke-width=".3"/>"##).unwrap();
            if let Some(n) = self.row["outer_edges_mm"][i].as_f64() {
                text(&mut svg, mid - 32., y + 1.4, 3.2, label);
                text(&mut svg, mid + 7., y + 1.4, 5., &copy.mm(n));
            } else {
                text(
                    &mut svg,
                    mid - 32.,
                    y + 1.2,
                    3.2,
                    t([
                        "Quota assente · verifica in maschera",
                        "No edge span · check in jig",
                        "Kein Kantenmaß · in der Lehre prüfen",
                        "Sin cota · comprueba en el útil",
                        "Pas de cote · vérifiez au montage",
                        "Sem cota · verifique no gabarito",
                    ]),
                );
            }
        }
        text(&mut svg, left - 7., 152., 4., "1");
        text(&mut svg, right + 4., 152., 4., "2");
        let cc = self.row["center_to_center_mm"]
            .as_f64()
            .map(|n| copy.mm(n))
            .unwrap_or_else(|| missing.into());
        // Two lines: with a reason in place of the length, one is too long.
        let check = format!(
            "{}  {cc}",
            t([
                "6   CONTROLLO IN MASCHERA · Centro-centro",
                "6   CHECK IN THE JIG · Centre to centre",
                "6   IN DER LEHRE PRÜFEN · Mitte–Mitte",
                "6   COMPRUEBA EN EL ÚTIL · Entre centros",
                "6   CONTRÔLE AU MONTAGE · Entre centres",
                "6   VERIFIQUE NO GABARITO · Centro a centro",
            ])
        );
        text(&mut svg, x, 164.8, 3.8, &check);
        let note = t([
            "(dal disegno, non si misura sul tubo)",
            "(frame drawing, not on the tube)",
            "(aus der Zeichnung, nicht am Rohr messen)",
            "(del plano, no se mide en el tubo)",
            "(du plan, ne se mesure pas sur le tube)",
            "(do desenho, não se mede no tubo)",
        ]);
        text(&mut svg, x, 169., 3.2, note);
        for (i, value) in [
            t([
                "Le dime includono già la fase. Usa la stessa linea ALTO per entrambe. Il valore di fase serve solo per regolare l’attrezzo.",
                "The wraps already include the phase. Use the same TOP line at both ends. Use phase only to set a fixture or notcher.",
                "Die Schablonen enthalten die Phase schon. Nutze an beiden Enden dieselbe OBEN-Linie. Die Phase dient nur zum Einstellen der Vorrichtung.",
                "Las plantillas ya incluyen la fase. Usa la misma línea ARRIBA en ambos extremos. La fase solo sirve para ajustar el útil o la entalladora.",
                "Les gabarits incluent déjà la phase. Prenez la même ligne HAUT aux deux extrémités. La phase sert seulement à régler le montage ou la grugeuse.",
                "Os moldes já incluem a fase. Use a mesma linha CIMA nas duas extremidades. A fase serve só para regular o dispositivo ou a entalhadora.",
            ]),
            t([
                "Sagome e schema NON IN SCALA. Taglia dalla dima 1:1 o da queste quote. Verifica l’accoppiamento sul tubo.",
                "Shapes and diagram NOT TO SCALE. Cut from the 1:1 wrap or these numbers. Check fit on the tube.",
                "Formen und Schema NICHT MASSSTÄBLICH. Nach der 1:1-Schablone oder diesen Maßen schneiden. Passung am Rohr prüfen.",
                "Formas y esquema SIN ESCALA. Corta con la plantilla 1:1 o con estas cotas. Comprueba el ajuste en el tubo.",
                "Formes et schéma HORS ÉCHELLE. Coupez d’après le gabarit 1:1 ou ces cotes. Vérifiez l’ajustement sur le tube.",
                "Formas e esquema SEM ESCALA. Corte pelo molde 1:1 ou por estas cotas. Verifique o ajuste no tubo.",
            ]),
            t([
                "Lima fino alla linea più vicina al corpo del tubo, punto per punto (sulla dima 1:1: continua = parete esterna, tratteggiata = parete interna).",
                "File to whichever line is closer to the tube body at each point (on the 1:1 wrap: solid = outside wall, dashed = inside wall).",
                "Bis zur Linie feilen, die näher am Rohrkörper liegt, Punkt für Punkt (auf der 1:1-Schablone: durchgezogen = Außenwand, gestrichelt = Innenwand).",
                "Lima hasta la línea más cercana al cuerpo del tubo, punto por punto (en la plantilla 1:1: continua = pared exterior, discontinua = pared interior).",
                "Limez jusqu’à la ligne la plus proche du corps du tube, point par point (sur le gabarit 1:1 : continu = paroi extérieure, tirets = intérieure).",
                "Lime até à linha mais próxima do corpo do tubo, ponto a ponto (no molde 1:1: contínua = parede exterior, tracejada = parede interior).",
            ]),
        ]
        .iter()
        .enumerate()
        {
            text(&mut svg, x, 173. + 5. * i as f64, 3.2, value);
        }
        let ruler = h - 14.;
        write!(svg,r##"<path id="shop-100mm" d="M12 {ruler} h100 m-100 -2 v4 m100 -4 v4 M12 {ruler} v-100 h2 h-4" fill="none" stroke="#18282b" stroke-width=".4"/><rect x="8" y="{}" width="{}" height="18" fill="none" stroke="#667477" stroke-width=".3"/>"##,h-25.,w-16.).unwrap();
        text(
            &mut svg,
            17.,
            h - 19.,
            3.2,
            t([
                "100 mm × 100 mm · misura entrambi gli assi prima di tagliare",
                "100 mm × 100 mm · measure both axes before cutting",
                "100 × 100 mm · vor dem Schneiden beide Achsen messen",
                "100 × 100 mm · mide los dos ejes antes de cortar",
                "100 × 100 mm · mesurez les deux axes avant de couper",
                "100 × 100 mm · meça os dois eixos antes de cortar",
            ]),
        );
        text(
            &mut svg,
            125.,
            h - 19.,
            3.2,
            t([
                "Stampa al 100% / Dimensioni effettive · Non adattare",
                "Print at 100% / Actual size · Turn off Fit to page",
                "100 % drucken / Originalgröße · Nicht anpassen",
                "Imprimir al 100 % / Tamaño real · Sin ajustar",
                "Imprimer à 100 % / Taille réelle · Sans ajuster",
                "Imprimir a 100 % / Tamanho real · Sem ajustar",
            ]),
        );
        let tail = format!(" · {stamp}");
        let footer = name_lines(self.project, &tail, w - 140., 3.2);
        stack(&mut svg, 125., h - 14., 3.2, &footer);
        svg.push_str("<!--page-->");
        svg.push_str("</g></svg>");
        Sheet { svg, page_mm }
    }
}

/// One workshop drawing per coped tube. The combined template export can insert
/// these pages directly after its contents page, using the same physical paper.
pub fn sheets(
    document: &Value,
    resources: &Resources,
    language: &str,
    page_mm: [f32; 2],
    only: Option<&str>,
    date: &str,
) -> Result<Vec<Sheet>, String> {
    let mut output = drawings(
        document,
        resources,
        language,
        page_mm,
        only,
        &bench::stamp(document, date),
    )?;
    let total = output.len();
    for (i, sheet) in output.iter_mut().enumerate() {
        number(sheet, language, i + 1, total);
    }
    Ok(output)
}

pub(crate) fn number(sheet: &mut Sheet, language: &str, page: usize, total: usize) {
    let label = crate::miter_pack::page_label(CODES[language_index(language)], page, total);
    let mut footer = String::new();
    let w = f64::from(sheet.page_mm[0]) - 51.;
    text(
        &mut footer,
        w,
        f64::from(sheet.page_mm[1]) - 19.,
        3.2,
        &label,
    );
    sheet.svg = sheet.svg.replace("<!--page-->", &footer);
}

pub(crate) fn drawings(
    document: &Value,
    resources: &Resources,
    language: &str,
    page_mm: [f32; 2],
    only: Option<&str>,
    stamp: &str,
) -> Result<Vec<Sheet>, String> {
    // Every line is placed by the widths of this face: no face, no sheet.
    if face().is_none() {
        crate::fonts()?;
        return Err("I font del disegno non si leggono.".into());
    }
    let input = if document["assembly_version"].is_null() {
        documents::load_document(document).map(|d| d["geometry"].clone())
    } else {
        assembly::effective_geometry(document)
    }
    .map_err(|error| error.message)?;
    let spec = frame_spec(&input).map_err(|error| error.message)?;
    let tubes = FamilyTubes::of(&input, &document["special_frame"]);
    let frame = geometry::solve(&spec, resources).map_err(|error| error.message)?;
    let mut rows = resolved_workshop_members(&spec, &frame).map_err(|error| error.message)?;
    let lang = language_index(language);
    let page_mm = [page_mm[0].max(page_mm[1]), page_mm[0].min(page_mm[1])];
    if let Some(rows) = rows.as_array_mut() {
        rows.sort_by_key(|row| {
            bench::order(row["cuts"][0]["joint"].as_str().unwrap_or_default()).0
        });
    }
    let mut output = Vec::new();
    for row in rows.as_array().into_iter().flatten() {
        let id = row["id"].as_str().unwrap_or_default();
        if only.is_some_and(|selected| selected != id) {
            continue;
        }
        let role = bikecraft_core::member_mass::member_role_id_for(&spec, id);
        let Some(ends) = ends(id, &frame, &spec).or_else(|| ends(role, &frame, &spec)) else {
            continue;
        };
        let Some(StockSize {
            ends: [first, last],
            wall: [thin, thick],
        }) = section_spec(id, &frame, &spec).or_else(|| section_spec(role, &frame, &spec))
        else {
            continue;
        };
        let stock = row["stock"]["code"]
            .as_str()
            .map(bikecraft_core::parts::label);
        let chosen = spec.member_materials.contains_key(role);
        let material = if chosen {
            joining::effective_member_material(&spec, role, resources)
        } else {
            joining::material(&spec, role, resources)
        }
        .map_or_else(
            || {
                [
                    "Materiale non specificato",
                    "Material unspecified",
                    "Werkstoff nicht angegeben",
                    "Material sin especificar",
                    "Matériau non précisé",
                    "Material não indicado",
                ][lang]
            },
            |material| fixed_label(material, lang),
        );
        let size = |[width, height]: [f64; 2]| {
            if (width - height).abs() < 1e-6 {
                format!("Ø {}", decimal(width, lang))
            } else {
                format!("{} × {}", decimal(width, lang), decimal(height, lang))
            }
        };
        let head = size(first);
        let tail = size(last);
        let section = if head == tail {
            head
        } else {
            format!("{head} → {tail}")
        };
        let wall = if (thin - thick).abs() < 1e-6 {
            decimal(thin, lang)
        } else {
            format!("{}–{}", decimal(thin, lang), decimal(thick, lang))
        };
        let mut specification = format!("{section} × {wall} mm · {material}");
        if let Some(stock) = stock.filter(|stock| *stock != "DECLARED" && *stock != material) {
            write!(specification, " · {stock}").unwrap();
        }
        let info = bikecraft_core::member_mass::member_material_info(&spec, role, resources);
        if info.conflict {
            let chosen = info.chosen.map_or("—", |m| {
                fixed_label(bikecraft_core::member_mass::material_name(m), lang)
            });
            let stock_alloy = info.stock_alloy.map_or("—", |m| {
                fixed_label(bikecraft_core::member_mass::material_name(m), lang)
            });
            let sku = info.stock_code.as_deref().unwrap_or("—");
            write!(specification, " · ⚠ {chosen} / {stock_alloy} ({sku})").unwrap();
        }
        output.push(
            TubeSheet {
                project: &spec.name,
                member: role,
                tubes: &tubes,
                specification,
                row,
                ends,
            }
            .page(lang, page_mm, stamp),
        );
    }
    Ok(output)
}

pub(crate) fn unavailable(language: &str) -> &'static str {
    match language {
        "it" => "Nessuna sagoma disponibile per questi tubi.",
        "de" => "Für diese Rohre sind keine Schnittprofile verfügbar.",
        "es" => "No hay perfiles de corte disponibles para estos tubos.",
        "fr" => "Aucun profil de coupe disponible pour ces tubes.",
        "pt" => "Não há perfis de corte disponíveis para estes tubos.",
        _ => "No cut profiles available for these tubes.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Job;
    use serde_json::json;

    #[test]
    fn shop_pdf_uses_cut_list_lengths_and_clocks_both_ends() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/dropout_miters.json"
        ))
        .unwrap();
        document["geometry"]["seat_od"] = json!(38.);
        let spec = frame_spec(&documents::load_document(&document).unwrap()["geometry"]).unwrap();
        let frame = geometry::solve(&spec, &resources).unwrap();
        let members = resolved_workshop_members(&spec, &frame).unwrap();
        let top = members
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "top_tube")
            .unwrap();
        let cut = top["lengths"]["cut_mm"].as_f64().unwrap();
        let chord = top["center_to_center_mm"].as_f64().unwrap();

        let page = sheets(
            &document,
            &resources,
            "en",
            [297., 210.],
            Some("top_tube"),
            "2026-12-12",
        )
        .unwrap()
        .remove(0);
        assert!(page.svg.contains(&format!("Tip to tip {cut:.1} mm")));
        assert!(page
            .svg
            .contains(&format!("Centre to centre  {chord:.1} mm")));
        assert!(page.svg.contains("In phase (0°)"));
        assert!(page.svg.contains("Turn off Fit to page"));
        assert_eq!(page.svg.matches("data-cope").count(), 2);
        assert!(page.svg.find("Head tube").unwrap() < page.svg.find("Seat tube").unwrap());
        assert!(page.svg.contains("2026-12-12"));
        assert!(!page.svg.contains("Unavailable"));
        let edges = &top["outer_edges_mm"];
        assert_ne!(edges[0], edges[1]);
        for e in [0, 1] {
            assert!(page
                .svg
                .contains(&format!("{:.1} mm", edges[e].as_f64().unwrap())));
        }
        assert!(page.svg.contains(&format!("{:.0} mm", (cut + 10.).ceil())));
        let stay = sheets(
            &document,
            &resources,
            "en",
            [210., 297.],
            Some("seatstay_left"),
            "",
        )
        .unwrap()
        .remove(0);
        assert_eq!(stay.svg.matches("data-cope").count(), 2);
        let mirrored = sheets(
            &document,
            &resources,
            "en",
            [297., 210.],
            Some("seatstay_drive"),
            "",
        )
        .unwrap()
        .remove(0);
        for (role, sheet) in [("seatstay_left", &stay), ("seatstay_drive", &mirrored)] {
            let row = members
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == role)
                .unwrap();
            assert!(row["lengths"]["cut_mm"].is_null());
            assert!(sheet.svg.contains("Not computed · bent tube, check in jig"));
            assert!(!sheet.svg.contains("Tip to tip"));
            assert_eq!(sheet.svg.matches("No edge span · check in jig").count(), 2);
        }
        let phase = |s: &Sheet| {
            s.svg
                .split(">PHASE ")
                .nth(1)
                .unwrap()
                .split('<')
                .next()
                .unwrap()
                .to_string()
        };
        let a = phase(&stay);
        let b = phase(&mirrored);
        assert_ne!(a, b);
        assert_eq!(a.replace("LEFT", "RIGHT"), b.replace("LEFT", "RIGHT"));
        let seat = sheets(
            &document,
            &resources,
            "en",
            [297., 210.],
            Some("seat_tube"),
            "",
        )
        .unwrap()
        .remove(0);
        assert!(seat.svg.contains("Square cut"));
        let job = Job::ShopSheets {
            date: String::new(),
            document,
            catalog,
            language: "en".into(),
            preview: None,
        };
        assert!(Job::run_json(&job.to_json()).unwrap().starts_with(b"%PDF-"));
    }
    fn fixture(raw: &str) -> (Resources, Value) {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        (
            Resources::from_catalog(&catalog).unwrap(),
            serde_json::from_str(raw).unwrap(),
        )
    }

    fn one(doc: &Value, resources: &Resources, language: &str, member: &str) -> String {
        sheets(doc, resources, language, [297., 210.], Some(member), "")
            .unwrap()
            .remove(0)
            .svg
    }

    #[test]
    fn shop_sheets_speak_the_project_language() {
        let (resources, mut document) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/dropout_miters.json"
        ));
        document["geometry"]["seat_od"] = json!(38.);
        let en = one(&document, &resources, "en", "top_tube");
        let cut = en.split("Tip to tip ").nth(1).unwrap();
        let cut = cut.split(' ').next().unwrap().replace('.', ",");
        for (language, rough, scribe, title, footer) in [
            (
                "de",
                "ROHZUSCHNITT",
                "OBEN-Linie",
                "OBERROHR",
                "Seite 1 von 1",
            ),
            (
                "es",
                "CORTE BRUTO",
                "línea ARRIBA",
                "TUBO SUPERIOR",
                "Página 1 de 1",
            ),
            (
                "fr",
                "DÉBIT BRUT",
                "ligne HAUT",
                "TUBE SUPÉRIEUR",
                "Page 1 sur 1",
            ),
            (
                "pt",
                "CORTE BRUTO",
                "linha CIMA",
                "TUBO SUPERIOR",
                "Página 1 de 1",
            ),
        ] {
            let page = one(&document, &resources, language, "top_tube");
            for word in [rough, scribe, title, footer, &format!("{cut} mm")] {
                assert!(page.contains(word), "{language}: {word}");
            }
            for word in ["ROUGH CUT", "TAGLIO", "from square", "dalla squadra"] {
                assert!(!page.contains(word), "{language}: {word}");
            }
            let down = one(&document, &resources, language, "down_tube");
            assert!(down.contains("90° − "), "{language}");
        }
    }

    #[test]
    fn gap_prints_without_a_trailing_point() {
        let (resources, mut document) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ));
        document["geometry"]["joining"] = json!({"default":{"method":"sleeved","gap_mm":1.0}});
        for (language, words) in [
            ("it", "gioco 1 mm"),
            ("en", "gap 1 mm"),
            ("de", "Spalt 1 mm"),
            ("es", "holgura 1 mm"),
            ("fr", "jeu 1 mm"),
            ("pt", "folga 1 mm"),
        ] {
            let page = one(&document, &resources, language, "top_tube");
            assert!(page.contains(words), "{language}: {words}");
        }
        document["geometry"]["joining"] = json!({"default":{"method":"tig","gap_mm":0.125}});
        assert!(one(&document, &resources, "de", "top_tube").contains("WIG · Spalt 0,125 mm"));
    }

    /// (x, baseline, size, text) of every printed line.
    fn texts(svg: &str) -> Vec<(f64, f64, f64, String)> {
        roxmltree::Document::parse(svg)
            .unwrap()
            .descendants()
            .filter(|node| node.has_tag_name("text"))
            .map(|node| {
                let number = |name| node.attribute(name).unwrap().parse::<f64>().unwrap();
                let text = node.text().unwrap_or_default().to_owned();
                (number("x"), number("y"), number("font-size"), text)
            })
            .collect()
    }

    /// Every line ends inside its column and no two lines cross.
    fn boxed(sheet: &Sheet, case: &str) {
        let [w, _] = sheet.page_mm.map(f64::from);
        let mid = w / 2.;
        let texts = texts(&sheet.svg);
        for (i, (x, y, size, value)) in texts.iter().enumerate() {
            let right = x + measure(value, *size);
            assert!(!value.is_empty(), "{case}: empty line at {x} {y}");
            let column = (40. ..134.).contains(y);
            let limit = if column && *x < mid {
                mid - 1.
            } else if *y < 22. && *x < mid {
                mid + 41.
            } else if column || *y < 40. {
                w - 12.
            } else {
                w - 8.
            };
            assert!(
                *x >= 6. && right <= limit,
                "{case}: {right:.1} > {limit:.1}: {value}"
            );
            // Below y 103 the column belongs to the end diagram.
            assert!(
                !(103. ..129.).contains(y) || *y == 105.5 || *y == 118.,
                "{case}: into the diagram at {y}: {value}"
            );
            for (x2, y2, size2, other) in &texts[i + 1..] {
                let across = *x < x2 + measure(other, *size2) && *x2 < right;
                let down = y - 0.72 * size < y2 + 0.2 * size2 && y2 - 0.72 * size2 < y + 0.2 * size;
                assert!(!(across && down), "{case}: {value:?} over {other:?}");
            }
        }
    }

    const PAGES: [[f32; 2]; 3] = [[297., 210.], [279.4, 215.9], [420., 297.]];

    /// A sheet built from hand-written reports: the worst cases no fixture holds.
    fn synthetic(lang: usize, page: [f32; 2], member: &str, reports: [Value; 2]) -> Sheet {
        let row = json!({"phase_deg":90.,"diagnostics":[
            {"code":"butt_short","joint":"top_seat","shortfall_mm":117.4},
            {"code":"butt_short","joint":"top_head","shortfall_mm":125.5}]});
        let ends = reports.map(|report| End {
            joint: match report["joint"].as_str().unwrap() {
                "down_bb_seat" => "bb_seat",
                "top_seat" => "seat_tube",
                _ => "head_tube",
            }
            .to_owned(),
            profile: vec![[0., -14.], [9., 0.], [0., 14.], [9., 0.], [0., -14.]],
            view: EndView {
                centre_deg: Some(90.),
                first_deg: None,
                asymmetric: true,
                left_on_right: index_of(&report) == 0,
            },
            report,
        });
        TubeSheet {
            project: "Albarda",
            member,
            tubes: &Default::default(),
            specification: String::new(),
            row: &row,
            ends,
        }
        .page(lang, page, "rev ad83bd2b · 2026-12-25")
    }

    fn index_of(report: &Value) -> u8 {
        bench::order(report["joint"].as_str().unwrap()).1 - 1
    }

    /// Offsets on both axes, a sleeved 1 mm gap, thinned ends 125.5 mm short.
    /// Only a head tube joint has two edge diameters, as in the core.
    fn report(joint: &str, cutters: usize) -> Value {
        let cutter = json!({"angle_deg":44.5,"offset_left_mm":12.5,"offset_top_mm":-12.5,
            "outside_diameters_mm":[40.]});
        let mut report = json!({"joint":joint,"wrap_mm":119.4,
            "cut_profile":{"kind":"coped","method":"sleeved","gap_mm":1.0,
                "cutters":vec![cutter; cutters]},
            "source":{"wall_stations_from_joint_mm":[[0.,0.9],[125.5,0.9],[140.,0.6]]}});
        if joint.ends_with("_head") {
            report["head_setup"] = json!({"outer_top":{"target_diameter_mm":50.2},
                "outer_bottom":{"target_diameter_mm":51.7}});
        }
        report
    }

    #[test]
    fn a_full_end_block_stays_above_the_end_drawing() {
        for (lang, code) in CODES.iter().enumerate() {
            for page in PAGES {
                let reports = [report("down_head", 1), report("down_bb_seat", 2)];
                let sheet = synthetic(lang, page, "down_tube", reports);
                boxed(&sheet, &format!("{code} {}", page[0]));
            }
        }
    }

    #[test]
    fn two_short_butts_stay_in_the_warning_box() {
        for (lang, code) in CODES.iter().enumerate() {
            for page in PAGES {
                let reports = [report("top_head", 1), report("top_seat", 1)];
                let sheet = synthetic(lang, page, "top_tube", reports);
                let mid = f64::from(page[0]) / 2.;
                let warning: Vec<_> = texts(&sheet.svg)
                    .into_iter()
                    .filter(|(x, y, ..)| *x > mid && (28. ..38.).contains(y))
                    .collect();
                let all: String = warning.iter().map(|t| t.3.as_str()).collect();
                // A colon keeps "1: 17" from reading as 117; end 1 comes first.
                let number = |n: &str| {
                    if lang == 1 {
                        n.to_owned()
                    } else {
                        n.replace('.', ",")
                    }
                };
                let ends = format!("1: {} mm · 2: {} mm", number("125.5"), number("117.4"));
                assert!(all.ends_with(&ends), "{code}: {all}");
                let pair = number("0.9 × 140.0");
                let info = format!("· 1: {pair} mm · 2: {pair} mm");
                assert!(sheet.svg.contains(&info), "{code}: {info}");
                // The box starts at mid + 35 and is mid − 47 wide.
                for (x, _, size, value) in warning {
                    let right = x + measure(&value, size);
                    assert!(right <= 2. * mid - 14., "{code} {}: {value}", page[0]);
                }
            }
        }
    }

    #[test]
    fn a_cut_name_always_says_so_and_keeps_its_accents() {
        let tail = " · rev ad83bd2b · 2026-12-25";
        for name in [
            "i".repeat(500),
            ".".repeat(2000),
            "e\u{301}".repeat(600),
            "Word ".repeat(400),
        ] {
            for width in [40., 93.5, 139.4, 280.] {
                let lines = name_lines(&name, tail, width, 3.2);
                let all = lines.concat();
                assert!(lines.len() <= 2 && all.ends_with("2026-12-25"), "{width}");
                let whole = all.replace(' ', "").starts_with(&name.replace(' ', ""));
                assert!(whole || all.contains('…'), "{width}: cut with no mark");
                for line in &lines {
                    assert!(!line.starts_with('\u{301}'), "{width}: loose accent");
                    assert!(!line.ends_with('e') || !name.starts_with('e'), "{width}");
                }
            }
        }
        for name in ["", "   "] {
            let lines = name_lines(name, tail, 139.4, 3.2);
            assert_eq!(lines, ["rev ad83bd2b · 2026-12-25"]);
            assert!(name_lines(name, "", 139.4, 3.2).is_empty());
        }
    }

    #[test]
    fn tube_ends_and_timing_have_one_wording() {
        let (resources, mut document) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/dropout_miters.json"
        ));
        document["geometry"]["seat_od"] = json!(38.);
        for (language, timing, note) in [
            ("it", "Dopo aver montato il piantone", "sulla dima 1:1"),
            ("en", "Cut after the seat tube is fitted", "on the 1:1 wrap"),
            (
                "de",
                "Erst nach dem Einbau des Sitzrohrs",
                "auf der 1:1-Schablone",
            ),
            (
                "es",
                "Con el tubo del sillín ya montado",
                "en la plantilla 1:1",
            ),
            ("fr", "Tube de selle monté", "sur le gabarit 1:1"),
            ("pt", "Tubo do selim montado", "no molde 1:1"),
        ] {
            let down = one(&document, &resources, language, "down_tube");
            let all = texts(&down)
                .into_iter()
                .map(|t| t.3)
                .collect::<Vec<_>>()
                .join(" ");
            assert!(all.contains(timing), "{language}: {all}");
            // Note 3, the last line that tells solid from dashed.
            let dashed = texts(&down).into_iter().find(|t| t.1 == 183.).unwrap().3;
            assert!(dashed.contains(note), "{language}: {dashed}");
            for word in [" bout", "desta ponta", "duas pontas"] {
                assert!(!all.contains(word), "{language}: {word}");
            }
        }
    }

    #[cfg(not(feature = "embedded-fonts"))]
    #[test]
    fn no_sheet_is_laid_out_without_the_font() {
        let (resources, document) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ));
        let page = [297., 210.];
        assert!(sheets(&document, &resources, "it", page, None, "2026-12-25").is_err());
    }

    /// A square end gets no phase in its heading and no cope in the schematic.
    #[test]
    fn a_square_end_is_headed_and_drawn_square() {
        let (resources, road) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ));
        let mut lugged = road.clone();
        lugged["geometry"]["joining"] =
            json!({"default":{"method":"lugged_brazed","socket_depth_mm":60}});
        // Block 4: end 2 is the right edge of the tube, end 1 the left one.
        let (cope2, cope1) = ("q-6 2 0 5", "q6 -2 0 -5");
        for (language, short, full) in [
            ("it", "TAGLIA DOPO", ", IN FASE CON LA 1"),
            ("en", "CUT SECOND", ", PHASE TO END 1"),
            ("de", "DANACH", ", PHASE ZU ENDE 1"),
            ("es", "DESPUÉS", ", EN FASE CON EL 1"),
            ("fr", "APRÈS", ", CALÉE SUR LA 1"),
            ("pt", "DEPOIS", ", EM FASE COM A 1"),
        ] {
            let seat = one(&road, &resources, language, "seat_tube");
            assert!(seat.contains(&format!("{short}<")), "{language}");
            assert!(!seat.contains(full), "{language}");
            assert!(seat.contains(cope1) && !seat.contains(cope2), "{language}");
            let coped = one(&road, &resources, language, "top_tube");
            assert!(coped.contains(&format!("{short}{full}<")), "{language}");
            assert!(coped.contains(cope1) && coped.contains(cope2), "{language}");
            let square = one(&lugged, &resources, language, "top_tube");
            assert!(!square.contains(full), "{language}");
            assert!(
                !square.contains(cope1) && !square.contains(cope2),
                "{language}"
            );
        }
    }

    #[test]
    fn shop_sheet_text_stays_in_its_box() {
        let (resources, mut dropout) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/dropout_miters.json"
        ));
        dropout["geometry"]["seat_od"] = json!(38.);
        let (_, road) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ));
        let (_, bridge) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ));
        let stations: Vec<Value> = [
            [0., 0.9],
            [45., 0.9],
            [60., 0.6],
            [470., 0.6],
            [485., 0.9],
            [620., 0.9],
        ]
        .iter()
        .map(|[s, w]| json!({"s_mm":s,"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":w}))
        .collect();
        let mut butted = road.clone();
        butted["geometry"]["tube_overrides"] = json!({"top_tube":{"source":"butted witness","stock_length_mm":620,"stations":stations}});
        butted["geometry"]["joining"] = json!({"default":{"method":"tig"}});
        let mut lugged = butted.clone();
        lugged["geometry"]["joining"] =
            json!({"default":{"method":"lugged_brazed","socket_depth_mm":60}});
        let mut tapered = road.clone();
        tapered["geometry"]["head_od"] = json!(56.);
        tapered["geometry"]["head_upper_od"] = json!(50.);
        let mut equal = butted.clone();
        // The stations that leave the same butt at both ends of this cut tube.
        equal["geometry"]["tube_overrides"]["top_tube"]["stations"][3]["s_mm"] = json!(470.61);
        equal["geometry"]["tube_overrides"]["top_tube"]["stations"][4]["s_mm"] = json!(485.61);
        let page = one(&equal, &resources, "de", "top_tube");
        assert!(
            page.contains("An beiden Enden gleich viel kürzen"),
            "{page}"
        );
        let mut sleeved = road.clone();
        sleeved["geometry"]["joining"] = json!({"default":{"method":"sleeved","gap_mm":1.0}});
        for (name, document) in [
            ("equal", &equal),
            ("sleeved", &sleeved),
            ("dropout", &dropout),
            ("road", &road),
            ("bridge", &bridge),
            ("butted", &butted),
            ("lugged", &lugged),
            ("tapered", &tapered),
        ] {
            for language in CODES {
                for page in PAGES {
                    let sheets =
                        sheets(document, &resources, language, page, None, "2026-12-25").unwrap();
                    assert!(!sheets.is_empty(), "{name}");
                    for (i, sheet) in sheets.iter().enumerate() {
                        boxed(sheet, &format!("{name} {language} {} p{}", page[0], i + 1));
                    }
                }
            }
        }
    }

    /// A row the cut list could not complete prints its reason in blocks 1 and 6.
    #[test]
    fn shop_sheet_reasons_stay_in_their_box() {
        let row = json!({});
        for (lang, code) in CODES.iter().enumerate() {
            for page in [[297., 210.], [279.4, 215.9]] {
                let empty = || End {
                    joint: String::new(),
                    profile: Vec::new(),
                    report: Value::Null,
                    view: EndView::default(),
                };
                let sheet = TubeSheet {
                    project: "Albarda",
                    member: "top_tube",
                    tubes: &Default::default(),
                    specification: String::new(),
                    row: &row,
                    ends: [empty(), empty()],
                }
                .page(lang, page, "2026-12-25");
                boxed(&sheet, code);
            }
        }
    }

    #[test]
    fn shop_sheet_long_names() {
        let (resources, mut document) = fixture(include_str!(
            "../../../tests/fixtures/core_contract/v1/gravel.json"
        ));
        let id = "w".repeat(24);
        document["geometry"]["topology"] = json!({"extra_tubes":[{"id":id,
            "start":{"tube":"head_tube","fraction":0.45},
            "end":{"tube":"seat_tube","fraction":0.5},
            "diameter_mm":16.0,"wall_mm":0.8,"material":"steel"}]});
        for name in [
            "W".repeat(200),
            "Word ".repeat(40),
            "W".repeat(100_000),
            "i".repeat(900),
            "e\u{301}".repeat(600),
            String::new(),
            "Albarda".to_owned(),
        ] {
            document["geometry"]["name"] = json!(name);
            for (language, page) in CODES.iter().flat_map(|l| PAGES.map(|p| (*l, p))) {
                let member = format!("extra_tube_{id}");
                for only in ["top_tube", member.as_str()] {
                    let sheet = sheets(
                        &document,
                        &resources,
                        language,
                        page,
                        Some(only),
                        "2026-12-25",
                    )
                    .unwrap()
                    .remove(0);
                    boxed(&sheet, only);
                    let [_, h] = page.map(f64::from);
                    let texts = texts(&sheet.svg);
                    let header: Vec<_> = texts
                        .iter()
                        .filter(|(x, y, ..)| *x > f64::from(page[0]) / 2. && *y < 20.)
                        .collect();
                    let footer: Vec<_> = texts
                        .iter()
                        .filter(|(x, y, ..)| *x == 125. && *y > h - 15.)
                        .collect();
                    assert!(footer.len() <= 2 && header.len() <= 2, "{name}");
                    assert!(footer.last().unwrap().3.ends_with("2026-12-25"));
                    if name == "Albarda" {
                        assert_eq!(header[0].3, name);
                    } else if name.is_empty() {
                        assert!(footer[0].3.starts_with("rev "), "{footer:?}");
                    } else {
                        // A3 holds some of these names whole; a cut one says so.
                        let squash = |lines: &[&(f64, f64, f64, String)]| {
                            let all: String = lines.iter().map(|t| t.3.as_str()).collect();
                            all.replace(' ', "")
                        };
                        let whole = name.replace(' ', "");
                        for (lines, label) in [(&header, "header"), (&footer, "footer")] {
                            let shown = squash(lines);
                            assert!(
                                shown.starts_with(&whole) || shown.contains('…'),
                                "{label}: cut with no mark: {shown}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn direction_uses_rider_sides_and_half_degree_steps() {
        let text = CopyText(1);
        assert!(text
            .phase(12., 90., true)
            .contains("12° toward LEFT of End 1 · 3.0 mm"));
        assert!(text
            .phase(-12., 90., false)
            .contains("12° toward RIGHT of TOP · 3.0 mm"));
        assert_eq!(text.phase(-0.249, 90., true), "In phase (0°)");
        assert!(text.phase(0.25, 90., true).contains("0.5° toward LEFT"));
        assert!(text.phase(-90., 90., true).contains("90° (either side)"));
    }

    #[test]
    fn butt_warning_and_trim_end_follow_the_cut_list() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        let stations: Vec<Value> = [
            [0., 0.9],
            [45., 0.9],
            [60., 0.6],
            [470., 0.6],
            [485., 0.9],
            [620., 0.9],
        ]
        .iter()
        .map(|[s, w]| json!({"s_mm":s,"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":w}))
        .collect();
        doc["geometry"]["tube_overrides"] = json!({"top_tube":{"source":"butted witness","stock_length_mm":620,"stations":stations}});
        let sheet = |doc: &Value| {
            sheets(doc, &resources, "en", [279.4, 215.9], Some("top_tube"), "")
                .unwrap()
                .remove(0)
                .svg
        };
        doc["geometry"]["joining"] = json!({"default":{"method":"tig"}});
        let tig = sheet(&doc);
        assert!(tig.contains("Butts · 1: 0.9 × "));
        assert!(tig.contains("Trim from End"));
        doc["geometry"]["joining"] =
            json!({"default":{"method":"lugged_brazed","socket_depth_mm":60}});
        let lug = sheet(&doc);
        assert!(lug.contains("BUTT SHORT · 1: ") || lug.contains("BUTT SHORT · 2: "));
        assert!(lug.contains("Square cut · socket 60.0 mm"));
        assert!(!lug.contains("Hole saw") && !lug.contains("Trim from End"));
    }

    #[test]
    fn curved_bridge_cuts_still_have_two_profiles() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        document["geometry"]["rear_triangle"]["bridges"]["seat_bridge"]["rise_mm"] = json!(8.);
        let page = sheets(
            &document,
            &resources,
            "en",
            [297., 210.],
            Some("seat_bridge"),
            "",
        )
        .unwrap()
        .remove(0);
        assert_eq!(page.svg.matches("data-cope").count(), 2);
    }

    #[test]
    fn conflicting_member_material_shows_both_alloys_and_sku_on_tube_sheet() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        document["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
        document["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
            "code": "ZON114V10425",
            "source": "columbus-2023-bent-stays p. 28",
            "stock_length_mm": 425.0,
            "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
        });
        let page = sheets(
            &document,
            &resources,
            "en",
            [297., 210.],
            Some("chainstay_left"),
            "",
        )
        .unwrap()
        .remove(0);
        assert!(
            page.svg.contains("Carbon"),
            "missing chosen alloy: {}",
            page.svg
        );
        assert!(
            page.svg.contains("Steel"),
            "missing stock alloy: {}",
            page.svg
        );
        assert!(
            page.svg.contains("ZON114V10425"),
            "missing SKU: {}",
            page.svg
        );
        // Italian tube sheet localizes both conflict alloys too.
        let it_page = sheets(
            &document,
            &resources,
            "it",
            [297., 210.],
            Some("chainstay_left"),
            "",
        )
        .unwrap()
        .remove(0);
        assert!(
            it_page.svg.contains("Carbonio")
                && it_page.svg.contains("Acciaio")
                && it_page.svg.contains("ZON114V10425"),
            "missing localized IT conflict alloys/SKU: {}",
            it_page.svg
        );
    }
}

#[cfg(test)]
mod added_tube_names {
    use super::*;

    #[test]
    fn an_added_tube_keeps_its_id_when_it_spells_a_word_of_the_app() {
        let geometry = serde_json::json!({"topology":{"extra_tubes":[{"id":"steel"},{"id":"dropout"}]}});
        let tubes = FamilyTubes::of(&geometry, &serde_json::Value::Null);
        for id in ["steel", "dropout"] {
            assert_eq!(member_label(&tubes, &format!("extra_tube_{id}"), 0), id);
            assert_eq!(member_label(&tubes, id, 0), id);
        }
    }
}
