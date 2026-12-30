//! The panel diagram's widget: what [`super::diagram`] documents, behind its door. Online it
//! is in the second module, which loads with the first diagram; keep `panel_diagram` out
//! of the names of anything that must stay in the startup module.

use std::borrow::Cow;

use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Id, Pos2, Rect, Sense, Ui};

use super::diagram::{Shown, Slot, Spec};
use crate::form_ui::{badge_with, form_svg};
use crate::i18n::Lang;

pub(super) mod accessories;
pub(super) mod add_tube;
mod checks;
pub(super) mod refusal;
pub(super) mod cockpit;
pub(super) mod color_sc2;
pub(super) mod fit;
pub(super) mod frame;
pub(super) mod power_unit;
mod sc2_home;
mod slider;
mod solve_modes;
#[cfg(test)]
mod measurement_contrast;
pub(super) mod studies;
pub(super) mod tubes;
pub(super) use crate::size_run::panel_diagram as size_run;

pub(super) use checks::{show_form as show_check, stacked_table};
pub(super) use sc2_home::show_form as show_drive_compat;

/// Resolve the drawing from the draft only after the shared module has loaded.
#[inline(never)]
pub(super) fn draft_state(app: &crate::app::BikeCraftApp, id: &str, form: &super::Form, draft: &[String]) -> String {
    use crate::form_ui::draft_value;

    if frame::family(id) {
        frame::draft_state(app, id, form, draft)
    } else if id.starts_with("guide_") {
        fit::state(form, draft, app.settings.units)
    } else if id.starts_with("acc_") {
        accessories::draft_state(form, draft)
    } else if tubes::is_tubes_diagram(id) {
        tubes::draft_state(app, id, form, draft)
    } else if id.starts_with("slider_") {
        form.field("slide.state").map(|f| f.value.clone()).unwrap_or_default()
    } else if id.starts_with("cable_guide") {
        let tube = draft_value(form, draft, "g.tube").unwrap_or("down_tube");
        let mode = if id == "cable_guide-placed" {
            "placed"
        } else if draft_value(form, draft, "g.reference") == Some("end") {
            "end"
        } else {
            "start"
        };
        format!("{tube}:{mode}")
    } else if id == "wheels" && form.field("rim_bsd_mm").is_none() {
        "tyre_only".into()
    } else if id == "posture" {
        let pitch = if draft_value(form, draft, "vary_pitch") == Some("true") { "vary" } else { "fixed" };
        let gap = crate::forms::ciclista::posture_gap_contact(app).state_key();
        format!("{pitch}:{gap}")
    } else if id.starts_with("shoes-") {
        let side = app.panel().and_then(|p| p.sel.get("side")).map(String::as_str).unwrap_or("left");
        let reference = draft_value(form, draft, "fore_aft_reference").unwrap_or("toe");
        format!("{side}:{reference}")
    } else if id == "derailleur_front" {
        let family = draft_value(form, draft, "family").unwrap_or("none");
        let cage = if draft_value(form, draft, "show_cage") == Some("false") { "off" } else { "on" };
        let swing = draft_value(form, draft, "swing").unwrap_or("radial_and_lateral");
        let rings = if app.doc().drawing.scene["drivetrain"]["parameters"]["chainrings"].as_array().is_some_and(|a| a.len() >= 2) {
            "multi"
        } else {
            "single"
        };
        format!("{family}:{cage}:{swing}:{rings}")
    } else if id == "derailleur_rear" {
        draft_value(form, draft, "family").unwrap_or("none").to_owned()
    } else {
        String::new()
    }
}

const CHIP_ROW: f32 = 28.0;
/// Below this panel width the letters leave the drawing for the chip row.
const CHIPS_BELOW: f32 = 240.0;
/// The drawing is at least this high with its letters on it, and at least `MIN_NARROW` high
/// with them in the chip row; with less room than that and its caption it folds into a strip.
const MIN_LETTERS: f32 = 134.0;
const MIN_NARROW: f32 = 100.0;
/// Beside the fields of a low window it gets no smaller than this to make room for its caption.
/// `below` counts the longest caption, so a column two lines short of it still tries.
const COLUMN_MIN: f32 = 72.0;

/// How high a drawing beside the fields may be to leave its caption whole in the column. A column
/// far too low for both (text at 150 % on a phone on its side) scrolls, the drawing at its size.
pub(super) fn column_height(ui: &Ui, below: f32) -> Option<f32> {
    let room = bikecraft_ui_kit::widgets::drawing_room(ui)? - below;
    (room >= COLUMN_MIN - 24.0).then_some(room.max(COLUMN_MIN))
}

/// The text of the diagram `id`: `part` is "svg", "marks", "frame" or a field key.
fn text(lang: Lang, id: &str, part: &str) -> &'static str {
    lang.t(&text_key(lang, id, part))
}

/// The key of [`text`], for a part the diagram may lack.
fn text_key(lang: Lang, id: &str, part: &str) -> String {
    let id = if matches!(id, "own_fork" | "own_fork_axial") { "fork" } else { id };
    // A variant of a diagram (`motor-rack` of `motor`) keeps the base's texts it does not replace.
    let own = format!("diagram.{id}.{part}");
    if lang.has(&own) {
        return own;
    }
    format!("diagram.{}.{part}", id.split('-').next().unwrap_or(id))
}

