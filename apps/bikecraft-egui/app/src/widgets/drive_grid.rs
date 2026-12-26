//! A fixed tooth ruler. It previews gestures and returns one edit on release.

use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Align2, CursorIcon, Id, Key, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui};

use crate::i18n::Lang;

pub(super) const MIN_TEETH: u64 = 8;
pub(super) const MAX_TEETH: u64 = 100;
const CELL: f32 = 24.0;
const CHIP: f32 = 23.0;
const PAD: f32 = 12.0;
const REMOVE_DISTANCE: f32 = 56.0;
const EDGE: f32 = 40.0;

#[derive(Clone, Copy)]
pub(super) enum Edit {
    Select(usize),
    Move(usize, u64),
    Remove(usize),
    Add(u64),
    Preset(usize),
    Clear,
    UndoClear,
    Undo,
    Redo,
    Cancel,
}

impl Edit {
    // The form's action channel accepts keys and dispatches them after drawing.
    pub fn encode(self) -> String {
        match self {
            Self::Select(i) => format!("select/{i}"),
            Self::Move(i, to) => format!("move/{i}/{to}"),
            Self::Remove(i) => format!("remove/{i}"),
            Self::Add(n) => format!("add/{n}"),
            Self::Preset(i) => format!("preset/{i}"),
            Self::Clear => "clear".into(),
            Self::UndoClear => "undo-clear".into(),
            Self::Undo => "undo".into(),
            Self::Redo => "redo".into(),
            Self::Cancel => "cancel".into(),
        }
    }

    pub fn decode(key: &str) -> Option<Self> {
        let (kind, args) = key.split_once('/').unwrap_or((key, ""));
        Some(match kind {
            "select" => Self::Select(args.parse().ok()?),
            "move" => {
                let (i, to) = args.split_once('/')?;
                Self::Move(i.parse().ok()?, to.parse().ok()?)
            }
            "remove" => Self::Remove(args.parse().ok()?),
            "add" => Self::Add(args.parse().ok()?),
            "preset" => Self::Preset(args.parse().ok()?),
            "clear" => Self::Clear,
            "undo-clear" => Self::UndoClear,
            "undo" => Self::Undo,
            "redo" => Self::Redo,
            "cancel" => Self::Cancel,
            _ => return None,
        })
    }
}

pub(super) struct Grid<'a> {
    pub id: Id,
    pub revision: &'a str,
    pub lang: Lang,
    pub name: &'static str,
    pub counts: &'a [u64],
    pub selected: usize,
    pub cleared: bool,
    pub limit: usize,
    pub home: u64,
    pub placeholder: u64,
    pub presets: &'a [(&'static str, &'static [u64])],
}

#[derive(Clone, Default)]
struct State {
    revision: String,
    offset: Option<f32>,
    place: Option<u64>,
    focus_after_edit: Option<u64>,
    drag: Option<Id>,
    cleared: bool,
}

#[derive(Clone, Copy)]
enum Drop {
    Cell(u64),
    Remove,
    Cancel,
}

fn left(n: u64) -> f32 {
    PAD + (n.clamp(MIN_TEETH, MAX_TEETH) - MIN_TEETH) as f32 * CELL
}

fn tooth(x: f32) -> u64 {
    (((x - PAD) / CELL).floor() as i64 + MIN_TEETH as i64).clamp(MIN_TEETH as i64, MAX_TEETH as i64) as u64
}

// drivetrain-grid-model.js: nearestFree gives the higher cell priority on ties.
fn nearest_free(rows: &[u64], wanted: u64) -> u64 {
    (0..=MAX_TEETH)
        .flat_map(|d| [wanted + d, wanted.saturating_sub(d)])
        .find(|n| (MIN_TEETH..=MAX_TEETH).contains(n) && !rows.contains(n))
        .unwrap_or(wanted)
}

pub(super) fn status(ui: &mut Ui, message: Option<&str>, error: Option<&str>) {
    // Keep a live region mounted so AccessKit can announce changed text.
    let response =
        ui.label(egui::RichText::new(message.filter(|_| error.is_none()).unwrap_or(" ")).color(theme::tokens(ui.ctx()).text_dim));
    // The panel's refusal is announced by the app itself: not a second time here.
    let announcement = message.filter(|_| error.is_none()).unwrap_or("");
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::Role::Status);
        node.set_label(announcement);
        node.clear_value();
        node.set_live(egui::accesskit::Live::Polite);
        node.set_live_atomic();
    });
    #[cfg(target_family = "wasm")]
    web_announce(announcement);
}

