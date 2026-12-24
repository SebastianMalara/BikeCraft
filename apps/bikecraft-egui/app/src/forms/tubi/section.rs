//! The selected tube, in developed millimetres. Use the same trimmed stock,
//! section planes and workshop cut list as the drawing.
use super::*;
use crate::{engine::Engine, workspace::part_label};
use std::fmt::Write as _;

pub(crate) fn station_label(c: &Ctx, at: f64) -> String {
    for (pos, key) in [(0., "section.start"), (0.5, "section.middle"), (1., "section.end")] {
        if (at - pos).abs() < 1e-8 {
            return c.t(key);
        }
    }
    format!("{}%", format(c.lang, c.units, Unit::Plain, at * 100.))
}

pub(super) fn samples(c: &Ctx, id: &str, length: f64) -> Vec<(f64, Section)> {
    let custom = &c.scene()["tubing"][id];
    let mut rows = Vec::new();
    if let Some(planes) = custom["stations"].as_array() {
        for s in planes.iter().chain(
            custom["sections"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|s| (s["s_mm"].as_f64().unwrap_or_default() - length / 2.).abs() < 1e-8),
        ) {
            if let Some(mm) = s["s_mm"].as_f64() {
                rows.push((mm / length, Section::of(&s["section"])));
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    } else {
        let d = &c.scene()["tube_details"][id];
        let Some(w) = d["diameters"][0].as_f64() else { return rows };
        let round = |width, wall| Section { width, height: width, wall, corner: 0., preset: "round".into() };
        for s in d["profile"].as_array().into_iter().flatten() {
            if let (Some(mm), Some(t)) = (s[0].as_f64(), s[1].as_f64()) {
                rows.push((mm / length, round(w, t)));
            }
        }
        if rows.is_empty() {
            let end = if id == "head_tube" { d["diameters"][1].as_f64().unwrap_or(w) } else { w };
            for (at, width) in [(0., w), (1., end)] {
                let t = d["wall"].as_f64().or_else(|| Some((width - d["bore"].as_f64()?) / 2.));
                if let Some(t) = t {
                    rows.push((at, round(width, t)));
                }
            }
        }
        if let Some(i) = rows.windows(2).position(|p| p[0].0 < 0.5 && p[1].0 > 0.5) {
            let ((a, x), (b, y)) = (&rows[i], &rows[i + 1]);
            let lerp = |u: f64, v: f64| u + (v - u) * (0.5 - a) / (b - a);
            rows.insert(i + 1, (0.5, round(lerp(x.width, y.width), lerp(x.wall, y.wall))));
        }
    }
    rows.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-8);
    rows
}

/// Dimensions are in local axes. Both outlines use the same isotropic scale.
/// The separate wall detail is always labelled with its magnification.
fn outline(s: &Section, plane: &Value, roll: f64) -> (String, f64) {
    let k = 112. / s.width.hypot(s.height);
    let (a, b, t) = (s.width * k / 2., s.height * k / 2., s.wall * k);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 260 210" font-family="DejaVu Sans" font-size="12" text-anchor="middle"><g transform="translate(130 98) rotate({roll})"><path d="M-65 0H65 M0 -65V65" stroke="black" opacity=".45" stroke-dasharray="9 3 2 3"/>"#
    );
    for (name, fill, d) in [("outer", "black", 0.), ("inner", "white", t)] {
        if t <= 0. {
            write!(svg, r#"<ellipse rx="{a}" ry="{b}" fill="none" stroke="black"/>"#).unwrap();
            break;
        }
        if let Some(points) = plane[name].as_array().filter(|_| !matches!(s.preset.as_str(), "round" | "oval")) {
            write!(svg, r#"<polygon fill="{fill}" points=""#).unwrap();
            for p in points {
                write!(svg, "{:.2},{:.2} ", -k * p[0].as_f64().unwrap_or_default(), -k * p[1].as_f64().unwrap_or_default()).unwrap();
            }
            svg.push_str("\"/>");
        } else {
            write!(svg, r#"<ellipse rx="{}" ry="{}" fill="{fill}"/>"#, a - d, b - d).unwrap();
        }
    }
    (svg, k)
}

fn drawing(c: &Ctx, s: &Section, plane: &Value, roll: f64) -> String {
    let (mut svg, k) = outline(s, plane, roll);
    let (a, b, t) = (s.width * k / 2., s.height * k / 2., s.wall * k);
    for (rotation, x, y, v) in [(0, a, b, s.width), (-90, b, a, s.height)] {
        let edge = y + 14.;
        let label = c.units.format(v, c.lang);
        write!(svg,r#"<g transform="rotate({rotation})"><path fill="none" stroke="black" stroke-width=".8" d="M-{x} -{y}V-{} M{x} -{y}V-{} M-{x} -{edge}H{x}"/><path d="M-{x} -{edge}l6 -2v4z M{x} -{edge}l-6 -2v4z"/><text y="-{}">{label}</text></g>"#,edge+4.,edge+4.,edge+4.).unwrap();
    }
    if t >= 8. {
        svg.push_str("</g></svg>");
        return svg;
    }
    let zoom = (8. / t).ceil();
    write!(
        svg,
        r#"</g><rect x="14" y="188" width="32" height="{}" fill="black"/><text x="146" y="197">{} ×{zoom} · {}</text></svg>"#,
        zoom * t,
        c.t("section.wall"),
        c.mm(Some(s.wall))
    )
    .unwrap();
    svg
}

fn longitudinal(rows: &[(f64, Section)], selected: usize) -> String {
    let k = 36. / rows.iter().map(|(_, s)| s.height).fold(1., f64::max);
    let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 260 60"><g stroke="black" fill="none">"#);
    for (inset, style) in [(0., r#"stroke-width="1.5""#), (1., r#"stroke-dasharray="4 2" stroke-width=".8""#)] {
        for sign in [-1., 1.] {
            write!(svg, "<polyline {style} points=\"").unwrap();
            for (at, s) in rows {
                write!(svg, "{:.2},{:.2} ", 10. + 240. * at, 30. + sign * k * (s.height / 2. - inset * s.wall)).unwrap();
            }
            svg.push_str("\"/>");
        }
    }
    for (i, (at, _)) in rows.iter().enumerate() {
        let style = if i == selected { r#"data-drawing-annotations="" stroke-width="3""# } else { r#"opacity=".45""# };
        write!(svg, r#"<path {style} d="M{} 4v52"/>"#, 10. + 240. * at).unwrap();
    }
    svg.push_str("</g></svg>");
    svg
}

pub(crate) fn inspector(c: &Ctx, id: &str) -> Form {
    let report = crate::forms::ciclista::cached(c, "inspection", "frame.workshop", json!({})).ok();
    let m = report.as_ref().and_then(|r| r["cutlist"]["members"].as_array()?.iter().find(|m| m["id"] == id)).unwrap_or(&Value::Null);
    let custom = &c.scene()["tubing"][id];
    let stock = &c.scene()["effective_geometry"][id];
    let code = stock["code"].as_str().filter(|_| custom.is_null());
    let cc = m["center_to_center_mm"].as_f64().or_else(|| c.app.doc().drawing.parts.iter().find(|p| p.id == id)?.length);
    let length = custom["path"]["length_mm"].as_f64().or(m["developed_length_mm"].as_f64()).or(cc);
    let mut f = Form { read_only: true, ..Default::default() };
    let missing = || c.t("section.missing");
    let mm = |v: Option<f64>| v.map_or_else(missing, |v| c.mm(Some(v)));
    if let Some(target) = c.app.panel().and_then(|p| p.target).filter(|target| Engine::editable(c.scene(), &c.app.doc().document, target)) {
        f.read_only = false;
        f.push(c.num(target, bikecraft_presentation::standard_dimensions::message(target), Unit::Mm, c.app.reading_value(target)));
    }
    if f.read_only || c.app.panel().and_then(|p| p.target) != Some("top_tube") {
        f.info("cc", &c.t("shop.cc"), mm(cc));
    }
    // A pinned part names its library revision (#311); catalogue stock its code.
    let revision = stock["revision"].as_u64();
    let source = code.map_or_else(
        || c.t("section.custom"),
        |s| match (bikecraft_core::parts::split_pin(s), revision) {
            (Some((reference, _)), Some(rev)) => c.lang.f("section.myPart", &[("part", reference), ("revision", &rev.to_string())]),
            _ => format!("{} · {}", c.t("section.catalog"), bikecraft_core::parts::label(s)),
        },
    );
    f.heading(&format!("{} · {source}", part_label(c.lang, id)));
    let rows = length.filter(|v| *v > 0.).map(|l| samples(c, id, l)).unwrap_or_default();
    let pick = c.sel("station", "0");
    let selected = pick.parse::<usize>().ok().filter(|&i| i < rows.len()).unwrap_or_default();
    if let Some((at, s)) = rows.get(selected) {
        let options = rows.iter().enumerate().map(|(i, (at, _))| (i.to_string(), station_label(c, *at))).collect();
        f.push(Field::new("station", "", Kind::Chips(options), selected.to_string()).behaviour(Behaviour::Selector));
        let plane = custom["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| (p["s_mm"].as_f64().unwrap_or_default() - at * length.unwrap_or_default()).abs() < 1e-7);
        let roll = c.scene()["effective_geometry"]["tube_overrides"][id]["roll_deg"].as_f64().unwrap_or_default();
        let svg = drawing(c, s, &plane.unwrap_or(&Value::Null)["section"], roll);
        f.push(Field::new("section", "", Kind::Diagram { svg, height: 218., marks: vec![] }, ""));
        f.push(Field::new("longitudinal", "", Kind::Diagram { svg: longitudinal(&rows, selected), height: 68., marks: vec![] }, ""));
        f.info("s", &c.t("tube.sectionPosition"), mm(length.map(|v| at * v)));
        f.info("outside", &c.t("tube.section"), format!("{} × {}", c.units.format(s.width, c.lang), mm(Some(s.height))));
        f.info("wall", &c.t("section.wall"), mm(Some(s.wall)));
        if custom.is_object() {
            f.info("roll", &c.t("tube.roll"), format!("{}°", c.lang.number(roll, 1)));
        }
        if PROFILE_MEMBERS.contains(&id) {
            f.push(Field::new("edit_profile", c.t("section.edit"), Kind::Button, at.to_string()));
        }
    } else {
        for (key, label) in [("outside", "tube.section"), ("wall", "section.wall")] {
            f.info(key, &c.t(label), missing());
        }
    }
    for (key, label) in [("finished_mm", "shop.finishedLength"), ("rough_cut_mm", "section.cut")] {
        f.info(key, &c.t(label), mm(m["lengths"][key].as_f64()));
    }
    let mut walls = rows.iter().map(|(_, s)| c.units.format(s.wall, c.lang)).collect::<Vec<_>>();
    walls.dedup();
    let butting = if !rows.is_empty() && (code.is_some() || custom.is_object()) {
        format!("{} {}", walls.join(" · "), c.units.suffix())
    } else {
        c.t("section.unknown")
    };
    f.info("butting", &c.t("section.butting"), butting);
    // Stock mass: a pinned part's stated material, or the closed catalogue
    // source-ID table for unpinned stock (none: unavailable, no steel fallback).
    let parts_used = c.scene()["effective_geometry"]["parts_used"].as_object();
    let pinned = code.and_then(|code| parts_used?.get(code));
    let material = pinned.map_or_else(
        || {
            let tube = bikecraft_core::parts::stock(parts_used, code?, c.app.engine.resources()).ok()?;
            bikecraft_core::member_mass::straight_tube_alloy(&tube)
        },
        |pin| bikecraft_core::parts::tube_material(&pin["part"]["record"]),
    );
    let mass_role = bikecraft_core::member_mass::member_role_id(id);
    let in_mass_report = bikecraft_core::member_mass::REPORT_ORDER.contains(&mass_role);
    let mass = custom["estimated_mass_g"]
        .as_f64()
        .or_else(|| c.scene()["tube_details"][id]["fabrication"]["estimated_mass_g"].as_f64())
        .or_else(|| {
            let tube = bikecraft_core::parts::stock(parts_used, code?, c.app.engine.resources()).ok()?;
            let density = serde_json::from_value::<bikecraft_core::tubing::TubeMaterial>(json!(material?)).ok()?.density_g_cm3();
            let profile: Vec<_> = rows.iter().map(|(at, s)| (at * length.unwrap_or_default(), s.wall)).collect();
            let volume = bikecraft_core::catalog::tube_volume(&tube, &profile).ok()?;
            (volume > 0.).then(|| volume * density / 1000.)
        });
    let mut estimate = match (mass, code.is_some() && material.is_none()) {
        (Some(v), _) => c.lang.f("section.mass", &[("mass", &format!("{v:.0}"))]),
        (None, true) => c.t("section.materialUnknown"),
        (None, false) => missing(),
    };
    if code.is_some() && mass.is_some() {
        let basis = match (pinned, material) {
            (Some(_), Some(m)) => c.t(&format!("tube.authored.material.{m}")),
            (Some(_), None) => c.t("section.materialUnknown"),
            (None, Some("steel")) => c.t("section.steel"),
            (None, Some(m)) => c.t(&format!("tube.authored.material.{m}")),
            (None, None) => c.t("section.materialUnknown"),
        };
        estimate.push_str(&format!(" · {basis}"));
    }
    let mut conflict_note = None;
    if in_mass_report && custom.is_null() {
        match crate::forms::member_mass_door::report(c.app) {
            Some(Ok(rep)) => {
                if let Some(row) = crate::forms::member_mass_door::find_row(&rep, mass_role) {
                    if let Some(v) = row["mass_g"].as_f64() {
                        estimate = c.lang.f("section.mass", &[("mass", &format!("{v:.0}"))]);
                        if let Some(m) = row["material"].as_str() {
                            estimate.push_str(&format!(" · {}", c.t(&format!("tube.authored.material.{m}"))));
                        }
                    } else if let Some(reason) = row["unavailable_reason"].as_str() {
                        estimate = format!("{} · {reason}", missing());
                    }
                    conflict_note = crate::forms::member_mass_door::conflict_summary(&row["conflict"]);
                }
            }
            Some(Err(err)) => estimate = err,
            None => {
                let status = crate::forms::member_mass_door::status();
                crate::forms::componenti::deferred::waiting_form(
                    &mut f,
                    status,
                    c.t("parts.loading"),
                    c.t("parts.failed"),
                    c.t("parts.retry"),
                );
            }
        }
    }
    f.info("mass", &c.t("strip.loads"), estimate);
    if let Some(note) = conflict_note {
        f.notes.push(format!("⚠ {note}"));
    }
    for (i, key) in ["section.jointStart", "section.jointEnd"].iter().enumerate() {
        let joint = match id {
            "top_tube" => Some(["top_seat", "top_head"][i]),
            "down_tube" => Some(["down_bb_seat", "down_head"][i]),
            "seat_tube" => Some(["down_bb_seat", "top_seat"][i]),
            "head_tube" => Some(["down_head", "top_head"][i]),
            _ => m["cuts"][i]["joint"].as_str(),
        };
        let joining = &c.geometry()["joining"];
        let method = joint.map_or_else(missing, |j| {
            joining["joints"][j]["method"]
                .as_str()
                .or(joining["default"]["method"].as_str())
                .or(m["cuts"][i]["method"].as_str())
                .map_or_else(|| c.t("joints.unset"), |method| c.t(&format!("joints.method.{method}")))
        });
        f.info(key, &c.t(key), method);
    }
    f
}

/// Active station metadata for the shared `tube_profile` diagram so pinned
/// badges, captions and `sketch` always agree on the selected station and mode.
pub(crate) struct ProfileViewState {
    pub member: String,
    pub station_key: String,
    pub nodes: bool,
    pub reverse: bool,
    pub width_key: &'static str,
    pub height_key: &'static str,
}

fn sorted_positions<'a>(c: &Ctx, p: &'a Profile, d: &Draft) -> (Vec<(f64, &'a StationRow)>, usize, f64, f64, f64) {
    let stock = d.num("stock_length_mm", Unit::Mm).filter(|v| *v > 0.).unwrap_or(1.);
    let reverse = !p.nodes && d.text("reverse").as_deref() == Some("true");
    let trim = d.num("trim_start_mm", Unit::Mm).unwrap_or_default();
    let length = c.scene()["tubing"][&p.member]["path"]["length_mm"].as_f64().unwrap_or(stock);
    let wanted = c.sel("at", "0").parse::<f64>().unwrap_or_default();
    let target = if p.nodes { wanted } else { (trim + wanted * length) / stock };
    let mut positions = Vec::new();
    for row in &p.rows {
        let pos = match row.node {
            Node::Start => 0.,
            Node::Middle => 0.5,
            Node::End => 1.,
            Node::Station => {
                let pos = d.num(&format!("{}.pos", row.key), if p.nodes { Unit::Pct } else { Unit::Mm }).unwrap_or_default();
                if p.nodes {
                    pos
                } else {
                    pos / stock
                }
            }
        };
        positions.push((if reverse { 1. - pos } else { pos }, row));
    }
    positions.sort_by(|a, b| a.0.total_cmp(&b.0));
    let selected = positions
        .iter()
        .position(|(_, r)| c.sel.get("station") == Some(&r.key))
        .or_else(|| {
            positions.iter().enumerate().min_by(|(_, a), (_, b)| (a.0 - target).abs().total_cmp(&(b.0 - target).abs())).map(|(i, _)| i)
        })
        .unwrap_or_default();
    (positions, selected, stock, trim, length)
}

pub(crate) fn profile_state(app: &BikeCraftApp, form: &Form, draft: &[String]) -> Option<ProfileViewState> {
    let c = super::super::ciclista::context(app);
    let p = profile_model(&c);
    let d = Draft { app, cmd: "profile", form, draft, sel: c.sel, edits: vec![], error_field: Default::default() };
    let (positions, selected, ..) = sorted_positions(&c, &p, &d);
    let (_, row) = positions.get(selected)?;
    let station_key = row.key.clone();
    let preset = d.text(&format!("{station_key}.shape")).filter(|s| !s.is_empty()).unwrap_or_else(|| row.section.preset.clone());
    let width_key = width_label(&preset);
    let height_key = if preset == "aero" { "tube.chord" } else { "tube.height" };
    let reverse = !p.nodes && d.text("reverse").as_deref() == Some("true");
    Some(ProfileViewState { member: p.member, station_key, nodes: p.nodes, reverse, width_key, height_key })
}

/// Keep all station fields in the draft for Apply, while presenting one set.
/// The preview is built only by the UI, never while checking for pending edits.
pub(crate) fn sketch(app: &BikeCraftApp, ui: &egui::Ui, form: &Form, draft: &[String]) -> Form {
    let c = super::super::ciclista::context(app);
    let p = profile_model(&c);
    let d = Draft { app, cmd: "profile", form, draft, sel: c.sel, edits: vec![], error_field: Default::default() };
    let (positions, selected, stock, trim, length) = sorted_positions(&c, &p, &d);
    let Some((_, row)) = positions.get(selected) else { return form.clone() };
    let key = &row.key;
    let mut view = form.clone();
    let mut options = Vec::new();
    let mut rows = Vec::new();
    let mut plane = Value::Null;
    let mut error = None;
    for &(at, r) in &positions {
        let cache = egui::Id::NULL.with(("station", app.panel().unwrap().opened, &p.base, &r.key));
        let check = validate(&d, r);
        let mut label = station_label(&c, at);
        let s = match check {
            Ok((s, outline)) => {
                if r.key == *key {
                    plane = outline;
                }
                ui.data_mut(|m| m.insert_temp(cache, s.clone()));
                s
            }
            Err(reason) => {
                label.push_str(" !");
                let last = ui.data(|m| m.get_temp::<Section>(cache)).unwrap_or_else(|| r.section.clone());
                if r.key == *key {
                    error = Some(reason);
                    plane = last.outline().unwrap_or_default();
                }
                last
            }
        };
        options.push((r.key.clone(), label));
        rows.push((at.clamp(0., 1.), s));
    }
    if rows.len() <= MAX_STATION_ROWS && !c.locked() {
        options.push(("add_station".into(), c.t("section.add")));
    }
    let s = &rows[selected].1;
    let roll = d.num("roll_deg", Unit::Deg).unwrap_or_default();
    let mut side = longitudinal(&rows, selected);
    if !p.nodes {
        let x = 10. + 240. * (trim / stock).clamp(0., 1.);
        let width = (240. * length / stock).clamp(0., 250. - x);
        side.truncate(side.len() - 6);
        write!(side, r#"<path data-drawing-annotations="" stroke="black" stroke-width="3" d="M{x} 58h{width}"/></svg>"#).unwrap();
    }
    let preset = d.text(&format!("{key}.shape")).unwrap_or_default();
    for f in &mut view.fields {
        match f.key.as_str() {
            "station" => {
                f.kind = Kind::Chips(std::mem::take(&mut options));
                f.value = key.clone();
            }
            "longitudinal" => {
                if let Kind::Diagram { svg, .. } = &mut f.kind {
                    *svg = std::mem::take(&mut side);
                }
            }
            "sketch" => {
                // Keep only the draggable W/H resize handles on the live preview;
                // static t/r and all other dimension badges live on the shared diagram.
                let marks = vec![('W', [0.85, 0.46]), ('H', [0.5, 0.07])];
                f.kind = Kind::Diagram { svg: drawing(&c, s, &plane, roll), height: 218., marks };
                f.hint = Some(c.t("section.resize"));
                if error.is_some() {
                    f.error = Some(c.t("section.last"));
                }
            }
            _ => {
                let Some((station, field)) = f.key.split_once('.') else { continue };
                if !station.starts_with(['s', 'n']) || station.starts_with("nb") {
                    continue;
                }
                if station != key {
                    f.kind = Kind::Hidden;
                    continue;
                }
                if field == "width_mm" {
                    f.label = super::super::clean(&c.t(width_label(&preset)));
                } else if field == "height_mm" {
                    f.label = super::super::clean(&c.t(if preset == "aero" { "tube.chord" } else { "tube.height" }));
                }
                f.letter = match field {
                    "pos" => Some('B'),
                    "width_mm" => Some('W'),
                    "height_mm" => Some('H'),
                    "wall_mm" => Some('t'),
                    "corner_radius_mm" => Some('r'),
                    _ => None,
                };
                if let Some((_, why)) = error.as_ref().filter(|(k, _)| *k == field) {
                    f.error = Some(why.clone());
                }
            }
        }
    }
    view
}

impl Section {
    fn outline(&self) -> Result<Value, String> {
        bikecraft_core::tubing::Station {
            s_mm: 0.,
            kind: stored_kind(&self.preset).into(),
            width_mm: self.width,
            height_mm: self.height,
            wall_mm: self.wall,
            corner_radius_mm: self.corner,
        }
        .preview()
        .map_err(|e| e.message)
    }
}

fn validate(d: &Draft, row: &StationRow) -> Result<(Section, Value), (&'static str, String)> {
    let lang = d.app.lang();
    for (field, limit) in [("width_mm", 200.), ("height_mm", 200.), ("wall_mm", 100.), ("corner_radius_mm", 100.)] {
        let value = d.num(&format!("{}.{field}", row.key), Unit::Mm);
        if !value.is_some_and(|v| v <= limit && (v > 0. || (field == "corner_radius_mm" && v == 0.))) {
            return Err((
                field,
                lang.f("geometry.range.closed", &[("field", lang.t("tube.section")), ("min", "0"), ("max", &ctx(d).mm(Some(limit)))]),
            ));
        }
    }
    let mut s = read_section(d, row).map_err(|e| ("width_mm", e))?;
    if matches!(s.preset.as_str(), "round" | "square") {
        s.height = s.width;
    }
    if stored_kind(&s.preset) != "rectangular" {
        s.corner = 0.;
    }
    if 2. * s.wall >= s.width.min(s.height) {
        return Err(("wall_mm", lang.t("section.bore").into()));
    }
    if s.preset == "aero" && s.height <= s.width + 0.1 {
        return Err(("height_mm", lang.f("section.chord", &[("gap", &ctx(d).mm(Some(0.1)))])));
    }
    let outline = s.outline().map_err(|_| ("corner_radius_mm", lang.t("section.corner").into()))?;
    Ok((s, outline))
}

fn snap(start: f64, delta: f64, shift: bool) -> f64 {
    let step = if shift { 0.1 } else { 0.5 };
    (((start + delta * 0.25) / step).round() * step).clamp(step, 200.)
}

/// Absolute displacement from press: independent of frame rate and snap changes.
/// Keep the snapped width or height in the panel draft.
pub(crate) fn resize(app: &BikeCraftApp, ui: &egui::Ui, response: &egui::Response, letter: char, index: usize) -> Option<(usize, String)> {
    let units = app.settings.units;
    let id = response.id.with("resize");
    if response.drag_started() {
        let start = parse(units, Unit::Mm, app.panel()?.draft.get(index)?)?;
        ui.data_mut(|m| m.insert_temp(id, start));
    }
    let start = ui.data(|m| m.get_temp::<f64>(id))?;
    if response.drag_stopped() {
        return Some((index, app.panel()?.draft.get(index)?.clone()));
    }
    let delta = response.total_drag_delta()?;
    let value = snap(start, if letter == 'W' { delta.x } else { -delta.y } as f64, ui.input(|i| i.modifiers.shift));
    let text =
        if units == crate::settings::Units::Inches { app.lang().number(units.show(value), 5) } else { units.format(value, app.lang()) };
    ui.painter().text(
        response.rect.center() + egui::vec2(0., 20.),
        egui::Align2::CENTER_CENTER,
        format!("{text} {}", units.suffix()),
        egui::FontId::proportional(13.),
        app.tokens.accent,
    );
    Some((index, text))
}

/// Linked axes for equal-sided presets. A deliberate independent height edit
/// makes an oval or rectangle. Uniform sections share the same typed values.
pub(crate) fn sync_fields(app: &BikeCraftApp, form: &Form, draft: &mut [String]) {
    let before = &app.panel().unwrap().draft;
    let Some(active) = form.field("station") else { return };
    let index = |field: &str| form.fields.iter().position(|f| f.key == format!("{}.{field}", active.value)).unwrap();
    let (shape, w, h, r) = (index("shape"), index("width_mm"), index("height_mm"), index("corner_radius_mm"));
    let uniform = form.fields.iter().position(|f| f.key == "uniform").unwrap();
    if draft == before {
        return;
    }
    if before[r] != draft[r] && stored_kind(&draft[shape]) != "rectangular" {
        draft[shape] = "rectangular".into();
    }
    if matches!(draft[shape].as_str(), "round" | "square") {
        if before[h] != draft[h] && draft[h] != draft[w] {
            draft[shape] = if draft[shape] == "round" { "oval" } else { "rectangular" }.into();
        } else if before[w] != draft[w] || before[shape] != draft[shape] {
            draft[h] = draft[w].clone();
        }
    }
    if before[shape] != draft[shape] && draft[shape] == "aero" {
        let units = app.settings.units;
        let width = parse(units, Unit::Mm, &draft[w]).unwrap_or_default();
        if parse(units, Unit::Mm, &draft[h]).unwrap_or_default() <= width + 0.1 {
            draft[h] = units.format((1.5 * width).min(200.), app.lang());
        }
    }
    if draft[uniform] == "true" {
        for suffix in ["shape", "width_mm", "height_mm", "wall_mm", "corner_radius_mm"] {
            let from = index(suffix);
            if draft[from] == before[from] && draft[uniform] == before[uniform] {
                continue;
            }
            for (i, f) in form.fields.iter().enumerate() {
                if f.key.split_once('.').is_some_and(|(_, field)| field == suffix) {
                    draft[i] = draft[from].clone();
                }
            }
        }
    }
}

#[test]
fn section_drag_snaps_in_millimetres() {
    assert_eq!(snap(32., 9., false), 34.5);
    assert!((snap(32., 9., true) - 34.3).abs() < 1e-8);
    assert_eq!(snap(2., -30., false), 0.5);
}

/// Placement uses the projected top as zero and tangent × top as the
/// positive quarter turn. Looking along the tube, that is clockwise.
pub(crate) fn placement(c: &Ctx, r: &Value) -> Option<String> {
    placement_view(c, r, None)
}

pub(crate) fn placement_view(c: &Ctx, r: &Value, opposite: Option<&Value>) -> Option<String> {
    let host = r["host"].as_str()?;
    let station = r["station_mm"].as_f64()?;
    let angle = r["angle_deg"].as_f64()?;
    let custom = &c.scene()["effective_geometry"]["tube_overrides"][host];
    let (s, plane, roll, radius) = if custom.is_object() {
        let stock: bikecraft_core::tubing::TubeOverride = serde_json::from_value(custom.clone()).ok()?;
        let path = c.scene()["tubing"][host]["path"]["points"].as_array()?;
        let point = |p: &Value| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]);
        let plane = stock.section_at(point(path.first()?)?, point(path.last()?)?, station).ok()?;
        let radial = point(&r["radial"])?;
        let dot = |p: [f64; 3]| p.into_iter().zip(radial).map(|(x, y)| x * y).sum::<f64>();
        let roll = angle + dot(point(&plane["axis_u"])?).atan2(dot(point(&plane["axis_v"])?)).to_degrees();
        let radius = dot(point(&r["surface_mm"])?) - dot(point(&plane["origin_mm"])?);
        (Section::of(&plane["section"]), plane, roll, radius)
    } else {
        let radius = r["perimeter_length_mm"].as_f64()? / std::f64::consts::TAU;
        let d = &c.scene()["tube_details"][host];
        let profile = d["profile"].as_array().and_then(|a| {
            a.windows(2).find_map(|pair| {
                let (a, b) = (pair[0][0].as_f64()?, pair[1][0].as_f64()?);
                let (x, y) = (pair[0][1].as_f64()?, pair[1][1].as_f64()?);
                (a <= station && station <= b && a < b).then(|| x + (y - x) * (station - a) / (b - a))
            })
        });
        let wall = profile.or(d["wall"].as_f64()).or_else(|| Some(radius - d["bore"].as_f64()? / 2.)).unwrap_or_default();
        (Section { width: 2. * radius, height: 2. * radius, wall, corner: 0., preset: "round".into() }, Value::Null, 0., radius)
    };
    let (mut svg, k) = outline(&s, &plane["section"], roll);
    let (sin, cos) = angle.to_radians().sin_cos();
    let (x, y) = (130. + k * radius * sin, 98. - k * radius * cos);
    if let Some(other) = opposite {
        let (sn, cs) = other["angle_deg"].as_f64()?.to_radians().sin_cos();
        let other_r = if custom.is_object() {
            (0..3).map(|i| Some((other["surface_mm"][i].as_f64()? - plane["origin_mm"][i].as_f64()?).powi(2))).sum::<Option<f64>>()?.sqrt()
        } else {
            radius
        };
        let (u, v) = (130. + k * other_r * sn, 98. - k * other_r * cs);
        write!(svg,r#"</g><text x="130" y="18">TOP · 0°</text><path data-drawing-annotations="" stroke="black" stroke-width="2" d="M{x} {y}L130 98L{u} {v}"/><circle cx="{x}" cy="{y}" r="5" data-theme="marker" stroke="white"/><circle cx="{u}" cy="{v}" r="5" data-theme="marker" stroke="white"/><text x="31" y="102">{}</text><text x="229" y="102">{}</text><text x="130" y="188">BB → HT · {}</text></svg>"#,c.t("pair.left"),c.t("pair.drive"),c.mm(Some(station))).unwrap();
        return Some(svg);
    }
    write!(svg,r#"</g><text x="130" y="20">0°</text><path d="M130 27 A71 71 0 0 1 201 98" fill="none" stroke="black"/><path d="M201 99l-5 -9h9z"/><path data-drawing-annotations="" stroke="black" stroke-width="2" d="M130 98L{x:.2} {y:.2}"/><circle cx="{x:.2}" cy="{y:.2}" r="5" data-theme="marker" stroke="white" fill="black"/><text x="130" y="191">{angle:.1}° · {}</text></svg>"#, c.mm(Some(station))).unwrap();
    Some(svg)
}

pub(crate) fn tool_view(c: &Ctx, angle: f64) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 260 84" font-family="DejaVu Sans" font-size="12"><path d="M67 72V10" stroke="black" stroke-dasharray="4 2"/><path data-drawing-annotations="" d="M67 72V10" transform="rotate({angle} 67 72)" stroke="black" stroke-width="2"/><text x="75" y="12">{}</text><text x="133" y="55">{}</text><text x="133" y="72">{angle:.1}°</text></svg>"#,
        c.t("section.normal"),
        c.t("section.axis")
    )
}
