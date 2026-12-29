//! Fabrication and frame drawings loaded with the panel-diagram module.

use egui::{Id, Ui};

use super::{text, Slot, Spec};
use crate::{
    app::BikeCraftApp,
    forms::{Form, Kind},
    i18n::Lang,
};

/// Choose a diagram group without changing the form or its draft indices.
#[inline(never)]
pub(in crate::forms) fn group(app: &BikeCraftApp, ui: &mut Ui, form: &Form, opened: u64) -> (usize, &'static str) {
    let root = form.diagram.unwrap();
    let groups = std::iter::once((0, root, app.lang().t(if root == "frame_joints" { "joints.default" } else { "features.preset" })))
        .chain(form.fields.iter().enumerate().filter_map(|(i, f)| {
            let Kind::PanelDiagram(view) = f.kind else { return None };
            let title = form.fields.get(i + 1).map_or("", |next| next.label.as_str());
            Some((i + 1, view, title))
        }))
        .collect::<Vec<_>>();
    let first = usize::from(root == "frame_sleeves");
    let id = Id::NULL.with(("frame-group", opened));
    let selected = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(first).clamp(first, groups.len().saturating_sub(1));
    let pending = app.panel().and_then(|p| p.focus);
    let focus = ui.memory(|m| m.focused());
    let row =
        pending.or_else(|| form.fields.iter().position(|f| focus.is_some_and(|id| id == crate::form_ui::frame_input_id(ui, opened, f))));
    let mut group = row.and_then(|i| groups.iter().rposition(|(start, _, _)| *start <= i)).unwrap_or(selected).max(first);
    if groups.len() > first + 1 {
        let old = group;
        let label = super::hidden_caption(ui, ui.cursor().min, app.lang().t("diagram.frame_view"));
        let combo = egui::ComboBox::from_id_salt(id).selected_text(groups[group].2).width(ui.available_width() - 2.0).wrap();
        let choice = bikecraft_ui_kit::widgets::drop_down(ui, combo, None, &mut |ui, _| {
            for (i, (_, _, name)) in groups.iter().enumerate().skip(first) {
                let option = ui.selectable_value(&mut group, i, *name);
                crate::a11y::option(&option, group == i);
            }
        });
        if old != group {
            ui.ctx().request_repaint();
        }
        crate::a11y::choice(choice, label);
    }
    let (start, view, _) = groups[group];
    ui.data_mut(|d| d.insert_temp(id, group));
    (start, view)
}

pub(super) fn family(id: &str) -> bool {
    id.starts_with("frame_") || matches!(id, "special_tandem" | "special_longtail" | "special_cargo" | "special_wheel_deck")
}