/// The SVG with the lines of `key` in the accent. A line takes the dimension ink of the
/// drawing's root unless it is lit.
fn lit_svg(svg: &str, key: &str, width: f32) -> String {
    let tag = format!(r#"data-d="{key}""#);
    svg.replace(&tag, &format!(r##"{tag} data-drawing-annotations="true" stroke="#657568" stroke-width="{width}""##))
}

fn lit_width(id: &str, on_drawing: bool) -> f32 {
    if matches!(id, "motor" | "drive_compat") {
        4.8
    } else if id == "motor-outer" {
        4.6
    } else if id.starts_with("beam")
        || id.starts_with("motor")
        || matches!(
            id,
            "seatstay_section" | "stay_bend" | "stay_bend-seat" | "import_frame" | "special_cargo" | "special_wheel_deck" | "special_longtail"
        )
    {
        4.2
    } else if id.starts_with("handlebar-") || matches!(id, "tube_sections" | "chainstay_section" | "primary") {
        3.6
    } else if matches!(id, "saddle" | "posture") || id.starts_with("saddle-") || id.starts_with("seatpost-") || id.starts_with("shoes-") {
        3.2
    } else if id.starts_with("tube_profile-") {
        3.0
    } else if on_drawing {
        2.8
    } else {
        2.0
    }
}

fn visible_svg(svg: &str, slots: &[Slot]) -> String {
    // Optional dimensions occupy their own SVG line and draw only when their field exists.
    svg.lines()
        .filter(|line| {
            let Some((_, key)) = line.split_once(r#"data-optional="1" data-d=""#) else { return true };
            key.split_once('"').is_some_and(|(key, _)| slots.iter().any(|s| s.key == key))
        })
        .collect()
}

/// Where the letter of `key` sits on the drawing, from the diagram's `marks` text.
fn mark(marks: &str, key: &str) -> Option<[f32; 2]> {
    marks.split(';').find_map(|entry| {
        let mut part = entry.split(' ');
        (part.next()? == key).then_some(())?;
        Some([part.next()?.parse().ok()?, part.next()?.parse().ok()?])
    })
}

/// The same fork art serves the mounted fork, the library and its printed card.
pub(super) fn fork_art(lang: Lang, keys: &[&str]) -> String {
    text(lang, "fork", "svg")
        .lines()
        .filter(|line| {
            line.split_once(r#"data-d=""#)
                .or_else(|| line.split_once(r#"data-if=""#))
                .and_then(|(_, tail)| tail.split('"').next())
                .is_none_or(|key| keys.contains(&key))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn fork_mark(lang: Lang, key: &str) -> Option<[f32; 2]> {
    mark(text(lang, "fork", "marks"), key)
}

/// One reference at rest. The selected pair shares the same datums on both axes.
fn reference_svg(lang: Lang, slots: &[Slot], frame: bool, lit: Option<usize>) -> String {
    let active = if frame { "frame" } else { "ground" };
    let mut svg = String::new();
    for line in text(lang, "references", "svg").lines() {
        let Some((basis, field)) =
            line.split_once(r#"data-ref=""#).and_then(|(_, tail)| tail.split('"').next()).and_then(|key| key.split_once(' '))
        else {
            svg.push_str(line);
            continue;
        };
        let selected = lit.is_some_and(|i| slots[i].key == field);
        let tag = line.contains("data-tag");
        if !selected && (basis != active || tag || !slots.iter().any(|slot| slot.key == field)) {
            continue;
        }
        let ink = if selected {
            let paint = if basis == "frame" { r##"data-drawing-annotations="true" stroke="#657568""## } else { r##"stroke="#963a00""## };
            let width = if basis == active { "3.8" } else { "3.1" };
            Cow::Owned(format!(r#"{paint} stroke-width="{width}""#))
        } else {
            Cow::Borrowed(if lit.is_some() { r#"opacity=".33""# } else { "" })
        };
        svg.push_str(&line.replace(r#"data-ink="""#, &ink));
    }
    svg.replace("{frame}", text(lang, "references", "frame")).replace("{ground}", text(lang, "references", "ground"))
}

/// Start and end joint keys (`short` for SVG labels, `full` for captions) of a cable host tube.
fn cable_tube_joints(tube: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    match tube {
        "down_tube" => ("joint_bb_short", "joint_head", "joint_bb", "joint_head"),
        "top_tube" => ("joint_seat", "joint_head", "joint_seat", "joint_head"),
        "seat_tube" => ("joint_bb_short", "joint_top", "joint_bb", "joint_top"),
        "head_tube" => ("joint_bottom", "joint_top", "joint_bottom", "joint_top"),
        "chain_left" | "chain_drive" => ("joint_bb_short", "joint_dropout", "joint_bb", "joint_dropout"),
        "seat_left" | "seat_drive" => ("joint_seat", "joint_dropout", "joint_seat", "joint_dropout"),
        _ => ("", "", "", ""),
    }
}

fn cable_guide_state<'a>(spec: &Spec<'a>) -> (&'a str, &'a str) {
    let default_mode = if spec.id == "cable_guide-placed" { "placed" } else { "start" };
    match spec.state.split_once(':') {
        Some((tube, mode)) if !tube.is_empty() && !mode.is_empty() => (tube, mode),
        _ => ("down_tube", default_mode),
    }
}

/// The guide's host: a frame tube by its own word, an added one by the name the
/// panel reads (`Spec::tube_hosts`).
fn cable_tube_name(lang: Lang, spec: &Spec, tube: &str) -> String {
    let key = format!("cables.tube.{tube}");
    if lang.has(&key) {
        lang.t(&key).to_owned()
    } else if spec.tube_hosts[0].is_empty() {
        tube.to_owned()
    } else {
        spec.tube_hosts[0].to_owned()
    }
}

fn cable_guide_svg(lang: Lang, spec: &Spec) -> String {
    let (tube, mode) = cable_guide_state(spec);
    let (start_short, end_short, _, _) = cable_tube_joints(tube);
    let start_word = lang.t("section.start");
    let end_word = lang.t("section.end");
    let start_end =
        if start_short.is_empty() { start_word.to_owned() } else { format!("{start_word} · {}", text(lang, "cable_guide", start_short)) };
    let end_end =
        if end_short.is_empty() { end_word.to_owned() } else { format!("{end_word} · {}", text(lang, "cable_guide", end_short)) };
    let filtered: String = text(lang, "cable_guide", "svg")
        .lines()
        .filter(|line| {
            let Some((_, tail)) = line.split_once(r#"data-when=""#) else { return true };
            let Some((when, _)) = tail.split_once('"') else { return true };
            match mode {
                "placed" => when == "placed",
                "end" => matches!(when, "end" | "legacy"),
                _ => matches!(when, "start" | "legacy"),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    // Two lines: centred under its half of the drawing, one line of a long language starts outside it.
    let note = text(lang, "cable_guide", "placed_note");
    let half = note.match_indices(' ').min_by_key(|(at, _)| at.abs_diff(note.len() / 2)).map_or(note.len(), |m| m.0);
    let (placed_a, placed_b) = note.split_at(half);
    crate::i18n::fill(
        &filtered,
        &[
            ("tube", &cable_tube_name(lang, spec, tube)),
            ("start_end", &start_end),
            ("end_end", &end_end),
            ("drive", text(lang, "cable_guide", "drive")),
            ("up", text(lang, "cable_guide", "up")),
            ("example_tag", text(lang, "cable_guide", "example")),
            ("clip_only", text(lang, "cable_guide", "clip_only")),
            ("placed_a", placed_a),
            ("placed_b", placed_b.trim_start()),
        ],
    )
}

fn cable_route_svg(lang: Lang) -> String {
    crate::i18n::fill(
        text(lang, "cable_route", "svg"),
        &[
            ("bb", text(lang, "cable_route", "bb")),
            ("bb_short", text(lang, "cable_guide", "joint_bb_short")),
            ("left", text(lang, "cable_route", "left")),
            ("drive", text(lang, "cable_guide", "drive")),
            ("channel_title", lang.t("cables.point.channel")),
            ("example_tag", text(lang, "cable_guide", "example")),
        ],
    )
}

fn saddle_svg(lang: Lang, id: &str) -> String {
    let mode = match id {
        "saddle-detached" => "detached",
        "saddle-height" => "height",
        "saddle-xy" => "saddle_xy",
        "saddle-clamp" => "clamp_xy",
        _ => "manual",
    };
    let filtered: String = text(lang, "saddle", "svg")
        .lines()
        .filter(|line| line.split_once(r#"data-mode=""#).and_then(|(_, tail)| tail.split('"').next()).is_none_or(|wanted| wanted == mode))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = filtered;
    for key in
        ["side", "top", "ahead", "top_center", "fit_ref", "clamp", "mode_manual", "illustrative", "independent", "no_targets", "side_ext"]
    {
        out = out.replace(&format!("{{{key}}}"), text(lang, "saddle", key));
    }
    out
}

fn seatpost_base(id: &str) -> &'static str {
    if id.starts_with("seatpost-dropper") {
        "seatpost-dropper"
    } else {
        "seatpost-rigid"
    }
}

fn seatpost_svg(lang: Lang, id: &str) -> String {
    let base = seatpost_base(id);
    let detached = id.ends_with("-detached");
    let calc = id.ends_with("-calc");
    let filtered: String = text(lang, base, "svg")
        .lines()
        .filter(|line| {
            if line.contains(r#"data-mounted="1""#) {
                return !detached;
            }
            if line.contains(r#"data-detached="1""#) {
                return detached;
            }
            if line.contains(r#"data-calc="1""#) {
                return calc;
            }
            true
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut out =
        filtered.replace("{post}", text(lang, "seatpost", if base == "seatpost-dropper" { "dropper_short" } else { "rigid_short" }));
    for key in ["ahead", "extended", "compressed", "calculated", "origin", "independent"] {
        out = out.replace(&format!("{{{key}}}"), text(lang, "seatpost", key));
    }
    out
}

fn wheels_svg(lang: Lang, side: &str, slots: &[Slot]) -> String {
    let source = text(lang, "wheels", "svg");
    let tyre_only;
    let mounted = slots.iter().any(|slot| !matches!(slot.key, "tire_bsd_mm" | "tire_height_mm" | "tire_width_mm"));
    let art = if mounted {
        source
    } else {
        tyre_only = source.lines().filter(|line| !line.contains("data-mounted")).collect::<Vec<_>>().join("\n");
        &tyre_only
    };
    let mut art = visible_svg(art, slots);
    for key in ["diameter", "section", "hub"] {
        art = art.replace(&format!("{{{key}}}"), text(lang, "wheels", key));
    }
    if !mounted {
        art = art.replace("0 0 224 200", "0 0 224 116").replace("y=\"193\"", "y=\"109\"");
    }
    art.replace("{side}", side)
}

/// Parse `"member:mode:rev:station_kind:bend_num"` from `Spec::state`.
fn tube_profile_state<'a>(spec: &Spec<'a>) -> (&'a str, &'a str, bool, bool, &'a str) {
    let mut parts = spec.state.split(':');
    let member = parts.next().filter(|s| !s.is_empty()).unwrap_or("top_tube");
    let mode = parts.next().filter(|s| !s.is_empty()).unwrap_or("nodes");
    let rev = parts.next() == Some("1");
    let fixed_station = parts.next() == Some("fixed");
    let bend_num = parts.next().filter(|s| !s.is_empty()).unwrap_or("0");
    (member, mode, rev, fixed_station, bend_num)
}

fn tube_profile_svg(lang: Lang, spec: &Spec) -> String {
    let (_, mode, ..) = tube_profile_state(spec);
    let filtered: String = text(lang, spec.id, "svg")
        .lines()
        .filter(|line| line.split_once(r#"data-when=""#).and_then(|(_, tail)| tail.split('"').next()).is_none_or(|when| when == mode))
        .collect::<Vec<_>>()
        .join("\n");
    crate::i18n::fill(
        &filtered,
        &[
            ("section", text(lang, "tube_profile", "section")),
            ("blank", text(lang, "tube_profile", "blank")),
            ("bends", text(lang, "tube_profile", "bends")),
            ("example", text(lang, "tube_profile", "example")),
            ("angle_calc", text(lang, "tube_profile", "angle_calc")),
        ],
    )
}

fn posture_state(state: &str) -> (&str, &str) {
    match state.split_once(':') {
        Some((pitch, gap)) if !pitch.is_empty() && !gap.is_empty() => (pitch, gap),
        _ => (state, "both"),
    }
}

fn posture_svg(lang: Lang, state: &str) -> String {
    let (pitch, gap) = posture_state(state);
    let pitch_state = text(lang, "posture", if pitch == "vary" { "active" } else { "off" });
    let filtered: String = text(lang, "posture", "svg")
        .lines()
        .filter(|line| {
            line.split_once(r#"data-gap=""#)
                .and_then(|(_, tail)| tail.split('"').next())
                .is_none_or(|wanted| gap == "both" || wanted == gap || (wanted == "pedal" && gap.starts_with("pedal")))
        })
        .collect::<Vec<_>>()
        .join("\n");
    crate::i18n::fill(
        &filtered,
        &[
            ("rider", text(lang, "posture", "rider")),
            ("ahead", text(lang, "posture", "ahead")),
            ("hip", text(lang, "posture", "hip")),
            ("readouts", text(lang, "posture", "readouts")),
            ("pitch", text(lang, "posture", "pitch")),
            ("pitch_state", pitch_state),
            ("foot", text(lang, "posture", "foot")),
        ],
    )
}

fn shoes_state(state: &str) -> (&str, &str) {
    match state.split_once(':') {
        Some((side, reference)) if !side.is_empty() && !reference.is_empty() => (side, reference),
        _ => ("left", "toe"),
    }
}

fn shoes_svg(lang: Lang, id: &str, state: &str) -> String {
    let mode = if id == "shoes-clipless" { "clipless" } else { "platform" };
    let (side, reference) = shoes_state(state);
    let filtered: String = text(lang, "shoes", "svg")
        .lines()
        .filter(|line| {
            let mode_ok =
                line.split_once(r#"data-mode=""#).and_then(|(_, tail)| tail.split('"').next()).is_none_or(|wanted| wanted == mode);
            let ref_ok =
                line.split_once(r#"data-ref=""#).and_then(|(_, tail)| tail.split('"').next()).is_none_or(|wanted| wanted == reference);
            mode_ok && ref_ok
        })
        .collect::<Vec<_>>()
        .join("\n");
    crate::i18n::fill(
        &filtered,
        &[
            ("side", text(lang, "shoes", "side")),
            ("side_tag", text(lang, "shoes", if side == "right" { "right_short" } else { "left_short" })),
            ("ahead", text(lang, "shoes", "ahead")),
            ("top", text(lang, "shoes", "top")),
            ("outward", text(lang, "shoes", "outward")),
            ("stance", text(lang, "shoes", "stance")),
        ],
    )
}

fn derailleur_front_state(state: &str) -> (&str, bool, &str, bool) {
    let mut parts = state.split(':');
    let family = parts.next().filter(|s| !s.is_empty()).unwrap_or("none");
    let cage_on = parts.next() != Some("off");
    let swing = parts.next().filter(|s| !s.is_empty()).unwrap_or("radial_and_lateral");
    let single_ring = parts.next() == Some("single");
    (family, cage_on, swing, single_ring)
}

fn derailleur_state_note(id: &str, state: &str, key: &str) -> Option<&'static str> {
    if key == "clamp_diameter_mm" {
        return None;
    }
    if id == "derailleur_front" {
        let (family, cage_on, _, single_ring) = derailleur_front_state(state);
        if family == "none" {
            return Some("state_absent_note");
        }
        if key == "direct_spacing_mm" && family != "direct" {
            return Some("state_direct_only");
        }
        if matches!(key, "pitch_gap_mm" | "cage_length_mm" | "cage_width_mm" | "cage_angle_deg" | "cage_yaw_deg") {
            if !cage_on {
                return Some("state_cage_hidden");
            }
            if single_ring {
                return Some("state_single_ring");
            }
        }
        return None;
    }
    (id == "derailleur_rear" && state == "none").then_some("state_absent_note")
}

fn derailleur_inactive(id: &str, state: &str, key: &str) -> bool {
    derailleur_state_note(id, state, key).is_some()
}

fn derailleur_svg(lang: Lang, id: &str, state: &str, slots: &[Slot], lit_key: Option<&str>) -> String {
    let raw = text(lang, id, "svg");
    let filled = if id == "derailleur_front" {
        crate::i18n::fill(raw, &[("left", text(lang, id, "left")), ("right", text(lang, id, "right")), ("frame", text(lang, id, "frame"))])
    } else {
        crate::i18n::fill(raw, &[("left", text(lang, id, "left"))])
    };
    filled
        .lines()
        .filter(|line| {
            let Some((_, key)) = line.split_once(r#"data-optional="1" data-d=""#) else { return true };
            key.split_once('"').is_some_and(|(key, _)| slots.iter().any(|s| s.key == key))
        })
        .map(|line| {
            let Some((_, tail)) = line.split_once(r#"data-d=""#) else { return Cow::Borrowed(line) };
            let Some((key, _)) = tail.split_once('"') else { return Cow::Borrowed(line) };
            if lit_key != Some(key) && derailleur_inactive(id, state, key) {
                let tag = format!(r#"data-d="{key}""#);
                Cow::Owned(line.replace(&tag, &format!(r#"{tag} stroke-dasharray="4 3""#)))
            } else {
                Cow::Borrowed(line)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The datum or idle hint, with the qualifier for this view.
fn caption(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> Cow<'static, str> {
    if spec.id == "drive_compat" {
        return slot.map_or_else(|| Cow::Borrowed(text(lang, "drive_compat", "legend")), |slot| Cow::Owned(slot.name.to_owned()));
    }
    if spec.id.starts_with("guide_") {
        return fit::caption(lang, spec, slot);
    }
    if frame::family(spec.id) {
        return frame::caption(lang, spec, slot);
    }
    if spec.id.starts_with("acc_") {
        return accessories::caption(lang, spec, slot);
    }
    if tubes::is_tubes_diagram(spec.id) {
        return tubes::caption(lang, spec, slot);
    }
    if spec.id == "wheels" {
        let key = slot.map_or(if spec.state == "tyre_only" { "tyre_only" } else { "idle" }, |s| s.key);
        return Cow::Borrowed(text(lang, "wheels", key));
    }
    if spec.id.starts_with("cable_guide") {
        let Some(slot) = slot else { return Cow::Borrowed(text(lang, "cable_guide", "idle")) };
        let (tube, mode) = cable_guide_state(spec);
        let (_, _, start_full, end_full) = cable_tube_joints(tube);
        let start_joint = if start_full.is_empty() { lang.t("section.start") } else { text(lang, "cable_guide", start_full) };
        let end_joint = if end_full.is_empty() { lang.t("section.end") } else { text(lang, "cable_guide", end_full) };
        return match slot.key {
            "g.tube" => Cow::Owned(
                lang.f("diagram.cable_guide.g.tube", &[("tube", &cable_tube_name(lang, spec, tube)), ("start", start_joint), ("end", end_joint)]),
            ),
            "g.reference" | "g.distance_mm" => {
                let (from, joint) =
                    if mode == "end" { (lang.t("cables.guide.end"), end_joint) } else { (lang.t("cables.guide.start"), start_joint) };
                Cow::Owned(lang.f(&format!("diagram.cable_guide.{}", slot.key), &[("from", from), ("joint", joint)]))
            }
            _ => Cow::Borrowed(text(lang, "cable_guide", slot.key)),
        };
    }
    if spec.id == "cable_route" {
        let Some(slot) = slot else { return Cow::Borrowed(text(lang, "cable_route", "idle")) };
        return Cow::Borrowed(text(lang, "cable_route", slot.key));
    }
    if spec.id.starts_with("tube_profile-") {
        let (member, mode, rev, fixed_station, bend_num) = tube_profile_state(spec);
        let tube = lang.t(&format!("tube.role.{member}"));
        let endpoints = lang.t(&format!("tube.endpoints.{member}"));
        let Some(slot) = slot else {
            return Cow::Owned(lang.f("diagram.tube_profile.idle", &[("tube", tube), ("endpoints", endpoints)]));
        };
        return match slot.key {
            "width_mm" => Cow::Owned(lang.f("diagram.tube_profile.width_mm", &[("label", slot.name)])),
            "height_mm" => Cow::Owned(lang.f("diagram.tube_profile.height_mm", &[("label", slot.name)])),
            "station_pos" => {
                if fixed_station {
                    Cow::Borrowed(text(lang, "tube_profile", "station_pos_fixed"))
                } else if mode == "stock" {
                    Cow::Borrowed(text(lang, "tube_profile", "station_pos_stock"))
                } else {
                    Cow::Owned(lang.f("diagram.tube_profile.station_pos_nodes", &[("endpoints", endpoints)]))
                }
            }
            "stock_length_mm" | "trim_start_mm" => {
                let base = text(lang, "tube_profile", slot.key);
                if mode != "stock" {
                    Cow::Owned(format!("{base}\n{}", text(lang, "tube_profile", "stock_disabled_note")))
                } else if rev && slot.key == "trim_start_mm" {
                    Cow::Owned(format!("{base}\n{}", text(lang, "tube_profile", "stock_reversed_note")))
                } else {
                    Cow::Borrowed(base)
                }
            }
            "bend_fraction" | "bend_offset_mm" | "bend_radius_mm" => {
                let base = if slot.key == "bend_fraction" {
                    lang.f("diagram.tube_profile.bend_fraction", &[("endpoints", endpoints)])
                } else {
                    text(lang, "tube_profile", slot.key).to_owned()
                };
                if bend_num == "0" {
                    Cow::Owned(format!("{base}\n{}", text(lang, "tube_profile", "bends_empty_note")))
                } else {
                    Cow::Owned(format!("{} · {base}", lang.f("tube.bend", &[("index", bend_num)])))
                }
            }
            _ => Cow::Borrowed(text(lang, "tube_profile", slot.key)),
        };
    }
    if spec.id == "solve_modes" {
        return Cow::Owned(format!("{}\n{}", solve_modes::caption(lang, slot.map_or("reach_stack", |s| s.key)), solve_modes::note(lang)));
    }
    if spec.id == "references" {
        let Some(slot) = slot else { return Cow::Borrowed(text(lang, spec.id, "legend")) };
        let family = match slot.key {
            "reach" | "stack" | "head_angle" | "seat_angle" => "primary",
            "bb_drop" | "rear_horizontal" => "rear",
            _ => spec.id,
        };
        let datum = text(lang, family, slot.key);
        let basis = text(lang, spec.id, if spec.frame { "frame" } else { "ground" });
        return Cow::Owned(format!("{basis} · {datum}"));
    }

    if let Some(ends) = spec.tube_ends {
        return add_tube::caption(lang, ends, spec.tube_hosts, slot);
    }
    if spec.id.starts_with("seatpost-") {
        if let Some(slot) = slot {
            if slot.key == "exposed_length_mm" && spec.id.ends_with("-calc") {
                return Cow::Borrowed(text(lang, "seatpost", "exposed_calc"));
            }
            if slot.key == "exposed_length_mm" && spec.id.ends_with("-detached") {
                return Cow::Borrowed(text(lang, "seatpost", "exposed_detached"));
            }
            if spec.id.ends_with("-detached")
                && matches!(slot.key, "post_diameter_mm" | "insertion_mm" | "minimum_insertion_mm" | "free_insertion_depth_mm")
            {
                return Cow::Owned(format!("{}\n{}", text(lang, "seatpost", slot.key), text(lang, "seatpost", "detached_note")));
            }
        }
    }
    if spec.id == "derailleur_front" {
        let (family, cage_on, swing, single_ring) = derailleur_front_state(spec.state);
        let Some(slot) = slot else {
            return Cow::Borrowed(if family == "none" {
                text(lang, "derailleurs", "state_absent_idle")
            } else if !cage_on {
                text(lang, "derailleurs", "state_cage_hidden_idle")
            } else if single_ring {
                text(lang, "derailleurs", "state_single_ring_idle")
            } else {
                lang.t("letter_hint")
            });
        };
        let base = if slot.key == "pitch_gap_mm" && swing == "lateral" {
            text(lang, "derailleur_front", "pitch_gap_mm_lateral")
        } else {
            text(lang, "derailleur_front", slot.key)
        };
        return match derailleur_state_note(spec.id, spec.state, slot.key) {
            Some(note_key) => Cow::Owned(format!("{base}\n{}", text(lang, "derailleurs", note_key))),
            None => Cow::Borrowed(base),
        };
    }
    if spec.id == "derailleur_rear" {
        let absent = spec.state == "none";
        let Some(slot) = slot else {
            return Cow::Borrowed(if absent { text(lang, "derailleurs", "state_absent_idle") } else { lang.t("letter_hint") });
        };
        let base = text(lang, "derailleur_rear", slot.key);
        return match derailleur_state_note(spec.id, spec.state, slot.key) {
            Some(note_key) => Cow::Owned(format!("{base}\n{}", text(lang, "derailleurs", note_key))),
            None => Cow::Borrowed(base),
        };
    }
    let datum = slot.map_or_else(
        || lang.t("letter_hint"),
        |slot| {
            if spec.id.starts_with("shoes-") && slot.key == "fore_aft_mm" && shoes_state(spec.state).1 == "heel" {
                text(lang, "shoes", "fore_aft_mm_heel")
            } else if spec.id == "posture" && slot.key == "pose_gap" {
                let key = match posture_state(spec.state).1 {
                    "bar" => "pose_gap_bar",
                    "pedal-right" => "pose_gap_pedal_right",
                    "pedal-left" => "pose_gap_pedal_left",
                    "pedal" => "pose_gap_pedal",
                    _ => "pose_gap",
                };
                text(lang, "posture", key)
            } else {
                text(lang, spec.id, slot.key)
            }
        },
    );
    if let Some(side) = spec.context {
        Cow::Owned(format!("{side} · {datum}"))
    } else if spec.frame && slot.is_some_and(|s| s.framed) {
        Cow::Owned(format!("{datum}\n{}", text(lang, spec.id, "frame")))
    } else {
        Cow::Borrowed(datum)
    }
}

/// The caption's height: room for the longest datum, so the fields do not move when the
/// focus does.
fn caption_height(ui: &Ui, lang: Lang, spec: &Spec, slots: &[Slot]) -> f32 {
    let (font, width, dim) = (theme::font(size::FONT_SMALL), ui.available_width(), theme::tokens(ui.ctx()).text_dim);
    let height = |s: &str| ui.painter().layout(s.to_owned(), font.clone(), dim, width).size().y;
    slots.iter().map(|s| height(&caption(lang, spec, Some(s)))).fold(height(&caption(lang, spec, None)), f32::max)
}

/// What the caption and the chip row take under a drawing at the current width, spacing
/// included.
fn below(ui: &Ui, lang: Lang, spec: &Spec, slots: &[Slot], chips: bool, columns: usize) -> f32 {
    let sp = ui.spacing().item_spacing.y;
    caption_height(ui, lang, spec, slots) + sp + 4.0 + if chips { CHIP_ROW * slots.len().div_ceil(columns) as f32 + sp } else { 0.0 }
}

/// One letter per slot at `place`'s spot (inside its bounds): the slot whose letter the
/// pointer is on and the one that was clicked.
#[allow(clippy::too_many_arguments)]
fn letters(
    ui: &mut Ui,
    state: Id,
    slots: &[Slot],
    lit: Option<usize>,
    hover_disabled: bool,
    disabled_as_label: bool,
    tab: bool,
    place: impl Fn(usize) -> Option<(Rect, Pos2)>,
) -> (Option<usize>, Option<usize>) {
    let (mut hover, mut clicked) = (None, None);
    for (i, s) in slots.iter().enumerate() {
        let Some((bounds, at)) = place(i) else { continue };
        // Many letters would all sit between the keyboard and the first field: past six they
        // are for the pointer (a focused field lights its own line, and a screen reader has the
        // rows), unless the diagram explicitly keeps them keyboard-reachable.
        let letter = s.letter.to_string();
        let response = badge_with(ui, state.with(s.letter), bounds, at, (&letter, s.name, s.enabled), lit == Some(i), false, tab);
        if disabled_as_label && !s.enabled {
            let text = format!("{letter} — {}", s.name);
            ui.ctx().accesskit_node_builder(response.id, |n| {
                n.set_role(egui::Role::Label);
                n.clear_disabled();
                n.clear_label();
                n.set_value(text);
            });
        }
        hover = hover.or(((s.enabled || hover_disabled) && response.hovered()).then_some(i));
        clicked = clicked.or((s.enabled && response.clicked()).then_some(i));
    }
    (hover, clicked)
}

/// How many 24 pt letter targets fit, with their spacing.
fn chips_per_row(ui: &Ui) -> usize {
    ((ui.available_width() / 30.0) as usize).max(1)
}

/// Letter targets under the drawing, wrapping when the form has more than one row can hold.
fn chip_row(
    ui: &mut Ui,
    state: Id,
    slots: &[Slot],
    lit: Option<usize>,
    columns: usize,
    disabled_as_label: bool,
    tab: bool,
) -> (Option<usize>, Option<usize>) {
    let height = CHIP_ROW * slots.len().div_ceil(columns) as f32;
    let row = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover()).0;
    letters(ui, state, slots, lit, false, disabled_as_label, tab, |i| {
        Some((row, row.min + vec2(14.0 + (i % columns) as f32 * 30.0, (0.5 + (i / columns) as f32) * CHIP_ROW)))
    })
}

/// Emit a non-painted AccessKit label holding `text` so a focused input keeps its own
/// `aria-describedby` even when the pointer previews another guide or the drawing is folded.
fn hidden_caption(ui: &mut Ui, at: Pos2, text: &str) -> Id {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(1.0, 1.0))));
    child.set_clip_rect(Rect::NOTHING);
    child.add(egui::Label::new(egui::RichText::new(text).color(egui::Color32::TRANSPARENT))).id
}

/// Draw the diagram; see [`super::diagram::show`].
#[inline(never)]
pub(crate) fn show(ui: &mut Ui, options: &usvg::Options<'_>, lang: Lang, spec: &Spec, slots: &[Slot]) -> Shown {
    let (id, width) = (spec.id, ui.available_width());
    if matches!(id, "slider_fit" | "slider_shell") {
        return slider::show(ui, options, lang, spec, slots);
    }
    if id.starts_with("check_") {
        return checks::show(ui, options, lang, spec, slots);
    }
    let driving = id == "solve_modes";
    let handlebar = id.starts_with("handlebar-");
    let cable = id.starts_with("cable_");
    let saddle = id == "saddle" || id.starts_with("saddle-");
    let seatpost = id.starts_with("seatpost-");
    let seating = saddle || seatpost;
    let posture = id == "posture";
    let shoes = id.starts_with("shoes-");
    let rider = posture || shoes;
    let beam = id.starts_with("beam");
    let study = studies::matches(id);
    let derailleur = matches!(id, "derailleur_front" | "derailleur_rear");
    let accessory = id.starts_with("acc_");
    let tubes_sc2 = tubes::is_tubes_diagram(id);
    let guide = id.starts_with("guide_");
    let frame = frame::family(id);
    let drive =
        guide || matches!(id, "chainrings" | "chainrings-cassette" | "cranks" | "chain" | "pedals") || derailleur || accessory || tubes_sc2;
    let tube_profile = id.starts_with("tube_profile-");
    let on_drawing = !spec.badges_below
        && (matches!(id, "stem" | "add_tube" | "wheels")
            || handlebar
            || cable
            || seating
            || beam
            || drive
            || tube_profile
            || shoes
            || (study && width >= 240.0)
            || (posture && width >= 248.0)
            || frame);
    let tab_badges = spec.badges_below
        || slots.len() <= 6
        || id.starts_with("size_run")
        || beam
        || id == "wheels"
        || tube_profile
        || rider
        || derailleur
        || study
        || frame;
    let chips = !on_drawing && (spec.badges_below || driving || spec.chips || width < CHIPS_BELOW || posture)
        || frame && !id.starts_with("special_") && (id == "frame_vents" || width < 300.0 || slots.len() > 8)
        || matches!(id, "motor" | "motor-outer" | "motor-rack" | "motor-none") && badges_overlap(ui, lang, id, width, spec, slots);
    let floor = spec.min_height.unwrap_or(if chips { MIN_NARROW } else { MIN_LETTERS });
    let columns = if id == "tube_sections" { chips_per_row(ui).min(6) } else { chips_per_row(ui) };
    let below = below(ui, lang, spec, slots, chips, columns);
    let state = if driving || beam || matches!(id, "stay_bend" | "stay_bend-seat") {
        ui.make_persistent_id(("diagram", id))
    } else {
        Id::NULL.with(("diagram", id))
    };
    let selected_id = state.with("selected");
    let selected = if driving {
        Some(ui.data(|d| d.get_temp::<usize>(selected_id)).unwrap_or_default())
    } else if beam {
        ui.data(|d| d.get_temp::<Option<usize>>(selected_id)).flatten().filter(|&i| i < slots.len())
    } else {
        None
    };
    let focused = ui.memory(|mem| {
        slots.iter().position(|s| {
            (s.enabled || seating || drive || tube_profile || frame)
                && (s.focused
                    || s.field != Id::NULL && mem.has_focus(s.field)
                    || (driving || on_drawing || tab_badges) && s.enabled && mem.has_focus(state.with(s.letter)))
        })
    });
    let mut toggled = None;
    if spec.room < below + floor {
        // Too little room for the drawing next to all the fields (a short window): a strip
        // with a toggle, so the fields are not pushed out of view, and the letters as chips
        // under it. Opened, the drawing keeps its size and the body scrolls.
        if super::diagram::toggle(ui, lang.t(if spec.open { "diagram.hide" } else { "diagram.show" }), spec.open).clicked() {
            toggled = Some(!spec.open);
        }
        if !spec.open {
            let clicked = if !(tubes_sc2 && slots.len() <= 1) {
                chip_row(ui, state, slots, selected, columns, tube_profile, tab_badges).1
            } else {
                None
            };
            if let Some(i) = clicked {
                if driving {
                    ui.data_mut(|d| d.insert_temp(selected_id, i));
                } else if beam {
                    ui.data_mut(|d| d.insert_temp(selected_id, Some(i)));
                }
            }
            let focused_caption = focused.map(|i| {
                let datum = caption(lang, spec, Some(&slots[i]));
                let id = if frame {
                    ui.label(egui::RichText::new(datum.as_ref()).size(size::FONT_SMALL).color(theme::tokens(ui.ctx()).text)).id
                } else {
                    hidden_caption(ui, ui.cursor().min, &datum)
                };
                (i, id)
            });
            return Shown { lit: None, clicked, caption: Id::NULL, focused_caption, toggled, stand_in: true };
        }
    }
    let mut height = (spec.room - below).max(floor).min(spec.height).min(width * spec.aspect);
    if let Some(column) = column_height(ui, below) {
        height = height.min(column);
    }
    // The lit state of the last frame, packed in a usize: hot and focused (index + 1, up to 254
    // slots) and moved.
    let packed = ui.data(|d| d.get_temp::<usize>(state)).unwrap_or_default();
    let unpack = |v: usize| v.checked_sub(1);
    let (stored_hot, stored_focus, moved_before) = (unpack(packed & 255), unpack(packed >> 8 & 255), packed >> 16 == 1);
    // A pointer that is only resting where it was does not outvote a focus that moved (Tab, a
    // letter); a move counts for one more frame, because the hit test lags the pointer by one.
    let moved_now = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let focus_moved = focused != stored_focus && !(moved_now || moved_before);
    let lit = stored_hot
        .filter(|&i| !focus_moved && slots.get(i).is_some_and(|s| s.enabled || seating || drive || tube_profile))
        .or(focused)
        .or(selected);
    let svg = if driving {
        let slot = &slots[lit.unwrap_or_default()];
        Cow::Owned(solve_modes::svg(lang, slot.key, slot.letter == 'A'))
    } else if id == "references" {
        Cow::Owned(reference_svg(lang, slots, spec.frame, lit))
    } else {
        let svg = if study {
            Cow::Owned(studies::svg(lang, id))
        } else if matches!(id, "fork" | "own_fork" | "own_fork_axial") {
            Cow::Owned(fork_art(lang, &slots.iter().map(|slot| slot.key).collect::<Vec<_>>()))
        } else if id == "wheels" {
            Cow::Owned(wheels_svg(lang, spec.context.unwrap_or(""), slots))
        } else if matches!(id, "tube_sections" | "import_frame" | "size_run_contacts") {
            Cow::Owned(visible_svg(text(lang, id, "svg"), slots))
        } else if id == "stem" {
            Cow::Owned(text(lang, id, "svg").replace("{spacers}", text(lang, id, "spacers")))
        } else if let Some(ends) = spec.tube_ends {
            Cow::Owned(add_tube::svg(lang, ends))
        } else if handlebar {
            Cow::Owned(lang.f(
                &format!("diagram.{id}.svg"),
                &[
                    ("bar", lang.t(if id == "handlebar-drop" { "front.drop" } else { "front.flat" })),
                    ("front", text(lang, id, "front")),
                    ("top", text(lang, id, "top")),
                    ("ahead", text(lang, id, "ahead")),
                    ("up", text(lang, id, "up")),
                    ("axis", text(lang, id, "axis")),
                    ("shoulders", text(lang, id, "shoulders")),
                    ("tops", text(lang, id, "tops")),
                    ("hoods", text(lang, id, "hoods")),
                    ("drops", text(lang, id, "drops")),
                ],
            ))
        } else if id.starts_with("cable_guide") {
            Cow::Owned(cable_guide_svg(lang, spec))
        } else if id == "cable_route" {
            Cow::Owned(cable_route_svg(lang))
        } else if saddle {
            Cow::Owned(saddle_svg(lang, id))
        } else if seatpost {
            Cow::Owned(seatpost_svg(lang, id))
        } else if derailleur {
            Cow::Owned(derailleur_svg(lang, id, spec.state, slots, lit.map(|i| slots[i].key)))
        } else if accessory {
            Cow::Owned(accessories::svg(lang, spec, slots, lit.map(|i| slots[i].key)))
        } else if frame {
            Cow::Owned(frame::svg(lang, spec, slots, lit, chips))
        } else if tubes_sc2 {
            Cow::Owned(tubes::svg(lang, spec, slots))
        } else if guide {
            Cow::Owned(fit::svg(lang, spec, slots.is_empty()))
        } else if drive {
            Cow::Owned(lang.f(&format!("diagram.{id}.svg"), &[("left", text(lang, id, "left")), ("right", text(lang, id, "right"))]))
        } else if tube_profile {
            Cow::Owned(tube_profile_svg(lang, spec))
        } else if posture {
            Cow::Owned(posture_svg(lang, spec.state))
        } else if shoes {
            Cow::Owned(shoes_svg(lang, id, spec.state))
        } else if beam {
            Cow::Owned(lang.f(
                &format!("diagram.{id}.svg"),
                &[
                    ("side", text(lang, "beam", "side")),
                    ("section", text(lang, "beam", "section")),
                    ("rear", text(lang, "beam", "rear")),
                    ("left", text(lang, "beam", "left")),
                    ("drive", text(lang, "beam", "drive")),
                    ("example", spec.context.unwrap_or("")),
                ],
            ))
        } else {
            Cow::Borrowed(text(lang, id, "svg"))
        };
        if let Some(i) = lit.filter(|_| !frame || id.starts_with("special_")) {
            Cow::Owned(lit_svg(&svg, slots[i].key, lit_width(id, on_drawing)))
        } else {
            svg
        }
    };
    let img = form_svg(ui, options, "", &svg, height, false);
    let marks_id = if id.starts_with("cable_guide") && cable_guide_state(spec).1 == "end" {
        "cable_guide-end"
    } else if seatpost {
        seatpost_base(id)
    } else if shoes && shoes_state(spec.state).1 == "heel" {
        "shoes-heel"
    } else if shoes {
        "shoes"
    } else {
        id
    };
    // The frame drawings place their letters in `frame::position`; the overviews have none.
    let marks =
        if guide { fit::marks(lang, spec) } else { Cow::Borrowed(lang.find(&text_key(lang, marks_id, "marks")).unwrap_or_default()) };
    let (hover, clicked) = if chips {
        chip_row(ui, state, slots, lit, columns, tube_profile, tab_badges)
    } else {
        letters(ui, state, slots, lit, seating || drive || tube_profile || frame, tube_profile || frame, tab_badges, |i| {
            let img = img?;
            let [x, mut y] = if frame { frame::position(lang, spec, &slots[i]) } else { mark(&marks, slots[i].key) }?;
            if id == "wheels" && spec.state == "tyre_only" {
                y *= 200.0 / 116.0;
            }
            Some((img, img.min + vec2(x * img.width(), y * img.height())))
        })
    };
    let dim = theme::tokens(ui.ctx()).text;
    let (rect, _) = ui.allocate_exact_size(vec2(width, caption_height(ui, lang, spec, slots)), Sense::hover());
    let datum = caption(lang, spec, lit.map(|i| &slots[i]));
    let caption_id = ui
        .new_child(egui::UiBuilder::new().max_rect(rect))
        .add(egui::Label::new(egui::RichText::new(datum.as_ref()).size(size::FONT_SMALL).color(dim)))
        .id;
    if derailleur || accessory || tubes_sc2 || guide || study || frame {
        if let Some(i) = lit {
            let badge_id = state.with(slots[i].letter);
            if ui.ctx().has_accesskit_node(badge_id) && ui.ctx().has_accesskit_node(caption_id) {
                ui.ctx().accesskit_node_builder(badge_id, |n| n.push_described_by(caption_id.accesskit_id()));
            }
        }
    }
    ui.add_space(4.0);
    // A hover lights its line on the next frame.
    let hovered_field = || slots.iter().position(|s| s.hovered || ui.ctx().read_response(s.field).is_some_and(|r| r.contains_pointer()));
    let hover = if driving
        || handlebar
        || id == "add_tube"
        || cable
        || seating
        || beam
        || id == "wheels"
        || id == "import_frame"
        || id.starts_with("size_run")
        || id == "rear"
        || id == "fork"
        || id == "headset"
        || id == "drive_compat"
        || drive
        || tube_profile
        || rider
        || study
        || frame
    {
        hover.or_else(hovered_field)
    } else {
        hover
    };
    let hot = hover.filter(|h| moved_now || moved_before || stored_hot == Some(*h) && !focus_moved);
    if let Some(i) = clicked.or(lit).filter(|i| driving && Some(*i) != selected) {
        ui.data_mut(|d| d.insert_temp(selected_id, i));
        if clicked.is_some() {
            ui.ctx().request_repaint();
        }
    }
    if beam {
        if let Some(i) = clicked.or(focused).filter(|i| Some(*i) != selected) {
            ui.data_mut(|d| d.insert_temp(selected_id, Some(i)));
            if clicked.is_some() {
                ui.ctx().request_repaint();
            }
        }
    }
    if let Some(img) = img {
        bikecraft_ui_kit::widgets::show_letter(ui, focused.map(|i| state.with(slots[i].letter)), img);
    }
    let now = hot.map_or(0, |h| h + 1) | focused.map_or(0, |f| f + 1) << 8 | usize::from(moved_now) << 16;
    if now != packed {
        ui.data_mut(|d| d.insert_temp(state, now));
        ui.ctx().request_repaint();
    }
    let focused_caption =
        focused.filter(|f| lit != Some(*f)).map(|i| (i, hidden_caption(ui, rect.min, &caption(lang, spec, Some(&slots[i])))));
    Shown { lit, clicked, caption: caption_id, focused_caption, toggled, stand_in: false }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImportView {
    Frame,
    Rear,
    Sections,
    Fork,
    Headset,
    FrontWheel,
    RearWheel,
}

impl ImportView {
    const ALL: [Self; 7] = [Self::Frame, Self::Rear, Self::Sections, Self::Fork, Self::Headset, Self::FrontWheel, Self::RearWheel];

    fn for_field(key: &str) -> Option<(Self, &'static str)> {
        Some(match key {
            "reach" => (Self::Frame, "reach"),
            "stack" => (Self::Frame, "stack"),
            "head_angle" => (Self::Frame, "head_angle"),
            "head_length" => (Self::Frame, "head_length"),
            "seat_angle" => (Self::Frame, "seat_angle"),
            "seat_length" => (Self::Frame, "seat_length"),
            "chainstay" => (Self::Frame, "chainstay"),
            "bb_drop" => (Self::Frame, "bb_drop"),
            "seat_bend_height" => (Self::Frame, "seat_bend_height"),
            "seat_bend_offset" => (Self::Frame, "seat_bend_offset"),
            "seat_joint_inset" => (Self::Frame, "seat_joint_inset"),
            "seat_stay_drop" => (Self::Frame, "seat_stay_drop"),
            "top_joint_inset" => (Self::Frame, "top_joint_inset"),
            "down_joint_inset" => (Self::Frame, "down_joint_inset"),
            "rear_old" => (Self::Rear, "rear_old"),
            "bb_width" => (Self::Rear, "bb_width"),
            "bb_od" => (Self::Rear, "bb_od"),
            "bb_bore" => (Self::Rear, "bb_bore"),
            "head_od" => (Self::Sections, "head_od"),
            "head_upper_od" => (Self::Sections, "head_upper_od"),
            "head_id" => (Self::Sections, "head_id"),
            "seat_od" => (Self::Sections, "seat_od"),
            "seat_wall" => (Self::Sections, "seat_wall"),
            "fork_length" => (Self::Fork, "fork_length"),
            "fork_offset" => (Self::Fork, "fork_offset"),
            "lower_headset_stack" => (Self::Headset, "lower_headset_stack"),
            "front_bsd" => (Self::FrontWheel, "tire_bsd_mm"),
            "front_tire_height" => (Self::FrontWheel, "tire_height_mm"),
            "rear_bsd" => (Self::RearWheel, "tire_bsd_mm"),
            "rear_tire_height" => (Self::RearWheel, "tire_height_mm"),
            "rear_tire_width" => (Self::RearWheel, "tire_width_mm"),
            _ => return None,
        })
    }

    fn diagram_id(self) -> &'static str {
        match self {
            Self::Frame => "import_frame",
            Self::Rear => "rear",
            Self::Sections => "tube_sections",
            Self::Fork => "fork",
            Self::Headset => "headset",
            Self::FrontWheel | Self::RearWheel => "wheels",
        }
    }

    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Frame => lang.t("frame"),
            Self::Rear => lang.t("cmd.rear"),
            Self::Sections => lang.t("cmd.sections"),
            Self::Fork => lang.t("fork"),
            Self::Headset => lang.t("cmd.headset"),
            Self::FrontWheel => lang.t("drawingLayers.part.front-wheel"),
            Self::RearWheel => lang.t("drawingLayers.part.rear-wheel"),
        }
    }

    fn spec_metrics(self) -> (f32, f32, Option<f32>, &'static str, f32) {
        match self {
            Self::FrontWheel | Self::RearWheel => (116.0 / 224.0, 116.0, Some(104.0), "tyre_only", 116.0 / 224.0),
            Self::Sections => (286.0 / 520.0, 170.0, None, "", 286.0 / 520.0),
            Self::Rear => (480.0 / 400.0, 180.0, None, "", 480.0 / 400.0),
            Self::Fork => (1.0, 176.0, None, "", 1.0),
            Self::Headset => (320.0 / 400.0, 160.0, None, "", 320.0 / 400.0),
            Self::Frame => (240.0 / 440.0, 176.0, None, "", 240.0 / 440.0),
        }
    }
}

/// True when any two 24×24 letter badges placed on the drawing of `view` would intersect
/// at the current panel width, so the caller switches cleanly to the disjoint chip row.
fn import_badges_overlap(lang: Lang, view: ImportView, width: f32, room: f32, slots: &[Slot]) -> bool {
    let (aspect, max_h, min_h, state, svg_aspect) = view.spec_metrics();
    let marks = text(lang, view.diagram_id(), "marks");
    let floor = min_h.unwrap_or(MIN_LETTERS);
    let h = if room <= 0.0 { floor } else { (room - 40.0).max(floor).min(max_h).min(width * aspect) };
    let img_w = (h / svg_aspect).min(width).max(1.0);
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(img_w, h));
    let margin = vec2(12.0, 12.0).min(bounds.size() * 0.5);
    let mut placed: Vec<Rect> = Vec::with_capacity(slots.len());
    for s in slots {
        let Some([x, mut y]) = mark(marks, s.key) else { continue };
        if view.diagram_id() == "wheels" && state == "tyre_only" {
            y *= 200.0 / 116.0;
        }
        let c = pos2(x * img_w, y * h).clamp(bounds.min + margin, bounds.max - margin);
        let r = Rect::from_center_size(c, vec2(25.0, 25.0));
        if placed.iter().any(|o| o.intersects(r)) {
            return true;
        }
        placed.push(r);
    }
    false
}

/// True when two 24 pt letter badges at the motor drawing's marks would intersect at this
/// width, so `show` uses the disjoint chip row instead. Mirrors the picture `form_svg`
/// fits from the 560 x 250 art and the clamping `badge_with_size` applies to each badge.
fn badges_overlap(ui: &Ui, lang: Lang, id: &str, width: f32, spec: &Spec, slots: &[Slot]) -> bool {
    let floor = spec.min_height.unwrap_or(MIN_LETTERS);
    let below = caption_height(ui, lang, spec, slots) + ui.spacing().item_spacing.y + 4.0;
    let height = (spec.room - below).max(floor).min(spec.height).min(width * spec.aspect);
    let (inner_w, inner_h) = ((width - 8.0).max(1.0), (height - 8.0).max(1.0));
    let (img_w, img_h) = if inner_w * 250.0 > inner_h * 560.0 {
        (inner_h * 560.0 / 250.0, inner_h)
    } else {
        (inner_w, inner_w * 250.0 / 560.0)
    };
    let marks = text(lang, id, "marks");
    let mut placed: Vec<[f32; 2]> = Vec::with_capacity(slots.len());
    for slot in slots {
        let Some([x, y]) = mark(marks, slot.key) else { continue };
        let c = [(x * img_w).clamp(12.0, (img_w - 12.0).max(12.0)), (y * img_h).clamp(12.0, (img_h - 12.0).max(12.0))];
        if placed.iter().any(|o| (o[0] - c[0]).abs() < 24.0 && (o[1] - c[1]).abs() < 24.0) {
            return true;
        }
        placed.push(c);
    }
    false
}

/// What the user changed in a CSV import review.
enum CsvChange {
    Builtin(&'static str),
    PickPreset,
    Length(String),
    Angle(String),
    Show(usize),
    Choose(usize, bool),
    All(bool),
}

/// The CSV review's mapping preset and units: stacks vertically on phones so long preset
/// names never push the modal wider than the viewport.
fn csv_controls(ui: &mut Ui, lang: Lang, t: &theme::Tokens, csv: &crate::app::CsvImport, width: f32) -> Option<CsvChange> {
    use bikecraft_host::csv_import::{uniform_unit, ANGLE_UNITS, BUILTIN, LENGTH_UNITS};
    let mut change = None;
    let base = csv.base_preset().ok();
    let preset_name = |id: &str| lang.t(&format!("import.csvPreset.{id}")).to_string();
    let shown = match &csv.preset {
        crate::app::CsvPreset::Builtin(id) => preset_name(id),
        crate::app::CsvPreset::File(name, _) => name.clone(),
    };
    let label_w = ["import.mapping", "import.csvLength", "import.csvAngle"]
        .iter()
        .map(|k| ui.painter().layout_no_wrap(lang.t(k).to_owned(), theme::font(size::FONT_BODY), t.text).size().x)
        .fold(0.0_f32, f32::max);
    let col0_w = (label_w + 4.0).min((width * 0.42).max(120.0));
    let stacked = width < 440.0 || col0_w + 12.0 + 180.0 > width;
    let combo_w = if stacked { width } else { (width - col0_w - 16.0).clamp(160.0, 320.0) };
    let draw_preset = |ui: &mut Ui, change: &mut Option<CsvChange>| {
        let combo = egui::ComboBox::from_id_salt("csv-preset")
            .selected_text(bikecraft_ui_kit::widgets::elide(ui, &shown, theme::font(size::FONT_BODY), (combo_w - 30.0).max(80.0)))
            .width(combo_w);
        bikecraft_ui_kit::widgets::drop_down(ui, combo, None, &mut |ui, _| {
            for (id, _) in BUILTIN {
                let on = matches!(csv.preset, crate::app::CsvPreset::Builtin(p) if p == *id);
                let row = ui.selectable_label(on, preset_name(id));
                crate::a11y::option(&row, on);
                if row.clicked() && !on {
                    *change = Some(CsvChange::Builtin(id));
                }
            }
            let on = matches!(csv.preset, crate::app::CsvPreset::File(..));
            let row = ui.selectable_label(on, lang.t("import.csvPresetFile"));
            crate::a11y::option(&row, on);
            if row.clicked() {
                *change = Some(CsvChange::PickPreset);
            }
        });
    };
    let draw_unit = |ui: &mut Ui, angle: bool, units: &[&'static str], change: &mut Option<CsvChange>| {
        let current = if angle { csv.angle.clone() } else { csv.length.clone() }
            .or_else(|| base.as_ref().and_then(|p| uniform_unit(p, angle)))
            .unwrap_or_default();
        let current: &'static str = units.iter().copied().find(|u| *u == current).unwrap_or("");
        let mut picked = current;
        let options: Vec<(&'static str, String)> =
            units.iter().map(|u| (*u, if *u == "deg" { "°".to_string() } else { u.to_string() })).collect();
        bikecraft_ui_kit::widgets::segmented(ui, Id::NULL.with(("csv-unit", angle)), &mut picked, &options);
        if picked != current {
            *change = Some(if angle { CsvChange::Angle(picked.into()) } else { CsvChange::Length(picked.into()) });
        }
    };
    if stacked {
        ui.add(egui::Label::new(lang.t("import.mapping")).wrap());
        draw_preset(ui, &mut change);
        ui.add_space(4.0);
        for (angle, label, units) in [(false, "import.csvLength", &LENGTH_UNITS[..]), (true, "import.csvAngle", &ANGLE_UNITS[..])] {
            ui.add(egui::Label::new(lang.t(label)).wrap());
            draw_unit(ui, angle, units, &mut change);
            ui.add_space(4.0);
        }
    } else {
        let row_label = |ui: &mut Ui, key: &str| {
            ui.allocate_ui_with_layout(vec2(col0_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(col0_w);
                ui.add(egui::Label::new(lang.t(key)).wrap());
            });
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            row_label(ui, "import.mapping");
            draw_preset(ui, &mut change);
        });
        ui.add_space(6.0);
        for (angle, label, units) in [(false, "import.csvLength", &LENGTH_UNITS[..]), (true, "import.csvAngle", &ANGLE_UNITS[..])] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                row_label(ui, label);
                draw_unit(ui, angle, units, &mut change);
            });
            ui.add_space(6.0);
        }
    }
    ui.add(egui::Label::new(egui::RichText::new(lang.t("import.mappingHelp")).size(size::FONT_SMALL).color(t.text_dim)).wrap());
    ui.add_space(6.0);
    change
}

/// The rows of a CSV table: checkboxes choose which rows open (count in Open button),
/// while clicking a row previews its dimensions & diagram with >= 4.5:1 text contrast
/// in both light and dark themes.
fn csv_rows(ui: &mut Ui, lang: Lang, t: &theme::Tokens, csv: &crate::app::CsvImport, width: f32) -> Option<CsvChange> {
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(lang.f("import.csvRows", &[("count", &csv.models.len().to_string())]))
                .font(theme::font_semibold(size::FONT_BODY)),
        );
        let all = csv.chosen.len() == csv.models.len();
        let mut on = all;
        if ui.checkbox(&mut on, lang.t("import.csvAll")).changed() {
            change = Some(CsvChange::All(on));
        }
    });
    egui::ScrollArea::vertical().id_salt("csv-import-models").max_height(132.0).show(ui, |ui| {
        ui.set_width((width - 12.0).max(1.0));
        for (i, model) in csv.models.iter().enumerate() {
            let previewing = i == csv.shown;
            ui.horizontal(|ui| {
                let mut on = csv.chosen.contains(&i);
                let check = ui.add_sized(vec2(24.0, 24.0), egui::Checkbox::without_text(&mut on));
                let row_label = model.label(lang);
                let display = if previewing { format!("{row_label} · {}", lang.t("import.previewing")) } else { row_label.clone() };
                let text = if previewing {
                    egui::RichText::new(display).font(theme::font_semibold(size::FONT_BODY)).color(t.text)
                } else {
                    egui::RichText::new(display).color(t.text)
                };
                let btn = egui::Button::selectable(previewing, text).min_size(vec2((ui.available_width() - 4.0).max(80.0), 28.0));
                let show = ui.add(btn);
                show.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, previewing, &row_label));
                ui.ctx().accesskit_node_builder(check.id, |n| n.set_label(row_label.as_str()));
                if check.labelled_by(show.id).changed() {
                    change = Some(CsvChange::Choose(i, on));
                }
                if show.clicked() {
                    change = Some(CsvChange::Show(i));
                }
            });
        }
    });
    change
}

use crate::app::{RefKey, ReferenceSolve, SourceRow};

const TILT_EPS_DEG: f64 = 0.01;

fn solve_reference(app: &crate::app::BikeCraftApp, doc: &serde_json::Value) -> Result<ReferenceSolve, String> {
    let lang = app.lang();
    let normalized = app.engine.normalize(doc).map_err(|e| app.host_error(&e))?;
    let drawing = app.engine.side(&normalized, lang.code()).map_err(|e| app.project_error(&app.engine.failure(e)))?;
    let frame_ha = crate::engine::Engine::field_value(&drawing, "head_angle", true);
    let ground_ha = crate::engine::Engine::field_value(&drawing, "head_angle", false);
    let tilt = match (frame_ha, ground_ha) {
        (Some(f), Some(g)) if f.is_finite() && g.is_finite() => f - g,
        _ => 0.0,
    };
    let ground = crate::engine::REFERENCE_FIELDS
        .iter()
        .filter_map(|&k| crate::engine::Engine::field_value(&drawing, k, false).map(|v| (k, v)))
        .collect();
    Ok(ReferenceSolve { tilt, ground })
}

fn quantity(app: &crate::app::BikeCraftApp, value: &serde_json::Value, unit: &str) -> String {
    let lang = app.lang();
    let units = app.settings.units;
    match (value.as_f64(), unit) {
        (Some(v), "deg") => format!("{}°", lang.number(v, 2)),
        (Some(v), "mm") => format!("{} {}", units.format(v, lang), units.suffix()),
        (Some(v), u) => format!("{} {u}", lang.number(v, 3)),
        (None, _) => value.as_str().unwrap_or("—").to_string(),
    }
}

fn source_row_label(app: &crate::app::BikeCraftApp, row: &SourceRow) -> String {
    let lang = app.lang();
    let name = row.field.as_deref().map_or_else(String::new, |f| crate::app::import_label(lang, f));
    match row.source_key.as_deref() {
        Some(key) if !key.is_empty() => lang.f("import.pair", &[("label", &name), ("value", key)]),
        _ => name,
    }
}

fn source_row_value_text(app: &crate::app::BikeCraftApp, row: &SourceRow) -> String {
    if let (Some(field), Some(v)) = (row.field.as_deref(), row.value.as_f64()) {
        if field == "seat_angle" {
            return format!("{}°", app.value_text(field, v));
        }
    }
    quantity(app, &row.value, &row.unit)
}

/// Returns `(display_line, formatted_value)` for a converted/BikeCraft row.
fn source_row_converted_text(app: &crate::app::BikeCraftApp, row: &SourceRow) -> Option<(String, String)> {
    let (field, val, unit) = row.converted?;
    let val_text = if field == "seat_angle" {
        format!("{}°", app.value_text(field, val))
    } else {
        quantity(app, &serde_json::json!(val), unit)
    };
    if row.field.as_deref() == Some(field) {
        if val_text == source_row_value_text(app, row) {
            return None;
        }
        // F4: note opposite sign convention only for signed angle rows with exact opposite non-zero values.
        let opposite = matches!(field, "stem_angle_deg" | "saddle_tilt_deg")
            && val != 0.0
            && row.value.as_f64().is_some_and(|raw| raw != 0.0 && (raw + val).abs() <= 1e-9);
        let line = if opposite {
            app.lang().f("diagram.import.oppositeSign", &[("value", &val_text)])
        } else {
            format!("BikeCraft {val_text}")
        };
        return Some((line, val_text));
    }
    let text = format!("{} {val_text}", crate::app::import_label(app.lang(), field));
    Some((text, val_text))
}

fn reference_key(app: &crate::app::BikeCraftApp, row: Option<usize>) -> RefKey {
    RefKey { row, units: app.settings.units, lang: app.lang() }
}

fn ensure_cached<'a>(
    cache: &'a mut crate::app::ImportRefCache,
    app: &crate::app::BikeCraftApp,
    key: RefKey,
    doc: &serde_json::Value,
) -> &'a Result<ReferenceSolve, String> {
    if cache.get(&key, doc).is_none() {
        cache.solves += 1;
        let solved = solve_reference(app, doc);
        cache.insert(key, doc.clone(), solved);
    }
    cache.get(&key, doc).expect("just inserted")
}

fn row_ground_value(
    app: &crate::app::BikeCraftApp,
    ref_solve: &ReferenceSolve,
    key: Option<&str>,
    compare_text: &str,
) -> Option<String> {
    if ref_solve.tilt.abs() < TILT_EPS_DEG {
        return None;
    }
    let key = key?;
    if !crate::engine::REFERENCE_FIELDS.contains(&key) {
        return None;
    }
    let &(_, gval) = ref_solve.ground.iter().find(|&&(k, _)| k == key)?;
    let suffix = if key.ends_with("_angle") { "°".to_string() } else { format!(" {}", app.settings.units.suffix()) };
    let ground_fmt = format!("{}{suffix}", app.value_text(key, gval));
    (ground_fmt != compare_text).then_some(ground_fmt)
}

fn row_below_text(
    app: &crate::app::BikeCraftApp,
    ref_solve: Option<&ReferenceSolve>,
    row: &SourceRow,
    file_value: &str,
) -> Option<String> {
    let lang = app.lang();
    let converted = source_row_converted_text(app, row);
    let compare_text = converted.as_ref().map_or(file_value, |(_, val_text)| val_text.as_str());
    let ground = ref_solve.and_then(|rs| row_ground_value(app, rs, row.canonical_field(), compare_text));
    match (converted, ground) {
        (Some((conv_text, _)), Some(g)) => Some(format!("{conv_text} · {} {g}", lang.t("geometry.reference.ground"))),
        (Some((conv_text, _)), None) => Some(conv_text),
        (None, Some(g)) => Some(format!("{} {g}", lang.t("geometry.reference.ground"))),
        (None, None) => None,
    }
}

/// Full import-review modal (`.bcad`, BikeGeoCalc, CSV controls, row list, and Rule Zero
/// multi-view diagrams) inside `panel_diagram` so `wasm-split` excludes it from startup WASM.
pub(super) fn import_review(app: &mut crate::app::BikeCraftApp, ui: &mut Ui) {
    app.word_import();
    let mut cache = app.import_review.as_mut().map(|r| std::mem::take(&mut r.ref_cache)).unwrap_or_default();
    let Some(review) = app.import_review.as_ref() else { return };
    let lang = app.lang();
    let ctx = ui.ctx().clone();
    let t = app.tokens;
    let bcad_preset = match &review.source {
        crate::app::ImportSource::Bcad { preset, .. } => Some(preset.clone()),
        _ => None,
    };
    let csv = match &review.source {
        crate::app::ImportSource::Csv(csv) => Some(csv.as_ref()),
        _ => None,
    };
    let mut new_preset: Option<String> = None;
    let mut csv_change: Option<CsvChange> = None;
    let mut diagram_toggled: Option<bool> = None;
    let title = if bcad_preset.is_some() {
        lang.t("import_bcad")
    } else if csv.is_some() {
        lang.t("import_csv")
    } else {
        lang.t("import")
    };
    let screen = ctx.content_rect();
    let preferred_w = if csv.is_some() { 560.0 } else { 480.0 };
    let queued_error = app.toasts.iter().rev().find(|t| t.kind == crate::app::ToastKind::Error).map(|t| t.text.clone());
    let diagram_open = app.settings.flags.get("import_diagram_open").copied().unwrap_or(screen.width() >= crate::chrome::PHONE_BAR);

    let preview_key = review.result.as_ref().ok().map(|_| reference_key(app, csv.map(|c| c.shown)));
    if let (Ok(imported), Some(key)) = (&review.result, preview_key) {
        let _ = ensure_cached(&mut cache, app, key, &imported.document);
    }

    let named_csv_err = |csv: &crate::app::CsvImport, idx: usize, err: &str| {
        if csv.models.len() > 1 {
            if let Some(model) = csv.models.get(idx) {
                return format!("{}: {err}", model.label(lang));
            }
        }
        err.to_owned()
    };
    let preview_err_for = |cache: &crate::app::ImportRefCache, csv: Option<&crate::app::CsvImport>| -> Option<String> {
        let (Ok(imported), Some(key)) = (&review.result, preview_key) else { return None };
        let Err(e) = cache.get(&key, &imported.document)? else { return None };
        Some(match csv {
            Some(c) => named_csv_err(c, c.shown, e),
            None => e.clone(),
        })
    };

    let (enabled, reason, solve_error, button_error, reason_is_error, reason_status, reason_matches_preview) = if let Some(csv) = csv {
        if let Err(e) = &review.result {
            (false, Some(e.clone()), None, None, true, None, false)
        } else if csv.chosen.is_empty() {
            let msg = lang.t("diagram.import.chooseRow").to_owned();
            let preview_err = preview_err_for(&cache, Some(csv));
            (false, Some(msg.clone()), preview_err, None, false, Some(msg), false)
        } else {
            let mut first_err: Option<usize> = None;
            let mut any_ok = false;
            for &idx in &csv.chosen {
                let is_ok = if idx == csv.shown {
                    match (&review.result, preview_key) {
                        (Ok(imported), Some(key)) => cache.get(&key, &imported.document).is_some_and(Result::is_ok),
                        _ => false,
                    }
                } else if let Some(model) = csv.models.get(idx) {
                    let key = reference_key(app, Some(idx));
                    ensure_cached(&mut cache, app, key, &model.document).is_ok()
                } else {
                    continue;
                };
                if is_ok {
                    any_ok = true;
                    break;
                }
                first_err.get_or_insert(idx);
            }
            if any_ok {
                let preview_err = preview_err_for(&cache, Some(csv));
                (true, None, preview_err, None, false, None, false)
            } else {
                let first_named = first_err.and_then(|idx| {
                    let doc = if idx == csv.shown {
                        review.result.as_ref().ok().map(|i| &i.document)
                    } else {
                        csv.models.get(idx).map(|m| &m.document)
                    }?;
                    let key = reference_key(app, Some(idx));
                    let Err(e) = cache.get(&key, doc)? else { return None };
                    Some((idx, named_csv_err(csv, idx, e)))
                });
                let matches_preview = first_named.as_ref().is_some_and(|(idx, _)| *idx == csv.shown);
                let reason = first_named.map(|(_, text)| text);
                let has_err = reason.is_some();
                let preview_err = preview_err_for(&cache, Some(csv));
                let button_err = (!matches_preview).then(|| reason.clone()).flatten();
                (false, reason, preview_err, button_err, has_err, None, matches_preview)
            }
        }
    } else {
        let preview_ref = match (&review.result, preview_key) {
            (Ok(imported), Some(key)) => cache.get(&key, &imported.document),
            _ => None,
        };
        match (&review.result, preview_ref) {
            (Err(e), _) => (false, Some(e.clone()), None, None, true, None, false),
            (Ok(_), Some(Err(e))) => (false, Some(e.clone()), Some(e.clone()), None, true, None, true),
            (Ok(_), _) => (true, None, None, None, false, None, false),
        }
    };
    let preview_ref: Option<&Result<ReferenceSolve, String>> = match (&review.result, preview_key) {
        (Ok(imported), Some(key)) => cache.get(&key, &imported.document),
        _ => None,
    };

    let csv_unit_note: Option<String> = csv.and_then(|c| {
        let preset = c.preset().ok()?;
        let len_u = bikecraft_host::csv_import::uniform_unit(&preset, false);
        let ang_u = bikecraft_host::csv_import::uniform_unit(&preset, true);
        let app_len = app.settings.units.suffix();
        let differs = len_u.as_deref() != Some(app_len) || ang_u.as_deref() != Some("deg");
        differs.then(|| {
            lang.f(
                "import.csvUnits",
                &[
                    ("length", &len_u.unwrap_or_else(|| lang.t("import.csvMixedUnits").to_string())),
                    ("angle", &ang_u.unwrap_or_else(|| lang.t("import.csvMixedUnits").to_string())),
                ],
            )
        })
    });
    let chosen = csv.map_or(1, |c| c.chosen.len());
    let label =
        if chosen > 1 { lang.f("import.csvOpenMany", &[("count", &chosen.to_string())]) } else { lang.t("import.apply").to_string() };
    let actions = [
        (label.as_str(), bikecraft_ui_kit::widgets::Kind::Primary, enabled),
        (lang.t("cancel"), bikecraft_ui_kit::widgets::Kind::Quiet, true),
    ];
    let reason_arg = reason.as_deref().map(|text| (text, reason_is_error));
    let footer_hint = (review.result.is_err() && csv.is_some()).then(|| lang.t("import.csvUnitHint"));
    let (clicked, place) = crate::chrome::show_dialog_hint(&ctx, "import-review", preferred_w, &actions, reason_arg, footer_hint, &mut |ui| {
        let modal_w = ui.available_width();
        crate::chrome::modal_title(ui, title.trim_end_matches('…'));
        ui.add(egui::Label::new(egui::RichText::new(&review.file).size(size::FONT_SMALL).color(t.text_dim)).wrap());
        ui.add_space(6.0);

        let inner_w = (modal_w - 14.0).max(1.0);
        ui.set_width(inner_w);

        if let Some(err) = &queued_error {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(egui::Stroke::new(1.5, t.error))
                .corner_radius(egui::CornerRadius::same(size::RADIUS_MD))
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let lbl = ui.add(egui::Label::new(egui::RichText::new(err).size(size::FONT_SMALL).color(t.error)).wrap());
                    ui.ctx().accesskit_node_builder(lbl.id, |n| {
                        n.set_role(egui::Role::Alert);
                        n.set_label(err.as_str());
                    });
                });
            ui.add_space(6.0);
        }

        if let Some(preset) = &bcad_preset {
            ui.horizontal_wrapped(|ui| {
                ui.label(lang.t("import.bcadPreset"));
                let shown = app.starters.iter().find(|s| &s.0 == preset).map_or(preset.as_str(), |s| s.1.as_str());
                let combo = egui::ComboBox::from_id_salt("bcad-preset").selected_text(shown);
                bikecraft_ui_kit::widgets::drop_down(ui, combo, None, &mut |ui, _| {
                    for (id, name, _) in &app.starters {
                        let row = ui.selectable_label(id == preset, name);
                        crate::a11y::option(&row, id == preset);
                        if row.clicked() && id != preset {
                            new_preset = Some(id.clone());
                        }
                    }
                });
            });
            ui.add(egui::Label::new(egui::RichText::new(lang.t("import.bcadHelp")).size(size::FONT_SMALL).color(t.text_dim)).wrap());
            ui.add_space(6.0);
        }
        if let Some(csv) = csv {
            csv_change = csv_controls(ui, lang, &t, csv, inner_w);
        }
        match &review.result {
            Err(e) => {
                if reason.as_deref() != Some(e.as_str()) {
                    ui.add(egui::Label::new(egui::RichText::new(e).color(t.error)).wrap());
                }
            }
            Ok(imported) => {
                if let Some(csv) = csv.filter(|c| c.models.len() > 1) {
                    if let Some(change) = csv_rows(ui, lang, &t, csv, inner_w) {
                        csv_change = Some(change);
                    }
                    ui.add_space(6.0);
                }
                ui.add(egui::Label::new(egui::RichText::new(&imported.name).font(theme::font_semibold(size::FONT_BODY))).wrap());
                ui.add_space(4.0);
                match preview_ref {
                    Some(Err(err)) => {
                        if !reason_matches_preview {
                            ui.add(egui::Label::new(egui::RichText::new(err).color(t.error)).wrap());
                        }
                    }
                    _ => {
                        diagram_toggled = show_import_review(
                            ui,
                            app,
                            preview_ref.and_then(|r| r.as_ref().ok()),
                            csv_unit_note.as_deref(),
                            lang,
                            &t,
                            imported,
                            inner_w,
                            modal_w,
                            diagram_open,
                        );
                    }
                }
                ui.add_space(6.0);
                for note in &imported.notes {
                    if csv_unit_note.as_deref() == Some(note.as_str()) {
                        continue;
                    }
                    ui.add(egui::Label::new(egui::RichText::new(format!("• {note}")).size(size::FONT_SMALL).color(t.text_dim)).wrap());
                }
            }
        }
    });
    if let Some(r) = app.import_review.as_mut() {
        r.solve_error = solve_error;
        r.button_error = button_error;
        r.reason_status = reason_status;
        r.ref_cache = cache;
    }
    app.probe.overlays.push(place);
    if let Some(open) = diagram_toggled {
        app.settings.flags.insert("import_diagram_open".to_owned(), open);
    }
    if let Some(preset) = new_preset {
        if let Some(review) = app.import_review.take() {
            if let crate::app::ImportSource::Bcad { text, .. } = review.source {
                app.review_bcad(review.file, text, preset);
            }
        }
    } else if let Some(change) = csv_change {
        match change {
            CsvChange::Builtin(id) => app.change_csv(|c| {
                c.preset = crate::app::CsvPreset::Builtin(id);
                c.length = None;
                c.angle = None;
            }),
            CsvChange::PickPreset => app.send(crate::io::Action::ImportCsvPreset),
            CsvChange::Length(unit) => app.change_csv(|c| c.length = Some(unit)),
            CsvChange::Angle(unit) => app.change_csv(|c| c.angle = Some(unit)),
            CsvChange::Show(i) => app.show_csv_model(i),
            CsvChange::Choose(i, on) => {
                if let Some(crate::app::ImportSource::Csv(csv)) = app.import_review.as_mut().map(|r| &mut r.source) {
                    if on {
                        csv.chosen.insert(i);
                    } else {
                        csv.chosen.remove(&i);
                    }
                }
            }
            CsvChange::All(on) => {
                if let Some(crate::app::ImportSource::Csv(csv)) = app.import_review.as_mut().map(|r| &mut r.source) {
                    csv.chosen = if on { (0..csv.models.len()).collect() } else { Default::default() };
                }
            }
        }
    } else if clicked == Some(0) {
        app.accept_import();
    } else if clicked == Some(1) {
        app.import_review = None;
    }
}

fn value_column_heading(ui: &mut Ui, lang: Lang, t: &theme::Tokens) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(lang.t("diagram.import.inFile")).font(theme::font_semibold(size::FONT_SMALL)).color(t.text_dim),
            )
            .wrap(),
        );
    });
}

/// Rule Zero lazy multi-view diagram and linked dimension list for CSV/import review.
/// Lives inside `panel_diagram` so `wasm-split` keeps it out of the startup WASM module.
#[allow(clippy::too_many_arguments)]
fn show_import_review(
    ui: &mut Ui,
    app: &crate::app::BikeCraftApp,
    ref_solve: Option<&ReferenceSolve>,
    unit_note: Option<&str>,
    lang: Lang,
    t: &theme::Tokens,
    imported: &crate::app::Imported,
    inner_w: f32,
    modal_w: f32,
    diagram_open: bool,
) -> Option<bool> {
    let options = app.engine.svg_options();
    let view_state_id = Id::NULL.with("import-review-diagram-view");
    let focus_row_id = Id::NULL.with("import-review-focus-row");
    let active_views: Vec<ImportView> = ImportView::ALL
        .into_iter()
        .filter(|v| imported.rows.iter().any(|r| r.canonical_field().and_then(ImportView::for_field).is_some_and(|(view, _)| view == *v)))
        .collect();
    let mut active_view =
        ui.data(|d| d.get_temp::<ImportView>(view_state_id)).filter(|v| active_views.contains(v)).or_else(|| active_views.first().copied());
    let mut requested_row = ui.data_mut(|d| d.remove_temp::<usize>(focus_row_id));
    let mut diagram_toggled = None;
    let label_w = (inner_w * 0.58).min(300.0);

    let (file_indices, calc_indices): (Vec<usize>, Vec<usize>) =
        (0..imported.rows.len()).partition(|&idx| !imported.rows[idx].calculated);

    let draw_tilt = |ui: &mut Ui| {
        if let Some(rs) = ref_solve.filter(|rs| rs.tilt.abs() >= TILT_EPS_DEG) {
            let deg = lang.number(rs.tilt.abs(), 2);
            let key = if rs.tilt >= 0.0 { "diagram.import.turnedUp" } else { "diagram.import.turnedDown" };
            ui.add(egui::Label::new(egui::RichText::new(lang.f(key, &[("degrees", &deg)])).size(size::FONT_SMALL).color(t.text)).wrap());
            ui.add_space(4.0);
        }
    };

    let row_id = |idx: usize| Id::NULL.with(("import-review-row", idx));
    let draw_row = |ui: &mut Ui, idx: usize, view_rows: &[(usize, char, &'static str)], requested_row: Option<usize>| {
        let row = &imported.rows[idx];
        let label = source_row_label(app, row);
        let value = source_row_value_text(app, row);
        let key = row.canonical_field();
        let below = row_below_text(app, ref_solve, row, &value);
        let fid = row_id(idx);
        let letter_for_active = view_rows.iter().find(|&&(ri, _, _)| ri == idx).map(|&(_, ch, _)| ch);
        if let Some(ch) = letter_for_active {
            let mut buf = [0u8; 4];
            let letter = ch.encode_utf8(&mut buf);
            let top = ui.cursor().top();
            bikecraft_ui_kit::widgets::dimension_value_row_below(ui, Some((fid, letter)), &label, &value, below.as_deref(), label_w);
            if requested_row == Some(idx) {
                let r = Rect::from_min_max(pos2(ui.min_rect().left(), top), pos2(ui.min_rect().right(), ui.cursor().top()));
                ui.scroll_to_rect(r, None);
                ui.memory_mut(|m| m.request_focus(fid));
            }
        } else if let Some((other_view, _)) = key.and_then(ImportView::for_field) {
            let top = ui.cursor().top();
            bikecraft_ui_kit::widgets::dimension_value_row_below(ui, Some((fid, "·")), &label, &value, below.as_deref(), label_w);
            if ui.ctx().read_response(fid).is_some_and(|r| r.clicked()) {
                ui.data_mut(|d| {
                    d.insert_temp(view_state_id, other_view);
                    d.insert_temp(focus_row_id, idx);
                });
                ui.memory_mut(|m| m.request_focus(fid));
            }
            if requested_row == Some(idx) {
                let r = Rect::from_min_max(pos2(ui.min_rect().left(), top), pos2(ui.min_rect().right(), ui.cursor().top()));
                ui.scroll_to_rect(r, None);
                ui.memory_mut(|m| m.request_focus(fid));
            }
        } else {
            bikecraft_ui_kit::widgets::value_row_below(ui, &label, &value, below.as_deref(), label_w);
        }
    };

    draw_tilt(ui);

    let Some(view) = active_view else {
        if !file_indices.is_empty() {
            value_column_heading(ui, lang, t);
            if let Some(note) = unit_note {
                ui.add(egui::Label::new(egui::RichText::new(note).size(size::FONT_SMALL).color(t.text_dim)).wrap());
                ui.add_space(4.0);
            }
        }
        for &idx in &file_indices {
            draw_row(ui, idx, &[], requested_row);
        }
        if !calc_indices.is_empty() {
            ui.add_space(8.0);
            bikecraft_ui_kit::widgets::section(ui, lang.t("diagram.import.calculated"));
            for &idx in &calc_indices {
                draw_row(ui, idx, &[], requested_row);
            }
        }
        return None;
    };

    if active_views.len() > 1 {
        let mut picked = view;
        ui.horizontal_wrapped(|ui| {
            for &v in &active_views {
                let selected = picked == v;
                let text = if selected {
                    egui::RichText::new(v.label(lang)).font(theme::font_semibold(size::FONT_SMALL)).color(t.text)
                } else {
                    egui::RichText::new(v.label(lang)).size(size::FONT_SMALL).color(t.text)
                };
                let resp = ui.add(egui::Button::selectable(selected, text).min_size(vec2(28.0, 26.0)));
                if resp.clicked() {
                    picked = v;
                }
            }
        });
        if picked != view {
            active_view = Some(picked);
            ui.data_mut(|d| d.insert_temp(view_state_id, picked));
        }
        ui.add_space(4.0);
    }
    let view = active_view.unwrap_or(view);
    let mut view_rows: Vec<(usize, char, &'static str)> = Vec::new();
    for (idx, row) in imported.rows.iter().enumerate() {
        if let Some(key) = row.canonical_field() {
            if let Some((v, diag_key)) = ImportView::for_field(key) {
                if v == view && !view_rows.iter().any(|(_, _, dk)| *dk == diag_key) {
                    let letter = (b'A' + view_rows.len() as u8) as char;
                    view_rows.push((idx, letter, diag_key));
                }
            }
        }
    }
    let slot_names: Vec<String> = view_rows.iter().map(|&(idx, _, _)| source_row_label(app, &imported.rows[idx])).collect();
    let slots: Vec<Slot> = view_rows
        .iter()
        .enumerate()
        .map(|(si, &(idx, letter, diag_key))| {
            let fid = row_id(idx);
            Slot {
                letter,
                name: slot_names.get(si).map_or("", String::as_str),
                key: diag_key,
                field: fid,
                framed: false,
                enabled: true,
                focused: ui.memory(|m| m.has_focus(fid)),
                hovered: ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer()),
            }
        })
        .collect();
    if !slots.is_empty() {
        let (aspect, height, min_height, state, _) = view.spec_metrics();
        let context = matches!(view, ImportView::FrontWheel | ImportView::RearWheel).then(|| view.label(lang));
        let room = if modal_w < 440.0 { 0.0 } else { ui.clip_rect().height().min(260.0) };
        let chips = import_badges_overlap(lang, view, ui.available_width(), room, &slots);
        let spec = Spec {
            id: view.diagram_id(),
            height,
            aspect,
            min_height,
            chips,
            badges_below: false,
            room,
            frame: false,
            context,
            tube_ends: None,
            tube_hosts: [""; 2],
            open: diagram_open,
            state,
        };
        let shown = show(ui, options, lang, &spec, &slots);
        if let Some(open) = shown.toggled {
            diagram_toggled = Some(open);
        }
        if let Some(slot_idx) = shown.clicked {
            if let Some(&(row_idx, _, _)) = view_rows.get(slot_idx) {
                requested_row = Some(row_idx);
                ui.data_mut(|d| d.insert_temp(focus_row_id, row_idx));
                ui.memory_mut(|m| m.request_focus(row_id(row_idx)));
                ui.ctx().request_repaint();
            }
        }
        ui.add_space(4.0);
    }

    if !file_indices.is_empty() {
        value_column_heading(ui, lang, t);
        if let Some(note) = unit_note {
            ui.add(egui::Label::new(egui::RichText::new(note).size(size::FONT_SMALL).color(t.text_dim)).wrap());
            ui.add_space(4.0);
        }
        let mut ordered_file: Vec<usize> = view_rows.iter().map(|&(ri, _, _)| ri).filter(|ri| file_indices.contains(ri)).collect();
        for &idx in &file_indices {
            if !ordered_file.contains(&idx) {
                ordered_file.push(idx);
            }
        }
        for idx in ordered_file {
            draw_row(ui, idx, &view_rows, requested_row);
        }
    }
    if !calc_indices.is_empty() {
        ui.add_space(8.0);
        bikecraft_ui_kit::widgets::section(ui, lang.t("diagram.import.calculated"));
        let mut ordered_calc: Vec<usize> = view_rows.iter().map(|&(ri, _, _)| ri).filter(|ri| calc_indices.contains(ri)).collect();
        for &idx in &calc_indices {
            if !ordered_calc.contains(&idx) {
                ordered_calc.push(idx);
            }
        }
        for idx in ordered_calc {
            draw_row(ui, idx, &view_rows, requested_row);
        }
    }
    diagram_toggled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::PRIMARY;
    use bikecraft_ui_kit::theme::{Accent, Tokens};

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" fill="none" stroke="#657568" stroke-width="1.3"><path data-d="a" d="M0 0H5"/><path data-d="a" d="M0 1H5"/><path data-d="b" d="M0 2H5"/></svg>"##;

    fn annotated(svg: &str) -> Vec<(String, bool)> {
        let xml = usvg::roxmltree::Document::parse(svg).unwrap();
        xml.descendants().filter_map(|n| Some((n.attribute("data-d")?.to_owned(), n.has_attribute("data-drawing-annotations")))).collect()
    }

    #[test]
    fn references_show_the_chosen_basis_at_rest_and_tag_the_lit_pair_in_value_order() {
        let slots: Vec<_> = ('A'..='I')
            .zip(crate::engine::REFERENCE_FIELDS)
            .map(|(letter, key)| Slot {
                letter,
                key,
                name: key,
                field: Id::NULL,
                framed: true,
                enabled: true,
                focused: false,
                hovered: false,
            })
            .collect();
        for frame in [true, false] {
            let basis = if frame { "frame" } else { "ground" };
            let rest = reference_svg(Lang::It, &slots, frame, None);
            assert_eq!(rest.matches(&format!(r#"data-ref="{basis} "#)).count(), slots.len());
            assert!(!rest.contains("data-tag"));
            for (i, slot) in slots.iter().enumerate() {
                let svg = reference_svg(Lang::It, &slots, frame, Some(i));
                let pair = [format!("frame {}", slot.key), format!("ground {}", slot.key)];
                let xml = usvg::roxmltree::Document::parse(&svg).unwrap();
                let tags: Vec<_> = xml.descendants().filter(|n| n.has_attribute("data-tag")).collect();
                assert_eq!(
                    tags.iter().filter_map(|n| n.attribute("data-ref")).collect::<Vec<_>>(),
                    pair.iter().map(String::as_str).collect::<Vec<_>>()
                );
                assert_eq!(tags.iter().filter_map(|n| n.first_element_child()?.text()).collect::<Vec<_>>(), ["1 Telaio", "2 Suolo"]);
            }
        }
    }

    #[test]
    fn only_the_lit_field_is_annotated() {
        assert!(annotated(SVG).iter().all(|(_, on)| !on));
        for lit in ["a", "b", "none"] {
            let lines = annotated(&lit_svg(SVG, lit, 2.0));
            assert_eq!(lines.len(), 3, "no line is added or lost");
            assert!(lines.iter().all(|(key, on)| *on == (key == lit)), "lit {lit}: {lines:?}");
        }
    }

    #[test]
    fn the_lit_line_takes_the_accent_in_both_themes() {
        for dark in [false, true] {
            let t = Tokens::new(dark, Accent::Blue);
            let themed = crate::preview::themed_svg(&lit_svg(SVG, "b", 2.0), &t, false, false).unwrap();
            let xml = usvg::roxmltree::Document::parse(&themed).unwrap();
            for n in xml.descendants().filter(|n| n.has_attribute("data-d")) {
                let want = if n.attribute("data-d") == Some("b") { crate::preview::dark_annotation_ink(&t) } else { t.drawing.dimension };
                let stroke = n.attribute("stroke").unwrap_or_else(|| xml.root_element().attribute("stroke").unwrap());
                assert_eq!(stroke, theme::hex(want), "dark {dark}: {:?}", n.attribute("data-d"));
            }
        }
    }

    #[test]
    fn marks_are_read_by_field_key() {
        assert_eq!(mark("a .5 .1;b 0.94 0.5", "b"), Some([0.94, 0.5]));
        assert_eq!(mark("a .5 .1;b 0.94 0.5", "a"), Some([0.5, 0.1]));
        assert_eq!(mark("a .5 .1", "c"), None);
        assert_eq!(mark("a .5", "a"), None);
    }

    #[test]
    fn tube_dimensions_have_space_and_six_captions() {
        for (id, keys) in [
            ("tube_sections", &["seat_od", "seat_wall", "head_od", "head_id", "head_upper_od", "bb_od", "bb_bore"][..]),
            ("seatstay_section", &["diameter_mm", "wall_mm", "seat_stay_drop"]),
            ("chainstay_section", &["diameter_mm", "wall_mm", "rear_old"]),
            ("stay_bend", &["offset_y_mm", "radius_mm", "offset_z_mm", "fraction"]),
        ] {
            let svg = text(Lang::It, id, "svg");
            let lines = annotated(svg);
            let marks = text(Lang::It, id, "marks");
            let places: Vec<_> = keys.iter().map(|key| mark(marks, key).unwrap()).collect();
            for key in keys {
                assert!(lines.iter().any(|(line, _)| line == key), "{id}: {key} has no line");
                for lang in Lang::ALL {
                    assert!(lang.has(&format!("diagram.{id}.{key}")), "{id}: {key} missing in {}", lang.code());
                }
            }
            for width in [232.0, 250.0, 260.0] {
                let height = width * 286.0 / 520.0;
                let centres: Vec<_> = places
                    .iter()
                    .map(|&[x, y]| pos2((x * width).clamp(12.0, width - 12.0), (y * height).clamp(12.0, height - 12.0)))
                    .collect();
                for (i, a) in centres.iter().enumerate() {
                    for b in &centres[i + 1..] {
                        assert!((a.x - b.x).abs() >= 24.0 || (a.y - b.y).abs() >= 24.0, "{id}: {a:?} and {b:?} at {width}");
                    }
                }
            }
        }
        let svg = visible_svg(text(Lang::It, "tube_sections", "svg"), &[]);
        let lines = annotated(&svg);
        assert!(lines.iter().any(|(key, _)| key == "bb_od"));
        assert!(lines.iter().all(|(key, _)| !matches!(key.as_str(), "head_upper_od" | "bb_bore")));
    }

    /// The Primary diagram: every field has its own tagged lines, a letter place that does
    /// not touch the others, and a datum in every language.
    #[test]
    fn every_primary_field_has_its_lines_letter_and_datum() {
        let svg = text(Lang::It, "primary", "svg");
        let drawn: Vec<String> = annotated(svg).into_iter().map(|(k, _)| k).collect();
        let marks = text(Lang::It, "primary", "marks");
        let places: Vec<[f32; 2]> =
            PRIMARY.iter().map(|f| mark(marks, f.key).unwrap_or_else(|| panic!("{}: no letter place", f.key))).collect();
        for f in PRIMARY {
            assert_eq!(drawn.iter().filter(|k| *k == f.key).count(), 2, "{}: its line and its datum line", f.key);
            for l in Lang::ALL {
                assert!(l.has(&format!("diagram.primary.{}", f.key)), "{}: datum in {}", f.key, l.code());
            }
        }
        assert!(drawn.iter().all(|k| PRIMARY.iter().any(|f| f.key == k)), "no line without a field");
        assert!(places.iter().flatten().all(|v| (0.0..=1.0).contains(v)), "letters inside the picture");
        // Down to a 240 pt panel body the picture is 232 pt wide, and 126 high.
        for (i, a) in places.iter().enumerate() {
            for b in &places[i + 1..] {
                let (dx, dy) = ((a[0] - b[0]).abs() * 232.0, (a[1] - b[1]).abs() * 126.0);
                assert!(dx >= 24.0 || dy >= 24.0, "{a:?} and {b:?}: 24 pt letters overlap");
            }
        }
    }
    #[test]
    fn rear_datums_have_separate_letter_targets_in_both_rows() {
        let svg = text(Lang::It, "rear", "svg");
        let drawn = annotated(svg);
        let marks = text(Lang::It, "rear", "marks");
        let mut places = Vec::new();
        for entry in marks.split(';') {
            let (key, _) = entry.split_once(' ').unwrap();
            assert!(drawn.iter().any(|(k, _)| k == key), "{key} has a dimension line");
            assert!(Lang::ALL.iter().all(|l| l.has(&format!("diagram.rear.{key}"))), "{key} has a datum in all languages");
            places.push(mark(marks, key).unwrap());
        }
        assert_eq!(places.len(), 12);
        // The tall drawing fits in a panel with 250 pt available, and at its 216 pt minimum
        // height (208 pt after padding) when a short desktop window shrinks it.
        for img in [vec2(223.0, 268.0), vec2(173.0, 208.0)] {
            let bounds = Rect::from_min_size(Pos2::ZERO, img).shrink(12.0);
            let targets: Vec<_> = places
                .iter()
                .map(|p| {
                    let centre = pos2(p[0] * img.x, p[1] * img.y).clamp(bounds.min, bounds.max);
                    Rect::from_center_size(centre, vec2(24.0, 24.0))
                })
                .collect();
            for (i, first) in targets.iter().enumerate() {
                for second in &targets[i + 1..] {
                    assert!(!first.intersects(*second), "{first:?} overlaps {second:?}");
                }
            }
        }
    }
    #[test]
    fn front_end_diagram_variants_have_localized_datums_and_separate_targets() {
        let suspension = [
            "fork_length",
            "fork_offset",
            "steerer_diameter_mm",
            "fork_hub_old_mm",
            "fork_axle_diameter_mm",
            "fork_blade_diameter_mm",
            "travel_mm",
            "compression_mm",
            "actual_length",
        ];
        let own = [
            "fork_length",
            "axial_span",
            "fork_offset",
            "steerer_diameter_mm",
            "fork_hub_old_mm",
            "fork_axle_diameter_mm",
            "crown_race_seat",
            "uncut_steerer",
        ];
        let headset = [
            "lower_headset_stack",
            "upper_headset_stack_mm",
            "spacer_stack_mm",
            "headset_upper",
            "headset_lower",
        ];
        for (id, keys, size) in [
            ("fork", suspension.as_slice(), vec2(173., 182.)),
            ("fork", own.as_slice(), vec2(173., 182.)),
            ("headset", headset.as_slice(), vec2(170., 136.)),
        ] {
            let svg = if id == "fork" { fork_art(Lang::It, keys) } else { text(Lang::It, id, "svg").to_string() };
            let guides = annotated(&svg);
            assert!(guides.iter().all(|(key, _)| keys.contains(&key.as_str())));
            let marks = text(Lang::It, id, "marks");
            let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
            let mut placed = Vec::new();
            for key in keys {
                assert!(guides.iter().any(|(guide, _)| guide == key), "{key} is drawn");
                assert!(Lang::ALL.iter().all(|l| l.has(&format!("diagram.{id}.{key}"))), "{key} is localized");
                let [x, y] = mark(marks, key).unwrap();
                let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                let target = Rect::from_center_size(centre, vec2(24., 24.));
                for (other_key, other) in &placed {
                    assert!(!target.intersects(*other), "{key} overlaps {other_key}");
                }
                placed.push((key, target));
            }
        }
    }
    #[test]
    fn handlebar_schematics_have_six_captions_and_separate_targets() {
        for (id, count) in [("handlebar-flat", 7), ("handlebar-flat-upsweep", 8), ("handlebar-drop", 10)] {
            let guides = annotated(text(Lang::It, id, "svg"));
            let marks = text(Lang::It, id, "marks");
            let keys: Vec<_> = marks.split(';').map(|entry| entry.split_once(' ').unwrap().0).collect();
            assert_eq!(keys.len(), count);
            assert!(guides.iter().all(|(key, _)| keys.contains(&key.as_str())));
            for width in [192., 216., 236., 268.] {
                let size = vec2(width, width * 274. / 340.);
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                let mut placed = Vec::new();
                for &key in &keys {
                    assert!(guides.iter().any(|(guide, _)| guide == key), "{key} is drawn");
                    assert!(Lang::ALL.iter().all(|&lang| !text(lang, id, key).starts_with("diagram.")), "{key} is localized");
                    let [x, y] = mark(marks, key).unwrap();
                    let at = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(at, vec2(24., 24.));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{key} overlaps {other_key} at {width}");
                    }
                    placed.push((key, target));
                }
            }
        }
    }

    #[test]
    fn stem_diagram_has_localized_datums_labels_and_separate_targets() {
        let keys =
            ["stem_length_mm", "stem_angle_deg", "stem_clamp_height_mm", "stem_steerer_clamp_diameter_mm", "stem_bar_clamp_diameter_mm"];
        for l in Lang::ALL {
            assert!(l.has("diagram.stem.spacers"), "spacers label in {}", l.code());
            let svg = text(l, "stem", "svg").replace("{spacers}", text(l, "stem", "spacers"));
            assert!(svg.contains("0°") && svg.contains(text(l, "stem", "spacers")) && !svg.contains("{spacers}"));
        }
        let svg = text(Lang::It, "stem", "svg").replace("{spacers}", text(Lang::It, "stem", "spacers"));
        let guides = annotated(&svg);
        assert!(guides.iter().all(|(key, _)| keys.contains(&key.as_str())));
        let marks = text(Lang::It, "stem", "marks");
        for size in [vec2(160., 104.), vec2(209., 136.), vec2(220., 143.), vec2(250., 162.5)] {
            let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
            let mut placed = Vec::new();
            for key in keys {
                assert!(guides.iter().any(|(guide, _)| guide == key), "{key} is drawn");
                assert!(Lang::ALL.iter().all(|l| l.has(&format!("diagram.stem.{key}"))), "{key} is localized");
                let [x, y] = mark(marks, key).unwrap();
                let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                let target = Rect::from_center_size(centre, vec2(24., 24.));
                for (other_key, other) in &placed {
                    assert!(!target.intersects(*other), "{key} overlaps {other_key} at {size:?}");
                }
                placed.push((key, target));
            }
        }
    }

    #[test]
    fn bundled_diagram_annotations_have_no_explicit_stroke() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/i18n");
        let mut checked = 0;
        for entry in std::fs::read_dir(assets).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let data: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            for (key, translations) in data.as_object().unwrap() {
                if !key.starts_with("diagram.") || !key.ends_with(".svg") {
                    continue;
                }
                for svg in translations.as_object().unwrap().values().filter_map(|v| v.as_str()) {
                    for tag in svg.split('<').filter_map(|part| part.split_once('>').map(|(tag, _)| tag)) {
                        if tag.contains("data-d=\"") {
                            checked += 1;
                            assert!(!tag.contains(" stroke=\"") && !tag.contains(" stroke-width=\""), "{}: {key}: {tag}", path.display());
                        }
                    }
                }
            }
        }
        assert!(checked > 0, "no bundled diagram annotations found");
    }

    #[test]
    fn cable_diagrams_have_six_languages_valid_svgs_and_separate_targets() {
        let guide_keys = [
            "g.tube",
            "g.reference",
            "g.distance_mm",
            "g.clock_deg",
            "g.length_mm",
            "g.width_mm",
            "g.opening_mm",
            "g.channels",
            "g.stand_off_mm",
        ];
        let placed_keys = ["g.tube", "g.length_mm", "g.width_mm", "g.opening_mm", "g.channels", "g.stand_off_mm"];
        let route_keys = ["r.diameter_mm", "r.bend_radius_mm", "route_x", "route_y", "route_z", "route_channel"];
        fn make_spec<'a>(id: &'a str, state: &'a str) -> Spec<'a> {
            Spec {
                id,
                height: 240.0,
                aspect: 274.0 / 340.0,
                min_height: None,
                chips: false,
                badges_below: false,
                room: 400.0,
                frame: false,
                context: None,
                tube_ends: None,
                tube_hosts: [""; 2],
                open: true,
                state,
            }
        }
        for l in Lang::ALL {
            for (tube, mode, keys) in [
                ("down_tube", "start", guide_keys.as_slice()),
                ("top_tube", "end", guide_keys.as_slice()),
                ("chain_drive", "placed", placed_keys.as_slice()),
            ] {
                let id = if mode == "placed" { "cable_guide-placed" } else { "cable_guide" };
                let state = format!("{tube}:{mode}");
                let spec = make_spec(id, &state);
                let svg = cable_guide_svg(l, &spec);
                assert!(!svg.contains('{'), "{id} {tube}:{mode} in {} has unfilled placeholder", l.code());
                // R14-01: a centred caption stays inside the drawing. A letter at 12.5 is under 6.4 wide.
                for run in svg.split(r#"text-anchor="middle">"#).skip(1) {
                    let words = run.split('<').next().unwrap_or_default();
                    let at = svg.split(run).next().unwrap_or_default().rsplit(r#"<text x=""#).next().unwrap_or_default();
                    let x: f32 = at.split('"').next().and_then(|x| x.parse().ok()).unwrap_or(170.0);
                    let half = words.chars().count() as f32 * 6.4 / 2.0;
                    assert!(x - half >= 0.0 && x + half <= 340.0, "{}: {words} is cut", l.code());
                }
                let guides = annotated(&svg);
                if mode != "placed" {
                    let highlighted = lit_svg(&svg, "g.reference", 2.0);
                    for dark in [false, true] {
                        let tokens = Tokens::new(dark, Accent::Blue);
                        let themed = crate::preview::themed_svg(&highlighted, &tokens, false, false).unwrap();
                        usvg::roxmltree::Document::parse(&themed).unwrap();
                    }
                }
                for &key in keys {
                    assert!(guides.iter().any(|(g, _)| g == key), "{id} {mode}: {key} drawn");
                    let slot =
                        Slot { letter: 'A', key, name: key, field: Id::NULL, framed: false, enabled: true, focused: false, hovered: false };
                    let cap = caption(l, &spec, Some(&slot));
                    assert!(!cap.starts_with("diagram.") && !cap.contains('{'), "{key} caption in {}: {cap}", l.code());
                }
                if mode == "placed" {
                    assert!(!svg.contains("+90°"), "placed guide omits legacy 0°=drive dial");
                }
            }
            let rsvg = cable_route_svg(l);
            assert!(!rsvg.contains('{'), "cable_route in {} has unfilled placeholder", l.code());
            if l == Lang::Pt {
                assert!(rsvg.contains("MP (0,0,0)") && rsvg.contains(">MP<"), "PT cable_route must use MP: {rsvg}");
                assert!(!rsvg.contains(">MC<") && !rsvg.contains("MC ("), "PT cable_route must not contain MC: {rsvg}");
            } else if l == Lang::It {
                assert!(rsvg.contains("MC (0,0,0)") && rsvg.contains(">MC<"), "IT cable_route must keep MC: {rsvg}");
            }
            let rguides = annotated(&rsvg);
            let rspec = make_spec("cable_route", "");
            assert!(!caption(l, &rspec, None).starts_with("diagram."));
            for &key in &route_keys {
                assert!(rguides.iter().any(|(g, _)| g == key), "cable_route: {key} drawn");
                assert!(l.has(&format!("diagram.cable_route.{key}")), "cable_route.{key} in {}", l.code());
            }
        }
        for (marks_id, keys) in
            [("cable_guide", guide_keys.as_slice()), ("cable_guide-end", guide_keys.as_slice()), ("cable_route", route_keys.as_slice())]
        {
            let marks = text(Lang::It, marks_id, "marks");
            for width in [224.0, 256.0, 294.0, 342.0] {
                let size = vec2(width, width * 274.0 / 340.0);
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.0);
                let mut placed = Vec::new();
                for &key in keys {
                    let [x, y] = mark(marks, key).unwrap_or_else(|| panic!("{marks_id}: no mark for {key}"));
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(centre, vec2(24.0, 24.0));
                    if marks_id.starts_with("cable_guide") {
                        let arrow = match key {
                            "g.width_mm" => Some(Rect::from_min_max(pos2(219.0, 242.0), pos2(241.0, 248.0))),
                            "g.opening_mm" => Some(Rect::from_min_max(pos2(219.0, 183.0), pos2(241.0, 189.0))),
                            _ => None,
                        };
                        if let Some(arrow) = arrow {
                            let scaled = Rect::from_min_max(arrow.min * (width / 340.0), arrow.max * (width / 340.0));
                            assert!(!target.intersects(scaled), "{marks_id}: {key} covers its arrow at width {width}");
                        }
                    }
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{marks_id}: {key} overlaps {other_key} at width {width}");
                    }
                    placed.push((key, target));
                }
            }
        }
    }

    #[test]
    fn wheel_diagram_guides_captions_and_targets_match() {
        let keys = [
            "tire_bsd_mm",
            "rim_bsd_mm",
            "tire_height_mm",
            "tire_width_mm",
            "rim_internal_width_mm",
            "rim_width_mm",
            "rim_depth_mm",
            "hub_old_mm",
            "hub_diameter_mm",
            "axle_diameter_mm",
        ];
        let art = annotated(text(Lang::It, "wheels", "svg"));
        let marks = text(Lang::It, "wheels", "marks");
        for key in keys {
            assert!(art.iter().any(|(guide, _)| guide == key), "{key} guide");
            assert!(mark(marks, key).is_some(), "{key} mark");
        }
        let tyre = &["tire_bsd_mm", "tire_height_mm", "tire_width_mm"][..];
        for (letters, fields, mounted) in
            [("AC", &tyre[..2], false), ("ACD", tyre, false), ("ABC", tyre, false), ("ABCDEFGHIJ", &keys[..], true)]
        {
            let slots: Vec<_> = letters
                .chars()
                .zip(fields.iter().copied())
                .map(|(letter, key)| Slot {
                    letter,
                    key,
                    name: key,
                    field: Id::NULL,
                    framed: false,
                    enabled: true,
                    focused: false,
                    hovered: false,
                })
                .collect();
            let svg = wheels_svg(Lang::It, "Anteriore", &slots);
            let guides = annotated(&svg);
            assert_eq!(guides.len(), letters.len());
            assert_eq!(svg.contains("data-mounted"), mounted);
            if letters == "ABC" {
                assert!(guides.iter().any(|(key, _)| key == "tire_width_mm"), "frame-only front C draws nominal width");
            }
            assert!(!svg.contains('{'));
        }
        let captions = ["idle", "tyre_only", "diameter", "section", "hub", "bounds", "mismatch", "channel", "radial", "reference"];
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            for key in keys.into_iter().chain(captions) {
                assert!(lang.has(&format!("diagram.wheels.{key}")), "{}: {key}", lang.code());
            }
        }
        for width in [224.0_f32, 256.0, 294.0, 342.0] {
            for height in [168.0_f32, 174.0] {
                let scale = (width / 224.0).min(height / 200.0);
                let size = vec2(224.0, 200.0) * scale;
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.0);
                let mut targets = Vec::new();
                for key in keys {
                    let [x, y] = mark(marks, key).unwrap();
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(centre, vec2(24.0, 24.0));
                    assert!(targets.iter().all(|other| !target.intersects(*other)), "{key} overlaps at {width}×{height}");
                    targets.push(target);
                }
            }
        }
    }

    #[test]
    fn seating_schematics_have_six_captions_and_separate_targets() {
        let base_saddle = [
            "saddle_fore_aft_mm",
            "saddle_tilt_deg",
            "saddle_length_mm",
            "saddle_width_mm",
            "saddle_thickness_mm",
            "rail_to_top_mm",
            "saddle_reference_offset_x_mm",
            "saddle_reference_offset_z_mm",
            "position_control",
        ];
        let saddle_height = [
            "saddle_fore_aft_mm",
            "saddle_tilt_deg",
            "saddle_length_mm",
            "saddle_width_mm",
            "saddle_thickness_mm",
            "rail_to_top_mm",
            "saddle_reference_offset_x_mm",
            "saddle_reference_offset_z_mm",
            "position_control",
            "height_mm",
        ];
        let saddle_xy = [
            "saddle_fore_aft_mm",
            "saddle_tilt_deg",
            "saddle_length_mm",
            "saddle_width_mm",
            "saddle_thickness_mm",
            "rail_to_top_mm",
            "saddle_reference_offset_x_mm",
            "saddle_reference_offset_z_mm",
            "position_control",
            "x_mm",
            "z_mm",
        ];
        for (id, keys) in [
            ("saddle", base_saddle.as_slice()),
            ("saddle-detached", base_saddle.as_slice()),
            ("saddle-height", saddle_height.as_slice()),
            ("saddle-xy", saddle_xy.as_slice()),
            ("saddle-clamp", saddle_xy.as_slice()),
        ] {
            for lang in Lang::ALL {
                let svg = saddle_svg(lang, id);
                assert!(!svg.contains('{'), "{id} has unresolved placeholder in {}", lang.code());
                let guides = annotated(&svg);
                for &key in keys {
                    assert!(usvg::roxmltree::Document::parse(&lit_svg(&svg, key, 3.2)).is_ok(), "{id}: invalid highlighted {key}");
                    assert!(guides.iter().any(|(guide, _)| guide == key), "{id}: {key} missing in SVG");
                    assert!(!text(lang, id, key).starts_with("diagram.") && text(lang, id, key) != "?", "{id}.{key} in {}", lang.code());
                }
            }
            let marks = text(Lang::It, id, "marks");
            for width in [192., 216., 236., 268.] {
                let size = vec2(width, width * 274. / 340.);
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                let mut placed = Vec::new();
                for &key in keys {
                    let [x, y] = mark(marks, key).unwrap();
                    let at = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(at, vec2(24., 24.));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{id}: {key} overlaps {other_key} at {width}");
                    }
                    placed.push((key, target));
                }
            }
        }

        let rigid_keys = [
            "post_kind",
            "exposed_length_mm",
            "post_setback_mm",
            "post_diameter_mm",
            "insertion_mm",
            "minimum_insertion_mm",
            "free_insertion_depth_mm",
        ];
        let dropper_keys = [
            "post_kind",
            "exposed_length_mm",
            "post_setback_mm",
            "post_diameter_mm",
            "insertion_mm",
            "minimum_insertion_mm",
            "free_insertion_depth_mm",
            "dropper_travel_mm",
            "dropper_compression_mm",
        ];
        for (id, keys) in [
            ("seatpost-rigid", rigid_keys.as_slice()),
            ("seatpost-rigid-calc", rigid_keys.as_slice()),
            ("seatpost-rigid-detached", rigid_keys.as_slice()),
            ("seatpost-dropper", dropper_keys.as_slice()),
            ("seatpost-dropper-calc", dropper_keys.as_slice()),
            ("seatpost-dropper-detached", dropper_keys.as_slice()),
        ] {
            for lang in Lang::ALL {
                let svg = seatpost_svg(lang, id);
                assert!(!svg.contains('{'), "{id} has unresolved placeholder in {}", lang.code());
                assert_eq!(svg.contains(text(lang, "seatpost", "calculated")), id.ends_with("-calc"), "{id} calc label");
                assert_eq!(svg.contains(text(lang, "seatpost", "origin")), id.ends_with("-detached"), "{id} origin label");
                if id.starts_with("seatpost-dropper") {
                    assert!(svg.contains(text(lang, "seatpost", "extended")), "{id} extended label");
                    assert!(svg.contains(text(lang, "seatpost", "compressed")), "{id} compressed label");
                }
                let guides = annotated(&svg);
                for &key in keys {
                    assert!(usvg::roxmltree::Document::parse(&lit_svg(&svg, key, 3.2)).is_ok(), "{id}: invalid highlighted {key}");
                    assert!(guides.iter().any(|(guide, _)| guide == key), "{id}: {key} missing in SVG");
                    assert!(!text(lang, id, key).starts_with("diagram.") && text(lang, id, key) != "?", "{id}.{key} in {}", lang.code());
                }
            }
            let marks = text(Lang::It, seatpost_base(id), "marks");
            for width in [192., 216., 236., 268.] {
                let size = vec2(width, width * 274. / 340.);
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                let mut placed = Vec::new();
                for &key in keys {
                    let [x, y] = mark(marks, key).unwrap();
                    let at = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(at, vec2(24., 24.));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{id}: {key} overlaps {other_key} at {width}");
                    }
                    placed.push((key, target));
                }
            }
        }
        for key in [
            "diagram.saddle.pending_mode",
            "diagram.seatpost.pending",
            "diagram.seatpost.exposed_calc",
            "diagram.seatpost.exposed_detached",
            "diagram.seatpost.detached_note",
            "diagram.seating.err_min_insertion",
            "diagram.seating.err_dropper_compression",
            "diagram.seating.err_dropper_collar",
            "diagram.seating.err_no_solution",
        ] {
            assert!(Lang::ALL.iter().all(|lang| lang.has(key)), "{key} missing in a language");
        }
    }

    #[test]
    fn drivetrain_diagrams_have_localized_guides_and_separate_targets() {
        for (id, count) in [("chainrings", 9), ("chainrings-cassette", 4), ("cranks", 7), ("chain", 4), ("pedals", 3)] {
            let marks = text(Lang::It, id, "marks");
            let keys: Vec<_> = marks.split(';').map(|mark| mark.split_whitespace().next().unwrap()).collect();
            assert_eq!(keys.len(), count, "{id}");
            for lang in Lang::ALL {
                let svg = lang.f(&format!("diagram.{id}.svg"), &[("left", text(lang, id, "left")), ("right", text(lang, id, "right"))]);
                assert!(!svg.contains('{'), "{id}: unresolved view label");
                usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
                let guides = annotated(&svg);
                assert_eq!(guides.len(), count, "{id}");
                for &key in &keys {
                    assert!(guides.iter().any(|(guide, _)| guide == key), "{id}: missing {key}");
                    assert!(!text(lang, id, key).starts_with("diagram."), "{id}: missing {key} in {}", lang.code());
                }
                for tag in svg.split('<').filter(|e| e.contains("data-d=")) {
                    assert!(!tag.split('>').next().unwrap().contains(" stroke="), "{id}: inline guide stroke");
                }
            }
            for width in [192., 216., 236., 268.] {
                let size = vec2(width - 8., (width - 8.) * 250. / 480.);
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                let mut placed = Vec::new();
                for &key in &keys {
                    let [x, y] = mark(marks, key).unwrap();
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(centre, vec2(24., 24.));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{id}: {key} overlaps {other_key} at {width} pt");
                    }
                    placed.push((key, target));
                }
            }
        }
    }

    #[test]
    fn beam_diagrams_have_six_captions_clean_guides_and_separate_targets() {
        let plain = ["beam_head", "beam_bb", "beam_tube_od", "beam_tube_wall", "beam_seat", "beam_rear_datum"];
        let rear = [
            "beam_head",
            "beam_bb",
            "beam_tube_od",
            "beam_tube_wall",
            "beam_seat",
            "beam_rear_datum",
            "beam_plates_left",
            "beam_plates_drive",
            "beam_axle_od",
            "beam_axle_len",
            "beam_connections_left",
            "beam_connections_drive",
        ];
        for (id, keys) in [("beam", plain.as_slice()), ("beam-rear", rear.as_slice())] {
            for lang in Lang::ALL {
                let svg = lang.f(
                    &format!("diagram.{id}.svg"),
                    &[
                        ("side", text(lang, "beam", "side")),
                        ("section", text(lang, "beam", "section")),
                        ("rear", text(lang, "beam", "rear")),
                        ("left", text(lang, "beam", "left")),
                        ("drive", text(lang, "beam", "drive")),
                        ("example", if id == "beam" { lang.t("study.beamExampleTag") } else { "" }),
                    ],
                );
                assert!(!svg.contains('{'), "{id} {} left an unexpanded placeholder", lang.code());
                let guides = annotated(&svg);
                assert!(guides.iter().all(|(key, _)| keys.contains(&key.as_str())), "{id}: unexpected guide");
                for tag in svg.split('<').filter(|e| e.contains("data-d=")) {
                    let tag = tag.split('>').next().unwrap();
                    assert!(!tag.contains(" stroke=") && !tag.contains(" stroke-width="), "{id}: inline stroke on {tag}");
                }
                for key in keys {
                    assert!(guides.iter().any(|(guide, _)| guide == key), "{id}: {key} missing guide");
                    assert!(!text(lang, id, key).starts_with("diagram."), "{id}: {key} missing in {}", lang.code());
                }
            }
            let marks = text(Lang::It, id, "marks");
            assert_eq!(marks.split(';').count(), keys.len(), "{id}: marks count");
            for size in [vec2(256., 115.), vec2(286., 129.), vec2(470., 210.)] {
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                let mut placed = Vec::new();
                for key in keys.iter().filter(|key| !key.ends_with("_drive")) {
                    let [x, y] = mark(marks, key).unwrap();
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(centre, vec2(24., 24.));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{id}: {key} overlaps {other_key} at {size:?}");
                    }
                    placed.push((key, target));
                }
                // Include the selected badge's outer ring and both dimension arrow endpoints.
                for (key, endpoints) in [
                    ("beam_tube_od", [(360., 78.), (420., 78.)]),
                    ("beam_tube_wall", [(410., 164.), (420., 164.)]),
                    ("beam_axle_od", [(28., 146.), (28., 162.)]),
                ] {
                    let Some([x, y]) = mark(marks, key) else { continue };
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let ring = Rect::from_center_size(centre, vec2(28., 28.));
                    for (x, y) in endpoints {
                        assert!(!ring.contains(pos2(x / 560. * size.x, y / 250. * size.y)), "{id}: {key} covers an arrow at {size:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn tube_profile_diagram_has_six_captions_clean_guides_and_separate_targets() {
        let views: [(&str, f32, f32, f32, &[&str]); 2] = [
            ("tube_profile-section", 240., 0.70, 196., &["width_mm", "height_mm", "wall_mm", "corner_radius_mm", "roll_deg"]),
            (
                "tube_profile-path",
                240.,
                0.75,
                210.,
                &["station_pos", "stock_length_mm", "trim_start_mm", "bend_fraction", "bend_offset_mm", "bend_radius_mm"],
            ),
        ];
        for (id, vb_w, aspect, max_h, keys) in views {
            for (state, mode) in
                [("top_tube:nodes:0:fixed:0", "nodes"), ("down_tube:stock:0:station:1", "stock"), ("seat_tube:stock:1:station:2", "stock")]
            {
                let spec = Spec {
                    id,
                    height: max_h,
                    aspect,
                    min_height: Some(151.),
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
                    let svg = tube_profile_svg(lang, &spec);
                    assert!(!svg.contains('{'), "{id} ({mode}) unresolved placeholder in {}", lang.code());
                    let guides = annotated(&svg);
                    assert!(guides.iter().all(|(key, _)| keys.contains(&key.as_str())), "unexpected guide in {id}");
                    for tag in svg.split('<').filter(|e| e.contains("data-d=")) {
                        let tag = tag.split('>').next().unwrap();
                        assert!(!tag.contains(" stroke=") && !tag.contains(" stroke-width="), "inline stroke on {tag}");
                    }
                    // Every in-SVG font-size must render at >= 11.0 pt even at the 216 pt narrowest panel width.
                    for chunk in svg.split(r#"font-size=""#).skip(1) {
                        let raw = chunk.split('"').next().unwrap();
                        let px: f32 = raw.parse().unwrap();
                        let rendered = px * (216.0 / vb_w);
                        assert!(rendered >= 11.0, "{id}: font-size={px} renders at {rendered:.2} pt < 11.0 pt at 216 pt width");
                    }
                    let idle = caption(lang, &spec, None);
                    assert!(!idle.contains('{') && idle != "?", "idle caption in {}", lang.code());
                    for &key in keys {
                        let lit = lit_svg(&svg, key, 3.0);
                        assert!(usvg::roxmltree::Document::parse(&lit).is_ok(), "invalid lit SVG for {id}.{key} ({mode})");
                        assert!(guides.iter().any(|(guide, _)| guide == key), "{id}.{key} missing guide ({mode})");
                        let slot = Slot {
                            letter: 'A',
                            name: "Diameter",
                            key,
                            field: Id::NULL,
                            framed: false,
                            enabled: true,
                            focused: false,
                            hovered: false,
                        };
                        let cap = caption(lang, &spec, Some(&slot));
                        assert!(!cap.contains('{') && !cap.starts_with("diagram.") && cap != "?", "{key} caption in {}", lang.code());
                    }
                }
            }
            let marks = text(Lang::It, id, "marks");
            assert_eq!(marks.split(';').count(), keys.len());
            for width in [216.0, 232.0, 260.0, 320.0, 342.0] {
                let size = vec2(width, (width * aspect).min(max_h));
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.0);
                let mut placed = Vec::new();
                for &key in keys {
                    let [x, y] = mark(marks, key).unwrap();
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(centre, vec2(24.0, 24.0));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{id}: {key} overlaps {other_key} at {width} ({size:?})");
                    }
                    placed.push((key, target));
                }
            }
        }
        for extra in [
            "diagram.tube_profile.section",
            "diagram.tube_profile.path_tab",
            "diagram.tube_profile.pending_reference",
            "diagram.tube_profile.drag_handle",
            "diagram.tube_profile.stock_disabled_note",
            "diagram.tube_profile.stock_reversed_note",
            "diagram.tube_profile.bends_empty_note",
            "diagram.tube_profile.station_pos_fixed",
            "diagram.tube_profile.station_pos_nodes",
            "diagram.tube_profile.station_pos_stock",
        ] {
            assert!(Lang::ALL.iter().all(|l| l.has(extra)), "{extra} missing in a language");
        }
    }

    #[test]
    fn rider_posture_and_shoe_schematics_have_six_languages_clean_guides_and_separate_targets() {
        let posture_keys = [
            "phase_deg",
            "torso_deg",
            "thigh_mm",
            "shank_mm",
            "torso_mm",
            "upper_arm_mm",
            "forearm_mm",
            "hip_x_mm",
            "hip_z_mm",
            "ankle_from_heel_mm",
            "ankle_above_sole_mm",
            "nominal_foot_mm",
            "nominal_heel_to_pedal_mm",
            "phase_a_deg",
            "pitch_a_deg",
            "phase_b_deg",
            "pitch_b_deg",
            "pose_knee",
            "pose_elbow",
            "pose_gap",
        ];
        for state in ["fixed:both", "vary:bar", "fixed:pedal-right", "fixed:pedal-left", "vary:pedal"] {
            let (_, gap) = posture_state(state);
            for lang in Lang::ALL {
                let svg = posture_svg(lang, state);
                assert!(!svg.contains('{'), "posture {state} in {} has unresolved placeholder", lang.code());
                assert_eq!(svg.contains(r#"data-gap="bar""#), matches!(gap, "both" | "bar"), "posture {state}: bar gap guide");
                assert_eq!(svg.contains(r#"data-gap="pedal""#), gap != "bar", "posture {state}: pedal gap guide");
                let guides = annotated(&svg);
                assert!(guides.iter().all(|(key, _)| posture_keys.contains(&key.as_str())));
                for &key in &posture_keys {
                    assert!(guides.iter().any(|(g, _)| g == key), "posture: missing guide {key}");
                    assert!(lang.has(&format!("diagram.posture.{key}")), "posture.{key} in {}", lang.code());
                    let lit = lit_svg(&svg, key, 3.2);
                    for dark in [false, true] {
                        let themed = crate::preview::themed_svg(&lit, &Tokens::new(dark, Accent::Blue), false, false).unwrap();
                        usvg::roxmltree::Document::parse(&themed).unwrap();
                    }
                }
                let gap_spec = |st: &'static str| Spec {
                    id: "posture",
                    height: 248.0,
                    aspect: 310.0 / 360.0,
                    min_height: None,
                    chips: false,
                    badges_below: false,
                    room: 400.0,
                    frame: false,
                    context: None,
                    tube_ends: None,
                tube_hosts: [""; 2],
                    open: true,
                    state: st,
                };
                let gap_slot = Slot {
                    letter: 'T',
                    key: "pose_gap",
                    name: "pose_gap",
                    field: Id::NULL,
                    framed: false,
                    enabled: true,
                    focused: false,
                    hovered: false,
                };
                let bar_cap = caption(lang, &gap_spec("fixed:bar"), Some(&gap_slot));
                let pr_cap = caption(lang, &gap_spec("fixed:pedal-right"), Some(&gap_slot));
                let pl_cap = caption(lang, &gap_spec("fixed:pedal-left"), Some(&gap_slot));
                let both_cap = caption(lang, &gap_spec("fixed:both"), Some(&gap_slot));
                assert_ne!(bar_cap, pr_cap, "bar and right-pedal captions differ in {}", lang.code());
                assert_ne!(pr_cap, pl_cap, "right and left pedal captions differ in {}", lang.code());
                assert_ne!(bar_cap, both_cap, "bar and both captions differ in {}", lang.code());
            }
        }
        for key in [
            "diagram.posture.gap_row_both",
            "diagram.posture.gap_row_bar",
            "diagram.posture.gap_row_pedal_right",
            "diagram.posture.gap_row_pedal_left",
            "diagram.posture.gap_row_pedal",
            "diagram.posture.pose_gap_bar",
            "diagram.posture.pose_gap_pedal_right",
            "diagram.posture.pose_gap_pedal_left",
            "diagram.posture.pose_gap_pedal",
        ] {
            assert!(Lang::ALL.iter().all(|lang| lang.has(key)), "{key} missing in a language");
        }
        let posture_marks = text(Lang::It, "posture", "marks");
        let posture_keepouts = [
            ("title_rider", Rect::from_min_max(pos2(4., 2.), pos2(66., 17.))),
            ("title_ahead", Rect::from_min_max(pos2(148., 2.), pos2(220., 17.))),
            ("title_hip", Rect::from_min_max(pos2(226., 2.), pos2(328., 17.))),
            ("title_readouts", Rect::from_min_max(pos2(226., 120.), pos2(320., 133.))),
            ("title_foot", Rect::from_min_max(pos2(4., 182.), pos2(126., 198.))),
            ("title_pitch", Rect::from_min_max(pos2(202., 182.), pos2(356., 198.))),
            ("0deg_bb", Rect::from_min_max(pos2(134., 154.), pos2(150., 165.))),
            ("0deg_torso", Rect::from_min_max(pos2(118., 80.), pos2(132., 91.))),
            ("plus_x", Rect::from_min_max(pos2(318., 80.), pos2(336., 91.))),
            ("plus_z", Rect::from_min_max(pos2(282., 22.), pos2(300., 33.))),
        ];
        for width in [195., 256., 280., 320., 350., 460.] {
            let size = vec2(width, width * 310. / 360.);
            let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
            let mut placed = Vec::new();
            for &key in &posture_keys {
                let [x, y] = mark(posture_marks, key).unwrap_or_else(|| panic!("posture: no mark for {key}"));
                let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                let target = Rect::from_center_size(centre, vec2(24., 24.));
                for (label, keep) in &posture_keepouts {
                    let scaled = Rect::from_min_max(
                        pos2(keep.min.x / 360. * size.x, keep.min.y / 310. * size.y),
                        pos2(keep.max.x / 360. * size.x, keep.max.y / 310. * size.y),
                    );
                    assert!(!target.intersects(scaled), "posture: {key} covers {label} at width {width}");
                }
                for (other_key, other) in &placed {
                    assert!(!target.intersects(*other), "posture: {key} overlaps {other_key} at width {width}");
                }
                placed.push((key, target));
            }
        }

        let platform_keys =
            ["fore_aft_mm", "lateral_offset_mm", "length_mm", "width_mm", "height_mm", "pitch_deg", "yaw_deg", "stance_width_mm"];
        let clipless_keys = [
            "fore_aft_mm",
            "lateral_offset_mm",
            "cleat_stack_mm",
            "length_mm",
            "width_mm",
            "height_mm",
            "pitch_deg",
            "yaw_deg",
            "cleat_length_mm",
            "cleat_width_mm",
            "stance_width_mm",
        ];
        let shoe_keepouts = [
            ("title_side", Rect::from_min_max(pos2(6., 2.), pos2(120., 18.))),
            ("title_ahead", Rect::from_min_max(pos2(254., 2.), pos2(332., 18.))),
            ("title_top", Rect::from_min_max(pos2(6., 178.), pos2(70., 196.))),
            ("title_outward", Rect::from_min_max(pos2(222., 178.), pos2(286., 196.))),
            ("title_stance", Rect::from_min_max(pos2(6., 268.), pos2(100., 284.))),
            ("0deg_side", Rect::from_min_max(pos2(305., 104.), pos2(328., 120.))),
            ("0deg_plan", Rect::from_min_max(pos2(296., 230.), pos2(320., 244.))),
        ];
        // Every active shoe dimension arrow segment in SVG coordinates; every 24x24 badge
        // target (including its focused ring) must stay clear of every guide down to phone and
        // minimum-card widths.
        let guide_arrows = [
            ("fore_aft_mm", "any", "toe", pos2(182.0, 82.0), pos2(253.5, 71.9)),
            ("fore_aft_mm", "any", "heel", pos2(85.5, 141.0), pos2(188.5, 126.5)),
            ("length_mm", "any", "any", pos2(75.5, 62.0), pos2(249.8, 37.5)),
            ("height_mm", "any", "any", pos2(63.2, 129.3), pos2(57.6, 89.6)),
            ("pitch_deg", "any", "any", pos2(290.0, 112.0), pos2(289.0, 97.5)),
            ("cleat_stack_mm", "clipless", "any", pos2(236.0, 103.0), pos2(236.0, 133.0)),
            ("cleat_length_mm", "clipless", "any", pos2(170.0, 139.0), pos2(202.0, 139.0)),
            ("lateral_offset_mm", "any", "any", pos2(64.0, 248.0), pos2(64.0, 230.0)),
            ("width_mm", "any", "any", pos2(263.0, 194.1), pos2(271.0, 239.5)),
            ("yaw_deg", "any", "any", pos2(282.0, 230.0), pos2(280.6, 214.4)),
            ("cleat_width_mm", "clipless", "any", pos2(166.3, 245.7), pos2(162.5, 224.0)),
            ("stance_width_mm", "any", "any", pos2(134.0, 293.0), pos2(210.0, 293.0)),
        ];
        for (id, keys) in [("shoes-platform", platform_keys.as_slice()), ("shoes-clipless", clipless_keys.as_slice())] {
            for state in ["left:toe", "right:heel"] {
                for lang in Lang::ALL {
                    let svg = shoes_svg(lang, id, state);
                    assert!(!svg.contains('{'), "{id} {state} in {} has unresolved placeholder", lang.code());
                    let guides = annotated(&svg);
                    assert!(guides.iter().all(|(key, _)| keys.contains(&key.as_str())), "{id} {state}: unexpected guide");
                    let spec = Spec {
                        id,
                        height: 256.0,
                        aspect: 316.0 / 340.0,
                        min_height: None,
                        chips: false,
                        badges_below: false,
                        room: 400.0,
                        frame: false,
                        context: None,
                        tube_ends: None,
                tube_hosts: [""; 2],
                        open: true,
                        state,
                    };
                    for &key in keys {
                        assert!(guides.iter().any(|(g, _)| g == key), "{id} {state}: missing guide {key}");
                        let slot = Slot {
                            letter: 'A',
                            key,
                            name: key,
                            field: Id::NULL,
                            framed: false,
                            enabled: true,
                            focused: false,
                            hovered: false,
                        };
                        let cap = caption(lang, &spec, Some(&slot));
                        assert!(!cap.starts_with("diagram.") && cap != "?", "{id}.{key} in {}", lang.code());
                    }
                    let toe_cap = caption(
                        lang,
                        &Spec { state: "left:toe", ..spec },
                        Some(&Slot {
                            letter: 'A',
                            key: "fore_aft_mm",
                            name: "fore_aft_mm",
                            field: Id::NULL,
                            framed: false,
                            enabled: true,
                            focused: false,
                            hovered: false,
                        }),
                    );
                    let heel_cap = caption(
                        lang,
                        &Spec { state: "left:heel", ..spec },
                        Some(&Slot {
                            letter: 'A',
                            key: "fore_aft_mm",
                            name: "fore_aft_mm",
                            field: Id::NULL,
                            framed: false,
                            enabled: true,
                            focused: false,
                            hovered: false,
                        }),
                    );
                    assert_ne!(toe_cap, heel_cap, "toe and heel captions must differ in {}", lang.code());
                    let lit = lit_svg(&svg, "fore_aft_mm", 3.2);
                    for dark in [false, true] {
                        let themed = crate::preview::themed_svg(&lit, &Tokens::new(dark, Accent::Blue), false, false).unwrap();
                        usvg::roxmltree::Document::parse(&themed).unwrap();
                    }
                }
                let ref_kind = if state.ends_with(":heel") { "heel" } else { "toe" };
                let mode = if id == "shoes-clipless" { "clipless" } else { "platform" };
                let marks = text(Lang::It, if ref_kind == "heel" { "shoes-heel" } else { "shoes" }, "marks");
                for width in [176.5, 192., 215., 224., 236., 268., 340.] {
                    let size = vec2(width, width * 316. / 340.);
                    let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                    let mut placed = Vec::new();
                    for &key in keys {
                        let [x, y] = mark(marks, key).unwrap_or_else(|| panic!("{id}: no mark for {key}"));
                        let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                        let target = Rect::from_center_size(centre, vec2(24., 24.));
                        for (label, keep) in &shoe_keepouts {
                            let scaled = Rect::from_min_max(
                                pos2(keep.min.x / 340. * size.x, keep.min.y / 316. * size.y),
                                pos2(keep.max.x / 340. * size.x, keep.max.y / 316. * size.y),
                            );
                            assert!(!target.intersects(scaled), "{id} {state}: {key} covers {label} at width {width}");
                        }
                        for &(gkey, gmode, gref, p0, p1) in &guide_arrows {
                            if (gmode != "any" && gmode != mode) || (gref != "any" && gref != ref_kind) {
                                continue;
                            }
                            let a = pos2(p0.x / 340. * size.x, p0.y / 316. * size.y);
                            let b = pos2(p1.x / 340. * size.x, p1.y / 316. * size.y);
                            for step in 0..=24 {
                                let t = step as f32 / 24.0;
                                let pt = pos2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                                assert!(!target.contains(pt), "{id} {state}: badge {key} covers arrow {gkey} at width {width}");
                            }
                        }
                        for (other_key, other) in &placed {
                            assert!(!target.intersects(*other), "{id} {state}: {key} overlaps {other_key} at width {width}");
                        }
                        placed.push((key, target));
                    }
                }
            }
        }
        for key in [
            "diagram.posture.err_config",
            "diagram.posture.err_foot_motion",
            "diagram.posture.err_ankle_shoe",
            "diagram.posture.err_phase",
            "diagram.shoes.pending_side",
            "diagram.shoes.err_bounds",
            "diagram.shoes.err_reference",
        ] {
            assert!(Lang::ALL.iter().all(|lang| lang.has(key)), "{key} missing in a language");
        }
    }

    #[test]
    fn import_frame_diagram_has_six_languages_valid_svg_and_separate_targets() {
        let fields = [
            "reach",
            "stack",
            "head_angle",
            "head_length",
            "seat_angle",
            "seat_length",
            "chainstay",
            "bb_drop",
            "seat_bend_height",
            "seat_bend_offset",
            "seat_joint_inset",
            "seat_stay_drop",
            "top_joint_inset",
            "down_joint_inset",
        ];
        let svg = text(Lang::It, "import_frame", "svg");
        assert!(usvg::Tree::from_str(svg, &usvg::Options::default()).is_ok(), "import_frame SVG must parse");
        let marks = text(Lang::It, "import_frame", "marks");
        for field in fields {
            assert!(mark(marks, field).is_some(), "import_frame missing mark for {field}");
            assert!(svg.contains(&format!(r#"data-d="{field}""#)), "import_frame SVG missing data-d for {field}");
            for lang in Lang::ALL {
                let key = format!("diagram.import_frame.{field}");
                assert!(lang.has(&key), "{lang:?} missing {key}");
            }
        }
        // Core 8 required CSV fields stay disjoint at phone diagram width (310 x 170 pt).
        let core = ["reach", "stack", "head_angle", "head_length", "seat_angle", "seat_length", "chainstay", "bb_drop"];
        let mut placed: Vec<(&str, Rect)> = Vec::new();
        for field in core {
            let [x, y] = mark(marks, field).unwrap();
            let rect = Rect::from_center_size(egui::pos2(x * 310.0, y * 170.0), vec2(24.0, 24.0));
            for (other, r) in &placed {
                assert!(!rect.intersects(*r), "import_frame marks {field} and {other} overlap at phone width");
            }
            placed.push((field, rect));
        }
        for lang in Lang::ALL {
            for view in ImportView::ALL {
                let label = view.label(lang);
                assert!(label != "?" && label.chars().count() >= 3, "{lang:?} {view:?} invalid label: {label:?}");
            }
        }
    }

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

    pub(super) fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let (la, lb) = (rel_lum(a), rel_lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn derailleur_diagrams_have_six_languages_clear_guides_contrast_and_targets() {
        let front_base =
            ["mount_height_mm", "direct_spacing_mm", "pitch_gap_mm", "cage_length_mm", "cage_width_mm", "cage_angle_deg", "cage_yaw_deg"];
        let front_clamp = [
            "mount_height_mm",
            "direct_spacing_mm",
            "pitch_gap_mm",
            "cage_length_mm",
            "cage_width_mm",
            "cage_angle_deg",
            "cage_yaw_deg",
            "clamp_diameter_mm",
        ];
        let rear_keys = ["pitch_gap_mm", "cage_length_mm", "cage_angle_deg", "guide_angle_deg", "guide_teeth", "tension_teeth"];
        let make_slots = |keys: &[&'static str]| -> Vec<Slot<'static>> {
            ('A'..='Z')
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
        };

        for (id, keys, states) in [
            (
                "derailleur_front",
                front_base.as_slice(),
                &[
                    "none:on:radial_and_lateral:multi",
                    "braze_on:on:radial_and_lateral:multi",
                    "direct:on:lateral:multi",
                    "direct:off:radial_and_lateral:multi",
                    "direct:on:radial_and_lateral:single",
                ][..],
            ),
            ("derailleur_front", front_clamp.as_slice(), &["clamp:on:radial_and_lateral:multi", "none:on:lateral:single"][..]),
            ("derailleur_rear", rear_keys.as_slice(), &["none", "study"][..]),
        ] {
            let slots = make_slots(keys);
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
                    let svg = derailleur_svg(lang, id, state, &slots, None);
                    assert!(!svg.contains('{'), "{id} ({state}) unresolved placeholder in {}", lang.code());
                    usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
                    let guides = annotated(&svg);
                    assert_eq!(guides.len(), keys.len(), "{id} ({state}) guide count");
                    for tag in svg.split('<').filter(|e| e.contains("data-d=")) {
                        let tag = tag.split('>').next().unwrap();
                        assert!(!tag.contains(" stroke=") && !tag.contains(" stroke-width="), "{id}: inline stroke on {tag}");
                    }
                    for chunk in svg.split(r#"font-size=""#).skip(1) {
                        let px: f32 = chunk.split('"').next().unwrap().parse().unwrap();
                        let rendered = px * (216.0 / 360.0);
                        assert!(rendered >= 11.0, "{id}: font-size={px} renders at {rendered:.2} pt < 11.0 pt at 216 pt width");
                    }
                    let idle = caption(lang, &spec, None);
                    assert!(!idle.contains('{') && !idle.starts_with("diagram.") && idle != "?", "{id} idle in {}", lang.code());
                    for (idx, &key) in keys.iter().enumerate() {
                        assert!(guides.iter().any(|(g, _)| g == key), "{id}: missing guide {key}");
                        let lit = lit_svg(&derailleur_svg(lang, id, state, &slots, Some(key)), key, 2.8);
                        for dark in [false, true] {
                            let themed = crate::preview::themed_svg(&lit, &Tokens::new(dark, Accent::Blue), false, false).unwrap();
                            usvg::roxmltree::Document::parse(&themed).unwrap();
                        }
                        let cap = caption(lang, &spec, Some(&slots[idx]));
                        assert!(!cap.contains('{') && !cap.starts_with("diagram.") && cap != "?", "{id}.{key} in {}", lang.code());
                        let inactive = derailleur_inactive(id, state, key);
                        let line = svg.lines().find(|l| l.contains(&format!(r#"data-d="{key}""#))).unwrap();
                        assert_eq!(line.contains(r#"stroke-dasharray="4 3""#), inactive, "{id} ({state}) {key} dashed mismatch");
                        if key == "clamp_diameter_mm" {
                            assert!(!inactive, "catalogue clamp stays active");
                            assert!(!cap.contains('\n'), "catalogue clamp has no study-inactive suffix");
                            assert!(line.contains("<circle ") && line.contains(">Ø<"), "clamp callout must show round section and Ø");
                        }
                    }
                    if id == "derailleur_front" {
                        let radial_cap = caption(lang, &Spec { state: "direct:on:radial_and_lateral:multi", ..spec }, Some(&slots[2]));
                        let lateral_cap = caption(lang, &Spec { state: "direct:on:lateral:multi", ..spec }, Some(&slots[2]));
                        assert_ne!(radial_cap, lateral_cap, "swing mode must change pitch_gap_mm datum in {}", lang.code());
                        assert!(svg.contains("L153.8 133H158.2") && svg.contains("a58 58 0 0 1 96 0"), "tooth tips must enclose pitch arc");
                    }
                }
            }
        }

        // WCAG 2.2 contrast for text, structure, dimension guides (solid & dashed) and accent highlight in both themes.
        for dark in [false, true] {
            let t = Tokens::new(dark, Accent::Blue);
            assert!(contrast(t.drawing.frame, t.drawing.bg) >= 4.5, "dark={dark} frame text contrast");
            assert!(contrast(t.text, t.drawing.bg) >= 4.5, "dark={dark} caption text contrast");
            assert!(contrast(t.drawing.dimension, t.drawing.bg) >= 3.0, "dark={dark} guide stroke contrast");
            assert!(contrast(t.accent, t.drawing.bg) >= 3.0, "dark={dark} accent/focus stroke contrast");
        }

        // Badge target separation and arrowhead clearance across card widths (including optional H on front).
        let front_arrows: &[(&str, [(f32, f32); 2])] = &[
            ("clamp_diameter_mm", [(54., 40.), (74., 40.)]),
            ("mount_height_mm", [(50., 90.), (50., 196.)]),
            ("direct_spacing_mm", [(80., 78.), (80., 102.)]),
            ("pitch_gap_mm", [(138.1, 140.8), (132.5, 123.7)]),
            ("cage_length_mm", [(102.9, 107.1), (146.7, 92.8)]),
            ("cage_width_mm", [(288., 125.), (295., 144.)]),
            ("cage_angle_deg", [(156., 70.), (117., 76.)]),
            ("cage_yaw_deg", [(332., 148.), (327., 122.)]),
        ];
        let rear_arrows: &[(&str, [(f32, f32); 2])] = &[
            ("pitch_gap_mm", [(156., 86.), (147., 106.)]),
            ("cage_length_mm", [(217., 75.), (271., 140.)]),
            ("cage_angle_deg", [(154., 163.), (177., 155.)]),
            ("guide_angle_deg", [(184., 114.), (162., 109.)]),
            ("guide_teeth", [(138., 122.), (138., 132.)]),
            ("tension_teeth", [(224., 187.), (224., 197.)]),
        ];
        for (id, keys, arrows) in
            [("derailleur_front", front_clamp.as_slice(), front_arrows), ("derailleur_rear", rear_keys.as_slice(), rear_arrows)]
        {
            let marks = text(Lang::It, id, "marks");
            for width in [192., 216., 236., 268.] {
                let size = vec2(width - 8., (width - 8.) * 225. / 360.);
                let bounds = Rect::from_min_size(Pos2::ZERO, size).shrink(12.);
                let mut placed = Vec::new();
                for &key in keys {
                    let [x, y] = mark(marks, key).unwrap_or_else(|| panic!("{id}: missing mark {key}"));
                    let centre = pos2(x * size.x, y * size.y).clamp(bounds.min, bounds.max);
                    let target = Rect::from_center_size(centre, vec2(24., 24.));
                    let ring = Rect::from_center_size(centre, vec2(28., 28.));
                    for (other_key, other) in &placed {
                        assert!(!target.intersects(*other), "{id}: {key} overlaps {other_key} at {width} pt");
                    }
                    for &(akey, pts) in arrows {
                        for (ax, ay) in pts {
                            let pt = pos2(ax / 360. * size.x, ay / 225. * size.y);
                            assert!(!ring.contains(pt), "{id}: badge {key} covers {akey} arrow at {width} pt");
                        }
                    }
                    placed.push((key, target));
                }
            }
        }

        for key in [
            "diagram.derailleurs.pending_side",
            "diagram.derailleurs.state_absent_row",
            "diagram.derailleurs.state_absent_idle",
            "diagram.derailleurs.state_absent_note",
            "diagram.derailleurs.state_direct_only",
            "diagram.derailleurs.state_cage_hidden",
            "diagram.derailleurs.state_cage_hidden_idle",
            "diagram.derailleurs.state_single_ring",
            "diagram.derailleurs.state_single_ring_idle",
        ] {
            assert!(Lang::ALL.iter().all(|lang| lang.has(key)), "{key} missing in a language");
        }
    }

    #[test]
    fn import_review_tilt_threshold_and_field_filter() {
        let ctx = egui::Context::default();
        let mut app = crate::app::BikeCraftApp::new(&ctx, crate::settings::Settings { lang: Lang::En, ..Default::default() }, false);
        let mk = |field: &str, value: f64, unit: &str, converted: Option<(&'static str, f64, &'static str)>| SourceRow {
            field: Some(field.to_owned()),
            source_key: None,
            value: serde_json::json!(value),
            unit: unit.to_owned(),
            converted,
            calculated: false,
        };
        let reach_row = mk("reach", 382.0, "mm", None);
        let sa_row = mk("seat_angle", 74.0, "deg", None);
        let cs_row = mk("chainstay", 420.0, "mm", None);
        let below = ReferenceSolve { tilt: 0.009, ground: vec![("reach", 382.4), ("seat_angle", 73.37)] };
        assert_eq!(row_below_text(&app, Some(&below), &reach_row, "382 mm"), None);
        assert_eq!(row_below_text(&app, Some(&below), &sa_row, "74°"), None);

        let above = ReferenceSolve { tilt: 0.01, ground: vec![("reach", 382.4), ("chainstay", 421.0), ("seat_angle", 73.37)] };
        assert_eq!(row_below_text(&app, Some(&above), &reach_row, "382 mm").as_deref(), Some("Ground 382.4 mm"));
        assert_eq!(row_below_text(&app, Some(&above), &reach_row, "382.4 mm"), None);
        // Lengths never get a second line.
        assert_eq!(row_below_text(&app, Some(&above), &cs_row, "420 mm"), None);
        // Seat angle uses the same 1-decimal rule as the Project list (app.value_text).
        assert_eq!(row_below_text(&app, Some(&above), &sa_row, "74°").as_deref(), Some("Ground 73.4°"));
        // M1 + MINOR: converted row names its BikeCraft quantity, and Ground is compared
        // as formatted on screen (590.6 vs 595 keeps Ground; 590.60 vs 590.61 omits Ground).
        let fc_row = mk("front_center_straight", 595.0, "mm", Some(("front_center", 590.6, "mm")));
        assert_eq!(row_below_text(&app, Some(&above), &fc_row, "595 mm").as_deref(), Some("Horizontal front-centre 590.6 mm"));
        let fc_tilted = ReferenceSolve { tilt: -0.2, ground: vec![("front_center", 595.0)] };
        assert_eq!(
            row_below_text(&app, Some(&fc_tilted), &fc_row, "595 mm").as_deref(),
            Some("Horizontal front-centre 590.6 mm · Ground 595 mm")
        );
        let fc_same_disp = ReferenceSolve { tilt: -0.2, ground: vec![("front_center", 590.61)] };
        assert_eq!(
            row_below_text(&app, Some(&fc_same_disp), &fc_row, "595 mm").as_deref(),
            Some("Horizontal front-centre 590.6 mm")
        );
        // N1: same-field BikeGeoCalc row prefixes the second line with "BikeCraft".
        let bgc_reach = mk("reach", 390.0, "mm", Some(("reach", 382.0, "mm")));
        assert_eq!(row_below_text(&app, Some(&below), &bgc_reach, "390 mm").as_deref(), Some("BikeCraft 382 mm"));
        app.settings.lang = Lang::It;
        assert_eq!(row_below_text(&app, Some(&above), &reach_row, "382 mm").as_deref(), Some("Suolo 382,4 mm"));
    }

    #[test]
    fn import_review_second_line_contrast_meets_aa_in_both_themes() {
        fn lin(c: u8) -> f64 {
            let s = f64::from(c) / 255.0;
            if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        }
        fn lum(c: egui::Color32) -> f64 {
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        }
        fn ratio(a: egui::Color32, b: egui::Color32) -> f64 {
            let (la, lb) = (lum(a), lum(b));
            (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
        }
        for dark in [false, true] {
            for accent in Accent::ALL {
                let t = Tokens::new(dark, accent);
                assert!(ratio(t.text_dim, t.panel) >= 4.5, "dark={dark} accent={accent:?} text_dim on panel");
                assert!(ratio(t.text, t.accent_soft) >= 4.5, "dark={dark} accent={accent:?} text on accent_soft");
                assert!(ratio(t.text, t.hover) >= 4.5, "dark={dark} accent={accent:?} text on hover");
            }
        }
    }

    #[test]
    fn import_review_calculated_rows_and_deferred_keys() {
        for key in [
            "diagram.import.inFile",
            "diagram.import.calculated",
            "diagram.import.chooseRow",
            "diagram.import.turnedUp",
            "diagram.import.turnedDown",
            "diagram.import.oppositeSign",
        ] {
            assert!(Lang::ALL.iter().all(|lang| lang.has(key)), "{key} missing in a language");
        }
        // French follows the neighbouring formal "vous" used by import.warning.fork and words.rs.
        assert!(Lang::Fr.t("diagram.import.chooseRow").starts_with("Choisissez"));
        assert!(Lang::Fr.t("import.warning.fork").contains("vérifiez-les"));
    }
}
