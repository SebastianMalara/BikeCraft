//! Rear rack, frame pump and front/rear fenders. Drafts only commit on Save.

use eframe::egui;
use serde_json::{json, Value};

use super::{accessories, available, boss_access, fenders, picking, pump, rack};
use crate::area::{Area, Bar, CanvasView, Cx, Panel, Request};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Rack,
    Pump,
    Fender(&'static str),
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Rack => "rack",
            Self::Pump => "pump",
            Self::Fender(_) => "fender",
        }
    }

    fn title(self) -> String {
        match self {
            Self::Fender(side) => format!("fender.{side}"),
            _ => format!("{}.title", self.prefix()),
        }
    }

    fn saved(self, document: &Value) -> &Value {
        match self {
            Self::Rack => &document["rack"],
            Self::Pump => &document["pump"],
            Self::Fender(side) => &document["fenders"][side],
        }
    }

    fn operation(self) -> &'static str {
        match self {
            Self::Rack => "assembly.rack",
            Self::Pump => "assembly.pump",
            Self::Fender(_) => "assembly.fenders",
        }
    }

    fn payload(self, changes: Value) -> Value {
        match self {
            Self::Fender(side) => json!({"changes": {side: changes}}),
            _ => json!({"changes": changes}),
        }
    }

    fn error_key(self, error: &str) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Rack => rack::error_key(error),
            Self::Pump => pump::error_key(error),
            Self::Fender(_) => fenders::error_key(error),
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        match id {
            "rack" | "rack-dialog" | "rack-open" => Some(Self::Rack),
            "pump" | "pump-dialog" | "pump-open" => Some(Self::Pump),
            "fender" | "fender-dialog" | "fender-front" => Some(Self::Fender("front")),
            "fender-rear" => Some(Self::Fender("rear")),
            _ => None,
        }
    }
}

struct Editor {
    kind: Kind,
    draft: Value,
    fender: Option<fenders::Draft>,
    existing: bool,
    details: bool,
    focus: Option<&'static str>,
    error: Option<String>,
}

impl Editor {
    fn new(kind: Kind, document: &Value) -> Self {
        let saved = kind.saved(document);
        Self {
            kind,
            draft: match kind {
                Kind::Rack => rack::draft(saved),
                Kind::Pump => pump::draft(saved, document),
                _ => Value::Null,
            },
            fender: matches!(kind, Kind::Fender(_)).then(|| fenders::Draft::new(saved)),
            existing: saved.is_object(),
            details: false,
            focus: Some(match kind {
                Kind::Rack => "deck_height_mm",
                Kind::Pump => "distance_mm",
                Kind::Fender(_) => "gap_mm",
            }),
            error: None,
        }
    }

    fn changes(&self) -> Value {
        self.fender.as_ref().map_or_else(|| self.draft.clone(), fenders::Draft::changes)
    }

    fn show(&mut self, cx: &mut Cx) -> bool {
        if !available(cx.project.document()) {
            return true;
        }
        let mut action = None;
        let focus = self.focus.take();
        let submit = cx.egui.input(|input| input.key_pressed(egui::Key::Enter));
        let response = egui::Modal::new(egui::Id::new(("equipment-editor", self.kind))).show(cx.egui, |ui| {
            ui.set_width(560.0);
            ui.heading(cx.t(&self.kind.title()));
            egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 180.0).max(200.0)).show(
                ui,
                |ui| match self.kind {
                    Kind::Rack => rack::form(ui, &mut self.draft, &mut self.details, focus, cx.tr),
                    Kind::Pump => {
                        pump::form(ui, &mut self.draft, cx.project.document(), &mut self.details, focus, cx.tr)
                    }
                    Kind::Fender(_) => self.fender.as_mut().unwrap().form(ui, &mut self.details, focus, cx.tr),
                },
            );
            if let Some(error) = &self.error {
                let text = self.kind.error_key(error).map_or_else(|| error.clone(), |(key, _)| cx.t(key));
                ui.colored_label(ui.visuals().error_fg_color, text);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if self.existing && ui.button(cx.t(&format!("{}.remove", self.kind.prefix()))).clicked() {
                    action = Some(Some(Value::Null));
                }
                if ui.button(cx.t("common.cancel")).clicked() {
                    action = Some(None);
                }
                if ui.button(cx.t(&format!("{}.save", self.kind.prefix()))).clicked() {
                    action = Some(Some(self.changes()));
                }
            });
        });
        // Match HTML dialogs: Escape cancels; a click on the backdrop does not.
        if response.is_top_modal
            && !response.any_popup_open
            && cx.egui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            return true;
        }
        if response.is_top_modal && !response.any_popup_open && submit && action.is_none() {
            action = Some(Some(self.changes()));
        }
        match action {
            Some(Some(changes)) => match cx.project.edit(self.kind.operation(), self.kind.payload(changes), None) {
                Ok(()) => {
                    cx.notify(cx.t(&format!("{}.updated", self.kind.prefix())));
                    true
                }
                Err(error) => {
                    if self.kind == Kind::Rack {
                        self.focus = Some("deck_height_mm");
                    }
                    if self.fender.as_ref().is_some_and(fenders::Draft::invalid_radius) {
                        self.details = true;
                        self.focus = Some("fixed_inner_radius_mm");
                    }
                    if let Some((_, field)) = self.kind.error_key(&error) {
                        self.focus = Some(field);
                        self.details |= field == "angle_deg" || field == "compression_mm";
                    }
                    self.error = Some(error);
                    false
                }
            },
            Some(None) => true,
            None => false,
        }
    }
}

