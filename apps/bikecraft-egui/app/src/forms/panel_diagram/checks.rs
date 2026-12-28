//! Lazy Rule Zero technical diagrams for the 7 Verifiche panels (SC2-3):
//! Tolleranze appoggi, Massa e carichi, Sterzo, Luce in piega, Escursione forcella,
//! UCI, and Collaudo telaio.
//!
//! Lives under `forms::panel_diagram::checks`, so `build-web.sh` splits every
//! function here into the deferred WASM chunk alongside `shell-diagram-checks.json`.

use std::borrow::Cow;

use bikecraft_ui_kit::theme::{self, size};
use egui::{vec2, Id, Sense, Ui};

use super::{
    chip_row, chips_per_row, form_svg, hidden_caption, letters, lit_svg, mark, text, visible_svg, CHIP_ROW, MIN_LETTERS, MIN_NARROW,
};
use crate::app::BikeCraftApp;
use crate::forms::diagram::{CheckShown, Shown, Slot, Spec};
use crate::forms::{Form, Kind};
use crate::i18n::{fill, Lang};

fn draft_val<'a>(form: &Form, draft: &'a [String], key: &str) -> Option<&'a str> {
    form.fields.iter().position(|f| f.key == key).and_then(|i| draft.get(i)).map(String::as_str)
}

fn mounted_letter(key: &str) -> Option<char> {
    match key.split_once(':')?.1 {
        "hand" => Some('C'),
        "radius" => Some('D'),
        "start0" | "end0" => Some('E'),
        "start1" | "end1" => Some('F'),
        "start2" | "end2" => Some('G'),
        _ => None,
    }
}

fn wrap_rect(ui: &Ui) -> egui::Rect {
    egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 0.0))
}

fn temp_id(ui: &Ui, key: Id) -> Id {
    ui.data(|d| d.get_temp::<Id>(key)).unwrap_or(Id::NULL)
}

fn set_temp_id(ui: &Ui, key: Id, val: Id) {
    ui.data_mut(|d| d.insert_temp(key, val));
}

fn temp_usize(ui: &Ui, key: Id) -> usize {
    ui.data(|d| d.get_temp::<usize>(key)).unwrap_or_default()
}

fn set_temp_usize(ui: &Ui, key: Id, val: usize) {
    ui.data_mut(|d| d.insert_temp(key, val));
}

fn nbsp_num(text: &str) -> Cow<'_, str> {
    if !text.contains(' ') {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    let mut prev = "";
    for (i, tok) in text.split(' ').enumerate() {
        if i > 0 {
            let bind = (prev.len() <= 3 && prev != "·" && prev.bytes().all(|b| !b.is_ascii_alphanumeric()))
                || (tok.len() <= 2 && tok != "·" && prev.as_bytes().last().is_some_and(u8::is_ascii_digit));
            out.push(if bind { '\u{00a0}' } else { ' ' });
        }
        out.push_str(tok);
        prev = tok;
    }
    Cow::Owned(out)
}

