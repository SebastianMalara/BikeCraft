//! SC2-17 Compatibility diagram. Kept under `panel_diagram` so its artwork,
//! captions and row-mapping code load with the deferred diagram bundle.

use egui::Ui;

use crate::app::BikeCraftApp;
use crate::forms::diagram::{CheckShown, Slot, Spec};
use crate::forms::trasmissione::{compat_caption_id, compat_marks, compat_row_id};
use crate::forms::Form;

#[inline(never)]
pub(crate) fn show_form(
    app: &mut BikeCraftApp,
    ui: &mut Ui,
    form: &Form,
    _draft: &[String],
    _opened: u64,
    body_h: f32,
    chips: bool,
) -> CheckShown {
    let at = ui.cursor().top();
    let marks = compat_marks(form);
    let lang = app.lang();
    let names: Vec<String> = marks
        .iter()
        .map(|mark| {
            lang.f(
                &format!("diagram.drive_compat.caption.{}", mark.kind),
                &[("label", mark.label), ("required", mark.required), ("actual", mark.actual), ("status", mark.status)],
            )
        })
        .collect();
    let focused_id = ui.memory(|memory| memory.focused());
    let slots: Vec<Slot> = marks
        .iter()
        .zip(&names)
        .map(|(mark, name)| {
            let field = compat_row_id(mark.row);
            Slot {
                letter: mark.letter,
                name,
                key: mark.kind,
                field,
                framed: false,
                enabled: true,
                focused: focused_id == Some(field),
                hovered: ui.ctx().read_response(field).is_some_and(|response| response.contains_pointer()),
            }
        })
        .collect();
    let open = app.settings.flags.get("diagram_open_drive_compat").copied().unwrap_or_default();
    let unique_marks = marks.iter().enumerate().all(|(i, mark)| marks[..i].iter().all(|other| other.kind != mark.kind));
    let height = if chips { 160.0 } else { (body_h - 138.0).clamp(72.0, 180.0) };
    let spec = Spec {
        id: "drive_compat",
        height,
        aspect: 0.5,
        min_height: Some(if chips { 136.0 } else { 100.0 }),
        chips: true,
        badges_below: !unique_marks,
        room: if chips { 0.0 } else { body_h - 84.0 },
        frame: false,
        context: None,
        tube_ends: None,
        tube_hosts: [""; 2],
        open,
        state: "",
    };
    let shown = super::show(ui, app.engine.svg_options(), lang, &spec, &slots);
    let clicked = shown.clicked;
    if let Some(new_open) = shown.toggled.or_else(|| (shown.stand_in && clicked.is_some()).then_some(true)) {
        app.settings.flags.insert("diagram_open_drive_compat".into(), new_open);
    }
    if let Some(mark) = clicked.and_then(|index| marks.get(index)) {
        let row_id = compat_row_id(mark.row);
        ui.memory_mut(|memory| memory.request_focus(row_id));
        // Defer the scroll: the table renders after the diagram, so the row rect
        // does not exist yet. The table reads this and scrolls the row into view.
        ui.data_mut(|data| data.insert_temp(egui::Id::NULL.with("drive-compat-scroll-to"), Some(row_id)));
        ui.ctx().request_repaint();
    }
    // The table is rendered after the diagram. Stable hidden captions let its
    // row buttons reference the matching datum without changing table semantics.
    for (mark, name) in marks.iter().zip(&names) {
        let caption = super::hidden_caption(ui, ui.cursor().min, name);
        ui.data_mut(|data| data.insert_temp(compat_caption_id(mark.row), caption));
    }
    if shown.stand_in && !chips {
        let missing = (height + 44.0 - (ui.cursor().top() - at)).max(0.0);
        ui.data_mut(|data| data.insert_temp(egui::Id::NULL.with("panel-extra"), missing));
    }
    CheckShown { datum: None, focused_datum: None, clicked: None }
}