#[derive(Default)]
pub struct Mounted {
    editor: Option<Editor>,
    accessory_editor: Option<accessories::Editor>,
    boss_access: boss_access::Study,
    overview: bool,
    hits: Vec<picking::Hit>,
    hit_revision: Option<u64>,
    screenshot_opened: bool,
    screenshot_frames: u32,
}

impl Mounted {
    fn editor_open(&self) -> bool {
        self.editor.is_some() || self.accessory_editor.is_some() || self.boss_access.open
    }

    fn open(&mut self, kind: Kind, cx: &Cx) {
        if available(cx.project.document()) && !self.editor_open() {
            self.editor = Some(Editor::new(kind, cx.project.document()));
        }
    }

    fn open_accessory(&mut self, id: Option<&str>, cx: &Cx) {
        if available(cx.project.document()) && !self.editor_open() {
            self.accessory_editor = Some(accessories::Editor::new(cx.project.document(), id));
        }
    }

    fn entries(&mut self, ui: &mut egui::Ui, cx: &mut Cx, menu: bool) {
        let enabled = available(cx.project.document());
        let mounts = accessories::mounts(cx.project.document());
        if !enabled {
            ui.label(cx.t("special.catalog.active"));
        }
        if ui.add_enabled(enabled && mounts.len() < 24, egui::Button::new(cx.t("attachment.entry"))).clicked() {
            self.open_accessory(None, cx);
            if menu {
                ui.close();
            }
        }
        for mount in &mounts {
            let id = mount["id"].as_str().unwrap_or("");
            let label = cx.tr.f(
                "attachment.row",
                &[
                    ("label", id),
                    ("result", &cx.t(&format!("attachment.tube.{}", mount["tube"].as_str().unwrap_or("")))),
                ],
            );
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                self.open_accessory(Some(id), cx);
                if menu {
                    ui.close();
                }
            }
            if !menu {
                if let Some(report) = cx.project.preview()["accessories"]["mounts"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|row| row["id"] == id))
                {
                    ui.label(accessories::summary(mount, report, cx.tr));
                }
            }
        }
        if ui.add_enabled(enabled, egui::Button::new(cx.t("bossAccess.title"))).clicked() && !self.editor_open() {
            self.boss_access.sync(cx.project.document());
            self.boss_access.open = true;
            if menu {
                ui.close();
            }
        }
        for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front"), Kind::Fender("rear")] {
            let key = match kind {
                Kind::Fender(_) => kind.title(),
                _ => format!(
                    "{}.{}",
                    kind.prefix(),
                    if kind.saved(cx.project.document()).is_object() { "edit" } else { "configure" }
                ),
            };
            if ui.add_enabled(enabled, egui::Button::new(cx.t(&key))).clicked() {
                self.open(kind, cx);
                if menu {
                    ui.close();
                }
            }
        }
    }
}