/// Full deferred entry point for all 7 Verifiche (`check_*`) diagrams.
#[inline(never)]
pub(crate) fn show_form(
    app: &mut BikeCraftApp,
    ui: &mut Ui,
    form: &Form,
    draft: &[String],
    opened: u64,
    body_h: f32,
    chips: bool,
) -> CheckShown {
    let at = ui.cursor().top();
    let open = app.settings.flags.get("diagram_open_checks").copied().unwrap_or_default();
    let mut id = form.diagram.unwrap_or("check_tolerances");
    let mut state_text = match id {
        "check_steering-toe" if form.field("open_drivetrain").is_some() => "no_drive".into(),
        "check_steering-toe" if form.field("open_shoes").is_some() => "no_shoes".into(),
        "check_lean" => {
            let side = draft_val(form, draft, "side").unwrap_or("right");
            let drive = if form.field("open_drivetrain").is_some() { "no_drive" } else { "ok" };
            format!("{side}:{drive}")
        }
        "check_fork_travel" | "check_fork_domain" if app.doc().drawing.scene["front_end"]["suspension"].is_null() => "no_suspension".into(),
        "check_mass" => {
            if app.doc().drawing.scene["mass_properties"].is_null() {
                "disabled".into()
            } else {
                let basis = draft_val(form, draft, "basis").unwrap_or("declared");
                let center = if draft_val(form, draft, "center_basis").unwrap_or("").is_empty() { "missing" } else { "set" };
                let qual = if draft_val(form, draft, "qualified") == Some("true") { "on" } else { "off" };
                format!("{basis}:{center}:{qual}")
            }
        }
        _ => String::new(),
    };

    let lang = app.lang();
    let focused_id = ui.memory(|m| m.focused());
    let pointer_hover = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO && !i.key_pressed(egui::Key::Tab));
    let mut tab_filter: Option<std::ops::RangeInclusive<char>> = None;

    if id == "check_mass" {
        if state_text == "disabled" {
            id = "check_mass-cog";
        } else {
            let view_id = Id::NULL.with(("cm", opened));
            let focus_mem_id = Id::NULL.with(("cmf", opened));
            let mut item_tab = temp_usize(ui, view_id) != 0;
            let prev_focus = temp_id(ui, focus_mem_id);
            let (mut current_focus, mut focus_group, mut hover_group) = (Id::NULL, None, None);
            for f in &form.fields {
                let Some(letter) = f.letter else { continue };
                let fid = Id::NULL.with(("form-field", &f.key));
                let is_item = ('I'..='M').contains(&letter);
                if focused_id == Some(fid) {
                    current_focus = fid;
                    focus_group = Some(is_item);
                }
                if ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer()) {
                    hover_group = Some(is_item);
                }
            }
            let cog_state = Id::NULL.with(("diagram", "check_mass-cog"));
            let item_state = Id::NULL.with(("diagram", "check_mass-item"));
            let badge_on_cog = ('A'..='H').any(|l| focused_id == Some(cog_state.with(l)));
            let badge_on_item = ('I'..='M').any(|l| focused_id == Some(item_state.with(l)));
            let tab_focused = [0usize, 1].into_iter().any(|k| {
                let tid = temp_id(ui, view_id.with(k));
                tid != Id::NULL && focused_id == Some(tid)
            });
            if badge_on_item {
                item_tab = true;
            } else if badge_on_cog {
                item_tab = false;
            } else if !tab_focused {
                if let Some(target) = focus_group.filter(|_| current_focus != prev_focus).or(hover_group.filter(|_| pointer_hover)) {
                    item_tab = target;
                }
            }
            set_temp_id(ui, focus_mem_id, current_focus);
            let mut bar = ui.new_child(
                egui::UiBuilder::new().max_rect(wrap_rect(ui)).layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)),
            );
            bar.spacing_mut().item_spacing.x = 6.0;
            bar.spacing_mut().interact_size.y = 26.0;
            for (is_item, slot_key, label) in
                [(false, 0usize, text(lang, "check_mass", "tab_cog")), (true, 1usize, text(lang, "check_mass", "tab_item"))]
            {
                let tab = bar.selectable_label(item_tab == is_item, label);
                set_temp_id(&bar, view_id.with(slot_key), tab.id);
                bar.ctx().accesskit_node_builder(tab.id, |n| n.set_role(egui::Role::Button));
                if tab.clicked() {
                    tab.request_focus();
                    if item_tab != is_item {
                        item_tab = is_item;
                        bar.ctx().request_repaint();
                    }
                }
            }
            let bar_rect = bar.min_rect();
            ui.advance_cursor_after_rect(bar_rect);
            ui.add_space(4.0);
            set_temp_usize(ui, view_id, usize::from(item_tab));
            id = if item_tab { "check_mass-item" } else { "check_mass-cog" };
            tab_filter = Some(if item_tab { 'I'..='M' } else { 'A'..='H' });
        }
    } else if id == "check_uci" {
        let view_id = Id::NULL.with(("cu", opened));
        let focus_mem_id = Id::NULL.with(("cuf", opened));
        let mut active_tab = temp_usize(ui, view_id);
        let prev_focus = temp_id(ui, focus_mem_id);
        let (mut current_focus, mut focus_group, mut hover_group) = (Id::NULL, None, None);
        let letter_tab = |l: char| {
            if ('A'..='G').contains(&l) {
                0usize
            } else if ('H'..='O').contains(&l) {
                1usize
            } else {
                2usize
            }
        };
        for f in &form.fields {
            let Some(letter) = f.letter else { continue };
            let fid = Id::NULL.with(("form-field", &f.key));
            let grp = letter_tab(letter);
            if focused_id == Some(fid) {
                current_focus = fid;
                focus_group = Some(grp);
            }
            if ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer()) {
                hover_group = Some(grp);
            }
        }
        let s0 = Id::NULL.with(("diagram", "check_uci-frame"));
        let s1 = Id::NULL.with(("diagram", "check_uci-wheels"));
        let s2 = Id::NULL.with(("diagram", "check_uci-fit"));
        let has_spokes = form.field("front_spoke_count").is_some();
        let stale_spoke = !has_spokes && ('L'..='O').any(|l| focused_id == Some(s1.with(l)));
        let badge_tab = if ('A'..='G').any(|l| focused_id == Some(s0.with(l))) {
            Some(0)
        } else if ('H'..='O').any(|l| focused_id == Some(s1.with(l))) {
            Some(1)
        } else if ('P'..='T').any(|l| focused_id == Some(s2.with(l))) {
            Some(2)
        } else {
            None
        };
        let tab_focused = [0usize, 1, 2].into_iter().any(|k| {
            let tid = temp_id(ui, view_id.with(k));
            tid != Id::NULL && focused_id == Some(tid)
        });
        if let Some(bt) = badge_tab {
            active_tab = bt;
        } else if !tab_focused {
            if let Some(grp) = focus_group.filter(|_| current_focus != prev_focus).or(hover_group.filter(|_| pointer_hover)) {
                active_tab = grp;
            }
        }
        set_temp_id(ui, focus_mem_id, current_focus);
        let mut bar = ui.new_child(
            egui::UiBuilder::new().max_rect(wrap_rect(ui)).layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)),
        );
        bar.spacing_mut().item_spacing.x = 6.0;
        bar.spacing_mut().interact_size.y = 26.0;
        for (idx, label) in [(0usize, lang.t("uci.group.frame")), (1usize, lang.t("uci.group.wheels")), (2usize, lang.t("uci.group.fit"))] {
            let tab = bar.selectable_label(active_tab == idx, label);
            set_temp_id(&bar, view_id.with(idx), tab.id);
            bar.ctx().accesskit_node_builder(tab.id, |n| n.set_role(egui::Role::Button));
            if stale_spoke && idx == 1 {
                tab.request_focus();
            }
            if tab.clicked() {
                tab.request_focus();
                if active_tab != idx {
                    active_tab = idx;
                    bar.ctx().request_repaint();
                }
            }
        }
        let bar_rect = bar.min_rect();
        ui.advance_cursor_after_rect(bar_rect);
        ui.add_space(4.0);
        set_temp_usize(ui, view_id, active_tab);
        id = match active_tab {
            1 => "check_uci-wheels",
            2 => "check_uci-fit",
            _ => "check_uci-frame",
        };
        if active_tab == 1 && has_spokes {
            state_text = "spokes".into();
        }
        tab_filter = Some(match active_tab {
            1 => 'H'..='O',
            2 => 'P'..='T',
            _ => 'A'..='G',
        });
    }

    let (indices, slots): (Vec<Option<usize>>, Vec<Slot>) = if id == "check_steering-mounted" {
        let target_id = Id::NULL.with(("ct", opened));
        let bits = temp_usize(ui, target_id);
        let (mut active_right, mut active_end) = (bits & 1 != 0, bits & 2 != 0);
        let pointer_moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
        for f in &form.fields {
            let Some((side, suffix)) = f.key.split_once(':') else { continue };
            let fid = Id::NULL.with(("form-field", &f.key));
            if focused_id == Some(fid) || (pointer_moved && ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer())) {
                active_right = side == "right";
                if suffix.starts_with("start") {
                    active_end = false;
                } else if suffix.starts_with("end") {
                    active_end = true;
                }
            }
        }
        set_temp_usize(ui, target_id, usize::from(active_right) | (usize::from(active_end) << 1));
        let side_str = if active_right { "right" } else { "left" };
        let end_str = if active_end { "end" } else { "start" };
        let lever_on = if draft_val(form, draft, &format!("{side_str}:lever")) == Some("true") { "on" } else { "off" };
        state_text = format!("{side_str}:{end_str}:{lever_on}");
        let specs: &[(char, &str, String)] = &[
            ('A', "angle_deg", "angle_deg".into()),
            ('B', "step_deg", "step_deg".into()),
            ('C', "hand", format!("{side_str}:hand")),
            ('D', "radius", format!("{side_str}:radius")),
            ('E', "offset_x", format!("{side_str}:{end_str}0")),
            ('F', "offset_y", format!("{side_str}:{end_str}1")),
            ('G', "offset_z", format!("{side_str}:{end_str}2")),
        ];
        let (mut out_i, mut out_s) = (Vec::new(), Vec::new());
        for (letter, key, target_key) in specs {
            let Some((idx, tf)) = form.fields.iter().enumerate().find(|(_, f)| f.key == *target_key) else { continue };
            let (mut is_f, mut is_h) = (false, false);
            for f in &form.fields {
                if f.letter == Some(*letter) || mounted_letter(&f.key) == Some(*letter) {
                    let fid = Id::NULL.with(("form-field", &f.key));
                    is_f |= focused_id == Some(fid);
                    is_h |= ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer());
                }
            }
            out_i.push(Some(idx));
            out_s.push(Slot {
                letter: *letter,
                name: &tf.label,
                key,
                field: Id::NULL.with(("form-field", &tf.key)),
                framed: false,
                enabled: tf.enabled,
                focused: is_f,
                hovered: is_h,
            });
        }
        (out_i, out_s)
    } else if id == "check_inspection" {
        let (mut out_i, mut out_s, mut tol_active) = (Vec::new(), Vec::new(), false);
        for (i, f) in form.fields.iter().enumerate() {
            let (Some(letter), Some(reading_id)) = (f.letter, f.key.strip_prefix("m:")) else { continue };
            let m_id = Id::NULL.with(("form-field", &f.key));
            let t_key = format!("t:{reading_id}");
            let t_id = Id::NULL.with(("form-field", &t_key));
            let t_focused = focused_id == Some(t_id);
            let t_hovered = ui.ctx().read_response(t_id).is_some_and(|r| r.contains_pointer());
            tol_active |= t_focused || t_hovered;
            out_i.push(Some(i));
            out_s.push(Slot {
                letter,
                name: &f.label,
                key: reading_id,
                field: m_id,
                framed: false,
                enabled: f.enabled,
                focused: focused_id == Some(m_id) || t_focused,
                hovered: ui.ctx().read_response(m_id).is_some_and(|r| r.contains_pointer()) || t_hovered,
            });
        }
        if tol_active {
            state_text = "tol".into();
        }
        (out_i, out_s)
    } else {
        let (mut out_i, mut out_s) = (Vec::new(), Vec::new());
        for (i, f) in form.fields.iter().enumerate() {
            let Some(letter) = f.letter else { continue };
            if tab_filter.as_ref().is_some_and(|r| !r.contains(&letter)) {
                continue;
            }
            let field = if matches!(f.kind, Kind::Choice(_)) && f.enabled {
                temp_id(ui, Id::NULL.with(("diagram-choice", opened, &f.key)))
            } else {
                Id::NULL.with(("form-field", &f.key))
            };
            out_i.push(Some(i));
            out_s.push(Slot {
                letter,
                name: &f.label,
                key: &f.key,
                field,
                framed: false,
                enabled: f.enabled,
                focused: field != Id::NULL && focused_id == Some(field),
                hovered: field != Id::NULL && ui.ctx().read_response(field).is_some_and(|r| r.contains_pointer()),
            });
        }
        (out_i, out_s)
    };

    // A small phone leaves the results more room than the drawing.
    let max_height = if chips { (ui.ctx().content_rect().height() * 0.2 - 18.0).clamp(96.0, 160.0) } else { 180.0 };
    let height = if chips { max_height } else { (body_h - 138.0).clamp(72.0, max_height) };
    let spec = Spec {
        id,
        height,
        aspect: 225.0 / 360.0,
        min_height: Some(if chips { (body_h - 195.0).clamp(136.0, 190.0) } else { 136.0 }),
        chips,
        badges_below: false,
        room: if chips { 0.0 } else { body_h - 84.0 },
        frame: app.reference_frame,
        context: None,
        tube_ends: None,
        tube_hosts: [""; 2],
        open,
        state: &state_text,
    };
    let shown = show(ui, app.engine.svg_options(), lang, &spec, &slots);
    let clicked = shown.clicked.and_then(|i| indices[i]);
    if let Some(new_open) = shown.toggled.or_else(|| (shown.stand_in && clicked.is_some()).then_some(true)) {
        app.settings.flags.insert("diagram_open_checks".into(), new_open);
    }
    if shown.stand_in && !chips {
        let missing = (height + 44.0 - (ui.cursor().top() - at)).max(0.0);
        ui.data_mut(|d| d.insert_temp(Id::NULL.with("panel-extra"), missing));
    }
    CheckShown {
        datum: shown.lit.and_then(|i| Some((indices[i]?, shown.caption))),
        focused_datum: shown.focused_caption.and_then(|(i, c)| Some((indices[i]?, c))),
        clicked,
    }
}

