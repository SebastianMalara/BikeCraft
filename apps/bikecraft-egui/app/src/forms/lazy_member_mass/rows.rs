//! The Materiale panel's rows for `member_materials`: one per tube of the mass
//! report, with its picker, mass and basis, and the drawing their letters point at.
//! Split out with its parent; reach it only through `member_mass_door`.
use std::fmt::Write as _;

use bikecraft_core::{ground::GroundPose, models::has_member};
use serde_json::{json, Map, Value};

use super::{alloy_label, conflict_summary, material_label, reason_label};
use crate::forms::officina::{array, member_label};
use crate::forms::{tubi, Ctx, Draft, Field, Form, Kind};
use crate::i18n::{estimate_g, Lang};

const ALLOYS: [&str; 4] = ["steel", "aluminium", "titanium", "carbon"];
const SIDES: [(&str, [&str; 2]); 2] = [("seat", ["seat_left", "seat_drive"]), ("chain", ["chain_left", "chain_drive"])];

/// The members a row's key stands for: a pair, or the one it names.
fn members(target: &str) -> Vec<&str> {
    match SIDES.iter().find(|(pair, _)| target.strip_prefix("pair.") == Some(*pair)) {
        Some((_, sides)) => sides.to_vec(),
        None => vec![target],
    }
}

/// Whether both sides read the same, so one ×2 row says all there is: the same
/// words on screen, from the same basis.
fn same(lang: Lang, a: &Value, b: &Value) -> bool {
    reading(lang, a, false) == reading(lang, b, false) && ["basis", "excluded", "density_basis"].iter().all(|key| a[key] == b[key])
}

fn label(lang: Lang, c: &Ctx, target: &str) -> String {
    match target.strip_prefix("pair.") {
        Some(pair) => lang.t(&format!("diagram.mass.pair.{pair}")).to_owned(),
        None => member_label(lang, &c.app.tubes(), target),
    }
}

/// Mass, alloy and basis of a row, one line each.
fn reading(lang: Lang, row: &Value, pair: bool) -> String {
    let mut lines = Vec::new();
    match row["mass_g"].as_f64() {
        Some(g) => {
            let mass = estimate_g(lang, g, 0);
            lines.push(if pair { lang.f("diagram.mass.both", &[("mass", &mass)]) } else { mass });
        }
        None => {
            let reason = reason_label(lang, row["unavailable_reason"].as_str().unwrap_or_default());
            lines.push(format!("{} · {reason}", lang.t("diagram.mass.unavailable")));
        }
    }
    lines.extend(alloy_label(lang, row));
    if row["basis"] == "modelled_stock" {
        let excluded: Vec<&str> = array(&row["excluded"])
            .iter()
            .filter_map(Value::as_str)
            .map(|id| lang.t(&format!("diagram.mass.excluded.{id}")))
            .collect();
        lines.push(lang.f("diagram.mass.basis", &[("excluded", &excluded.join(", "))]));
    }
    let note = match row["density_basis"].as_str() {
        Some("nominal_composite_not_laminate") => Some("diagram.mass.nominal_carbon"),
        Some("nominal_steel" | "nominal_aluminium" | "nominal_titanium") => Some("diagram.mass.nominal"),
        _ => None,
    };
    if let Some(note) = note {
        let density = lang.number(row["density_g_cm3"].as_f64().unwrap_or_default(), 2);
        let density = lang.f("diagram.mass.density", &[("density", &density)]);
        lines.push(format!("{density}, {}", lang.t(note)));
    }
    lines.extend(conflict_lines(lang, &row["conflict"]));
    lines.join("\n")
}

/// A choice against the catalogue's alloy, and what to do about it.
fn conflict_lines(lang: Lang, conflict: &Value) -> Vec<String> {
    let Some(note) = conflict_summary(lang, conflict) else { return Vec::new() };
    let name = |key: &str| material_label(lang, conflict[key].as_str().unwrap_or_default());
    // German writes its nouns with a capital inside a sentence too.
    let chosen = if lang == Lang::De { name("chosen") } else { name("chosen").to_lowercase() };
    vec![format!("⚠ {note}"), lang.f("diagram.mass.remedy", &[("stock", &name("stock_alloy")), ("chosen", &chosen)])]
}

/// A row with a choice not applied yet: no weight of the old one, and the
/// conflict the new one would have.
fn draft_reading(lang: Lang, rows: &[&Value], choice: &str) -> String {
    let mut lines = vec![lang.t("diagram.mass.recalc").to_owned()];
    for row in rows {
        let stock = row["stock_alloy"].as_str().filter(|stock| !choice.is_empty() && *stock != choice);
        if let Some(stock) = stock {
            let conflict = json!({"chosen": choice, "stock_alloy": stock, "stock_code": row["stock_code"]});
            lines.extend(conflict_lines(lang, &conflict));
            break;
        }
    }
    lines.join("\n")
}

