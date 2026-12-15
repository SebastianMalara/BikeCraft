//! The panel diagram's widget: what [`super::diagram`] documents, behind its door. Online it
//! is in the second module, which loads with the first diagram; keep `panel_diagram` out
//! of the names of anything that must stay in the startup module.

use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, Id, Sense, Ui};

use super::diagram::{Shown, Slot};
use crate::form_ui::{badge, form_svg};
use crate::i18n::Lang;

const CHIP_ROW: f32 = 28.0;
/// Below this panel width the letters leave the drawing for the chip row.
const CHIPS_BELOW: f32 = 240.0;
/// The drawing is at least this high with its letters on it, and at least `MIN_NARROW` high
/// with them in the chip row; with less room than that and its caption it folds into a strip.
const MIN_LETTERS: f32 = 134.0;
const MIN_NARROW: f32 = 100.0;
/// Below this much room not even the toggle strip is drawn.
const STRIP: f32 = 40.0;

/// The text of the diagram `id`: `part` is "svg", "marks" or a field key.
fn text(lang: Lang, id: &str, part: &str) -> &'static str {
    lang.t(&format!("diagram.{id}.{part}"))
}

/// The SVG with the lines of `key` in the accent. A line takes the dimension ink of the
/// drawing's root unless it is lit.
pub(crate) fn lit_svg(svg: &str, key: &str) -> String {
    let tag = format!(r#"data-d="{key}""#);
    svg.replace(&tag, &format!(r##"{tag} data-drawing-annotations="1" stroke="#657568" stroke-width="2""##))
}

/// Where the letter of `key` sits on the drawing, from the diagram's `marks` text.
fn mark(marks: &str, key: &str) -> Option<[f32; 2]> {
    marks.split(';').find_map(|entry| {
        let mut part = entry.split(' ');
        (part.next()? == key).then_some(())?;
        Some([part.next()?.parse().ok()?, part.next()?.parse().ok()?])
    })
}

/// The caption's height: room for the longest datum, so the fields do not move when the
/// focus does.
fn caption_height(ui: &Ui, lang: Lang, id: &str, slots: &[Slot]) -> f32 {
    let (font, width, dim) = (theme::font(size::FONT_SMALL), ui.available_width(), theme::tokens(ui.ctx()).text_dim);
    let height = |s: &str| ui.painter().layout(s.to_owned(), font.clone(), dim, width).size().y;
    slots.iter().map(|s| height(text(lang, id, s.key))).fold(height(lang.t("letter_hint")), f32::max)
}

/// What the caption and the chip row take under a drawing at the current width, spacing
/// included.
fn below(ui: &Ui, lang: Lang, id: &str, slots: &[Slot]) -> f32 {
    let sp = ui.spacing().item_spacing.y;
    caption_height(ui, lang, id, slots) + sp + 4.0 + if ui.available_width() < CHIPS_BELOW { CHIP_ROW + sp } else { 0.0 }
}

/// Draw the diagram; see [`super::diagram::show`].
#[inline(never)]
pub(crate) fn show(
    ui: &mut Ui,
    options: &usvg::Options<'_>,
    lang: Lang,
    id: &str,
    height: f32,
    room: f32,
    slots: &[Slot],
) -> Option<Shown> {
    let width = ui.available_width();
    let chips = width < CHIPS_BELOW;
    let floor = if chips { MIN_NARROW } else { MIN_LETTERS };
    let below = below(ui, lang, id, slots);
    if room < below + floor {
        // Too little room for the drawing next to all the fields: a strip with a toggle, so the
        // fields are not pushed out of view; opened, the drawing keeps its size, the body scrolls.
        if room < STRIP {
            return None;
        }
        let open_id = Id::NULL.with(("diagram-open", id));
        let open = ui.data(|d| d.get_temp::<usize>(open_id)).unwrap_or_default() == 1;
        if widgets::button(ui, lang.t(if open { "diagram.hide" } else { "diagram.show" }), widgets::Kind::Quiet, true).clicked() {
            ui.data_mut(|d| d.insert_temp(open_id, usize::from(!open)));
        }
        if !open {
            return Some(Shown::bare());
        }
    }
    let height = (room - below).max(floor).min(height).min(width * 0.55);
    let focused = slots.iter().position(|s| ui.memory(|mem| mem.has_focus(s.field)));
    // The lit state of the last frame, packed in a usize: hot and focused (index + 1, up to 254
    // slots) and moved.
    let state = Id::NULL.with(("diagram", id));
    let packed = ui.data(|d| d.get_temp::<usize>(state)).unwrap_or_default();
    let unpack = |v: usize| v.checked_sub(1);
    let (stored_hot, stored_focus, moved_before) = (unpack(packed & 255), unpack(packed >> 8 & 255), packed >> 16 == 1);
    // A pointer that is only resting where it was does not outvote a focus that moved (Tab, a
    // letter); a move counts for one more frame, because the hit test lags the pointer by one.
    let moved_now = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let focus_moved = focused != stored_focus && !(moved_now || moved_before);
    let lit = stored_hot.filter(|_| !focus_moved).or(focused);
    let svg = text(lang, id, "svg");
    let svg = lit.map_or_else(|| svg.to_owned(), |i| lit_svg(svg, slots[i].key));
    let img = form_svg(ui, options, "", &svg, height, false);
    let row = chips.then(|| ui.allocate_exact_size(vec2(width, CHIP_ROW), Sense::hover()).0);
    let marks = text(lang, id, "marks");
    let (mut hover, mut clicked) = (None, None);
    for (i, s) in slots.iter().enumerate() {
        let (bounds, at) = match (row, img, mark(marks, s.key)) {
            (Some(row), _, _) => (row, pos2(row.left() + 14.0 + i as f32 * 30.0, row.center().y)),
            (None, Some(img), Some([x, y])) => (img, img.min + vec2(x * img.width(), y * img.height())),
            _ => continue,
        };
        let response = badge(ui, state.with(s.letter), bounds, at, (&s.letter.to_string(), s.name), lit == Some(i), false);
        hover = hover.or(response.hovered().then_some(i));
        clicked = clicked.or(response.clicked().then_some(i));
    }
    let dim = theme::tokens(ui.ctx()).text_dim;
    let (rect, _) = ui.allocate_exact_size(vec2(width, caption_height(ui, lang, id, slots)), Sense::hover());
    let datum = lit.map_or(lang.t("letter_hint"), |i| text(lang, id, slots[i].key));
    let caption = ui
        .new_child(egui::UiBuilder::new().max_rect(rect))
        .add(egui::Label::new(egui::RichText::new(datum).size(size::FONT_SMALL).color(dim)))
        .id;
    ui.add_space(4.0);
    // A hover lights its line on the next frame.
    let hot = hover.filter(|h| moved_now || moved_before || stored_hot == Some(*h) && !focus_moved);
    let now = hot.map_or(0, |h| h + 1) | focused.map_or(0, |f| f + 1) << 8 | usize::from(moved_now) << 16;
    if now != packed {
        ui.data_mut(|d| d.insert_temp(state, now));
        ui.ctx().request_repaint();
    }
    Some(Shown { lit, clicked, caption })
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
    fn only_the_lit_field_is_annotated() {
        assert!(annotated(SVG).iter().all(|(_, on)| !on));
        for lit in ["a", "b", "none"] {
            let lines = annotated(&lit_svg(SVG, lit));
            assert_eq!(lines.len(), 3, "no line is added or lost");
            assert!(lines.iter().all(|(key, on)| *on == (key == lit)), "lit {lit}: {lines:?}");
        }
    }

    #[test]
    fn the_lit_line_takes_the_accent_in_both_themes() {
        for dark in [false, true] {
            let t = Tokens::new(dark, Accent::Blue);
            let themed = crate::preview::themed_svg(&lit_svg(SVG, "b"), &t, false, false).unwrap();
            let xml = usvg::roxmltree::Document::parse(&themed).unwrap();
            for n in xml.descendants().filter(|n| n.has_attribute("data-d")) {
                let want = if n.attribute("data-d") == Some("b") { t.accent } else { t.drawing.dimension };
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
}