#[inline(never)]
pub(in crate::forms) fn draft_state(app: &BikeCraftApp, id: &str, form: &Form, draft: &[String]) -> String {
    let get = |key| form.fields.iter().zip(draft).find(|(f, _)| f.key == key).map_or("", |(_, value)| value.as_str());
    match id {
        "frame_lock" => form.fields.iter().zip(draft).filter_map(|(f, v)| (v == "true").then_some(f.letter).flatten()).collect(),
        "frame_feature" => crate::forms::features::preset_host(app, get("preset")).unwrap_or("").to_owned(),
        "frame_joints" => get("frame_method").to_owned(),
        "frame_port" => get("tool_axis").to_owned(),
        "frame_joint_override" => {
            let own = get("joint_method");
            let method = if own.is_empty() { get("frame_method") } else { own };
            format!("{method}|{}", get("j.angle_raw"))
        }
        "frame_placement" => {
            let axial = get("axial");
            let around = get("around");
            let (zero, station, basis) = crate::forms::features::placement_diagram(app).map_or((24.0, 149.0, ""), |(placed, length)| {
                let reference = &placed["reference"];
                let base = match axial {
                    "end" => length,
                    "percent" => reference["percent"].as_f64().unwrap_or(50.0) * length / 100.0,
                    "joint" => reference["joint_station_mm"].as_f64().unwrap_or_default(),
                    "miter_start" | "miter_end" => reference["edge_station_mm"].as_f64().unwrap_or_default(),
                    _ => 0.0,
                };
                // A miter can extend beyond the nominal member end at the selected clock angle.
                let x = |mm: f64| (24.0 + 181.0 * mm / length.max(1.0)).clamp(8.0, 226.0);
                (x(base), x(placed["station_mm"].as_f64().unwrap_or_default()), reference["cut_basis"].as_str().unwrap_or_default())
            });
            format!("{axial}:{around}:{zero:.1}:{station:.1}:{basis}")
        }
        "frame_vents" => app.doc().drawing.scene["venting"]["low_points"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let tube = row["tube"].as_str()?;
                let state = if row["drains"].as_array().is_some_and(|ids| !ids.is_empty()) {
                    "installed"
                } else if row["proposal"].is_object() {
                    "candidate"
                } else if row["blocked_by_hole"] == true {
                    "blocked"
                } else {
                    return None;
                };
                Some(format!("{tube}={state}"))
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ if id.starts_with("frame_gusset_") => {
            let wrap = form.fields.iter().zip(draft).any(|(f, v)| {
                f.key.ends_with(".form")
                    && v == "wrap"
                    && match id {
                        "frame_gusset_top" => f.key.contains(".top_head."),
                        "frame_gusset_head" => f.key.contains(".down_head."),
                        _ => f.key.contains(".down_bb."),
                    }
            });
            if wrap {
                "wrap".into()
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

fn art_id<'a>(spec: &Spec<'a>) -> &'a str {
    let state = spec.state.split_once('|').map_or(spec.state, |(method, _)| method);
    match (spec.id, state) {
        ("frame_joint_override" | "frame_joints", "tig" | "fillet_brazed") => "frame_weld",
        ("frame_joint_override" | "frame_joints", "lugged_brazed" | "bonded" | "sleeved") => "frame_socket",
        ("frame_joints" | "frame_joint_override", _) => "frame_methods",
        ("frame_sleeve_upper" | "frame_sleeve_lower", _) => "frame_sleeve",
        (id, "wrap") if id.starts_with("frame_gusset_") => "frame_wrap",
        (id, _) if id.starts_with("frame_gusset_") => "frame_gusset",
        (id, _) => id,
    }
}

fn mark_key(spec: &Spec, letter: char) -> char {
    match spec.id {
        "frame_boss" | "frame_guide" | "frame_port" => ((letter as u8) - 9) as char,
        "frame_sleeve_lower" => char::from_u32(letter as u32 - 5).unwrap_or(letter),
        "frame_gusset_head" => "WXYZ12".find(letter).map_or(letter, |i| b'Q'.wrapping_add(i as u8) as char),
        "frame_gusset_bb" => "345678".find(letter).map_or(letter, |i| b'Q'.wrapping_add(i as u8) as char),
        "frame_joint_override" => match letter {
            'B' => 'A',
            'C' => 'C',
            'F' => 'D',
            'G' => 'E',
            _ => letter,
        },
        _ => letter,
    }
}

fn mark<'a>(spec: &Spec, slot: &'a Slot<'a>, key: &'a mut [u8; 4]) -> &'a str {
    if spec.id == "frame_vents" {
        return match slot.key.split_once(':').map(|(group, _)| group) {
            Some("seal") => "A",
            Some("vent") => "B",
            _ => "C",
        };
    }
    if spec.id.starts_with("special_") && slot.letter != 'S' {
        return slot.key;
    }
    mark_key(spec, slot.letter).encode_utf8(key)
}

pub(super) fn position(lang: Lang, spec: &Spec, slot: &Slot) -> Option<[f32; 2]> {
    let marks = text(lang, art_id(spec), "marks");
    if spec.id.starts_with("special_") && slot.letter == 'S' {
        return super::mark(marks, slot.key).or(Some([0.13, 0.18]));
    }
    super::mark(marks, mark(spec, slot, &mut [0; 4]))
}

fn datum(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> &'static str {
    if spec.id.starts_with("special_") {
        return match slot {
            None => lang.t("letter_hint"),
            Some(s) if s.letter == 'S' => text(lang, "frame_special", "S"),
            Some(s) => text(lang, spec.id, s.key),
        };
    }
    let id = art_id(spec);
    if let Some(s) = slot {
        if spec.id == "frame_placement" {
            let mut state = spec.state.split(':');
            let axial = state.next().unwrap_or_default();
            let around = state.next().unwrap_or_default();
            let basis = state.nth(2).unwrap_or_default();
            if s.letter == 'D' && axial == "joint" {
                return text(lang, id, "joint");
            }
            if s.letter == 'E' {
                return text(
                    lang,
                    id,
                    match axial {
                        "miter_start" | "miter_end" if basis == "socket_mouth" => "socket",
                        "miter_start" | "miter_end" => "cut",
                        "joint" => "joint",
                        "percent" => "percent",
                        _ => "E",
                    },
                );
            }
            if s.letter == 'G' {
                return text(
                    lang,
                    id,
                    match around {
                        "perimeter" => "perimeter",
                        "face" => "face",
                        _ => "G",
                    },
                );
            }
        }
        if spec.id == "frame_port" && s.key == "tool_axis" && spec.state == "radial" {
            return text(lang, id, "radial");
        }
        if spec.id == "frame_sleeve_lower" && s.letter == 'I' {
            return text(lang, "frame_sleeve", "lower");
        }
        return text(lang, id, mark(spec, s, &mut [0; 4]));
    }
    text(lang, id, if id == "frame_lock" { "A" } else { "idle" })
}

pub(super) fn caption(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> std::borrow::Cow<'static, str> {
    let caption = datum(lang, spec, slot);
    if let Some(slot) = slot.filter(|_| spec.id == "frame_vents") {
        return format!("{} · {caption}", slot.name).into();
    }
    let method = spec.state.split('|').next().unwrap_or_default();
    if slot.is_none() && matches!(art_id(spec), "frame_weld" | "frame_socket") {
        return format!("{} · {caption}", lang.t(&format!("joints.method.{method}"))).into();
    }
    caption.into()
}

fn joint_profile(method: &str) -> &'static str {
    match method {
        "tig" => r#"<path d="M90 69q3-10 11-7v9h-11zm0 22h11v10q-8 1-11-6z"/><path d="M93 70l5-3m-5 29 5 2"/>"#,
        "fillet_brazed" => r#"<path d="M90 43q3 19 29 19h-18v9H90zm0 57h11v6h18q-23 0-29 17z"/>"#,
        "lugged_brazed" => {
            r#"<path d="M65 36h27v19h104v10H92v9H65zm0 70h27v9h104v10H92v19H65z"/><path stroke-width="2.8" d="M98 68h98m-98 45h98"/>"#
        }
        "bonded" => {
            r#"<path d="M65 31h27v19h104v15H92v9H65zm0 75h27v9h104v15H92v19H65z"/><path stroke-dasharray="2 2" stroke-width="5" d="M98 69h98m-98 42h98"/>"#
        }
        "sleeved" => r#"<path d="M81 55h126v10H81zm0 60h126v10H81zM92 65v9m104-9v9m-104 32v9m104-9v9"/>"#,
        _ => "",
    }
}