/// Add the drawing, a row per tube (or per equal pair) and the subtotal.
#[inline(never)]
pub(in crate::forms) fn panel(c: &Ctx, report: &Value, form: &mut Form) {
    let lang = c.lang;
    let chosen = &c.geometry()["member_materials"];
    let rows = array(&report["members"]);
    let row = |member: &str| rows.iter().find(|r| r["member"] == member);
    // The rows in the plan's order: the report's, with an equal pair as one.
    let mut targets: Vec<(String, &Value)> = Vec::new();
    for r in rows {
        let member = r["member"].as_str().unwrap_or_default();
        match SIDES.iter().find(|(_, sides)| sides.contains(&member)) {
            Some((pair, [left, drive])) => {
                let split = c.sel.contains_key(&format!("mm.split.{pair}"));
                let both = row(left).zip(row(drive)).filter(|(a, b)| !split && same(lang, a, b));
                match both {
                    Some(_) if member == *left => targets.push((format!("pair.{pair}"), r)),
                    Some(_) => {}
                    None => targets.push((member.to_owned(), r)),
                }
            }
            None => targets.push((member.to_owned(), r)),
        }
    }
    let first = b'A' + form.fields.iter().filter(|f| f.anchor.is_some()).count() as u8;
    let lettered: Vec<(char, &str)> = targets.iter().zip(first..).map(|((target, _), l)| (char::from(l), target.as_str())).collect();
    let column = row("steering_column").map_or(&Value::Null, |r| &r["path"]);
    let (svg, marks) = drawing(c, column, &lettered);
    form.push(Field::new("mm.drawing", lang.t("diagram.mass.heading"), Kind::Diagram { svg, height: 320.0, marks }, ""));
    let mut options = vec![(String::new(), c.t("tube.authored.materialNone"))];
    options.extend(ALLOYS.iter().map(|m| (m.to_string(), material_label(lang, m))));
    let mut unapplied = false;
    for ((target, r), (letter, _)) in targets.iter().zip(&lettered) {
        let value = chosen[members(target)[0]].as_str().unwrap_or("");
        // What the person picked and has not applied, by the row's key: the draft may
        // not yet be refitted to rows that just arrived.
        let key = format!("mm.{target}");
        let typed = c.app.panel().and_then(|p| match p.draft_keys.iter().position(|k| *k == key) {
            Some(i) => p.draft.get(i),
            None => p.pending_drafts.get(&key),
        });
        let typed = typed.map(String::as_str).filter(|t| *t != value && (t.is_empty() || ALLOYS.contains(t)));
        let name = label(lang, c, target);
        let pair = target.strip_prefix("pair.");
        let picker = Field::new(key, &name, Kind::Choice(options.clone()), value);
        let text = match typed {
            Some(choice) => {
                unapplied = true;
                let rows: Vec<&Value> = members(target).iter().filter_map(|m| row(m)).collect();
                draft_reading(lang, &rows, choice)
            }
            None => reading(lang, r, pair.is_some()),
        };
        form.push(picker.letter(*letter).hint(text));
        if let Some(pair) = pair {
            let text = lang.f("diagram.mass.split", &[("member", &name)]);
            form.push(Field::new(format!("mm.split.{pair}"), text, Kind::Button, ""));
        }
        if !value.is_empty() {
            let text = lang.f("diagram.mass.reset", &[("member", &name)]);
            form.push(Field::new(format!("mm.reset.{target}"), text, Kind::Button, ""));
        }
    }
    let total = report["subtotal_mass_g"].as_f64().filter(|_| !unapplied).map_or("—".into(), |g| estimate_g(lang, g, 0));
    // What the sum misses is read with the sum, not among the panel's notes below.
    let count = report["missing_count"].as_u64().unwrap_or(0);
    let outside = lang.t("diagram.mass.outside");
    let left = if unapplied {
        format!("{}\n{outside}", lang.t("diagram.mass.recalc"))
    } else {
        format!("{}\n{outside}", lang.f("diagram.mass.missing", &[("count", &count.to_string())]))
    };
    let sum = if row("steering_column").is_some() { "diagram.mass.subtotal_column" } else { "diagram.mass.subtotal" };
    form.push(Field::new("mm.subtotal", lang.t(sum), Kind::Info, total).hint(left));
    // Until a material can be kept without one, choosing it gives a catalogue
    // front tube a profile of its own: say so on the first such picker.
    let own = &c.scene()["effective_geometry"]["tube_overrides"];
    let catalogue = |f: &Field| f.key.strip_prefix("mat.").is_some_and(|member| !own[member].is_object());
    if form.fields.iter().any(catalogue) {
        if let Some(first) = form.fields.iter_mut().find(|f| f.key.starts_with("mat.")) {
            first.hint = Some(lang.t("diagram.mass.front_replaces").to_owned());
        }
    }
}

