//! Area 2: mounted components and rider, through the shared Rust core and Studio texts.
mod analysis_ui;
mod animation;
mod brakes;
mod cockpit;
mod controls;
mod drive_model;
mod drive_parts;
mod drivetrain;
mod fit;
mod fork_travel;
mod lean;
mod picking;
mod rider;
mod rider_mass;
mod rider_profile;
mod seating;
mod sizing;
mod steering;
mod study_ui;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
mod uci;
mod wheels;

use crate::area::{Area, Bar, CanvasView, Cx, Panel, Request};
use eframe::egui;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Wheels,
    Cockpit,
    Seating,
    Brakes,
}
impl Section {
    const ALL: [Self; 4] = [Self::Wheels, Self::Cockpit, Self::Seating, Self::Brakes];
    fn key(self) -> &'static str {
        match self {
            Self::Wheels => "panel.wheels",
            Self::Cockpit => "panel.cockpit",
            Self::Seating => "panel.seating",
            Self::Brakes => "brake.panel",
        }
    }
    fn request(id: &str) -> Option<Self> {
        match id {
            "components" | "wheels" => Some(Self::Wheels),
            "cockpit" | "hand-contact" => Some(Self::Cockpit),
            "seating" => Some(Self::Seating),
            "brakes" => Some(Self::Brakes),
            _ => None,
        }
    }
}

