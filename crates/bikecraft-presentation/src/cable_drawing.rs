//! Cable paths and the port schedule are shared by Studio previews and printable sheets.
use super::{drawing_copy, esc, n, p, project, Style};
use bikecraft_core::FamilyTubes;
use serde_json::Value;
use std::{fmt::Write, sync::OnceLock};

pub(super) fn lines(
    svg: &mut String,
    layout: &Value,
    side: bool,
    style: Style,
    extent: &mut Vec<(f64, f64)>,
    tubes: &FamilyTubes,
) {
    let guides = layout["guides"].as_array().unwrap();
    let routes = layout["routes"].as_array().unwrap();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let tags = told_apart(
        guides
            .iter()
            .map(|g| {
                let name = std::array::from_fn(|l| bikecraft_core::guide_named(l, g));
                let tube = text(&g["tube"]);
                let tube = if tube.is_empty() { raw("") } else { host(tubes, &tube) };
                let end = std::array::from_fn(|l| bikecraft_core::guide_end(l, g).to_owned());
                (name, tube, end, text(&g["id"]))
            })
            .chain(routes.iter().map(|r| {
                let id = text(&r["id"]);
                (route_name(&id), raw(""), raw(""), id)
            }))
            .collect(),
    );
    let mut tags = tags.iter();
    for g in guides {
        let (x, y) = project(p(&g["surface_mm"]), side);
        let id = esc(g["id"].as_str().unwrap());
        if g["kind"] == "port" {
            write!(svg,r##"<circle data-cable-guide="{id}" cx="{x:.3}" cy="{y:.3}" r="5" fill="#fff" stroke="#79517b" stroke-width="2"/>"##).unwrap();
        }
        tag(svg, x, y, style, tags.next().unwrap(), extent);
    }
    for r in routes {
        let id = esc(r["id"].as_str().unwrap());
        let width = n(&r["diameter_mm"]).max(2.);
        let all = std::slice::from_ref(r);
        for section in r["sections"].as_array().map(Vec::as_slice).unwrap_or(all) {
            let points: Vec<_> = section["points_mm"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| project(p(v), side))
                .collect();
            let coords = points
                .iter()
                .map(|(x, y)| format!("{x:.3},{y:.3}"))
                .collect::<Vec<_>>()
                .join(" ");
            extent.extend(points);
            let mode = section["routing"].as_str().unwrap_or("unspecified");
            let (color, dash) = if r["status"] != "feasible" {
                ("#a44228", r#" stroke-dasharray="7 4""#)
            } else if mode == "internal" {
                ("#15556d", r#" stroke-dasharray="12 3 2 3""#)
            } else if mode == "clip_on" {
                ("#2f6f4e", r#" stroke-dasharray="3 3""#)
            } else {
                ("#765288", "")
            };
            write!(svg,r#"<polyline data-cable-route="{id}" data-routing="{mode}" points="{coords}" fill="none" stroke="{color}" stroke-width="{width:.3}"{dash}/>"#).unwrap();
        }
        let (x, y) = project(p(&r["points_mm"][0]), side);
        tag(svg, x, y + 16., style, tags.next().unwrap(), extent);
    }
}

fn tag(
    svg: &mut String,
    x: f64,
    y: f64,
    style: Style,
    name: &Cell,
    extent: &mut Vec<(f64, f64)>,
) {
    let (visible, attrs) = drawing_copy(style, name.each_ref().map(String::as_str), "text");
    write!(
        svg,
        r##"<text x="{}" y="{}" font-size="10" fill="#303832"{attrs}>{visible}</text>"##,
        x + 6.,
        y - 4.
    )
    .unwrap();
    extent.extend([(x, y - 15.), (x + 10. * room(name, style, 0.7) + 6., y)]);
}

/// The line of a cell in the sheet's language.
fn shown(value: &Cell, style: Style) -> &str {
    let [it, en, de, es, fr, pt] = value.each_ref().map(String::as_str);
    style.language.choose(it, en, de, es, fr, pt)
}

/// A letter's advance in em, never less than in DejaVu Sans: the face of the
/// PDF, and the widest the SVG is shown in.
fn advance(c: char) -> f64 {
    if " \\',./:;|·‘’ijlIJíîïÍÎ".contains(c) {
        0.35
    } else if "!()-[]frt¡²".contains(c) {
        0.45
    } else if "ABCKNRUVXZÄÜÁÚÑÃÀÂÇÙÛ".contains(c) {
        0.75
    } else if "DGHOQÖÓÕÔØw#&+<=>^~×→≤≥±".contains(c) {
        0.85
    } else if "mMW%@—∠…æ".contains(c) {
        1.01
    } else if c < 'Ā' || "–“”".contains(c) {
        0.64
    } else {
        1.1
    }
}

pub(super) fn width(text: &str, style: Style) -> f64 {
    let mut em = 0.;
    for c in text.chars() {
        em += if style.mono { 0.603 } else { advance(c) };
    }
    em
}

/// The room a line needs, in em. A printed sheet needs it for its own language
/// alone; the screen keeps `flat` em a letter, for any of them.
fn room(value: &Cell, style: Style, flat: f64) -> f64 {
    if style.scale.is_some() {
        width(shown(value, style), style)
    } else {
        flat * value.iter().map(|s| s.chars().count()).max().unwrap() as f64
    }
}

/// A route's supports, by their records.
fn fitted(guides: &Value, id: &str) -> Cell {
    std::array::from_fn(|l| bikecraft_core::linked_name(l, guides, id))
}

/// Each tag's text, told apart as the app's lists are: a name that repeats
/// says its tube, then the end of the tube, then its id.
fn told_apart(tags: Vec<(Cell, Cell, Cell, String)>) -> Vec<Cell> {
    let texts: [Vec<String>; 6] = std::array::from_fn(|l| {
        let rows: Vec<[&str; 4]> = tags
            .iter()
            .map(|(name, host, end, id)| [name[l].as_str(), &host[l], &end[l], id])
            .collect();
        bikecraft_core::told_apart(&rows)
    });
    (0..tags.len())
        .map(|i| std::array::from_fn(|l| texts[l][i].clone()))
        .collect()
}

/// A route in full: the app's `percorso-<n>` in words.
fn route_name(id: &str) -> Cell {
    std::array::from_fn(|l| bikecraft_core::record_name(l, bikecraft_core::Named::Route(id)))
}

/// A host: the schedule's own word, or the added tube's name.
fn host(tubes: &FamilyTubes, id: &str) -> Cell {
    if tubes.added(id.strip_prefix("extra_tube_").unwrap_or(id)) {
        std::array::from_fn(|language| bikecraft_core::tube_name(language, tubes, id))
    } else {
        label(id)
    }
}

/// The app's `percorso-<n>` reads as its number under the line column.
fn line(id: &str) -> Cell {
    raw(bikecraft_core::generated_number(id, "percorso-").unwrap_or(id))
}

type Cell = [String; 6];
fn raw(s: &str) -> Cell {
    std::array::from_fn(|_| s.to_owned())
}
/// A number as each language's drawing writes it: a decimal comma in every
/// language except English, as the dimensions on the same sheet have it.
fn decimal(s: &str) -> Cell {
    std::array::from_fn(|language| {
        if language == 1 {
            s.to_owned()
        } else {
            s.replace('.', ",")
        }
    })
}
fn label(key: &str) -> Cell {
    static WORDS: OnceLock<std::collections::HashMap<String, Cell>> = OnceLock::new();
    WORDS
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../src/bikecraft/data/cable_drawing_labels.json"
            ))
            .unwrap()
        })
        .get(key)
        .cloned()
        .unwrap_or_else(|| raw(key))
}
/// Writes a cell and returns the room it needs, in em.
fn cell(svg: &mut String, x: f64, y: f64, style: Style, value: &Cell) -> f64 {
    let (visible, attrs) = drawing_copy(style, value.each_ref().map(String::as_str), "text");
    write!(
        svg,
        r#"<text x="{x:.2}" y="{y:.2}"{attrs}>{visible}</text>"#
    )
    .unwrap();
    room(value, style, 0.68)
}

/// A line without the separator it was broken at.
fn trim_break(line: &str) -> &str {
    line.trim_end_matches([' ', '·'])
}

/// A cell's lines no wider than `limit` em. It may break after " · " between
/// names and after ", " in a list; with no limit that gives its parts.
fn packed(text: &str, limit: f64, style: Style) -> Vec<&str> {
    let mut lines = Vec::new();
    let (mut from, mut to) = (0, 0);
    for end in 1..=text.len() {
        let broken = end == text.len()
            || (text.as_bytes()[end] == b' ' && text[..end].ends_with(['·', ',']));
        if !broken {
            continue;
        }
        if to > from && width(trim_break(&text[from..end]), style) > limit {
            lines.push(trim_break(&text[from..to]));
            from = to + 1;
        }
        to = end;
    }
    lines.push(trim_break(&text[from..]));
    lines
}

/// Lays out a table of localized cells from `y` and returns the next free line.
fn table(
    svg: &mut String,
    rows: &[Vec<Cell>],
    x: f64,
    y: f64,
    style: Style,
    font: f64,
    bounds: &mut [f64; 4],
) -> f64 {
    let line_height = font * 1.5;
    // A wrapped column is as wide as its widest unbreakable part, so a cell
    // takes more lines only where that makes the column narrower.
    let columns = rows[0].len();
    let mut limits = vec![f64::MAX; columns];
    if style.wrap {
        for (i, limit) in limits.iter_mut().enumerate() {
            *limit = 0.;
            for row in rows {
                for part in packed(shown(&row[i], style), 0., style) {
                    *limit = limit.max(width(part, style));
                }
            }
        }
    }
    let mut tops = vec![y];
    for row in rows {
        let mut lines = 1;
        for (value, &limit) in row.iter().zip(&limits) {
            lines = lines.max(packed(shown(value, style), limit, style).len());
        }
        tops.push(tops[tops.len() - 1] + line_height * lines as f64);
    }
    let mut left = x;
    for (i, &limit) in limits.iter().enumerate() {
        let mut wide: f64 = 0.;
        for (row, &top) in rows.iter().zip(&tops) {
            if row[i][0].is_empty() {
                continue;
            }
            let lines = packed(shown(&row[i], style), limit, style);
            if lines.len() == 1 {
                // An unbroken cell keeps every language, for the screen.
                wide = wide.max(cell(svg, left, top, style, &row[i]));
                continue;
            }
            for (n, line) in lines.iter().enumerate() {
                let y = top + line_height * n as f64;
                wide = wide.max(cell(svg, left, y, style, &raw(line)));
            }
        }
        left += (wide + 1.) * font;
    }
    bounds[2] = bounds[2].max(left - bounds[0]);
    tops[rows.len()]
}

/// Hosts and sections supported by the boss preview in Studio and its drawings.
pub fn boss_cuts_wall(host: &str, section: &Value) -> bool {
    matches!(
        host,
        "top_tube" | "down_tube" | "seat_tube" | "head_tube" | "bb_shell"
    ) && matches!(section.as_str(), Some("round" | "oval"))
}

fn angle(degrees: Option<f64>) -> Cell {
    decimal(&degrees.map_or("—".into(), |a| format!("{a:.1}")))
}

fn schedule_font(style: Style) -> f64 {
    style.scale.map_or(11., |scale| 2.7 * f64::from(scale))
}

/// Slot length × width, plus the end radius when it is not a full round
/// end and the slot angle when the slot is turned (#227).
fn size(hole: &Value) -> String {
    let (length, width, tool) = (n(&hole["length_mm"]), n(&hole["width_mm"]), &hole["tool"]);
    let mut text = format!("{length} × {width}");
    if let Some(r) = tool["end_radius_mm"]
        .as_f64()
        .filter(|r| (r - width / 2.).abs() > 1e-9)
    {
        write!(text, " R{r}").unwrap();
    }
    if let Some(a) = tool["slot_angle_deg"].as_f64().filter(|a| *a != 0.) {
        write!(text, " ∠{a}°").unwrap();
    }
    text
}

/// The operation, and for a marker the limits that keep it from a CAD cut.
fn status(hole: &Value) -> Cell {
    let mut cell = label(hole["port_status"].as_str().unwrap());
    for limit in hole["tool"]["cut_limits"].as_array().into_iter().flatten() {
        let words = label(&format!("limit_{}", limit.as_str().unwrap_or("")));
        for (text, word) in cell.iter_mut().zip(words) {
            write!(text, " · {word}").unwrap();
        }
    }
    cell
}

pub(super) fn schedule(
    svg: &mut String,
    layout: &Value,
    style: Style,
    tubes: &FamilyTubes,
    bounds: &mut [f64; 4],
) {
    let holes = layout["drillings"].as_array().unwrap();
    let routes = layout["routes"].as_array().unwrap();
    let internal = routes
        .iter()
        .any(|r| r["routing"] == "internal" || r["routing"] == "mixed");
    let clip_on = routes.iter().any(|r| r["routing"] == "clip_on");
    let failed = routes.iter().any(|r| r["status"] != "feasible");
    // Lines with a declared routing are listed with their fittings.
    let classified: Vec<_> = routes
        .iter()
        .filter(|r| r.get("routing").is_some())
        .collect();
    if holes.is_empty() && !internal && !clip_on && !failed && classified.is_empty() {
        return;
    }
    let font = schedule_font(style);
    let line_height = font * 1.5;
    let x = bounds[0] + 12.;
    let mut y = bounds[1] + bounds[3] + line_height;
    write!(svg,r##"<g data-cable-schedule="true" font-family="system-ui" font-size="{font}" fill="#24342d">"##).unwrap();
    for (present, key, color, dash) in [
        (internal, "legend", "#15556d", "12 3 2 3"),
        (clip_on, "clip_legend", "#2f6f4e", "3 3"),
        (failed, "error", "#a44228", "7 4"),
    ] {
        if present {
            write!(svg,r#"<path d="M{x} {}h40" stroke="{color}" stroke-width="3" stroke-dasharray="{dash}"/>"#,y-4.).unwrap();
            let wide = cell(svg, x + 50., y, style, &label(key));
            if style.scale.is_some() {
                bounds[2] = bounds[2].max(x + 50. + wide * font - bounds[0]);
            }
            y += line_height;
        }
    }
    if !holes.is_empty() {
        let mut rows = vec![[
            "port", "line", "purpose", "mode", "tube", "station", "clock", "tool", "size", "status",
        ]
        .map(label)
        .to_vec()];
        for h in holes {
            let clock = h["clock_deg"].as_f64().or_else(|| {
                let guide = layout["guides"]
                    .as_array()?
                    .iter()
                    .find(|g| g["id"] == h["id"])?;
                bikecraft_core::schedule_clock(&guide["placement"])
            });
            let refs = h["routes"].as_array().unwrap();
            let tool = &h["tool"];
            let empty = [Value::Null];
            for r in if refs.is_empty() {
                &empty[..]
            } else {
                refs.as_slice()
            } {
                rows.push(vec![
                    fitted(&layout["guides"], h["id"].as_str().unwrap()),
                    line(r["id"].as_str().unwrap_or("—")),
                    label(r["purpose"].as_str().unwrap_or("—")),
                    label(r["routing"].as_str().unwrap_or("—")),
                    host(tubes, h["tube"].as_str().unwrap()),
                    decimal(&format!("{:.1}", n(&h["station_mm"]))),
                    angle(clock),
                    decimal(&tool["tool_angle_deg"]
                        .as_f64()
                        .map_or("—".into(), |a| format!("{a:.1}°"))),
                    decimal(&size(h)),
                    status(h),
                ]);
            }
        }
        y = table(svg, &rows, x, y, style, font, bounds);
    }
    if !classified.is_empty() {
        if !holes.is_empty() {
            y += line_height / 2.;
        }
        let mut rows = vec![["line", "purpose", "mode", "fittings", "length"]
            .map(label)
            .to_vec()];
        for r in classified {
            let fittings: Vec<_> = r["fittings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|id| {
                    fitted(&layout["guides"], id)
                })
                .collect();
            let fittings: Cell = std::array::from_fn(|language| {
                if fittings.is_empty() {
                    "—".to_owned()
                } else {
                    let names: Vec<_> = fittings.iter().map(|f| f[language].as_str()).collect();
                    names.join(", ")
                }
            });
            rows.push(vec![
                line(r["id"].as_str().unwrap()),
                label(r["purpose"].as_str().unwrap()),
                label(r["routing"].as_str().unwrap()),
                fittings,
                decimal(&r["length_mm"]
                    .as_f64()
                    .map_or("—".to_owned(), |v| format!("{v:.1}"))),
            ]);
        }
        y = table(svg, &rows, x, y, style, font, bounds);
    }
    bounds[3] = y - bounds[1];
    svg.push_str("</g>");
}

/// The holes to drill (#230): every boss and port with its type, host,
/// station from the host's start, angle from the top, size, thread and tool
/// angle, under the drawing and any port schedule.
pub(super) fn hole_table(
    svg: &mut String,
    resolved: &Value,
    style: Style,
    tubes: &FamilyTubes,
    bounds: &mut [f64; 4],
) {
    let holes = bikecraft_core::drill_rows(resolved);
    let pairs: Vec<_> = resolved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["trunnions"].is_object())
        .collect();
    if holes.is_empty() && pairs.is_empty() {
        return;
    }
    let font = schedule_font(style);
    let mut rows = vec![[
        "hole", "type", "tube", "station", "angle", "size", "thread", "tool", "status",
    ]
    .map(label)
    .to_vec()];
    let mut second_line = vec![raw(""); rows[0].len()];
    second_line[4] = label("use_for_wrap");
    rows.push(second_line);
    let number =
        |v: &Value, unit: &str| v.as_f64().map_or("—".into(), |x| format!("{x:.1}{unit}"));
    let names: Vec<Cell> = holes
        .iter()
        .map(|h| std::array::from_fn(|l| bikecraft_core::row_name(l, h)))
        .collect();
    for (h, plain) in holes.iter().zip(&names) {
        let kind = match h["fitting"].as_str() {
            Some(fitting @ ("vent" | "drain")) => fitting,
            _ if matches!(h["kind"].as_str(), Some("boss" | "slot" | "relief")) => {
                h["kind"].as_str().unwrap()
            }
            _ => "port",
        };
        // Two records may read the same on one tube: then each says which end
        // of the tube it is placed from, or else its id.
        let name: Cell = std::array::from_fn(|l| {
            let clash: Vec<&Value> = holes
                .iter()
                .zip(&names)
                .filter(|(other, its)| {
                    other["feature"] != h["feature"] && other["host"] == h["host"] && its[l] == plain[l]
                })
                .map(|(other, _)| other)
                .collect();
            let end = |row: &Value| {
                let guides = resolved["guides"].as_array().into_iter().flatten();
                let guide = guides.into_iter().find(|g| g["id"] == row["feature"]);
                guide.map_or("", |g| bikecraft_core::guide_end(l, g))
            };
            match h["feature"].as_str() {
                Some(_) if clash.is_empty() => plain[l].clone(),
                Some(id) if end(h).is_empty() || clash.iter().any(|other| end(other) == end(h)) => {
                    format!("{} ({id})", plain[l])
                }
                Some(_) => format!("{} · {}", plain[l], end(h)),
                None => plain[l].clone(),
            }
        });
        rows.push(vec![
            name,
            label(kind),
            host(tubes, h["host"].as_str().unwrap_or("")),
            decimal(&number(&h["station_mm"], "")),
            angle(h["angle_deg"].as_f64()),
            decimal(&h["diameter_mm"].as_f64().map_or_else(
                || format!("{} × {}", n(&h["length_mm"]), n(&h["width_mm"])),
                |d| format!("Ø{d}"),
            )),
            raw(&h["thread"].as_str().unwrap_or("—").replace('_', " ")),
            decimal(&number(&h["tool_angle_deg"], "°")),
            match kind {
                "boss"
                    if !boss_cuts_wall(
                        h["host"].as_str().unwrap_or_default(),
                        &h["section_kind"],
                    ) =>
                {
                    label("marker_only")
                }
                "boss" | "slot" | "relief" => label("cad_cut"),
                _ => label(h["port_status"].as_str().unwrap_or("—")),
            },
        ]);
    }
    if !pairs.is_empty() {
        rows[0][0] = label("feature");
    }
    for pair in pairs {
        for b in pair["bosses"].as_array().into_iter().flatten() {
            let at = &b["placement"];
            let mount = pair["id"].as_str().unwrap_or_default();
            let part = at["feature_id"].as_str().unwrap_or_default();
            let part = part.strip_prefix(mount).unwrap_or("");
            rows.push(vec![
                std::array::from_fn(|l| {
                    let mount = bikecraft_core::Named::Mount(mount);
                    bikecraft_core::part_name(l, mount, part).unwrap_or_else(|| part.to_owned())
                }),
                label("boss"),
                label("down_tube"),
                decimal(&number(&at["station_mm"], "")),
                decimal(&number(&at["angle_deg"], "°")),
                raw("—"),
                raw("M5"),
                raw("—"),
                label("braze_only"),
            ]);
        }
    }
    let y = bounds[1] + bounds[3] + font * 1.5;
    write!(
        svg,
        r##"<g data-hole-table="true" font-family="system-ui" font-size="{font}" fill="#24342d">"##
    )
    .unwrap();
    let y = table(svg, &rows, bounds[0] + 12., y, style, font, bounds);
    bounds[3] = y - bounds[1];
    svg.push_str("</g>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The schedule's tool and size cells (#227): the tool angle, a slot's end
    /// radius and turn, and the limits that keep a port a marker.
    #[test]
    fn size_and_status_name_the_slot_and_its_cut_limits() {
        let hole = json!({"length_mm":10,"width_mm":4,"port_status":"marker_only",
            "tool":{"tool_angle_deg":30,"end_radius_mm":1,"slot_angle_deg":15,"cut_limits":["tool_angle","slot_shape"]}});
        assert_eq!(size(&hole), "10 × 4 R1 ∠15°");
        assert_eq!(
            status(&hole)[1],
            "Marker · tilted tool · turned or radiused slot"
        );
        let plain = json!({"length_mm":8,"width_mm":4,"port_status":"straight_round_host",
            "tool":{"tool_angle_deg":0,"end_radius_mm":2,"slot_angle_deg":0,"cut_limits":[]}});
        assert_eq!(size(&plain), "8 × 4");
        assert_eq!(status(&plain)[0], "Taglio CAD previsto");
    }

    /// Italian uses decimal commas in the tables, matching the dimensions on the
    /// same sheet; English alone keeps decimal points.
    #[test]
    fn decimals_match_dimensions_in_every_language() {
        let cells = decimal("576.2");
        assert_eq!(cells, ["576,2", "576.2", "576,2", "576,2", "576,2", "576,2"]);
    }

    /// A vent drilled on another tube must still fit an A4 landscape sheet in
    /// every language (F-R7-03): wrapping long ` · ` table cells keeps the
    /// full name visible without pushing the schedule past 277 mm.
    #[test]
    fn schedule_with_long_vent_name_fits_a4_in_every_language() {
        let doc: Value = serde_json::from_str(include_str!("../../../examples/albarda-custom-m.json")).unwrap();
        let catalog: Value = serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let res = bikecraft_core::Resources::from_catalog(&catalog).unwrap();
        let mut doc = bikecraft_core::assembly::promote_document(&doc).unwrap();
        doc["cables"] = json!({
            "guides": [
                {"id":"guida-1","tube":"down_tube","placement":{"reference":"end","offset_mm":70,"around":"angle","angle_deg":-90},"kind":"port","length_mm":9,"width_mm":6,"channels":1,"stand_off_mm":0,"fitting":"grommet","preset":"port-entry-down-tube"},
                {"id":"guida-2","tube":"top_tube","placement":{"reference":"start","offset_mm":120,"around":"angle","angle_deg":0},"kind":"guide","length_mm":12,"width_mm":5,"channels":1,"stand_off_mm":1,"fitting":"cable","preset":"guide-top-tube"},
                {"id":"guida-3","tube":"down_tube","placement":{"reference":"end","offset_mm":40,"around":"angle","angle_deg":0},"kind":"port","length_mm":2,"width_mm":2,"channels":1,"stand_off_mm":0,"fitting":"vent","preset":"vent-2"},
                {"id":"vent-down-tube","tube":"bb_shell","placement":{"reference":"start","offset_mm":34,"around":"angle","angle_deg":180},"kind":"port","length_mm":2,"width_mm":2,"channels":1,"stand_off_mm":0,"fitting":"vent"},
                {"id":"vent-down-tube-2","tube":"seat_tube","placement":{"reference":"start","offset_mm":50,"around":"angle","angle_deg":180},"kind":"port","length_mm":2,"width_mm":2,"channels":1,"stand_off_mm":0,"fitting":"vent"}
            ],
            "routes": []
        });
        for lang in ["it", "en", "de", "es", "fr", "pt"] {
            let payload = json!({
                "document": doc,
                "view": "side",
                "settings": {"paper": "a4", "orientation": "landscape", "language": lang}
            });
            let out = crate::sheet::from_payload(&payload, &res);
            assert!(out.is_ok(), "{lang} overflowed A4: {:?}", out.err());
        }
    }
}