/// Split a pair into its sides, or drop a row's choice: neither edits the project.
#[inline(never)]
pub(in crate::forms) fn action(app: &mut crate::app::BikeCraftApp, key: &str) {
    let typed = tubi::typed(app);
    if let Some(pair) = key.strip_prefix("mm.split.") {
        let value = typed.get(&format!("mm.pair.{pair}")).cloned().unwrap_or_default();
        let extra: Vec<(String, String)> = members(&format!("pair.{pair}")).iter().map(|m| (format!("mm.{m}"), value.clone())).collect();
        let key = key.to_owned();
        tubi::restructure(
            app,
            |sel| {
                sel.insert(key, "1".into());
            },
            &extra,
        );
    } else if let Some(target) = key.strip_prefix("mm.reset.") {
        tubi::restructure(app, |_| {}, &[(format!("mm.{target}"), String::new())]);
    }
}

/// The saved map with this Apply's choices, or nothing when no row changed. A choice
/// saved for a tube the frame does not have is left out: the core refuses the whole
/// map for it, and it has no row to clear it from.
#[inline(never)]
pub(in crate::forms) fn edit(d: &Draft) -> Option<Value> {
    let mut map: Map<String, Value> = d.geometry()["member_materials"].as_object().cloned().unwrap_or_default();
    let mut changed = false;
    for (f, value) in &d.edits {
        let Some(target) = f.key.strip_prefix("mm.") else { continue };
        for member in members(target) {
            match value.as_str().filter(|v| !v.is_empty()) {
                Some(alloy) => map.insert(member.to_owned(), json!(alloy)),
                None => map.remove(member),
            };
            changed = true;
        }
    }
    let document = d.doc();
    let frame = if document["frame"].is_object() { &document["frame"] } else { document };
    map.retain(|member, _| has_member(frame, member));
    changed.then(|| Value::Object(map))
}

// ----- the drawing --------------------------------------------------------------------------

type Point = [f64; 3];

fn point(v: &Value) -> Option<Point> {
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}

/// The solved path of a stay or a bridge; without a rear triangle, a plain one
/// from the rear axle, spread as a usual frame's.
fn path(scene: &Value, member: &str) -> Vec<Point> {
    let kind = if member.ends_with("bridge") { "bridges" } else { "stays" };
    let solved: Vec<Point> =
        array(&scene["rear_triangle"][kind][member]["sections"]).iter().filter_map(|s| point(&s["origin_mm"])).collect();
    // A rear triangle that leaves a stay out has none to draw.
    if solved.len() > 1 || kind == "bridges" || scene["rear_triangle"].is_object() {
        return solved;
    }
    let points = &scene["ground_points"];
    let joint = if member.starts_with("seat") { "seat_stay_joint" } else { "bb" };
    let side = if member.ends_with("left") { 1.0 } else { -1.0 };
    [("rear_axle", 67.5), (joint, 20.0)]
        .iter()
        .filter_map(|(name, y)| point(&points[name]).map(|p| [p[0], side * y, p[2]]))
        .collect()
}

/// Maps model coordinates into a box of the drawing.
struct Fit {
    scale: [f64; 2],
    offset: [f64; 2],
    axes: [usize; 2],
}

impl Fit {
    /// `uniform` keeps the proportions; a view from above stretches the width of
    /// the bike so the two sides stay apart.
    fn new(points: &[Point], axes: [usize; 2], [x, y, w, h]: [f64; 4], uniform: bool) -> Self {
        let range = |axis: usize| {
            points.iter().fold([f64::MAX, f64::MIN], |[lo, hi], p| [lo.min(p[axis]), hi.max(p[axis])])
        };
        let (a, b) = (range(axes[0]), range(axes[1]));
        let span = |r: [f64; 2]| (r[1] - r[0]).max(1.0);
        let mut scale = [w / span(a), h / span(b)];
        if uniform {
            scale = [scale[0].min(scale[1]); 2];
        }
        let offset = [x + w / 2.0 - (a[0] + a[1]) / 2.0 * scale[0], y + h / 2.0 + (b[0] + b[1]) / 2.0 * scale[1]];
        Self { scale, offset, axes }
    }

