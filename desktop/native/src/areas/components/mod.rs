//! Area 2: mounted components and rider. Editors share the Rust core and Studio catalogue.
mod brakes;
mod cockpit;
mod controls;
mod picking;
mod seating;
mod wheels;

use crate::area::{Area, Bar, CanvasView, Cx, Panel, Request};
use eframe::egui;

#[derive(Default)]
struct Components {
    wheels: wheels::Wheels,
    cockpit: cockpit::Cockpit,
    seating: seating::Seating,
    brakes: brakes::Brakes,
    open: bool,
    preview_checked: bool,
    hit_revision: Option<u64>,
    hits: Vec<picking::Hit>,
    selected: Option<picking::Target>,
}
impl Area for Components {
    fn id(&self) -> &'static str {
        "components"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Wheels, Panel::Cockpit, Panel::Seating, Panel::Drivetrain]
    }
    fn panel(&mut self, panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        match panel {
            Panel::Wheels => self.wheels.panel(panel, ui, cx),
            Panel::Cockpit => self.cockpit.panel(panel, ui, cx),
            Panel::Seating => self.seating.panel(panel, ui, cx),
            Panel::Drivetrain => self.brakes.panel(panel, ui, cx),
            _ => {}
        }
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project && ui.button(cx.t("equipment.mounted")).clicked() {
            self.open = true;
        }
    }
    fn handle(&mut self, request: &Request, _: &mut Cx) -> bool {
        if let Request::Open(id) = request {
            if ["components", "wheels", "cockpit", "seating", "brakes"].contains(&id.as_str()) {
                self.open = true;
                return true;
            }
        }
        false
    }
    fn poll(&mut self, _: &mut Cx) {
        // An opt-in presentation hook, used with the standard screenshot hook.
        if !self.preview_checked {
            self.preview_checked = true;
            self.open |= std::env::var_os("BIKECRAFT_COMPONENTS_PREVIEW").is_some();
        }
    }
    fn project_replaced(&mut self, cx: &mut Cx) {
        self.selected = None;
        self.hit_revision = None;
        self.seating.project_replaced(cx);
        self.brakes.project_replaced(cx);
    }
    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if self.hit_revision != Some(cx.project.revision()) {
            self.hit_revision = Some(cx.project.revision());
            self.hits = picking::hits(cx.project.preview()["svg"].as_str().unwrap_or_default());
        }
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| canvas.rect.contains(*p));
        let hovered = pointer.and_then(|p| {
            self.hits
                .iter()
                .filter(|hit| hit.contains(canvas, p))
                .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
                .map(|h| h.target)
        });
        if let Some(target) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if ui.input(|i| i.pointer.primary_clicked()) {
                self.selected = Some(target);
                self.open = true;
                match target {
                    picking::Target::Wheel(side) => self.wheels.select(side),
                    picking::Target::Cockpit(part) => self.cockpit.select(part),
                    picking::Target::Seating(part) => self.seating.select(part),
                    picking::Target::Brake => {}
                }
            }
        }
        for hit in &self.hits {
            if Some(hit.target) == hovered || Some(hit.target) == self.selected {
                ui.painter().with_clip_rect(canvas.rect).rect_stroke(
                    hit.screen(canvas).expand(3.),
                    3.,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(40, 85, 217)),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let mut open = self.open;
        egui::Window::new(cx.t("equipment.mounted"))
            .id(egui::Id::new("components.window"))
            .open(&mut open)
            .default_pos([40., 70.])
            .default_size([1280., 700.])
            .show(cx.egui, |ui| {
                ui.columns(4, |columns| {
                    for (index, panel) in
                        [Panel::Wheels, Panel::Cockpit, Panel::Seating, Panel::Drivetrain].into_iter().enumerate()
                    {
                        columns[index].heading(cx.t(if index == 3 { "brake.panel" } else { panel.key() }));
                        egui::ScrollArea::vertical()
                            .id_salt(index)
                            .max_height(680.)
                            .show(&mut columns[index], |ui| self.panel(panel, ui, cx));
                    }
                });
            });
        self.open = open;
    }
}
pub fn areas() -> Vec<Box<dyn Area>> {
    vec![Box::new(Components::default())]
}
