use egui::{Id, Key, Popup, Rect, Response, Ui};

#[derive(Clone, Copy, PartialEq)]
struct Layout {
    area: Rect,
    scale: f32,
    compact: bool,
}

#[derive(Clone, Copy)]
struct Owner {
    id: Id,
    equivalent: Id,
    popup: Option<Id>,
}

#[derive(Clone, Copy)]
struct Previous {
    layout: Layout,
    owner: Option<Owner>,
    popup: Option<Id>,
}

/// Remembers focus only for controls registered by this area as they are drawn.
pub struct Responsive {
    key: Id,
    previous: Option<Previous>,
    owner: Option<Owner>,
    equivalent: Option<Owner>,
    popup: Option<Id>,
}

impl Responsive {
    #[inline(never)]
    pub fn new(ui: &Ui, key: Id) -> Self {
        Self { key, previous: ui.data(|d| d.get_temp(key)), owner: None, equivalent: None, popup: None }
    }

    pub fn control(&mut self, response: &Response) {
        self.record(response, response.id, None);
    }

    pub fn control_as(&mut self, response: &Response, equivalent: Id) {
        self.record(response, equivalent, None);
    }

    pub fn item(&mut self, response: &Response, equivalent: Id) {
        self.record(response, equivalent, Some(response.layer_id.id));
    }

    #[inline(never)]
    fn record(&mut self, response: &Response, equivalent: Id, popup: Option<Id>) {
        let owner = Owner { id: response.id, equivalent, popup };
        if response.has_focus() {
            self.owner = Some(owner);
        }
        if self.previous.and_then(|p| p.owner).is_some_and(|p| p.equivalent == equivalent) && response.sense.is_focusable() {
            self.equivalent = Some(owner);
        }
    }

    pub fn popup(&mut self, id: Id) {
        self.popup = Some(id);
    }

    /// A list with a stable trigger can still need dismissing when its viewport reflows.
    #[inline(never)]
    pub fn finish(mut self, ui: &Ui, anchor: Option<Id>, area: Rect, compact: bool, dismiss_on_reflow: bool) {
        let layout = Layout { area, scale: ui.ctx().pixels_per_point(), compact };
        let focused = ui.memory(|m| m.focused());
        let mut owner = self.owner.filter(|p| Some(p.id) == focused);
        if let Some(old) = self.previous.filter(|p| p.layout != layout) {
            // An id reused by a control with another job is not the control that held focus.
            owner = owner.filter(|p| old.owner.is_none_or(|o| o.id != p.id || o.equivalent == p.equivalent));
            let closed = old.popup.filter(|&id| dismiss_on_reflow || self.popup != Some(id));
            if let Some(id) = closed {
                Popup::close_id(ui.ctx(), id);
                if self.popup == Some(id) {
                    self.popup = None;
                }
                owner = owner.filter(|p| p.popup != closed);
            }
            if owner.is_none()
                && old.owner.is_some_and(|p| focused.is_none() || focused == Some(p.id))
                && ui.memory(|m| m.is_above_modal_layer(ui.layer_id()))
                && !ui.input(|i| i.pointer.any_released() || i.key_pressed(Key::Escape))
            {
                owner = self
                    .equivalent
                    .filter(|p| p.popup.is_none() || p.popup != closed)
                    .or_else(|| anchor.map(|id| Owner { id, equivalent: id, popup: None }));
                if let Some(p) = owner {
                    ui.memory_mut(|m| m.request_focus(p.id));
                    ui.ctx().request_repaint();
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(self.key, Previous { layout, owner, popup: self.popup }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Event, Modifiers, RawInput, Sense};

    #[test]
    fn responsive_focus_sweep() {
        let tab = Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let ids = ["trigger", "item", "equivalent", "equivalent-next", "anchor", "anchor-next", "outside", "outside-next"]
            .map(|id| Id::NULL.with(id));
        let [trigger, item, equivalent, equivalent_next, anchor, anchor_next, outside, outside_next] = ids;
        let popup = Id::NULL.with("popup");
        for (start, end) in [(300.0, 800.0), (800.0, 300.0)] {
            for (before, after, next) in
                [(item, equivalent, equivalent_next), (trigger, anchor, anchor_next), (outside, outside, outside_next)]
            {
                let ctx = egui::Context::default();
                for (frame, width) in [start, end, end].into_iter().enumerate() {
                    let input = RawInput { events: if frame == 2 { vec![tab.clone()] } else { Vec::new() }, ..Default::default() };
                    ctx.run_ui(input, |ui| {
                        let area = Rect::from_min_size(ui.min_rect().min, vec2(width, 70.0));
                        let mut focus = Responsive::new(ui, Id::NULL.with("area-focus"));
                        if frame == 0 {
                            ui.memory_mut(|m| m.request_focus(before));
                            Popup::open_id(ui.ctx(), popup);
                        }
                        let controls: &[Id] = if frame == 0 { &[trigger, item, outside, outside_next] } else { &ids[2..] };
                        for (i, &id) in controls.iter().enumerate() {
                            let response =
                                ui.interact(Rect::from_min_size(pos2(4.0 + i as f32 * 34.0, 6.0), vec2(30.0, 30.0)), id, Sense::click());
                            if id == item {
                                focus.record(&response, equivalent, Some(popup));
                            } else if id != outside && id != outside_next {
                                focus.control(&response);
                            }
                        }
                        if frame == 0 {
                            focus.popup(popup);
                        }
                        focus.finish(ui, Some(anchor), area, width < 500.0, false);
                        assert_eq!(
                            ui.memory(|m| m.focused()),
                            Some([before, after, next][frame]),
                            "{start} to {end}, {before:?}, frame {frame}"
                        );
                    })
                    .drop_without_applying_deltas();
                }
            }
        }
    }
}
