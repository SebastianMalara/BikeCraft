use crate::i18n::Lang;
use egui::{vec2, Id, Key, Modifiers, Role, Sense, Ui, WidgetInfo};

fn return_focus() -> Id {
    Id::NULL.with("parts-invoker")
}

fn labels(lang: Lang) -> Vec<(&'static str, String)> {
    [("catalog", "parts.view.catalog"), ("mine", "parts.view.mine"), ("shapes", "cmd.parts_library")]
        .map(|(value, key)| (value, lang.t(key).into()))
        .into()
}

pub(crate) fn remember_invoker(ctx: &egui::Context) {
    let focused = ctx.memory(|m| m.focused());
    ctx.data_mut(|d| d.insert_temp(return_focus(), focused));
}

fn return_pending() -> Id {
    Id::NULL.with("parts-focus-return")
}

pub(crate) fn restore_invoker(ctx: &egui::Context) {
    let invoker = ctx.data_mut(|d| d.remove_temp::<Option<Id>>(return_focus())).flatten();
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(return_pending(), (frame, invoker)));
    ctx.request_repaint();
}

pub(crate) fn finish_focus_return(ui: &Ui) {
    let ctx = ui.ctx();
    let Some((closed, invoker)) = ctx.data(|d| d.get_temp::<(u64, Option<Id>)>(return_pending())) else { return };
    if ctx.cumulative_frame_nr() == closed || ctx.will_discard() || ui.input(|i| i.pointer.any_released()) {
        ctx.request_repaint();
        return;
    }
    ctx.data_mut(|d| d.remove_temp::<(u64, Option<Id>)>(return_pending()));
    let scope = ui.scope_id();
    let ribbon = [
        scope.with(("ribbon-cmd", "from_catalog", false)),
        scope.with(("ribbon-cmd", "from_catalog", true)),
        scope.with(("ribbon-tab", "componenti")),
        scope.with("ribbon-more"),
        scope.with("ribbon-tab-menu"),
    ];
    if let Some(id) = invoker.into_iter().chain(ribbon).find(|&id| ctx.read_response(id).is_some_and(|r| r.enabled())) {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

fn tab(opened: u64, key: &str) -> Id {
    Id::NULL.with(("parts-tab", opened, key))
}

/// Render a single keyboard stop with a real tab role for each pointer target.
pub(crate) fn show(ui: &mut Ui, lang: Lang, opened: u64, active: &str, enabled: bool) -> Option<&'static str> {
    let options = labels(lang);
    let at = options.iter().position(|(key, _)| *key == active).unwrap_or_default();
    let active_id = tab(opened, options[at].0);
    let panel_id = content_id(opened);
    let t = bikecraft_ui_kit::theme::tokens(ui.ctx());
    let focused = ui.memory(|m| m.has_focus(active_id));
    let mut next = None;
    if focused && enabled {
        for (key, index) in [
            (Key::ArrowLeft, (at + options.len() - 1) % options.len()),
            (Key::ArrowRight, (at + 1) % options.len()),
            (Key::Home, 0),
            (Key::End, options.len() - 1),
        ] {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                next = Some(index);
                break;
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
            n.set_role(Role::TabList);
            n.set_label(lang.t("cmd.from_catalog"));
        });
        ui.spacing_mut().item_spacing.x = 2.0;
        for (index, (key, label)) in options.iter().enumerate() {
            let selected = at == index;
            let font = bikecraft_ui_kit::theme::font_medium(bikecraft_ui_kit::theme::size::FONT_LABEL);
            let text = ui.painter().layout_no_wrap(label.clone(), font, t.text);
            let (_, rect) = ui.allocate_space(vec2(text.size().x + 12.0, 28.0));
            let sense = if selected { Sense::click() } else { Sense::CLICK };
            let resp = ui.interact(rect, tab(opened, key), sense);
            if selected || resp.hovered() {
                ui.painter().rect_filled(rect, 4.0, if selected { t.accent_soft } else { t.hover });
            }
            if selected {
                ui.painter().hline(rect.left() + 5.0..=rect.right() - 5.0, rect.bottom() - 3.0, egui::Stroke::new(2.0, t.ws_project.ink));
            }
            ui.painter().galley(rect.center() - text.size() * 0.5, text, t.text);
            resp.widget_info(|| WidgetInfo::selected(Role::Tab, enabled, selected, label));
            ui.ctx().accesskit_node_builder(resp.id, |node| {
                node.set_selected(selected);
                if selected {
                    node.push_controlled(panel_id.accesskit_id());
                }
            });
            if resp.has_focus() {
                ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
                ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(2.0, t.ws_project.ink), egui::StrokeKind::Inside);
            }
            if enabled && resp.clicked() {
                next = Some(index);
            }
        }
    });
    let next = next?;
    let key = options[next].0;
    ui.memory_mut(|m| m.request_focus(tab(opened, key)));
    (next != at).then_some(key)
}

pub(crate) fn content_id(opened: u64) -> Id {
    Id::NULL.with(("parts-content", opened))
}

pub(crate) fn content(ui: &Ui, opened: u64, active: &str) {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
        n.set_role(Role::TabPanel);
        n.push_labelled_by(tab(opened, active).accesskit_id());
    });
}
