//! Independent, session-restored palettes with Studio's cascade and move shortcuts.
use super::*;
use serde_json::{json, Value};
use std::collections::HashMap;
#[derive(Clone)]
struct Drag {
    panel: Panel,
    origin: egui::Pos2,
    press: egui::Pos2,
    started: bool,
}
pub(super) struct Palettes {
    pub open: Vec<Panel>,
    pub dock_top: f32,
    positions: HashMap<Panel, egui::Pos2>,
    moved: HashMap<Panel, egui::Pos2>,
    widths: HashMap<Panel, f32>,
    scroll: HashMap<Panel, f32>,
    narrow: Option<bool>,
    drag: Option<Drag>,
    drag_cancelled: bool,
    suppress_click: bool,
    front: Option<Panel>,
    pub focus: Option<Panel>,
    deferred_focus: Option<Panel>,
    path: Option<PathBuf>,
    saved: Value,
    announcement: String,
}
impl Default for Palettes {
    fn default() -> Self {
        Self {
            open: vec![Panel::Geometry],
            dock_top: f32::INFINITY,
            positions: HashMap::new(),
            moved: HashMap::new(),
            widths: HashMap::new(),
            scroll: HashMap::new(),
            narrow: None,
            drag: None,
            drag_cancelled: false,
            suppress_click: false,
            front: None,
            focus: None,
            deferred_focus: None,
            path: None,
            saved: Value::Null,
            announcement: String::new(),
        }
    }
}
fn id(panel: Panel) -> String {
    panel.key().replace('.', "-")
}
fn panel(id: &str) -> Option<Panel> {
    Panel::ALL.into_iter().find(|p| self::id(*p) == id || p.key() == id)
}
impl Palettes {
    pub fn load(path: Option<PathBuf>) -> Self {
        let mut state = Self { path, ..Default::default() };
        if let Some(bytes) = state
            .path
            .as_ref()
            .and_then(|p| crate::areas::project::files::read_limited(p, 64_000).ok())
            .filter(|v| v.len() <= 64000)
        {
            if let Ok(value) = serde_json::from_slice(&bytes) {
                state.apply(&value);
            }
        }
        state
    }
    pub fn apply(&mut self, v: &Value) {
        if let Some(open) = v["open"].as_array() {
            self.open.clear();
            for p in open.iter().filter_map(|p| p.as_str().and_then(panel)) {
                if !self.open.contains(&p) {
                    self.open.push(p);
                }
            }
        }
        for (key, destination) in [("placed", &mut self.positions), ("positions", &mut self.moved)] {
            destination.clear();
            for (name, p) in v[key].as_object().into_iter().flatten() {
                if let (Some(panel), Some(x), Some(y)) = (panel(name), p["x"].as_f64(), p["y"].as_f64()) {
                    if x.is_finite() && y.is_finite() && x.abs() < 1e6 && y.abs() < 1e6 {
                        destination.insert(panel, egui::pos2(x as f32, y as f32));
                    }
                }
            }
        }
        self.front = self.open.last().copied();
    }
    fn snapshot(&self) -> Value {
        let positions = |m: &HashMap<Panel, egui::Pos2>| {
            m.iter().map(|(p, v)| (id(*p), json!({"x":v.x,"y":v.y}))).collect::<serde_json::Map<_, _>>()
        };
        json!({"open":self.open.iter().map(|p|id(*p)).collect::<Vec<_>>(),"positions":positions(&self.moved),"placed":positions(&self.positions)})
    }
    pub fn show(&mut self, panel: Panel) {
        self.open.retain(|p| *p != panel);
        self.open.push(panel);
        self.front = Some(panel);
        self.focus = Some(panel);
    }
    pub fn close(&mut self, panel: Panel) {
        self.open.retain(|p| *p != panel);
        self.focus = None;
    }
    fn clamp(bounds: egui::Rect, width: f32, p: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            p.x.clamp(bounds.left() + 8., (bounds.right() - width - 8.).max(bounds.left() + 8.)),
            p.y.clamp(bounds.top() + 8., (bounds.bottom() - 168.).max(bounds.top() + 8.)),
        )
    }
    fn default_position(&self, bounds: egui::Rect, panel: Panel) -> egui::Pos2 {
        let slot = self.open.iter().position(|p| *p == panel).unwrap_or(0) % 6;
        Self::clamp(
            bounds,
            *self.widths.get(&panel).unwrap_or(&420.),
            egui::pos2(bounds.right() - 460. - slot as f32 * 28., bounds.top() + 130. + slot as f32 * 28.),
        )
    }
    fn restore(&mut self, panel: Panel, bounds: egui::Rect, tr: &I18n) {
        self.moved.remove(&panel);
        self.positions.remove(&panel);
        let p = self.default_position(bounds, panel);
        self.positions.insert(panel, p);
        self.announcement = tr.t("panel.restored");
    }
    fn move_by(&mut self, panel: Panel, delta: egui::Vec2, bounds: egui::Rect, tr: &I18n) {
        let from = self.positions.get(&panel).copied().unwrap_or_else(|| self.default_position(bounds, panel));
        let p = Self::clamp(bounds, *self.widths.get(&panel).unwrap_or(&420.), from + delta);
        self.positions.insert(panel, p);
        self.moved.insert(panel, p);
        self.announcement = tr.t("panel.moved");
    }
    pub fn dock(&mut self, ui: &mut egui::Ui, tr: &I18n, narrow: bool) {
        ui.heading(tr.t("inspector.title"));
        let draw = |this: &mut Self, ui: &mut egui::Ui, p: Panel| {
            let active = this.open.contains(&p);
            if ui
                .selectable_label(active, tr.t(p.key()))
                .on_hover_text(tr.f("panel.bringFrontNamed", &[("name", &tr.t(p.key()))]))
                .clicked()
            {
                this.show(p);
            }
            if active && ui.small_button("×").on_hover_text(tr.t("common.close")).clicked() {
                this.close(p);
            }
        };
        if narrow {
            ui.horizontal_wrapped(|ui| {
                for p in Panel::ALL {
                    draw(self, ui, p);
                }
            });
        } else {
            for p in Panel::ALL {
                ui.horizontal(|ui| draw(self, ui, p));
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui, panel: Panel, bounds: egui::Rect, tr: &I18n, narrow: bool) {
        ui.horizontal(|ui| {
            let (r, response) = ui.allocate_exact_size(
                egui::vec2((ui.available_width() - 28.).max(120.), 28.),
                egui::Sense::click_and_drag(),
            );
            ui.painter().text(
                r.left_center() + egui::vec2(26., 0.),
                egui::Align2::LEFT_CENTER,
                tr.t(panel.key()),
                egui::FontId::proportional(15.),
                ui.visuals().text_color(),
            );
            for x in [8., 14.] {
                for y in [-5., 0., 5.] {
                    ui.painter().circle_filled(r.left_center() + egui::vec2(x, y), 1., ui.visuals().weak_text_color());
                }
            }
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr.t(panel.key())));
            if response.has_focus() {
                ui.painter().rect_stroke(r, 4., ui.visuals().selection.stroke, egui::StrokeKind::Inside);
            }

            let pointer = ui.input(|i| i.pointer.interact_pos());
            let grip = pointer.is_some_and(|p| p.x < r.left() + 24.);
            if self.focus == Some(panel) {
                response.request_focus();
                self.focus = None;
            }
            if response.clicked() && !self.suppress_click {
                response.request_focus();
                if !grip {
                    self.close(panel);
                }
            }
            if response.double_clicked() && grip && !narrow {
                self.restore(panel, bounds, tr);
            }
            if !narrow && response.is_pointer_button_down_on() && self.drag.is_none() && !self.drag_cancelled {
                if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                    response.request_focus();
                    self.drag = Some(Drag {
                        panel,
                        origin: self.positions.get(&panel).copied().unwrap_or(r.min),
                        press,
                        started: false,
                    });
                }
            }
            if response.has_focus() && !narrow {
                ui.input_mut(|i| {
                    if i.modifiers.alt {
                        let modifiers = i.modifiers;
                        let step = if modifiers.shift { 64. } else { 16. };
                        for (key, d) in [
                            (Key::ArrowLeft, egui::vec2(-step, 0.)),
                            (Key::ArrowRight, egui::vec2(step, 0.)),
                            (Key::ArrowUp, egui::vec2(0., -step)),
                            (Key::ArrowDown, egui::vec2(0., step)),
                        ] {
                            if i.consume_key(modifiers, key) {
                                self.move_by(panel, d, bounds, tr);
                            }
                        }
                        if i.consume_key(modifiers, Key::Home) {
                            self.restore(panel, bounds, tr);
                        }
                    }
                });
            }
            if response.has_focus()
                && self.drag.is_none()
                && ui.ctx().memory(|m| m.top_modal_layer().is_none())
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.close(panel);
            }
            response.on_hover_text(tr.t("panel.shortcutsTip")).on_hover_cursor(egui::CursorIcon::Grab);
            if ui.small_button("×").on_hover_text(tr.t("common.close")).clicked() {
                self.close(panel);
            }
        });
    }
    pub fn windows(&mut self, ctx: &egui::Context, tr: &I18n, mut contents: impl FnMut(Panel, &mut egui::Ui)) {
        let bounds = ctx.viewport_rect();
        let narrow = bounds.width() <= 760.;
        let restore_scroll = self.narrow.is_some_and(|old| old != narrow);
        self.narrow = Some(narrow);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.drag_cancelled = false;
        }
        if !ctx.input(|i| i.pointer.primary_down() || i.pointer.any_released()) {
            if let Some(panel) = self.deferred_focus.take() {
                self.focus = Some(panel);
            }
        }
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.suppress_click = false;
        }
        if let Some(mut drag) = self.drag.take() {
            let (pointer, down, gone, escape) = ctx.input_mut(|i| {
                (
                    i.pointer.interact_pos(),
                    i.pointer.primary_down(),
                    i.raw.events.iter().any(|e| matches!(e, egui::Event::PointerGone)),
                    drag.started && i.consume_key(Modifiers::NONE, Key::Escape),
                )
            });
            if escape || gone {
                self.positions.insert(drag.panel, drag.origin);
                self.drag_cancelled = true;
                self.suppress_click = true;
                self.focus = Some(drag.panel);
                self.deferred_focus = Some(drag.panel);
            } else if let Some(pointer) = pointer {
                let delta = pointer - drag.press;
                drag.started |= delta.length() >= 4.;
                if drag.started {
                    let p = Self::clamp(bounds, *self.widths.get(&drag.panel).unwrap_or(&420.), drag.origin + delta);
                    self.positions.insert(drag.panel, p);
                    if !down {
                        self.moved.insert(drag.panel, p);
                        self.suppress_click = true;
                        self.deferred_focus = Some(drag.panel);
                    }
                }
                if down {
                    self.drag = Some(drag);
                }
            }
        }
        let visible = if narrow { self.open.last().copied().into_iter().collect() } else { self.open.clone() };
        for panel in visible {
            let position = self
                .moved
                .get(&panel)
                .or_else(|| self.positions.get(&panel))
                .copied()
                .unwrap_or_else(|| self.default_position(bounds, panel));
            // While dragging, live placement takes precedence over the saved user position.
            let position = if self.drag.as_ref().is_some_and(|d| d.panel == panel) {
                self.positions.get(&panel).copied().unwrap_or(position)
            } else {
                position
            };
            let width = *self.widths.get(&panel).unwrap_or(&420.);
            let position = Self::clamp(bounds, width, position);
            let bottom = if narrow { self.dock_top.min(bounds.bottom() - 8.) } else { bounds.bottom() };
            let sheet_height = (bounds.height() * 0.55).min(bottom - bounds.top() - 8.);
            let position = if narrow {
                egui::pos2(bounds.left() + 8., (bottom - sheet_height).max(bounds.top() + 8.))
            } else {
                position
            };
            if !narrow {
                self.positions.insert(panel, position);
            }
            let window = egui::Window::new(tr.t(panel.key()))
                .id(egui::Id::new((if narrow { "palette-sheet" } else { "palette" }, panel.key())))
                .title_bar(false)
                .collapsible(false)
                .movable(false)
                .fixed_pos(position)
                .default_width(if narrow { bounds.width() - 32. } else { 420. })
                .default_height(500.)
                .resizable(!narrow)
                .min_width(260.);
            let window =
                if narrow { window.fixed_size(egui::vec2(bounds.width() - 16., sheet_height - 8.)) } else { window };
            if let Some(output) = window.show(ctx, |ui| {
                self.header(ui, panel, bounds, tr, narrow);
                if narrow && self.open.len() > 1 {
                    ui.label(tr.t("panel.openPalettes"));
                    egui::ComboBox::from_id_salt("palette-switcher").selected_text(tr.t(panel.key())).show_ui(
                        ui,
                        |ui| {
                            for other in self.open.clone() {
                                if ui.selectable_label(other == panel, tr.t(other.key())).clicked() {
                                    self.show(other);
                                }
                            }
                        },
                    );
                }
                let mut scroll = egui::ScrollArea::vertical().id_salt(("palette-scroll", panel.key()));
                if restore_scroll {
                    scroll = scroll.vertical_scroll_offset(*self.scroll.get(&panel).unwrap_or(&0.));
                }
                let scroll = scroll.max_height((bottom - position.y - 60.).max(100.)).auto_shrink([false, false]).show(
                    ui,
                    |ui| {
                        ui.weak(tr.t(&format!("{}Hint", panel.key())));
                        contents(panel, ui);
                        if !self.announcement.is_empty() {
                            ui.weak(&self.announcement);
                        }
                    },
                );
                self.scroll.insert(panel, scroll.state.offset.y);
                let focus = ctx
                    .memory(|m| m.focused())
                    .and_then(|id| ctx.read_response(id))
                    .is_some_and(|r| r.layer_id == ui.layer_id());
                if focus
                    && ctx.memory(|m| m.top_modal_layer().is_none())
                    && self.drag.is_none()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                {
                    self.close(panel);
                }
            }) {
                if !narrow {
                    self.widths.insert(panel, output.response.rect.width());
                }
                let layer = output.response.layer_id;
                let press = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
                let clicked = press.is_some_and(|p| ctx.layer_id_at(p) == Some(layer));
                let focused = ctx
                    .memory(|m| m.focused())
                    .and_then(|id| ctx.read_response(id))
                    .is_some_and(|r| r.layer_id == layer);
                if self.open.contains(&panel) && (clicked || focused) {
                    ctx.move_to_top(layer);
                    if self.open.last() != Some(&panel) {
                        self.open.retain(|p| *p != panel);
                        self.open.push(panel);
                    }
                }
                if self.front == Some(panel) {
                    ctx.move_to_top(layer);
                    self.front = None;
                }
            }
        }
        let next = self.snapshot();
        if next != self.saved {
            if let Some(path) = &self.path {
                let _ = crate::areas::project::files::write_json(path, &next);
            }
            self.saved = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bounds() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))
    }
    #[test]
    fn palette_open_order_positions_and_close_are_independent_and_layout_round_trips() {
        let mut p = Palettes::default();
        p.show(Panel::Wheels);
        p.show(Panel::Project);
        p.move_by(Panel::Geometry, egui::vec2(-100., 64.), bounds(), &I18n::new("en"));
        let position = p.moved[&Panel::Geometry];
        p.close(Panel::Wheels);
        assert_eq!(p.open, vec![Panel::Geometry, Panel::Project]);
        p.show(Panel::Wheels);
        assert_eq!(p.open.last(), Some(&Panel::Wheels));
        assert_eq!(p.moved[&Panel::Geometry], position);
        let snapshot = p.snapshot();
        let mut restored = Palettes::default();
        restored.apply(&snapshot);
        assert_eq!(restored.snapshot(), snapshot);
        restored.restore(Panel::Geometry, bounds(), &I18n::new("en"));
        assert!(!restored.moved.contains_key(&Panel::Geometry));
        restored.apply(&json!({"open":["unknown","panel-project","panel-project"],"positions":{"panel-project":{"x":"bad","y":5}}}));
        assert_eq!(restored.open, vec![Panel::Project]);
        assert!(restored.moved.is_empty());
    }
    fn frame(ctx: &egui::Context, p: &mut Palettes, size: egui::Vec2, events: Vec<egui::Event>) -> egui::FullOutput {
        let modifiers = events
            .iter()
            .find_map(|e| if let egui::Event::Key { modifiers, .. } = e { Some(*modifiers) } else { None })
            .unwrap_or_default();
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                modifiers,
                ..Default::default()
            },
            |_ui| {
                p.windows(ctx, &I18n::new("en"), |panel, ui| {
                    ui.label(format!("Unique contents {}", panel.key()));
                    for n in 0..70 {
                        ui.label(format!("Row {n}"));
                    }
                })
            },
        )
    }
    #[test]
    fn narrow_palette_selection_preserves_the_wide_layout_and_scroll() {
        let ctx = egui::Context::default();
        let mut p = Palettes::default();
        p.show(Panel::Tubes);
        p.move_by(Panel::Geometry, egui::vec2(-200., 16.), bounds(), &I18n::new("en"));
        frame(&ctx, &mut p, egui::vec2(1400., 900.), vec![]);
        let wide = p.positions.clone();
        p.scroll.insert(Panel::Tubes, 64.);
        let mut output = frame(&ctx, &mut p, egui::vec2(650., 900.), vec![]);
        for _ in 0..3 {
            output = frame(&ctx, &mut p, egui::vec2(650., 900.), vec![]);
        }
        assert_eq!(p.positions, wide);
        assert_eq!(p.open, vec![Panel::Geometry, Panel::Tubes]);
        let text = output
            .shapes
            .iter()
            .filter_map(|s| if let egui::epaint::Shape::Text(t) = &s.shape { Some(t.galley.text()) } else { None })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains(&I18n::new("en").t("panel.tubes")));
        assert!(!text.contains("Unique contents panel.geometry"));
        assert!(p.scroll[&Panel::Tubes] > 0.);
    }
    #[test]
    fn header_keyboard_move_reset_and_escape_during_drag_follow_studio() {
        let ctx = egui::Context::default();
        let mut p = Palettes::default();
        p.show(Panel::Geometry);
        let size = egui::vec2(1400., 900.);
        frame(&ctx, &mut p, size, vec![]);
        frame(&ctx, &mut p, size, vec![]);
        let origin = p.positions[&Panel::Geometry];
        let key =
            |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        frame(&ctx, &mut p, size, vec![key(Key::ArrowLeft, Modifiers::ALT)]);
        assert_eq!(p.positions[&Panel::Geometry].x, origin.x - 16.);
        frame(&ctx, &mut p, size, vec![key(Key::ArrowDown, Modifiers::ALT | Modifiers::SHIFT)]);
        assert_eq!(p.positions[&Panel::Geometry].y, origin.y + 64.);
        let output = frame(&ctx, &mut p, size, vec![key(Key::Home, Modifiers::ALT)]);
        assert!(!p.moved.contains_key(&Panel::Geometry));
        let origin = p.positions[&Panel::Geometry];
        let press = output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::epaint::Shape::Text(t) = &s.shape {
                    (t.galley.text() == I18n::new("en").t("panel.geometry"))
                        .then(|| t.pos + egui::vec2(-16., t.galley.size().y / 2.))
                } else {
                    None
                }
            })
            .unwrap();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut p, size, vec![egui::Event::PointerMoved(press), button(press, true)]);
        frame(&ctx, &mut p, size, vec![egui::Event::PointerMoved(press + egui::vec2(-80., 40.))]);
        frame(&ctx, &mut p, size, vec![]);
        assert_ne!(p.positions[&Panel::Geometry], origin);
        frame(&ctx, &mut p, size, vec![key(Key::Escape, Modifiers::NONE)]);
        assert_eq!(p.positions[&Panel::Geometry], origin);
        assert!(p.open.contains(&Panel::Geometry));
        frame(
            &ctx,
            &mut p,
            size,
            vec![
                button(press, false),
                egui::Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        frame(&ctx, &mut p, size, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(
            p.open.is_empty(),
            "Focus {:?}, Drag {}, Cancelled {}, Suppressed {}",
            ctx.memory(|m| m.focused()),
            p.drag.is_some(),
            p.drag_cancelled,
            p.suppress_click
        );
    }
    #[test]
    fn session_layout_survives_a_reload_and_malformed_storage_is_ignored() {
        let root = std::env::temp_dir().join(format!("bikecraft-shell-layout-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("palettes.json");
        let ctx = egui::Context::default();
        let mut p = Palettes::load(Some(path.clone()));
        p.show(Panel::Wheels);
        frame(&ctx, &mut p, egui::vec2(1400., 900.), vec![]);
        let restored = Palettes::load(Some(path.clone()));
        assert_eq!(restored.snapshot(), p.snapshot());
        std::fs::write(&path, "broken JSON").unwrap();
        assert_eq!(Palettes::load(Some(path)).open, vec![Panel::Geometry]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