    fn at(&self, p: &Point) -> [f64; 2] {
        [self.offset[0] + p[self.axes[0]] * self.scale[0], self.offset[1] - p[self.axes[1]] * self.scale[1]]
    }
}

// A narrow card's width, so the words keep their size there.
const WIDTH: f64 = 270.0;
const HEIGHT: f64 = 340.0;

fn line(svg: &mut String, fit: &Fit, path: &[Point], strong: bool) {
    let style = if strong { r#"data-drawing-annotations="" stroke-width="4""# } else { r#"stroke-width="1.4" opacity=".7""# };
    let _ = write!(svg, "<polyline {style} points=\"");
    for p in path {
        let [x, y] = fit.at(p);
        let _ = write!(svg, "{x:.1},{y:.1} ");
    }
    svg.push_str("\"/>");
}

fn caption(svg: &mut String, x: f64, y: f64, text: &str) {
    let _ = write!(svg, r#"<text x="{x:.0}" y="{y:.0}" stroke="none" fill="black">{text}</text>"#);
}

/// The point at `fraction` of a path's length.
fn along(path: &[Point], fraction: f64) -> Option<Point> {
    let step = |a: &Point, b: &Point| (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
    let mut left: f64 = path.windows(2).map(|w| step(&w[0], &w[1])).sum::<f64>() * fraction;
    for w in path.windows(2) {
        let length = step(&w[0], &w[1]);
        if length >= left && length > 0.0 {
            return Some(std::array::from_fn(|i| w[0][i] + (w[1][i] - w[0][i]) * left / length));
        }
        left -= length;
    }
    path.last().copied()
}

/// The frame from the side with the head tube and the Long John column, then the
/// seat stays and the chainstays from above, each with its bridge.
fn drawing(c: &Ctx, column: &Value, lettered: &[(char, &str)]) -> (String, Vec<(char, [f32; 2])>) {
    let scene = c.scene();
    let at = |name: &str| point(&scene["ground_points"][name]);
    let segment = |a: &str, b: &str| -> Vec<Point> { at(a).into_iter().chain(at(b)).collect() };
    let head = segment("head_bottom", "head_top");
    // The column is solved in model coordinates, the scene's points stand on the ground:
    // the same frame tipped about the bottom bracket, by what its seat top shows.
    let geometry = &scene["effective_geometry"];
    let seat = geometry["seat_angle"].as_f64().zip(geometry["seat_length"].as_f64());
    let pose = at("seat_top").zip(seat).map(|(top, (angle, length))| {
        let (sin, cos) = angle.to_radians().sin_cos();
        GroundPose::from_pitch(top[2].atan2(top[0]) - (length * sin).atan2(-length * cos))
    });
    let column: Vec<Point> = array(column).iter().filter_map(point).map(|p| pose.map_or(p, |pose| pose.place(p))).collect();
    // Only the tubes this frame has: a Long John has no top or down tube.
    let topology = &c.geometry()["topology"];
    let frame: Vec<Vec<Point>> = [
        ("rear_axle", "bb", ""),
        ("bb", "seat_top", "omit_seat_tube"),
        ("seat_top", "head_top", "omit_top_tube"),
        ("bb", "head_bottom", "omit_down_tube"),
        ("rear_axle", "seat_stay_joint", ""),
        ("head_bottom", "front_axle", ""),
    ]
    .iter()
    .filter(|(_, _, omit)| topology[omit] != true)
    .map(|(a, b, _)| segment(a, b))
    .collect();
    let all: Vec<Point> = frame.iter().flatten().chain(&head).chain(&column).copied().collect();
    let side = Fit::new(&all, [0, 2], [20.0, 24.0, WIDTH - 40.0, 112.0], true);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" font-family="DejaVu Sans" font-size="13"><g stroke="black" fill="none" stroke-linecap="round">"#
    );
    caption(&mut svg, 6.0, 14.0, c.lang.t("diagram.mass.view.side"));
    for tube in &frame {
        line(&mut svg, &side, tube, false);
    }
    line(&mut svg, &side, &head, true);
    line(&mut svg, &side, &column, true);
    let mut places = Vec::new();
    for (member, tube) in [("head_tube", &head), ("steering_column", &column)] {
        // Beside the tube, so the letter does not hide the one it names.
        if let Some(p) = along(tube, 0.5) {
            let [x, y] = side.at(&p);
            places.push((member.to_owned(), [x + 16.0, y]));
        }
    }
    for (pair, sides, top) in [("seat", SIDES[0].1, 144.0), ("chain", SIDES[1].1, 244.0)] {
        let bridge = if pair == "seat" { "seat_bridge" } else { "chain_bridge" };
        let paths = [path(scene, sides[0]), path(scene, sides[1]), path(scene, bridge)];
        let all: Vec<Point> = paths.iter().flatten().copied().collect();
        if all.is_empty() {
            continue;
        }
        let fit = Fit::new(&all, [0, 1], [80.0, top + 28.0, WIDTH - 96.0, 60.0], false);
        caption(&mut svg, 6.0, top + 12.0, c.lang.t(&format!("diagram.mass.view.{pair}")));
        for p in &paths {
            line(&mut svg, &fit, p, true);
        }
        for (tube, side) in paths.iter().zip(["left", "right"]) {
            // At the dropout, where the two sides are furthest apart.
            if let Some(end) = tube.iter().min_by(|a, b| a[0].total_cmp(&b[0])) {
                caption(&mut svg, 6.0, fit.at(end)[1] + 4.0, c.lang.t(&format!("diagram.mass.{side}")));
            }
        }
        for (member, tube) in [(sides[0], &paths[0]), (sides[1], &paths[1]), (bridge, &paths[2])] {
            if let Some(p) = along(tube, 0.5) {
                // The bridge is short: its letter goes beside it.
                let [x, y] = fit.at(&p);
                places.push((member.to_owned(), [x + if member == bridge { 16.0 } else { 0.0 }, y]));
            }
        }
        // A pair's one letter sits between its sides, with a leader to each;
        // near the dropout, where they are apart.
        let target = format!("pair.{pair}");
        if lettered.iter().any(|(_, t)| *t == target) {
            let near_dropout = |tube: &[Point]| {
                let forward = tube.first()?[0] <= tube.last()?[0];
                along(tube, if forward { 0.3 } else { 0.7 }).map(|p| fit.at(&p))
            };
            if let Some((left, drive)) = near_dropout(&paths[0]).zip(near_dropout(&paths[1])) {
                let at = [(left[0] + drive[0]) / 2.0, (left[1] + drive[1]) / 2.0];
                for end in [left, drive] {
                    let _ = write!(svg, r#"<path stroke-width="1" d="M {:.1} {:.1} L {:.1} {:.1}"/>"#, at[0], at[1], end[0], end[1]);
                }
                places.push((target, at));
            }
        }
    }
    svg.push_str("</g></svg>");
    let marks = lettered
        .iter()
        .filter_map(|&(letter, target)| {
            let [x, y] = places.iter().find(|(m, _)| m == target)?.1;
            Some((letter, [(x / WIDTH) as f32, (y / HEIGHT) as f32]))
        })
        .collect();
    (svg, marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stay(mass_g: f64) -> Value {
        json!({"mass_g": mass_g, "material": "steel", "material_source": "chosen", "basis": "modelled_stock",
            "excluded": ["mitres"], "density_g_cm3": 7.85, "density_basis": "nominal_steel", "conflict": null})
    }

    #[test]
    fn a_pair_is_one_row_only_when_both_sides_read_the_same() {
        let a = stay(100.0);
        assert!(same(Lang::It, &a, &a.clone()));
        // 100 g and 101 g on screen.
        assert!(!same(Lang::It, &stay(100.46), &stay(100.54)));
        for (key, value) in [("basis", json!("unavailable")), ("excluded", json!([])), ("density_basis", json!("nominal_titanium"))] {
            let mut b = a.clone();
            b[key] = value;
            assert!(!same(Lang::It, &a, &b), "{key}");
        }
    }

    #[test]
    fn basis_and_density_are_read_from_the_report() {
        let words = |row: &Value| reading(Lang::It, row, false);
        // A basis that is not a modelled tube claims none, whatever the mass says.
        let mut row = stay(100.0);
        assert!(words(&row).contains("Tubo modellato; non contati: intagli"), "{}", words(&row));
        row["basis"] = json!("unavailable");
        assert!(!words(&row).contains("Tubo modellato"), "{}", words(&row));
        // The density note follows its own basis, not the alloy.
        let mut row = stay(100.0);
        assert!(words(&row).contains("7,85 g/cm³, valore nominale") && !words(&row).contains("laminato"), "{}", words(&row));
        row["density_basis"] = json!("nominal_composite_not_laminate");
        assert!(words(&row).contains("7,85 g/cm³, composito nominale, non un laminato"), "{}", words(&row));
        row["material"] = json!("carbon");
        row["density_basis"] = Value::Null;
        assert!(!words(&row).contains("g/cm³"), "{}", words(&row));
    }
}