fn dash_guide(line: &str, key: &str) -> String {
    let tag = format!(r#"data-d="{key}""#);
    if line.contains("stroke-dasharray=") {
        line.to_owned()
    } else {
        line.replace(&tag, &format!(r#"{tag} stroke-dasharray="4 3""#))
    }
}

fn mass_parts(state: &str) -> (&str, &str, bool) {
    let mut it = state.split(':');
    let basis = it.next().unwrap_or("declared");
    let center = it.next().unwrap_or("missing");
    let qualified = it.next() == Some("on");
    (basis, center, qualified)
}

fn mounted_parts(state: &str) -> (&str, &str, bool) {
    let mut it = state.split(':');
    let side = it.next().unwrap_or("left");
    let end = it.next().unwrap_or("start");
    let lever_on = it.next() != Some("off");
    (side, end, lever_on)
}

fn lean_parts(state: &str) -> (&str, bool) {
    let mut it = state.split(':');
    let side = it.next().unwrap_or("right");
    let has_drive = it.next() != Some("no_drive");
    (side, has_drive)
}

fn check_inactive(id: &str, state: &str, slot: &Slot) -> bool {
    if !slot.enabled {
        return true;
    }
    match id {
        "check_mass-cog" => {
            if state == "disabled" {
                return true;
            }
            let (basis, center, _) = mass_parts(state);
            (basis == "calculated" && matches!(slot.letter, 'A' | 'B')) || (center == "missing" && ('C'..='H').contains(&slot.letter))
        }
        "check_mass-item" => mass_parts(state).0 != "calculated" && ('J'..='M').contains(&slot.letter),
        "check_steering-mounted" => !mounted_parts(state).2 && ('D'..='G').contains(&slot.letter),
        "check_lean" => !lean_parts(state).1 && slot.letter == 'B',
        "check_fork_travel" | "check_fork_domain" => state == "no_suspension",
        _ => false,
    }
}

fn dash_lines(svg: &str, attr: &str) -> String {
    svg.lines()
        .map(|line| {
            let Some(pos) = line.find(attr) else { return Cow::Borrowed(line) };
            let tag_end = line[pos..].find('>').map_or(line.len(), |i| pos + i);
            if line[pos..tag_end].contains("stroke-dasharray=") {
                Cow::Borrowed(line)
            } else {
                Cow::Owned(line.replacen(attr, &format!(r#"{attr} stroke-dasharray="4 3""#), 1))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn check_svg(lang: Lang, id: &str, state: &str, slots: &[Slot], lit_key: Option<&str>) -> String {
    let raw = text(lang, id, "svg");
    let filled = match id {
        "check_mass-cog" => fill(raw, &[("side", text(lang, "check_mass", "side")), ("rear", text(lang, "check_mass", "rear"))]),
        "check_steering-toe" | "check_steering-front" => fill(raw, &[("plan", text(lang, "check_steering", "plan"))]),
        "check_steering-mounted" => {
            fill(raw, &[("plan", text(lang, "check_steering", "plan")), ("grip", text(lang, "check_steering", "grip"))])
        }
        "check_lean" => {
            let (side, _) = lean_parts(state);
            let flip = if side == "left" { r#"transform="translate(360 0) scale(-1 1)""# } else { "" };
            fill(raw, &[("front", text(lang, "check_lean", "front")), ("ground", text(lang, "check_lean", "ground")), ("flip", flip)])
        }
        "check_fork_travel" => fill(
            raw,
            &[
                ("side", text(lang, "check_fork", "side")),
                ("plan", text(lang, "check_fork", "plan")),
                ("travel", text(lang, "check_fork", "travel")),
            ],
        ),
        "check_fork_domain" => fill(raw, &[("side", text(lang, "check_fork", "side")), ("plan", text(lang, "check_fork", "plan"))]),
        "check_uci-frame" => fill(raw, &[("side", text(lang, "check_uci", "side")), ("front_rear", text(lang, "check_uci", "front_rear"))]),
        "check_uci-wheels" => fill(
            raw,
            &[
                ("rear_short", text(lang, "check_uci", "rear_short")),
                ("front_short", text(lang, "check_uci", "front_short")),
                ("section", text(lang, "check_uci", "section")),
            ],
        ),
        "check_uci-fit" => fill(raw, &[("saddle", text(lang, "check_uci", "saddle")), ("cockpit", text(lang, "check_uci", "cockpit"))]),
        "check_inspection" => {
            fill(raw, &[("side", text(lang, "check_inspection", "side")), ("symmetry", text(lang, "check_inspection", "symmetry"))])
        }
        _ => raw.to_owned(),
    };
    let mut filtered = visible_svg(&filled, slots);
    if id == "check_steering-toe" && matches!(state, "no_shoes" | "no_drive") {
        filtered = dash_lines(&filtered, r#"data-equip="shoes""#);
    } else if id == "check_lean" && !lean_parts(state).1 {
        filtered = dash_lines(&filtered, r#"data-equip="drive""#);
    } else if matches!(id, "check_fork_travel" | "check_fork_domain") && state == "no_suspension" {
        filtered = dash_lines(&filtered, r#"data-equip="suspension""#);
    }
    filtered
        .lines()
        .map(|line| {
            let Some((_, tail)) = line.split_once(r#"data-d=""#) else { return Cow::Borrowed(line) };
            let Some((key, _)) = tail.split_once('"') else { return Cow::Borrowed(line) };
            if lit_key == Some(key) {
                return Cow::Borrowed(line);
            }
            let inactive = slots.iter().find(|s| s.key == key).is_some_and(|s| check_inactive(id, state, s))
                || (id == "check_mass-cog" && state == "disabled");
            if inactive {
                Cow::Owned(dash_guide(line, key))
            } else {
                Cow::Borrowed(line)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn check_caption(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> Cow<'static, str> {
    let id = spec.id;
    let state = spec.state;
    match id {
        "check_tolerances" => Cow::Borrowed(text(lang, id, slot.map_or("idle", |s| s.key))),
        "check_mass-cog" => {
            if state == "disabled" {
                return Cow::Borrowed(text(lang, "check_mass", "disabled_idle"));
            }
            let Some(slot) = slot else {
                return Cow::Borrowed(text(lang, "check_mass", "idle_cog"));
            };
            let base = text(lang, "check_mass", slot.key);
            let (basis, center, _) = mass_parts(state);
            if basis == "calculated" && matches!(slot.letter, 'A' | 'B') {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_mass", "note_calculated_mass")))
            } else if center == "missing" && ('C'..='H').contains(&slot.letter) {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_mass", "note_no_center")))
            } else {
                Cow::Borrowed(base)
            }
        }
        "check_mass-item" => {
            let Some(slot) = slot else {
                return Cow::Borrowed(text(lang, "check_mass", "idle_item"));
            };
            let base = text(lang, "check_mass", slot.key);
            let (basis, _, qualified) = mass_parts(state);
            let is_vol = ('J'..='M').contains(&slot.letter);
            if is_vol && basis != "calculated" {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_mass", "note_direct_vol")))
            } else if is_vol && !qualified {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_mass", "note_need_qualify")))
            } else {
                Cow::Borrowed(base)
            }
        }
        "check_steering-toe" => {
            let Some(slot) = slot else {
                return Cow::Borrowed(match state {
                    "no_drive" => text(lang, "check_steering", "no_drive_idle"),
                    "no_shoes" => text(lang, "check_steering", "no_shoes_idle"),
                    _ => lang.t("letter_hint"),
                });
            };
            Cow::Borrowed(text(lang, "check_steering", slot.key))
        }
        "check_steering-front" => {
            let Some(slot) = slot else { return Cow::Borrowed(lang.t("letter_hint")) };
            Cow::Borrowed(text(lang, "check_steering", slot.key))
        }
        "check_steering-mounted" => {
            let Some(slot) = slot else { return Cow::Borrowed(lang.t("letter_hint")) };
            let (side, end, lever_on) = mounted_parts(state);
            let side_label = lang.t(if side == "right" { "steering.mounted.right" } else { "steering.mounted.left" });
            let end_label = text(lang, "check_steering", if end == "end" { "end_end" } else { "end_start" });
            let base = fill(text(lang, "check_steering", slot.key), &[("side", side_label), ("end", end_label)]);
            if !lever_on && ('D'..='G').contains(&slot.letter) {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_steering", "note_lever_off")))
            } else {
                Cow::Owned(base)
            }
        }
        "check_lean" => {
            let (_, has_drive) = lean_parts(state);
            let Some(slot) = slot else {
                return Cow::Borrowed(if !has_drive { text(lang, "check_lean", "no_drive_idle") } else { lang.t("letter_hint") });
            };
            let base = text(lang, "check_lean", slot.key);
            if !has_drive && slot.letter == 'B' {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_lean", "no_drive_idle")))
            } else {
                Cow::Borrowed(base)
            }
        }
        "check_fork_travel" | "check_fork_domain" => {
            let Some(slot) = slot else {
                return Cow::Borrowed(if state == "no_suspension" {
                    text(lang, "check_fork", "no_suspension_idle")
                } else {
                    lang.t("letter_hint")
                });
            };
            let base = text(lang, id, slot.key);
            if state == "no_suspension" {
                Cow::Owned(format!("{base}\n{}", text(lang, "check_fork", "no_suspension_idle")))
            } else {
                Cow::Borrowed(base)
            }
        }
        "check_uci-frame" | "check_uci-wheels" | "check_uci-fit" => {
            let Some(slot) = slot else { return Cow::Borrowed(text(lang, "check_uci", "idle")) };
            Cow::Borrowed(text(lang, "check_uci", slot.key))
        }
        "check_inspection" => {
            let Some(slot) = slot else { return Cow::Borrowed(text(lang, id, "idle")) };
            let base = text(lang, id, slot.key);
            if !slot.enabled {
                Cow::Owned(format!("{base}\n{}", text(lang, id, "note_earlier")))
            } else if state == "tol" {
                Cow::Owned(format!("{base}\n{}", text(lang, id, "note_tolerance")))
            } else {
                Cow::Borrowed(base)
            }
        }
        _ => Cow::Borrowed(lang.t("letter_hint")),
    }
}

fn check_caption_height(ui: &Ui, lang: Lang, spec: &Spec, slots: &[Slot]) -> f32 {
    let (font, width, dim) = (theme::font(size::FONT_SMALL), ui.available_width(), theme::tokens(ui.ctx()).text_dim);
    let height = |s: &str| ui.painter().layout(s.to_owned(), font.clone(), dim, width).size().y;
    slots.iter().map(|s| height(&check_caption(lang, spec, Some(s)))).fold(height(&check_caption(lang, spec, None)), f32::max)
}

pub(super) fn show(ui: &mut Ui, options: &usvg::Options<'_>, lang: Lang, spec: &Spec, slots: &[Slot]) -> Shown {
    let (id, width) = (spec.id, ui.available_width());
    let state = Id::NULL.with(("diagram", id));
    let columns = chips_per_row(ui);
    let chips = false;
    let floor = spec.min_height.unwrap_or(if chips { MIN_NARROW } else { MIN_LETTERS });
    let cap_h = check_caption_height(ui, lang, spec, slots);
    let sp = ui.spacing().item_spacing.y;
    let below = cap_h + sp + 4.0 + if chips { CHIP_ROW * slots.len().div_ceil(columns) as f32 + sp } else { 0.0 };
    let focused = ui.memory(|mem| {
        slots.iter().position(|s| {
            s.focused || (s.field != Id::NULL && mem.has_focus(s.field)) || (s.enabled && mem.has_focus(state.with(s.letter)))
        })
    });
    let mut toggled = None;
    if spec.room < below + floor {
        if crate::forms::diagram::toggle(ui, lang.t(if spec.open { "diagram.hide" } else { "diagram.show" }), spec.open).clicked() {
            toggled = Some(!spec.open);
        }
        if !spec.open {
            let (_, clicked) = chip_row(ui, state, slots, None, columns, false, true);
            let focused_caption = focused.map(|i| (i, hidden_caption(ui, ui.cursor().min, &check_caption(lang, spec, Some(&slots[i])))));
            return Shown { lit: None, clicked, caption: Id::NULL, focused_caption, toggled, stand_in: true };
        }
    }
    let mut height = (spec.room - below).max(floor).min(spec.height).min(width * spec.aspect);
    if let Some(column) = super::column_height(ui, below) {
        height = height.min(column);
    }
    let packed = temp_usize(ui, state);
    let unpack = |v: usize| v.checked_sub(1);
    let (stored_hot, stored_focus, moved_before) = (unpack(packed & 255), unpack(packed >> 8 & 255), packed >> 16 == 1);
    let moved_now = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let focus_moved = focused != stored_focus && !(moved_now || moved_before);
    let lit = stored_hot.filter(|&i| !focus_moved && slots.get(i).is_some()).or(focused);
    let svg_raw = check_svg(lang, id, spec.state, slots, lit.map(|i| slots[i].key));
    let svg = if let Some(i) = lit { Cow::Owned(lit_svg(&svg_raw, slots[i].key, 2.8)) } else { Cow::Owned(svg_raw) };
    let img = form_svg(ui, options, "", &svg, height, false);
    let marks_id = if id == "check_lean" && lean_parts(spec.state).0 == "left" { "check_lean-left" } else { id };
    let marks = text(lang, marks_id, "marks");
    let (hover, clicked) = letters(ui, state, slots, lit, true, false, true, |i| {
        let img = img?;
        let [x, y] = mark(marks, slots[i].key)?;
        Some((img, img.min + vec2(x * img.width(), y * img.height())))
    });
    if let Some(img) = img {
        bikecraft_ui_kit::widgets::show_letter(ui, focused.map(|i| state.with(slots[i].letter)), img);
    }
    let dim = theme::tokens(ui.ctx()).text;
    let (rect, _) = ui.allocate_exact_size(vec2(width, cap_h), Sense::hover());
    let datum = check_caption(lang, spec, lit.map(|i| &slots[i]));
    let caption_id = ui
        .new_child(egui::UiBuilder::new().max_rect(rect))
        .add(egui::Label::new(egui::RichText::new(datum.as_ref()).size(size::FONT_SMALL).color(dim)))
        .id;
    if let Some(i) = lit {
        let badge_id = state.with(slots[i].letter);
        if ui.ctx().has_accesskit_node(badge_id) && ui.ctx().has_accesskit_node(caption_id) {
            ui.ctx().accesskit_node_builder(badge_id, |n| n.push_described_by(caption_id.accesskit_id()));
        }
    }
    ui.add_space(4.0);
    let hovered_field = || slots.iter().position(|s| s.hovered || ui.ctx().read_response(s.field).is_some_and(|r| r.contains_pointer()));
    let hover = hover.or_else(hovered_field);
    let hot = hover.filter(|h| moved_now || moved_before || stored_hot == Some(*h) && !focus_moved);
    let now = hot.map_or(0, |h| h + 1) | focused.map_or(0, |f| f + 1) << 8 | usize::from(moved_now) << 16;
    if now != packed {
        set_temp_usize(ui, state, now);
        ui.ctx().request_repaint();
    }
    let focused_caption =
        focused.filter(|f| lit != Some(*f)).map(|i| (i, hidden_caption(ui, rect.min, &check_caption(lang, spec, Some(&slots[i])))));
    Shown { lit, clicked, caption: caption_id, focused_caption, toggled, stand_in: false }
}

/// Deferred responsive stacked table for narrow Verifiche panels (Collaudo, UCI, Mass,
/// Steering, Fork, Lean): keeps full `FONT_BODY` values, explicit headers, non-breaking
/// numeric tokens, high-contrast row letters (`t.badge_colors(false)` >= 4.5:1 in both themes),
/// and AccessKit table/row/cell associations inside the deferred WASM chunk.
#[inline(never)]
pub(crate) fn stacked_table(ui: &mut Ui, cmd: &str, key: &str, form: &Form, columns: &[String], rows: &[Vec<String>]) {
    let t = theme::tokens(ui.ctx());
    let (chip_bg, chip_fg) = t.badge_colors(false);
    let row_letters: Vec<Option<char>> = if cmd == "inspection" && key == "readings" {
        ('A'..='H').map(Some).take(rows.len()).collect()
    } else if cmd == "uci" && key == "rules" {
        rows.iter()
            .map(|r| {
                r.first().and_then(|label| form.fields.iter().find(|f| f.letter.is_some() && &f.label == label)).and_then(|f| f.letter)
            })
            .collect()
    } else {
        Vec::new()
    };
    let status_col = match (cmd, key) {
        ("inspection", "readings") => Some(5),
        ("uci", "rules") | ("steering" | "fork_travel" | "lean", _) | ("mass", "reactions" | "inventory") => Some(1),
        _ => None,
    };
    let head_fmt = egui::TextFormat::simple(theme::font(size::FONT_SMALL), t.text_dim);
    let body_fmt = egui::TextFormat::simple(theme::font(size::FONT_BODY), t.text);
    let h0 = columns.first().map(String::as_str).unwrap_or("");
    let a11y_cell = |ctx: &egui::Context, id: Id, col: usize, label: String| {
        ctx.accesskit_node_builder(id, |node| {
            node.set_role(egui::Role::Cell);
            node.set_column_index(col);
            node.set_label(label);
        });
    };
    let mut tbl = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("chk-tbl", cmd, key))
            .max_rect(ui.available_rect_before_wrap())
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    tbl.ctx().accesskit_node_builder(tbl.unique_id(), |node| {
        node.set_role(egui::Role::Table);
        node.set_column_count(columns.len());
        node.set_row_count(rows.len());
    });
    for (n, row) in rows.iter().enumerate() {
        let stripe = tbl.painter().add(egui::Shape::Noop);
        let mut row_ui = tbl.new_child(
            egui::UiBuilder::new()
                .id_salt(("chk-row", n))
                .max_rect(tbl.available_rect_before_wrap())
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        row_ui.ctx().accesskit_node_builder(row_ui.unique_id(), |node| {
            node.set_role(egui::Role::Row);
            node.set_row_index(n);
        });
        row_ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
        let mut head_ui = row_ui.new_child(
            egui::UiBuilder::new().max_rect(wrap_rect(&row_ui)).layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)),
        );
        head_ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
        let letter = row_letters.get(n).copied().flatten();
        if let Some(ch) = letter {
            head_ui.label(
                egui::RichText::new(format!(" {ch} "))
                    .font(theme::font_semibold(size::FONT_SMALL))
                    .color(chip_fg)
                    .background_color(chip_bg),
            );
        }
        let name = nbsp_num(row.first().map(String::as_str).unwrap_or(""));
        let lbl =
            head_ui.add(egui::Label::new(egui::RichText::new(&*name).font(theme::font_semibold(size::FONT_BODY)).color(t.text)).wrap());
        let a11y_title = letter.map_or_else(|| format!("{h0}: {name}"), |ch| format!("{h0}: {ch} · {name}"));
        a11y_cell(head_ui.ctx(), lbl.id, 0, a11y_title);
        if let Some(sc) = status_col {
            if let Some(raw) = row.get(sc) {
                let sh = columns.get(sc).map(String::as_str).unwrap_or("");
                let st = nbsp_num(raw);
                let lbl = head_ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{sh}: {st}")).font(theme::font_medium(size::FONT_SMALL)).color(t.text_dim),
                    )
                    .wrap(),
                );
                a11y_cell(head_ui.ctx(), lbl.id, sc, format!("{sh}: {st}"));
            }
        }
        let head_rect = head_ui.min_rect();
        row_ui.advance_cursor_after_rect(head_rect);

        let mut body_ui = row_ui.new_child(
            egui::UiBuilder::new().max_rect(wrap_rect(&row_ui)).layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)),
        );
        body_ui.spacing_mut().item_spacing = vec2(12.0, 2.0);
        for (c, v) in row.iter().enumerate().skip(1) {
            if Some(c) == status_col {
                continue;
            }
            let hdr = columns.get(c).map(String::as_str).unwrap_or("");
            let val = nbsp_num(v);
            let mut job = egui::text::LayoutJob::default();
            job.append(hdr, 0.0, head_fmt.clone());
            job.append("\u{00a0}", 0.0, body_fmt.clone());
            job.append(&val, 0.0, body_fmt.clone());
            let lbl = body_ui.add(egui::Label::new(job).wrap());
            a11y_cell(body_ui.ctx(), lbl.id, c, format!("{hdr}: {val}"));
        }
        let body_rect = body_ui.min_rect();
        row_ui.advance_cursor_after_rect(body_rect);
        let row_rect = row_ui.min_rect();
        tbl.advance_cursor_after_rect(row_rect);
        let r = row_rect.expand2(vec2(4.0, 3.0));
        let fill = if n % 2 == 0 { tbl.visuals().faint_bg_color } else { egui::Color32::TRANSPARENT };
        tbl.painter().set(stripe, egui::Shape::rect_filled(r, egui::CornerRadius::same(3), fill));
        tbl.add_space(4.0);
    }
    let tbl_rect = tbl.min_rect();
    ui.advance_cursor_after_rect(tbl_rect);
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bikecraft_ui_kit::theme::{Accent, Tokens};
    use egui::{pos2, Pos2, Rect};

    fn rel_lum(c: egui::Color32) -> f32 {
        let lin = |u: u8| {
            let s = f32::from(u) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let (la, lb) = (rel_lum(a), rel_lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn make_slots(keys: &[&'static str], start: char) -> Vec<Slot<'static>> {
        (start..='Z')
            .zip(keys)
            .map(|(letter, &key)| Slot {
                letter,
                name: key,
                key,
                field: Id::NULL,
                framed: false,
                enabled: true,
                focused: false,
                hovered: false,
            })
            .collect()
    }

    #[test]
    fn all_check_diagrams_parse_across_six_locales_states_themes_and_widths() {
        let cases: &[(&str, char, &[&str], &[&str])] = &[
            ("check_tolerances", 'A', &["front_x", "front_z", "rear_x", "rear_z", "front_radius", "rear_radius"], &[""]),
            (
                "check_mass-cog",
                'A',
                &["mass_g", "mass_uncertainty_g", "center_x", "uncertainty_x", "center_y", "uncertainty_y", "center_z", "uncertainty_z"],
                &["declared:declared:off", "calculated:missing:off"],
            ),
            ("check_mass-cog", 'A', &[], &["disabled"]),
            (
                "check_mass-item",
                'I',
                &["quantity", "volume_mm3", "volume_uncertainty_mm3", "density_g_cm3", "density_uncertainty_g_cm3"],
                &["calculated:declared:on", "calculated:declared:off", "declared:declared:off"],
            ),
            (
                "check_mass-item",
                'J',
                &["volume_mm3", "volume_uncertainty_mm3", "density_g_cm3", "density_uncertainty_g_cm3"],
                &["calculated:declared:on"],
            ),
            ("check_steering-toe", 'A', &["angle_deg", "step_deg"], &["", "no_shoes"]),
            ("check_steering-front", 'A', &["angle_deg", "step_deg"], &[""]),
            (
                "check_steering-mounted",
                'A',
                &["angle_deg", "step_deg", "hand", "radius", "offset_x", "offset_y", "offset_z"],
                &["left:start:on", "right:end:off"],
            ),
            ("check_lean", 'A', &["side", "phase", "angle_deg"], &["right:ok", "left:no_drive"]),
            ("check_fork_travel", 'A', &["steering_angle_deg", "max_step_mm", "tolerance_mm"], &["", "no_suspension"]),
            ("check_fork_domain", 'A', &["from_deg", "to_deg", "max_step_deg", "max_step_mm", "tolerance_mm"], &["", "no_suspension"]),
            (
                "check_uci-frame",
                'A',
                &["bb_height", "front_center", "rear_center", "overall_length", "overall_width", "fork_inside", "rear_triangle_inside"],
                &[""],
            ),
            ("check_uci-wheels", 'H', &["front_diameter", "rear_diameter", "front_rim_height", "rear_rim_height"], &[""]),
            (
                "check_uci-wheels",
                'H',
                &[
                    "front_diameter",
                    "rear_diameter",
                    "front_rim_height",
                    "rear_rim_height",
                    "front_spoke_count",
                    "rear_spoke_count",
                    "front_spoke_section_max",
                    "rear_spoke_section_max",
                ],
                &["spokes"],
            ),
            ("check_uci-fit", 'P', &["saddle_tip_x", "saddle_angle", "bar_width", "hood_inner_gap", "lever_angle"], &[""]),
            (
                "check_inspection",
                'A',
                &["head_angle", "seat_angle", "reach", "stack", "chainstay", "bb_drop", "rear_left", "rear_right"],
                &["", "tol"],
            ),
        ];

        for &(id, start, keys, states) in cases {
            let slots = make_slots(keys, start);
            for &state in states {
                let spec = Spec {
                    id,
                    height: 180.,
                    aspect: 225. / 360.,
                    min_height: Some(134.),
                    chips: false,
                    badges_below: false,
                    room: 400.,
                    frame: false,
                    context: None,
                    tube_ends: None,
                    tube_hosts: [""; 2],
                    open: true,
                    state,
                };
                for lang in Lang::ALL {
                    let svg = check_svg(lang, id, state, &slots, None);
                    assert!(!svg.contains('{'), "{id} ({state}) unresolved placeholder in {}", lang.code());
                    usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap_or_else(|e| panic!("{id} ({state}): {e}"));
                    for chunk in svg.split(r#"font-size=""#).skip(1) {
                        let px: f32 = chunk.split('"').next().unwrap().parse().unwrap();
                        let rendered = px * (216.0 / 360.0);
                        assert!(rendered >= 11.0, "{id}: font-size={px} renders at {rendered:.2}pt < 11pt");
                    }
                    let idle = check_caption(lang, &spec, None);
                    assert!(!idle.contains('{') && !idle.starts_with("diagram.") && idle != "?", "{id} idle in {}", lang.code());
                    for (idx, &key) in keys.iter().enumerate() {
                        assert!(svg.contains(&format!(r#"data-d="{key}""#)), "{id} ({state}) missing data-d={key}");
                        let lit = lit_svg(&check_svg(lang, id, state, &slots, Some(key)), key, 2.8);
                        for dark in [false, true] {
                            let themed = crate::preview::themed_svg(&lit, &Tokens::new(dark, Accent::Blue), false, false).unwrap();
                            usvg::roxmltree::Document::parse(&themed).unwrap();
                        }
                        let cap = check_caption(lang, &spec, Some(&slots[idx]));
                        assert!(!cap.contains('{') && !cap.starts_with("diagram.") && cap != "?", "{id}.{key} in {}", lang.code());
                    }
                    // Verify optional marks are absent when not in slots (zero orphaned guides).
                    if id == "check_mass-item" && !keys.contains(&"quantity") {
                        assert!(!svg.contains(r#"data-d="quantity""#), "quantity guide must hide on components");
                    }
                    if id == "check_uci-wheels" && !keys.contains(&"front_spoke_count") {
                        assert!(!svg.contains(r#"data-d="front_spoke_count""#), "spoke guides must hide on Feb UCI");
                    }
                }
                // Verify 24x24 pt badge separation across minimum, default, max desktop and phone widths.
                let marks_id = if id == "check_lean" && lean_parts(state).0 == "left" { "check_lean-left" } else { id };
                let marks = text(Lang::It, marks_id, "marks");
                for width in [224.0_f32, 256.0, 336.0, 358.0] {
                    let size = vec2(width - 8.0, (width - 8.0) * 225.0 / 360.0);
                    let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.0);
                    let mut placed: Vec<(&str, Rect)> = Vec::new();
                    for &key in keys {
                        let [x, y] = mark(marks, key).unwrap_or_else(|| panic!("{marks_id}: missing mark {key}"));
                        let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                        let target = Rect::from_center_size(centre, vec2(24.0, 24.0));
                        for (other_key, other) in &placed {
                            assert!(!target.intersects(*other), "{marks_id}: {key} overlaps {other_key} at width {width}");
                        }
                        placed.push((key, target));
                    }
                }
            }
        }

        // WCAG 2.2 contrast in light and dark themes (diagram palette + result-row letter chips).
        for dark in [false, true] {
            let t = Tokens::new(dark, Accent::Blue);
            assert!(contrast(t.drawing.frame, t.drawing.bg) >= 4.5, "dark={dark} frame contrast");
            assert!(contrast(t.text, t.drawing.bg) >= 4.5, "dark={dark} caption contrast");
            assert!(contrast(t.drawing.dimension, t.drawing.bg) >= 3.0, "dark={dark} guide contrast");
            assert!(contrast(t.accent, t.drawing.bg) >= 3.0, "dark={dark} accent contrast");
            let (chip_bg, chip_fg) = t.badge_colors(false);
            assert!(contrast(chip_fg, chip_bg) >= 4.5, "dark={dark} result-row letter chip contrast");
        }
    }
}