/// Studio gates the persisted special marker, rather than a name, preset or topology.
/// Material longtail projects deliberately retain all ordinary component tools.
fn ordinary_tools(document: &Value) -> bool {
    document.get("special_frame").is_none_or(Value::is_null)
}
fn ordinary_request(id: &str) -> bool {
    Section::request(id).is_some()
        || [
            "steering",
            "fork-travel",
            "fork-steering-envelope",
            "rider",
            "rider-profile",
            "rider-view",
            "fit",
            "uci",
            "lean",
        ]
        .contains(&id)
}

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
    focus: Option<Section>,
}
impl Components {
    fn selected_target(&self, section: Section) -> Option<picking::Target> {
        match section {
            Section::Wheels => Some(picking::Target::Wheel(self.wheels.selection())),
            Section::Cockpit => Some(picking::Target::Cockpit(self.cockpit.selection())),
            Section::Seating => Some(picking::Target::Seating(self.seating.selection())),
            Section::Brakes => None,
        }
    }
    fn section(&mut self, section: Section, ui: &mut egui::Ui, cx: &mut Cx) {
        let before = self.selected_target(section);
        match section {
            Section::Wheels => self.wheels.panel(Panel::Wheels, ui, cx),
            Section::Cockpit => self.cockpit.panel(Panel::Cockpit, ui, cx),
            Section::Seating => self.seating.panel(Panel::Seating, ui, cx),
            Section::Brakes => self.brakes.panel(Panel::Wheels, ui, cx),
        }
        let after = self.selected_target(section);
        if before != after {
            self.selected = after;
            self.focus = Some(section);
        }
    }
    fn preview(&mut self, name: &str) {
        self.open = true;
        match name {
            "fork" => self.cockpit.select("fork"),
            "headset" => self.cockpit.select("headset"),
            "handlebar" | "hand-contact" => self.cockpit.reveal_hand_contact(),
            "saddle" => self.seating.select("saddle"),
            "front-wheel" => self.wheels.select("front"),
            _ => {}
        }
    }
}
impl Area for Components {
    fn id(&self) -> &'static str {
        "components"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Wheels, Panel::Cockpit, Panel::Seating]
    }
    fn panel(&mut self, panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let available = ordinary_tools(cx.project.document());
        if !available {
            ui.weak(cx.t("special.catalog.active"));
        }
        ui.add_enabled_ui(available, |ui| match panel {
            Panel::Wheels => {
                self.section(Section::Wheels, ui, cx);
                self.section(Section::Brakes, ui, cx);
            }
            Panel::Cockpit => self.section(Section::Cockpit, ui, cx),
            Panel::Seating => self.section(Section::Seating, ui, cx),
            _ => {}
        });
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project {
            let button =
                ui.add_enabled(ordinary_tools(cx.project.document()), egui::Button::new(cx.t("equipment.mounted")));
            if button.clicked() {
                self.open = true;
            }
            if !ordinary_tools(cx.project.document()) {
                button.on_hover_text(cx.t("special.catalog.active"));
            }
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        // Group 4 — project-review fork axle destination.
        if let Request::OpenWith { id, payload } = request {
            if id == "component-focus" {
                if ordinary_tools(cx.project.document()) && payload["field"] == "fork_axle_diameter_mm" {
                    self.open = true;
                    self.focus = Some(Section::Cockpit);
                    self.cockpit.reveal_axle();
                }
                return true;
            }
        }

        let Request::Open(id) = request else { return false };
        if !ordinary_tools(cx.project.document()) && ordinary_request(id) {
            cx.fail(cx.t("special.catalog.active"));
            return true;
        }
        let Some(section) = Section::request(id) else { return false };
        self.focus = Some(section);
        self.open = true;
        if id == "hand-contact" {
            self.cockpit.reveal_hand_contact();
            self.selected = Some(picking::Target::Cockpit("handlebar"));
        }
        true
    }
    fn poll(&mut self, _: &mut Cx) {
        if !self.preview_checked {
            self.preview_checked = true;
            if let Ok(name) = std::env::var("BIKECRAFT_COMPONENTS_PREVIEW") {
                self.preview(&name);
            }
        }
    }
    fn project_replaced(&mut self, cx: &mut Cx) {
        self.selected = None;
        self.hit_revision = None;
        self.seating.project_replaced(cx);
        self.brakes.project_replaced(cx);
    }
    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if !ordinary_tools(cx.project.document()) {
            return;
        }
        if self.hit_revision != Some(canvas.source_revision) {
            self.hit_revision = Some(canvas.source_revision);
            self.hits = picking::hits(canvas.source_svg.as_ref());
        }
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| canvas.rect.contains(*p));
        let hovered = pointer.and_then(|p| {
            self.hits
                .iter()
                .filter(|hit| !matches!(hit.target, picking::Target::Drivetrain(_)) && hit.contains(canvas, p))
                .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
                .map(|h| h.target)
        });
        if let Some(target) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if ui.input(|i| i.pointer.primary_clicked()) {
                self.selected = Some(target);
                self.open = true;
                self.focus = Some(match target {
                    picking::Target::Wheel(side) => {
                        self.wheels.select(side);
                        Section::Wheels
                    }
                    picking::Target::Cockpit(part) => {
                        self.cockpit.select(part);
                        Section::Cockpit
                    }
                    picking::Target::Seating(part) => {
                        self.seating.select(part);
                        Section::Seating
                    }
                    picking::Target::Brake => Section::Brakes,
                    picking::Target::Drivetrain(_) => unreachable!(),
                });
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
        let available = ordinary_tools(cx.project.document());
        egui::Window::new(cx.t("equipment.mounted"))
            .id(egui::Id::new("components.window"))
            .open(&mut open)
            .default_pos([30., 70.])
            .default_size([1300., 700.])
            .show(cx.egui, |ui| {
                if !available {
                    ui.weak(cx.t("special.catalog.active"));
                }
                ui.add_enabled_ui(available, |ui| {
                    ui.columns(4, |columns| {
                        for (i, section) in Section::ALL.into_iter().enumerate() {
                            let heading = egui::RichText::new(cx.t(section.key()));
                            columns[i].heading(if self.focus == Some(section) {
                                heading.color(egui::Color32::from_rgb(40, 85, 217))
                            } else {
                                heading
                            });
                            if section == Section::Wheels && cx.project.document()["wheels"].is_object() {
                                columns[i].weak(cx.t("geometry.review.mountedWheelHint"));
                            }
                            egui::ScrollArea::vertical()
                                .id_salt(i)
                                .max_height(660.)
                                .show(&mut columns[i], |ui| self.section(section, ui, cx));
                        }
                    })
                });
            });
        self.open = open;
    }
}
pub fn areas() -> Vec<Box<dyn Area>> {
    vec![
        Box::new(Components::default()),
        Box::new(drivetrain::Drivetrain::default()),
        Box::new(lean::Lean::default()),
        Box::new(uci::Uci::default()),
        Box::new(fit::Fit::default()),
        Box::new(steering::Steering::default()),
        Box::new(fork_travel::ForkTravel::default()),
        Box::new(rider::Rider::default()),
    ]
}