#[cfg(target_family = "wasm")]
fn web_announce(announcement: &str) {
    // The browser's canvas does not export the native AccessKit tree.
    const ID: &str = "bikecraft-drivetrain-status";
    let Some(document) = web_sys::window().and_then(|window| window.document()) else { return };
    let status = document.get_element_by_id(ID).or_else(|| {
        let node = document.create_element("div").ok()?;
        node.set_id(ID);
        node.set_attribute("role", "status").ok()?;
        node.set_attribute("aria-live", "polite").ok()?;
        node.set_attribute("aria-atomic", "true").ok()?;
        node.set_attribute("style", "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);").ok()?;
        document.body()?.append_child(&node).ok()?;
        Some(node)
    });
    if let Some(status) = status {
        if status.text_content().as_deref() != Some(announcement) {
            status.set_text_content(Some(announcement));
        }
    }
}

impl Grid<'_> {
    fn key(&self, suffix: &str) -> String {
        format!("driveGrid.{}.{suffix}", self.name)
    }

    fn rows(&self) -> &[u64] {
        if self.cleared {
            &[]
        } else {
            self.counts
        }
    }

    pub fn show(&self, ui: &mut Ui) -> Option<Edit> {
        let mut state = ui.ctx().data_mut(|data| data.get_temp::<State>(self.id)).unwrap_or_default();
        let initial = state.revision.is_empty() || state.cleared != self.cleared;
        let width = ui.available_width();
        let rows = self.rows();
        let mut focus = None;
        if state.revision != self.revision || initial {
            state.place = None;
            state.drag = None;
            if let Some(n) = state.focus_after_edit.take().and_then(|wanted| rows.iter().copied().min_by_key(|n| n.abs_diff(wanted))) {
                state.offset = Some(left(n) - width * 0.5);
                focus = Some(n);
            } else if initial {
                let first = rows.iter().copied().min().unwrap_or(self.home);
                state.offset = Some(left(first) - 2.0 * CELL);
            }
            self.revision.clone_into(&mut state.revision);
            state.cleared = self.cleared;
        }
        let lang = self.lang;
        let can_add = rows.len() < self.limit;
        let mut edit = None;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.strong(lang.t(if self.name == "cog" { "drive.cassette" } else { "driveGrid.ring.title" }));
            if !rows.is_empty() {
                let mut ordered = rows.to_vec();
                ordered.sort_unstable();
                let count = rows.len().to_string();
                let summary = if self.name == "ring" {
                    let teeth = ordered.iter().rev().map(u64::to_string).collect::<Vec<_>>().join("/");
                    lang.f(&self.key("count"), &[("count", &count), ("teeth", &teeth)])
                } else {
                    lang.f(
                        &self.key("count"),
                        &[("count", &count), ("first", &ordered[0].to_string()), ("last", &ordered[ordered.len() - 1].to_string())],
                    )
                };
                ui.label(egui::RichText::new(summary).color(theme::tokens(ui.ctx()).text_dim));
            }
        });
        let source = ui
            .horizontal_wrapped(|ui| {
                let source =
                    ui.add_enabled(can_add, egui::Button::new(format!("+ {}", lang.t(&self.key("source")))).sense(Sense::click_and_drag()));
                if source.clicked() {
                    let n = nearest_free(rows, self.placeholder);
                    state.place = Some(n);
                    state.offset = Some(left(n) - width * 0.5);
                }
                if source.drag_started_by(PointerButton::Primary) {
                    state.drag = Some(source.id);
                }
                let source = source
                    .on_hover_text(lang.t(&self.key("sourceHelp")))
                    .on_disabled_hover_text(lang.f(&self.key("limit"), &[("max", &self.limit.to_string())]));
                let presets_label = lang.t(&self.key("presets"));
                let presets = egui::ComboBox::from_id_salt(self.id.with("presets")).selected_text(presets_label);
                let presets = bikecraft_ui_kit::widgets::drop_down(ui, presets, None, &mut |ui, _| {
                    for (i, (name, _)) in self.presets.iter().enumerate() {
                        let row = ui.selectable_label(false, lang.t(&self.key(&format!("preset.{name}"))));
                        bikecraft_ui_kit::widgets::list_row(&row, false);
                        if row.clicked() {
                            edit = Some(Edit::Preset(i));
                        }
                    }
                });
                ui.ctx().accesskit_node_builder(presets.response.id, |node| node.set_label(presets_label));
                if self.cleared {
                    if ui.button(lang.t("driveGrid.undoReset")).clicked() {
                        edit = Some(Edit::UndoClear);
                    }
                } else {
                    if ui.button(lang.t(&self.key("reset"))).clicked() {
                        edit = Some(Edit::Clear);
                    }
                    let remove = ui.add_enabled(rows.len() > 1, egui::Button::new(lang.t("driveGrid.remove")));
                    if remove.clicked() {
                        edit = Some(Edit::Remove(self.selected));
                    }
                    if let Some(n) = rows.get(self.selected) {
                        remove
                            .on_hover_text(lang.f(&self.key("removeSelected"), &[("count", &n.to_string())]))
                            .on_disabled_hover_text(lang.t(&self.key("minimum")));
                    }
                }
                source
            })
            .inner;
        if let Some(n) = state.place.as_mut() {
            ui.horizontal_wrapped(|ui| {
                let label = ui.label(lang.t(&self.key("placeLabel")));
                if ui.add(egui::DragValue::new(n).range(MIN_TEETH..=MAX_TEETH)).labelled_by(label.id).changed() {
                    state.offset = Some(left(*n) - width * 0.5);
                }
                let free = !rows.contains(n);
                if ui.add_enabled(free, egui::Button::new(lang.t("driveGrid.place"))).clicked() {
                    edit = Some(Edit::Add(*n));
                }
                if ui.button(lang.t("driveGrid.cancel")).clicked() {
                    edit = Some(Edit::Cancel);
                }
                ui.label(lang.f(if free { "driveGrid.free" } else { "driveGrid.occupied" }, &[("count", &n.to_string())]));
            });
        }
        let mut area = egui::ScrollArea::horizontal()
            .id_salt(self.id)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .scroll_source(egui::scroll_area::ScrollSource::SCROLL_BAR | egui::scroll_area::ScrollSource::MOUSE_WHEEL);
        if let Some(offset) = state.offset.take() {
            area = area.horizontal_scroll_offset(offset.max(0.0));
        }
        let track = area.show_viewport(ui, |ui, viewport| {
            self.track(ui, viewport, &source, &mut state, focus, &mut edit);
        });
        ui.add_enabled_ui(state.drag.is_none(), |ui| {
            self.navigation(ui, track.state.clamped_offset().x, track.inner_rect.width(), &mut state);
        });
        if self.cleared {
            ui.label(lang.t(&self.key("clearedNote")));
        }
        if let Some(command) = edit {
            state.focus_after_edit = match command {
                Edit::Move(_, n) | Edit::Add(n) => Some(n),
                Edit::Remove(i) if i == self.selected => rows.get(i + 1).or_else(|| rows.get(i.saturating_sub(1))).copied(),
                Edit::Remove(_) | Edit::Undo | Edit::Redo => rows.get(self.selected).copied(),
                _ => None,
            };
            state.place = None;
        }
        ui.ctx().data_mut(|data| data.insert_temp(self.id, state));
        edit
    }

    fn navigation(&self, ui: &mut Ui, offset: f32, width: f32, state: &mut State) {
        let before = self.rows().iter().copied().filter(|n| left(*n) + CELL <= offset).max();
        let after = self.rows().iter().copied().filter(|n| left(*n) >= offset + width).min();
        let full_width = left(MAX_TEETH) + CELL + PAD;
        ui.horizontal_wrapped(|ui| {
            for (button, key, enabled, next) in [
                ("‹", "driveGrid.scrollLeft", offset > 0.5, offset - width * 0.7),
                ("›", "driveGrid.scrollRight", offset + width < full_width - 0.5, offset + width * 0.7),
            ] {
                let response = ui.add_enabled(enabled, egui::Button::new(button));
                if response.clicked() {
                    state.offset = Some(next.clamp(0.0, (full_width - width).max(0.0)));
                }
                let label = self.lang.t(key);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
                response.on_hover_text(label);
            }
            for (n, key, arrow) in [(before, "driveGrid.offLeft", "‹"), (after, "driveGrid.offRight", "›")] {
                if let Some(n) = n {
                    let label = self.lang.f(key, &[("count", &n.to_string())]);
                    let response = ui.button(format!("{arrow} {n}"));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                    if response.on_hover_text(label).clicked() {
                        state.offset = Some(left(n) - width * 0.5);
                    }
                }
            }
        });
    }

    fn track(&self, ui: &mut Ui, viewport: Rect, source: &Response, state: &mut State, focus: Option<u64>, edit: &mut Option<Edit>) {
        let rows = self.rows();
        let lanes = rows.iter().map(|n| rows.iter().filter(|m| *m == n).count()).max().unwrap_or(1);
        let full_width = left(MAX_TEETH) + CELL + PAD;
        let (ruler, _) = ui.allocate_exact_size(vec2(full_width, 32.0 + lanes as f32 * CHIP), Sense::hover());
        let visible = ruler.intersect(ui.clip_rect());
        let tokens = theme::tokens(ui.ctx());
        let painter = ui.painter();
        painter.rect_filled(ruler, 4.0, tokens.field);
        let baseline = ruler.bottom() - 20.0;
        painter.hline(ruler.x_range(), baseline, Stroke::new(1.0, tokens.border));
        for n in MIN_TEETH..=MAX_TEETH {
            let x = ruler.left() + left(n) + CELL * 0.5;
            if x < visible.left() - CELL || x > visible.right() + CELL {
                continue;
            }
            let boundary = x - CELL * 0.5;
            painter.vline(boundary, ruler.y_range(), Stroke::new(1.0, tokens.border));
            let major = n % 5 == 0 || n == MIN_TEETH;
            painter.line_segment([pos2(x, baseline), pos2(x, baseline - if major { 7.0 } else { 4.0 })], Stroke::new(1.0, tokens.text_dim));
            if major {
                painter.text(pos2(x, baseline + 3.0), Align2::CENTER_TOP, n, theme::font(size::FONT_SMALL), tokens.text_dim);
            }
        }
        let placement = ui.interact(ruler, self.id.with("place"), if state.place.is_some() { Sense::click() } else { Sense::hover() });
        let mut gesture = self.drag(source, state, visible, ruler, None);
        for (i, &n) in rows.iter().enumerate() {
            let lane = rows[..i].iter().filter(|&&m| m == n).count();
            let id = self.id.with(("chip", n, lane));
            let bounds = Rect::from_min_size(
                pos2(ruler.left() + left(n) + 1.0, ruler.top() + 3.0 + lane as f32 * CHIP),
                vec2(CELL - 2.0, CHIP - 1.0),
            );
            if !bounds.intersects(visible) && state.drag != Some(id) {
                continue;
            }
            let response = ui.interact(bounds, id, Sense::click_and_drag());
            let selected = i == self.selected;
            let name = self.lang.f(&self.key("chip"), &[("count", &n.to_string())]);
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &name));
            ui.ctx().accesskit_node_builder(id, |node| node.set_description(self.lang.t("p3.grid_hint")));
            if focus == Some(n) && lane == 0 {
                response.request_focus();
            }
            let fill = if selected {
                tokens.accent
            } else if response.hovered() {
                tokens.hover
            } else {
                tokens.panel
            };
            let ink = if selected { tokens.on_accent } else { tokens.text };
            ui.painter().rect_filled(bounds, 4.0, fill);
            ui.painter().rect_stroke(bounds, 4.0, Stroke::new(1.0, tokens.control_border), StrokeKind::Inside);
            if response.has_focus() {
                ui.painter().rect_stroke(bounds.expand(1.0), 4.0, Stroke::new(1.5, tokens.accent), StrokeKind::Outside);
            }
            ui.painter().text(bounds.center(), Align2::CENTER_CENTER, n, theme::font_medium(size::FONT_SMALL), ink);
            if response.clicked() {
                *edit = Some(Edit::Select(i));
            }
            if response.has_focus() {
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        id,
                        egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() },
                    )
                });
                if state.drag.is_none() {
                    *edit = self.keyboard(ui, i, n).or(edit.take());
                }
            }
            if response.drag_started_by(PointerButton::Primary) {
                state.drag = Some(id);
            }
            gesture = self.drag(&response, state, visible, ruler, Some(i)).or(gesture);
            response.on_hover_text(name).on_hover_cursor(CursorIcon::Grab);
        }

        if let Some((from, pos, target, released)) = gesture {
            if released {
                *edit = Some(match target {
                    Drop::Cell(n) => from.map_or(Edit::Add(n), |i| Edit::Move(i, n)),
                    Drop::Remove => Edit::Remove(from.expect("only chips can be removed")),
                    Drop::Cancel => Edit::Cancel,
                });
                state.drag = None;
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                let label = match target {
                    Drop::Cell(n) => {
                        self.cursor(ui, ruler, n, rows.iter().enumerate().any(|(i, m)| Some(i) != from && *m == n));
                        n.to_string()
                    }
                    Drop::Remove => self.lang.t("driveGrid.dropRemove").into(),
                    Drop::Cancel => from.map_or_else(|| self.lang.t(&self.key("source")).into(), |i| rows[i].to_string()),
                };
                let delta =
                    if pos.x < visible.left() + EDGE { pos.x - visible.left() - EDGE } else { (pos.x - visible.right() + EDGE).max(0.0) };
                if delta != 0.0 && matches!(target, Drop::Cell(_)) {
                    state.offset =
                        Some((viewport.min.x + (delta / 4.0).clamp(-18.0, 18.0)).clamp(0.0, (full_width - viewport.width()).max(0.0)));
                    ui.ctx().request_repaint();
                }
                let overlay = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, self.id.with("preview")));
                let font = theme::font_medium(size::FONT_SMALL);
                let text = overlay.layout_no_wrap(label, font, tokens.on_accent);
                let rect = Rect::from_center_size(pos - vec2(0.0, 20.0), text.size() + vec2(14.0, 8.0));
                overlay.rect_filled(rect, 4.0, if matches!(target, Drop::Remove) { tokens.error } else { tokens.accent });
                overlay.galley(rect.center() - text.size() * 0.5, text, tokens.on_accent);
            }
        } else if let Some(n) = state.place {
            self.cursor(ui, ruler, n, rows.contains(&n));
            if let Some(pos) = placement.interact_pointer_pos().filter(|_| placement.clicked()) {
                *edit = Some(Edit::Add(tooth(pos.x - ruler.left())));
            }
        }
        if !ui.input(|input| input.pointer.primary_down()) {
            state.drag = None;
        }
    }

    fn drag(
        &self,
        response: &Response,
        state: &State,
        view: Rect,
        ruler: Rect,
        from: Option<usize>,
    ) -> Option<(Option<usize>, Pos2, Drop, bool)> {
        let released = response.drag_stopped_by(PointerButton::Primary);
        if state.drag != Some(response.id)
            || !(released || response.dragged_by(PointerButton::Primary))
            || !response.ctx.input(|input| input.focused)
        {
            return None;
        }
        let pos = response.interact_pointer_pos()?;
        let outside = pos.y < view.top() - REMOVE_DISTANCE || pos.y > view.bottom() + REMOVE_DISTANCE;
        let target = if outside && from.is_some() {
            Drop::Remove
        } else if outside || pos.x < view.left() - CELL || pos.x > view.right() + CELL {
            Drop::Cancel
        } else {
            Drop::Cell(tooth(pos.x.clamp(view.left(), view.right() - 1.0) - ruler.left()))
        };
        Some((from, pos, target, released))
    }

    fn cursor(&self, ui: &Ui, ruler: Rect, n: u64, occupied: bool) {
        let tokens = theme::tokens(ui.ctx());
        let x = ruler.left() + left(n);
        let rect = Rect::from_min_size(pos2(x, ruler.top()), vec2(CELL, ruler.height()));
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(2.0, if occupied { tokens.error } else { tokens.accent }), StrokeKind::Inside);
    }

    fn keyboard(&self, ui: &Ui, i: usize, n: u64) -> Option<Edit> {
        ui.input_mut(|input| {
            // The shell leaves undo shortcuts to the focused control.
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
                return Some(Edit::Redo);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Z) {
                return Some(Edit::Undo);
            }
            for (modifiers, step) in [(Modifiers::SHIFT, 5), (Modifiers::NONE, 1)] {
                if input.consume_key(modifiers, Key::ArrowLeft) || input.consume_key(modifiers, Key::ArrowDown) {
                    return Some(Edit::Move(i, n.saturating_sub(step).max(MIN_TEETH)));
                }
                if input.consume_key(modifiers, Key::ArrowRight) || input.consume_key(modifiers, Key::ArrowUp) {
                    return Some(Edit::Move(i, (n + step).min(MAX_TEETH)));
                }
            }
            if input.consume_key(Modifiers::NONE, Key::Delete) || input.consume_key(Modifiers::NONE, Key::Backspace) {
                return Some(Edit::Remove(i));
            }
            None
        })
    }
}