pub(super) fn svg(lang: Lang, spec: &Spec, slots: &[Slot], lit: Option<usize>, chips: bool) -> String {
    use std::fmt::Write as _;
    let id = art_id(spec);
    let mut svg = text(lang, id, "svg").to_owned();
    if id == "frame_methods" {
        if spec.id == "frame_joints" {
            use bikecraft_core::joining::METHODS;
            svg = lang.f("diagram.frame_methods.svg", &METHODS.map(|m| (m.id(), lang.t(&format!("joints.method.{}", m.id())))));
        } else {
            svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 160" fill="none" stroke="#657568" stroke-width="1.7"><path data-d="A" d="M37 78 146 37 215 54 151 115 37 78M146 37l5 78"/><circle data-d="C" cx="215" cy="54" r="7"/>"##.into();
        }
    }
    if matches!(id, "frame_weld" | "frame_socket") {
        let method = spec.state.split('|').next().unwrap_or_default();
        svg = svg.replace("{profile}", joint_profile(method));
    }
    if spec.id == "frame_lock" {
        for letter in spec.state.chars() {
            if let Some([x, y]) = super::mark(text(lang, id, "marks"), letter.encode_utf8(&mut [0; 4])) {
                let (x, y) = (x * 320.0 + 10.0, y * 160.0 - 10.0);
                let _ =
                    write!(svg, r##"<path transform="translate({x} {y})" d="M-3 0v-3a3 3 0 0 1 6 0v3M-5 0h10v7h-10z" fill="#43594b"/>"##);
            }
        }
    }
    if spec.id == "frame_joint_override" {
        if let Some(angle) = spec.state.split_once('|').and_then(|(_, value)| value.parse::<f64>().ok()) {
            let angle = -angle.clamp(0.0, 180.0).to_radians();
            let (sin, cos) = angle.sin_cos();
            let (x, y) = (252.0 + 29.0 * cos, 137.0 + 29.0 * sin);
            let (arc_x, arc_y) = (252.0 + 16.0 * cos, 137.0 + 16.0 * sin);
            let _ = write!(svg, r#"<path data-d="H" d="M288 137H252L{x:.1} {y:.1}M268 137A16 16 0 0 0 {arc_x:.1} {arc_y:.1}"/>"#);
        }
    }
    if spec.id == "frame_sleeve_lower" {
        svg.push_str(r#"<circle cx="34" cy="85" r="13"/><path d="M22 85h24m-12-12v24" stroke-dasharray="3 3"/>"#);
    }
    if spec.id == "frame_feature" {
        let path = match spec.state {
            "seat_tube" => "M125 35 159 131",
            "top_tube" => "M125 46 226 39",
            "down_tube" => "M159 131 237 73",
            "chainstay_left" | "chainstay_right" => "M46 107 159 131",
            "seatstay_left" | "seatstay_right" => "M46 107 125 46",
            "bb_shell" => "M144 131h31",
            "head_tube" => "M226 39 237 73",
            _ => "M237 73 270 123",
        };
        let _ = write!(svg, r#"<g stroke-width="4"><path data-d="A" d="{path}"/></g>"#);
    }
    if spec.id == "frame_port" {
        let axis = if spec.state == "radial" { "M242 82 275 43m0 0-8 3m8-3-1 8" } else { "M242 82V40m0 0-4 7m4-7 4 7" };
        svg = svg.replace("{axis}", axis);
    }
    if spec.id == "frame_placement" {
        let mut state = spec.state.split(':');
        let axial = state.next().unwrap_or_default();
        let around = state.next().unwrap_or_default();
        let zero = state.next().unwrap_or("24");
        let station = state.next().unwrap_or("149");
        let basis = state.next().unwrap_or_default();
        let _ = write!(
            svg,
            r#"<path data-d="E" d="M{zero} 64v50m0-14H{station}"/><path data-d="H" d="M24 116H{station}m0-66v69"/><circle cx="{station}" cy="62" r="4" data-d="I"/>"#
        );
        if axial == "percent" {
            let _ = write!(svg, r#"<path data-d="D" d="M24 50V25H205V50M{zero} 25V55M24 32H{zero}"/>"#);
        } else if axial == "joint" {
            let _ =
                write!(svg, r#"<path data-d="D" stroke-dasharray="4 3" d="M{zero} 31V78"/><circle data-d="D" cx="{zero}" cy="31" r="4"/>"#);
        }
        if axial.starts_with("miter_") {
            let x = zero.parse::<f32>().unwrap_or_default();
            let top = if basis == "socket_mouth" { x } else { x + 12.0 };
            let _ = write!(svg, r#"<path data-d="E" d="M{top} 55L{x} 101M{x} 101v13"/><circle data-d="E" cx="{x}" cy="101" r="3"/>"#);
        }
        let path = match around {
            "perimeter" => "M266 52a27 27 0 0 1 20 46l1-8m-1 8 8-2",
            "face" => "M245 60h42v40h-42zM266 60h12m-5-4 5 4-5 4",
            _ => "M266 78V52m0 26 19 18M266 64a14 14 0 0 1 10 24",
        };
        let _ = write!(svg, r#"<path data-d="G" d="{path}"/>"#);
    }
    if id == "frame_vents" {
        if let Some(slot) = lit.map(|i| &slots[i]) {
            match slot.key.split_once(':') {
                Some(("vent", _)) => svg.push_str(r#"<path data-d="B" d="M130 58h14v11h-14zM141 42V32h42"/>"#),
                Some(("low", tube)) => {
                    let state = spec
                        .state
                        .split_whitespace()
                        .filter_map(|pair| pair.split_once('='))
                        .find_map(|(host, state)| (host == tube).then_some(state));
                    match state {
                        Some("candidate") => svg.push_str(r#"<circle data-d="C" cx="250" cy="112" r="7" stroke-dasharray="2 3"/>"#),
                        Some("blocked") => svg.push_str(r#"<path data-d="C" d="m244 106 12 12m0-12-12 12"/>"#),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    if !spec.id.starts_with("special_") {
        if chips {
            svg.push_str(
                r##"<g stroke="none" fill="#43594b" font-family="DejaVu Sans" font-size="12" font-weight="bold" text-anchor="middle">"##,
            );
            for (i, slot) in slots.iter().enumerate() {
                if id == "frame_vents" && lit != Some(i) {
                    continue;
                }
                if let Some([x, y]) = position(lang, spec, slot) {
                    let _ = write!(svg, r#"<text x="{}" y="{}">{}</text>"#, x * 320.0, y * 160.0 + 4.0, slot.letter);
                }
            }
            svg.push_str("</g>");
        }
        svg.push_str("</svg>");
    }
    if let Some(i) = lit.filter(|_| !spec.id.starts_with("special_")) {
        svg = super::lit_svg(&svg, mark(spec, &slots[i], &mut [0; 4]), 3.2);
    }
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_drawing_survives_focusing_host_highlight() {
        let slot = Slot {
            letter: 'A',
            key: "preset",
            name: "Preset",
            field: Id::NULL,
            framed: false,
            enabled: true,
            focused: true,
            hovered: false,
        };
        let spec = Spec {
            id: "frame_feature",
            height: 156.0,
            aspect: 0.5,
            min_height: None,
            chips: false,
            badges_below: false,
            room: 450.0,
            frame: false,
            context: None,
            tube_ends: None,
            tube_hosts: [""; 2],
            open: true,
            state: "down_tube",
        };
        for active in [None, Some(0), None] {
            let drawing = svg(Lang::It, &spec, std::slice::from_ref(&slot), active, false);
            let xml = usvg::roxmltree::Document::parse(&drawing).expect("preset drawing is valid SVG");
            let host = xml.descendants().find(|node| node.attribute("data-d") == Some("A")).unwrap();
            assert_eq!(host.attribute("data-drawing-annotations"), active.map(|_| "true"));
        }
    }
}