impl Area for Mounted {
    fn id(&self) -> &'static str {
        "equipment-mounted"
    }

    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }

    fn panel(&mut self, _panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.separator();
        ui.strong(cx.t("attachment.heading"));
        ui.label(cx.t("attachment.panelHelp"));
        self.entries(ui, cx, false);
        for row in rack::summary(&cx.project.preview()["rack"], cx.tr)
            .into_iter()
            .chain(pump::summary(&cx.project.preview()["pump"], cx.tr))
            .chain(fenders::summary(&cx.project.preview()["fenders"], cx.tr))
        {
            ui.label(row);
        }
    }

    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project {
            ui.menu_button(cx.t("attachment.heading"), |ui| self.entries(ui, cx, true));
        }
    }

    fn windows(&mut self, cx: &mut Cx) {
        if self.editor.as_mut().is_some_and(|editor| editor.show(cx)) {
            self.editor = None;
        }
        if self.accessory_editor.as_mut().is_some_and(|editor| editor.show(cx)) {
            self.accessory_editor = None;
        }
        self.boss_access.window(cx);
        if self.overview {
            let mut open = true;
            egui::Window::new(cx.t("attachment.heading"))
                .open(&mut open)
                .default_width(400.0)
                .default_pos([360.0, 100.0])
                .fade_in(false)
                .show(cx.egui, |ui| {
                    self.panel(Panel::Tubes, ui, cx);
                });
            self.overview = open;
        }
    }

    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if !available(cx.project.document()) || self.editor_open() {
            return;
        }
        if self.hit_revision != Some(cx.project.revision()) {
            self.hit_revision = Some(cx.project.revision());
            self.hits = picking::hits(cx.project.preview()["svg"].as_str().unwrap_or_default());
        }
        let Some(pointer) =
            ui.input(|input| input.pointer.hover_pos()).filter(|pointer| canvas.rect.contains(*pointer))
        else {
            return;
        };
        let hit = self
            .hits
            .iter()
            .filter(|hit| hit.contains(canvas, pointer))
            .min_by(|left, right| left.rect.area().total_cmp(&right.rect.area()));
        if let Some(hit) = hit {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().with_clip_rect(canvas.rect).rect_stroke(
                hit.screen(canvas).expand(3.0),
                3.0,
                egui::Stroke::new(1.5, egui::Color32::from_rgb(40, 85, 217)),
                egui::StrokeKind::Outside,
            );
            if ui.input(|input| input.pointer.primary_clicked()) {
                let request = Request::Open(hit.request.clone());
                if !self.handle(&request, cx) {
                    cx.request(request);
                }
            }
        }
    }

    fn project_replaced(&mut self, cx: &mut Cx) {
        self.editor = None;
        self.accessory_editor = None;
        self.boss_access.sync(cx.project.document());
    }

    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::Open(id) = request {
            if matches!(id.as_str(), "equipment" | "accessories-panel") {
                self.overview = true;
                return true;
            }
            if matches!(id.as_str(), "accessory" | "accessory-dialog" | "accessory-new") || id.starts_with("accessory:")
            {
                self.open_accessory(id.strip_prefix("accessory:"), cx);
                return true;
            }
            if id == "boss-access" {
                if available(cx.project.document()) && !self.editor_open() {
                    self.boss_access.sync(cx.project.document());
                    self.boss_access.open = true;
                }
                return true;
            }
            if let Some(kind) = Kind::from_id(id) {
                self.open(kind, cx);
                return true;
            }
        }
        false
    }

    fn poll(&mut self, cx: &mut Cx) {
        // Dialog sizing may discard the shared hook's fifth egui pass. Retry
        // only for this area's explicit screenshot runs after layout settles.
        if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some()
            && std::env::var_os("BIKECRAFT_NATIVE_EQUIPMENT_PANEL").is_some()
        {
            self.screenshot_frames += 1;
            if self.screenshot_frames.is_multiple_of(12) {
                cx.egui.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
        }
        self.boss_access.sync(cx.project.document());
        if !available(cx.project.document()) {
            self.editor = None;
            self.accessory_editor = None;
        }
        // Area-local hook for the real-window screenshot, without shared smoke changes.
        if !self.screenshot_opened && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_opened = true;
            if let Ok(id) = std::env::var("BIKECRAFT_NATIVE_EQUIPMENT_PANEL") {
                let details = id.ends_with("+details");
                if let Some(kind) = Kind::from_id(id.strip_suffix("+details").unwrap_or(&id)) {
                    self.open(kind, cx);
                    if let Some(editor) = self.editor.as_mut() {
                        editor.details = details;
                    }
                } else {
                    self.handle(&Request::Open(id.strip_suffix("+details").unwrap_or(&id).to_string()), cx);
                    if let Some(editor) = self.accessory_editor.as_mut() {
                        editor.details = details;
                    }
                    if self.boss_access.open {
                        self.boss_access.screenshot(cx.project, details);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "mounted_tests.rs"]
mod tests;
