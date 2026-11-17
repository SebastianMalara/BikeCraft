//! Rear rack, frame pump and front/rear fenders. Drafts only commit on Save.

use eframe::egui;
use serde_json::{json, Value};

use super::{fenders, pump, rack};
use crate::area::{Area, Bar, Cx, Panel, Request};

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
    screenshot_opened: bool,
}

impl Mounted {
    fn open(&mut self, kind: Kind, cx: &Cx) {
        if self.editor.is_none() {
            self.editor = Some(Editor::new(kind, cx.project.document()));
        }
    }

    fn entries(&mut self, ui: &mut egui::Ui, cx: &mut Cx, menu: bool) {
        for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front"), Kind::Fender("rear")] {
            let key = match kind {
                Kind::Fender(_) => kind.title(),
                _ => format!(
                    "{}.{}",
                    kind.prefix(),
                    if kind.saved(cx.project.document()).is_object() { "edit" } else { "configure" }
                ),
            };
            if ui.button(cx.t(&key)).clicked() {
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
    }

    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.editor = None;
    }

    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::Open(id) = request {
            if let Some(kind) = Kind::from_id(id) {
                self.open(kind, cx);
                return true;
            }
        }
        false
    }

    fn poll(&mut self, cx: &mut Cx) {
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
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "mounted_tests.rs"]
mod tests;
